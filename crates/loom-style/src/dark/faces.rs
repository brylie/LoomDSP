//! The faces' tokens (module-faces.md; the designer's round G answers).

use crate::{CutoffLine, FaceCurve, FaceHandle, FaceMinimums, FaceWell, Faces};

use super::hex;

/// The dark theme's faces.
pub(crate) const FACES: Faces = Faces {
    well: FaceWell {
        radius: 6.0,
        padding: 6.0,
    },
    handle: FaceHandle {
        size: 10.0,
        target: 24.0,
    },
    focus_inset: 2.0,
    curve: FaceCurve {
        width: 2.0,
        focus_width: 3.0,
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
    min: FaceMinimums {
        response_curve: [120.0, 48.0],
        number_line: [120.0, 32.0],
        phase_ring_one: 48.0,
        phase_ring_two: 72.0,
    },
};
