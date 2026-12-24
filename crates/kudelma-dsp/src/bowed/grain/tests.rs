//! The body's many small resonances.

use super::*;

/// How long the violins' bridges take to die by 60 dB at two frequencies, in
/// hertz and seconds: from their Q, near 20 at 1 kHz and 30 at 3 kHz.
const MEASURED: [(f32, f32); 2] = [(1000.0, 0.055), (4000.0, 0.020)];

/// How long the network takes to die by 60 dB after held sines near `hz` stop,
/// read from the fall of their summed power from 5 to 25 dB below where it was.
/// One sine beats between neighbouring resonances, so twelve within half an
/// octave are summed, as a band of noise would be.
fn dies_after(hz: f32, rate: f32) -> f32 {
    let held = (0.3 * rate) as usize;
    let window = (0.0005 * rate) as usize;
    let mut levels = vec![0.0f64; (0.2 * rate) as usize / window];
    for n in 0..12 {
        let at = hz * 2f32.powf((n as f32 - 5.5) / 24.0);
        let mut grain = Grain::new(rate, 1.0, 1.0);
        let mut memory = vec![0.0; capacity(rate)];
        for i in 0..held + levels.len() * window {
            let x = if i < held {
                (f64::from(TAU) * f64::from(at) * i as f64 / f64::from(rate)).sin() as f32
            } else {
                0.0
            };
            // The most of the network, and the plain sound dies at once.
            let y = grain.tick(&mut memory, x, 1.0 / MIX);
            if i >= held {
                levels[(i - held) / window] += f64::from(y * y);
            }
        }
    }
    let levels: Vec<f64> = levels.iter().map(|power| 10.0 * (power + 1e-30).log10()).collect();
    let top = levels[0];
    let five = levels.iter().position(|&l| l < top - 5.0).unwrap();
    let twenty_five = levels.iter().position(|&l| l < top - 25.0).unwrap();
    (3 * (twenty_five - five) * window) as f32 / rate
}

/// The network dies about as the violins' bridges do, within a fifth, at their
/// frequencies, and higher sounds die sooner.
#[test]
fn the_resonances_die_as_a_violins_do() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for (hz, seconds) in MEASURED {
            let dies = dies_after(hz, rate);
            assert!(
                (dies / seconds - 1.0).abs() < 0.2,
                "{hz} Hz at {rate}: {dies} s, not {seconds}"
            );
        }
        assert!(dies_after(2000.0, rate) < dies_after(700.0, rate));
    }
}

/// With the whole network heard, sines from 1 to 5 kHz come out about as loud as
/// they go in, on average, on a violin and on larger bodies.
#[test]
fn the_network_keeps_the_level() {
    for size in [1.0, 2.0, 4.2] {
        for rate in [48_000.0, 96_000.0] {
            let db = sine_level(rate, size);
            assert!(db.abs() < 1.0, "size {size} at {rate}: {db} dB");
        }
    }
}

/// A body without small resonances passes the sound as it is.
#[test]
fn none_passes_the_sound() {
    let mut grain = Grain::new(48_000.0, 1.0, 0.0);
    let mut memory = vec![0.0; capacity(48_000.0)];
    for x in [0.5, -0.25, 1.0] {
        assert_eq!(grain.tick(&mut memory, x, 1.0), x);
    }
}

/// The memory holds the longest delays of the largest body at every rate.
#[test]
fn the_memory_is_large_enough() {
    for rate in [44_100.0, 96_000.0, 192_000.0] {
        let grain = Grain::new(rate, 10.0, 1.0);
        let end = grain.end.into_iter().max().unwrap();
        assert!(end <= capacity(rate));
    }
}

/// The mean power gain of the whole network for sines from 1 to 5 kHz, in dB.
fn sine_level(rate: f32, size: f32) -> f32 {
    let mut total = 0.0f64;
    let count = 48;
    for n in 0..count {
        let hz = 1000.0 * 5f32.powf(n as f32 / (count - 1) as f32);
        let mut grain = Grain::new(rate, size, 1.0);
        let mut memory = vec![0.0; capacity(rate)];
        let (mut into, mut out) = (0.0f64, 0.0f64);
        for i in 0..(0.4 * rate) as usize {
            let x = (f64::from(TAU) * f64::from(hz) * i as f64 / f64::from(rate)).sin() as f32;
            let y = grain.tick(&mut memory, x, 1.0 / MIX);
            if i > (0.2 * rate) as usize {
                into += f64::from(x * x);
                out += f64::from(y * y);
            }
        }
        total += out / into;
    }
    (10.0 * (total / f64::from(count)).log10()) as f32
}

/// The exact answer is what the network gives a steady sine, resonance by
/// resonance, at every rate and size.
#[test]
fn the_exact_answer_is_what_a_sine_gets() {
    for (rate, size) in [(44_100.0, 1.0), (48_000.0, 1.0), (96_000.0, 1.0), (48_000.0, 2.7)] {
        let grain = Grain::new(rate, size, 1.0);
        for n in 0..12 {
            let hz = 300.0 * 20f32.powf(n as f32 / 11.0) + 7.0 * n as f32;
            let mut running = grain;
            let mut memory = vec![0.0; capacity(rate)];
            let (mut into, mut out) = (0.0f64, 0.0f64);
            let total = (1.5 * rate) as usize;
            for i in 0..total {
                let x = (f64::from(TAU) * f64::from(hz) * i as f64 / f64::from(rate)).sin() as f32;
                let y = running.tick(&mut memory, x, 0.8);
                if i > total / 2 {
                    into += f64::from(x * x);
                    out += f64::from(y * y);
                }
            }
            let measured = 10.0 * (out / into).log10();
            let said = 20.0 * f64::from(grain.exact(hz, 0.8, rate)).log10();
            assert!(
                (measured - said).abs() < 0.2,
                "{hz} Hz at {rate} Hz, size {size}: measured {measured:.2} dB, exact {said:.2} dB"
            );
        }
    }
}
