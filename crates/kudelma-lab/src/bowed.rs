//! The bowed strings of `kudelma-dsp`, in the lab: violin, viola, cello, double bass,
//! viola da gamba, and erhu, and sections of the first four.

use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::bowed::section::{self, MOST, SEEDS, Section};
use kudelma_dsp::bowed::{self, Bowed, Instrument as Which, Settings, Technique};

/// Where the methods come from.
const SOURCE: &str = "Stick-slip friction between two travelling waves: M. E. McIntyre, R. T. Schumacher, and J. Woodhouse, JASA 74(5), 1983; friction and the start: K. Guettler, Acta Acustica 88, 2002; friction that lags: A. Ruina, J. Geophys. Res. 88, 1983; weight: J. C. Schelleng, JASA 53(1), 1973. The body is a tone filter after the string, of the peaking and cut filters in R. Bristow-Johnson's Audio EQ Cookbook";

/// The settings that every instrument here has.
const CONTROLS: [Control; 9] = [
    Control::new("speed", "Bow speed (0 is still)", "m/s", [-0.6, 0.6], 0.2),
    Control::new(
        "weight",
        "Bow weight, of the most the string bears",
        "%",
        [8.0, 150.0],
        40.0,
    )
    .ratio(),
    Control::new("place", "Distance from the bridge", "%", [4.0, 25.0], 10.0),
    Control::new("arm", "Place of the arm: moving it bows", "%", [-100.0, 100.0], 0.0),
    Control::choice("bow", "Bow", &["Endless", "Turns at its end"]),
    Control::new("body", "Body", "%", [0.0, 100.0], 80.0),
    Control::choice(
        "technique",
        "Technique, from the next note",
        &[
            "Détaché",
            "Legato",
            "Martelé",
            "Staccato",
            "Spiccato",
            "Tremolo",
            "Harmonic",
            "High harmonic",
            "Pizzicato",
        ],
    ),
    Control::new("mute", "Mute on the bridge", "%", [0.0, 100.0], 0.0),
    Control::new("hair", "Roughness of the hair", "%", [0.0, 100.0], 40.0),
];

/// One line of the catalogue.
macro_rules! entry {
    ($id:literal, $name:literal, $pitches:expr, $kind:ident) => {
        Entry {
            id: $id,
            name: $name,
            sketch: false,
            source: SOURCE,
            struck: false,
            pitches: &$pitches,
            tuned: Tuned::Repeats,
            controls: &CONTROLS,
            make: |rate| Box::new(One::new(Which::$kind, rate)),
        }
    };
}

/// The violin's line in the catalogue: G3 to C7.
pub const VIOLIN_ENTRY: Entry = entry!(
    "violin",
    "Violin",
    [196.0, 293.66, 440.0, 659.26, 880.0, 1318.51, 2093.0],
    Violin
);
/// The viola's: C3 to A5.
pub const VIOLA_ENTRY: Entry = entry!(
    "viola",
    "Viola",
    [130.81, 196.0, 261.63, 293.66, 440.0, 659.26, 880.0],
    Viola
);
/// The cello's: C2 to A5.
pub const CELLO_ENTRY: Entry = entry!(
    "cello",
    "Cello",
    [65.41, 98.0, 146.83, 220.0, 261.63, 440.0, 880.0],
    Cello
);
/// The double bass's: E1 to G4.
pub const BASS_ENTRY: Entry = entry!(
    "double-bass",
    "Double bass",
    [41.2, 55.0, 73.42, 98.0, 146.83, 261.63, 392.0],
    DoubleBass
);

/// The bass viola da gamba's: D2 to A4. It has six gut strings, tuned D2, G2, C3,
/// E3, A3, and D4.
pub const GAMBA_ENTRY: Entry = entry!(
    "viola-da-gamba",
    "Viola da gamba",
    [73.42, 98.0, 130.81, 164.81, 220.0, 293.66, 440.0],
    ViolaDaGamba
);
/// The erhu's (二胡): D4 to D7. Its inner string is tuned to D4 and its outer one
/// to A4.
pub const ERHU_ENTRY: Entry = entry!(
    "erhu",
    "Erhu",
    [293.66, 369.99, 440.0, 587.33, 880.0, 1174.66, 1760.0],
    Erhu
);

/// How many may play, by the choice in the list.
const PLAYERS: [usize; 6] = [2, 3, 4, 6, 8, 12];

