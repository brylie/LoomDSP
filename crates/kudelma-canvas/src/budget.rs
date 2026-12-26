//! The moving faces' shared frame budget (module-faces.md, rule 5;
//! ui-layer.md, section 3, rule 9).
//!
//! Moving faces share one tick of at most 30 fps and a fixed slice of each
//! frame, [`SLICE`]. A face's work is counted in units, the segments its
//! moving picture builds ([`Trace::units`](crate::Trace::units)). The shell
//! times each canvas frame, its build and upload, with its own clock, and
//! hands the time to the canvas in the next moment; the canvas counts the
//! units that frame built, what it rebuilt and not what it kept, so the
//! budget knows what a unit costs on this machine ([`FrameBudget::measured`]).
//! A tick with no frame measured since the last one, as on a still screen,
//! counts as room, so a stepped-down face steps back up and the ticks stop.
//!
//! Each tick goes through the faces that have a new picture in priority
//! order: the focused face, then selected ones, then the rest by area. A
//! face whose cost fits in what is left of the slice draws its new picture.
//! One that does not skips the tick. Three misses in a row step it down to
//! 15 fps, three more to redrawing only on change, and while stepped down
//! it shows a "Simplified" mark. A second of ticks with room for it steps
//! it back up, one step at a time. Plain data, with the time passed in, so
//! a headless test drives it, and nothing here reads a clock.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The shared tick: at most 30 pictures a second for a moving face. The
/// style definition holds it, so the token export reports this value.
pub const TICK: Duration = kudelma_style::limits::FACE_TICK;

/// The slice of each frame the moving faces share. It is set by
/// measurement (ui-layer.md, section 3, rule 9).
pub const SLICE: Duration = Duration::from_millis(4);

/// Misses in a row that step a face down.
const MISSES: u8 = 3;

/// Ticks in a row with room for a stepped-down face that step it back up:
/// one second at 30 fps.
const ROOM: u8 = 30;

/// The words on a stepped-down face, at its bottom right.
pub const SIMPLIFIED: &str = "Simplified";

/// The hover text of the [`SIMPLIFIED`] mark.
pub const SIMPLIFIED_WHY: &str = "Simplified to keep the frame rate. It returns when there is room.";

/// How often a moving face draws a new picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// On every tick it fits: up to 30 fps.
    #[default]
    Full,
    /// On every other tick: up to 15 fps.
    Half,
    /// Only when its still picture changed, such as a parameter.
    OnChange,
}

impl Pace {
    /// One step down.
    fn down(self) -> Self {
        match self {
            Self::Full => Self::Half,
            Self::Half | Self::OnChange => Self::OnChange,
        }
    }

    /// One step up.
    fn up(self) -> Self {
        match self {
            Self::Full | Self::Half => Self::Full,
            Self::OnChange => Self::Half,
        }
    }
}

/// A moving face at a tick, by module and widget: one with a new picture,
/// or one stepped down, which a tick checks for room to step back up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// The face's module and widget.
    pub face: (u32, usize),
    /// The units its picture builds.
    pub units: u32,
    /// True when it has a new picture to draw.
    pub fresh: bool,
    /// True for the face that has the keyboard focus.
    pub focused: bool,
    /// True when its tile is selected.
    pub selected: bool,
    /// Its area on the canvas, for the order among the rest.
    pub area: f32,
    /// True when its still picture changed since the picture it shows, so a
    /// face that redraws only on change draws.
    pub changed: bool,
}

/// What the budget keeps for one face.
#[derive(Debug, Clone, Copy, Default)]
struct Kept {
    pace: Pace,
    /// Misses in a row.
    misses: u8,
    /// Ticks in a row with room, while stepped down.
    room: u8,
    /// At [`Pace::Half`], whether it sits this tick out.
    resting: bool,
}

/// The shared budget: each face's pace, the next tick, and what a unit
/// costs.
#[derive(Debug, Default)]
pub struct FrameBudget {
    faces: HashMap<(u32, usize), Kept>,
    /// When the next tick is due, after the first.
    next: Option<Instant>,
    /// What one unit costs: the frames' time over their units, each sum
    /// a running total that fades by a quarter a frame, so a frame weighs
    /// as much as the work it did, and a small frame, such as a hover's,
    /// moves the cost little. `None` before the first: then every face fits.
    unit: Option<Duration>,
    /// The faded totals of the frames' time, in seconds, and of their
    /// units, which `unit` is the ratio of.
    totals: (f64, f64),
    /// True when a frame was measured since the last tick.
    measured: bool,
}

