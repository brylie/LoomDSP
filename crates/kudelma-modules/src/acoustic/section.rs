//! `core.acoustic.string-section` (MT-ACOUS-03): up to twelve bowed strings that
//! play one part. Spec: `docs/design/bowed-string.md`. The algorithm is
//! [`kudelma_dsp::bowed::section`]; this module adds ports, parameters, and guards.

use kudelma_core::{
    BodyShape, BodyWords, FaceDraw, FaceKind, FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortIo, ProcessContext, Widget, param_index,
};
use kudelma_dsp::bowed::section::{SEEDS, Section, Settings};

use super::bowing::{self, CONTROLS, DISPLAYS, INPUTS, OUT, PLAYER, Player, share, starts};
use super::{GLIDE, Knobs, OCTAVE, bounded};
use crate::osc::stream_channel;
use crate::rand::{Streams, seed_from, seed_param};

/// How many play, by the choice of Players.
const COUNTS: [u8; 6] = [2, 3, 4, 6, 8, 12];

/// How many play in choice `value` of Players.
#[inline]
fn count_of(value: f32) -> u8 {
    COUNTS[(value.round() as usize).min(COUNTS.len() - 1)]
}

/// The corner's words: what a player most needs to know now, or how many play.
fn words(params: &[f32]) -> BodyWords {
    match bowing::words(params) {
        // A section's bows are endless as a rule, so that is no news.
        BodyWords::Time("Bow") | BodyWords::Says("Endless") => {
            BodyWords::Counts(count_of(params[StringSection::PLAYERS]), "players")
        }
        words => words,
    }
}

/// The face's rows from the top, by each instrument's lowest note: the
/// choices of Instrument, Erhu, Violin, Viola, Viola da gamba, Cello and Double
/// bass (bowed-string.md, Face).
const ROWS: [usize; 6] = [5, 0, 1, 4, 2, 3];

/// The rows' names, as the choices of Instrument name them.
static ROW_NAMES: [&str; 6] = ["Erhu", "Violin", "Viola", "Viola da gamba", "Cello", "Double bass"];

/// The six strings, the one in use drawn whole with a bow across it for each
/// player.
fn shape(params: &[f32]) -> BodyShape {
    let BodyShape::Bowed { bows, weight, turns } = bowing::shape(params, count_of(params[StringSection::PLAYERS]))
    else {
        return BodyShape::Bar;
    };
    let instrument = params[bowing::INSTRUMENT].round() as usize;
    BodyShape::Section {
        rows: &ROW_NAMES,
        chosen: ROWS.iter().position(|&choice| choice == instrument).unwrap_or(0) as u8,
        bows,
        weight,
        turns,
    }
}

/// The strings, and a bow across the one in use for each player
/// (bowed-string.md, Face).
static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Body,
    handles: &[Handle::along("position")],
    reads: &["swing", "lasts", "bow_used"],
    mode: Some("instrument"),
    draws: FaceDraw::Body {
        shape,
        place: |params| params[bowing::POSITION],
        glow: None,
        swing: "swing",
        rings: "lasts",
        rattle: None,
        moves: Some("bow_used"),
        hardness: None,
        words,
        tones: None,
    },
};

