use super::*;

/// The benchmark's helpers build the scene they promise, at a small size:
/// a generated patch, a full matrix showing, the browser listing exactly
/// the generated entries, and a value change that lands in the graph. The
/// benchmark itself runs them at full size (`benches/browser_matrix.rs`).
#[test]
fn the_benchmark_scene_is_built_as_described() {
    let mut ui = Ui::generated(40).expect("a generated patch opens");
    let rows = ui.fill_matrix();
    assert!(rows > 0, "the matrix has rows");
    assert_eq!(ui.matrix_rows(), rows);
    assert!(ui.matrix_showing(), "the matrix tab shows");

    assert_eq!(ui.browser_rows(), None, "the browser starts closed");
    assert_eq!(ui.open_browser_with(12), 12, "exactly the generated entries");
    assert_eq!(ui.browser_rows(), Some(12));

    let (module, index) = ui.first_cutoff().expect("the generated patch has a filter");
    let before = ui.value(module, index).expect("the cutoff has a value");
    let target = if before > 0.5 { 0.25 } else { 0.75 };
    ui.set_value(module, index, target);
    ui.run_engine_block();
    let after = ui.value(module, index).expect("the cutoff still has a value");
    assert_ne!(after, before, "the value change reached the graph");
    assert_eq!(ui.matrix_rows(), rows, "a value change keeps every matrix row");
}
