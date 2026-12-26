//! A tick never allocates or frees, nor does `reset` or `copy_from` (ADR-0035).
//!
//! This test binary installs an allocator that aborts if any allocation or
//! deallocation happens inside `assert_no_alloc`. It is active in debug
//! builds, which is how `cargo test` runs. `assert_no_alloc` has no
//! `AllocDisabler` in release builds, so this file is empty there.

#![cfg(debug_assertions)]

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use kudelma_dsp::blend::{self, MemberFade};
use kudelma_dsp::delay::{Allpass, DelayLine};
use kudelma_dsp::dynamics::{self, Dynamics};
use kudelma_dsp::echo::{Heads, MOST_TAPS, Move, Reverser, Target, soft_limit};
use kudelma_dsp::envelope::{self, Envelope, Settings, power};
use kudelma_dsp::euclid::Pattern;
use kudelma_dsp::fft::{Complex, Dft, Fft};
use kudelma_dsp::filter::dc_blocker::DcBlocker;
use kudelma_dsp::filter::tone::{self, Tone};
use kudelma_dsp::filter::{biquad, butterworth, comb, crossover, eq, hilbert, ladder, one_pole, phaser, svf};
use kudelma_dsp::gradient_noise::Fbm;
use kudelma_dsp::hard_sync::{Shape, Synced, edge_fraction};
use kudelma_dsp::limiter::{self, Limiter, Mode};
use kudelma_dsp::loudness::LevelMatch;
use kudelma_dsp::noise::{Colour, Noise};
use kudelma_dsp::oscillator::{Blended, Pulse, Saw, Shaped, SlowWave, Triangle};
use kudelma_dsp::phase::{fraction, warp};
use kudelma_dsp::pitch_shift::{Intervals, PitchShifter};
use kudelma_dsp::random::{Drift, Rng};
use kudelma_dsp::reduce::{Dither, Hold, round_to, step_size};
use kudelma_dsp::resample::Resampler;
use kudelma_dsp::reverb::{
    Absorber, Diffuser, EarlyReflections, Fdn, LINES, PrimeTable, Settings as NetworkSettings, Taps, geometric,
};
use kudelma_dsp::sample_read::{Events, Markers, SampleRead, Source};
use kudelma_dsp::saw_table::SawTable;
use kudelma_dsp::shaper::match_table::{self, DRIVE_MODES};
use kudelma_dsp::shaper::{Curve, Order, Waveshaper};
use kudelma_dsp::slew::Slew;
use kudelma_dsp::solids::{Instrument, Settings as SolidSettings, Solid};
use kudelma_dsp::subharmonic::Subharmonic;
use kudelma_dsp::systems::bounce::Bounce;
use kudelma_dsp::systems::brownian::{Brownian, Settings as BrownianSettings};
use kudelma_dsp::systems::pulse_coupled::PulseCoupled;
use kudelma_dsp::tape::{Dropout, Lift, LiftCoefficients, LossCoefficients, SPEEDS, Stage, Wobble};
use kudelma_dsp::voice::{Allocator, Mode as VoiceMode, Note, NoteId};
use kudelma_dsp::wavetable::builtin::{Builtin, BuiltinBuilder};
use kudelma_dsp::wavetable::levels::{ALL_SAMPLES, LevelBuilder, UPPER_SAMPLES};
use kudelma_dsp::wavetable::reader::{Reader, TableView};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const RATE: f32 = 48_000.0;
/// Enough frames to fill every queue and wrap every buffer in this file.
const FRAMES: usize = 1_000;

/// Every allocator operation, including whole-group stealing and live resizing.
#[test]
fn voices_never_allocate() {
    let mut allocator = Allocator::new(16);
    assert_no_alloc(|| {
        for mode in [
            VoiceMode::Oldest,
            VoiceMode::Quietest,
            VoiceMode::Legato,
            VoiceMode::Retrigger,
        ] {
            for capacity in [16, 4, 1, 8] {
                allocator.configure(capacity, mode, 2);
                for i in 0..FRAMES {
                    allocator.begin_frame(Some(&[0.5; 16]));
                    let note = Note {
                        id: NoteId((i % 20) as u64),
                        pitch: i as f32,
                        velocity: 1.0,
                        pressure: 0.5,
                        timbre: 0.2,
                    };
                    allocator.note_on(note);
                    allocator.update_note(Note { pressure: 0.9, ..note });
                    for voice in allocator.voices_for(note.id) {
                        assert!(allocator.voices()[voice].held);
                    }
                    if i % 3 == 0 {
                        allocator.note_off(note.id);
                    }
                }
                allocator.reset();
            }
        }
    });
}

