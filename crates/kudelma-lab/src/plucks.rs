//! The plucked strings of `kudelma-dsp`, in the lab: nylon-string guitar, harp,
//! steel-string guitar, lute, koto, and kora.

use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::plucks::{Instrument as Plucker, Plucked, Settings, Technique};

/// The controls of every plucked string.
const fn controls(kind: Plucker) -> [Control; 7] {
    let (hardness, place) = (100.0 * kind.usual_hardness(), 100.0 * kind.usual_place());
    let mut rings = Control::choice("let-ring", "Let ring", &["Off", "On"]);
    if kind.rings_on() {
        rings.default = 1.0;
    }
    [
        Control::new(
            "hardness",
            "Pluck (0 % is flesh, 100 % is a pick)",
            "%",
            [0.0, 100.0],
            hardness,
        ),
        Control::new("place", "Distance from the bridge", "%", [3.0, 50.0], place),
        Control::new("ring", "Ring", "x", [0.1, 3.0], 1.0).ratio(),
        Control::new("damp", "Hand on the strings", "%", [0.0, 100.0], 0.0),
        Control::new("body", "Body", "%", [0.0, 100.0], 75.0),
        Control::choice("technique", "Technique", &["Normal", "Harmonic", "Snap"]),
        rings,
    ]
}

const GUITAR_CONTROLS: [Control; 7] = controls(Plucker::NylonGuitar);
const HARP_CONTROLS: [Control; 7] = controls(Plucker::Harp);
const STEEL_CONTROLS: [Control; 7] = controls(Plucker::SteelGuitar);
const LUTE_CONTROLS: [Control; 7] = controls(Plucker::Lute);
const KOTO_CONTROLS: [Control; 7] = controls(Plucker::Koto);
const KORA_CONTROLS: [Control; 7] = controls(Plucker::Kora);

/// The method behind every string.
const SOURCE: &str = "Digital waveguide (K. Karplus and A. Strong, and D. A. Jaffe and J. O. Smith, Computer Music Journal 7(2), 1983) with the losses of J. Woodhouse, Acta Acustica 90, 2004, two directions after G. Weinreich, JASA 62(6), 1977, and the body's answer in the pluck (commuted synthesis, J. O. Smith, ICMC, 1993)";

/// One line of the catalogue.
macro_rules! entry {
    ($id:literal, $name:literal, $pitches:expr, $controls:ident, $kind:expr) => {
        Entry {
            id: $id,
            name: $name,
            sketch: false,
            source: SOURCE,
            struck: true,
            pitches: &$pitches,
            tuned: Tuned::Partial(1.0),
            controls: &$controls,
            make: |rate| Box::new(Played::new($kind, rate)),
        }
    };
}

/// The nylon-string guitar's line in the catalogue: E2 to B5.
pub const GUITAR_ENTRY: Entry = entry!(
    "nylon-guitar",
    "Nylon-string guitar",
    [82.41, 110.0, 146.83, 220.0, 329.63, 493.88, 987.77],
    GUITAR_CONTROLS,
    Plucker::NylonGuitar
);
/// The harp's: C2 to G7.
pub const HARP_ENTRY: Entry = entry!(
    "harp",
    "Harp",
    [65.41, 130.81, 261.63, 523.25, 1046.5, 2093.0, 3136.0],
    HARP_CONTROLS,
    Plucker::Harp
);
/// The steel-string guitar's: E2 to B5.
pub const STEEL_ENTRY: Entry = entry!(
    "steel-guitar",
    "Steel-string guitar",
    [82.41, 110.0, 146.83, 220.0, 329.63, 493.88, 987.77],
    STEEL_CONTROLS,
    Plucker::SteelGuitar
);
/// The lute's: G2 to G5.
pub const LUTE_ENTRY: Entry = entry!(
    "lute",
    "Lute",
    [98.0, 146.83, 220.0, 392.0, 783.99],
    LUTE_CONTROLS,
    Plucker::Lute
);
/// The koto's: D3 to A5.
pub const KOTO_ENTRY: Entry = entry!(
    "koto",
    "Koto",
    [146.83, 196.0, 293.66, 440.0, 880.0],
    KOTO_CONTROLS,
    Plucker::Koto
);
/// The kora's: F2 to A5.
pub const KORA_ENTRY: Entry = entry!(
    "kora",
    "Kora",
    [87.31, 130.81, 174.61, 349.23, 587.33, 880.0],
    KORA_CONTROLS,
    Plucker::Kora
);

/// One plucked string, played by the lab.
struct Played {
    string: Plucked,
    /// Which instrument it is.
    instrument: Plucker,
}

impl Played {
    /// A still string.
    fn new(instrument: Plucker, rate: f32) -> Self {
        Self {
            string: Plucked::new(rate),
            instrument,
        }
    }
}

impl Instrument for Played {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        let [hardness, place, ring, damp, body, technique, let_ring] = play.settings();
        let settings = Settings {
            instrument: self.instrument,
            hz: play.hz,
            technique: Technique::ALL[(technique as usize).min(Technique::ALL.len() - 1)],
            hardness: hardness / 100.0,
            place: place / 100.0,
            ring,
            damp: damp / 100.0,
            body: body / 100.0,
        };
        self.string.tick(
            &settings,
            play.strike.then_some(play.velocity),
            play.gate || let_ring >= 0.5,
        )
    }

    fn bytes(&self) -> usize {
        size_of::<Self>() + self.string.heap_bytes()
    }
}

#[cfg(test)]
mod tests;
