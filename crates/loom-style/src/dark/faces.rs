//! The faces' tokens (module-faces.md; the designer's round G answers).

use crate::{
    CurveLines, CutoffLine, FaceCurve, FaceHandle, FaceLegend, FaceLine, FaceMinimums, FaceRing, FaceTaps, FaceWell,
    Faces,
};

use super::hex;

/// The dark theme's faces.
pub(crate) const FACES: Faces = Faces {
    well: FaceWell {
        radius: 6.0,
        padding: 6.0,
        inset: 2.25,
    },
    handle: FaceHandle {
        size: 10.0,
        target: 24.0,
    },
    focus_inset: 2.0,
    curve: FaceCurve {
        width: 2.0,
        focus_width: 3.0,
        lines: CurveLines {
            dash: [8.0, 4.0],
            dot: [0.0, 5.0],
            dash_dot: [8.0, 3.0, 2.0, 3.0],
        },
    },
    legend: FaceLegend {
        row: 15.0,
        sample: 16.0,
        gap: 4.0,
    },
    cutoff_line: CutoffLine {
        width: 1.5,
        dash: [3.0, 3.0],
    },
    band_alpha: 0.22,
    band_edge: 1.5,
    grid: hex(0x2E333B),
    grid_width: 1.0,
    now: hex(0xEEF0F2),
    readout_row: 15.0,
    line: FaceLine {
        axis: hex(0x3A4048),
        axis_width: 2.0,
        tick: 4.0,
        tick_width: 1.5,
        dot: 8.0,
        output_dot: 14.0,
        arrow_width: 3.0,
        arrow_head: 5.0,
        dash: [4.0, 3.0],
        bracket: 14.0,
        zone_alpha: 0.18,
        guard_width: 1.5,
        level_one: 0.6,
        levels_two: [0.85, 0.2],
        levels_shared: [0.9, 0.45],
    },
    ring: FaceRing {
        input_width: 4.0,
        output_width: 8.0,
        track: hex(0x3A2F4F),
        hand_width: 2.5,
        inner: 0.60,
        step: 12.0,
        step_now: 16.0,
        fire_mark: 4.0,
        lamp: 16.0,
        lamp_share: 0.4,
        step_floor: 1.25,
        step_gap: 2.0,
        step_centre: 0.5,
    },
    taps: FaceTaps {
        stem_width: 2.0,
        label_room: 28.0,
        stem_gap: 3.0,
        beat_gap: 4.0,
        beat_tick: 2.0,
        hollow_width: 6.0,
        hollow_edge: 1.5,
        fall_width: 1.5,
        cap: 6.0,
        ring: 2.0,
    },
    min: FaceMinimums {
        response_curve: [120.0, 48.0],
        number_line: [120.0, 32.0],
        phase_ring_one: 48.0,
        phase_ring_two: 72.0,
        taps: [120.0, 56.0],
        taps_readouts: [120.0, 64.0],
    },
};
