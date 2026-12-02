//! Windows' animation effects setting (ui-layer.md, section 2, rule 12).

use crate::Motion;
use windows_sys::Win32::Foundation::BOOL;
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};

/// `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`, which fills a
/// `BOOL` at once: `FALSE`, animations off, is `Reduce`. `None` when the
/// call fails.
pub(super) fn read() -> Option<Motion> {
    let mut animate: BOOL = 0;
    // SAFETY: `SPI_GETCLIENTAREAANIMATION` writes one `BOOL` through the
    // pointer, which points at `animate`, a live `BOOL` on this stack frame
    // for the whole call. `uiParam` must be 0 and no update flag is set, so
    // the call only reads the setting.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut animate).cast::<core::ffi::c_void>(),
            0,
        )
    };
    (ok != 0).then_some(if animate == 0 { Motion::Reduce } else { Motion::Allow })
}
