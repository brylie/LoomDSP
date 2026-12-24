//! The system's contrast setting, read by the window shell (ui-layer.md,
//! section 2, rule 12; visual-system.md, Surfaces).
//!
//! It is read when motion is: when the window first shows and each time it
//! gains focus. Each read asks for one read-only value and changes nothing.
//!
//! - **macOS:** `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldIncreaseContrast`,
//!   on the main thread; it answers at once.
//! - **Windows:** `SystemParametersInfoW(SPI_GETHIGHCONTRAST)`, on the loop's
//!   thread; it answers at once.
//! - **Linux:** the desktop portal's `org.freedesktop.appearance`
//!   `contrast`, over D-Bus on a thread of its own, since a bus can wait.
//!
//! Unlike motion, nothing waits for the first answer: until one comes the
//! usual look shows, because the usual look is still legible, only less
//! sharply edged.

use crate::Contrast;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// The contrast setting as the shell holds it, and whether a read is out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ContrastState {
    /// What the shell reports now.
    value: Contrast,
    /// True while a read's thread has not returned, so a bus that never
    /// answers holds one thread, and no read starts after it.
    in_flight: bool,
}

impl ContrastState {
    /// The value the shell reports now.
    pub(crate) fn value(&self) -> Contrast {
        self.value
    }

    /// A read that can wait starts, if none is out. Returns whether it
    /// should.
    pub(crate) fn begin(&mut self) -> bool {
        !std::mem::replace(&mut self.in_flight, true)
    }

    /// A read returned: its answer, or `None` for a failure, which keeps
    /// the last value. Returns the new value if it changed.
    pub(crate) fn answered(&mut self, answer: Option<Contrast>) -> Option<Contrast> {
        self.in_flight = false;
        let contrast = answer?;
        (self.value != contrast).then(|| {
            self.value = contrast;
            contrast
        })
    }
}

/// How this platform reads the setting.
#[expect(dead_code, reason = "each platform builds the one variant it reads with")]
pub(crate) enum Platform {
    /// The read answers at once, on the loop's thread.
    Now(fn() -> Option<Contrast>),
    /// The read can wait, so it runs on a thread of its own.
    Waits(fn() -> Option<Contrast>),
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
