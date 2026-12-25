//! Reading inline data. Every list and map keeps no more than its kind holds,
//! and counts the rest, so a long text needs no more memory than a short one.

use super::MAX_NAME;
use kudelma_core::{
    Chord, ChordEntry, ChordRoot, ChordShape, Curve, CurvePoint, Cut, ImportedTuning, Lane, Note, NoteName, Notes,
    Pattern, SlotData, Step,
};
use serde::Deserialize;
use serde::de::{Deserializer, Error, MapAccess, SeqAccess, Visitor};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

/// An inline entry as RON writes it. A new kind is a new variant.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Written {
    /// [`Curve`].
    Curve {
        #[serde(default)]
        points: Points,
        /// The numbers of the smooth points, from 0.
        #[serde(default)]
        smooth: First<Whole, { Curve::MAX_POINTS }>,
        /// Whether its slot may pin its ends: false when the player unpinned
        /// them.
        #[serde(default = "pinned")]
        pinned: bool,
        #[serde(default)]
        markers: Markers,
    },
    /// [`Pattern`].
    Pattern {
        #[serde(default)]
        lanes: First<WrittenLane, { Pattern::MAX_LANES }>,
    },
    /// [`Notes`].
    Notes {
        #[serde(default)]
        notes: First<WrittenNote, { Notes::MAX_NOTES }>,
    },
    /// [`ImportedTuning`]: its name, and its pitches as the Scala file wrote
    /// them.
    Tuning {
        #[serde(default)]
        name: Cropped<{ ImportedTuning::MAX_NAME }>,
        #[serde(default)]
        pitches: First<Cropped<{ ImportedTuning::MAX_PITCH_CHARS }>, { ImportedTuning::MAX_PITCHES }>,
    },
    /// Text, such as a link's name: no more than any text slot holds is kept.
    Text(Cropped<{ kudelma_core::MAX_TEXT_CHARS }>),
}

/// A note of a clip.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename = "Note")]
pub(super) struct WrittenNote {
    pitch: f32,
    start: f32,
    length: f32,
    velocity: f32,
    #[serde(default = "always")]
    chance: f32,
}

/// The chance of a note that gives none.
fn always() -> f32 {
    Note::DEFAULT_CHANCE
}

/// Ends are pinned where their slot pins them unless the file says otherwise.
fn pinned() -> bool {
    true
}

/// A lane of a pattern. A new kind of lane is a new variant.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum WrittenLane {
    /// Gates and values.
    Steps {
        #[serde(default)]
        on: Marks,
        #[serde(default)]
        values: Values,
        #[serde(default)]
        chance: Cells<f32>,
        #[serde(default)]
        repeat: Cells<Whole>,
        #[serde(default)]
        accent: Marks,
    },
    /// Chords and Rests.
    Chords {
        #[serde(default)]
        chords: Cells<WrittenEntry>,
    },
}

/// One entry of a chord lane: a chord or a Rest. A new kind of entry is a new
/// variant.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum WrittenEntry {
    /// A chord.
    Chord {
        /// The note the shape starts from.
        root: WrittenRoot,
        /// The shape's name.
        shape: Name,
        /// How many of the lowest notes move up, when given.
        #[serde(default, deserialize_with = "given")]
        inversion: Option<Whole>,
        /// Over how many more octaves the notes spread, when given.
        #[serde(default, deserialize_with = "given")]
        octave_spread: Option<Whole>,
    },
    /// Silence until the next entry.
    Rest,
}

/// The root of a chord. A new kind of root is a new variant.
#[derive(Deserialize)]
pub(super) enum WrittenRoot {
    /// A note's name.
    Name(Name),
    /// A step of the scale.
    Degree(Whole),
}

