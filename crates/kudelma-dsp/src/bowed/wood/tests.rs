//! What the wooden body does to a steady wave.

use super::*;

/// How much louder a wave at `hz` comes out of `body` with `share` of it through
/// the body, in decibels.
fn gain_of(body: &Body, hz: f32, rate: f32, share: f32) -> f32 {
    let mut wood = Wood::new(body, rate);
    let mut top = 0.0f32;
    for i in 0..rate as usize {
        let out = wood.mixed(
            (f64::from(TAU) * f64::from(hz) * i as f64 / f64::from(rate)).sin() as f32,
            share,
        );
        if i > rate as usize / 2 {
            top = top.max(out.abs());
        }
    }
    20.0 * top.log10()
}

/// How much louder a wave at `hz` comes out of a viola's body, in decibels.
fn gain(hz: f32, rate: f32) -> f32 {
    gain_of(&VIOLA, hz, rate, 1.0)
}

/// Its peaks stand above the dip between them, and both ends are cut.
#[test]
fn the_body_has_its_peaks() {
    let dip = gain(585.0, 48_000.0);
    for hz in [245.0, 360.0, 450.0, 780.0, 2100.0] {
        let peak = gain(hz, 48_000.0);
        assert!(peak > dip + 6.0, "{hz} Hz: {peak} dB, and {dip} dB in the dip");
    }
    assert!(gain(40.0, 48_000.0) < -15.0);
    assert!(gain(12_000.0, 48_000.0) < -10.0);
}

/// It is the same body at every sample rate.
#[test]
fn the_body_is_the_same_at_every_rate() {
    for hz in [100.0, 245.0, 450.0, 585.0, 1000.0, 2100.0, 5000.0] {
        let here = gain(hz, 48_000.0);
        for rate in [44_100.0, 96_000.0] {
            let there = gain(hz, rate);
            assert!((here - there).abs() < 1.0, "{hz} Hz at {rate}: {there}, not {here}");
        }
    }
}

/// The wave without the body comes out as late as the one with it, so the two
/// can be mixed.
#[test]
fn both_waves_come_out_together() {
    for share in [0.0, 1.0] {
        let mut wood = Wood::new(&VIOLA, 48_000.0);
        for i in 0..PARTS {
            let out = wood.mixed(if i == 0 { 1.0 } else { 0.0 }, share);
            assert_eq!(out != 0.0, i == PARTS - 1, "{share} at {i}: {out}");
        }
    }
}

/// What [`answer`] says of a body is what the body does, for the wave without
/// the body, the usual mix, and the body alone. The sections work in 32 bits,
/// which costs the double bass up to half a decibel far down its cut at 96 kHz.
#[test]
fn the_answer_is_what_the_body_does() {
    for (body, near) in [(VIOLIN, 0.1), (BASS, 1.0)] {
        for share in [0.0, 0.8, 1.0] {
            for hz in [100.0, 440.0, 1500.0, 4000.0, 9000.0] {
                let told = 20.0 * answer(&body, hz, share).log10();
                let done = gain_of(&body, hz, 96_000.0, share);
                assert!((told - done).abs() < near, "{share} at {hz} Hz: {told}, not {done}");
            }
        }
    }
}

/// The wave without the body has the body's high cut too: no instrument sounds
/// far above its body. Well over an octave above the cut, a string alone is as
/// far down as a cut of two poles takes it, and the usual mix is no louder.
#[test]
fn the_plain_wave_has_the_high_cut() {
    for body in [VIOLIN, VIOLA, CELLO, BASS, GAMBA, ERHU] {
        let Part::HighCut(cut) = body[PARTS - 1] else {
            panic!("a high cut")
        };
        let hz = 2.5 * cut;
        let plain = gain_of(&body, hz, 96_000.0, 0.0);
        let usual = gain_of(&body, hz, 96_000.0, 0.8);
        let alone = -10.0 * (1.0 + (hz / cut).powi(4)).log10();
        assert!((plain - alone).abs() < 3.0, "{cut} Hz: {plain}, not {alone}");
        assert!(usual < plain + 3.0, "{cut} Hz: {usual} over {plain}");
    }
}

