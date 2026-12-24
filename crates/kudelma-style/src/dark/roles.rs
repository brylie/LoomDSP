//! The role table's colours (visual-system.md, Signal colours and shapes).

use super::hex;
use crate::Roles;

/// The dark theme's role colours.
pub(crate) const ROLES: Roles = Roles {
    audio: hex(0x35E6F5),
    modulation: hex(0x8399FF),
    pitch: hex(0xEC854D),
    gate: hex(0xF6DE5F),
    phase: hex(0x9154F2),
    value: hex(0xF5A623),
    assignment: hex(0xE86AC8),
    focus: hex(0x6CB4F0),
    selection: hex(0xF4F6F8),
    warning: hex(0xE04F4F),
    light_on: hex(0x7CE08A),
    light_off: hex(0x777D88),
    phase_text: hex(0xC3A6EA),
    modulation_text: hex(0xB4C0FF),
    warning_text: hex(0xF09090),
};
