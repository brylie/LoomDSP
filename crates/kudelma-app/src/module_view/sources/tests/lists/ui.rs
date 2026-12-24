//! The ui set's entries in the lists of `sources/tests.rs`.

use kudelma_core::{OutputKey, output};
use kudelma_modules::ui;
/// The ui set's part of [`super::STEADY`].
pub(super) const STEADY: &[(OutputKey, &str)] = &[
    (output!(ui::BUTTON, "gate"), "on throughout"),
    (output!(ui::KEYBOARD, "pitch"), "no key pressed, so the pitch rests"),
    (output!(ui::MACRO, "out"), "one value throughout"),
    (output!(ui::XY_PAD, "bottom_left"), "a point nobody moves"),
    (output!(ui::XY_PAD, "bottom_right"), "a point nobody moves"),
    (output!(ui::XY_PAD, "top_left"), "a point nobody moves"),
    (output!(ui::XY_PAD, "top_right"), "a point nobody moves"),
    (output!(ui::XY_PAD, "x"), "a point nobody moves"),
    (output!(ui::XY_PAD, "y"), "a point nobody moves"),
];

/// The ui set's part of [`super::QUIET`].
pub(super) const QUIET: &[(OutputKey, &str)] = &[
    (output!(ui::KEYBOARD, "gate"), "nobody presses a key"),
    (output!(ui::KEYBOARD, "pressure"), "the keys send no pressure"),
    (output!(ui::KEYBOARD, "timbre"), "the keys send no timbre"),
    (output!(ui::KEYBOARD, "velocity"), "nobody presses a key"),
];
