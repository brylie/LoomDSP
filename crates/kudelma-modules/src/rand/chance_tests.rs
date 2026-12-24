use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::run;

/// The two outputs of one render.
struct Out {
    a: Vec<f32>,
    b: Vec<f32>,
}

/// A module with these parameters.
fn chance(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = CHANCE.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m
}

/// Renders `frames` frames in blocks of `block`, with `trigger` and, when
/// given, `reset`; a `None` has no cable.
fn render(m: &mut dyn Module, trigger: &[f32], reset: Option<&[f32]>, frames: usize, block: usize) -> Out {
    let mut outs = vec![vec![0.0; frames]; 2];
    let zeros = vec![0.0; frames];
    let reset_in = reset.unwrap_or(&zeros);
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(|out| &mut out[start..end]).collect();
        run(
            m,
            48_000.0,
            &[&trigger[start..end], &reset_in[start..end]],
            &[true, reset.is_some()],
            &mut parts,
            &[],
        );
    }
    let b = outs.pop().unwrap();
    let a = outs.pop().unwrap();
    Out { a, b }
}

/// A clock of one-sample triggers, every `period` frames.
fn clock(frames: usize, period: usize) -> Vec<f32> {
    (0..frames).map(|i| if i % period == 0 { 1.0 } else { 0.0 }).collect()
}

/// How many frames of an output are high.
fn fired(out: &[f32]) -> usize {
    out.iter().filter(|&&v| v > 0.5).count()
}

/// Chance 0 never sends to A, and 1 always does, so B gets the rest.
#[test]
fn chance_zero_never_picks_a_and_one_always_does() {
    let trigger = clock(10_000, 2);
    let never = render(
        chance(&[(param!(CHANCE, "chance"), 0.0)]).as_mut(),
        &trigger,
        None,
        10_000,
        64,
    );
    assert_eq!(fired(&never.a), 0);
    assert_eq!(fired(&never.b), 5_000);
    let always = render(
        chance(&[(param!(CHANCE, "chance"), 1.0)]).as_mut(),
        &trigger,
        None,
        10_000,
        64,
    );
    assert_eq!(fired(&always.a), 5_000);
    assert_eq!(fired(&always.b), 0);
}

/// Over 10,000 triggers at 0.3, between 28% and 32% go to A, for several
/// seeds.
#[test]
fn the_share_sent_to_a_follows_the_chance() {
    let trigger = clock(20_000, 2);
    for seed in [1.0, 2.0, 3.0, 65535.0] {
        let mut m = chance(&[(param!(CHANCE, "seed"), seed), (param!(CHANCE, "chance"), 0.3)]);
        let out = render(m.as_mut(), &trigger, None, 20_000, 64);
        let share = fired(&out.a) as f32 / 10_000.0;
        assert!((0.28..=0.32).contains(&share), "seed {seed}: {share}");
    }
}

/// A gate of 100 frames chosen for A gives 100 frames on A and none on B,
/// and the output carries the input's value.
#[test]
fn a_chosen_gate_keeps_its_length_and_value() {
    let mut gate = vec![0.0; 300];
    gate[50..150].fill(0.8);
    let out = render(
        chance(&[(param!(CHANCE, "chance"), 1.0)]).as_mut(),
        &gate,
        None,
        300,
        64,
    );
    assert_eq!(out.a, gate);
    assert_eq!(fired(&out.b), 0);
}

/// With no cable on the trigger, nothing passes.
#[test]
fn no_trigger_gives_nothing() {
    let zeros = vec![0.0; 100];
    let out = render(
        chance(&[(param!(CHANCE, "chance"), 1.0)]).as_mut(),
        &zeros,
        None,
        100,
        64,
    );
    assert_eq!(fired(&out.a) + fired(&out.b), 0);
}

/// The same seed gives the same choices at any block size, and another seed
/// gives other choices.
#[test]
fn choices_depend_on_the_seed_and_not_the_block_size() {
    let trigger = clock(4_000, 3);
    let choices = |seed: f32, block: usize| {
        render(
            chance(&[(param!(CHANCE, "seed"), seed)]).as_mut(),
            &trigger,
            None,
            4_000,
            block,
        )
        .a
    };
    let first = choices(1.0, 1);
    assert_eq!(first, choices(1.0, 7));
    assert_eq!(first, choices(1.0, 64));
    assert_ne!(first, choices(2.0, 64));
}

/// A reset restarts the choices from the seed. On the same frame as a
/// trigger it comes first, so the trigger gets the first choice.
#[test]
fn a_reset_replays_the_choices() {
    let trigger = clock(2_000, 2);
    let mut reset = vec![0.0; 2_000];
    reset[1_000] = 1.0;
    let out = render(chance(&[]).as_mut(), &trigger, Some(&reset), 2_000, 64);
    assert_eq!(out.a[..1_000], out.a[1_000..]);
}

