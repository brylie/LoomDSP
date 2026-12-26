//! What Stutter's face shows: the last of the sound, the slice it caught,
//! and where it reads it (`docs/design/module-faces.md`, The slice form).
//! It only listens: nothing here reaches the sound.

use crate::refresh::Refresh;
use kudelma_core::{SLICE_AFTER, SLICE_BEFORE, SLICE_SCALES, SliceMode, SliceState, slice_scale};

/// How long one step of the recent sound lasts, in seconds: under half a
/// column at the shortest axis.
const STEP_SECONDS: f32 = 0.0005;

/// A sample under this, 80 dB down, does not move the picture.
const SILENT: f32 = 0.0001;

/// The lowest and highest sample of nothing yet.
const EMPTY: [f32; 2] = [f32::INFINITY, f32::NEG_INFINITY];

/// `span` widened to hold `other`.
#[inline]
fn widen(span: &mut [f32; 2], other: [f32; 2]) {
    span[0] = span[0].min(other[0]);
    span[1] = span[1].max(other[1]);
}

/// `span`, or `[0, 0]` when nothing widened it.
fn settled(span: [f32; 2]) -> [f32; 2] {
    if span[0] <= span[1] { span } else { [0.0; 2] }
}

/// What the face shows, kept a frame at a time.
#[derive(Debug, Clone)]
pub(super) struct Caught {
    rate: f32,
    /// The frames in one step of `recent`.
    every: usize,
    /// The lowest and highest sample heard in each step, a ring whose next
    /// place is `at`. It is as long as the part before the slice's start at
    /// the longest axis. Allocated in `new`.
    recent: Vec<[f32; 2]>,
    at: usize,
    /// The step being heard now, and its frames so far.
    step: [f32; 2],
    frames: usize,
    /// Frames since a sample was last louder than [`SILENT`].
    quiet: usize,
    /// The sound just before the slice and the slice itself, as columns,
    /// fixed when the gate rose and filled as the slice was caught.
    before: [[f32; 2]; SLICE_BEFORE],
    after: [[f32; 2]; SLICE_AFTER],
    /// The axis: it follows the length while listening, and holds still
    /// while a slice is caught.
    scale: f32,
    mode: SliceMode,
    /// One pass, and the place it is read, in frames.
    length: f32,
    head: f32,
    speed: f32,
    backward: bool,
    refresh: Refresh,
}

impl Caught {
    /// Nothing heard, at `rate` frames a second.
    pub(super) fn new(rate: f32) -> Self {
        let every = ((STEP_SECONDS * rate).round() as usize).max(1);
        let longest = SLICE_SCALES[SLICE_SCALES.len() - 1] * SLICE_BEFORE as f32 / SLICE_AFTER as f32;
        let steps = (longest * rate / every as f32).ceil() as usize + 1;
        Self {
            rate,
            every,
            recent: vec![[0.0; 2]; steps],
            at: 0,
            step: EMPTY,
            frames: 0,
            quiet: steps * every,
            before: [[0.0; 2]; SLICE_BEFORE],
            after: [EMPTY; SLICE_AFTER],
            scale: SLICE_SCALES[0],
            mode: SliceMode::Listening,
            length: 0.0,
            head: 0.0,
            speed: 1.0,
            backward: false,
            refresh: Refresh::new(rate),
        }
    }

    /// Takes another's state in place, so nothing is allocated (ADR-0022).
    /// Both run at the same rate.
    pub(super) fn copy_from(&mut self, other: &Self) {
        self.recent.copy_from_slice(&other.recent);
        self.at = other.at;
        self.step = other.step;
        self.frames = other.frames;
        self.quiet = other.quiet;
        self.before = other.before;
        self.after = other.after;
        self.scale = other.scale;
        self.mode = other.mode;
        self.length = other.length;
        self.head = other.head;
        self.speed = other.speed;
        self.backward = other.backward;
        self.refresh = other.refresh;
    }

    /// Forgets everything heard.
    pub(super) fn clear(&mut self) {
        self.recent.fill([0.0; 2]);
        self.at = 0;
        self.step = EMPTY;
        self.frames = 0;
        self.quiet = self.recent.len() * self.every;
        self.mode = SliceMode::Listening;
        self.head = 0.0;
        self.speed = 1.0;
        self.backward = false;
        self.refresh.touch();
    }

    /// The gate rose: a slice of `length` frames starts. The sound just
    /// before it is fixed, and so is the axis.
    pub(super) fn begin(&mut self, length: usize) {
        self.scale = slice_scale(length as f32 / self.rate);
        self.before = self.columns_before(self.scale);
        self.after = [EMPTY; SLICE_AFTER];
        self.mode = SliceMode::Catching;
        self.length = length as f32;
        self.head = 0.0;
    }

