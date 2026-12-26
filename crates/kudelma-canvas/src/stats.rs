//! Counters for the work the canvas does: frames drawn, geometry built,
//! and data uploaded to the GPU.
//!
//! They let a script check the drawing rules (ADR-0010) on the running
//! app: an idle patch draws no frames, and turning a knob builds and
//! uploads control data only, never the tiles, ports, and cables.
//!
//! Each count is kept twice: once for the whole process, which the app's
//! frame-rate report reads from its own thread, and once for the current
//! thread, so a test can count its own canvas while other tests run.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// What the canvas has done so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderCounts {
    /// Frames drawn on the GPU.
    pub frames: u64,
    /// Tile, port, and cable geometry built from the scene.
    pub scene_builds: u64,
    /// Panel control geometry built from the scene and its values.
    pub control_builds: u64,
    /// Tile, port, and cable data uploaded to the GPU.
    pub scene_uploads: u64,
    /// Panel control data uploaded to the GPU.
    pub control_uploads: u64,
    /// Overlay data (hover, selection, cable drags) uploaded to the GPU.
    pub overlay_uploads: u64,
    /// Scope traces built from their points.
    pub trace_builds: u64,
    /// Scope trace data uploaded to the GPU.
    pub trace_uploads: u64,
    /// Step grid pictures built: one for each grid whose data, place, or
    /// style changed (`data_view.rs`).
    pub data_builds: u64,
    /// Step grid pictures uploaded to the GPU: once for each new build key.
    pub data_uploads: u64,
    /// Painted text and boxes (glyph quads, floating boxes) uploaded to the
    /// GPU. A still frame whose painted text did not change uploads none.
    pub text_uploads: u64,
    /// Glyph images rasterised into the atlas.
    pub glyph_rasters: u64,
    /// Glyphs left out because the atlas was full at its largest size.
    pub glyph_skips: u64,
    /// New pictures of moving faces the frame budget drew.
    pub face_draws: u64,
    /// New pictures of moving faces the frame budget held back: a miss, a
    /// tick sat out at 15 fps, or a face that redraws only on change.
    pub face_skips: u64,
}

/// Message classes that can request a canvas frame (#252).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameCause {
    Tick,
    Live,
    /// Meter levels and scope, history, spectrum, and XY traces.
    Meters,
    /// Lights and readouts, apart from meters, so a running transport's
    /// bar face is not read as a meter fault (frame-meter.md, Causes).
    Lights,
    Control,
    Input,
    Redraw,
    Forced,
    /// Audio load, warnings, input drift, or device health.
    Audio,
    /// The window starts its watchers or ends a measurement.
    Lifecycle,
    Other,
}

impl FrameCause {
    /// True for a live reading or a frame that changes no view: a tick, a
    /// live frame, meters, lights, or a forced frame. The app marks the
    /// accessibility tree's live values as waiting for these, and asks no
    /// focus question.
    pub fn is_live(self) -> bool {
        matches!(
            self,
            Self::Tick | Self::Live | Self::Meters | Self::Lights | Self::Forced
        )
    }
}

/// How many kinds of [`FrameCause`] there are.
pub const CAUSE_COUNT: usize = FrameCause::Other as usize + 1;

/// Frame totals by cause, in the order printed by the measure report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameCauses(pub [u64; CAUSE_COUNT]);

impl FrameCauses {
    /// Totals for the whole process.
    pub fn process() -> Self {
        Self(std::array::from_fn(|i| CAUSES[i].load(Ordering::Relaxed)))
    }

    /// Counts accumulated since an earlier snapshot.
    pub fn since(self, earlier: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i].saturating_sub(earlier.0[i])))
    }
}

static PENDING_CAUSES: AtomicU64 = AtomicU64::new(0);
static CAUSES: [AtomicU64; CAUSE_COUNT] = [const { AtomicU64::new(0) }; CAUSE_COUNT];

thread_local! {
    /// How many times this thread asked for a frame, by cause. `CAUSES` is for
    /// the whole process and counts frames, so tests running side by side
    /// cannot read a request of their own from it.
    static REQUESTS: [Cell<u64>; CAUSE_COUNT] = const { [const { Cell::new(0) }; CAUSE_COUNT] };
}

/// Marks a message as a cause of the next rendered frame.
pub fn request_frame(cause: FrameCause) {
    PENDING_CAUSES.fetch_or(1 << cause as u8, Ordering::Relaxed);
    REQUESTS.with(|requests| {
        let cell = &requests[cause as usize];
        cell.set(cell.get() + 1);
    });
}

/// How many times this thread asked for a frame with this cause.
pub fn requests_this_thread(cause: FrameCause) -> u64 {
    REQUESTS.with(|requests| requests[cause as usize].get())
}

impl RenderCounts {
    /// The counts for the whole process.
    pub fn process() -> Self {
        let read = |i: Counter| GLOBAL[i as usize].load(Ordering::Relaxed);
        Self::from_fn(read)
    }

