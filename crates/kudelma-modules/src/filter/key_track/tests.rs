use crate::filter::slope::SLOPE;
use crate::filter::test_support::{CONFIG, RATE, params_with, process, sine};
use crate::filter::{LADDER, ONEPOLE, SVF};
use kudelma_core::{Module, ModuleDescriptor, ModuleRole};

/// Every filter with key tracking.
const FILTERS: [&ModuleDescriptor; 4] = [&SVF, &ONEPOLE, &LADDER, &SLOPE];

/// The index of `d`'s parameter `name`.
fn param(d: &ModuleDescriptor, name: &str) -> usize {
    d.params.iter().position(|param| param.name == name).unwrap()
}

/// A filter of `d` with the parameters `set` over the defaults, at rest.
fn filter(d: &'static ModuleDescriptor, set: &[(&str, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = d.role else {
        unreachable!("a filter makes sound")
    };
    let mut module = create(&CONFIG);
    let set: Vec<(usize, f32)> = set.iter().map(|&(name, value)| (param(d, name), value)).collect();
    for (index, value) in params_with(d.params, &set).into_iter().enumerate() {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// The cutoff `module` used last, in Hz.
fn used(module: &dyn Module) -> f32 {
    let mut values = [0.0];
    module.displays(&mut values);
    values[0]
}

/// A tone long enough for a filter to settle.
fn tone() -> Vec<f32> {
    sine(440.0, 0.5, 0.05)
}

/// Runs `module` with the note `pitch` held, in blocks of `block`.
fn play(module: &mut dyn Module, d: &ModuleDescriptor, pitch: f32, block: usize) -> Vec<Vec<f32>> {
    let input = tone();
    let (zeros, note) = (vec![0.0; input.len()], vec![pitch; input.len()]);
    process(module, &[&input, &zeros, &note], d.outputs.len(), block)
}

/// With the switch off, no note changes a bit of the sound, a broken one
/// included, and with it on, neither does an unpatched jack, which is
/// middle C.
#[test]
fn off_or_unpatched_the_sound_is_the_same_bits() {
    for d in FILTERS {
        let plain = play(&mut *filter(d, &[("key_track", 0.0)]), d, 0.0, 512);
        for pitch in [0.1, -0.3, 1.0e30, f32::INFINITY, f32::NAN] {
            let mut off = filter(d, &[("key_track", 0.0), ("key_track_amount", 2.0)]);
            assert_eq!(play(&mut *off, d, pitch, 512), plain, "{} off, {pitch}", d.name);
        }
        for amount in [0.0, 0.5, 1.0, 2.0] {
            let mut on = filter(d, &[("key_track", 1.0), ("key_track_amount", amount)]);
            assert_eq!(play(&mut *on, d, 0.0, 512), plain, "{} on, {amount}", d.name);
        }
    }
}

/// The cutoff follows the note by the amount, within a cent: an octave for an
/// octave at 100%, half at 50%, and two at 200%, up and down.
#[test]
fn the_cutoff_follows_the_note() {
    for d in FILTERS {
        for (amount, octaves, wanted) in [
            (1.0, 1.0, 1.0),
            (1.0, -2.0, -2.0),
            (0.5, 1.0, 0.5),
            (2.0, 1.0, 2.0),
            (0.0, 1.0, 0.0),
        ] {
            let mut module = filter(d, &[("key_track", 1.0), ("key_track_amount", amount)]);
            play(&mut *module, d, octaves * 0.1, 512);
            let moved = (f64::from(used(&*module)) / 1_000.0).log2();
            assert!(
                (moved - wanted).abs() < 1.0 / 1_200.0,
                "{} at {amount}, {octaves} octaves: moved {moved}",
                d.name
            );
        }
    }
}

/// The same bits at blocks of 1, 77, and 512 frames, through a press of the
/// switch and a turn of the amount.
#[test]
fn block_size_does_not_change_the_tracking() {
    for d in FILTERS {
        let render = |block: usize| {
            let mut module = filter(d, &[]);
            let mut out = play(&mut *module, d, 0.13, block);
            module.set_param(param(d, "key_track"), 1.0);
            module.set_param(param(d, "key_track_amount"), 0.6);
            out.extend(play(&mut *module, d, 0.13, block));
            out
        };
        let whole = render(512);
        for block in [1, 77] {
            assert_eq!(render(block), whole, "{} at {block}", d.name);
        }
    }
}

/// A press of the switch glides the cutoff to the note with no step, and
/// lands on it.
#[test]
fn a_press_glides_to_the_note() {
    for d in FILTERS {
        let mut module = filter(d, &[("key_track", 0.0)]);
        play(&mut *module, d, 0.2, 512);
        let mut last = used(&*module);
        assert!((last - 1_000.0).abs() < 0.5, "{}: at the knob", d.name);
        module.set_param(param(d, "key_track"), 1.0);
        for _ in 0..(0.05 * RATE) as usize {
            process(&mut *module, &[&[0.0], &[0.0], &[0.2]], d.outputs.len(), 1);
            let now = used(&*module);
            assert!(now >= last && now / last < 1.02, "{}: {last} to {now}", d.name);
            last = now;
        }
        assert!((last / 4_000.0 - 1.0).abs() < 1e-3, "{}: {last}", d.name);
    }
}

/// A broken note counts for its own frames only.
#[test]
fn a_broken_note_does_not_stay() {
    for d in FILTERS {
        let mut module = filter(d, &[("key_track", 1.0)]);
        play(&mut *module, d, f32::NAN, 512);
        let out = play(&mut *module, d, 0.1, 512);
        assert!(out.iter().flatten().all(|x| x.is_finite()), "{}", d.name);
        assert!((used(&*module) / 2_000.0 - 1.0).abs() < 1e-3, "{}", d.name);
    }
}
