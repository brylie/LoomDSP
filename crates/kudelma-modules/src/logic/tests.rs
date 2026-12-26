use super::*;
use kudelma_core::testing::run;

/// One frame per step: a trigger frame, then a low frame.
fn pulses(count: usize) -> Vec<f32> {
    (0..count * 2).map(|i| if i % 2 == 0 { 1.0 } else { 0.0 }).collect()
}

/// The numbers (from 1) of the input triggers that fired the output.
fn fired(n: f32, offset: f32, trigger_in: &[f32], reset: &[f32]) -> Vec<usize> {
    let mut module = Divide::new();
    module.set_param(0, DIVIDE.params[0].clamp(n));
    module.set_param(1, DIVIDE.params[1].clamp(offset));
    let mut out = vec![0.0; trigger_in.len()];
    run(
        &mut module,
        48_000.0,
        &[trigger_in, reset],
        &[true, true],
        &mut [&mut out],
        &[],
    );
    let mut number = 0;
    let mut result = Vec::new();
    for (frame, &t) in trigger_in.iter().enumerate() {
        if t > 0.5 && (frame == 0 || trigger_in[frame - 1] <= 0.5) {
            number += 1;
        }
        if out[frame] == 1.0 {
            result.push(number);
        } else {
            assert_eq!(out[frame], 0.0);
        }
    }
    result
}

/// The first trigger after the start fires, then every second (clock.md,
/// Clock Divide: the first clock plays the first step).
#[test]
fn n_2_offset_0_fires_on_1_3_5() {
    let input = pulses(6);
    assert_eq!(fired(2.0, 0.0, &input, &vec![0.0; input.len()]), [1, 3, 5]);
}

/// Offset makes each firing later by that many triggers.
#[test]
fn n_2_offset_1_fires_on_2_4_6() {
    let input = pulses(6);
    assert_eq!(fired(2.0, 1.0, &input, &vec![0.0; input.len()]), [2, 4, 6]);
}

/// Offset N minus 1 fires on the Nth trigger, once per whole group: N 4 and
/// Offset 3 fire on the 4th, 8th, and 12th, as the help says.
#[test]
fn offset_n_minus_1_fires_on_the_nth_trigger() {
    let input = pulses(12);
    assert_eq!(fired(4.0, 3.0, &input, &vec![0.0; input.len()]), [4, 8, 12]);
}

#[test]
fn n_1_fires_on_every_trigger() {
    let input = pulses(4);
    assert_eq!(fired(1.0, 0.0, &input, &vec![0.0; input.len()]), [1, 2, 3, 4]);
}

#[test]
fn offset_of_n_or_more_counts_as_n_minus_1() {
    let input = pulses(7);
    let silent = vec![0.0; input.len()];
    assert_eq!(fired(3.0, 10.0, &input, &silent), fired(3.0, 2.0, &input, &silent));
    assert_eq!(fired(3.0, 10.0, &input, &silent), [3, 6]);
}

#[test]
fn reset_starts_the_count_again() {
    // Triggers 1 to 3, a reset, then triggers 4 to 7.
    let input = pulses(7);
    let mut reset = vec![0.0; input.len()];
    reset[5] = 1.0;
    // Before the reset: 1 and 3. After it, counting starts again at
    // trigger 4, so the first and third after it fire: 4 and 6.
    assert_eq!(fired(2.0, 0.0, &input, &reset), [1, 3, 4, 6]);
}

/// A reset and a trigger on one frame: the reset comes first, so that
/// trigger is the first after it, and it fires.
#[test]
fn a_reset_and_a_trigger_on_one_frame_fire() {
    let input = pulses(5);
    let mut reset = vec![0.0; input.len()];
    // Reset on the same frame as trigger 2.
    reset[2] = 1.0;
    assert_eq!(fired(2.0, 0.0, &input, &reset), [1, 2, 4]);
}

#[test]
fn a_held_gate_counts_once() {
    let mut input = vec![1.0; 10];
    input.extend([0.0, 1.0, 1.0, 0.0]);
    assert_eq!(fired(2.0, 0.0, &input, &vec![0.0; input.len()]), [1]);
}

#[test]
fn changing_n_keeps_the_count_since_reset() {
    // Five triggers at N = 2, then three more at N = 3.
    let mut module = Divide::new();
    let first = pulses(5);
    let mut out = vec![0.0; first.len()];
    let silent = vec![0.0; first.len()];
    run(
        &mut module,
        48_000.0,
        &[&first, &silent],
        &[true, true],
        &mut [&mut out],
        &[],
    );
    assert_eq!(out.iter().filter(|&&v| v == 1.0).count(), 3, "triggers 1, 3, and 5");

    module.set_param(0, 3.0);
    let second = pulses(3);
    let mut out = vec![0.0; second.len()];
    let silent = vec![0.0; second.len()];
    run(
        &mut module,
        48_000.0,
        &[&second, &silent],
        &[true, true],
        &mut [&mut out],
        &[],
    );
    // The count goes on from 5, so only trigger 7 fires, as if N had been
    // 3 since the reset (triggers 1, 4, 7). A count kept modulo 2 would be
    // at 1, and fire on trigger 8 instead.
    let fired: Vec<usize> = (0..out.len()).filter(|&i| out[i] == 1.0).map(|i| i / 2 + 6).collect();
    assert_eq!(fired, [7]);
}

#[test]
fn same_output_for_any_block_size() {
    let input: Vec<f32> = (0..500).map(|i| if i % 7 < 2 { 1.0 } else { 0.0 }).collect();
    let reset: Vec<f32> = (0..500).map(|i| if i % 97 == 50 { 1.0 } else { 0.0 }).collect();
    let render = |block: usize| {
        let mut module = Divide::new();
        module.set_param(0, 3.0);
        module.set_param(1, 1.0);
        let mut out = vec![0.0; input.len()];
        for ((out, t), r) in out.chunks_mut(block).zip(input.chunks(block)).zip(reset.chunks(block)) {
            run(&mut module, 48_000.0, &[t, r], &[true, true], &mut [out], &[]);
        }
        out
    };
    let whole = render(500);
    assert!(whole.contains(&1.0));
    for block in [1, 3, 64] {
        assert_eq!(render(block), whole, "block size {block}");
    }
}

/// The pulse the face shows counts 1 to N and round again, 0 before the
/// first clock and after a reset, and the output fires on pulse Offset + 1.
#[test]
fn the_pulse_counts_round_its_group() {
    let mut module = Divide::new();
    module.set_param(Divide::DIVISION, 3.0);
    module.set_param(Divide::OFFSET, 1.0);
    let step = |module: &mut Divide, clock: f32, reset: f32| {
        let mut out = [0.0];
        run(
            module,
            48_000.0,
            &[&[clock], &[reset]],
            &[true, true],
            &mut [&mut out],
            &[],
        );
        let mut shown = [0.0; 2];
        module.displays(&mut shown);
        (shown[Divide::PULSE], out[0])
    };
    assert_eq!(step(&mut module, 0.0, 0.0), (0.0, 0.0));
    let mut seen = Vec::new();
    for _ in 0..5 {
        seen.push(step(&mut module, 1.0, 0.0));
        step(&mut module, 0.0, 0.0);
    }
    assert_eq!(seen, [(1.0, 0.0), (2.0, 1.0), (3.0, 0.0), (1.0, 0.0), (2.0, 1.0)]);
    assert_eq!(step(&mut module, 0.0, 1.0), (0.0, 0.0), "a reset waits again");
}
