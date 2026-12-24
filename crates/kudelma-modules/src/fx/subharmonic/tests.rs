use super::*;
use crate::filter::test_support::{CONFIG, amplitude_at, params_with, process, sine, spoken, with_params};

/// A Subharmonic with `params` set over the defaults.
fn module(params: &[(usize, f32)]) -> Subharmonic {
    with_params(Subharmonic::new(&CONFIG), params)
}

/// Mix 1 gives the sub tone alone, at 55 Hz for a 110 Hz input, on both
/// outputs.
#[test]
fn mix_one_gives_the_sub_tone() {
    let input = sine(110.0, 0.5, 1.0);
    let out = process(&mut module(&[(Subharmonic::MIX, 1.0)]), &[&input], 2, 512);
    assert!((amplitude_at(&out[0], 55.0) - 0.5).abs() < 0.01);
    assert!(amplitude_at(&out[0], 110.0) < 0.005);
    assert_eq!(out[0], out[1]);
}

/// Mix 0 gives the input alone, and Sub still has the tone (rule 6).
#[test]
fn mix_zero_gives_the_input() {
    let input = sine(110.0, 0.5, 1.0);
    let out = process(&mut module(&[(Subharmonic::MIX, 0.0)]), &[&input], 2, 512);
    assert_eq!(out[0], input);
    assert!((amplitude_at(&out[1], 55.0) - 0.5).abs() < 0.01);
}

/// The display shows the sub tone's frequency once found.
#[test]
fn the_display_shows_the_sub_frequency() {
    let mut subharmonic = module(&[(Subharmonic::DIVISION, 3.0)]);
    let mut displays = [1.0];
    subharmonic.displays(&mut displays);
    assert_eq!(displays, [0.0]);
    let input = sine(110.0, 0.5, 0.5);
    process(&mut subharmonic, &[&input], 2, 512);
    subharmonic.displays(&mut displays);
    assert!((displays[0] - 110.0 / 3.0).abs() < 0.05, "{displays:?}");
}

/// The same output at block sizes 1, 77, and 512, with a division change.
#[test]
fn block_size_does_not_change_the_output() {
    let input = sine(110.0, 0.5, 0.4);
    let render = |block: usize| {
        let mut subharmonic = module(&[]);
        let first = process(&mut subharmonic, &[&input[..9_600]], 2, block);
        subharmonic.set_param(Subharmonic::DIVISION, 3.0);
        let second = process(&mut subharmonic, &[&input[9_600..]], 2, block);
        [first[0].clone(), second[0].clone(), first[1].clone(), second[1].clone()].concat()
    };
    let one = render(1);
    assert_eq!(one, render(77));
    assert_eq!(one, render(512));
}

/// The spoken line, without and with a period found (rule 9).
#[test]
fn the_spoken_line() {
    let params = params_with(SUBHARMONIC.params, &[]);
    assert_eq!(spoken(spoken_line, &params), "Subharmonic, divide by 2. Mix 50%.");
    let read = PanelRead {
        data: &[],
        inputs_cabled: 0,
        displays: &[55.0],
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        link: None,
    };
    assert_eq!(spoken_line(&read), "Subharmonic, divide by 2, sub 55 Hz. Mix 50%.");
}
