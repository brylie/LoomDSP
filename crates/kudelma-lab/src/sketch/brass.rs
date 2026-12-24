//! A brass instrument: the player's lip is a spring that the breath blows
//! open, on a tube where loud waves steepen.

use super::{Gesture, Kept, Steady, at_rate, bytes_with, lag, line, share};
use crate::instrument::{Control, Entry, Instrument, Play, Tuned};
use kudelma_dsp::delay::DelayLine;
use kudelma_dsp::noise::next_white;
use std::f32::consts::TAU;

/// The instrument's line in the catalogue.
pub const ENTRY: Entry = Entry {
    id: "brass",
    name: "Brass",
    sketch: true,
    source: "One-mass lip valve on a digital waveguide: N. H. Fletcher, Rep. Prog. Phys. 62, 1999, section 7; steepening as a delay that follows pressure: R. Msallam et al., Acta Acustica 86(4), 2000",
    struck: false,
    pitches: &[110.0, 220.0, 440.0, 880.0],
    tuned: Tuned::Repeats,
    controls: &[
        Control::new("breath", "Breath", "%", [0.0, 160.0], 96.0),
        Control::new("lip", "Lip pitch", "% of the note", [50.0, 90.0], 70.0),
        Control::new("brassiness", "Brassiness", "%", [0.0, 100.0], 30.0),
        Control::new("mute", "Mute", "%", [0.0, 100.0], 0.0),
    ],
    make: |rate| Box::new(Brass::new(rate)),
};

/// How wide the lip opens for its position. This and the lip's loss were
/// chosen by a scan for the settings that play most nearly in tune.
const WIDTH: f32 = 0.8;
/// How fast the lip's swing dies.
const LIP_LOSS: f32 = 0.1;

/// One player and tube.
struct Brass {
    rate: f32,
    breath: Gesture,
    tube: DelayLine,
    dulled: f32,
    dulling: f32,
    muffling: Kept,
    steady: Steady,
    /// The wave that came back last, which sets the next one's speed.
    last: f32,
    lip: f32,
    lip_speed: f32,
    seed: u32,
    muffled: f32,
}

impl Brass {
    /// A tube with still air and closed lips.
    fn new(rate: f32) -> Self {
        Self {
            rate,
            breath: Gesture::new(rate),
            tube: line(rate),
            dulled: 0.0,
            dulling: at_rate(0.5, rate),
            muffling: Kept::new(),
            steady: Steady::new(0.042, rate),
            last: 0.0,
            lip: 0.0,
            lip_speed: 0.0,
            seed: 88_172_645,
            muffled: 0.0,
        }
    }
}

impl Instrument for Brass {
    #[inline]
    fn tick(&mut self, play: &Play<'_>) -> f32 {
        self.breath.tick(play);
        let [breath, lip, brassiness, mute] = play.settings();
        let mouth = share(breath) * self.breath.level * (1.0 + 0.01 * next_white(&mut self.seed));
        let turn = TAU * self.breath.hz * share(lip) / self.rate;
        let period = self.rate / self.breath.hz;
        // Up to 0.2 ms for a wave of pressure 1.
        let steepening = 10.0 * share(brassiness) * self.rate / 48_000.0;
        let back = self
            .tube
            .read(f64::from(period - lag(self.dulling) - steepening * self.last));
        self.last = back.clamp(-1.5, 1.5);
        self.dulled += self.dulling * (back - self.dulled);
        let arriving = self.steady.tick(0.9 * self.dulled);
        // The flow through the lips is their opening times the root of the
        // pressure drop. With the tube's answer that is a quadratic.
        let open = mouth - 2.0 * arriving;
        let width = WIDTH * self.lip.max(0.0);
        let root = 0.5 * ((width * width + 4.0 * open.abs()).sqrt() - width);
        let pressure = mouth - open.signum() * root * root;
        let target = 0.1 + 0.9 * (mouth - pressure);
        self.lip_speed += turn * turn * (target - self.lip) - turn * LIP_LOSS * self.lip_speed;
        self.lip = (self.lip + self.lip_speed).clamp(-2.0, 3.0);
        self.tube.write(pressure - arriving);
        let rate = self.rate;
        let muffling = self.muffling.of(mute, |set| at_rate(0.04 + 0.5 * share(set), rate));
        let mute = share(mute);
        let thin = back - self.muffled;
        self.muffled += muffling * thin;
        (back * (1.0 - mute) + 1.5 * thin * mute) * 0.5
    }

    fn bytes(&self) -> usize {
        bytes_with::<Self>(&[&self.tube])
    }
}
