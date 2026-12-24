//! Tests of the waveform face.

use super::*;

/// A segment that crosses the plot's bottom edge keeps its slope: it is
/// drawn from where it meets the edge, not from a point moved onto it.
#[test]
fn a_wave_past_the_plot_keeps_its_slope_to_the_edge() {
    let runs = inside_runs(&[[0.0, -0.5], [0.5, 0.5], [1.0, 1.5]]);
    assert_eq!(runs.len(), 1, "{runs:?}");
    let run = &runs[0];
    assert_eq!(run.len(), 3, "{run:?}");
    assert!((run[0][0] - 0.25).abs() < 1e-6 && run[0][1] == 0.0, "{run:?}");
    assert_eq!(run[1], [0.5, 0.5]);
    assert!((run[2][0] - 0.75).abs() < 1e-6 && run[2][1] == 1.0, "{run:?}");
}

/// A wave that leaves the plot and comes back is drawn as two runs, with
/// nothing between them, and a wave wholly outside draws nothing.
#[test]
fn a_wave_that_leaves_the_plot_draws_two_runs() {
    let runs = inside_runs(&[[0.0, 0.5], [0.25, 1.5], [0.5, 1.5], [0.75, 0.5]]);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(runs[0][0], [0.0, 0.5]);
    assert_eq!(runs[1][1], [0.75, 0.5]);
    assert!(inside_runs(&[[0.0, 2.0], [1.0, 3.0]]).is_empty());
    // A wave inside is one run of its own points.
    assert_eq!(
        inside_runs(&[[0.0, 0.2], [1.0, 0.8]]),
        vec![vec![[0.0, 0.2], [1.0, 0.8]]]
    );
}
