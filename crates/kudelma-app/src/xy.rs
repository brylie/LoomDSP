//! An XY scope on the telemetry thread: the last pairs of one paired probe, as
//! the points the canvas draws (`docs/design/panel-widgets.md`, XY scope, and
//! `docs/learn/reading-an-xy-scope.md`).

use kudelma_core::{PairChunk, PairKind};
use std::collections::VecDeque;

/// The most points one trace draws.
pub const MAX_POINTS: usize = 2048;

/// The longest history any `time` asks for, in seconds.
const LONGEST: f32 = 0.1;

/// How finely a point is drawn: a step of 1/2048 of half the frame, far under a
/// pixel. Rounding makes a still signal the same trace every time.
const STEPS: f32 = 2048.0;

/// The most pairs the long store keeps: twice what one trace draws, so a
/// window that shrinks to a finer stride keeps its coarser older points
/// while new ones arrive. Sized once, so the store never grows.
const LONG_CAPACITY: usize = 2 * MAX_POINTS;

/// How far a flow's point moves in one frame before the path takes it as a
/// jump, on a picture 2 wide: eight steps of the path, many times what a flow
/// moves at the fastest rate.
const PATH_JUMP: f32 = 8.0 * kudelma_core::STATE_PATH_STEP;

/// A value this large is off every range, and is finite, so a rotation of two
/// infinite values cannot make a NaN.
const LARGEST: f32 = 1e30;

/// The last pairs of one probe. Lives on the telemetry thread.
#[derive(Debug)]
pub struct XyTrace {
    /// Each kept pair with its engine frame, oldest first.
    pairs: VecDeque<(u64, [f32; 2])>,
    capacity: usize,
    /// For a window longer than `pairs` holds: every `stride`th pair by its
    /// frame number, oldest first (panel-widgets.md, XY scope, A module's
    /// own window).
    long: VecDeque<(u64, [f32; 2])>,
    /// How far apart the long store's pairs are, in frames: a power of two,
    /// so a coarser stride keeps a subset of a finer one. 0 while the window
    /// fits in `pairs`.
    stride: u64,
    /// The window the long store serves, in frames.
    window: u64,
    /// Engine frame of the next expected pair.
    next: Option<u64>,
    /// A state probe's last points, at most [`MAX_POINTS`], each with the
    /// engine frame of the block that made it, oldest first
    /// (panel-widgets.md, XY scope, A module's state).
    state: VecDeque<(u64, [f32; 2])>,
    /// The number of the state point expected next.
    next_point: Option<u64>,
    /// A state space face's path: a flow's place each time the point has
    /// moved [`kudelma_core::STATE_PATH_STEP`], or each step of a map, oldest
    /// first (module-faces.md, The shape form, The path).
    path: VecDeque<(u64, [f32; 2])>,
    /// The most pairs `path` keeps; 0 for a scope.
    path_points: usize,
    /// True when `path` is drawn as one line, so a jump starts it again.
    path_joined: bool,
    /// The arms that turn each pair into a joint's place, for a body of them:
    /// `path` then holds its tip and not the pair.
    arms: Option<kudelma_core::StateArms>,
}

impl XyTrace {
    /// A trace that keeps the longest history at this sample rate.
    pub fn new(sample_rate: f32) -> Self {
        let capacity = (LONGEST * sample_rate).ceil().max(1.0) as usize;
        Self {
            pairs: VecDeque::with_capacity(capacity),
            capacity,
            long: VecDeque::with_capacity(LONG_CAPACITY),
            stride: 0,
            window: 0,
            next: None,
            state: VecDeque::with_capacity(MAX_POINTS),
            next_point: None,
            path: VecDeque::new(),
            path_points: 0,
            path_joined: false,
            arms: None,
        }
    }

    /// Sets the window the trace draws, in frames, before chunks arrive. A
    /// window longer than the short store holds keeps every `stride`th
    /// pair, with `stride` the window over [`MAX_POINTS`], rounded up to a
    /// power of two: the same pairs whatever the chunks, so the trace does
    /// not shimmer. A coarser stride keeps the pairs that fall on it, and a
    /// finer one keeps the coarser pairs it has.
    pub fn set_window(&mut self, frames: usize) {
        let frames = frames as u64;
        self.window = frames;
        if frames <= self.capacity as u64 {
            self.stride = 0;
            self.long.clear();
            return;
        }
        let stride = frames.div_ceil(MAX_POINTS as u64).next_power_of_two();
        if stride > self.stride {
            self.long.retain(|(frame, _)| frame % stride == 0);
        }
        self.stride = stride;
    }

