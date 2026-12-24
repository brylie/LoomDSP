//! The shaken instruments of `kudelma-dsp`, in the lab: maracas, shaker,
//! tambourine, and sleigh bells.

use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::shaken::{self, Instrument as Which, Settings, Shaken};

/// The method behind the shaken ones.
const SHAKEN_SOURCE: &str = "Random hits on a few modes: P. R. Cook, Physically Informed Sonic Modeling, Computer Music Journal 21(3), 1997; P. R. Cook and S. Lakatos, WASPAA 2003";

/// The settings a shaken instrument has.
const fn controls(which: Which) -> [Control; 6] {
    [
        Control::new("hand", "Where the hand is", "%", [-100.0, 100.0], 0.0),
        Control::new(
            "beads",
            "How many beads",
            "%",
            [0.0, 100.0],
            100.0 * which.usual_beads(),
        ),
        Control::new("settling", "Settling", "x", [0.3, 4.0], 1.0).ratio(),
        Control::new("size", "Size", "x", [0.6, 1.6], 1.0).ratio(),
        Control::new("ring", "Ring", "x", [0.3, 3.0], 1.0).ratio(),
        Control::new("hardness", "Hardness", "%", [0.0, 100.0], 50.0),
    ]
}

const MARACAS_CONTROLS: [Control; 6] = controls(Which::Maracas);
const SHAKER_CONTROLS: [Control; 6] = controls(Which::Shaker);
const TAMBOURINE_CONTROLS: [Control; 6] = controls(Which::Tambourine);
const SLEIGH_BELLS_CONTROLS: [Control; 6] = controls(Which::SleighBells);
/// One line of the catalogue.
macro_rules! entry {
    ($id:literal, $name:literal, $source:expr, $controls:ident, $which:expr) => {
        Entry {
            id: $id,
            name: $name,
            sketch: false,
            source: $source,
            struck: true,
            pitches: &[],
            tuned: Tuned::Repeats,
            controls: &$controls,
            make: |rate| Box::new(Played::new($which, rate)),
        }
    };
}

/// The maracas' line in the catalogue.
pub const MARACAS_ENTRY: Entry = entry!("maracas", "Maracas", SHAKEN_SOURCE, MARACAS_CONTROLS, Which::Maracas);
/// The shaker's.
pub const SHAKER_ENTRY: Entry = entry!("shaker", "Shaker", SHAKEN_SOURCE, SHAKER_CONTROLS, Which::Shaker);
/// The tambourine's.
pub const TAMBOURINE_ENTRY: Entry = entry!(
    "tambourine",
    "Tambourine",
    SHAKEN_SOURCE,
    TAMBOURINE_CONTROLS,
    Which::Tambourine
);
/// The sleigh bells'.
pub const SLEIGH_BELLS_ENTRY: Entry = entry!(
    "sleigh-bells",
    "Sleigh bells",
    SHAKEN_SOURCE,
    SLEIGH_BELLS_CONTROLS,
    Which::SleighBells
);
/// The seed of the hits in the lab.
const SEED: u32 = 88_172_645;

/// One instrument, played by the lab.
struct Played {
    shaken: Shaken,
    which: Which,
}

impl Played {
    /// An instrument at rest.
    fn new(which: Which, rate: f32) -> Self {
        Self {
            shaken: Shaken::new(rate, SEED),
            which,
        }
    }
}

impl Instrument for Played {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        let [hand, beads, settling, size, ring, hardness] = play.settings();
        let settings = Settings {
            instrument: self.which,
            beads: beads / 100.0,
            settling,
            size,
            ring,
            hardness: hardness / 100.0,
        };
        let play = shaken::Play {
            hand: hand / 100.0,
            gate: play.gate,
            strike: play.strike.then_some(play.velocity),
        };
        self.shaken.tick(&settings, play)
    }

    fn bytes(&self) -> usize {
        size_of::<Self>()
    }
}

#[cfg(test)]
mod tests;
