//! The Reverb's taps face (module-faces.md, The taps face; reverb.md, The
//! Taps face for the Reverb): the pre-delay gap, the early reflections of
//! the left side as stems, and the tail as a falling envelope that reaches
//! -60 dB at the decay, with handles for Decay and Pre-delay. Its words are
//! the spoken line, which the face's node now carries.

use super::text::spoken_line;
use super::{MOST_PREDELAY, Reverb, SHAPES, TAP_SEEDS};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, Stem, StemKind, Tail, TapsPicture, Tempo};
use kudelma_dsp::reverb::{Taps, tap_level};

/// The time axis's ends in seconds: from 1 ms, under the shortest pre-delay
/// it draws, to 60 s, the longest decay, so each handle sits where its knob
/// says (module-faces.md, The taps face, The axis).
pub(super) const AXIS: [f32; 2] = [0.001, 60.0];

/// The display value of where the bright edge runs down the tail: 0 while
/// none runs, else the share of the decay it has run.
pub(super) const EDGE: &str = "edge";

/// The decay the Reverb plays now, in seconds, before any limit: the
/// time its taps face's band runs to. It never holds.
pub(super) fn reverb_time(params: &[f32], _: Tempo, _: f64) -> (f64, bool) {
    (f64::from(params[Reverb::DECAY].clamp(0.1, 60.0)), false)
}

/// The Reverb's picture: in Room, Hall, and Shimmer, the left side's early
/// reflections after the pre-delay, each at the level the module reads it,
/// `0.5 / (1 + t / 20 ms)`, at its size's scale; then the tail from the end
/// of the gap at full level to -60 dB a decay later. Decay's handle sits
/// at the tail's end, near the axis; Pre-delay's at the end of the gap, at
/// the top (reverb.md, The Taps face for the Reverb).
/// The quietest level the face shows, in dB: the axis.
const FLOOR_DB: f32 = -60.0;

/// A linear level as a height on the face's one scale, in dB: 1 at 0 dB,
/// the top, and 0 at -60 dB, the axis, where the tail ends. The stems and
/// the tail share it, so one height is one level (module designer,
/// 2026-12-20).
fn db_height(level: f32) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    (1.0 - 20.0 * level.log10() / FLOOR_DB).clamp(0.0, 1.0)
}

pub(super) fn reverb_stems(params: &[f32], tempo: Tempo, rate: f64) -> TapsPicture {
    let (decay, _) = reverb_time(params, tempo, rate);
    let predelay = params[Reverb::PREDELAY].clamp(0.0, MOST_PREDELAY);
    let size = params[Reverb::SIZE].clamp(0.0, 1.0);
    let mode = Reverb::mode_of(params[Reverb::MODE]);
    let mut stems = Vec::new();
    if let Some(index) = Reverb::shape_index(mode) {
        let shape = &SHAPES[index];
        let taps = Taps::stratified(TAP_SEEDS[index], shape.taps.0, shape.taps.1, shape.taps.2);
        let scale = Reverb::tap_scale(size);
        for i in 0..taps.count() {
            let after = taps.seconds(i) * scale;
            stems.push(Stem {
                time: (f64::from(predelay) + after) as f32,
                level: db_height(super::EARLY_LEVEL * tap_level(after)),
                faded: false,
                kind: StemKind::Echo,
            });
        }
    }
    let end = predelay + decay as f32;
    TapsPicture {
        time: decay,
        held: false,
        stems,
        // Damping fades the tail from bright to dim: none keeps it bright
        // to its end.
        tail: Some(Tail {
            from: predelay,
            to: end,
            bright: 1.0 - params[Reverb::DAMPING].clamp(0.0, 1.0),
        }),
        handles: vec![[end, 0.0], [predelay, 1.0]],
        handle_stems: vec![None, None],
        hollow: None,
    }
}

/// The face's words: the spoken line, then the damping in words, since
/// the tail's colour alone must not carry it, then "Left side shown.",
/// since the right side's reflections differ (module-faces.md, The taps
/// face, Stereo).
pub(super) fn face_line(read: &PanelRead<'_>) -> String {
    let damping = (read.params[Reverb::DAMPING].clamp(0.0, 1.0) * 100.0).round();
    format!(
        "{} Damping {damping}%: high sounds fade sooner. Left side shown.",
        spoken_line(read)
    )
}

/// The Reverb's face: on 1 ms to 60 s, Decay and Pre-delay along x, and
/// the mode in its title band. Decay is the first handle: the face's time,
/// whose band shows modulation.
pub(super) static REVERB_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("decay"), Handle::along("pre_delay")],
    reads: &["time_now", EDGE],
    mode: Some("mode"),
    draws: FaceDraw::Taps {
        time: reverb_time,
        stems: reverb_stems,
        line: face_line,
        axis: AXIS,
        follows_tempo: false,
        beats: false,
        signed: false,
        choice_place: None,
        band: 0,
        direct: None,
        sweep: None,
        edge: Some(EDGE),
    },
};

/// The edge's place on the tail now, from 0 at the tail's start to 1 at
/// its end: where a soft bright mark runs while sound comes in, at the
/// decay's pace (reverb.md, The running edge). Plain arithmetic per frame,
/// so it is the same at every block size.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Edge {
    /// How far the edge has run, or 0 while none runs.
    place: f64,
    /// True once a frame above the floor came in during this run.
    heard: bool,
}

/// The input level that counts as sound coming in: -60 dB.
const HEARD: f32 = 0.001;

impl Edge {
    /// One frame: `level` is the larger side's size, and `step` the share
    /// of the decay one frame takes. A run starts with sound, and at its
    /// end runs again only if sound came in during it, so it finishes the
    /// pass it is on after the input stops.
    pub(super) fn tick(&mut self, level: f32, step: f64) {
        let loud = level > HEARD;
        if self.place > 0.0 {
            self.heard |= loud;
            self.place += step;
            if self.place >= 1.0 {
                self.place = if self.heard { step } else { 0.0 };
                self.heard = false;
            }
        } else if loud {
            self.place = step;
            self.heard = false;
        }
    }

    /// Where it is now, as the `edge` display value.
    pub(super) fn place(self) -> f32 {
        self.place as f32
    }

    /// Back to no run, as after a reset.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