impl Written {
    /// The value, with what did not fit its kind.
    pub(super) fn value(self) -> (SlotData, Cut) {
        match self {
            Self::Curve {
                mut points,
                smooth,
                pinned,
                markers,
            } => {
                let unknown = points.set_smooth(&smooth.list);
                let set = markers
                    .list
                    .iter()
                    .map(|(name, point)| (name.clone(), points.place(point.0)));
                let (curve, mut cut) = Curve::new(points.list.clone(), set.collect::<Vec<_>>());
                cut.points += points.count.saturating_sub(Curve::MAX_POINTS);
                cut.markers += markers.past;
                cut.limited += unknown + smooth.past;
                (SlotData::Curve(Arc::new(curve.unpinned(!pinned))), cut)
            }
            Self::Pattern { lanes } => {
                let mut cut = Cut::default();
                let mut names = Vec::new();
                let kept = lanes.list.into_iter().map(|lane| lane.lane(&mut names, &mut cut));
                let kept = kept.collect();
                cut.lanes = lanes.past;
                let (pattern, limited) = Pattern::new(kept, names);
                (SlotData::Pattern(Arc::new(pattern)), cut + limited)
            }
            Self::Notes { notes } => {
                let kept = notes.list.into_iter().map(|note| Note {
                    pitch: note.pitch,
                    start: note.start,
                    length: note.length,
                    velocity: note.velocity,
                    chance: note.chance,
                });
                let (clip, mut cut) = Notes::new(kept.collect());
                cut.notes += notes.past;
                (SlotData::Notes(Arc::new(clip)), cut)
            }
            // A tuning cannot be cut to fit: without a pitch, its period or
            // its classes change. One that does not read leaves the slot
            // empty, so 12 equal plays.
            // A pitch longer than any pitch is not one.
            Self::Tuning { name, pitches } => match ImportedTuning::new(&name.text, &pitches.list) {
                Ok(tuning) if pitches.past == 0 && pitches.list.iter().all(|pitch| !pitch.past) => {
                    (SlotData::Tuning(Arc::new(tuning)), Cut::default())
                }
                _ => (
                    SlotData::Empty,
                    Cut {
                        tuning_refused: true,
                        ..Cut::default()
                    },
                ),
            },
            // The slot cuts it to its own length and counts what it leaves
            // out; what this left out is counted here.
            Self::Text(text) => (
                SlotData::Text(Arc::from(text.text)),
                Cut {
                    characters: text.left,
                    ..Cut::default()
                },
            ),
        }
    }
}

impl WrittenLane {
    /// The lane. Names that chords use go to `names`.
    fn lane(self, names: &mut Vec<String>, cut: &mut Cut) -> Lane {
        match self {
            Self::Steps {
                on,
                values,
                chance,
                repeat,
                accent,
            } => {
                let past = [&on.past, &values.past, &chance.past, &repeat.past, &accent.past];
                cut.steps += past.into_iter().flatten().collect::<BTreeSet<_>>().len();
                let step = |index: usize| Step {
                    on: on.has(index),
                    value: values.list.get(index).copied().unwrap_or(Step::DEFAULT.value),
                    chance: chance.list.get(&index).copied().unwrap_or(Step::DEFAULT.chance),
                    repeat: match repeat.list.get(&index) {
                        Some(repeat) => repeat.limited(1, Step::MAX_REPEAT, cut),
                        None => Step::DEFAULT.repeat,
                    },
                    accent: accent.has(index),
                };
                Lane::Steps((0..Pattern::MAX_STEPS).map(step).collect())
            }
            Self::Chords { mut chords } => {
                cut.steps += chords.past.len();
                let mut step = |index: usize| Some(chords.list.remove(&index)?.entry(names, cut));
                Lane::Chords((0..Pattern::MAX_STEPS).map(&mut step).collect())
            }
        }
    }
}

impl WrittenEntry {
    /// The entry. Names this build does not know go to `names`.
    fn entry(self, names: &mut Vec<String>, cut: &mut Cut) -> ChordEntry {
        let Self::Chord {
            root,
            shape,
            inversion,
            octave_spread,
        } = self
        else {
            return ChordEntry::Rest;
        };
        // At most two for each of 512 steps.
        let mut unknown = |name: Name| {
            names.push(name.0);
            (names.len() - 1) as u16
        };
        let root = match root {
            WrittenRoot::Name(name) => match NoteName::parse(&name.0) {
                Some(known) => ChordRoot::Name(known),
                None => ChordRoot::Unknown(unknown(name)),
            },
            WrittenRoot::Degree(degree) => ChordRoot::Degree(degree.limited(1, ChordRoot::MAX_DEGREE, cut)),
        };
        let shape = match ChordShape::parse(&shape.0) {
            Some(known) => known,
            None => ChordShape::Unknown(unknown(shape)),
        };
        // A chord of a shape this build does not know keeps any inversion a
        // byte holds.
        let most = shape.notes().map_or(u8::MAX, |notes| notes as u8 - 1);
        ChordEntry::Chord(Chord {
            root,
            shape,
            inversion: inversion.map(|inversion| inversion.limited(0, most, cut)),
            octave_spread: octave_spread.map(|spread| spread.limited(0, Chord::MAX_SPREAD, cut)),
        })
    }
}

