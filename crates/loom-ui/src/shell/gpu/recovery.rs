//! What the shell does when drawing fails, in plain code that needs no GPU
//! (ui-layer.md, section 2, rule 12).
//!
//! Three kinds of failure stay apart. A surface that is out of date or lost
//! is set up again on the same device. A device that is lost is made again,
//! and the device generation moves on, so everything built for the old
//! device is built again. Any other failed frame is skipped, and three in a
//! row count as a lost device; a timeout is skipped and not counted. A new
//! device that cannot be made is tried again after a growing wait. The
//! shell reads the clock and gives the time to these functions, so they
//! are tested with a clock the test moves.

use crate::event::Graphics;
use std::time::{Duration, Instant};

/// How many failed frames in a row, other than timeouts, count as a lost
/// device.
pub(crate) const FAILED_FRAMES_FOR_LOSS: u32 = 3;

/// The waits between tries to make a new device: 1, 2, 4, 8, and 16
/// seconds, then every 30 seconds.
pub(crate) const RETRY_WAITS: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(16),
];

/// The wait between tries once [`RETRY_WAITS`] are used up.
pub(crate) const RETRY_EVERY: Duration = Duration::from_secs(30);

/// The title's note while a new device is being made.
pub(crate) const RESTARTING_NOTE: &str = "(graphics restarting)";

/// The title's note once making a new device has failed.
pub(crate) const FAILED_NOTE: &str = "(graphics could not restart)";

/// Why a frame could not be drawn, as the shell sorts wgpu's surface
/// errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameError {
    /// The surface no longer matches the window, as after a resize.
    Outdated,
    /// The surface was lost.
    Lost,
    /// No frame came in time, as for a hidden or covered window on macOS.
    Timeout,
    /// No memory for the frame.
    OutOfMemory,
    /// A failure wgpu does not name.
    Other,
}

impl From<&wgpu::SurfaceError> for FrameError {
    fn from(error: &wgpu::SurfaceError) -> Self {
        match error {
            wgpu::SurfaceError::Outdated => Self::Outdated,
            wgpu::SurfaceError::Lost => Self::Lost,
            wgpu::SurfaceError::Timeout => Self::Timeout,
            wgpu::SurfaceError::OutOfMemory => Self::OutOfMemory,
            wgpu::SurfaceError::Other => Self::Other,
        }
    }
}

/// What the shell does before it draws a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Before {
    /// Draw on the device it has.
    Draw,
    /// The device is lost and the next try is not due: draw nothing.
    Skip,
    /// The device is lost and a try is due: make a new one first.
    Remake,
}

/// What the shell does after a failed frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Set the surface up again on the same device, and draw again at once.
    Reconfigure,
    /// Draw nothing this time; the next frame tries again.
    Skip,
    /// The device is lost: make a new one.
    Rebuild,
}

/// The shell's account of its device: how drawing has failed lately, and
/// whether a new device is due.
#[derive(Debug, Default)]
pub(crate) struct Recovery {
    /// Failed frames in a row, timeouts left out.
    failed: u32,
    /// The surface was set up again after it was lost, and no frame has
    /// been shown since.
    reconfigured: bool,
    /// The device is lost and no new one has drawn yet.
    lost: bool,
    /// Tries to make a new device that failed since it was lost.
    tries: u32,
    /// When the next try is due, after one failed.
    next_try: Option<Instant>,
    /// Moves on by one for each new device.
    generation: u64,
    /// What the app was last told, until the first good frame.
    told: Option<Graphics>,
    /// What the app is to hear, oldest first, until the shell takes it.
    news: Vec<Graphics>,
}

impl Recovery {
    /// The device generation: the frame carries it, and what was built for
    /// another generation is built again.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    #[cfg(test)]
    /// Whether the device is lost and no new one has drawn yet.
    pub(crate) fn lost(&self) -> bool {
        self.lost
    }

    /// When the next try to make a device is due, while one is waited for.
    pub(crate) fn next_try(&self) -> Option<Instant> {
        self.next_try.filter(|_| self.lost)
    }