/// A test signal with falling peaks well over 1.
fn falling_peaks(i: usize) -> f32 {
    (100.0 - i as f32 * 0.05) * if i.is_multiple_of(2) { 1.0 } else { -1.0 }
}

/// The filters, including a slope change on the ladder.
#[test]
fn filters_never_allocate() {
    let mut state_variable = svf::Svf::new();
    let mut one_pole = one_pole::OnePole::new();
    let mut chain = phaser::Phaser::new();
    let mut dc = DcBlocker::new(5.0, RATE);
    let mut ladder = ladder::Ladder::new(RATE);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let x = falling_peaks(i);
            state_variable.tick(x, svf::Coefficients::new(1_000.0, 0.5, RATE));
            one_pole.tick(x, one_pole::Coefficients::new(1_000.0, RATE));
            chain.tick(x, one_pole::Coefficients::new(1_000.0, RATE), 12, 0.5);
            dc.tick(x);
            if i == 10 {
                ladder.change_slope(ladder::Slope::Db12);
            }
            let feedback = ladder.step_slope();
            let settings = ladder::Settings {
                cutoff_hz: 1_000.0,
                feedback,
                input_gain: 1.0,
                sample_rate: RATE,
            };
            ladder.tick(x, ladder::Coefficients::new(settings));
        }
        state_variable.reset();
        one_pole.reset();
        chain.reset();
        dc.reset();
        ladder.reset(ladder::Slope::Db18);
        ladder.clear_loop();
    });
}

/// The Butterworth chain in every response, and both forms of the comb,
/// with a reset and a copy.
#[test]
fn butterworth_and_comb_never_allocate() {
    let mut chain = butterworth::Butterworth::new();
    let mut peaks = comb::Comb::new(20.0, RATE);
    let mut notches = comb::Comb::new(20.0, RATE);
    let other = comb::Comb::new(20.0, RATE);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let x = falling_peaks(i) * 0.01;
            for response in [
                butterworth::Response::Low,
                butterworth::Response::High,
                butterworth::Response::All,
            ] {
                chain.tick(x, butterworth::Coefficients::new(response, 7, 1_000.0, RATE));
            }
            peaks.tick(x, comb::Settings::new(comb::Form::Peaks, 220.0, 0.9, 0.5, RATE));
            notches.tick(x, comb::Settings::new(comb::Form::Notches, 220.0, 1.0, 0.0, RATE));
        }
        chain.reset();
        peaks.reset();
        assert!(notches.copy_from(&other));
    });
}

/// The Biquad with a stable and an unstable setting, its shape and
/// response, the Quarter-Cycle Pair, and the Subharmonic through a division
/// change, a stop, and a reset.
#[test]
fn biquad_hilbert_and_subharmonic_never_allocate() {
    let mut filter = biquad::Biquad::new();
    let mut pair = hilbert::Hilbert::new();
    let mut sub = Subharmonic::new(RATE);
    assert_no_alloc(|| {
        for i in 0..20 * FRAMES {
            let x = (i as f32 * 0.0144).sin() * 0.5;
            let back = if i < FRAMES { [-1.9, 0.95] } else { [-2.1, 1.0] };
            let c = biquad::Coefficients::new([0.01, 0.02, 0.01], back);
            filter.tick(x * 0.01, c);
            let _ = (c.is_held(), c.pole_radius(), c.shape().words());
            let _ = biquad::magnitude_db(c, 1_000.0, RATE);
            let _ = pair.tick(x).envelope();
            let input = if i < 15 * FRAMES { x } else { 0.0 };
            sub.tick(input, if i < 8 * FRAMES { 2 } else { 3 });
            let _ = sub.frequency();
        }
        filter.reset();
        pair.reset();
        sub.reset();
    });
}

/// The oscillator shapes and the slow waves.
#[test]
fn shapes_never_allocate() {
    let table = SawTable::new();
    let (mut saw, mut pulse, mut triangle) = (Saw::new(), Pulse::new(), Triangle::new());
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let phase = (i as f32 * 0.013).fract();
            saw.tick(&table, phase);
            pulse.tick(&table, phase, 0.3);
            triangle.tick(phase);
            for wave in [
                SlowWave::Sine,
                SlowWave::Triangle,
                SlowWave::RampUp,
                SlowWave::RampDown,
                SlowWave::Square,
            ] {
                wave.value(f64::from(phase));
            }
        }
        saw.reset();
        pulse.reset(0.3);
        triangle.reset();
    });
}

