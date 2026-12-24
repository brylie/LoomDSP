//! The dark theme, today's: one file per group, each assembled into
//! [`DARK`](crate::DARK). Every value is recorded in the visual system
//! with what it is measured against.

mod buttons;
mod canvas;
mod chrome;
mod faces;
mod icons;
mod picture;
mod roles;
mod surfaces;
mod swatches;
mod type_scale;

pub(crate) use buttons::BUTTONS;
pub(crate) use canvas::CANVAS;
pub(crate) use chrome::CHROME;
pub(crate) use faces::FACES;
pub(crate) use icons::ICONS;
pub(crate) use picture::PICTURE;
pub(crate) use roles::ROLES;
pub(crate) use surfaces::SURFACES;
pub(crate) use swatches::SWATCHES;
pub(crate) use type_scale::TYPE_SCALE;

use kudelma_ui_core::Color;

/// `#RRGGBB` as a solid colour.
const fn hex(rgb: u32) -> Color {
    Color::rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// `#RRGGBB` at an opacity from 0 to 1.
const fn hexa(rgb: u32, alpha: f32) -> Color {
    Color::rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha)
}
