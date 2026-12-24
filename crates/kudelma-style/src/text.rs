//! How wide a text is, from a table of the interface font's widths, and a
//! label cut to fit. It loads no font and draws nothing, so the canvas and
//! the patch picture cut a name alike.

mod widths;

use kudelma_ui_core::Weight;

/// How far a line's letters, capitals and digits included, reach above the
/// middle of the line, as a share of the text size. Measured from drawn
/// text, rounded outward.
pub const ABOVE_MIDDLE: f32 = 0.33;

/// How far digits and capitals reach below the middle of the line, as a
/// share of the text size. Measured from drawn text, rounded outward.
pub const DIGITS_BELOW_MIDDLE: f32 = 0.42;

/// A label cut to fit `width` world units at `size`, with "…" when it is
/// too long, measured in Regular, the weight of values and captions. See
/// [`fit_label_in`].
pub fn fit_label(label: &str, width: f32, size: f32) -> std::borrow::Cow<'_, str> {
    fit_label_in(label, width, size, Weight::Regular)
}

/// A label cut to fit `width` world units at `size` in `weight`, with "…"
/// when it is too long. Used for port labels (in Medium) and panel
/// captions.
///
/// Widths come per character from a table measured from the bundled
/// interface font in each weight, so drawing never waits on text layout,
/// and a text that fits by the table fits on screen.
pub fn fit_label_in(label: &str, width: f32, size: f32, weight: Weight) -> std::borrow::Cow<'_, str> {
    if text_width_in(label, size, weight) <= width {
        return std::borrow::Cow::Borrowed(label);
    }
    let room = width / size - glyph_width('…', weight);
    let mut used = 0.0;
    let kept: String = label
        .chars()
        .take_while(|&c| {
            used += glyph_width(c, weight);
            used <= room
        })
        .collect();
    std::borrow::Cow::Owned(format!("{kept}…"))
}

/// The width of `text` at font size `size` in Regular, the weight of
/// values and captions. See [`text_width_in`].
pub fn text_width(text: &str, size: f32) -> f32 {
    text_width_in(text, size, Weight::Regular)
}

/// The width of `text` at font size `size` in `weight`, in the same units
/// as `size`: the sum of its characters' advances in the interface font,
/// with no kerning. Kerning mostly brings letters closer. A few pairs, such
/// as "WW", are set a little wider than their advances alone, by up to
/// [`RUN_SLACK`] in a short run; port labels have `canvas.label_overrun`
/// for that.
pub fn text_width_in(text: &str, size: f32, weight: Weight) -> f32 {
    text.chars().map(|c| glyph_width(c, weight)).sum::<f32>() * size
}

/// How much wider than the table, as a share of the font size, the font
/// may set a short run of letters, where a pair such as "WW" or "rt" is
/// set a little apart: "WWW" draws 0.047 wider than its three advances.
pub const RUN_SLACK: f32 = 0.05;

/// A character's advance in `weight` as a share of the font size, from the
/// table measured from the interface font (`widths.rs`). A character the
/// font does not have is drawn from another font, so it counts as wide as
/// the font size, which a fallback glyph seldom passes.
fn glyph_width(c: char, weight: Weight) -> f32 {
    let column = match weight {
        Weight::Regular => 0,
        Weight::Medium => 1,
        Weight::Bold => 2,
    };
    widths::WIDTHS
        .binary_search_by_key(&c, |&(c, _)| c)
        .map_or(1.0, |found| widths::WIDTHS[found].1[column])
}

/// The characters the width table holds: printable ASCII and Latin-1, and
/// the signs the interface uses, each one the interface font has. The test
/// that writes the table measures these.
pub const MEASURED: &str = concat!(
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~",
    "¡¢£¤¥¦§¨©ª«¬®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ",
    "–—‘’“”•…′″‹›€⅓→←↑↓−√∞✓●○",
);

#[cfg(test)]
mod tests;
