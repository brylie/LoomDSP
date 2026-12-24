use super::*;

/// Plays `seconds` of the cymbal with `settings`, struck once at the start.
fn play(settings: &Settings, velocity: f32, seconds: f32) -> Vec<f32> {
    let rate = 48_000.0;
    let mut hat = Cymbal::new(rate, 7);
    (0..(seconds * rate) as usize)
        .map(|i| hat.tick(settings, (i == 0).then_some(velocity)))
        .collect()
}

/// The level from `from` to `to` seconds, in decibels.
fn level(samples: &[f32], from: f32, to: f32) -> f32 {
    let part = &samples[(from * 48_000.0) as usize..(to * 48_000.0) as usize];
    let power = part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32;
    10.0 * (power + 1e-20).log10()
}

/// A closed hi-hat dies far sooner than an open one.
#[test]
fn closed_is_shorter_than_open() {
    let closed = play(&Settings::usual(Instrument::HiHat), 1.0, 1.0);
    let open = play(
        &Settings {
            pedal: 0.0,
            ..Settings::usual(Instrument::HiHat)
        },
        1.0,
        1.0,
    );
    let closed_drop = level(&closed, 0.0, 0.02) - level(&closed, 0.4, 0.5);
    let open_drop = level(&open, 0.0, 0.02) - level(&open, 0.4, 0.5);
    assert!(
        closed_drop > open_drop + 20.0,
        "closed {closed_drop} dB, open {open_drop} dB"
    );
}

/// Every sample is finite and below full scale, for every pedal and place.
#[test]
fn stays_bounded() {
    for pedal in [0.0, 0.5, 0.7, 1.0] {
        for place in [0.0, 1.0] {
            let settings = Settings {
                pedal,
                place,
                ..Settings::usual(Instrument::HiHat)
            };
            let out = play(&settings, 1.0, 0.5);
            assert!(
                out.iter().all(|x| x.is_finite() && x.abs() < 1.0),
                "pedal {pedal} place {place}"
            );
        }
    }
}

/// Half-way, the plates sizzle against each other.
#[test]
fn half_open_sizzles() {
    let mut hat = Cymbal::new(48_000.0, 7);
    let half = Settings {
        pedal: 0.6,
        ..Settings::usual(Instrument::HiHat)
    };
    let mut most: f32 = 0.0;
    for i in 0..4800 {
        hat.tick(&half, (i == 0).then_some(1.0));
        most = most.max(hat.sizzles());
    }
    assert!(most > 0.01, "sizzle {most}");
}

/// Closing the pedal on a ringing open hat claps the plates and stops the ring.
#[test]
fn closing_chokes() {
    let rate = 48_000.0;
    let mut hat = Cymbal::new(rate, 7);
    let open = Settings {
        pedal: 0.0,
        ..Settings::usual(Instrument::HiHat)
    };
    let closed = Settings::usual(Instrument::HiHat);
    let mut out = Vec::new();
    for i in 0..(rate as usize) {
        let settings = if i < 12_000 { &open } else { &closed };
        out.push(hat.tick(settings, (i == 0).then_some(1.0)));
    }
    // The pedal closes at 0.25 s; a quarter second later the ring is gone.
    let before = level(&out, 0.2, 0.25);
    let after = level(&out, 0.45, 0.5);
    assert!(before - after > 30.0, "before {before} dB, after {after} dB");
}

/// The pedal at each sample of a close: open for 0.1 s, then the moves of
/// `foot` from that time on, held at its last value.
fn foot_moves(foot: impl Fn(f32) -> f32) -> f32 {
    let rate = 48_000.0;
    let mut hat = Cymbal::new(rate, 7);
    (0..(0.6 * rate) as usize)
        .map(|i| {
            let t = i as f32 / rate;
            let pedal = if t < 0.1 { 0.0 } else { foot(t - 0.1) };
            hat.tick(
                &Settings {
                    pedal,
                    ..Settings::usual(Instrument::HiHat)
                },
                None,
            )
        })
        .fold(0.0_f32, |most, x| most.max(x.abs()))
}

