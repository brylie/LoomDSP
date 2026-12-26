//! The mallet ring of the struck bodies: wide and faint for a soft mallet,
//! small and bright for a hard one, so it reads Hardness by size and by
//! brightness, without colour (module-faces.md, The body form and The bells form).

use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point};

/// The ring's radius for `hardness`, from 0, the softest, to 1, the hardest,
/// on a face `span` high, standing `clear` px out from what it rings round:
/// none at a bell's edge, the handle and its gap on a struck place.
pub(crate) fn radius(span: f32, hardness: f32, clear: f32) -> f32 {
    clear + span * (0.06 + 0.09 * (1.0 - hardness.clamp(0.0, 1.0)))
}

/// The ring round `centre`, `radius` wide, for `hardness`.
pub(crate) fn ring(centre: Point, radius: f32, hardness: f32, style: &Style) -> Shape {
    let hard = hardness.clamp(0.0, 1.0);
    let soft = style.faces.body.mallet;
    let edge = style.surfaces.text_dim.faded(soft + (1.0 - soft) * hard);
    super::chain::dot(centre, radius, Color::TRANSPARENT, edge, style.faces.body.edge)
}
