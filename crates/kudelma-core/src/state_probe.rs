//! A module's own state as points for an XY scope, apart from its outputs
//! (`docs/design/telemetry.md`, State probes).
//!
//! A module that draws its state keeps a [`StateRing`], pushes a point each
//! time its state moves on (a map's step, a flow's integration step), and
//! hands the ring's points to [`Module::state_points`](crate::Module::state_points).
//! The engine asks only while a state probe watches the module, after each
//! block, and packs the points into pair chunks.

/// The points a module made since the engine last asked: a fixed ring that
/// never allocates after it is made. Full, it drops its oldest point and
/// counts it, so the reader can tell that points were lost.
#[derive(Debug, Clone)]
pub struct StateRing<const N: usize> {
    /// The points, `len` of them from `start`, wrapping.
    points: [[f32; 2]; N],
    /// Index of the oldest point.
    start: usize,
    /// Number of points held.
    len: usize,
    /// Points dropped because the ring was full, since the last drain.
    lost: u64,
}

impl<const N: usize> Default for StateRing<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> StateRing<N> {
    /// An empty ring.
    pub const fn new() -> Self {
        Self {
            points: [[0.0; 2]; N],
            start: 0,
            len: 0,
            lost: 0,
        }
    }

    /// Adds a point. When the ring is full, the oldest is dropped and
    /// counted.
    #[inline]
    pub fn push(&mut self, point: [f32; 2]) {
        if N == 0 {
            self.lost += 1;
            return;
        }
        if self.len == N {
            self.points[self.start] = point;
            self.start = (self.start + 1) % N;
            self.lost += 1;
        } else {
            self.points[(self.start + self.len) % N] = point;
            self.len += 1;
        }
    }

    /// Gives every held point to `sink`, oldest first, with the count of
    /// points lost before them, and empties the ring.
    pub fn drain_into(&mut self, sink: &mut StateSink<'_>) {
        sink.lost(self.lost);
        for i in 0..self.len {
            sink.point(self.points[(self.start + i) % N]);
        }
        self.start = 0;
        self.len = 0;
        self.lost = 0;
    }

    /// Forgets every held point, as after a reset.
    pub fn clear(&mut self) {
        self.start = 0;
        self.len = 0;
        self.lost = 0;
    }

    /// The number of points held.
    pub fn len(&self) -> usize {
        self.len
    }

    /// True when no point is held.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Where a module gives its state points. The engine makes one for each
/// call to [`Module::state_points`](crate::Module::state_points).
pub struct StateSink<'a> {
    /// Takes one point, with the number of points lost just before it.
    point: &'a mut dyn FnMut([f32; 2], u64),
    /// Points reported lost that no point has followed yet.
    lost: u64,
    /// Every point reported lost.
    total_lost: u64,
}

impl<'a> StateSink<'a> {
    /// A sink that gives each point to `point`, with the number of points
    /// lost just before it.
    pub fn new(point: &'a mut dyn FnMut([f32; 2], u64)) -> Self {
        Self {
            point,
            lost: 0,
            total_lost: 0,
        }
    }

    /// Takes one point, the next in time.
    #[inline]
    pub fn point(&mut self, point: [f32; 2]) {
        (self.point)(point, self.lost);
        self.lost = 0;
    }

    /// Notes `count` points the module dropped before the next point.
    pub fn lost(&mut self, count: u64) {
        self.lost += count;
        self.total_lost += count;
    }

    /// Points reported lost after the last point given.
    pub fn trailing_lost(&self) -> u64 {
        self.lost
    }

    /// Every point the module reported lost.
    pub fn lost_count(&self) -> u64 {
        self.total_lost
    }
}

#[cfg(test)]
mod tests;