/// Only a quick, long close claps hard: the chick. A slow close, a nudge
/// across the pressed point, a slow staircase, and one small step of a controller hardly do, while a foot
/// held half-way and then slammed does (cymbal.md, rule 2).
#[test]
fn only_a_quick_close_claps() {
    let slam = foot_moves(|t| if t < 0.005 { 0.0 } else { 1.0 });
    let quick = foot_moves(|t| (t / 0.01).min(1.0));
    let slow = foot_moves(|t| (t / 0.4).min(1.0));
    assert!(quick > 0.8 * slam, "a 10 ms close {quick} against a slam {slam}");
    let nudge = foot_moves(|t| if t < 0.2 { 0.88 } else { 0.92 });
    let stairs = foot_moves(|t| (0.6 + (t / 0.04).floor() * 0.05).min(1.0));
    let step = foot_moves(|t| if t < 0.2 { 0.896 } else { 0.904 });
    let held_then_slammed = foot_moves(|t| if t < 0.2 { 0.5 } else { 1.0 });
    for (name, peak) in [("slow", slow), ("nudge", nudge), ("stairs", stairs), ("step", step)] {
        assert!(peak < 0.2 * slam, "{name} {peak} against a slam {slam}");
    }
    assert!(
        held_then_slammed > 0.5 * slam,
        "held then slammed {held_then_slammed} against {slam}"
    );
}

/// Every cymbal's table of where the modes lie rises, starts at no mode and
/// ends at every mode, and puts each mode inside it.
#[test]
fn the_modes_fill_their_table() {
    for instrument in Instrument::ALL {
        let kind = instrument.kind();
        assert_eq!(kind.modes.first().map(|&(_, n)| n), Some(0.0));
        assert_eq!(kind.modes.last().map(|&(_, n)| n), Some(MODES as f32));
        assert!(kind.modes.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 > w[0].1));
        let mut last = 0.0;
        for (k, hz) in kind.naturals().into_iter().enumerate() {
            assert!(hz > last && hz <= kind.highest(), "mode {k} at {hz}");
            last = hz;
        }
    }
}

/// The cheap damping a moving pedal uses gives each mode the turn that
/// mixing the open and the closed loss gives, in its angle and its shrink.
#[test]
fn the_quick_damping_rings_as_long() {
    let rate = 48_000.0;
    let mut hat = Cymbal::new(rate, 1);
    let settings = Settings::usual(Instrument::HiHat);
    let _ = hat.tick(&settings, Some(0.5));
    for (ring, press) in [(1.0, 0.0), (1.0, 1.0), (2.0, 0.3), (0.5, 0.7)] {
        for k in [0, LOW - 1, LOW, MODES / 2, MODES - 1] {
            let [open, closed] = hat.losses[k];
            let seconds = LN_1000 / (rate * ((1.0 - press) * open / ring + press * closed));
            let (cos, sin) = hat.damp(k, ring, press, 0.0);
            let (want_cos, want_sin) = turn(hat.hz[k], seconds, rate).unwrap_or((0.0, 0.0));
            assert!((cos - want_cos).abs() < 1e-6, "mode {k}: cos {cos} against {want_cos}");
            assert!((sin - want_sin).abs() < 1e-6, "mode {k}: sin {sin} against {want_sin}");
        }
    }
}

/// How bright a stretch of sound is: the level of its slope against its
/// level, which grows with the share of high tones.
fn brightness(samples: &[f32], from: f32, to: f32) -> f32 {
    let part = &samples[(from * 48_000.0) as usize..(to * 48_000.0) as usize];
    let slope: f32 = part.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    let power: f32 = part.iter().map(|x| x * x).sum();
    (slope / (power + 1e-20)).sqrt()
}

/// On closed plates, a harder stroke rings brighter after it lands, not
/// only in its first milliseconds, as in both recorded hats (cymbal.md,
/// the pressed hiss).
#[test]
fn a_harder_stroke_rings_brighter_closed() {
    let closed = Settings::usual(Instrument::HiHat);
    let soft = brightness(&play(&closed, 0.3, 0.2), 0.02, 0.15);
    let hard = brightness(&play(&closed, 1.0, 0.2), 0.02, 0.15);
    assert!(hard > 1.1 * soft, "hard {hard} against soft {soft}");
}

