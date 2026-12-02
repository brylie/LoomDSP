//! macOS's Reduce motion setting (ui-layer.md, section 2, rule 12).

use crate::Motion;
use objc2_app_kit::NSWorkspace;

/// `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion`: a
/// property read that answers at once, on the main thread, where AppKit
/// expects it and the loop runs. It cannot fail.
pub(super) fn read() -> Option<Motion> {
    let reduce = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
    Some(if reduce { Motion::Reduce } else { Motion::Allow })
}