/// A whole number, however large.
#[derive(Clone, Copy)]
pub(super) struct Whole(i64);

impl Whole {
    /// The number moved into `min` to `max`, counted when that changed it.
    fn limited(self, min: u8, max: u8, cut: &mut Cut) -> u8 {
        let limited = self.0.clamp(min.into(), max.into());
        cut.limited += usize::from(limited != self.0);
        limited as u8
    }
}

impl<'de> Deserialize<'de> for Whole {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Reads a whole number.
        struct Number;
        impl Visitor<'_> for Number {
            type Value = Whole;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a whole number")
            }

            fn visit_i64<E: Error>(self, number: i64) -> Result<Whole, E> {
                Ok(Whole(number))
            }

            fn visit_u64<E: Error>(self, number: u64) -> Result<Whole, E> {
                Ok(Whole(i64::try_from(number).unwrap_or(i64::MAX)))
            }
        }
        deserializer.deserialize_any(Number)
    }
}

/// A short name.
pub(super) struct Name(String);

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        if name.len() > MAX_NAME {
            return Err(D::Error::custom("a name is too long"));
        }
        Ok(Self(name))
    }
}

/// A number that is written as it is, with no `Some`.
fn given<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Whole>, D::Error> {
    Whole::deserialize(deserializer).map(Some)
}

/// The points of a curve: the first 63, and the last.
#[derive(Default)]
pub(super) struct Points {
    list: Vec<CurvePoint>,
    /// How many there were.
    count: usize,
}

impl Points {
    /// Where in the list point `point` of the file is. A number that is in no
    /// list when the point is left out.
    fn place(&self, point: i64) -> usize {
        const LAST: usize = Curve::MAX_POINTS - 1;
        match usize::try_from(point) {
            Ok(point) if self.count <= Curve::MAX_POINTS || point < LAST => point,
            Ok(point) if point.checked_add(1) == Some(self.count) => LAST,
            _ => usize::MAX,
        }
    }
}

impl Points {
    /// Makes the points numbered in `smooth` smooth, and gives how many of the
    /// numbers name no point of the file.
    fn set_smooth(&mut self, smooth: &[Whole]) -> usize {
        let mut unknown = 0;
        for point in smooth {
            if !usize::try_from(point.0).is_ok_and(|point| point < self.count) {
                unknown += 1;
                continue;
            }
            let place = self.place(point.0);
            if let Some(kept) = self.list.get_mut(place) {
                kept.smooth = true;
            }
        }
        unknown
    }
}

impl<'de> Deserialize<'de> for Points {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut points = Self::default();
        each(deserializer, |(x, y, bend): (f32, f32, f32)| {
            points.count += 1;
            if points.list.len() == Curve::MAX_POINTS {
                points.list.pop();
            }
            points.list.push(CurvePoint {
                bend,
                ..CurvePoint::new(x, y)
            });
        })?;
        Ok(points)
    }
}

/// The markers of a curve: as many as it has points, which is more than any
/// slot declares.
#[derive(Default)]
pub(super) struct Markers {
    list: BTreeMap<String, Whole>,
    past: usize,
}

impl<'de> Deserialize<'de> for Markers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut markers = Self::default();
        each_pair(deserializer, |name: Name, point| {
            if markers.list.len() < Curve::MAX_POINTS || markers.list.contains_key(&name.0) {
                markers.list.insert(name.0, point);
            } else {
                markers.past += 1;
            }
        })?;
        Ok(markers)
    }
}

/// The first `N` characters of a string, and whether there were more. A
/// long string in the file is never kept whole.
#[derive(Default)]
pub(super) struct Cropped<const N: usize> {
    /// The first `N` characters.
    text: String,
    /// Whether the string was longer.
    past: bool,
    /// How many characters were left out.
    left: usize,
}

impl<const N: usize> AsRef<str> for Cropped<N> {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

impl<'de, const N: usize> Deserialize<'de> for Cropped<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Keeps the first `N` characters of the string it visits.
        struct Crop<const N: usize>;