/// The controls: each player's, and the section's.
const PARAMS: [ParamSpec; CONTROLS + 7] = {
    let [a, b, c, d, e, f, g, h, i] = PLAYER;
    // The players of a section turn their bows at moments of their own, so that no
    // turn is heard. An endless bow is what that sounds like.
    assert!(bowing::BOW_LENGTH == 5);
    let f = ParamSpec { default: 0.0, ..f };
    let players = ParamSpec {
        name: "players",
        label: "Players",
        description: "How many play. Each one is a whole instrument, so twelve cost six times as much as two.",
        min: 0.0,
        max: 5.0,
        default: 4.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["2", "3", "4", "6", "8", "12"]);
    let difference = share(
        "difference",
        "Difference",
        "How much the players differ in tuning, time, bow, and body.",
        0.5,
    );
    let vibrato = ParamSpec {
        name: "vibrato",
        label: "Vibrato",
        description: "How far each player's hand rocks, at a speed of their own.",
        min: 0.0,
        max: 50.0,
        default: 12.0,
        unit: "cents",
        options: ParamOptions::DEFAULT,
    }
    .smooth(GLIDE);
    let wander = share(
        "wander",
        "Wander",
        "How far each player's bow and pitch drift, slowly, inside a held note. At 0 they hold still.",
        1.0,
    );
    let lean = share(
        "lean",
        "Lean",
        "How softly a slow Legato note begins: the bow starts slower and lighter, and the players come in further apart. \
         A note soon after the last does not lean. Tip: each voice hears only its own notes, so for quick runs \
         over several voices assign Velocity to Lean with a negative depth: a hard key then starts at once.",
        1.0,
    );
    let seed = seed_param(
        "Picks the hands and the hair of the players. The same seed gives the same players. New ones start with the next note, or the arm's next stroke.",
    );
    [
        a,
        b,
        c,
        d,
        e,
        f,
        g,
        h,
        i,
        players,
        difference,
        vibrato,
        wander,
        lean,
        seed,
        OCTAVE,
    ]
};

/// `core.acoustic.string-section` (MT-ACOUS-03): two to twelve players for each
/// voice.
pub static STRING_SECTION: ModuleDescriptor = ModuleDescriptor {
    id: "core.acoustic.string-section",
    version: 1,
    name: "String Section",
    category: "Acoustic",
    family: kudelma_core::Family::Sources,
    description: "Two to twelve bowed strings that play one part, each a whole instrument with a player of its own. \
                  Each player costs as much as the first.",
    inputs: &INPUTS,
    outputs: &[OUT],
    params: &PARAMS,
    role: ModuleRole::Dsp(|config| Box::new(StringSection::new(config))),
    panel: Panel::new(
        22,
        16,
        &[
            // One unit higher than a Bowed String's, so the six rows have room.
            Widget::face(0, 0, 22, 7, &FACE),
            Widget::select(0, 7, "instrument").wide(8),
            Widget::select(8, 7, "technique").wide(8),
            Widget::two_way(16, 7, "bow_length"),
            Widget::knob(2, 10, "speed"),
            Widget::knob(5, 10, "weight"),
            Widget::knob(8, 10, "position"),
            Widget::knob(11, 10, "hair"),
            Widget::knob(14, 10, "body"),
            Widget::knob(17, 10, "mute"),
            Widget::select(0, 13, "players").wide(4),
            Widget::knob(5, 13, "difference"),
            // Its value has a long unit, so it stands inside the row.
            Widget::knob(8, 13, "vibrato"),
            Widget::knob(11, 13, "wander"),
            Widget::knob(14, 13, "lean"),
            Widget::number(17, 13, "seed").wide(5),
        ],
    ),
    displays: &DISPLAYS,
    data: &[],
    roles: &[],
};

/// The player's controls come first, so their indexes are right here too.
const _: () = assert!(StringSection::PLAYERS == CONTROLS, "the player's controls come first");

/// String Section's streams: a lane that picks the people, and one for the noise of
/// each one's hair.
pub(crate) const SECTION_STREAMS: Streams = Streams::of(&STRING_SECTION, SEEDS as u32);

/// The players' seed words for `seed` on the copy at `channel`.
fn words_for(seed: u32, channel: usize) -> [u32; SEEDS] {
    core::array::from_fn(|lane| SECTION_STREAMS.word(seed, channel, lane as u32))
}

/// State for `core.acoustic.string-section`.
struct StringSection {
    section: Section,
    player: Player,
    players: f32,
    /// Difference, Vibrato, Wander, and Lean.
    knobs: Knobs<4>,
    /// The knob's seed, the seed in use, and the copy it was taken for.
    seed: u32,
    active: u32,
    channel: usize,
}

