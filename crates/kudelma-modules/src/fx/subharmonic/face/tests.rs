//! Tests of the Subharmonic's face.

use super::*;

/// The parameters with `division` set.
fn at(division: f32) -> Vec<f32> {
    let mut params: Vec<f32> = SUBHARMONIC.params.iter().map(|spec| spec.default).collect();
    params[Subharmonic::DIVISION] = division;
    params
}

/// At every division, exactly that many input cycles fit in the long wave:
/// both start and end on the centre line, and the input rises through it
/// once a cycle.
#[test]
fn the_input_cycles_fit_in_the_long_wave() {
    for division in 2..=8 {
        let params = at(division as f32);
        let end = end(&params);
        assert!(sub_wave(&params, end).abs() < 1e-4, "{division}");
        assert!(input_wave(&params, end).abs() < 1e-3, "{division}");
        // Sampled between the crossings: a rise from below to above.
        let steps = 1_000;
        let place = |i: usize| end * (i as f32 + 0.5) / steps as f32;
        let rises = (1..steps)
            .filter(|&i| input_wave(&params, place(i - 1)) < 0.0 && input_wave(&params, place(i)) >= 0.0)
            .count();
        // The first cycle rises from the left edge, before the first sample.
        assert_eq!(rises + 1, division, "{division}");
        assert!((first_cycle(&params) * division as f32 - end).abs() < 1e-6);
    }
}

/// Past the long wave's end neither line has a value, so both stop there.
#[test]
fn both_lines_stop_at_the_end() {
    let params = at(2.0);
    assert_eq!(end(&params), 0.5);
    assert!(sub_wave(&params, 0.51).is_nan() && input_wave(&params, 0.51).is_nan());
    assert!((end(&at(8.0)) - LONGEST).abs() < 1e-6);
}

/// A larger division moves the handle right, and it stays on the end.
#[test]
fn the_handle_moves_right_with_division() {
    let places: Vec<f32> = (2..=8).map(|n| end_handle(&at(n as f32), 0)[0]).collect();
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{places:?}");
}

/// The row names the division, and the sub tone once a period is found.
#[test]
fn the_row_names_the_sub_once_found() {
    let params = at(3.0);
    let read = |displays| PanelRead {
        data: &[],
        inputs_cabled: 0,
        displays,
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        link: None,
    };
    assert_eq!(words(&read(&[0.0])), "Division 3");
    assert_eq!(words(&read(&[36.67])), "Division 3, sub 37 Hz");
}
