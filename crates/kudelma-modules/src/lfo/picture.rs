//! The built-in tables as the LFO's face draws them (module-faces.md, The
//! Waveform face). The face reads a table's own shape, and not the cycle the
//! engine played, so a wave that lasts days shows at once. Only the control
//! side calls this: the engine reads the levels the controller built.

use kudelma_core::Builtin;
use kudelma_dsp::wavetable::builtin::BuiltinBuilder;
use kudelma_dsp::wavetable::levels::FRAME;
use std::sync::OnceLock;

/// The most frames a built-in table has.
const MOST_FRAMES: usize = 64;

/// Each frame's shape, made the first time a face asks for it and kept: a
/// frame is 2,048 samples, and a turn of Position asks for the same ones
/// again and again.
static SHAPES: [[OnceLock<Box<[f32]>>; MOST_FRAMES]; Builtin::ALL.len()] =
    [const { [const { OnceLock::new() }; MOST_FRAMES] }; Builtin::ALL.len()];

/// The shape of frame `j` of `table`.
fn shape(table: Builtin, j: usize) -> &'static [f32] {
    let place = Builtin::ALL.iter().position(|t| *t == table).unwrap_or(0);
    SHAPES[place][j.min(table.frames() - 1)].get_or_init(|| {
        let mut out = vec![0.0; FRAME].into_boxed_slice();
        BuiltinBuilder::new().build_shape(table, j.min(table.frames() - 1), &mut out);
        out
    })
}

/// `table` at `phase`, from 0 to 1, with its frames mixed at `position`, as
/// the reader mixes them (wavetables.md, rule 10). It takes a straight line
/// between two samples, which on a face is closer than a pixel.
pub(super) fn at(table: Builtin, phase: f64, position: f32) -> f32 {
    let place = f64::from(position.clamp(0.0, 1.0)) * (table.frames() - 1) as f64;
    let (from, mix) = (place.floor() as usize, place.fract() as f32);
    let sample = |j: usize| {
        let frame = shape(table, j);
        let x = phase.clamp(0.0, 1.0) * frame.len() as f64;
        let (k, part) = (x.floor() as usize, x.fract() as f32);
        let [a, b] = [k, k + 1].map(|k| frame[k % frame.len()]);
        a + (b - a) * part
    };
    let a = sample(from);
    if mix == 0.0 {
        a
    } else {
        a + (sample(from + 1) - a) * mix
    }
}