impl StringSection {
    const PLAYERS: usize = param_index!(STRING_SECTION, "players");
    const DIFFERENCE: usize = param_index!(STRING_SECTION, "difference");
    const VIBRATO: usize = param_index!(STRING_SECTION, "vibrato");
    const WANDER: usize = param_index!(STRING_SECTION, "wander");
    const LEAN: usize = param_index!(STRING_SECTION, "lean");
    const SEED: usize = param_index!(STRING_SECTION, "seed");
    const OCTAVE: usize = param_index!(STRING_SECTION, "octave");

    /// A section at rest, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let default = |i: usize| STRING_SECTION.params[i].default;
        let seed = default(Self::SEED) as u32;
        Self {
            section: Section::new(config.sample_rate, &words_for(seed, 0)),
            player: Player::new(config.sample_rate),
            players: default(Self::PLAYERS),
            knobs: Knobs::new(
                STRING_SECTION.params,
                [Self::DIFFERENCE, Self::VIBRATO, Self::WANDER, Self::LEAN],
                config.sample_rate,
            ),
            seed,
            active: seed,
            channel: 0,
        }
    }

    /// Draws the players again from `seed`, at the start of a note. What rings goes on.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.section.reseed(&words_for(seed, self.channel));
    }
}

impl Module for StringSection {
    /// Takes the running state of another instance, with the waves on its strings
    /// (ADR-0022). They are copied into this one's, so nothing is allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if !self.section.copy_from(&other.section) {
            return false;
        }
        self.player = other.player;
        self.players = other.players;
        self.knobs = other.knobs;
        self.seed = other.seed;
        self.active = other.active;
        self.channel = other.channel;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.reseed(self.active);
        }
        let params = core::array::from_fn(|index| io.param(index));
        let [players, difference, vibrato, wander, lean] =
            [Self::PLAYERS, Self::DIFFERENCE, Self::VIBRATO, Self::WANDER, Self::LEAN].map(|index| io.param(index));
        let seed = io.param(Self::SEED);
        let octave = io.param(Self::OCTAVE);
        let (inputs, [out]) = io.split::<{ INPUTS.len() }, 1>();
        let read = |index: usize, value: f32| bounded(&STRING_SECTION.params[index], value);
        for (i, out) in out.iter_mut().enumerate() {
            let next = seed.map_or(i, self.seed, seed_from);
            let (each, play) = self.player.tick(i, &params, &octave, &inputs);
            if next != self.active && (self.section.is_new() || starts(&play, self.section.leader())) {
                self.reseed(next);
            }
            let [own_difference, own_vibrato, own_wander, own_lean] = self.knobs.tick();
            let settings = Settings {
                each,
                players: usize::from(count_of(read(Self::PLAYERS, players.at_or(i, self.players)))),
                difference: read(Self::DIFFERENCE, difference.at_or(i, own_difference)),
                vibrato: read(Self::VIBRATO, vibrato.at_or(i, own_vibrato)),
                wander: read(Self::WANDER, wander.at_or(i, own_wander)),
                lean: read(Self::LEAN, lean.at_or(i, own_lean)),
            };
            *out = self.section.tick(&settings, play);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let value = bounded(&STRING_SECTION.params[index], value);
        match index {
            Self::PLAYERS => self.players = value,
            Self::SEED => self.seed = seed_from(value),
            Self::OCTAVE => self.player.set_octave(value),
            _ => {
                if !self.knobs.set(index, value) {
                    self.player.set(index, value);
                }
            }
        }
    }

    /// The knobs report their glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        self.knobs.gliding(index).or_else(|| self.player.glide(index))
    }

    /// The first player stands for all: how wide the string swings, how long a bow
    /// lasts, and how much of it is used.
    fn displays(&self, values: &mut [f32]) {
        let first = self.section.leader();
        self.player.displays(first.swing(), first.used(), values);
    }

    /// At rest, with every control at its target, and the players from their start
    /// (live patching spec, rule 7).
    fn reset(&mut self) {
        self.active = self.seed;
        self.section.reset(&words_for(self.active, self.channel));
        self.player.reset();
        self.knobs.settle();
    }
}

#[cfg(test)]
mod tests;
