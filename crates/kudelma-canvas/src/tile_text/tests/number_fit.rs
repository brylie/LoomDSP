//! Tests that a number box's text fits left of its arrows.

use super::super::*;

/// The left edge of a number box's arrows, as `ControlGeometry` draws them.
fn arrows_left(rect: Rect, style: &Style) -> f32 {
    let controls = &style.canvas.controls;
    let boxed = control_box(rect, crate::NameSide::Above, style);
    boxed.x + boxed.width - controls.number_arrow_place[0] - controls.number_arrow[0] / 2.0
}

/// "−10.00" in a 4-unit number box, as Remap's In low shows at its widest,
/// takes fewer decimals, "−10.0", and ends left of the arrows, so no digit
/// runs under them (panel-widgets.md, Number, Size). In a 5-unit box it
/// stays whole.
#[test]
fn a_numbers_text_ends_left_of_its_arrows() {
    let style = kudelma_style::DARK;
    let kind = WidgetViewKind::Number {
        key_step: 0.0,
        steps: 0,
        symbol: None,
        name: crate::NameSide::Above,
    };
    for (units, shown) in [(4.0, "\u{2212}10.0"), (5.0, "\u{2212}10.00")] {
        let rect = Rect::new(Point::ORIGIN, Size::new(units * GRID, 3.0 * GRID));
        let (anchor, align, width) = value_text_place(&kind, rect, &style).unwrap();
        assert_eq!(align, Align::Left);
        let short = short_value("\u{2212}10.00", width, LABEL_SIZE);
        assert_eq!(short, shown, "{units} units");
        let end = anchor.x + text_width(&short, LABEL_SIZE);
        assert!(end <= arrows_left(rect, &style), "{units} units: {end}");
    }
}

/// A number with no unit is never cut to "…" while fewer decimals fit, and
/// a value under 1 keeps two significant figures.
#[test]
fn a_bare_number_takes_fewer_decimals_first() {
    let room = text_width("\u{2212}0.25", LABEL_SIZE);
    assert_eq!(short_value("\u{2212}0.250", room, LABEL_SIZE), "\u{2212}0.25");
    assert_eq!(short_value("12.50", text_width("12.5", LABEL_SIZE), LABEL_SIZE), "12.5");
    assert_eq!(
        short_value("0.05", 1.0, LABEL_SIZE),
        "0.05",
        "no fewer figures than two"
    );
}

/// A value under a symbol may run into its focus ring's gap, but its room
/// stays a little clear of the ring stroke's inner edge, so no letter reads
/// as cut by the ring (panel-widgets.md, Number, Size; designer, 2026-12-21).
#[test]
fn a_value_under_a_symbol_stays_clear_of_its_focus_ring() {
    const LINES: crate::scene::SymbolLines = crate::scene::SymbolLines {
        rest: &[[0.0, 0.0], [1.0, 1.0]],
        lit: &[[0.0, 0.0], [0.5, 0.5]],
    };
    let style = kudelma_style::DARK;
    let rect = Rect::new(Point::ORIGIN, Size::new(3.0 * GRID, 3.0 * GRID));
    let kind = WidgetViewKind::Number {
        key_step: 0.0,
        steps: 0,
        symbol: Some(LINES),
        name: crate::NameSide::Above,
    };
    let (anchor, align, width) = value_text_place(&kind, rect, &style).unwrap();
    assert_eq!(align, Align::Center);
    let (ring, _) = crate::controls::focus_ring(&kind, rect, &style);
    let inner = ring.expand(-style.chrome.focus.width);
    let clear = style.canvas.controls.symbol_clear;
    assert!(anchor.x - width / 2.0 >= inner.x + clear - 0.01, "{width} in {inner:?}");
    assert!(
        anchor.x + width / 2.0 <= inner.x + inner.width - clear + 0.01,
        "{width} in {inner:?}"
    );
    // The room reaches into the ring's gap: more than the stroke's own inset.
    assert!(
        width > rect.width - 2.0 * (style.canvas.controls.symbol_inset + style.canvas.controls.focus_box.gap + 1.0)
    );
}