    /// Frame `frame` of the slice was caught.
    #[inline]
    pub(super) fn catch(&mut self, frame: usize, sides: [f32; 2]) {
        let column = frame as f32 / (self.scale * self.rate) * SLICE_AFTER as f32;
        let column = (column as usize).min(SLICE_AFTER - 1);
        widen(&mut self.after[column], span(sides));
        self.mode = SliceMode::Catching;
        self.read(frame, false);
    }

    /// The slice goes round, `length` frames long, and the repeat stage is
    /// `frame` frames into a pass.
    #[inline]
    pub(super) fn repeat(&mut self, frame: usize, length: usize, backward: bool) {
        self.mode = SliceMode::Repeating;
        self.length = length as f32;
        let place = if backward {
            length - 1 - frame.min(length - 1)
        } else {
            frame
        };
        self.read(place, backward);
    }

    /// No slice: the sound passes, and the next one would last `seconds`.
    #[inline]
    pub(super) fn listen(&mut self, seconds: f32) {
        self.mode = SliceMode::Listening;
        self.length = seconds * self.rate;
    }

    /// The place that is heard. At full speed it is the repeat stage's own
    /// `place`. While the sound slows, the ear hears an earlier place, so
    /// the head goes on from where it was, as slowly as the sound does.
    #[inline]
    fn read(&mut self, place: usize, backward: bool) {
        self.backward = backward;
        if self.speed >= 1.0 {
            self.head = place as f32;
            return;
        }
        let step = if backward { -self.speed } else { self.speed };
        self.head = (self.head + step).rem_euclid(self.length.max(1.0));
    }

    /// One frame of what is heard, at `speed`, after the stop stage.
    #[inline]
    pub(super) fn hear(&mut self, sides: [f32; 2], speed: f32) {
        self.speed = speed;
        let heard = span(sides);
        self.quiet = if heard[1].max(-heard[0]) > SILENT {
            0
        } else {
            self.quiet.saturating_add(1)
        };
        widen(&mut self.step, heard);
        self.frames += 1;
        if self.frames >= self.every {
            self.recent[self.at] = settled(self.step);
            self.at = (self.at + 1) % self.recent.len();
            self.step = EMPTY;
            self.frames = 0;
        }
        let moving = self.moving();
        self.refresh.tick(|| moving);
    }

    /// True while the picture moves: a slice is caught, or sound is still in
    /// it.
    pub(super) fn moving(&self) -> bool {
        self.mode != SliceMode::Listening || self.quiet < self.recent.len() * self.every
    }

    /// The last of the sound as columns at the axis `scale`, the newest
    /// ending at the slice's start. Each is the lowest and highest of the
    /// steps it covers, and there is always at least one.
    fn columns_before(&self, scale: f32) -> [[f32; 2]; SLICE_BEFORE] {
        let steps = self.recent.len();
        let per_column = scale / SLICE_AFTER as f32 * self.rate / self.every as f32;
        core::array::from_fn(|column| {
            let age = (SLICE_BEFORE - column) as f32;
            let oldest = ((age * per_column).ceil() as usize).clamp(1, steps);
            let newest = (((age - 1.0) * per_column) as usize).min(oldest - 1);
            let mut span = EMPTY;
            for back in newest + 1..=oldest {
                widen(&mut span, self.recent[(self.at + steps - back) % steps]);
            }
            settled(span)
        })
    }

    /// When the picture changed, for `Module::readout_version`.
    pub(super) fn version(&self) -> u32 {
        self.refresh.version()
    }

    /// The picture now.
    pub(super) fn state(&self) -> SliceState {
        let listening = self.mode == SliceMode::Listening;
        let seconds = self.length / self.rate;
        let scale = if listening { slice_scale(seconds) } else { self.scale };
        let before = if listening {
            self.columns_before(scale)
        } else {
            self.before
        };
        let mut columns = [[0.0; 2]; SLICE_BEFORE + SLICE_AFTER];
        columns[..SLICE_BEFORE].copy_from_slice(&before);
        if !listening {
            for (column, &span) in columns[SLICE_BEFORE..].iter_mut().zip(&self.after) {
                *column = settled(span);
            }
        }
        SliceState {
            mode: self.mode,
            scale,
            length: seconds,
            head: self.head / self.rate,
            speed: self.speed,
            backward: self.backward,
            columns,
        }
    }
}

/// The lower and the higher of the two sides.
#[inline]
fn span([left, right]: [f32; 2]) -> [f32; 2] {
    [left.min(right), left.max(right)]
}

#[cfg(test)]
mod tests;
