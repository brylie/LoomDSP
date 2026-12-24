//! The picture: its size, and that a tone is drawn where it is.

use super::*;
use std::io::Cursor;

/// The rate of every test.
const RATE: f64 = 48_000.0;

/// The pixels of the picture of `samples`.
fn drawn(samples: &[f32]) -> Vec<u8> {
    let sound = Sound::measure(samples, RATE, None, 0.05);
    let file = png(samples, &sound);
    let mut reader = png::Decoder::new(Cursor::new(file)).read_info().unwrap();
    let info = reader.info();
    assert_eq!((info.width as usize, info.height as usize), SIZE);
    let mut pixels = vec![0; SIZE.0 * SIZE.1 * 3];
    reader.next_frame(&mut pixels).unwrap();
    pixels
}

/// A 1 kHz tone in the second half is a bright line at 1 kHz there, and nothing
/// before it.
#[test]
fn a_tone_is_drawn_where_it_is() {
    let samples: Vec<f32> = (0..96_000)
        .map(|i| {
            let on = if i < 48_000 { 0.0 } else { 0.5 };
            on * (std::f64::consts::TAU * 1000.0 * f64::from(i) / RATE).sin() as f32
        })
        .collect();
    let pixels = drawn(&samples);
    let at = |x: usize, y: usize| &pixels[(y * SIZE.0 + x) * 3..][..3];
    let up = f64::ln(1000.0 / PITCHES.0) / f64::ln(PITCHES.1 / PITCHES.0);
    let row = SPECTRUM.1 - ((SPECTRUM.1 - SPECTRUM.0) as f64 * up) as usize;
    let (before, after) = (LEFT + 200, LEFT + 900);
    // One row is as high as one step of the spectrum, so the peak may be next
    // to it.
    let brightest = (row - 1..=row + 1).map(|y| at(after, y)[0]).max().unwrap();
    assert!(brightest > 0x84, "{brightest}");
    assert_eq!(at(before, row), PAPER);
    assert_eq!(at(after, row + 60), PAPER);
}

/// Nothing at all still gives a picture.
#[test]
fn an_empty_sound_is_drawn() {
    let _ = drawn(&[]);
}

/// Loud is the ramp's light end and silence its dark one, and labels fit any
/// length.
#[test]
fn inks_and_labels_cover_their_range() {
    assert_eq!((ink_of(-140.0), ink_of(6.0)), (PAPER, RAMP[6]));
    for seconds in [0.05, 1.0, 8.0, 59.0, 600.0] {
        let count = seconds / label_step(seconds);
        assert!((1.0..=10.0).contains(&count), "{seconds}: {count}");
    }
}