/// A reset while a gate is held keeps its choice: it is no new edge.
#[test]
fn a_reset_does_not_cut_a_held_gate() {
    let gate = vec![1.0; 100];
    let mut reset = vec![0.0; 100];
    reset[50] = 1.0;
    let out = render(
        chance(&[(param!(CHANCE, "chance"), 1.0)]).as_mut(),
        &gate,
        Some(&reset),
        100,
        64,
    );
    assert_eq!(fired(&out.a), 100);
}

/// Different seeds and channels start from different states, also for the
/// low seeds a player tries first.
#[test]
fn nearby_seeds_start_far_apart() {
    let first = |seed: u32, channel: usize| CHANCE_STREAMS.rng(seed, channel, 0).draw();
    let values = [first(1, 0), first(2, 0), first(3, 0), first(1, 1)];
    for (i, a) in values.iter().enumerate() {
        for b in &values[i + 1..] {
            assert!((a - b).abs() > 0.01, "{values:?}");
        }
    }
}

/// A right-hand stereo copy mixes its channel into the seed, so it does not
/// make the left side's choices (M2 modules, rule 1).
#[test]
fn a_right_hand_copy_makes_other_choices() {
    use kudelma_core::testing::run_with_transport_and_channel;
    let trigger = clock(1_000, 2);
    let zeros = vec![0.0; 1_000];
    let side = |channel: usize| {
        let mut m = chance(&[]);
        let mut outs = vec![vec![0.0; 1_000]; 2];
        let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
        run_with_transport_and_channel(
            m.as_mut(),
            48_000.0,
            kudelma_core::TransportInfo::default(),
            &[&trigger, &zeros],
            &[true, false],
            &mut parts,
            &[],
            channel,
        );
        outs.swap_remove(0)
    };
    assert_ne!(side(0), side(1));
}

/// State copies only between instances of the same module.
#[test]
fn another_module_gives_no_state_to_copy() {
    let ModuleRole::Dsp(create) = SAMPLE_HOLD.role else {
        unreachable!()
    };
    let other = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    assert!(!chance(&[]).copy_state_from(other.as_ref()));
}

/// In Latch, a one-frame trigger holds the chosen output at 1 until the
/// next trigger, and exactly one side is high after the first.
#[test]
fn latch_holds_the_choice_until_the_next_trigger() {
    let trigger = clock(4_000, 400);
    let out = render(
        chance(&[(param!(CHANCE, "mode"), 1.0)]).as_mut(),
        &trigger,
        None,
        4_000,
        64,
    );
    for i in 0..4_000 {
        let (a, b) = (out.a[i], out.b[i]);
        assert!((a == 1.0) ^ (b == 1.0), "frame {i}: a {a}, b {b}");
    }
    // Each choice holds for the whole step.
    for step in 0..10 {
        let first = out.a[step * 400];
        assert!(out.a[step * 400..(step + 1) * 400].iter().all(|&v| v == first));
    }
}

/// Latch makes the same choices as Follow: only what the outputs carry
/// between triggers changes.
#[test]
fn latch_makes_the_same_choices_as_follow() {
    let trigger = clock(4_000, 100);
    let f = render(chance(&[]).as_mut(), &trigger, None, 4_000, 64);
    let l = render(
        chance(&[(param!(CHANCE, "mode"), 1.0)]).as_mut(),
        &trigger,
        None,
        4_000,
        64,
    );
    for step in 0..40 {
        assert_eq!(f.a[step * 100], l.a[step * 100]);
    }
}

/// In Latch, a reset drops both outputs until the next choice, and Latch
/// gives the same output at any block size.
#[test]
fn latch_reset_drops_the_outputs_and_block_size_does_not_matter() {
    let trigger = clock(2_000, 500);
    let mut reset = vec![0.0; 2_000];
    reset[700] = 1.0;
    let out = render(
        chance(&[(param!(CHANCE, "mode"), 1.0), (param!(CHANCE, "chance"), 1.0)]).as_mut(),
        &trigger,
        Some(&reset),
        2_000,
        64,
    );
    assert_eq!(fired(&out.a[..700]), 700);
    assert_eq!(fired(&out.a[700..1_000]), 0);
    assert_eq!(fired(&out.a[1_000..]), 1_000);
    let one = render(
        chance(&[(param!(CHANCE, "mode"), 1.0)]).as_mut(),
        &trigger,
        Some(&reset),
        2_000,
        1,
    );
    let many = render(
        chance(&[(param!(CHANCE, "mode"), 1.0)]).as_mut(),
        &trigger,
        Some(&reset),
        2_000,
        64,
    );
    assert_eq!(one.a, many.a);
    assert_eq!(one.b, many.b);
}