impl FrameBudget {
    /// Notes a canvas frame that took `took` to build and upload and drew
    /// `units` units, so a unit's cost follows the machine and the patch.
    pub fn measured(&mut self, took: Duration, units: u32) {
        if units == 0 {
            return;
        }
        let (time, work) = self.totals;
        let totals = (time * 0.75 + took.as_secs_f64(), work * 0.75 + f64::from(units));
        self.totals = totals;
        self.unit = Some(Duration::from_secs_f64(totals.0 / totals.1));
        self.measured = true;
    }

    /// What one unit costs, as last learned; `None` before any frame.
    pub fn unit(&self) -> Option<Duration> {
        self.unit
    }

    /// When the next tick is due: `None` before the first, which is due at
    /// once.
    pub fn next_tick(&self) -> Option<Instant> {
        self.next
    }

    /// Whether a tick is due at `now`.
    pub fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    /// One tick at `now`: which of `candidates` draw their new picture.
    /// The rest keep the picture they show. A face that is not among them
    /// keeps its pace for its next new picture; [`FrameBudget::retain`]
    /// forgets faces that left the screen.
    pub fn tick(&mut self, now: Instant, candidates: &[Candidate]) -> Vec<(u32, usize)> {
        self.next = Some(now + TICK);
        let mut order: Vec<&Candidate> = candidates.iter().collect();
        order.sort_by(|a, b| {
            (b.focused, b.selected)
                .cmp(&(a.focused, a.selected))
                .then(b.area.total_cmp(&a.area))
        });
        // No frame since the last tick: nothing was drawn, so there is
        // room for every face.
        let unit = if std::mem::take(&mut self.measured) {
            self.unit.unwrap_or_default()
        } else {
            Duration::ZERO
        };
        let mut left = SLICE;
        let mut drawn = Vec::new();
        for candidate in order {
            let kept = self.faces.entry(candidate.face).or_default();
            let pace = kept.pace;
            let cost = unit * candidate.units;
            // At 15 fps a face draws on every other tick.
            let active = if pace == Pace::Half {
                kept.resting = !kept.resting;
                !kept.resting
            } else {
                true
            };
            let wants = candidate.fresh && active && (pace != Pace::OnChange || candidate.changed);
            if cost <= left {
                kept.misses = 0;
                if wants {
                    left -= cost;
                    drawn.push(candidate.face);
                }
                if pace != Pace::Full {
                    kept.room += 1;
                    if kept.room >= ROOM {
                        kept.pace = pace.up();
                        kept.room = 0;
                    }
                }
            } else if candidate.fresh && active {
                kept.room = 0;
                kept.misses += 1;
                if kept.misses >= MISSES {
                    kept.pace = pace.down();
                    kept.misses = 0;
                }
                // A change of its still picture draws whatever the pace.
                if kept.pace == Pace::OnChange && candidate.changed {
                    drawn.push(candidate.face);
                }
            }
        }
        // A skip is a new picture held back; a stepped-down face checked for
        // room with nothing new to draw is none.
        let fresh = candidates.iter().filter(|candidate| candidate.fresh).count();
        crate::stats::add(crate::stats::Counter::FaceDraws, drawn.len() as u64);
        crate::stats::add(
            crate::stats::Counter::FaceSkips,
            fresh.saturating_sub(drawn.len()) as u64,
        );
        crate::stats::set_face_budget(self.unit.unwrap_or_default(), self.simplified().count());
        drawn
    }

    /// Forgets every face `keep` says no to, such as one off screen.
    pub fn retain(&mut self, mut keep: impl FnMut((u32, usize)) -> bool) {
        self.faces.retain(|face, _| keep(*face));
    }

    /// A face's pace.
    pub fn pace(&self, face: (u32, usize)) -> Pace {
        self.faces.get(&face).map_or(Pace::Full, |kept| kept.pace)
    }

