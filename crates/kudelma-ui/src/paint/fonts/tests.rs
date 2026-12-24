//! Tests for the bundled fonts (ADR-0098). They pin exact widths, so they
//! pass on macOS and on Linux CI only while text measures the same on both.

use super::*;
use crate::paint::{TextStyle, Typesetter, Weight};
use fontique::CollectionOptions;
use parley::PositionedLayoutItem;

/// A plain style at `size`, in `weight`.
fn style(size: f32, weight: Weight) -> TextStyle {
    TextStyle {
        size,
        line_height: 1.3,
        weight,
    }
}

/// Whether `font` is the bundled Inter file.
fn is_inter(font: &parley::FontData) -> bool {
    let bytes: &[u8] = font.data.as_ref();
    std::ptr::eq(bytes.as_ptr(), INTER.as_ptr())
}

/// For each glyph run of `text` set in `style`: whether it is set in
/// Inter, and its glyph ids.
fn runs(text: &str, style: TextStyle) -> Vec<(bool, Vec<u32>)> {
    let mut typesetter = Typesetter::new();
    let layout = typesetter.layout(text, style, None);
    let mut runs = Vec::new();
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(run) = item {
                let ids = run.glyphs().map(|glyph| glyph.id).collect();
                runs.push((is_inter(run.run().font()), ids));
            }
        }
    }
    runs
}

/// The file registers under the family name the style's token gives, and
/// that family comes first in `system-ui`, ahead of the system's own.
#[test]
fn the_bundled_family_comes_first_in_system_ui() {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    register(&mut collection);
    let family = collection.family_id(INTERFACE_FAMILY).expect("the bundled family");
    assert_eq!(
        collection.generic_families(GenericFamily::SystemUi).next(),
        Some(family)
    );
}

/// Latin with its accents, Vietnamese, Greek, Cyrillic, and every symbol
/// the UI sets in text are all drawn from Inter, never a system font. A
/// letter Inter lacks would show here, since a system font would set it
/// and its width would differ by platform.
#[test]
fn the_scripts_and_symbols_the_ui_sets_come_from_inter() {
    let texts = [
        "Cutoff Resonance Envelope 0123456789",
        "Ĉàçé ñøß Łódź Ærøskøbing",
        "Tiếng Việt",
        "Ελληνικά Δέλτα",
        "Кириллица Ёж",
        // The symbols in the app's own strings, and the key names.
        "…·−×›½¢∞→°±√⅓•–Δ¼✓●○↓↑µ¹²³⌘⇧⌥⌃",
    ];
    for text in texts {
        for weight in [Weight::Regular, Weight::Medium, Weight::Bold] {
            for (inter, ids) in runs(text, style(14.0, weight)) {
                assert!(inter, "{text:?} at {weight:?}: a run is set in a system font");
                assert!(!ids.contains(&0), "{text:?} at {weight:?}: a glyph is missing");
            }
        }
    }
}

/// A script Inter does not cover falls back to the system's fonts, as
/// before: a run of Japanese is not set in Inter, unless the machine has no
/// font for it at all and draws only empty glyphs.
#[test]
fn a_script_inter_lacks_falls_back_to_the_system() {
    for (inter, ids) in runs("日本語", style(14.0, Weight::Regular)) {
        assert!(!inter || ids.iter().all(|&id| id == 0), "{ids:?}");
    }
}

/// Exact widths, in logical pixels, for each text size and weight the UI
/// uses. They hold on every platform, since Inter is compiled in: a change
/// here is a change of face or of how text is set, a decided change
/// (ui-layer.md, section 8, rule 6).
#[test]
fn widths_are_the_same_on_every_platform() {
    let mut typesetter = Typesetter::new();
    let cases = [
        ("Cutoff", 12.0, Weight::Regular, WIDTHS[0]),
        ("Cutoff", 14.0, Weight::Regular, WIDTHS[1]),
        ("Cutoff", 14.0, Weight::Medium, WIDTHS[2]),
        ("Cutoff", 14.0, Weight::Bold, WIDTHS[3]),
        ("Add module", 16.0, Weight::Medium, WIDTHS[4]),
        ("Ελληνικά", 14.0, Weight::Regular, WIDTHS[5]),
        ("Кириллица", 14.0, Weight::Regular, WIDTHS[6]),
        ("440.0 Hz", 20.0, Weight::Bold, WIDTHS[7]),
    ];
    let measured: Vec<f32> = cases
        .iter()
        .map(|&(text, size, weight, _)| typesetter.measure(text, style(size, weight), None).width)
        .collect();
    for ((text, size, weight, want), got) in cases.iter().zip(&measured) {
        assert!(
            (got - want).abs() < 1.0 / 64.0,
            "{text:?} at {size} px {weight:?}: {got}, pinned {want}; all measured: {measured:?}"
        );
    }
}