/// The chick is a knock: the whole rim meets at once, so a slammed pedal
/// with no stroke is loudest in its first two milliseconds (cymbal.md, the
/// chick).
#[test]
fn the_chick_knocks_at_once() {
    let rate = 48_000.0;
    let mut hat = Cymbal::new(rate, 7);
    let out: Vec<f32> = (0..(0.2 * rate) as usize)
        .map(|i| {
            let pedal = if i < (0.1 * rate) as usize { 0.0 } else { 1.0 };
            hat.tick(
                &Settings {
                    pedal,
                    ..Settings::usual(Instrument::HiHat)
                },
                None,
            )
        })
        .collect();
    // The level over each millisecond from the slam on.
    let ms: Vec<f32> = out[(0.1 * rate) as usize..]
        .chunks(48)
        .map(|c| c.iter().map(|x| x * x).sum::<f32>())
        .collect();
    let loudest = ms
        .iter()
        .enumerate()
        .fold((0, 0.0), |b, (i, &p)| if p > b.1 { (i, p) } else { b });
    assert!(loudest.0 <= 1, "loudest {} ms after the slam", loudest.0);
}

/// The stick's click is the same sound at any sample rate: driven by one
/// touch, its energy in each second and its peak agree from 44.1 to 96 kHz.
#[test]
fn the_click_is_the_same_at_any_rate() {
    let click = |rate: f32| {
        let mut mallet = Mallet::new();
        let mut click = Click::new();
        mallet.strike(0.0001, 0.5, rate);
        click.strike(1.0, 0.5, rate);
        let out: Vec<f32> = (0..(0.002 * rate) as usize)
            .map(|_| click.tick(mallet.tick().0))
            .collect();
        let energy = out.iter().map(|x| x * x).sum::<f32>() / rate;
        (energy, out.iter().fold(0.0, |a: f32, b| a.max(b.abs())))
    };
    let (energy, peak) = click(48_000.0);
    for rate in [44_100.0, 88_200.0, 96_000.0] {
        let (e, p) = click(rate);
        let db = 10.0 * (e / energy).log10();
        assert!(db.abs() < 0.5, "{rate} Hz: {db} dB from 48 kHz");
        assert!(
            (0.85..1.2).contains(&(p / peak)),
            "{rate} Hz: peak {} of 48 kHz",
            p / peak
        );
    }
}

/// A quieted click stays silent for every push after, as the chick's knock
/// is given no click.
#[test]
fn a_quiet_click_is_silent() {
    let mut click = Click::new();
    click.strike(1.0, 0.5, 48_000.0);
    assert!(click.tick(0.01) != 0.0);
    click.quiet();
    assert_eq!(click.tick(0.03), 0.0);
    assert_eq!(click.tick(0.0), 0.0);
    // A chick on plates a stick just struck quiets the stick's click.
    let mut hat = Cymbal::new(48_000.0, 7);
    let open = Settings {
        pedal: 0.0,
        ..Settings::usual(Instrument::HiHat)
    };
    hat.tick(&open, Some(1.0));
    assert!(hat.click.gain != 0.0);
    for _ in 0..4800 {
        hat.tick(&open, None);
    }
    for _ in 0..64 {
        hat.tick(&Settings::usual(Instrument::HiHat), None);
    }
    assert_eq!(hat.click.gain, 0.0);
}

/// Below 4 kHz the modes lie at a flat plate's density, sqrt(3) S / (c h) a
/// hertz, for the plate in the kind's comment: S = 0.088 m^2, c = 3700 m/s,
/// h = 1.4 mm (an assumption).
#[test]
fn the_modes_lie_at_a_plates_density() {
    let plate = 3f32.sqrt() * 0.088 / (3700.0 * 0.0014);
    let kind = Instrument::HiHat.kind();
    for hz in [450.0, 700.0, 1500.0, 3000.0] {
        let density = kind.density(hz);
        assert!(
            (density / plate - 1.0).abs() < 0.03,
            "{hz} Hz: {density} against {plate}"
        );
    }
}

/// Open, each mode above the knee rings as many cycles as any other, within
/// the plate's spread; below it, a mode rings shorter than that.
#[test]
fn open_modes_ring_as_many_cycles() {
    let kind = Instrument::HiHat.kind();
    for (k, &hz) in kind.naturals().iter().enumerate() {
        let cycles = open_time(kind, hz, k) * hz;
        let most = kind.open_cycles * kind.open_spread.sqrt();
        if hz >= KNEE {
            assert!(
                (kind.open_cycles / kind.open_spread.sqrt()..=most).contains(&cycles),
                "{hz} Hz: {cycles}"
            );
        } else {
            let cut = (hz / KNEE).powi(2);
            assert!(cycles <= most * cut * 1.0001, "{hz} Hz: {cycles}");
        }
    }
}