/// The shape reader, through a fade between two shapes.
#[test]
fn a_blend_of_shapes_never_allocates() {
    let table = SawTable::new();
    let mut reader = Shaped::new();
    let mut fade = MemberFade::new(240, 0);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let phase = (i as f32 * 0.013).fract();
            let blend = fade.tick_with(i / 300 % 4, blend::Law::Linear);
            reader.tick(&table, &Blended::new(blend, 0.3), phase);
        }
        reader.reset(0.3);
    });
}

/// Every synced shape, with and without restarts.
#[test]
fn synced_shapes_never_allocate() {
    let mut synced = Synced::new();
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let phase = (i as f32 * 0.013).fract();
            let edge = (i % 37 == 0).then(|| edge_fraction(0.99, phase));
            for shape in [Shape::Sine, Shape::Saw, Shape::Triangle, Shape::Pulse { width: 0.3 }] {
                synced.tick(&shape, 0.021, edge);
            }
            synced.resume(&Shape::Saw, 0.3, 0.021);
        }
        synced.reset();
    });
}

/// The phase helpers and every warp shape.
#[test]
fn phases_never_allocate() {
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let phase = fraction(i as u64, FRAMES as u64);
            warp::bend(phase, 0.5);
            warp::s_curve(phase, -0.5);
            warp::skew(phase, 1.0);
            warp::mirror(phase);
        }
    });
}

/// Both transforms of the FFT, and the direct DFT of an odd length, work in
/// place in memory from `new`.
#[test]
fn transforms_never_allocate() {
    let (fft, dft) = (Fft::new(1_024), Dft::new(600));
    let mut data = [Complex::new(0.5, 0.0); 1_024];
    let mut bins = [Complex::default(); 300];
    let frame = [0.25; 600];
    assert_no_alloc(|| {
        fft.forward(&mut data);
        fft.inverse(&mut data);
        dft.kept_bins(&frame, &mut bins);
    });
}

/// The levels of a frame of 2,048, of one of 600 (the direct DFT), and of one
/// of 4,096, and a frame of each built-in table, built into memory from `new`.
#[test]
fn wavetable_levels_never_allocate() {
    let mut builders = [
        LevelBuilder::new(2_048),
        LevelBuilder::new(600),
        LevelBuilder::new(4_096),
    ];
    let frames = [vec![0.5; 2_048], vec![0.5; 600], vec![0.5; 4_096]];
    let mut upper = vec![0.0; UPPER_SAMPLES];
    let mut all = vec![0.0; ALL_SAMPLES];
    let mut builtins = BuiltinBuilder::new();
    assert_no_alloc(|| {
        builders[0].build(&frames[0], &mut upper);
        builders[1].build(&frames[1], &mut all);
        builders[2].build(&frames[2], &mut all);
        for table in Builtin::ALL {
            builtins.build(table, 1, &mut all);
        }
    });
}

/// Reading a table at every level and position, through a swap and its ramp,
/// a reset, and a copy.
#[test]
fn wavetable_reading_never_allocates() {
    let frames = vec![0.5; 2 * 2_048];
    let mut levels = vec![0.0; 2 * UPPER_SAMPLES];
    let mut builder = LevelBuilder::new(2_048);
    for (frame, out) in frames.chunks(2_048).zip(levels.chunks_mut(UPPER_SAMPLES)) {
        builder.build(frame, out);
    }
    let resized = vec![0.25; ALL_SAMPLES];
    let mut reader = Reader::new(RATE);
    let mut copy = Reader::new(RATE);
    assert_no_alloc(|| {
        let (Some(stored), Some(other)) = (TableView::stored(&frames, &levels, 1), TableView::resized(&resized, 2))
        else {
            return;
        };
        for i in 0..FRAMES {
            let table = if i < FRAMES / 2 { &stored } else { &other };
            let phase = (i as f32 * 0.37).fract();
            reader.tick(table, phase, i as f32 / FRAMES as f32);
        }
        copy.clone_from(&reader);
        reader.reset();
    });
}

/// Noise of each colour, with its restarts and state copy.
#[test]
fn noise_never_allocates() {
    let mut noise = Noise::new(RATE);
    let other = Noise::new(RATE);
    assert_no_alloc(|| {
        for _ in 0..FRAMES {
            for colour in [Colour::White, Colour::Pink, Colour::Brown] {
                noise.tick(colour);
            }
        }
        noise.restart(7);
        noise.restart_keeping_brown(8);
        noise.copy_brown_from(&other);
    });
}

/// A Euclidean pattern, made and read.
#[test]
fn euclid_never_allocates() {
    assert_no_alloc(|| {
        let pattern = Pattern::new(16, 5, 3);
        for step in 0..FRAMES as u32 {
            pattern.is_hit(step);
            pattern.is_first_hit(step);
        }
    });
}

