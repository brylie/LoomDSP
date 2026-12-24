//! The modal resonator of `kudelma-dsp`, struck: a real algorithm in the lab,
//! not a sketch.

use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::modal::{Bank, Body, Settings};

/// How many modes ring.
const MODES: usize = 16;

/// Samples between two looks at the controls, as setting a bank costs far more
/// than playing it.
const LOOK: u32 = 32;

/// The instrument's line in the catalogue.
pub const ENTRY: Entry = Entry {
    id: "modal-resonator",
    name: "Modal resonator",
    sketch: false,
    source: "kudelma-dsp modal: modal synthesis, N. H. Fletcher and T. D. Rossing, The Physics of Musical Instruments, 2nd ed., 1998",
    struck: true,
    pitches: &[110.0, 220.0, 440.0, 880.0],
    tuned: Tuned::Repeats,
    controls: &[
        Control::choice("body", "Body", &["String", "Bar", "Plate", "Membrane", "Tube"]),
        Control::new("decay", "Decay", "s", [0.1, 10.0], 2.0).ratio(),
        Control::new("damping", "Damping of high modes", "%", [0.0, 100.0], 5.0),
        Control::new("position", "Distance from the edge", "%", [1.0, 50.0], 20.0),
    ],
    make: |rate| Box::new(Modal::new(rate)),
};

/// One struck bank of modes.
struct Modal {
    bank: Bank,
    rate: f64,
    hz: f32,
    made: Option<(f32, [f32; 4])>,
    wait: u32,
    velocity: f32,
}

impl Modal {
    /// A silent bank.
    fn new(rate: f32) -> Self {
        Self {
            bank: Bank::new(),
            rate: f64::from(rate),
            hz: 220.0,
            made: None,
            wait: 0,
            velocity: 1.0,
        }
    }
}

impl Instrument for Modal {
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        if play.strike {
            self.hz = play.hz;
            self.wait = 0;
            self.velocity = play.velocity;
        }
        if self.wait == 0 {
            self.wait = LOOK;
            let wanted = (self.hz, play.settings());
            if self.made != Some(wanted) {
                self.made = Some(wanted);
                let [body, decay, damping, position] = play.settings();
                self.bank.set(
                    Settings {
                        body: Body::ALL[(body as usize).min(Body::ALL.len() - 1)],
                        modes: MODES,
                        hz: f64::from(self.hz),
                        decay: f64::from(decay),
                        damping: f64::from(damping) / 100.0,
                        position: f64::from(position) / 100.0,
                    },
                    self.rate,
                );
            }
        }
        self.wait -= 1;
        self.bank.tick(0.0, play.strike) as f32 * 0.8 * self.velocity
    }

    fn bytes(&self) -> usize {
        size_of::<Self>()
    }
}
