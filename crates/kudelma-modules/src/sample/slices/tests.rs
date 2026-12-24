use super::*;
use kudelma_core::testing::run;
use kudelma_dsp::phase::fraction;

/// The `(start, end)` of each frame for `slice` at `count` slices, on a
/// module that has already played.
fn read(module: &mut SliceMap, slice: &[f32]) -> Vec<(f32, f32)> {
    let mut start = vec![9.0; slice.len()];
    let mut end = vec![9.0; slice.len()];
    run(module, 48_000.0, &[slice], &[true], &mut [&mut start, &mut end], &[]);
    start.into_iter().zip(end).collect()
}

/// As [`read`], on a new module with `count` slices.
fn edges(count: f32, slice: &[f32]) -> Vec<(f32, f32)> {
    let mut module = SliceMap::new();
    module.set_param(SliceMap::COUNT, count);
    read(&mut module, slice)
}

/// The slice is floor(share × count), at the edges too (rule 1).
#[test]
fn the_share_chooses_the_slice() {
    let share = [0.0, 0.1, 0.25f32.next_down(), 0.25, 0.5, 0.74, 0.75, 0.999];
    let slices: Vec<usize> = share.iter().map(|&s| SliceMap::choose(s, 4)).collect();
    assert_eq!(slices, [0, 0, 0, 1, 2, 2, 3, 3]);
}

/// Start and end are k / n and (k + 1) / n, and the last slice ends at
/// exactly 1, for every count (rule 2). The share k / n is rounded up, as a
/// Counter gives it, so it is on slice k.
#[test]
fn the_outputs_are_the_slice_edges() {
    for count in 1..=SLICES_MAX {
        let share: Vec<f32> = (0..count).map(|k| fraction(k as u64, count as u64)).collect();
        let expected: Vec<(f32, f32)> = (0..count)
            .map(|k| ((k as f64 / count as f64) as f32, ((k + 1) as f64 / count as f64) as f32))
            .collect();
        assert_eq!(edges(count as f32, &share), expected, "count {count}");
        assert_eq!(edges(count as f32, &[1.0])[0].1, 1.0, "count {count}");
    }
}

/// A share of 1 is the last slice, and the share is clamped, not wrapped
/// (rule 1).
#[test]
fn shares_outside_the_range_are_clamped() {
    assert_eq!(edges(4.0, &[1.0, 1.7, -0.3]), [(0.75, 1.0), (0.75, 1.0), (0.0, 0.25)]);
}

/// A bad input holds the slice before it (rule 3).
#[test]
fn bad_input_holds_the_slice() {
    let got = edges(4.0, &[0.6, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.1]);
    assert_eq!(got, [(0.5, 0.75), (0.5, 0.75), (0.5, 0.75), (0.5, 0.75), (0.0, 0.25)]);
}

/// A held slice past the end, after the count drops, is the last slice.
#[test]
fn fewer_slices_hold_the_last_one() {
    let mut module = SliceMap::new();
    module.set_param(SliceMap::COUNT, 8.0);
    assert_eq!(read(&mut module, &[0.9]), [(0.875, 1.0)]);
    module.set_param(SliceMap::COUNT, 2.0);
    assert_eq!(read(&mut module, &[f32::NAN]), [(0.5, 1.0)]);
    assert_eq!(read(&mut module, &[0.1]), [(0.0, 0.5)]);
}

/// A bad count is in the range: there is always at least one slice.
#[test]
fn a_bad_count_is_in_range() {
    for (value, expected) in [(f32::NAN, 1), (f32::NEG_INFINITY, 1), (f32::INFINITY, 64), (2.6, 3)] {
        assert_eq!(SliceMap::count(value), expected, "{value}");
    }
}

/// The readout counts from 1 and says how many slices there are.
#[test]
fn the_readout_says_which_slice_of_how_many() {
    let mut module = SliceMap::new();
    read(&mut module, &[0.3]);
    let mut shown = [0.0; 2];
    module.displays(&mut shown);
    assert_eq!(shown, [3.0, 8.0]);
    assert_eq!(text(&shown, 8.0), "3 of 8");
}

/// The readout's words for `displays`, with the knob at `count`.
fn text(displays: &[f32], count: f32) -> String {
    slice_text(&PanelRead {
        data: &[],
        inputs_cabled: 0,
        displays,
        params: &[count],
        tempo: 120.0,
        quarters_per_bar: 4.0,
        link: None,
    })
}

/// A modulated count moves the readout with the outputs, not with the knob;
/// before the first block the knob's count stands in.
#[test]
fn the_readout_follows_the_count_in_use() {
    let mut module = SliceMap::new();
    let slice = [0.9f32];
    let count = [2.0f32];
    let (mut start, mut end) = ([0.0], [0.0]);
    kudelma_core::testing::run_assigned(
        &mut module,
        48_000.0,
        &[&slice],
        &[true],
        &mut [&mut start, &mut end],
        &[(SliceMap::COUNT, &count)],
    );
    assert_eq!((start[0], end[0]), (0.5, 1.0));
    let mut shown = [0.0; 2];
    module.displays(&mut shown);
    assert_eq!(text(&shown, 8.0), "2 of 2");
    assert_eq!(text(&[0.0, 0.0], 8.0), "1 of 8");
}

/// Reset goes back to the first slice.
#[test]
fn reset_goes_back_to_the_first_slice() {
    let mut module = SliceMap::new();
    read(&mut module, &[0.9]);
    module.reset();
    let mut shown = [0.0; 2];
    module.displays(&mut shown);
    assert_eq!(shown[0], 1.0);
}