        impl<const N: usize> Visitor<'_> for Crop<N> {
            type Value = Cropped<N>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a string")
            }

            fn visit_str<E: Error>(self, value: &str) -> Result<Cropped<N>, E> {
                let mut chars = value.chars();
                let text = chars.by_ref().take(N).collect();
                let left = chars.count();
                Ok(Cropped {
                    text,
                    past: left > 0,
                    left,
                })
            }
        }

        deserializer.deserialize_str(Crop::<N>)
    }
}

/// The first `N` of a list.
pub(super) struct First<T, const N: usize> {
    list: Vec<T>,
    past: usize,
}

impl<T, const N: usize> Default for First<T, N> {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            past: 0,
        }
    }
}

impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for First<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut first = Self::default();
        each(deserializer, |item| {
            if first.list.len() < N {
                first.list.push(item);
            } else {
                first.past += 1;
            }
        })?;
        Ok(first)
    }
}

/// The steps that a file sets past the last one a pattern has. Past the first
/// 4,096, they are not told apart, and not counted.
type Past = BTreeSet<i64>;

/// `step` as a step of a pattern. What a pattern has no room for goes to
/// `past`.
fn place(step: Whole, past: &mut Past) -> Option<usize> {
    let index = usize::try_from(step.0).ok().filter(|&index| index < Pattern::MAX_STEPS);
    if index.is_none() && past.len() < 4096 {
        past.insert(step.0);
    }
    index
}

/// A list of steps.
#[derive(Default)]
pub(super) struct Marks {
    /// A bit for each step.
    list: u64,
    past: Past,
}

impl Marks {
    /// Whether `step` is in the list.
    fn has(&self, step: usize) -> bool {
        self.list >> step & 1 == 1
    }
}

impl<'de> Deserialize<'de> for Marks {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut marks = Self::default();
        each(deserializer, |step| {
            if let Some(step) = place(step, &mut marks.past) {
                marks.list |= 1 << step;
            }
        })?;
        Ok(marks)
    }
}

/// The values of a lane, from the first step on.
#[derive(Default)]
pub(super) struct Values {
    list: Vec<f32>,
    past: Past,
}

impl<'de> Deserialize<'de> for Values {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut values = Self::default();
        let mut step = 0;
        each(deserializer, |value: f32| {
            if values.list.len() < Pattern::MAX_STEPS {
                values.list.push(value);
            } else if value != Step::DEFAULT.value {
                place(Whole(step), &mut values.past);
            }
            step += 1;
        })?;
        Ok(values)
    }
}

/// What a file gives for some steps.
pub(super) struct Cells<T> {
    list: BTreeMap<usize, T>,
    past: Past,
}

impl<T> Default for Cells<T> {
    fn default() -> Self {
        Self {
            list: BTreeMap::new(),
            past: Past::new(),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Cells<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut cells = Self::default();
        each_pair(deserializer, |step, cell| {
            if let Some(step) = place(step, &mut cells.past) {
                cells.list.insert(step, cell);
            }
        })?;
        Ok(cells)
    }
}

/// Calls `take` with each item of a list, and keeps none.
fn each<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D, take: impl FnMut(T)) -> Result<(), D::Error> {
    /// Calls a function with each item.
    struct Items<T, F>(F, PhantomData<T>);
    impl<'de, T: Deserialize<'de>, F: FnMut(T)> Visitor<'de> for Items<T, F> {
        type Value = ();

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a list")
        }

        fn visit_seq<A: SeqAccess<'de>>(mut self, mut items: A) -> Result<(), A::Error> {
            while let Some(item) = items.next_element()? {
                (self.0)(item);
            }
            Ok(())
        }
    }
    deserializer.deserialize_seq(Items(take, PhantomData))
}

/// Calls `take` with each pair of a map, and keeps none.
fn each_pair<'de, D, K, V>(deserializer: D, take: impl FnMut(K, V)) -> Result<(), D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de>,
    V: Deserialize<'de>,
{
    /// Calls a function with each pair.
    struct Pairs<K, V, F>(F, PhantomData<(K, V)>);
    impl<'de, K: Deserialize<'de>, V: Deserialize<'de>, F: FnMut(K, V)> Visitor<'de> for Pairs<K, V, F> {
        type Value = ();

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a map")
        }

        fn visit_map<A: MapAccess<'de>>(mut self, mut pairs: A) -> Result<(), A::Error> {
            while let Some((key, value)) = pairs.next_entry()? {
                (self.0)(key, value);
            }
            Ok(())
        }
    }
    deserializer.deserialize_map(Pairs(take, PhantomData))
}
