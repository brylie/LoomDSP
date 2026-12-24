//! The drums of `kudelma-dsp`, in the lab: timpani, tom, bass drum, snare drum,
//! frame drum, and hand drum.

use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::skins::{Instrument as Drum, Settings, Skin};

const HARDNESS: &str = "Stick (0 % is soft felt, 100 % is wood)";

/// The controls of a drum.
const fn controls(name: &'static str, drum: Drum) -> [Control; 5] {
    let (hardness, place) = (100.0 * drum.usual_hardness(), 100.0 * drum.usual_place());
    [
        Control::new("hardness", name, "%", [0.0, 100.0], hardness),
        Control::new(
            "place",
            "Place (0 % is the rim, 100 % is the middle)",
            "%",
            [0.0, 100.0],
            place,
        ),
        Control::new("drop", "Pitch drop", "x", [0.0, 3.0], 1.0),
        Control::new("ring", "Ring", "x", [0.2, 3.0], 1.0).ratio(),
        Control::new("damp", "Hand on the skin", "%", [0.0, 100.0], 0.0),
    ]
}

const TIMPANI_CONTROLS: [Control; 5] = controls(HARDNESS, Drum::Timpani);
const TOM_CONTROLS: [Control; 5] = controls(HARDNESS, Drum::Tom);
const BASS_DRUM_CONTROLS: [Control; 5] = controls(HARDNESS, Drum::BassDrum);
const SNARE_DRUM_CONTROLS: [Control; 7] = {
    let [a, b, c, d, e] = controls(HARDNESS, Drum::SnareDrum);
    [
        a,
        b,
        c,
        d,
        e,
        Control::new("snares", "Snares", "%", [0.0, 100.0], 60.0),
        Control::new("tension", "How tight the snares are", "%", [0.0, 100.0], 40.0),
    ]
};
const BEATER: &str = "Beater (0 % is soft felt, 100 % is hard plastic)";
const KICK_DRUM_CONTROLS: [Control; 5] = controls(BEATER, Drum::KickDrum);
const HAND: &str = "Hand (0 % is the palm, 100 % is the fingers)";
const FRAME_DRUM_CONTROLS: [Control; 5] = controls(HAND, Drum::FrameDrum);
const HAND_DRUM_CONTROLS: [Control; 5] = controls(HAND, Drum::HandDrum);

/// One line of the catalogue. The last number is when the pitch has settled, in
/// seconds.
macro_rules! entry {
    ($id:literal, $name:literal, $pitches:expr, $controls:ident, $kind:expr, $settled:literal, $source:literal) => {
        entry!($id, $name, $pitches, $controls, $kind, Tuned::Falls($settled), $source)
    };
    ($id:literal, $name:literal, $pitches:expr, $controls:ident, $kind:expr, $tuned:expr, $source:literal) => {
        Entry {
            id: $id,
            name: $name,
            sketch: false,
            source: $source,
            struck: true,
            pitches: &$pitches,
            tuned: $tuned,
            controls: &$controls,
            make: |rate| Box::new(Played::new($kind, rate)),
        }
    };
}

/// The timpani's line in the catalogue: from a large drum's lowest note to a
/// small one's highest.
pub const TIMPANI_ENTRY: Entry = entry!(
    "timpani",
    "Timpani",
    [65.41, 87.31, 116.54, 146.83, 174.61],
    TIMPANI_CONTROLS,
    Drum::Timpani,
    0.3,
    "Modal synthesis of a skin (P. M. Morse, 1948) with measured modes: R. Christian et al., 1984, in A. M. Packer, MSc, Durham, 1993"
);
/// The tom's.
pub const TOM_ENTRY: Entry = entry!(
    "tom",
    "Tom",
    [73.42, 98.0, 130.81, 174.61],
    TOM_CONTROLS,
    Drum::Tom,
    0.5,
    "Modal synthesis of a skin (P. M. Morse, 1948) with measured modes: J. Gärder, MSc, Chalmers, 2005; fall of pitch from S. Dahl, TMH-QPSR 38(1), 1997"
);
/// The bass drum's.
pub const BASS_DRUM_ENTRY: Entry = entry!(
    "bass-drum",
    "Bass drum",
    [36.71, 41.2, 49.0, 61.74],
    BASS_DRUM_CONTROLS,
    Drum::BassDrum,
    2.5,
    "Modal synthesis of a skin (P. M. Morse, 1948) with measured modes and fall of pitch: H. Fletcher and I. G. Bassett, JASA 64, 1978"
);
/// The snare drum's.
pub const SNARE_DRUM_ENTRY: Entry = entry!(
    "snare-drum",
    "Snare drum",
    [146.83, 185.0, 220.0, 261.63],
    SNARE_DRUM_CONTROLS,
    Drum::SnareDrum,
    Tuned::Muted(0.08, "snares"),
    "Modal synthesis of a skin (P. M. Morse, 1948) with measured modes: T. D. Rossing, Physics Today, March 1992; wires with a threshold, as T. D. Rossing describes them, 2000"
);
/// The frame drum's.
pub const FRAME_DRUM_ENTRY: Entry = entry!(
    "frame-drum",
    "Frame drum",
    [110.0, 146.83, 174.61, 220.0],
    FRAME_DRUM_CONTROLS,
    Drum::FrameDrum,
    0.3,
    "Modal synthesis of a skin (P. M. Morse, 1948) with measured modes: G. Tronel, University of Illinois, 2010"
);
/// The hand drum's.
pub const HAND_DRUM_ENTRY: Entry = entry!(
    "hand-drum",
    "Hand drum",
    [220.0, 293.66, 349.23, 440.0],
    HAND_DRUM_CONTROLS,
    Drum::HandDrum,
    0.2,
    "Modal synthesis of a skin (P. M. Morse, 1948) with measured modes: K. Sørensen, University of Illinois, 2009; the shell's tone from T. D. Rossing, Acoust. Sci. & Tech. 22(3), 2001"
);

/// The kick drum's.
pub const KICK_DRUM_ENTRY: Entry = entry!(
    "kick-drum",
    "Kick drum",
    [49.0, 55.0, 61.74, 73.42],
    KICK_DRUM_CONTROLS,
    Drum::KickDrum,
    0.3,
    "Modal synthesis of a skin (P. M. Morse, 1948) with two skins and the air between them: T. D. Rossing, Physics Today, March 1992; levels and rings fit to the kick of Karoryfer Big Rusty Drums"
);

/// The seed for the snare wires or the upper ring of the bass drum.
const SEED: u32 = 88_172_645;

/// One drum, played by the lab.
struct Played {
    skin: Skin,
    /// What it is told, kept from one sample to the next.
    settings: Settings,
}

impl Played {
    /// A drum at rest.
    fn new(drum: Drum, rate: f32) -> Self {
        Self {
            skin: Skin::new(rate, SEED),
            settings: Settings::usual(drum, drum.usual_hz()),
        }
    }
}

impl Instrument for Played {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        let [hardness, place, drop, ring, damp] = play.settings();
        self.settings = Settings {
            hz: play.hz,
            hardness: hardness / 100.0,
            place: place / 100.0,
            drop,
            ring,
            damp: damp / 100.0,
            ..self.settings
        };
        if let Some([snares, tension]) = play.controls.get(5..) {
            self.settings.snares = snares / 100.0;
            self.settings.tension = tension / 100.0;
        }
        self.skin.tick(&self.settings, play.strike.then_some(play.velocity))
    }

    fn bytes(&self) -> usize {
        size_of::<Self>()
    }
}

#[cfg(test)]
mod tests;
