//! The system's motion setting, read by the window shell (ui-layer.md,
//! section 2, rule 12; preferences.md, Reduced motion).
//!
//! The shell reads it when the window first shows and each time the window
//! gains focus, and at no other time: a player changes it in the system's
//! settings, then comes back to the app. Each read asks for one read-only
//! value and changes nothing, subscribes to nothing, and logs nothing.
//!
//! - **macOS:** `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion`,
//!   on the main thread, where the loop runs; it answers at once.
//! - **Windows:** `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`, on the
//!   loop's thread; it answers at once.
//! - **Linux:** the desktop portal's `org.freedesktop.appearance`
//!   `reduced-motion`, over D-Bus on a thread of its own, since a bus can
//!   wait. Its answer reaches the loop as a wake-up.
//!
//! [`MotionState`] is the one rule for every read, platform free, so a test
//! drives it with a fake bus: the first read of a read that can wait
//! reports `Reading` for at most 500 ms, then `Unknown`; an answer is
//! applied whenever it arrives; a later read that fails keeps the last
//! value; and at most one read is in flight.

use crate::Motion;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// How long the first read of a read that can wait reports `Reading`
/// before it gives up to `Unknown`.
pub(crate) const FIRST_READ: Duration = Duration::from_millis(500);

/// The motion setting as the shell holds it, and the one read in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MotionState {
    /// What the shell reports now.
    value: Motion,
    /// Until when the first read reports `Reading`, while it is on its way.
    first_until: Option<Instant>,
    /// True while a read's thread has not returned. Its slot frees only
    /// then, so a bus that never answers costs one waiting thread, and no
    /// read starts after it.
    in_flight: bool,
}

impl Default for MotionState {
    fn default() -> Self {
        Self {
            value: Motion::Unknown,
            first_until: None,
            in_flight: false,
        }
    }
}

impl MotionState {
    /// The value the shell reports now.
    pub(crate) fn value(&self) -> Motion {
        self.value
    }

    /// A read that answers at once (macOS, Windows): its answer, or `None`
    /// when it failed. The first read's failure is `Unknown`; a later one
    /// keeps the last value. Returns the new value if it changed.
    pub(crate) fn read_now(&mut self, answer: Option<Motion>, first: bool) -> Option<Motion> {
        match (answer, first) {
            (Some(motion), _) => self.set(motion),
            (None, true) => self.set(Motion::Unknown),
            (None, false) => None,
        }
    }

    /// A read that can wait starts, if none is in flight. The first one
    /// reports `Reading` until `now` plus [`FIRST_READ`]. Returns whether a
    /// read should start, and the new value if it changed.
    pub(crate) fn begin(&mut self, now: Instant, first: bool) -> (bool, Option<Motion>) {
        if self.in_flight {
            return (false, None);
        }
        self.in_flight = true;
        if first {
            self.first_until = Some(now + FIRST_READ);
            return (true, self.set(Motion::Reading));
        }
        (true, None)
    }

    /// A read that could wait returned: its answer, or `None` for a
    /// failure. An answer is applied whenever it arrives; a failure of the
    /// first read, before its time is up, is `Unknown`; any other failure
    /// keeps the last value. Returns the new value if it changed.
    pub(crate) fn answered(&mut self, answer: Option<Motion>) -> Option<Motion> {
        self.in_flight = false;
        let first = self.first_until.take().is_some();
        match answer {
            Some(motion) => self.set(motion),
            None if first => self.set(Motion::Unknown),
            None => None,
        }
    }

    /// The time passed: once the first read's time is up with no answer,
    /// `Unknown`. Its thread keeps its slot until it returns.
    pub(crate) fn tick(&mut self, now: Instant) -> Option<Motion> {
        if self.first_until.is_some_and(|until| now >= until) {
            self.first_until = None;
            return self.set(Motion::Unknown);
        }
        None
    }

    /// When the first read's time is up, while it is on its way.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.first_until
    }

    /// Sets the value; the new value if it changed.
    fn set(&mut self, motion: Motion) -> Option<Motion> {
        (self.value != motion).then(|| {
            self.value = motion;
            motion
        })
    }
}

/// How this platform reads the setting.
#[expect(dead_code, reason = "each platform builds the one variant it reads with")]
pub(crate) enum Platform {
    /// The read answers at once, on the loop's thread.
    Now(fn() -> Option<Motion>),
    /// The read can wait, so it runs on a thread of its own.
    Waits(fn() -> Option<Motion>),
    /// This platform gives no setting the shell can read.
    None,
}

/// How the setting is read on the platform this was built for.
pub(crate) fn platform() -> Platform {
    #[cfg(target_os = "macos")]
    return Platform::Now(macos::read);
    #[cfg(target_os = "windows")]
    return Platform::Now(windows::read);
    #[cfg(target_os = "linux")]
    return Platform::Waits(linux::read);
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    return Platform::None;
}

#[cfg(test)]
mod tests;
