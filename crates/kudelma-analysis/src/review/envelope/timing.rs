//! Timings from overlapping Hann windows. Low notes need more time
//! to separate. A single long window would blur the sound of the stick.

use super::{BANDS, Band, FLOOR, LAST, MS, Part, RATE, bins, scale};
use kudelma_dsp::fft::{Complex, Fft};
use std::f64::consts::TAU;

/// Band powers at one instant.
pub(super) type Frame = [f64; TOTAL + 1];

/// Window power including DC and the parts outside the named bands.
pub(super) const TOTAL: usize = BANDS + LAST.len();

/// The three time resolutions used in the review, in ms.
pub(super) const WIDTHS: [usize; 3] = [80, WIDTH, 10];

/// Reserve a longer window for a narrow band. Aim for four bins
/// at 10 ms and three at 20 ms, using the unpadded bin width.
pub(super) fn width_for(band: &Band) -> usize {
    let hz = band.high_hz - band.low_hz;
    if hz >= 400. {
        10
    } else if hz >= 150. {
        WIDTH
    } else {
        80
    }
}

/// Window width in milliseconds for the whole note. The step is 5 ms.
const WIDTH: usize = 20;

/// The step is one quarter of a window for every resolution.
const STEP: usize = WIDTH / 4;

/// Powers through a window of `width` ms. Reuse the transform and its
/// storage. A time is always the centre of a complete window.
pub(super) fn frames(y: &[f64], width: usize, bands: &[Band], nyquist: f64) -> Vec<Frame> {
    let len = width * MS;
    let points = len.next_power_of_two();
    let fft = Fft::new(points);
    let mut work = vec![Complex::default(); points];
    let weights: Vec<f64> = (0..len)
        .map(|j| 0.5 - 0.5 * (TAU * j as f64 / (len - 1) as f64).cos())
        .collect();
    let ranges: Vec<_> = bands.iter().map(|b| bins(b, RATE as f64 / points as f64)).collect();
    let gain = scale(points, len);
    y.windows(len)
        .step_by(len / 4)
        .map(|samples| {
            for ((z, x), w) in work.iter_mut().zip(samples).zip(&weights) {
                *z = Complex::new(x * w, 0.);
            }
            work[len..].fill(Complex::default());
            let total = work[..len].iter().map(|z| z.re * z.re).sum::<f64>() * (gain * points as f64 / 2.);
            fft.forward(&mut work);
            std::array::from_fn(|i| {
                if i == TOTAL {
                    return total;
                }
                if i >= bands.len() || bands[i].high_hz > nyquist {
                    return 0.;
                }
                work[ranges[i].clone()]
                    .iter()
                    .map(|c| c.re * c.re + c.im * c.im)
                    .sum::<f64>()
                    * gain
            })
        })
        .collect()
}

/// Milliseconds after the loudest window. A brief dip between two
/// beating modes does not count. Allow a 3 dB ripple over the following
/// 50 ms, or one more window step if that is longer.
fn fall(trace: &[Frame], i: usize, at: usize, step: f64, target: f64) -> Option<f64> {
    let hold = (50.0 / step).ceil() as usize + 1;
    let after = &trace[at..];
    let offset = after
        .windows(hold)
        .position(|w| w[0][i] <= target && w.iter().all(|f| f[i] <= 2. * target))?;
    Some(offset as f64 * step)
}

/// Peak position and falls, when the peak and each target clear the floor.
fn times(trace: &[Frame], i: usize, band: &mut Band, width: usize, floor: f64) {
    band.width_ms = width as f64;
    let step = band.width_ms / 4.;
    let Some((at, f)) = trace.iter().enumerate().max_by(|a, b| a.1[i].total_cmp(&b.1[i])) else {
        return;
    };
    let peak = f[i];
    if peak < floor {
        return;
    }
    band.peak_ms = Some((at + 2) as f64 * step);
    if peak * 0.1 >= floor {
        band.fall_10_ms = fall(trace, i, at, step, peak * 0.1);
    }
    if peak * 0.01 >= floor {
        band.fall_20_ms = fall(trace, i, at, step, peak * 0.01);
    }
}