    /// The faces stepped down, which show the "Simplified" mark.
    pub fn simplified(&self) -> impl Iterator<Item = (u32, usize)> + '_ {
        self.faces
            .iter()
            .filter(|(_, kept)| kept.pace != Pace::Full)
            .map(|(face, _)| *face)
    }
}

/// A moving face's newest picture, as the app hands it over: a trace, as
/// Spectrum's spectrum, or a face's live marks, a number line's dots and
/// arrows or a phase ring's hands (module-faces.md, Drawing; ui-layer.md,
/// section 3, rule 9).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Newest<'a> {
    /// A trace, drawn in the trace buffer.
    Trace(&'a crate::Trace),
    /// A number line's live marks, drawn in the overlay.
    Line(&'a crate::number_line::LineLive),
    /// A phase ring's live phases, drawn in the overlay.
    Ring(&'a crate::phase_ring::RingLive),
    /// How far a body swings, drawn in the overlay.
    Body(&'a crate::BodyLive),
    /// Where a contour's voice is, drawn in the overlay.
    Contour(&'a crate::ContourLive),
    /// Where a bar face's transport is, drawn in the overlay.
    Bar(&'a crate::BarLive),
    /// How lit a lamp column's cells are, drawn in the overlay.
    Lamps(&'a crate::LampsLive),
    /// What each voice does, drawn in the overlay.
    Voices(&'a crate::VoicesLive),
    /// What each part holds, drawn in the overlay.
    Parts(&'a crate::PartsLive),
    /// Where a taps face's running edge is, drawn in the overlay.
    Taps(&'a crate::TapsLive),
    /// Where a transfer face's input lands, drawn in the overlay.
    Transfer(&'a crate::TransferLive),
    /// The sound and the slice of a slice face, drawn in the overlay.
    Slice(&'a crate::SliceLive),
    /// The tones of a stems face, drawn in the overlay.
    Stems(&'a crate::StemsLive),
}

/// A moving face's picture as drawn: what a [`Newest`] was when a tick let
/// it draw.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Picture {
    /// A trace.
    Trace(crate::Trace),
    /// A number line's live marks.
    Line(crate::number_line::LineLive),
    /// A phase ring's live phases.
    Ring(crate::phase_ring::RingLive),
    /// How far a body swings.
    Body(crate::BodyLive),
    /// Where a contour's voice is.
    Contour(crate::ContourLive),
    /// Where a bar face's transport is.
    Bar(crate::BarLive),
    /// How lit a lamp column's cells are.
    Lamps(crate::LampsLive),
    /// What each voice does.
    Voices(crate::VoicesLive),
    /// What each part holds.
    Parts(crate::PartsLive),
    /// Where a taps face's running edge is.
    Taps(crate::TapsLive),
    /// Where a transfer face's input lands.
    Transfer(crate::TransferLive),
    /// The sound and the slice of a slice face.
    Slice(crate::SliceLive),
    /// The tones of a stems face.
    Stems(crate::StemsLive),
}

/// About how many shapes a ring's live marks build: two arcs of 48 pieces
/// at most, the hands, the step, and the handle.
const RING_UNITS: u32 = 100;

/// About how many shapes a swinging body builds: its band, the band's two
/// edges, and the body again, of 48 pieces each, and its holds and handle.
const BODY_UNITS: u32 = 220;

/// About how many shapes a slice face builds beside its columns: the
/// bracket, the playhead, its trail, and the handle.
const SLICE_UNITS: u32 = 16;

impl Newest<'_> {
    /// This picture, owned, to keep as drawn.
    fn owned(self) -> Picture {
        match self {
            Self::Trace(trace) => Picture::Trace(trace.clone()),
            Self::Line(line) => Picture::Line(line.clone()),
            Self::Ring(ring) => Picture::Ring(ring.clone()),
            Self::Body(body) => Picture::Body(body.clone()),
            Self::Contour(contour) => Picture::Contour(*contour),
            Self::Bar(bar) => Picture::Bar(*bar),
            Self::Lamps(lamps) => Picture::Lamps(*lamps),
            Self::Voices(voices) => Picture::Voices(voices.clone()),
            Self::Parts(parts) => Picture::Parts(parts.clone()),
            Self::Taps(taps) => Picture::Taps(*taps),
            Self::Transfer(transfer) => Picture::Transfer(*transfer),
            Self::Slice(slice) => Picture::Slice(slice.clone()),
            Self::Stems(stems) => Picture::Stems(stems.clone()),
        }
    }

    /// True when `drawn` is this picture.
    fn is(self, drawn: &Picture) -> bool {
        match (self, drawn) {
            (Self::Trace(a), Picture::Trace(b)) => a == b,
            (Self::Line(a), Picture::Line(b)) => a == b,
            (Self::Ring(a), Picture::Ring(b)) => a == b,
            (Self::Body(a), Picture::Body(b)) => a == b,
            (Self::Contour(a), Picture::Contour(b)) => a == b,
            (Self::Bar(a), Picture::Bar(b)) => a == b,
            (Self::Lamps(a), Picture::Lamps(b)) => a == b,
            (Self::Voices(a), Picture::Voices(b)) => a == b,
            (Self::Parts(a), Picture::Parts(b)) => a == b,
            (Self::Taps(a), Picture::Taps(b)) => a == b,
            (Self::Transfer(a), Picture::Transfer(b)) => a == b,
            (Self::Slice(a), Picture::Slice(b)) => a == b,
            (Self::Stems(a), Picture::Stems(b)) => a == b,
            _ => false,
        }
    }

    /// Its cost in units: the segments a trace builds, or about the shapes
    /// the marks build.
    fn units(self) -> u32 {
        match self {
            Self::Trace(trace) => trace.units(),
            Self::Line(line) => u32::try_from(line.marks.len() * 3 + 1).unwrap_or(u32::MAX),
            Self::Ring(_) => RING_UNITS,
            Self::Body(_) => BODY_UNITS,
            // One dot.
            Self::Contour(_) | Self::Taps(_) | Self::Transfer(_) => 1,
            // The cells played, the fill, and its edge: a bar has at most
            // 32 beats.
            Self::Bar(_) => 34,
            // One fill for each cell lit: a column has at most twelve.
            Self::Lamps(_) => crate::MAX_LAMPS as u32,
            // A fill, a bar, and a ring for each voice at most.
            Self::Voices(_) => 3 * crate::MAX_VOICE_CELLS as u32,
            // A fill for each part at most.
            Self::Parts(_) => crate::MAX_PART_CELLS as u32,
            Self::Slice(slice) => u32::try_from(slice.columns.len())
                .unwrap_or(u32::MAX)
                .saturating_add(SLICE_UNITS),
            // Two parts of a stem, and a bar.
            Self::Stems(stems) => u32::try_from(3 * stems.tones.len()).unwrap_or(u32::MAX),
        }
    }

    /// True for a trace, whose change builds the traces again.
    fn is_trace(self) -> bool {
        matches!(self, Self::Trace(_))
    }
}

/// One moving face the canvas shows at the Full step, as a tick sees it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MovingFace<'a> {
    /// Its module and widget.
    pub face: (u32, usize),
    /// Its newest picture from the app, if it has one.
    pub newest: Option<Newest<'a>>,
    /// The key of its still picture, from its value.
    pub key: Option<u64>,
    /// True for the face with the keyboard focus.
    pub focused: bool,
    /// True when its tile is selected.
    pub selected: bool,
    /// Its area on the canvas.
    pub area: f32,
    /// True at the Full step, where the budget holds its new pictures.
    /// At the Reduced step it takes its pictures as they come, at most
    /// once a tick.
    pub held: bool,
}

/// The moving faces' pictures as the canvas draws them: the newest the
/// budget let each draw, with the budget itself. The app hands every new
/// picture over at once; the canvas holds it here until a tick has room.
#[derive(Debug, Default)]
pub(crate) struct MovingFaces {
    /// The shared budget.
    pub budget: FrameBudget,
    /// Each face's picture as drawn, and the still key it drew with.
    drawn: HashMap<(u32, usize), (Picture, Option<u64>)>,
    /// The picture each face past the Full step last drew with, so a new
    /// one moves `version` on the next tick.
    seen: HashMap<(u32, usize), Picture>,
    /// Moves when a drawn picture changes, so the traces build again.
    version: u64,
    /// Whether any face was stepped down, as last reported.
    reported: bool,
}

impl MovingFaces {
    /// The trace `face` draws, when the budget holds one for it.
    pub fn picture(&self, face: (u32, usize)) -> Option<&crate::Trace> {
        match self.drawn.get(&face) {
            Some((Picture::Trace(trace), _)) => Some(trace),
            _ => None,
        }
    }

    /// The number line marks `face` draws, when the budget holds them.
    pub fn line(&self, face: (u32, usize)) -> Option<&crate::number_line::LineLive> {
        match self.drawn.get(&face) {
            Some((Picture::Line(line), _)) => Some(line),
            _ => None,
        }
    }

    /// The ring phases `face` draws, when the budget holds them.
    pub fn ring(&self, face: (u32, usize)) -> Option<&crate::phase_ring::RingLive> {
        match self.drawn.get(&face) {
            Some((Picture::Ring(ring), _)) => Some(ring),
            _ => None,
        }
    }

    /// Where `face`'s bar draws the transport, when the budget holds it.
    pub fn bar(&self, face: (u32, usize)) -> Option<&crate::BarLive> {
        match self.drawn.get(&face) {
            Some((Picture::Bar(bar), _)) => Some(bar),
            _ => None,
        }
    }

    /// How lit `face`'s lamp column's cells are, when the budget holds it.
    pub fn lamps(&self, face: (u32, usize)) -> Option<&crate::LampsLive> {
        match self.drawn.get(&face) {
            Some((Picture::Lamps(lamps), _)) => Some(lamps),
            _ => None,
        }
    }

    /// What `face`'s part cells show, when the budget holds it.
    pub fn parts(&self, face: (u32, usize)) -> Option<&crate::PartsLive> {
        match self.drawn.get(&face) {
            Some((Picture::Parts(parts), _)) => Some(parts),
            _ => None,
        }
    }

    /// What `face`'s voice cells show, when the budget holds it.
    pub fn voices(&self, face: (u32, usize)) -> Option<&crate::VoicesLive> {
        match self.drawn.get(&face) {
            Some((Picture::Voices(voices), _)) => Some(voices),
            _ => None,
        }
    }

    /// Where `face`'s taps face draws its running edge, when the budget
    /// holds it.
    pub fn taps(&self, face: (u32, usize)) -> Option<&crate::TapsLive> {
        match self.drawn.get(&face) {
            Some((Picture::Taps(taps), _)) => Some(taps),
            _ => None,
        }
    }

    /// Where `face`'s transfer face draws its input, when the budget holds
    /// it.
    pub fn transfer(&self, face: (u32, usize)) -> Option<&crate::TransferLive> {
        match self.drawn.get(&face) {
            Some((Picture::Transfer(transfer), _)) => Some(transfer),
            _ => None,
        }
    }

    /// What `face`'s slice face draws, when the budget holds it.
    pub fn slice(&self, face: (u32, usize)) -> Option<&crate::SliceLive> {
        match self.drawn.get(&face) {
            Some((Picture::Slice(slice), _)) => Some(slice),
            _ => None,
        }
    }

    /// The tones `face`'s stems face draws, when the budget holds them.
    pub fn stems(&self, face: (u32, usize)) -> Option<&crate::StemsLive> {
        match self.drawn.get(&face) {
            Some((Picture::Stems(stems), _)) => Some(stems),
            _ => None,
        }
    }

    /// The voice `face`'s contour draws, when the budget holds it.
    pub fn contour(&self, face: (u32, usize)) -> Option<&crate::ContourLive> {
        match self.drawn.get(&face) {
            Some((Picture::Contour(contour), _)) => Some(contour),
            _ => None,
        }
    }

    /// The swing `face` draws, when the budget holds it.
    pub fn body(&self, face: (u32, usize)) -> Option<&crate::BodyLive> {
        match self.drawn.get(&face) {
            Some((Picture::Body(body), _)) => Some(body),
            _ => None,
        }
    }

    /// True when `face` draws `newest` already.
    fn draws(&self, face: (u32, usize), newest: Newest<'_>) -> bool {
        self.drawn.get(&face).is_some_and(|(drawn, _)| newest.is(drawn))
    }

    /// Moves whenever a drawn picture changes.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// True for a face the budget stepped down.
    pub fn is_simplified(&self, face: (u32, usize)) -> bool {
        self.budget.pace(face) != Pace::Full
    }

    /// True while a tick has work: a face has a newer picture than it
    /// draws, or a face is stepped down and may step back up.
    pub fn waiting(&self, faces: &[MovingFace<'_>]) -> bool {
        faces.iter().any(|face| {
            if face.held {
                self.is_simplified(face.face) || face.newest.is_some_and(|newest| !self.draws(face.face, newest))
            } else {
                self.unseen(face)
            }
        })
    }

    /// True for a face past the Full step whose newest picture differs
    /// from the one it last drew with.
    fn unseen(&self, face: &MovingFace<'_>) -> bool {
        face.newest
            .is_some_and(|newest| !self.seen.get(&face.face).is_some_and(|seen| newest.is(seen)))
    }

    /// Forgets every face, as when motion is reduced and each face shows
    /// its snapshot as it comes.
    /// Gives `false` when a face was reported stepped down, so the status
    /// note goes.
    pub fn clear(&mut self) -> Option<bool> {
        if !self.drawn.is_empty() || !self.seen.is_empty() {
            self.drawn.clear();
            self.seen.clear();
            self.version += 1;
        }
        self.budget.retain(|_| false);
        self.report()
    }

    /// Whether any face is stepped down, when that differs from what was
    /// last reported.
    fn report(&mut self) -> Option<bool> {
        let simplified = self.budget.simplified().next().is_some();
        (simplified != self.reported).then(|| {
            self.reported = simplified;
            simplified
        })
    }

    /// Runs a tick at `now` if one is due and has work: each held face
    /// with a newer picture, and each stepped-down face, is a candidate,
    /// and those the budget lets draw take their newest picture. A face
    /// past the Full step takes its newest picture as it comes, so a new
    /// one only moves the version. Faces not in `faces` are forgotten.
    /// Gives whether a picture changed, and the new "any face stepped
    /// down" when it changed.
    pub fn tick(&mut self, now: Instant, faces: &[MovingFace<'_>]) -> (bool, Option<bool>) {
        let held: Vec<(u32, usize)> = faces.iter().filter(|f| f.held).map(|f| f.face).collect();
        let passing: Vec<(u32, usize)> = faces.iter().filter(|f| !f.held).map(|f| f.face).collect();
        self.drawn.retain(|face, _| held.contains(face));
        self.seen.retain(|face, _| passing.contains(face));
        self.budget.retain(|face| held.contains(&face));
        // A stepped-down face that left, as one deleted or zoomed past the
        // Full step, takes its mark with it.
        if !self.waiting(faces) || !self.budget.due(now) {
            let report = self.report();
            return (report.is_some(), report);
        }
        let candidates: Vec<Candidate> = faces
            .iter()
            .filter(|face| face.held)
            .filter_map(|face| {
                let newest = face.newest?;
                let drawn = self.drawn.get(&face.face);
                let fresh = drawn.is_none_or(|(picture, _)| !newest.is(picture));
                (fresh || self.is_simplified(face.face)).then(|| Candidate {
                    face: face.face,
                    units: newest.units(),
                    fresh,
                    focused: face.focused,
                    selected: face.selected,
                    area: face.area,
                    changed: drawn.is_none_or(|(_, key)| *key != face.key),
                })
            })
            .collect();
        let granted = self.budget.tick(now, &candidates);
        // A new trace builds the traces again; new marks only draw.
        let mut traces = false;
        for face in &granted {
            if let Some((newest, key)) = faces
                .iter()
                .find(|f| f.face == *face)
                .and_then(|f| f.newest.map(|n| (n, f.key)))
            {
                traces |= newest.is_trace();
                self.drawn.insert(*face, (newest.owned(), key));
            }
        }
        // Past the Full step a new picture draws on this tick, at most once
        // a tick.
        let mut passed = false;
        for face in faces.iter().filter(|face| !face.held) {
            if let Some(newest) = face.newest.filter(|_| self.unseen(face)) {
                traces |= newest.is_trace();
                self.seen.insert(face.face, newest.owned());
                passed = true;
            }
        }
        let changed = !granted.is_empty() || passed;
        if traces {
            self.version += 1;
        }
        let report = self.report();
        (changed || report.is_some(), report)
    }
}

#[cfg(test)]
mod tests;