    /// The counts for the current thread only.
    pub fn this_thread() -> Self {
        LOCAL.with(|local| Self::from_fn(|i| local[i as usize].get()))
    }

    fn from_fn(read: impl Fn(Counter) -> u64) -> Self {
        Self {
            frames: read(Counter::Frames),
            scene_builds: read(Counter::SceneBuilds),
            control_builds: read(Counter::ControlBuilds),
            scene_uploads: read(Counter::SceneUploads),
            control_uploads: read(Counter::ControlUploads),
            overlay_uploads: read(Counter::OverlayUploads),
            trace_builds: read(Counter::TraceBuilds),
            trace_uploads: read(Counter::TraceUploads),
            data_builds: read(Counter::DataBuilds),
            data_uploads: read(Counter::DataUploads),
            text_uploads: read(Counter::TextUploads),
            glyph_rasters: read(Counter::GlyphRasters),
            glyph_skips: read(Counter::GlyphSkips),
            face_draws: read(Counter::FaceDraws),
            face_skips: read(Counter::FaceSkips),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Counter {
    Frames,
    SceneBuilds,
    ControlBuilds,
    SceneUploads,
    ControlUploads,
    OverlayUploads,
    TraceBuilds,
    TraceUploads,
    TextUploads,
    GlyphRasters,
    GlyphSkips,
    FaceDraws,
    FaceSkips,
    DataBuilds,
    DataUploads,
    ImageUploads,
}

const COUNTERS: usize = 16;

static GLOBAL: [AtomicU64; COUNTERS] = [const { AtomicU64::new(0) }; COUNTERS];

thread_local! {
    static LOCAL: [Cell<u64>; COUNTERS] = const { [const { Cell::new(0) }; COUNTERS] };
}

/// The frame budget's cost of one unit, in nanoseconds, as last measured,
/// and how many faces it has stepped down now: gauges for the bench line,
/// not counts.
static FACE_UNIT_NANOS: AtomicU64 = AtomicU64::new(0);
static FACES_SIMPLIFIED: AtomicU64 = AtomicU64::new(0);

/// Notes the frame budget's cost of one unit and how many faces it has
/// stepped down now, for the bench line.
pub(crate) fn set_face_budget(unit: std::time::Duration, simplified: usize) {
    FACE_UNIT_NANOS.store(u64::try_from(unit.as_nanos()).unwrap_or(u64::MAX), Ordering::Relaxed);
    FACES_SIMPLIFIED.store(simplified as u64, Ordering::Relaxed);
}

/// The frame budget's cost of one unit, as last measured, and how many
/// faces it has stepped down now, for the process (`kudelma-app --measure`).
pub fn face_budget() -> (std::time::Duration, u64) {
    (
        std::time::Duration::from_nanos(FACE_UNIT_NANOS.load(Ordering::Relaxed)),
        FACES_SIMPLIFIED.load(Ordering::Relaxed),
    )
}

/// Adds one to `counter`, for this thread and for the process.
pub(crate) fn count(counter: Counter) {
    add(counter, 1);
}

/// Adds `by` to `counter`, for this thread and for the process.
pub(crate) fn add(counter: Counter, by: u64) {
    if by == 0 {
        return;
    }
    GLOBAL[counter as usize].fetch_add(by, Ordering::Relaxed);
    LOCAL.with(|local| {
        let cell = &local[counter as usize];
        cell.set(cell.get() + by);
    });
}

/// Frames skipped before the longest gap is tracked: they include
/// start-up work.
const WARM_UP: u64 = 10;

/// When the clock for frame gaps started.
static EPOCH: OnceLock<Instant> = OnceLock::new();
/// The time of the last frame, in nanoseconds since `EPOCH`.
static LAST_FRAME: AtomicU64 = AtomicU64::new(0);
/// The longest gap between two frames after the warm-up, in nanoseconds.
static LONGEST_GAP: AtomicU64 = AtomicU64::new(0);

/// Counts a frame drawn on the GPU and tracks the longest gap between two.
pub(crate) fn frame() {
    let mut pending = PENDING_CAUSES.swap(0, Ordering::Relaxed);
    if pending == 0 {
        pending = 1 << FrameCause::Redraw as u8;
    }
    for (i, counter) in CAUSES.iter().enumerate() {
        if pending & (1 << i) != 0 {
            counter.fetch_add(1, Ordering::Relaxed);
        }
    }
    let epoch = *EPOCH.get_or_init(Instant::now);
    let now = u64::try_from(epoch.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let last = LAST_FRAME.swap(now, Ordering::Relaxed);
    let seen = GLOBAL[Counter::Frames as usize].load(Ordering::Relaxed);
    if seen >= WARM_UP {
        LONGEST_GAP.fetch_max(now.saturating_sub(last), Ordering::Relaxed);
    }
    count(Counter::Frames);
}

/// The longest gap between two frames drawn in this process, after the
/// first few. With frames drawn back to back, it is the slowest frame.
pub fn longest_frame_gap() -> Duration {
    Duration::from_nanos(LONGEST_GAP.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests;