/// A change in the balance of a sound, independent of overall level.
/// Pool the three lowest bands. In 20 ms a low mode can leak into its
/// neighbour and give the appearance of a change.
fn change(a: &Frame, b: &Frame) -> f64 {
    let left = a[..BANDS].iter().sum::<f64>();
    let right = b[..BANDS].iter().sum::<f64>();
    if left == 0. || right == 0. {
        return 1.;
    }
    let diffs = (3..BANDS).map(|i| a[i] / left - b[i] / right);
    let upper: f64 = diffs.clone().map(f64::abs).sum();
    (upper + diffs.sum::<f64>().abs()) * 0.5
}

/// First 30 ms of stable colour at body level after the rise. The
/// threshold is a fraction of total power changing bands in 10 ms.
/// A body may be absent, for instance on a very short click.
fn settled(trace: &[Frame], power: &[f64], initial: f64) -> Option<usize> {
    let up = power.iter().position(|&p| p >= 0.9 * 0.9 * initial)?;
    let count = 30 / STEP + 1;
    (up..trace.len().min(500 / STEP)).find(|&at| {
        at + count <= trace.len()
            && power[at..at + count].iter().all(|&p| p >= 0.016 * initial)
            && trace[at..at + count].windows(3).all(|w| change(&w[0], &w[2]) <= 0.18)
    })
}

/// First frame at least 18 dB down after the last return to within 12 dB.
/// Require a further 100 ms of evidence. A window that straddles a
/// sudden cut can show a fall. Check for sound a full window later.
fn tail(power: &[f64], peak: f64) -> Option<usize> {
    let past = power.iter().rposition(|&p| p > 0.0630957344 * peak)? + 1;
    let at = past + power[past..].iter().position(|&p| p <= 0.0158489319 * peak)?;
    if at + 100 / STEP >= power.len() || power[at] < 1e-6 * peak || power[at + WIDTH / STEP] < 1e-6 * peak {
        return None;
    }
    Some(at)
}

/// The start of each part and a short sample of it. Limit the body and
/// tail to their first 250 ms so that a long recording does not dilute
/// the measurement with silence.
fn parts(trace: &[Frame]) -> Vec<(Part, usize, usize)> {
    let mut out = Vec::new();
    let power: Vec<f64> = trace.iter().map(|row| row[..BANDS].iter().sum()).collect();
    let top = power.iter().copied().fold(0., f64::max);
    let initial = power.iter().take((300 - WIDTH) / STEP + 1).copied().fold(0., f64::max);
    if initial == 0. {
        return out;
    }
    let centre = |at: usize| WIDTH / 2 + at * STEP;
    let end = centre(trace.len() - 1) + WIDTH / 2;
    let quiet = tail(&power, top).map(centre);
    if let Some(at) = settled(trace, &power, initial) {
        let start = centre(at);
        let stop = quiet.unwrap_or(end).min(start + 250);
        if stop >= start + 30 {
            out.push((Part::Attack, 0, start));
            out.push((Part::Body, start, stop));
        }
    }
    if let Some(at) = quiet {
        out.push((Part::Tail, at, end.min(at + 250)));
    }
    out
}

/// Estimate the parts on a shared grid. Time each band on a grid fine
/// enough to follow the blow and wide enough to resolve that band.
pub(super) fn measure(y: &[f64], reference: f64, nyquist: f64, bands: &mut [Band]) -> Vec<(Part, usize, usize)> {
    let mut found = Vec::new();
    for width in WIDTHS {
        let trace = frames(y, width, bands, nyquist);
        if width == WIDTH {
            found = parts(&trace);
        }
        for (i, band) in bands.iter_mut().enumerate() {
            if width_for(band) == width {
                times(&trace, i, band, width, reference * FLOOR);
            }
        }
    }
    found
}