/// The violin's top follows the Iowa takes: against the first partials of its
/// highest string, near 800 Hz, the usual mix is no lower from 2 to 5 kHz, and
/// 3 dB higher or more near 3 kHz. It is still within 3 dB at 6.3 kHz, and falls
/// from there.
#[test]
fn the_violin_is_bright_up_to_six_kilohertz() {
    let at = |hz: f32| 20.0 * answer(&VIOLIN, hz, 0.8).log10();
    let low = at(800.0);
    for hz in [2000.0, 3150.0, 4000.0, 5000.0] {
        let over = at(hz) - low;
        assert!((0.0..=8.0).contains(&over), "{hz} Hz: {over} dB");
    }
    assert!(at(3150.0) > low + 3.0, "{}", at(3150.0) - low);
    assert!((at(6300.0) - low).abs() < 3.0, "{}", at(6300.0) - low);
    assert!(at(8000.0) < low - 3.0 && at(12_000.0) < low - 8.0);
}

/// The double bass's top leans towards the Iowa takes: against its partials near
/// 110 Hz the usual mix is 6 dB down or more from 500 Hz to 2 kHz, with no hill
/// there, and not so far down that its high notes must be made much louder.
#[test]
fn the_double_bass_falls_from_its_low_partials() {
    let at = |hz: f32| 20.0 * answer(&BASS, hz, 0.8).log10();
    let low = at(110.0);
    for hz in [500.0, 800.0, 1000.0, 2000.0] {
        let under = low - at(hz);
        assert!((6.0..=12.0).contains(&under), "{hz} Hz: {under} dB");
    }
}

/// The wave without the body loses what lies below the body's low cut, so the slow
/// push of a bow that turns is not heard, while a tone in the range passes.
#[test]
fn the_plain_wave_has_no_slow_push() {
    for body in [VIOLIN, VIOLA, CELLO, BASS, GAMBA, ERHU] {
        let mut wood = Wood::new(&body, 48_000.0);
        // A push that stays: a bow that goes one way.
        let left = (0..48_000).map(|_| wood.mixed(1.0, 0.0)).last().expect("a second");
        assert!(left.abs() < 1e-3, "{left}");
        let Part::LowCut(cut) = body[0] else {
            panic!("a low cut")
        };
        let mut wood = Wood::new(&body, 48_000.0);
        let loudest = |hz: f32, wood: &mut Wood| {
            (0..48_000)
                .map(|i| wood.mixed((TAU * hz * i as f32 / 48_000.0).sin(), 0.0).abs())
                .skip(24_000)
                .fold(0.0, f32::max)
        };
        let (below, above) = (loudest(cut / 4.0, &mut wood), loudest(cut * 2.0, &mut wood));
        assert!(below < 0.1 && above > 0.9, "{cut} Hz: {below}, {above}");
    }
}

/// A body dies away at every sample rate, also at low ones where its cut is
/// above half of the rate.
#[test]
fn every_body_is_stable_at_every_rate() {
    for body in [VIOLIN, VIOLA, CELLO, BASS, GAMBA, ERHU] {
        for rate in [8_000.0, 11_025.0, 12_000.0, 16_000.0, 48_000.0, 192_000.0] {
            let mut wood = Wood::new(&sized(&body, 0.9), rate);
            let sound: Vec<f32> = (0..rate as usize)
                .map(|i| wood.mixed(if i == 0 { 1.0 } else { 0.0 }, 1.0))
                .collect();
            let end = &sound[sound.len() - 100..];
            assert!(end.iter().all(|x| x.abs() < 1e-3), "{rate}: {}", end[0]);
        }
    }
}

/// A new body for a string that a bow pushes to one side gives no thump: it starts
/// where the string rests.
#[test]
fn a_new_body_starts_where_the_string_rests() {
    for body in [VIOLIN, VIOLA, CELLO, BASS, GAMBA, ERHU] {
        let mut old = Wood::new(&body, 48_000.0);
        for _ in 0..48_000 {
            let _ = old.mixed(0.5, 0.8);
        }
        let new = Wood::after(&sized(&body, 1.1), 48_000.0, &old);
        for share in [0.0, 0.8, 1.0] {
            let mut new = new;
            let loudest = (0..4_800).map(|_| new.mixed(0.5, share).abs()).fold(0.0f32, f32::max);
            assert!(loudest < 1e-3, "{share}: {loudest}");
        }
        let mut fresh = Wood::new(&sized(&body, 1.1), 48_000.0);
        let thump = (0..4_800).map(|_| fresh.mixed(0.5, 0.0).abs()).fold(0.0, f32::max);
        assert!(thump > 0.3, "{thump}");
    }
}