/// The settings of one player, then the section's own. Eight play unless told
/// otherwise.
const SECTION_CONTROLS: [Control; OWN + 5] = [
    CONTROLS[0],
    CONTROLS[1],
    CONTROLS[2],
    CONTROLS[3],
    CONTROLS[4],
    CONTROLS[5],
    CONTROLS[6],
    CONTROLS[7],
    CONTROLS[8],
    Control {
        default: 4.0,
        ..Control::choice(
            "players",
            "Players",
            &["Two", "Three", "Four", "Six", "Eight", "Twelve"],
        )
    },
    Control::new("differ", "How much the players differ", "%", [0.0, 100.0], 50.0),
    Control::new("vibrato", "Vibrato", "cents", [0.0, 50.0], 12.0),
    Control::new("wander", "How far each player drifts", "%", [0.0, 100.0], 100.0),
    Control::new("lean", "How softly a slow Legato note begins", "%", [0.0, 100.0], 100.0),
];

/// How many settings one player has.
const OWN: usize = CONTROLS.len();

/// One section's line in the catalogue.
macro_rules! section {
    ($id:literal, $name:literal, $one:ident, $kind:ident) => {
        Entry {
            id: $id,
            name: $name,
            sketch: false,
            source: SOURCE,
            struck: false,
            pitches: $one.pitches,
            tuned: Tuned::Repeats,
            controls: &SECTION_CONTROLS,
            make: |rate| Box::new(Many::new(Which::$kind, rate)),
        }
    };
}

/// The violins' line in the catalogue.
pub const VIOLINS_ENTRY: Entry = section!("violins", "Violin section", VIOLIN_ENTRY, Violin);
/// The violas'.
pub const VIOLAS_ENTRY: Entry = section!("violas", "Viola section", VIOLA_ENTRY, Viola);
/// The cellos'.
pub const CELLOS_ENTRY: Entry = section!("cellos", "Cello section", CELLO_ENTRY, Cello);
/// The double basses'.
pub const BASSES_ENTRY: Entry = section!("double-basses", "Double bass section", BASS_ENTRY, DoubleBass);

/// The seed of the hair's noise in the lab.
const SEED: u32 = 0x7669_6f6c;

/// The seeds of a section in the lab.
const SECTION_SEEDS: [u32; SEEDS] = {
    let mut seeds = [SEED; SEEDS];
    let mut lane = 0;
    while lane < SEEDS {
        seeds[lane] += lane as u32;
        lane += 1;
    }
    seeds
};

/// A percentage as a share of 1.
fn share(percent: f32) -> f32 {
    percent / 100.0
}

/// What a player of `which` is told by the lab's controls, and where the arm is.
fn told(which: Which, controls: &[f32; OWN]) -> (Settings, f32) {
    let &[speed, weight, place, arm, turns, body, technique, mute, hair] = controls;
    let settings = Settings {
        instrument: which,
        technique: Technique::ALL[(technique as usize).min(Technique::ALL.len() - 1)],
        speed,
        weight: share(weight),
        place: share(place),
        turns: turns >= 0.5,
        body: share(body),
        mute: share(mute),
        hair: share(hair),
        // The lab measures still notes, so the hand stays still.
        vibrato: 0.0,
    };
    (settings, share(arm))
}

/// What the lab plays in one sample. The lab makes a soft note quieter by
/// itself, so every note is a full one.
fn played(play: &Play<'_>, arm: f32) -> bowed::Play {
    bowed::Play {
        hz: play.hz,
        gate: play.gate,
        strike: play.strike.then_some(1.0),
        arm,
    }
}

/// One player, played by the lab.
struct One {
    bowed: Bowed,
    which: Which,
}

impl One {
    /// A still instrument.
    fn new(which: Which, rate: f32) -> Self {
        Self {
            bowed: Bowed::new(rate, SEED),
            which,
        }
    }
}

impl Instrument for One {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        let (settings, arm) = told(self.which, &play.settings());
        self.bowed.tick(&settings, played(play, arm))
    }

    fn bytes(&self) -> usize {
        size_of::<Self>() + self.bowed.heap_bytes()
    }
}

/// A section, played by the lab.
struct Many {
    section: Section,
    which: Which,
}

impl Many {
    /// A silent section.
    fn new(which: Which, rate: f32) -> Self {
        Self {
            section: Section::new(rate, &SECTION_SEEDS),
            which,
        }
    }
}

impl Instrument for Many {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        let Some((own, &[count, differ, vibrato, wander, lean])) = play.controls.split_first_chunk::<OWN>() else {
            return 0.0;
        };
        let (each, arm) = told(self.which, own);
        let settings = section::Settings {
            each,
            players: PLAYERS[(count as usize).min(PLAYERS.len() - 1)],
            difference: share(differ),
            vibrato,
            wander: share(wander),
            lean: share(lean),
        };
        self.section.tick(&settings, played(play, arm))
    }

    fn voices(&self) -> usize {
        MOST
    }

    fn bytes(&self) -> usize {
        size_of::<Self>() + self.section.heap_bytes()
    }
}

#[cfg(test)]
mod tests;
