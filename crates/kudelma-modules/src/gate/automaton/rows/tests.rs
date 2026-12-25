//! What the rows read-out says (module-faces.md, The rows form).

use super::*;

/// The rows the face would read from `grown`.
fn read(grown: &Grown) -> RowsState {
    let mut out = [0; words::LEN];
    grown.write(&mut out);
    rows_state(&out)
}

/// Rows come newest first, the oldest falls off after eleven, and a reset
/// leaves the start row alone.
#[test]
fn the_newest_row_comes_first() {
    let mut grown = Grown::default();
    grown.set_steps(16);
    grown.start(1);
    assert_eq!((read(&grown).count, read(&grown).rows[0]), (1, 1));
    for row in 2..=12 {
        grown.push(row);
    }
    let state = read(&grown);
    assert_eq!((state.steps, state.count), (16, FACE_ROWS));
    assert_eq!(state.rows.to_vec(), (2..=12).rev().collect::<Vec<u32>>());
    grown.start(1);
    assert_eq!(
        read(&grown),
        RowsState {
            steps: 16,
            count: 1,
            rows: std::array::from_fn(|i| u32::from(i == 0))
        }
    );
}

/// Step 32 fits in its word.
#[test]
fn a_row_of_32_steps_keeps_its_last_step() {
    let mut grown = Grown::default();
    grown.start(1 << 31);
    assert_eq!(read(&grown).rows[0], 1 << 31);
}

/// The version moves with what the face shows, and also when a rule copies
/// its row, since the picture gains a row then. It rests otherwise, so the
/// engine copies nothing.
#[test]
fn the_version_moves_only_with_the_picture() {
    let mut grown = Grown::default();
    grown.set_steps(16);
    grown.start(1);
    let before = grown.version();
    grown.set_steps(16);
    grown.start(1);
    assert_eq!(grown.version(), before);
    grown.push(1);
    assert_ne!(grown.version(), before);
}

/// A read-out with no words, as before the module has run, has no rows.
#[test]
fn no_words_give_no_rows() {
    assert_eq!(rows_state(&[]), RowsState::default());
}
