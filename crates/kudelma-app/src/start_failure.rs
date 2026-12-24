//! What a player sees when the app cannot start, or stops on a fault.
//!
//! The words always go to standard error. A release build on Windows has
//! no console, so after a double-click nobody would see them: there, and
//! only when standard error leads nowhere, a message box says them too. A
//! script or a CI run gives the app a standard error, so no box waits for
//! a click there. Spec: `docs/design/releases.md`, First launch.

use std::fmt::Display;

/// The heading of the box for an app that did not start.
#[cfg(any(windows, test))]
const NOT_STARTED: &str = "Kudelma could not start";

/// The heading of the box for an app that hit a fault while it ran.
#[cfg(any(windows, test))]
const STOPPED: &str = "Kudelma stopped because of a fault";

/// Says that the app could not start, and why.
pub fn report(error: &dyn Display) {
    eprintln!("kudelma-app: {error}");
    #[cfg(windows)]
    show(NOT_STARTED, &error.to_string());
}

/// Makes a panic on the main thread say so in a box too, after the usual
/// words on standard error. Other threads are left out: the app recovers
/// from some of their panics (`kudelma_host_desktop::audio_file`), and a
/// box would hold the thread until a click.
pub fn report_panics() {
    #[cfg(windows)]
    {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            usual(panic);
            if std::thread::current().name() == Some("main") {
                show(STOPPED, &panic.to_string());
            }
        }));
    }
}

/// The words in the box: the reason, and where to report it.
#[cfg(any(windows, test))]
fn body(reason: &str) -> String {
    format!(
        "{reason}\n\nPlease tell us at {}\nCtrl+C copies this message.",
        concat!(env!("CARGO_PKG_REPOSITORY"), "/issues")
    )
}

/// Text as Windows takes it: UTF-16, with a zero at the end. A zero inside
/// the text would cut it short, so it is left out.
#[cfg(any(windows, test))]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|&unit| unit != 0).chain([0]).collect()
}

/// Shows a message box and waits for a click, when standard error leads
/// nowhere.
#[cfg(windows)]
fn show(heading: &str, reason: &str) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    if !std::io::stderr().as_raw_handle().is_null() {
        return;
    }
    let (heading, body) = (wide(heading), wide(&body(reason)));
    // SAFETY: both texts end with a zero and outlive the call, and a null
    // owner is allowed.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            heading.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

#[cfg(test)]
mod tests;
