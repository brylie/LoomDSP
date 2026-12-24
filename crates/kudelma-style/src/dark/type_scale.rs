//! The type scale (visual-system.md, Type scale).

use crate::TypeScale;

/// The dark theme's text sizes.
pub(crate) const TYPE_SCALE: TypeScale = TypeScale {
    family: "Inter Variable",
    small: 12.0,
    body: 14.0,
    control: 14.0,
    heading: 16.0,
    title: 20.0,
    switch: 14.0,
    line_height: 1.3,
};