/// The seeded stream, started and drawn from, and a drift's values and its
/// reset.
#[test]
fn rng_never_allocates() {
    assert_no_alloc(|| {
        let mut rng = Rng::new(7);
        let mut drift = Drift::new(7, 0.01, RATE);
        for _ in 0..FRAMES {
            rng.draw();
            drift.tick();
        }
        drift.reset();
    });
}

/// The envelope through all its stages and modes, and the slew limiter.
#[test]
fn envelope_and_slew_never_allocate() {
    let settings = Settings {
        delay: 0.0005,
        attack: 0.001,
        hold: 0.0005,
        decay: 0.001,
        sustain: 0.5,
        release: 0.001,
        mode: envelope::Mode::Adsr,
        looping: true,
        power: power(0.5),
    };
    let modes = [envelope::Mode::Adsr, envelope::Mode::Ad, envelope::Mode::Ar];
    let mut envelope = Envelope::new(RATE);
    let mut slew = Slew::new(RATE);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            // Every mode in turn, with a gate that falls and rises again,
            // so delay, hold, loop, and release all run.
            let settings = Settings {
                mode: modes[i * 3 / FRAMES],
                ..settings
            };
            envelope.tick(i % 400 < 300, settings);
            slew.tick(falling_peaks(i), 0.01, 0.01);
        }
        envelope.reset();
        slew.reset();
    });
}

/// Converting up and down, past both ends of the input.
#[test]
fn resampling_never_allocates() {
    let input = vec![0.5; FRAMES];
    let mut output = vec![0.0; FRAMES * 3];
    for to in [44_100.0, 96_000.0] {
        let resampler = Resampler::new(f64::from(RATE), to);
        assert_no_alloc(|| resampler.process(&input, 0, &mut output));
    }
}

/// The blends: a member fade through starts, reversals, waits, and cuts,
/// and the gain laws.
#[test]
fn blends_never_allocate() {
    let mut fade = MemberFade::new(48, 0);
    assert_no_alloc(|| {
        let mut sum = 0.0;
        for i in 0..FRAMES {
            let blend = fade.tick((i / 30) % 3);
            sum += blend.gain_from + blend.gain_to;
            let (left, right) = blend::pan(blend::spread_offset(i as u32 % 16, 16));
            sum += left * right * blend::unison_gain(i as u32 % 17) + blend::equal_power(0.3).0;
        }
        fade.cut(1);
        fade.reset(2);
        assert!(sum.is_finite());
    });
}

/// The delay line and the all-pass, past the point where they wrap.
#[test]
fn delays_never_allocate() {
    let mut delay = DelayLine::new(0.002, RATE);
    let mut allpass = Allpass::new(0.002, RATE);
    let other = DelayLine::new(0.002, RATE);
    let other_allpass = Allpass::new(0.002, RATE);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            delay.tick(falling_peaks(i), 20.5);
            allpass.tick(falling_peaks(i), 20.5, 0.5);
        }
        assert!(delay.copy_from(&other));
        assert!(allpass.copy_from(&other_allpass));
        delay.reset();
        allpass.reset();
    });
}

/// A reverb's parts: the network with its absorption worked out again on
/// every frame, the in-line stage, the diffuser, the early reflections at a
/// moving size, the prime lengths, a copy, and a reset.
#[test]
fn reverb_parts_never_allocate() {
    let longest = [600; LINES];
    let mut fdn = Fdn::new(longest, [100; LINES]);
    let other = Fdn::new(longest, [100; LINES]);
    let mut diffuser = Diffuser::new([100; 4]);
    let other_diffuser = Diffuser::new([100; 4]);
    let primes = PrimeTable::new(1000);
    let absorber = Absorber::new(f64::from(RATE));
    let mut line = DelayLine::new(0.05, RATE);
    let mut early = EarlyReflections::new(Taps::stratified(1, 12, 0.002, 0.035), 1.0, f64::from(RATE));
    let mut settings = NetworkSettings::new();
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let scale = 0.5 + (i as f64 / FRAMES as f64) * 0.5;
            let lengths = primes.distinct(&geometric(200.0 * scale, 500.0 * scale), &[]);
            let inline = primes.distinct(&geometric(20.0, 80.0), &lengths);
            for j in 0..LINES {
                settings.lengths[j] = lengths[j] as f64;
                settings.inline_lengths[j] = inline[j] as f64;
                settings.set_absorption(j, &absorber.absorption(lengths[j] as f64, 2.8, 0.4));
                settings.set_rate(j, 0.3 + j as f64 * 0.1, f64::from(RATE));
            }
            settings.depth = 4.0;
            settings.inline_gain = 0.5;
            let x = falling_peaks(i);
            line.write(x);
            early.set_scale(scale, f64::from(RATE));
            let _ = early.read(&line, 2.0);
            let diffused = diffuser.tick(x, &[13.0, 29.0, 43.0, 71.0], 0.5);
            fdn.tick([diffused, -diffused], &settings, (i % 3) as f32 / 2.0);
        }
        assert!(fdn.copy_from(&other));
        assert!(diffuser.copy_from(&other_diffuser));
        fdn.reset_inline();
        fdn.reset();
        diffuser.reset();
    });
}

