//! Windows' high contrast setting (ui-layer.md, section 2, rule 12).

use crate::Contrast;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};

/// `SystemParametersInfoW(SPI_GETHIGHCONTRAST)`, which fills a
/// `HIGHCONTRASTW` at once: its `HCF_HIGHCONTRASTON` flag is `More`. `None`
/// when the call fails.
pub(super) fn read() -> Option<Contrast> {
    let size = u32::try_from(core::mem::size_of::<HIGHCONTRASTW>()).ok()?;
    let mut high = HIGHCONTRASTW {
        cbSize: size,
        dwFlags: 0,
        lpszDefaultScheme: core::ptr::null_mut(),
    };
    // SAFETY: `SPI_GETHIGHCONTRAST` writes one `HIGHCONTRASTW` through the
    // pointer, which points at `high`, a live `HIGHCONTRASTW` on this stack
    // frame for the whole call, with `cbSize` its size, as the call asks.
    // `uiParam` is that size too, and no update flag is set, so the call
    // only reads the setting. The scheme's name it may point to is never
    // read.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            size,
            (&raw mut high).cast::<core::ffi::c_void>(),
            0,
        )
    };
    (ok != 0).then_some(if high.dwFlags & HCF_HIGHCONTRASTON != 0 {
        Contrast::More
    } else {
        Contrast::Standard
    })
}
