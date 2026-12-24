//! The width table that fits tile text, checked against the bundled
//! interface font, and written from it.

use kudelma_style::text::{MEASURED, RUN_SLACK, text_width_in};
use kudelma_ui::paint::Typesetter;
use kudelma_ui_core::{TextStyle, Weight};

/// The size the font is measured at, large so a rounding is small.
const SIZE: f32 = 100.0;

/// The environment variable that writes the table from the font.
const UPDATE: &str = "KUDELMA_UPDATE_WIDTHS";

/// The weights the table measures, in its columns' order: values and
/// captions are drawn in Regular, port labels and badges in Medium, and a
/// light's or meter's label in Bold.
const WEIGHTS: [Weight; 3] = [Weight::Regular, Weight::Medium, Weight::Bold];

/// The width of `text` as the interface font draws it in tile text, at
/// [`SIZE`] and `weight`, with tabular figures on its digits.
fn drawn_in(typesetter: &mut Typesetter, text: &str, weight: Weight) -> f32 {
    let style = TextStyle {
        size: SIZE,
        line_height: 1.0,
        weight,
    };
    typesetter.measure(text, style, None).width
}

/// The table's source: each measured character and its advance as a share
/// of the font size, rounded up to a thousandth, sorted by character.
fn table_source(typesetter: &mut Typesetter) -> String {
    let mut chars: Vec<char> = MEASURED.chars().collect();
    chars.sort_unstable();
    let rows: String = chars
        .iter()
        .map(|&c| {
            let [regular, medium, bold] =
                WEIGHTS.map(|weight| (drawn_in(typesetter, &c.to_string(), weight) / SIZE * 1000.0).ceil() / 1000.0);
            format!("    ({c:?}, [{regular:?}, {medium:?}, {bold:?}]),\n")
        })
        .collect();
    format!(
        "//! The interface font's advance widths, as a share of the font size, for\n\
         //! the characters in [`super::MEASURED`], sorted by character. Written by\n\
         //! `KUDELMA_UPDATE_WIDTHS=1 cargo test -p kudelma-canvas the_width_table_matches_the_font`,\n\
         //! which measures the bundled font: do not edit it by hand.\n\
         \n\
         /// Each character and its advance in Regular, Medium and Bold, rounded\n\
         /// up to a thousandth.\n\
         pub(super) const WIDTHS: &[(char, [f32; 3])] = &[\n{rows}];\n"
    )
}

/// The width table in kudelma-style is what the bundled font measures, so a
/// text that fits by the table fits on screen (panel-widgets.md, Number,
/// Size). With `KUDELMA_UPDATE_WIDTHS=1` the test writes the table instead.
#[test]
fn the_width_table_matches_the_font() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../kudelma-style/src/text/widths.rs");
    let want = table_source(&mut Typesetter::new());
    if std::env::var_os(UPDATE).is_some() {
        std::fs::write(path, &want).expect("the width table is written");
    }
    let have = std::fs::read_to_string(path).expect("the width table");
    assert!(
        have == want,
        "the width table is not the font's; run `{UPDATE}=1 cargo test -p kudelma-canvas the_width_table_matches_the_font`"
    );
}

/// Whole texts, kerned as the font draws them in each weight, are never
/// wider than the table says for that weight, beyond [`RUN_SLACK`]: the sum
/// of advances is a safe width.
#[test]
fn a_text_is_never_drawn_wider_than_its_table_width() {
    let mut typesetter = Typesetter::new();
    for text in [
        "\u{2212}10.00",
        "12 dB/oct",
        "120 BPM",
        "1.0 kHz",
        "Resonance",
        "AVAVA",
        "To Ty Wa",
        "10159",
        "Input",
        "WWW",
        "illjj!!",
    ] {
        for weight in WEIGHTS {
            let table = text_width_in(text, SIZE, weight);
            let font = drawn_in(&mut typesetter, text, weight);
            assert!(
                font <= table + RUN_SLACK * SIZE,
                "{text} in {weight:?}: drawn {font}, table {table}"
            );
        }
    }
}
