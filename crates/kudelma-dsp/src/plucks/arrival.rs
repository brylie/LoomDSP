//! First motion of the board and the two rates of decay.
//!
//! The levels, times, bands and changes with register are our own fits
//! (2026). Guitar uses Brian Penkrot's Raimundo 118 scales on the two E
//! strings, G and B from the University of Iowa. Harp uses two strengths
//! of the concert harp in VCSL 1.2.2-RC, B1 to B6. The string moves the
//! board. None of these filters feeds back into the string.

use super::{Instrument, Settings, Technique, USUAL_BODY, flushed};

/// Two rates of loss at the bridge and unequal radiation of the string
/// and its overtones.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct Arrival {
    early: f32,
    stays: f32,
    contact: f32,
    low: f32,
    direct: f32,
    sustain: f32,
    passing: f32,
    loss: f32,
    rub: Rub,
    hollow: crate::filter::svf::Svf,
    cut: f32,
    ringing: f32,
    third: crate::filter::svf::Svf,
    emphasis: f32,
    guitar: bool,
    fade: f32,
    band: crate::filter::svf::Svf,
    coefficients: Option<[crate::filter::svf::Coefficients; 3]>,
}

impl Arrival {
    /// The bridge releases its strongly coupled motion sooner. Its
    /// nearest low resonance can shorten the note considerably.
    pub(super) fn new(s: &Settings, hz: f32, rate: f32, velocity: f32) -> Self {
        if s.technique != Technique::Normal || s.body == 0. {
            return Self::default();
        }
        let v = velocity.clamp(0., 1.);
        let (strength, seconds, low, other, fade, floor) = match s.instrument {
            Instrument::NylonGuitar => {
                let bass = ((190. - hz) / 95.).clamp(0., 1.);
                let upper = ((hz - 165.) / 44.).clamp(0., 1.);
                let middle = ((347. - hz) / 96.).clamp(0., 1.) * upper;
                (
                    0.78,
                    0.0026 + 0.0008 * (1. - v) + 0.017 * bass,
                    0.93 - 0.67 * bass,
                    0.84 - 0.50 * upper - 0.057 * middle,
                    0.275 - 0.125 * middle,
                    0.695 - 0.445 * bass - (0.535 + 0.096 * v) * middle,
                )
            }
            Instrument::Harp => {
                let bass = ((228. - hz) / 130.).clamp(0., 1.);
                let bright = ((hz - 655.) / 332.).clamp(0., 1.);
                let very_low = ((133. - hz) / 66.).clamp(0., 1.);
                let middle = ((hz - 179.) / 69.).clamp(0., 1.) * (1. - bright);
                let quick = 0.082 + 0.094 * (1. - v);
                let base = 0.37 + 0.16 * (1. - v);
                (
                    0.87,
                    0.006 + 0.016 * very_low + 0.009 * bright,
                    0.95 - 0.68 * bass - 0.255 * very_low,
                    0.93 - 0.17 * bass,
                    quick + 0.064 * bright + 0.058 * middle,
                    base + (0.957 - base) * bass - (base - 0.125) * bright,
                )
            }
            _ => return Self::default(),
        };
        let mix = s.body.min(USUAL_BODY) / USUAL_BODY;
        let tau = seconds.min(0.012 * s.rings()).max(0.0007);
        let guitar = s.instrument == Instrument::NylonGuitar;
        let mut a = Self {
            guitar,
            fade,
            ringing: if guitar {
                let waist = ((hz - 153.) / 39.).clamp(0., 1.) * ((322. - hz) / 66.).clamp(0., 1.);
                (0.03 + waist * (0.126 + 0.148 * v)) * mix
            } else {
                0.
            },
            rub: Rub::new(guitar, hz, rate, s, v, mix),
            cut: mix * if guitar { 0.56 } else { 0.39 },
            emphasis: mix
                * if guitar {
                    0.13 + 0.30 * ((hz - 229.) / 100.).clamp(0., 1.)
                } else {
                    (1.67 - 1.41 * ((hz - 260.) / 270.).clamp(0., 1.)).max(0.0)
                },
            early: mix * strength,
            stays: (-1. / (rate * tau)).exp(),
            contact: 0.1 * mix,
            direct: 1. + (other - 1.) * mix,
            low: (low - other) * mix,
            sustain: 1. - (1. - floor) * mix,
            passing: (1. - floor) * mix,
            loss: (-1. / (rate * fade * s.ring)).exp(),
            ..Self::default()
        };
        a.tune(hz, s.ring, rate);
        a
    }
    /// Pitch follows the moving string. The soundboard stays put.
    pub(super) fn tune(&mut self, hz: f32, ring: f32, rate: f32) {
        if self.fade == 0. {
            return;
        }
        self.loss = (-1. / (rate * self.fade * ring)).exp();
        let (target, width) = if self.guitar { (4190., 0.92) } else { (hz * 3., 0.24) };
        let (lower, q) = if self.guitar {
            (835., 0.64)
        } else {
            ((2. * hz).min(0.39 * rate), 0.29)
        };
        let base = crate::filter::svf::Coefficients::new(hz.min(0.38 * rate), 0.26, rate);
        let b = crate::filter::svf::Coefficients::new(lower, q, rate);
        let next = crate::filter::svf::Coefficients::new(target.min(0.38 * rate), width, rate);
        if self.coefficients.is_none() {
            self.emphasis *= next.damping();
            self.cut *= b.damping();
        }
        self.coefficients = Some([base, next, b]);
    }