/// The pinned widths of [`widths_are_the_same_on_every_platform`], in its
/// order.
const WIDTHS: [f32; 8] = [
    35.279297,
    41.15918,
    41.835938,
    43.20996,
    92.08594,
    63.382813,
    75.140625,
    89.53125,
];

/// The one file gives three weights from its weight axis: each is wider
/// than the one below it.
#[test]
fn the_weight_axis_gives_each_weight() {
    let mut typesetter = Typesetter::new();
    let widths = [Weight::Regular, Weight::Medium, Weight::Bold]
        .map(|weight| typesetter.measure("Resonance", style(14.0, weight), None).width);
    assert!(widths[0] < widths[1] && widths[1] < widths[2], "{widths:?}");
}

/// Every digit is one width in all text, with no style asking for it, so
/// a number that changes keeps its width wherever it shows: a step row's
/// bits, a value being dragged, Transport's beat, the status bar's counts
/// (ui-layer.md, section 8, rule 6; module-faces.md, rule 8).
#[test]
fn a_changing_number_keeps_its_width() {
    let mut typesetter = Typesetter::new();
    for weight in [Weight::Regular, Weight::Medium, Weight::Bold] {
        let pairs = [
            ("1000 0000", "1001 1111"),
            ("beat 1 of 4", "beat 3 of 4"),
            ("111.1 Hz", "888.8 Hz"),
        ];
        for (a, b) in pairs {
            let a_width = typesetter.measure(a, style(14.0, weight), None).width;
            let b_width = typesetter.measure(b, style(14.0, weight), None).width;
            assert!(
                (a_width - b_width).abs() < 1.0 / 64.0,
                "{a:?} {a_width} and {b:?} {b_width} at {weight:?}"
            );
        }
    }
}

/// Tabular figures are set on the digits only: Inter's `tnum` also widens
/// the hyphen, so a hyphen in a word adds its own narrow width, not a
/// digit's ("Pre-delay", "Make-up"), while digits still line up in a value
/// box (ui-layer.md, section 8, rule 6).
#[test]
fn a_hyphen_in_a_word_keeps_its_own_width() {
    let mut typesetter = Typesetter::new();
    let mut width = |text: &str| typesetter.measure(text, style(14.0, Weight::Regular), None).width;
    let bare = width("ab");
    let hyphen = width("a-b") - bare;
    let digit = width("a0b") - bare;
    assert!(hyphen > 0.0 && hyphen < 0.8 * digit, "hyphen {hyphen}, digit {digit}");
    let space = width("a b") - bare;
    assert!(space < 0.8 * digit, "space {space}, digit {digit}");
    // A value box's digits stay one width, and the minus is the plus's.
    let values = ["+0.42", "\u{2212}0.42", "+1.11", "\u{2212}8.88"].map(&mut width);
    for value in values {
        assert!((value - values[0]).abs() < 1.0 / 64.0, "{values:?}");
    }
}

/// A text field's text is painted with proportional digits, as its editor
/// sets them, so its letters stay on the caret (ui-layer.md, section 8,
/// rules 6 and 9): a span that asks for them sets "1" narrower than "8".
#[test]
fn a_proportional_span_sets_its_own_digit_widths() {
    let mut typesetter = Typesetter::new();
    let span = [crate::paint::Span {
        len: 3,
        proportional: true,
        ..Default::default()
    }];
    let mut width = |text: &str, spans: &[crate::paint::Span]| {
        crate::paint::TextMeasure::measure_spans(&mut typesetter, text, spans, style(14.0, Weight::Regular), None).width
    };
    assert!(width("111", &span) + 1.0 < width("888", &span));
    assert!((width("111", &[]) - width("888", &[])).abs() < 1.0 / 64.0);
}
