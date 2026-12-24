//! Everything there is to know about one sound, as numbers: for a person who
//! saves them, and for an agent that cannot listen
//! (`docs/design/instrument-lab.md`, What an agent reads).

use kudelma_analysis::tone::{self, Partial, Spectrum};
use serde::Serialize;
use std::fmt::Write;

/// How many harmonics are followed.
pub const HARMONICS: usize = 8;

/// Seconds between two lines of the table, unless another step is asked for.
pub const STEP: f64 = 0.05;

/// The most lines in a table. A longer sound gets a longer step.
const MOST_LINES: f64 = 2000.0;

/// How many partials are listed.
const PARTIALS: usize = 12;

/// Samples in the spectrum that finds the partials.
const LONG: usize = 16_384;

/// Samples in the spectrum that finds the brightness at each step.
const SHORT: usize = 4096;

/// The largest size of a sample.
pub(crate) fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |most, x| most.max(x.abs()))
}

/// `value` with `digits` decimals, or a dash when there is none.
pub(crate) fn or_dash(value: Option<f64>, digits: usize) -> String {
    value.map_or_else(|| "-".into(), |value| format!("{value:.digits$}"))
}

/// `value` to one decimal, which is finer than anyone hears and keeps the files
/// short.
fn tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// One harmonic over the whole sound.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Harmonic {
    /// Its number: 1 is the pitch itself.
    pub number: usize,
    /// Its highest level, in decibels.
    pub highest: f64,
    /// When it is highest, in seconds.
    pub at: f64,
    /// How long it takes to fall by 60 dB from there, in seconds.
    pub decay: Option<f64>,
}

/// The sound at one moment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moment {
    /// The time, in seconds.
    pub at: f64,
    /// The pitch, in hertz.
    pub hz: Option<f64>,
    /// The level of the whole sound, in decibels.
    pub level: f64,
    /// The brightness: the mean frequency, in hertz.
    pub brightness: Option<f64>,
    /// The level of each harmonic, in decibels. Empty for a sound with no
    /// pitch.
    pub harmonics: Vec<f64>,
}

/// A sound, measured.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sound {
    /// Samples a second.
    pub rate: f64,
    /// Its length, in seconds.
    pub seconds: f64,
    /// Its pitch, in hertz, or the one that was given.
    pub hz: Option<f64>,
    /// When it speaks, in seconds.
    pub onset: Option<f64>,
    /// The largest sample.
    pub peak: f32,
    /// How loud it sounds, in decibels.
    pub loudness: f64,
    /// The strongest partials where the sound is loudest, lowest first. For a
    /// bell or a drum these say more than the harmonics.
    pub partials: Vec<Partial>,
    /// Each harmonic over the whole sound. Empty for a sound with no pitch.
    pub harmonics: Vec<Harmonic>,
    /// Seconds between two moments.
    pub step: f64,
    /// The sound over time.
    pub moments: Vec<Moment>,
}

impl Sound {
    /// Measures `samples`, with a moment every `step` seconds. With no `hz`,
    /// the pitch is found where the sound has just spoken, from 40 to 2000 Hz.
    #[must_use]
    pub fn measure(samples: &[f32], rate: f64, hz: Option<f64>, step: f64) -> Self {
        let seconds = samples.len() as f64 / rate;
        let step = step.max(0.001).max(seconds / MOST_LINES);
        let onset = tone::onset_seconds(samples, rate);
        let hz = hz.filter(|hz| (10.0..rate / 2.0).contains(hz)).or_else(|| {
            let from = ((onset? + 0.05) * rate) as usize;
            let to = (from + (0.2 * rate) as usize).min(samples.len());
            tone::pitch(samples.get(from..to)?, rate, 40.0, 2000.0).map(|pitch| pitch.hz)
        });
        let envelopes = hz.map(|hz| tone::envelopes(samples, rate, hz, HARMONICS, step));
        let harmonics = envelopes.iter().flat_map(|envelopes| {
            envelopes.harmonics.iter().enumerate().map(|(i, levels)| {
                let (at, highest) =
                    levels.iter().enumerate().fold(
                        (0, tone::SILENCE_DB),
                        |best, (i, &l)| {
                            if l > best.1 { (i, l) } else { best }
                        },
                    );
                Harmonic {
                    number: i + 1,
                    highest: tenth(highest),
                    at: at as f64 * envelopes.step,
                    decay: tone::decay_seconds(levels, envelopes.step),
                }
            })
        });
        let harmonics = harmonics.collect();
        let mut spectrum = Spectrum::new(SHORT);
        let mut levels = vec![0.0; spectrum.bins()];
        let hop = ((step * rate).round() as usize).max(1);
        let moments = (0..samples.len() / hop)
            .map(|i| {
                let part = &samples[i * hop..];
                spectrum.read(part, &mut levels);
                let near = hz.and_then(|hz| {
                    let (low, high) = (hz * 0.4, hz * 2.5);
                    let len = (4.0 * rate / low).max(0.05 * rate) as usize;
                    tone::pitch(&part[..len.min(part.len())], rate, low, high)
                });
                let harmonics = envelopes.iter().flat_map(|envelopes| &envelopes.harmonics);
                let loud = &part[..hop.max(256).min(part.len())];
                let size = loud.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>();
                Moment {
                    at: (i * hop) as f64 / rate,
                    hz: near.map(|pitch| (pitch.hz * 100.0).round() / 100.0),
                    level: tenth(tone::level((2.0 * size / loud.len() as f64).sqrt())),
                    brightness: tone::brightness(&levels, rate).map(f64::round),
                    harmonics: harmonics
                        .map(|levels| tenth(levels.get(i).copied().unwrap_or(tone::SILENCE_DB)))
                        .collect(),
                }
            })
            .collect();
        Self {
            rate,
            seconds,
            hz,
            onset,
            peak: peak(samples),
            loudness: tone::loudness(samples, rate),
            partials: loudest_partials(samples, rate),
            harmonics,
            step: hop as f64 / rate,
            moments,
        }
    }

