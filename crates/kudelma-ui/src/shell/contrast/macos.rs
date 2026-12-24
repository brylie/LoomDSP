//! macOS's Increase contrast setting (ui-layer.md, section 2, rule 12).

use crate::Contrast;
use objc2_app_kit::NSWorkspace;

/// `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldIncreaseContrast`:
/// a property read that answers at once, on the main thread, where AppKit
/// expects it and the loop runs. It cannot fail.
pub(super) fn read() -> Option<Contrast> {
    let more = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
    Some(if more { Contrast::More } else { Contrast::Standard })
}