    /// Sets a state space face's path before chunks arrive: the window it
    /// covers, in frames, the most points it keeps, and whether a line joins
    /// them, as for a flow, or not, as for a map.
    pub fn set_path(&mut self, frames: usize, most: usize, joined: bool) {
        self.window = frames as u64;
        self.stride = 0;
        self.long.clear();
        self.path_points = most;
        self.path_joined = joined;
        self.path.drain(..self.path.len().saturating_sub(most));
    }

    /// Sets the arms the pairs are read through, before chunks arrive: the
    /// pairs are then a body's angles, and the path is its tip's
    /// (module-faces.md, The shape form, A body of arms).
    pub fn set_arms(&mut self, arms: Option<kudelma_core::StateArms>) {
        if self.arms != arms {
            self.path.clear();
        }
        self.arms = arms;
    }

    /// Where a pair is on the picture: itself, or the tip its arms reach.
    fn place(&self, pair: [f32; 2]) -> [f32; 2] {
        self.arms.map_or(pair, |arms| (arms.joints)(pair)[2])
    }

    /// Adds a chunk. If chunks were lost in between, the old pairs are dropped:
    /// a line across the gap would show a shape that is not in the signal.
    pub fn push(&mut self, chunk: &PairChunk) {
        if let PairKind::State { first } = chunk.kind {
            self.push_state(chunk, first);
            return;
        }
        if self.next.is_some_and(|next| next != chunk.frame) {
            self.pairs.clear();
            self.long.clear();
            self.path.clear();
        }
        let next = chunk.frame + u64::from(chunk.len);
        self.next = Some(next);
        self.pairs.extend((chunk.frame..).zip(chunk.pairs()));
        let excess = self.pairs.len().saturating_sub(self.capacity);
        self.pairs.drain(..excess);
        if self.path_points > 0 {
            self.push_path(chunk, next);
        }
        if self.stride > 0 {
            for kept in (chunk.frame..)
                .zip(chunk.pairs())
                .filter(|(frame, _)| frame % self.stride == 0)
            {
                if self.long.len() == LONG_CAPACITY {
                    self.long.pop_front();
                }
                self.long.push_back(kept);
            }
            let start = next.saturating_sub(self.window);
            while self.long.front().is_some_and(|(frame, _)| *frame < start) {
                self.long.pop_front();
            }
        }
    }

    /// [`XyTrace::trace_centred`] with 0 at the middle of the frame, as most
    /// tests draw it.
    #[cfg(test)]
    pub fn trace(&self, frames: usize, range: f32, rotate: bool, full: bool) -> kudelma_canvas::Trace {
        self.trace_centred(frames, range, 0.0, rotate, full)
    }

    /// What the canvas draws of the last `frames` frames: at most
    /// [`MAX_POINTS`] points, keeping every Nth by its frame number, so the
    /// kept points do not shimmer as new ones arrive. `centre` is the value
    /// at the middle of the frame and `range` the distance from it to each
    /// edge, so a unipolar scope frames 0 to 1 with a centre and a range of
    /// 0.5. `x` runs from 0 to 1 across the frame, and `y` from -1 to 1 up
    /// it, both clamped, never wrapped. With `full` false (the Reduced
    /// step), only the latest point. A silent signal is empty, so it draws
    /// nothing.
    pub fn trace_centred(
        &self,
        frames: usize,
        range: f32,
        centre: f32,
        rotate: bool,
        full: bool,
    ) -> kudelma_canvas::Trace {
        if self.next_point.is_some() {
            return self.state_trace(frames as u64, range, centre, rotate, full);
        }
        if self.stride > 0 && frames as u64 > self.capacity as u64 {
            return self.long_trace(frames as u64, range, centre, rotate, full);
        }
        let frames = frames.max(1) as u64;
        let every = frames.div_ceil(MAX_POINTS as u64);
        // Counted back from the newest kept frame, so a window always holds the
        // same number of points. A count that changed as frames arrive would
        // wake the UI for a still signal.
        let newest = self.next.unwrap_or(0).saturating_sub(1) / every * every;
        let since = newest.saturating_sub((frames / every - 1) * every);
        let window_start = self.next.unwrap_or(0).saturating_sub(frames);
        if !self.pairs.is_empty()
            && self
                .pairs
                .iter()
                .rev()
                .take_while(|(frame, _)| *frame >= window_start)
                .all(|(_, pair)| !drawable(pair))
        {
            return kudelma_canvas::Trace {
                invalid: true,
                ..Default::default()
            };
        }
        let recent = || {
            self.pairs
                .iter()
                .filter(|(frame, pair)| *frame >= since && drawable(pair))
        };
        if recent().all(|(_, pair)| *pair == [0.0, 0.0]) {
            return kudelma_canvas::Trace::default();
        }
        let draw = |&(_, pair): &(u64, [f32; 2])| point(pair, range, centre, rotate);
        let points = if full {
            recent().filter(|(frame, _)| frame % every == 0).map(draw).collect()
        } else {
            recent().next_back().map(draw).into_iter().collect()
        };
        kudelma_canvas::Trace {
            points,
            ..kudelma_canvas::Trace::default()
        }
    }
}

