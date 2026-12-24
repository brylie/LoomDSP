//! The eight swatch colours (visual-system.md, What stays of the family
//! colours).

use super::hex;
use crate::{SwatchBase, Swatches};

/// The dark theme's swatches.
pub(crate) const SWATCHES: Swatches = Swatches {
    base: SwatchBase {
        red: hex(0x62222C),
        slate: hex(0x324553),
        blue: hex(0x38589F),
        violet: hex(0x463172),
        brown: hex(0x624222),
        olive: hex(0x716A28),
        green: hex(0x2A7947),
        grey: hex(0x606676),
    },
    tint_mix: 0.5,
};