/// A spring at a moving round trip and decay, with modulation: its ticks, a
/// copy, and a reset.
#[test]
fn the_spring_never_allocates() {
    use kudelma_dsp::reverb::spring::{Spring, SpringSettings};
    let rate = f64::from(RATE);
    let mut spring = Spring::new(rate, [[5000, 3600]; 2], [[1, 2], [3, 4]]);
    let other = Spring::new(rate, [[5000, 3600]; 2], [[1, 2], [3, 4]]);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let scale = 0.25 + 0.75 * (i as f64 / FRAMES as f64);
            let settings = SpringSettings {
                round_trips: [[4000.0 * scale, 2840.0 * scale]; 2],
                gains: [[0.5 + 0.4 * scale as f32; 2]; 2],
                damping: kudelma_dsp::filter::svf::Coefficients::new(2000.0 + 6000.0 * scale as f32, 1.414, RATE),
                depth: 24.0,
            };
            let x = falling_peaks(i);
            spring.tick([x, -x], &settings);
        }
        assert!(spring.copy_from(&other));
        spring.reset();
    });
}

/// An echo's loop parts: the heads in both moves with a changing number of
/// taps, the reversed heads with a changing window, the soft limit, and the
/// antialiased tanh.
#[test]
fn echo_parts_never_allocate() {
    let mut heads = Heads::new(100.0, RATE);
    let mut reverser = Reverser::new(480.0);
    let mut shaper = Waveshaper::new(Curve::Saturate);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let target = if i < FRAMES / 2 { 300.0 } else { 40.0 };
            let how = if i % 3 == 0 { Move::Fade } else { Move::Glide(0.1) };
            let target = Target {
                time: target,
                taps: 1 + (i / 700) % MOST_TAPS,
                shift: if i % 2_000 < 1_000 { 0.0 } else { 7.0 },
            };
            heads.tick(target, how);
            reverser.tick(if i % 500 < 250 { 96.0 } else { 300.0 });
            shaper.tick(soft_limit(falling_peaks(i) * 3.0));
        }
        heads.settle(Target::one(10.0));
        heads.move_by(|taps| 0.5 / taps.count() as f64);
        reverser.start(64.0);
        shaper.reset();
    });
}

/// A tape's parts: the wobble, the loss at a changing setting, the stage, a
/// moving speed, the dropouts, their lift, a read down to no delay, and new
/// seeds.
#[test]
fn tape_parts_never_allocate() {
    let mut wobble = Wobble::new(1, 0.25, RATE);
    let mut stage = Stage::new();
    let mut bump = eq::Section::new();
    let (mut dropout, mut lift) = (Dropout::new(1, RATE), Lift::new());
    let mut line = DelayLine::new(0.01, RATE);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let loss = LossCoefficients::new(3_000.0 + (i % 100) as f32 * 100.0, 40.0, RATE);
            stage.tick(falling_peaks(i) * 3.0, loss);
            wobble.tick();
            let speed = SPEEDS[0].toward(SPEEDS[4], (i % 100) as f32 * 0.01);
            stage.tick(falling_peaks(i), speed.loss(RATE));
            bump.tick(0.1, eq::Coefficients::new(speed.bump(0.5), RATE));
            lift.tick(0.1, LiftCoefficients::new(dropout.tick(1.0), 3_000.0, RATE));
            line.tick_from_zero(0.1, (i % 50) as f64 * 0.1);
        }
        stage.reset();
        wobble.reseed(2);
        wobble.reset();
        dropout.reseed(2);
        dropout.reset();
        lift.reset();
    });
}

/// A pitch shifter at each of Shimmer's ratios: its ticks, a copy, and a
/// reset.
#[test]
fn the_pitch_shifter_never_allocates() {
    let mut shifters = [2.0, 1.5, 0.5].map(|ratio| PitchShifter::new(ratio, 0.06, RATE));
    let mut copies = [2.0, 1.5, 0.5].map(|ratio| PitchShifter::new(ratio, 0.06, RATE));
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            for shifter in &mut shifters {
                shifter.tick(falling_peaks(i));
            }
        }
        for (copy, shifter) in copies.iter_mut().zip(&shifters) {
            assert!(copy.copy_from(shifter));
            copy.reset();
        }
    });
}