    /// The summary as text, under `name`.
    #[must_use]
    pub fn text(&self, name: &str) -> String {
        let mut out = String::new();
        // Writing to a String cannot fail.
        let _ = writeln!(
            out,
            "{name}: {:.2} s, pitch {} Hz, speaks after {} ms, peak {:.2}, loudness {:.1} dB",
            self.seconds,
            or_dash(self.hz, 2),
            or_dash(self.onset.map(|s| s * 1000.0), 0),
            self.peak,
            self.loudness
        );
        let partials: Vec<String> = self
            .partials
            .iter()
            .map(|partial| format!("{:.1} Hz {:.0} dB", partial.hz, partial.level))
            .collect();
        let _ = writeln!(out, "  partials: {}", partials.join(", "));
        if !self.harmonics.is_empty() {
            let _ = writeln!(out, "  harmonic   highest dB   at s   falls 60 dB in s");
        }
        for harmonic in &self.harmonics {
            let _ = writeln!(
                out,
                "  {:8}   {:10.1}   {:4.2}   {:>16}",
                harmonic.number,
                harmonic.highest,
                harmonic.at,
                or_dash(harmonic.decay, 2)
            );
        }
        out
    }

    /// The moments as a table with commas: the shortest form for a reader that
    /// reads text. A value that is missing is empty.
    #[must_use]
    pub fn table(&self) -> String {
        let value = |value: Option<f64>| value.map(|value| value.to_string()).unwrap_or_default();
        let mut out = String::from("seconds,pitch_hz,level_db,brightness_hz");
        for harmonic in &self.harmonics {
            let _ = write!(out, ",h{}_db", harmonic.number);
        }
        out.push('\n');
        for moment in &self.moments {
            let _ = write!(
                out,
                "{:.3},{},{},{}",
                moment.at,
                value(moment.hz),
                moment.level,
                value(moment.brightness)
            );
            for level in &moment.harmonics {
                let _ = write!(out, ",{level}");
            }
            out.push('\n');
        }
        out
    }

    /// Everything, as JSON.
    #[must_use]
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// The partials of the third of a second that starts where the sound is
/// loudest.
fn loudest_partials(samples: &[f32], rate: f64) -> Vec<Partial> {
    let block = ((0.02 * rate) as usize).max(1);
    let size = |part: &[f32]| part.iter().map(|x| x * x).sum::<f32>();
    let loudest = samples
        .chunks(block)
        .enumerate()
        .max_by(|a, b| size(a.1).total_cmp(&size(b.1)))
        .map_or(0, |(i, _)| i * block);
    let mut spectrum = Spectrum::new(LONG);
    let mut levels = vec![0.0; spectrum.bins()];
    spectrum.read(&samples[loudest..], &mut levels);
    tone::partials(&levels, rate, PARTIALS)
        .into_iter()
        .map(|partial| Partial {
            hz: tenth(partial.hz),
            level: tenth(partial.level),
        })
        .collect()
}

#[cfg(test)]
mod tests;