/// A value that must be cut is cut at a word's end, never inside a word or
/// a number: words after the number go first, "4 bars…", then the words
/// before it, which leaves "100%" (designer, 2026-12-21).
#[test]
fn a_cut_falls_only_between_words() {
    let room = text_width("4 bars\u{2026}", LABEL_SIZE);
    assert_eq!(keep_words("4 bars dotted", room, LABEL_SIZE), "4 bars\u{2026}");
    let room = text_width("Dark 100%", LABEL_SIZE) - 1.0;
    assert_eq!(keep_words("Dark 100%", room, LABEL_SIZE), "100%");
    assert_eq!(keep_words("Dark 100%", room + 1.0, LABEL_SIZE), "Dark 100%");
}

/// In MIDI learn, a symbol's armed bars run down the symbol and end at least
/// a pixel above its value's digits, at every zoom, so the value a player
/// watches change stays whole (designer, 2026-12-21).
#[test]
fn a_symbols_armed_bars_end_above_its_value() {
    const LINES: crate::scene::SymbolLines = crate::scene::SymbolLines {
        rest: &[[0.0, 0.0], [1.0, 1.0]],
        lit: &[[0.0, 0.0], [0.5, 0.5]],
    };
    let style = kudelma_style::DARK;
    let rect = Rect::new(Point::ORIGIN, Size::new(3.0 * GRID, 3.0 * GRID));
    let kind = WidgetViewKind::Number {
        key_step: 0.0,
        steps: 0,
        symbol: Some(LINES),
        name: crate::NameSide::Above,
    };
    let (anchor, _, _) = value_text_place(&kind, rect, &style).unwrap();
    let digits = anchor.y - kudelma_style::text::ABOVE_MIDDLE * LABEL_SIZE;
    for px in [0.5, 1.0, 2.0] {
        let crate::controls::ArmedInFocus::Ends(bars) = crate::controls::armed_in_focus(&kind, rect, &style, px) else {
            panic!("a number's armed mark is two bars");
        };
        for bar in bars {
            assert!(
                bar.y + bar.height <= digits - px + 0.01,
                "at {px}: {bar:?} meets digits at {digits}"
            );
            // Down the symbol's whole height, not a stub.
            assert!(bar.height > 0.5 * (digits - rect.y), "at {px}: {bar:?}");
        }
    }
}

/// A dotted or a triplet note length that does not fit takes its short
/// form, "4 bars D" and "4 bars T", and keeps the word that sets it; a
/// straight length is left as it is (designer, 2026-12-21).
#[test]
fn a_note_length_keeps_its_dot_or_triplet() {
    let room = text_width("4 bars D", LABEL_SIZE);
    assert_eq!(short_value("4 bars dotted", room, LABEL_SIZE), "4 bars D");
    assert_eq!(short_value("4 bars triplet", room, LABEL_SIZE), "4 bars T");
    assert_eq!(short_value("4 bars dotted", 200.0, LABEL_SIZE), "4 bars dotted");
}

/// Values with the same unit on one line share the closed-up form when one
/// of them needs it, as on Envelope's strip; a value on another line, or
/// with another unit, keeps its own form (designer, 2026-12-21).
#[test]
fn a_row_of_like_values_shares_its_form() {
    let room = text_width("200 ms", LABEL_SIZE) - 1.0;
    let row = [
        (10.0, "0 ms", room, LABEL_SIZE),
        (10.0, "10 ms", room, LABEL_SIZE),
        (10.0, "200 ms", room, LABEL_SIZE),
        (10.0, "0.70", room, LABEL_SIZE),
        (10.0, "1.0 Hz", room, LABEL_SIZE),
        (30.0, "5 ms", room, LABEL_SIZE),
    ];
    assert_eq!(
        crate::tile_text::strip_values(&row),
        ["0ms", "10ms", "200ms", "0.70", "1.0 Hz", "5 ms"]
    );
}

/// Hz and kHz are one unit in a row: when one frequency closes up, all do,
/// as on the EQ's band strip (designer, 2026-12-21).
#[test]
fn a_row_of_frequencies_shares_its_form_across_hz_and_khz() {
    let room = text_width("120 Hz", LABEL_SIZE) - 1.0;
    let row = [
        (10.0, "40 Hz", room, LABEL_SIZE),
        (10.0, "120 Hz", room, LABEL_SIZE),
        (10.0, "1 kHz", room, LABEL_SIZE),
        (10.0, "8 kHz", room, LABEL_SIZE),
    ];
    assert_eq!(crate::tile_text::strip_values(&row), ["40Hz", "120Hz", "1kHz", "8kHz"]);
}