    /// Blend the first push with the string as the board takes up the load.
    #[inline]
    pub(super) fn tick(&mut self, wave: f32, contact: f32, stopping: f32) -> f32 {
        let Some([cf, next, b]) = self.coefficients else {
            return wave;
        };
        let rem = self.early;
        self.passing = flushed(self.passing * self.loss);
        let first = 0.26 * self.band.tick(wave, cf).band;
        let mut body = wave * self.direct + self.low * first;
        body += self.emphasis * self.third.tick(wave, next).band;
        body -= self.cut * self.hollow.tick(body, b).band;
        self.band.flush();
        self.third.flush();
        self.hollow.flush();
        let held = self.sustain + self.passing;
        // When the rub has stopped, adding its positive zero still gives
        // the same sign of zero as the full calculation.
        let settled = rem == 0.0 && self.rub.done();
        if settled && stopping == 0.0 && self.ringing == 0.0 {
            return held * body + 0.0;
        }
        let colour = body - 0.42 * stopping * (body - first);
        let over = (wave - first) * self.direct * self.ringing * (1. - held);
        if settled {
            return held * colour + over + 0.0;
        }
        self.early = flushed(rem * self.stays);
        held * ((1. - rem) * colour + self.contact * rem * contact) + over + self.rub.tick(stopping)
    }
}

/// Finger rub in two bands. The higher one fades first.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Rub {
    filters: [crate::filter::svf::Svf; 3],
    cf: [Option<crate::filter::svf::Coefficients>; 2],
    level: f32,
    keep: f32,
    level2: f32,
    keep2: f32,
    seed: u32,
}
impl Rub {
    /// The motion starts as the hand lets the string go. Leave out a
    /// band if its centre is too high for the current sample rate.
    fn new(guitar: bool, hz: f32, rate: f32, s: &Settings, v: f32, mix: f32) -> Self {
        let high = ((hz - 133.) / 190.).clamp(0., 1.);
        let first = if guitar { 0.0028 + 0.0062 * high } else { 0.0025 };
        let second = if guitar { 0.00039 + 0.00079 * high } else { 0.00056 };
        // A lighter pull also makes less of a scrape per unit of force.
        // Our fit to the three strengths of the Iowa G string (2026).
        let rub = if guitar { 1. - 0.24 * (1. - v) } else { 1. };
        let level = first * v * rub * mix * (rate / 7200.).sqrt();
        let level2 = second * v * rub * mix * (rate / 3560.).sqrt();
        let length = s.ring.sqrt() / (1. + s.damp * s.damp * 4.);
        Self {
            cf: [7200., 3560.].map(|f| {
                if f < rate * 0.42 {
                    Some(crate::filter::svf::Coefficients::new(f, 1.08, rate))
                } else {
                    None
                }
            }),
            level: level * (0.2 + 1.6 * s.hardness),
            level2,
            keep: (-1. / (rate * 0.011 * length)).exp(),
            keep2: (-1. / (rate * 0.076 * length)).exp(),
            seed: 73922613,
            ..Self::default()
        }
    }

    /// Both bands have reached the end of the contact sound.
    #[inline]
    fn done(&self) -> bool {
        self.level2 < 1e-8 && self.level < 1e-8
    }

    /// Sound against the top of the instrument, independent of the string loop.
    #[inline]
    fn tick(&mut self, stop: f32) -> f32 {
        if self.done() {
            return 0.;
        }
        let n = crate::noise::next_white(&mut self.seed);
        self.level = flushed(self.level * self.keep * (1. - stop));
        self.level2 = flushed(self.level2 * self.keep2 * (1. - stop));
        let mut x = 0.;
        if self.level > 0.
            && let Some(cf) = self.cf[0]
        {
            let a = self.filters[0].tick(n, cf).band;
            x += self.level * self.filters[1].tick(a, cf).band;
        }
        if let Some(cf) = self.cf[1] {
            x += self.level2 * self.filters[2].tick(n, cf).band;
        }
        x
    }
}
