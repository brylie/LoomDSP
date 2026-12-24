//! A still picture of a whole sound, as a PNG file: its spectrogram, and under
//! it the level of the sound and of each harmonic. Every picture has the same
//! scales for pitch and level, so two can be compared.

use crate::sound::{HARMONICS, Sound};
use kudelma_analysis::tone::Spectrum;

/// The picture's size, in pixels. An agent's eyes shrink a larger one.
pub const SIZE: (usize, usize) = (1200, 800);

/// Where the plots start and end, from the left.
const LEFT: usize = 64;
const RIGHT: usize = 1184;
/// The spectrogram's top and bottom.
const SPECTRUM: (usize, usize) = (12, 492);
/// The levels' top and bottom.
const LEVELS: (usize, usize) = (540, 764);

/// The lowest and highest pitch shown, in hertz.
const PITCHES: (f64, f64) = (40.0, 16_000.0);
/// The lowest level shown, in decibels. The highest is 0.
const FLOOR: f64 = -90.0;

/// Samples in one spectrum.
const WINDOW: usize = 4096;

type Ink = [u8; 3];
const PAPER: Ink = [0x19, 0x19, 0x19];
const GRID: Ink = [0x47, 0x47, 0x47];
const TEXT: Ink = [0xef, 0xef, 0xef];
/// From silence to loud: one hue, dark to light.
const RAMP: [Ink; 7] = [
    PAPER,
    [0x0e, 0x3d, 0x7e],
    [0x17, 0x57, 0xac],
    [0x23, 0x70, 0xcd],
    [0x33, 0x8c, 0xed],
    [0x84, 0xb9, 0xf3],
    [0xcc, 0xe3, 0xfd],
];
/// One ink for each harmonic.
const INKS: [Ink; HARMONICS] = [
    [0x33, 0x8c, 0xed],
    [0xe7, 0x66, 0x24],
    [0x00, 0xa8, 0x88],
    [0xd2, 0x8e, 0x05],
    [0xe2, 0x4d, 0x8b],
    [0x0a, 0xac, 0x23],
    [0x98, 0x87, 0xef],
    [0xeb, 0x62, 0x63],
];

/// The letters the labels need, five rows of three pixels each, the top row in
/// the highest bits.
fn glyph(letter: char) -> u16 {
    match letter {
        '0' => 0b111_101_101_101_111,
        '1' => 0b010_110_010_010_111,
        '2' => 0b111_001_111_100_111,
        '3' => 0b111_001_111_001_111,
        '4' => 0b101_101_111_001_001,
        '5' => 0b111_100_111_001_111,
        '6' => 0b111_100_111_101_111,
        '7' => 0b111_001_010_010_010,
        '8' => 0b111_101_111_101_111,
        '9' => 0b111_101_111_001_111,
        '-' => 0b000_000_111_000_000,
        '.' => 0b000_000_000_000_010,
        'k' => 0b100_101_110_101_101,
        'H' => 0b101_101_111_101_101,
        'z' => 0b000_111_001_010_111,
        's' => 0b011_100_010_001_110,
        'd' => 0b001_001_011_101_011,
        'B' => 0b110_101_110_101_110,
        'a' => 0b000_011_101_101_011,
        'l' => 0b110_010_010_010_111,
        'h' => 0b100_100_110_101_101,
        _ => 0,
    }
}

/// The pixels, three bytes each.
struct Canvas(Vec<u8>);

impl Canvas {
    /// Colours one pixel. One outside the picture is left out.
    fn dot(&mut self, x: usize, y: usize, ink: Ink) {
        if x < SIZE.0 && y < SIZE.1 {
            let at = (y * SIZE.0 + x) * 3;
            self.0[at..at + 3].copy_from_slice(&ink);
        }
    }

    /// Fills a box.
    fn fill(&mut self, (x, y): (usize, usize), (w, h): (usize, usize), ink: Ink) {
        for row in y..y + h {
            for column in x..x + w {
                self.dot(column, row, ink);
            }
        }
    }

    /// Writes `text` with its left end at `x` and its middle at `y`, each
    /// letter 9 by 15 pixels.
    fn write(&mut self, text: &str, x: usize, y: usize, ink: Ink) {
        const DOT: usize = 3;
        for (i, letter) in text.chars().enumerate() {
            let bits = glyph(letter);
            for k in 0..15 {
                if bits >> (14 - k) & 1 == 1 {
                    let at = (x + i * 4 * DOT + k % 3 * DOT, (y + k / 3 * DOT).saturating_sub(7));
                    self.fill(at, (DOT, DOT), ink);
                }
            }
        }
    }

    /// Writes `text` with its right end at `x`.
    fn write_before(&mut self, text: &str, x: usize, y: usize, ink: Ink) {
        self.write(text, x.saturating_sub(text.len() * 12), y, ink);
    }
}

/// The ink for a level in decibels.
fn ink_of(level: f32) -> Ink {
    let place = ((f64::from(level) - FLOOR) / -FLOOR).clamp(0.0, 1.0) * (RAMP.len() - 1) as f64;
    let step = (place as usize).min(RAMP.len() - 2);
    let between = place - step as f64;
    std::array::from_fn(|i| {
        let (a, b) = (f64::from(RAMP[step][i]), f64::from(RAMP[step + 1][i]));
        (a + (b - a) * between).round() as u8
    })
}

/// The row of a level in the lower plot.
fn row_of(level: f64) -> usize {
    let (top, bottom) = LEVELS;
    top + ((bottom - top) as f64 * (level / FLOOR).clamp(0.0, 1.0)).round() as usize
}