/// Three intervals of one signal: their ticks, a copy, and a reset.
#[test]
fn the_intervals_never_allocate() {
    let mut intervals = Intervals::new(RATE);
    let mut copy = Intervals::new(RATE);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            intervals.tick(falling_peaks(i));
        }
        assert!(copy.copy_from(&intervals));
        copy.reset();
    });
}

/// The curves by the antiderivative method, with the curve changing every
/// few frames, the match table read at every drive, Tone moving, and one
/// match row built.
#[test]
fn shapers_and_tone_never_allocate() {
    let mut shaper = Waveshaper::new(Curve::Saturate);
    let mut tone = Tone::new();
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let choice = (i / 50) as u32 % Curve::COUNT;
            let curve = Curve::from_choice(choice, Order::LOWEST + (i as u32 % 7));
            shaper.set_curve(curve);
            let drive = (i % 100) as f32 / 99.0;
            let m = match_table::gain(match_table::shaper_row(curve), drive)
                * match_table::gain(match_table::drive_row(i % DRIVE_MODES.len()), drive);
            let y = shaper.tick(falling_peaks(i) * 8.0) as f32 * m;
            let coefficients = tone::Coefficients::new((i % 200) as f32 / 100.0 - 1.0, RATE);
            assert!(tone.tick(y, coefficients).is_finite());
        }
        shaper.reset();
        shaper.reset_to(0.0);
        tone.reset();
        let row = match_table::build_row(|x| Curve::Fold.f(x), 0.1, 36.0, 3.0);
        assert!(row.iter().all(|db| db.is_finite()));
    });
}

/// The bit reducer's parts: the hold with jitter at a moving rate, the
/// rounding at moving bits, and the dither, then a reset and a restart.
#[test]
fn bit_reduction_never_allocates() {
    let mut hold = Hold::new(1);
    let mut dither = Dither::new(2);
    assert_no_alloc(|| {
        let mut held = 0.0;
        for i in 0..FRAMES {
            let rate = 20.0 + (i % 400) as f32 * 120.0;
            let q = step_size(1.0 + (i % 230) as f32 / 10.0);
            if hold.tick(Hold::step(rate, RATE), (i % 101) as f32 / 100.0) {
                held = round_to(falling_peaks(i) + dither.draw(q), q);
            }
            assert!(held.is_finite());
        }
        hold.reset();
        hold.restart(3);
        dither.reset();
        dither.restart(4);
    });
}

/// The limiter in each mode. Falling peaks keep every sample in the sliding
/// minimum, which fills its queue to the most it can hold.
#[test]
fn the_limiter_never_allocates() {
    let mut limiter = Limiter::new(limiter::Settings {
        ceiling: 0.9,
        lookahead: 96,
        release_seconds: 0.1,
        sample_rate: RATE,
    });
    let mut copy = Limiter::new(limiter::Settings {
        ceiling: 0.9,
        lookahead: 96,
        release_seconds: 0.1,
        sample_rate: RATE,
    });
    assert_no_alloc(|| {
        for mode in [Mode::Lookahead, Mode::Direct] {
            limiter.set_mode(mode);
            for i in 0..FRAMES {
                limiter.tick(falling_peaks(i), falling_peaks(i));
            }
            // The copy takes queues at their fullest, then runs on from there.
            assert!(copy.copy_from(&limiter));
            copy.tick(1.0, 1.0);
            limiter.reset();
        }
    });
}

/// The equaliser sections and the crossover.
#[test]
fn eq_and_crossover_never_allocate() {
    let mut section = eq::Section::new();
    let mut cut = eq::Cut::new();
    let mut crossover = crossover::Crossover::new();
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let x = falling_peaks(i);
            // A boost, then a cut built as its inverse (the matched bell).
            let shape = eq::Shape::Bell {
                hz: 1_000.0,
                gain_db: if i % 2 == 0 { 6.0 } else { -6.0 },
                q: 1.0,
            };
            section.tick(x, eq::Coefficients::new(shape, RATE));
            cut.tick(x, eq::CutCoefficients::new(eq::CutSide::Low, 100.0, RATE));
            crossover.tick(x, crossover::Coefficients::new(200.0, 2_000.0, RATE));
        }
        section.reset();
        cut.reset();
        crossover.reset();
    });
}