impl XyTrace {
    /// Adds a state chunk: its points by count, the newest [`MAX_POINTS`]
    /// kept. A gap in the points' numbers clears the trace, as a lost chunk
    /// does for pairs.
    fn push_state(&mut self, chunk: &PairChunk, first: u64) {
        if self.next_point.is_some_and(|next| next != first) {
            self.state.clear();
        }
        self.next_point = Some(first + u64::from(chunk.len));
        for pair in chunk.pairs() {
            if self.state.len() == MAX_POINTS {
                self.state.pop_front();
            }
            self.state.push_back((chunk.frame, pair));
        }
    }

    /// [`XyTrace::trace_centred`] for a state probe: every kept point made in
    /// the last `frames` frames, counted back from the newest point's block.
    fn state_trace(&self, frames: u64, range: f32, centre: f32, rotate: bool, full: bool) -> kudelma_canvas::Trace {
        let newest = self.state.back().map_or(0, |(frame, _)| *frame);
        let start = newest.saturating_sub(frames);
        let window = || self.state.iter().filter(|(frame, _)| *frame >= start);
        if window().next().is_some() && window().all(|(_, pair)| !drawable(pair)) {
            return kudelma_canvas::Trace {
                invalid: true,
                ..Default::default()
            };
        }
        let recent = || window().filter(|(_, pair)| drawable(pair));
        let draw = |&(_, pair): &(u64, [f32; 2])| point(pair, range, centre, rotate);
        let points = if full {
            recent().map(draw).collect()
        } else {
            recent().next_back().map(draw).into_iter().collect()
        };
        kudelma_canvas::Trace {
            points,
            ..kudelma_canvas::Trace::default()
        }
    }

    /// [`XyTrace::trace_centred`] for a window longer than the short store: the long
    /// store's pairs in the window, at most [`MAX_POINTS`] of the newest.
    fn long_trace(&self, frames: u64, range: f32, centre: f32, rotate: bool, full: bool) -> kudelma_canvas::Trace {
        let start = self.next.unwrap_or(0).saturating_sub(frames);
        let window = || self.long.iter().filter(|(frame, _)| *frame >= start);
        if window().next().is_some() && window().all(|(_, pair)| !drawable(pair)) {
            return kudelma_canvas::Trace {
                invalid: true,
                ..Default::default()
            };
        }
        let recent = || window().filter(|(_, pair)| drawable(pair));
        if recent().all(|(_, pair)| *pair == [0.0, 0.0]) {
            return kudelma_canvas::Trace::default();
        }
        let draw = |&(_, pair): &(u64, [f32; 2])| point(pair, range, centre, rotate);
        let points = if full {
            let count = recent().count();
            recent().skip(count.saturating_sub(MAX_POINTS)).map(draw).collect()
        } else {
            recent().next_back().map(draw).into_iter().collect()
        };
        kudelma_canvas::Trace {
            points,
            ..kudelma_canvas::Trace::default()
        }
    }
}