    /// Before a frame at `now`: `lost_now` says wgpu's callback reported a
    /// loss since the last frame. Draw, skip while the next try is not due,
    /// or make a new device first.
    pub(crate) fn before_frame(&mut self, lost_now: bool, now: Instant) -> Before {
        if lost_now {
            self.device_lost();
        }
        if !self.lost {
            Before::Draw
        } else if self.rebuild_due(now) {
            Before::Remake
        } else {
            Before::Skip
        }
    }

    /// A try at `now` to make a new device ended, `made` or not. Returns
    /// whether the frame can be drawn on it.
    pub(crate) fn remade(&mut self, made: bool, now: Instant) -> bool {
        self.rebuilt(made, now);
        made
    }

    /// A frame failed with `error`: what to do next. A surface lost again
    /// right after it was set up, or the third failed frame in a row, is a
    /// lost device, which the app hears of. A timeout is skipped and not
    /// counted.
    pub(crate) fn frame_failed(&mut self, error: FrameError) -> Step {
        let step = match error {
            FrameError::Outdated => Step::Reconfigure,
            FrameError::Lost if !self.reconfigured => {
                self.reconfigured = true;
                Step::Reconfigure
            }
            FrameError::Lost => Step::Rebuild,
            FrameError::Timeout => Step::Skip,
            FrameError::OutOfMemory | FrameError::Other => {
                self.failed += 1;
                if self.failed >= FAILED_FRAMES_FOR_LOSS {
                    Step::Rebuild
                } else {
                    Step::Skip
                }
            }
        };
        if step == Step::Rebuild {
            self.device_lost();
        }
        step
    }

    /// The device is lost: by wgpu's callback, or by [`Step::Rebuild`].
    /// The app hears it the first time.
    pub(crate) fn device_lost(&mut self) {
        self.lost = true;
        self.failed = 0;
        self.reconfigured = false;
        self.tell(Graphics::Restarting);
    }

    /// What the app is to hear since the last call, oldest first.
    pub(crate) fn take_news(&mut self) -> Vec<Graphics> {
        std::mem::take(&mut self.news)
    }

    /// Whether a new device should be made now, at `now`.
    pub(crate) fn rebuild_due(&self, now: Instant) -> bool {
        self.lost && self.next_try.is_none_or(|at| now >= at)
    }

    /// A try to make a new device at `now` ended, `made` or not. A new
    /// device moves the generation on; a failed try waits longer for the
    /// next, and the app hears of the first.
    pub(crate) fn rebuilt(&mut self, made: bool, now: Instant) {
        if made {
            // The new device is kept: a frame that fails before its first
            // shown frame never makes another. The note stays until that
            // frame.
            self.generation += 1;
            self.lost = false;
            self.tries = 0;
            self.next_try = None;
            return;
        }
        self.tries += 1;
        self.next_try = Some(now + retry_wait(self.tries));
        self.tell(Graphics::Failed);
    }

    /// A frame was shown. The app hears that graphics are back, when it had
    /// heard they were not.
    pub(crate) fn frame_shown(&mut self) {
        self.failed = 0;
        self.reconfigured = false;
        self.lost = false;
        self.tries = 0;
        self.next_try = None;
        if self.told.take().is_some() {
            self.news.push(Graphics::Restored);
        }
    }

    /// The note the window's title carries now, if any.
    pub(crate) fn title_note(&self) -> Option<&'static str> {
        match self.told {
            Some(Graphics::Restarting) => Some(RESTARTING_NOTE),
            Some(Graphics::Failed) => Some(FAILED_NOTE),
            Some(Graphics::Restored) | None => None,
        }
    }

    /// Tells the app `news`, if it was not told already.
    fn tell(&mut self, news: Graphics) {
        if self.told != Some(news) {
            self.told = Some(news);
            self.news.push(news);
        }
    }
}

/// The wait after the `tries`th failed try to make a device.
pub(crate) fn retry_wait(tries: u32) -> Duration {
    let index = tries.saturating_sub(1) as usize;
    RETRY_WAITS.get(index).copied().unwrap_or(RETRY_EVERY)
}

/// The window's title: the app's own `title`, with `note` after it while
/// graphics are not drawing.
pub(crate) fn titled(title: &str, note: Option<&str>) -> String {
    match note {
        Some(note) if title.is_empty() => note.to_owned(),
        Some(note) => format!("{title} {note}"),
        None => title.to_owned(),
    }
}

#[cfg(test)]
mod tests;