/// Every mode of the dynamics processor, and the level match.
#[test]
fn dynamics_and_loudness_never_allocate() {
    let mut dynamics = Dynamics::new(RATE);
    let mut level_match = LevelMatch::new(RATE);
    assert_no_alloc(|| {
        for mode in [
            dynamics::Mode::Compress,
            dynamics::Mode::Limit,
            dynamics::Mode::Expand,
            dynamics::Mode::Gate,
            dynamics::Mode::Duck,
        ] {
            let coefficients = dynamics::Coefficients::new(dynamics::Settings {
                curve: dynamics::Curve {
                    mode,
                    threshold_db: -20.0,
                    ratio: 4.0,
                    knee_db: 6.0,
                    range_db: 40.0,
                },
                detection: dynamics::Detection::Rms,
                attack_seconds: 0.01,
                hold_seconds: 0.02,
                release_seconds: 0.1,
                sample_rate: RATE,
            });
            for i in 0..FRAMES {
                let x = falling_peaks(i);
                let gain = dynamics.tick(x, coefficients);
                level_match.tick([x, x], [x * gain, x * gain]);
            }
        }
        dynamics.reset();
        level_match.reset();
    });
}

/// The envelope follower, in both detections.
#[test]
fn the_envelope_follower_never_allocates() {
    let mut follower = dynamics::follower::Follower::new();
    let coefficients = dynamics::follower::Coefficients::new(0.01, 0.15, RATE);
    assert_no_alloc(|| {
        for detection in [dynamics::Detection::Peak, dynamics::Detection::Rms] {
            for i in 0..FRAMES {
                follower.tick(falling_peaks(i), detection, coefficients);
            }
        }
        follower.reset();
    });
}

/// The sample reader: every event, both sources, a held wrap, a clone, and a
/// reset, on audio made before the check.
#[test]
fn the_sample_reader_never_allocates() {
    let audio: Vec<f32> = (0..4_000).map(|i| (i as f32 * 0.01).sin()).collect();
    let mut read = SampleRead::new(RATE);
    assert_no_alloc(|| {
        for i in 0..FRAMES {
            let end = 3_000.0 - 4.0 * (i % 200) as f64;
            let markers = Markers {
                start: 500.0,
                end,
                crossfade: 100.0,
            };
            let source = if i % 300 < 150 {
                Source::Own { speed: 1.5 }
            } else {
                Source::Cable(i as f64 * 0.003)
            };
            let events = Events {
                new_audio: i % 400 == 7,
                trigger: i % 97 == 0,
                jump: i % 131 == 0,
            };
            read.tick(&audio, source, events, &markers);
        }
        let copy = read.clone();
        read.reset();
        read = copy;
        read.tick(
            &audio,
            Source::Own { speed: 1.0 },
            Events::default(),
            &Markers {
                start: 500.0,
                end: 3_000.0,
                crossfade: 100.0,
            },
        );
    });
}

/// The living systems' algorithms: a tick, a reset, and new settings
/// allocate nothing.
#[test]
fn living_systems_never_allocate() {
    assert_no_alloc(|| {
        let mut noise = Fbm::new(3);
        let mut ball = Bounce::new();
        let mut particle = Brownian::new(Rng::new(5));
        let mut phases = PulseCoupled::new([0.0, 0.25, 0.5, 0.75]);
        for i in 0..FRAMES {
            noise.tick(0.01, (i % 8) as u32 + 1);
            if i % 300 == 0 {
                ball.release();
            }
            ball.tick(0.01, 0.6, 0.001);
            let settings = BrownianSettings::new(0.2, 0.1 + (i % 7) as f64 * 0.1, RATE);
            particle.tick(&settings);
            phases.tick(&[0.001, 0.0011, 0.0009, 0.001], 0.1);
        }
        noise.reset();
        ball.reset();
        particle.restart(Rng::new(5));
        phases.set_phases([0.0; 4]);
    });
}

/// Each struck solid, and the change from one to the next at a strike.
#[test]
fn solids_never_allocate() {
    let mut solid = Solid::new(RATE);
    assert_no_alloc(|| {
        for instrument in Instrument::ALL {
            for i in 0..FRAMES {
                let settings = SolidSettings::usual(instrument, 220.0 + i as f32);
                let _ = solid.tick(&settings, (i % 300 == 0).then_some(1.0), i % 2 == 0);
            }
        }
        solid.reset();
    });
}