impl XyTrace {
    /// The newest whole picture of a module's state, `count` points each:
    /// the points as the module gave them, without those that are not
    /// numbers. A module gives a picture whole, so the number of a point says
    /// where it belongs, and a picture that has only half arrived waits
    /// (module-faces.md, The shape form, A live picture). They are rounded, so
    /// a system at rest is not news.
    pub fn whole(&self, count: usize) -> kudelma_canvas::Trace {
        let next = self.next_point.unwrap_or(0);
        let half = (next % count.max(1) as u64) as usize;
        let Some(start) = self.state.len().checked_sub(half + count) else {
            return kudelma_canvas::Trace::default();
        };
        let picture = self.state.range(start..start + count).map(|&(_, pair)| pair);
        kudelma_canvas::Trace {
            points: picture
                .filter(|pair| pair.iter().all(|v| v.is_finite()))
                .map(|pair| pair.map(|v| (v * STEPS).round() / STEPS))
                .collect(),
            ..kudelma_canvas::Trace::default()
        }
    }

    /// Adds a chunk to the path: for a flow each pair that is far enough from
    /// the last one kept, and for a map each new one, all as places on the
    /// picture. A kept one never changes, so the path does not shimmer as the
    /// point moves on. A flow that jumps, as on a reset, starts its path
    /// again: a line to the new place would show a way it never went.
    fn push_path(&mut self, chunk: &PairChunk, next: u64) {
        let apart = |[ax, ay]: [f32; 2], [bx, by]: [f32; 2]| (ax - bx).hypot(ay - by);
        // The chunk is in `pairs` already, so the pair before it is under it.
        let mut before = self
            .pairs
            .iter()
            .rev()
            .nth(chunk.len as usize)
            .map(|&(_, pair)| self.place(pair));
        for (frame, pair) in (chunk.frame..).zip(chunk.pairs()) {
            let pair = self.place(pair);
            if self.path_joined && before.is_some_and(|last| apart(pair, last) > PATH_JUMP) {
                self.path.clear();
            }
            before = Some(pair);
            // A map keeps each new point, however near, so its steps stay in
            // order; a flow keeps one each step along its line.
            let far = self.path.back().is_none_or(|&(_, last)| {
                if self.path_joined {
                    apart(pair, last) >= kudelma_core::STATE_PATH_STEP
                } else {
                    pair != last
                }
            });
            if drawable(&pair) && far {
                if self.path.len() >= self.path_points {
                    self.path.pop_front();
                }
                self.path.push_back((frame, pair));
            }
        }
        let start = next.saturating_sub(self.window);
        while self.path.front().is_some_and(|(frame, _)| *frame < start) {
            self.path.pop_front();
        }
    }

    /// A state space face's path: the pairs it keeps, then the newest pair,
    /// kept or not, so the dot at its end moves smoothly. A system at rest is
    /// a point and not a silence, so it still draws (module-faces.md, The
    /// shape form). A body of arms has its joints as they are now.
    pub fn path(&self, range: f32, centre: f32) -> kudelma_canvas::Trace {
        let newest = self.pairs.iter().rev().map(|&(_, pair)| pair).find(drawable);
        let draw = |place| point(place, range, centre, false);
        let points: Vec<[f32; 2]> = (self.path.iter().map(|&(_, place)| place))
            .chain(newest.map(|pair| self.place(pair)))
            .map(draw)
            .collect();
        let joints = self.arms.zip(newest).map(|(arms, pair)| (arms.joints)(pair).map(draw));
        kudelma_canvas::Trace {
            invalid: points.is_empty() && !self.pairs.is_empty(),
            points,
            joints: joints.map_or_else(Vec::new, |joints| joints.to_vec()),
            ..kudelma_canvas::Trace::default()
        }
    }
}

/// False for a pair that is not a number, which has no place in the frame.
fn drawable(pair: &[f32; 2]) -> bool {
    !pair[0].is_nan() && !pair[1].is_nan()
}

/// One pair as a point on the frame. Rotation comes before clamping, so a
/// full-scale mono sine reaches past the edge when turned, and stops there.
/// `centre` is the value at the middle of the frame.
fn point(pair: [f32; 2], range: f32, centre: f32, rotate: bool) -> [f32; 2] {
    let [x, y] = pair.map(|value| value.clamp(-LARGEST, LARGEST) - centre);
    let (across, up) = if rotate {
        // A mono signal, with x equal to y, is then a vertical line.
        (
            (y - x) * std::f32::consts::FRAC_1_SQRT_2,
            (x + y) * std::f32::consts::FRAC_1_SQRT_2,
        )
    } else {
        (x, y)
    };
    let edge = |value: f32| ((value / range).clamp(-1.0, 1.0) * STEPS).round() / STEPS;
    [(edge(across) + 1.0) * 0.5, edge(up)]
}

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod tests;