/// Seconds between two labels, so there are at most ten.
fn label_step(seconds: f64) -> f64 {
    [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 30.0, 60.0]
        .into_iter()
        .find(|step| seconds / step <= 10.0)
        .unwrap_or(120.0)
}

/// Draws the spectrogram, every part of the sound in some column.
fn spectrogram(canvas: &mut Canvas, samples: &[f32], rate: f64) {
    let (top, bottom) = SPECTRUM;
    let columns = RIGHT - LEFT;
    let mut spectrum = Spectrum::new(WINDOW);
    let mut levels = vec![0.0f32; spectrum.bins()];
    let mut most = vec![0.0f32; spectrum.bins()];
    let bin = rate / WINDOW as f64;
    let (low, high) = PITCHES;
    let bin_at = |row: usize| {
        let up = (bottom - row) as f64 / (bottom - top) as f64;
        low * (high / low).powf(up) / bin
    };
    for column in 0..columns {
        let from = samples.len() * column / columns;
        let to = (samples.len() * (column + 1) / columns).max(from + 1);
        most.fill(f32::MIN);
        for start in (from..to).step_by(WINDOW / 2) {
            // The window sits around its moment, so a strike shows where it is.
            let first = start.saturating_sub(WINDOW / 2);
            spectrum.read(&samples[first.min(samples.len())..], &mut levels);
            most.iter_mut().zip(&levels).for_each(|(a, b)| *a = a.max(*b));
        }
        for row in top..bottom {
            let first = (bin_at(row + 1) as usize).min(most.len() - 1);
            let last = (bin_at(row).ceil() as usize).clamp(first + 1, most.len());
            let level = most[first..last].iter().copied().fold(f32::MIN, f32::max);
            canvas.dot(LEFT + column, row, ink_of(level));
        }
    }
    for (hz, text) in [
        (100.0, "100"),
        (200.0, "200"),
        (500.0, "500"),
        (1000.0, "1kHz"),
        (2000.0, "2k"),
        (5000.0, "5k"),
        (10_000.0, "10k"),
    ] {
        let up = f64::ln(hz / low) / f64::ln(high / low);
        let row = bottom - ((bottom - top) as f64 * up) as usize;
        canvas.fill((LEFT - 4, row), (4, 1), TEXT);
        canvas.write_before(text, LEFT - 4, row, TEXT);
    }
}

/// Draws one level over time, two pixels thick and with no gaps.
fn line(canvas: &mut Canvas, levels: impl Iterator<Item = (f64, f64)>, seconds: f64, ink: Ink) {
    let mut last: Option<(usize, usize)> = None;
    for (at, level) in levels {
        let x = LEFT + ((RIGHT - LEFT) as f64 * at / seconds) as usize;
        let y = row_of(level);
        let (x0, y0) = last.unwrap_or((x, y));
        let steps = (x - x0).max(y.abs_diff(y0)).max(1);
        for i in 0..=steps {
            let part = i as f64 / steps as f64;
            let between = |a: usize, b: usize| (a as f64 + (b as f64 - a as f64) * part).round() as usize;
            canvas.fill((between(x0, x), between(y0, y)), (2, 2), ink);
        }
        last = Some((x, y));
    }
}

/// The picture of `samples`, whose measurements are `sound`, as a PNG file.
#[must_use]
pub fn png(samples: &[f32], sound: &Sound) -> Vec<u8> {
    let mut canvas = Canvas(PAPER.repeat(SIZE.0 * SIZE.1));
    let seconds = sound.seconds.max(1e-3);
    spectrogram(&mut canvas, samples, sound.rate);
    for level in [0, -30, -60, -90] {
        let row = row_of(f64::from(level));
        canvas.fill((LEFT, row), (RIGHT - LEFT, 1), GRID);
        let text = if level == 0 { "0dB".into() } else { level.to_string() };
        canvas.write_before(&text, LEFT - 4, row, TEXT);
    }
    let step = label_step(seconds);
    for i in 0..=(seconds / step) as usize {
        let at = i as f64 * step;
        let x = LEFT + ((RIGHT - LEFT) as f64 * at / seconds) as usize;
        let text = format!("{at:.*}", if step < 0.1 { 2 } else { usize::from(step < 1.0) });
        let text = if i == 0 { "0s".into() } else { text };
        for (_, bottom) in [SPECTRUM, LEVELS] {
            canvas.fill((x, bottom), (1, 5), TEXT);
            let left = x.saturating_sub(text.len() * 6).min(SIZE.0 - text.len() * 12);
            canvas.write(&text, left, bottom + 16, TEXT);
        }
    }
    // The first harmonics are drawn last, over the others.
    for k in (0..sound.harmonics.len()).rev() {
        let levels = sound.moments.iter().map(|moment| (moment.at, moment.harmonics[k]));
        line(&mut canvas, levels, seconds, INKS[k]);
    }
    let whole = sound.moments.iter().map(|moment| (moment.at, moment.level));
    line(&mut canvas, whole, seconds, TEXT);
    // The key: "all", then each harmonic's number in its ink.
    canvas.write("all", LEFT, LEVELS.0 - 14, TEXT);
    for (k, ink) in INKS.iter().enumerate().take(sound.harmonics.len()) {
        canvas.write(&format!("h{}", k + 1), LEFT + 60 + k * 42, LEVELS.0 - 14, *ink);
    }
    encode(&canvas.0)
}

/// The pixels as a PNG file. Writing to memory does not fail, so a failure gives
/// an empty file.
fn encode(pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, SIZE.0 as u32, SIZE.1 as u32);
    encoder.set_color(png::ColorType::Rgb);
    let written = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(pixels));
    if written.is_err() {
        out.clear();
    }
    out
}

#[cfg(test)]
mod tests;