/// Each plucked string, and the change from one to the next at a pluck, a bend,
/// a reset, and a copy.
#[test]
fn plucked_strings_never_allocate() {
    use kudelma_dsp::plucks::{Instrument, Plucked, Settings, Technique};
    let mut string = Plucked::new(RATE);
    let mut other = Plucked::new(RATE);
    assert_no_alloc(|| {
        for instrument in Instrument::ALL {
            for i in 0..FRAMES {
                let settings = Settings {
                    technique: Technique::ALL[i % 3],
                    ..Settings::usual(instrument, 220.0 + i as f32)
                };
                let _ = string.tick(&settings, (i % 300 == 0).then_some(1.0), i % 2 == 0);
            }
        }
        assert!(other.copy_from(&string));
        string.reset();
    });
}

/// Each drum, and the change from one to the next at a stroke, a tuned skin,
/// and a reset.
#[test]
fn drums_never_allocate() {
    use kudelma_dsp::skins::{Instrument, Settings, Skin};
    let mut skin = Skin::new(RATE, 1);
    assert_no_alloc(|| {
        for instrument in Instrument::ALL {
            for i in 0..FRAMES {
                let settings = Settings::usual(instrument, 110.0 + i as f32);
                let _ = skin.tick(&settings, (i % 300 == 0).then_some(1.0));
            }
        }
        skin.reseed(2);
        skin.reset(3);
    });
}

/// Each shaken instrument, by its gate and by a moving hand, the
/// change from one to the next, and a reset.
#[test]
fn shaken_instruments_never_allocate() {
    use kudelma_dsp::shaken::{Instrument, Play, Settings, Shaken};
    let mut shaken = Shaken::new(RATE, 1);
    assert_no_alloc(|| {
        for instrument in Instrument::ALL {
            for i in 0..FRAMES {
                let play = Play {
                    hand: (i as f32 * 0.01).sin(),
                    gate: i % 300 < 200,
                    strike: (i % 300 == 0).then_some(1.0),
                };
                let _ = shaken.tick(&Settings::usual(instrument), play);
            }
        }
        shaken.reseed(2);
        shaken.reset(3);
    });
}

/// The Additive's partials, with every setting and the drawing moving, their
/// way back into line, a new seed, and a copy.
#[test]
fn partials_never_allocate() {
    use kudelma_dsp::additive::{Bank, Settings};
    let mut bank = Bank::new(f64::from(RATE), 1);
    assert_no_alloc(|| {
        for i in 0..4 * FRAMES {
            let along = (i % FRAMES) as f64 / FRAMES as f64;
            bank.draw(|k| if k % 2 == i / 500 % 2 { along } else { 1.0 });
            bank.set(Settings {
                partials: 1 + i % 64,
                slope: 4.0 * along - 2.0,
                balance: 2.0 * along - 1.0,
                stretch: along,
                drift: 1.0 - along,
            });
            bank.advance_read_at(0.001, 0.002);
            let _ = bank.partials().at(along);
        }
        bank.set(Settings::DEFAULT);
        for _ in 0..FRAMES {
            bank.advance(0.001);
        }
        let mut copy = bank;
        copy.restart(2);
        copy.settle();
        copy.advance(0.001);
    });
}

/// Each bowed string with each technique, by its gate and by a moving arm, the
/// change from one to the next, a copy, and a reset. Then a section whose players
/// come and go.
#[test]
fn bowed_strings_never_allocate() {
    use kudelma_dsp::bowed::section::{self, Section};
    use kudelma_dsp::bowed::{Bowed, Instrument, Play, Settings, Technique};
    let play = |i: usize| Play {
        hz: 220.0 + i as f32 * 0.1,
        gate: i % 300 < 200,
        strike: i.is_multiple_of(300).then_some(1.0),
        arm: (i as f32 * 0.001).sin(),
    };
    let (mut bowed, other) = (Bowed::new(RATE, 1), Bowed::new(RATE, 2));
    let (mut players, others) = (
        Section::new(RATE, &[1; section::SEEDS]),
        Section::new(RATE, &[2; section::SEEDS]),
    );
    assert_no_alloc(|| {
        for instrument in Instrument::ALL {
            for technique in Technique::ALL {
                let settings = Settings {
                    technique,
                    ..Settings::usual(instrument)
                };
                for i in 0..FRAMES {
                    let _ = bowed.tick(&settings, play(i));
                }
            }
            for count in [2, 12] {
                let settings = section::Settings {
                    players: count,
                    ..section::Settings::usual(instrument)
                };
                for i in 0..FRAMES {
                    let _ = players.tick(&settings, play(i));
                }
            }
        }
        bowed.reseed(2);
        let _ = bowed.copy_from(&other);
        bowed.reset(3);
        players.reseed(&[2; section::SEEDS]);
        let _ = players.copy_from(&others);
        players.reset(&[3; section::SEEDS]);
    });
}
