use super::*;

/// The axis is the first step that holds the slice, a length on a step
/// takes that step, and a slice past the last keeps the last.
#[test]
fn the_axis_is_the_first_step_that_holds_the_slice() {
    for (seconds, scale) in [
        (0.01, 0.1),
        (0.1, 0.1),
        (0.125, 0.2),
        (0.2, 0.2),
        (0.21, 0.5),
        (2.0, 2.0),
        (4.0, 5.0),
        (9.0, 5.0),
    ] {
        assert_eq!(slice_scale(seconds), scale, "{seconds} s");
    }
}

/// What a module writes, the face reads back, to a 16-bit sample.
#[test]
fn a_state_comes_back_from_its_words() {
    let mut state = SliceState {
        mode: SliceMode::Repeating,
        scale: 0.5,
        length: 0.3,
        head: 0.12,
        speed: 0.4,
        backward: true,
        ..SliceState::default()
    };
    for (i, column) in state.columns.iter_mut().enumerate() {
        let high = i as f32 / SLICE_COLUMNS as f32;
        *column = [-0.5 * high, high];
    }
    let mut words = [0; SliceState::WORDS];
    state.write(&mut words);
    let read = SliceState::read(&words);
    assert_eq!(
        (read.mode, read.scale, read.length, read.head, read.speed, read.backward),
        (SliceMode::Repeating, 0.5, 0.3, 0.12, 0.4, true)
    );
    for (a, b) in state.columns.iter().zip(&read.columns) {
        assert!((a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4, "{a:?} {b:?}");
    }
}

/// Words nobody wrote, and too few of them, give the resting state, and a
/// sample past the range or not a number stays in it.
#[test]
fn odd_words_and_samples_are_contained() {
    assert_eq!(SliceState::read(&[0; SliceState::WORDS]), SliceState::default());
    assert_eq!(SliceState::read(&[]), SliceState::default());
    let mut state = SliceState::default();
    state.columns[0] = [-3.0, 3.0];
    state.columns[1] = [f32::NAN, f32::NAN];
    let mut words = [0; SliceState::WORDS];
    state.write(&mut words);
    let read = SliceState::read(&words);
    assert_eq!(read.columns[0], [-1.0, 1.0]);
    assert_eq!(read.columns[1], [0.0, 0.0]);
}
