//! The cymbals of `kudelma-dsp`, in the lab: the hi-hat.

use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::cymbals::{Cymbal, Instrument as Which, Settings};

/// The controls of a hi-hat.
const HI_HAT_CONTROLS: [Control; 4] = [
    Control::new(
        "place",
        "Place (0 % is the top, 100 % is the edge)",
        "%",
        [0.0, 100.0],
        30.0,
    ),
    Control::new(
        "pedal",
        "Pedal (0 % is open, 100 % is closed)",
        "%",
        [0.0, 100.0],
        100.0,
    ),
    Control::new("ring", "Ring", "x", [0.3, 3.0], 1.0).ratio(),
    Control::new("size", "Higher", "x", [0.6, 1.6], 1.0).ratio(),
];

/// The hi-hat's line in the catalogue.
pub const HI_HAT_ENTRY: Entry = Entry {
    id: "hi-hat",
    name: "Hi-hat",
    sketch: false,
    source: "Modal synthesis of a plate with 192 modes at irregular gaps (J. M. Adrien, 1991; R. Perrin and others, 2008), with a wash of filtered noise between them that stands for the uncomputed modes of pressed plates (X. Serra and J. O. Smith, 1990); levels and rings fit to VCSL Hi-Hat Cymbal and Karoryfer Big Rusty Drums hi-hat",
    struck: true,
    pitches: &[],
    tuned: Tuned::Repeats,
    controls: &HI_HAT_CONTROLS,
    make: |rate| Box::new(Played::new(rate)),
};

/// The seed of the noise in the lab.
const SEED: u32 = 88_172_645;

/// One hi-hat, played by the lab.
struct Played {
    cymbal: Cymbal,
}

impl Played {
    /// A hi-hat at rest.
    fn new(rate: f32) -> Self {
        Self {
            cymbal: Cymbal::new(rate, SEED),
        }
    }
}

impl Instrument for Played {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        let [place, pedal, ring, size] = play.settings();
        let settings = Settings {
            place: place / 100.0,
            pedal: pedal / 100.0,
            ring,
            tune: size,
            ..Settings::usual(Which::HiHat)
        };
        self.cymbal.tick(&settings, play.strike.then_some(play.velocity))
    }

    fn bytes(&self) -> usize {
        size_of::<Self>()
    }
}