/// Open, the wash dies with the high modes: a second and a half after a
/// stroke, the top of the sound has fallen as far as the partials have, so
/// no bare hiss is left ringing. Measured as the top octave against the octave
/// of 4 to 8 kHz, which the partials carry.
#[test]
fn the_open_wash_dies_with_the_partials() {
    let open = Settings {
        pedal: 0.0,
        ..Settings::usual(Instrument::HiHat)
    };
    let out = play(&open, 1.0, 2.0);
    let band = |lo: f32, from: f32| {
        let mut high = svf::Svf::new();
        let filter = svf::Coefficients::new(lo, 0.7, 48_000.0);
        let passed: Vec<f32> = out.iter().map(|&x| high.tick(x, filter).high).collect();
        level(&passed, from, from + 0.1)
    };
    let early = band(12_000.0, 0.1) - band(4000.0, 0.1);
    let late = band(12_000.0, 1.5) - band(4000.0, 1.5);
    assert!(
        late < early + 3.0,
        "the top against the middle: {early} dB early, {late} dB late"
    );
}

/// A groove of closed eighths, an open stroke closed by the next, half-open
/// strokes and a foot chick, through `hat`; `nudge` runs once after the first
/// stroke.
fn groove(hat: &mut Cymbal, nudge: impl FnOnce(&mut Cymbal)) -> Vec<f32> {
    let rate = 48_000.0;
    let eighth = (0.27 * rate) as usize;
    let mut nudge = Some(nudge);
    (0..16 * eighth)
        .map(|i| {
            let step = i / eighth;
            let pedal = match step {
                3 => 0.0,
                6 | 7 => 0.6,
                11 => 0.0,
                _ => 1.0,
            };
            let settings = Settings {
                pedal,
                ..Settings::usual(Instrument::HiHat)
            };
            let strike =
                (i.is_multiple_of(eighth) && step != 12).then_some(if step.is_multiple_of(2) { 0.9 } else { 0.5 });
            let out = hat.tick(&settings, strike);
            if i == 1
                && let Some(nudge) = nudge.take()
            {
                nudge(hat);
            }
            out
        })
        .collect()
}

/// Two hats whose state differs by a rounding-sized amount stay within
/// that much of each other through a groove: no noise draw waits on a
/// computed value crossing an edge, so the same patch plays the same
/// waveform on every machine (hard rule 3).
#[test]
fn rounding_never_moves_the_noise() {
    let plain = groove(&mut Cymbal::new(48_000.0, 7), |_| {});
    // A nudge of a few rounding steps, and one ten times larger: the hats
    // part in proportion to it (about a tenth of it), never by a new noise.
    // With a gated draw, a nudge of 1e-5 parted them by 0.21.
    for nudge in [1e-5f32, 1e-4] {
        let nudged = groove(&mut Cymbal::new(48_000.0, 7), |hat| hat.even *= 1.0 + nudge);
        let most = plain
            .iter()
            .zip(&nudged)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(most < nudge, "a nudge of {nudge} parts the hats by {most}");
    }
}

/// A chick on a fresh hat, before any stroke, still ticks with contact hiss:
/// the contact band is tuned from the start.
#[test]
fn a_chick_before_any_stroke_hisses() {
    let mut hat = Cymbal::new(48_000.0, 7);
    assert!(hat.contact.gain != 0.0, "the contact band is not tuned");
    let (mut hiss, mut out): (f32, f32) = (0.0, 0.0);
    // Open for 0.1 s, so the followed foot is open too, then slammed shut.
    for i in 0..7200 {
        let settings = Settings {
            pedal: if i < 4800 { 0.0 } else { 1.0 },
            ..Settings::usual(Instrument::HiHat)
        };
        out = out.max(hat.tick(&settings, None).abs());
        hiss = hiss.max(hat.contact.level);
    }
    assert!(hiss > 0.0 && out > 0.0, "hiss {hiss}, out {out}");
}
