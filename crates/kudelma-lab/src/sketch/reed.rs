//! A single reed on a cylinder, as on a clarinet. The pressure across the reed
//! both drives air through it and presses it shut.

use super::{Gesture, Kept, Steady, at_rate, bytes_with, lag, line, share};
use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::delay::DelayLine;
use kudelma_dsp::noise::next_white;

/// The instrument's line in the catalogue.
pub const ENTRY: Entry = Entry {
    id: "reed",
    name: "Reed and cylinder",
    sketch: true,
    source: "Quasi-static reed on a digital waveguide: J. O. Smith, ICMC 1986; N. H. Fletcher, Rep. Prog. Phys. 62, 1999, section 6",
    struck: false,
    pitches: &[110.0, 220.0, 440.0, 880.0],
    tuned: Tuned::Repeats,
    controls: &[
        // 100 % is the pressure that presses the reed shut. A note needs a
        // third of it or a little more.
        Control::new("breath", "Breath (100 % shuts the reed)", "%", [0.0, 110.0], 50.0),
        Control::new("opening", "Reed opening", "%", [15.0, 90.0], 49.0),
        Control::new("noise", "Breath noise", "%", [0.0, 100.0], 10.0),
        Control::new("brightness", "Brightness", "%", [0.0, 100.0], 50.0),
    ],
    make: |rate| Box::new(Reed::new(rate)),
};

/// One reed and its tube.
struct Reed {
    rate: f32,
    breath: Gesture,
    tube: DelayLine,
    dulled: f32,
    bright: Kept,
    /// Noise has more of its sound out of hearing at a high rate, so it is
    /// louder there.
    noisy: f32,
    seed: u32,
    steady: Steady,
}

impl Reed {
    /// A tube with still air.
    fn new(rate: f32) -> Self {
        Self {
            rate,
            breath: Gesture::new(rate),
            tube: line(rate),
            dulled: 0.0,
            bright: Kept::new(),
            noisy: (rate / 48_000.0).sqrt(),
            seed: 88_172_645,
            steady: Steady::new(0.01, rate),
        }
    }
}

/// The pressure drop across a reed with the opening `zeta`, when the drop with
/// no flow would be `open`. All pressures are shares of the one that shuts the
/// reed. The flow is `zeta (1 - drop) sqrt(drop)` (Fletcher, eq. 6.3), found
/// with four Newton steps on the square root of the drop.
#[inline]
fn drop_across(open: f32, zeta: f32) -> f32 {
    let (way, size) = (open.signum(), open.abs());
    if way > 0.0 && size >= 1.0 {
        return open;
    }
    let mut y = size.sqrt();
    for _ in 0..4 {
        let off = y * y + zeta * y * (1.0 - way * y * y) - size;
        let slope = (2.0 * y + zeta * (1.0 - 3.0 * way * y * y)).max(0.05);
        y = (y - off / slope).max(0.0);
    }
    way * y * y
}

impl Instrument for Reed {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        self.breath.tick(play);
        let [breath, opening, noise, brightness] = play.settings();
        let rough = 1.0 + 0.25 * share(noise) * next_white(&mut self.seed) * self.noisy;
        let mouth = share(breath) * self.breath.level * rough;
        let rate = self.rate;
        let bright = self.bright.of(brightness, |set| at_rate(0.25 + 0.6 * share(set), rate));
        // A tube shut at one end is a quarter of a wave long, so the wave goes
        // down and back twice in one period. The filter's own delay comes off.
        let turn = self.rate / self.breath.hz * 0.5 - lag(bright);
        let back = self.tube.read(f64::from(turn));
        self.dulled += bright * (back - self.dulled);
        let arriving = -0.97 * self.dulled;
        let pressure = mouth - drop_across(mouth - 2.0 * arriving, share(opening));
        self.tube.write(pressure - arriving);
        self.steady.tick(pressure - 0.6 * arriving) * 0.8
    }

    fn bytes(&self) -> usize {
        bytes_with::<Self>(&[&self.tube])
    }
}
