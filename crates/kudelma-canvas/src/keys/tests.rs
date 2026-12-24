use super::*;
use kudelma_style::DARK;

/// The widget at its own size at 100%: 14 by 5 grid units of 20 px.
fn widget() -> Rect {
    Rect::new(Point::new(0.0, 0.0), kudelma_ui_core::Size::new(280.0, 100.0))
}

/// Every key is at least a 24 px target at 100% (WCAG 2.2, SC 2.5.8):
/// black keys whole, and each white key's free part below the black keys.
#[test]
fn every_key_is_a_24_px_target() {
    for key in 0..KEYS {
        let r = key_rect(widget(), key, &DARK);
        assert!(r.width >= 24.0, "key {key}: {r:?}");
        if is_black(key) {
            assert!(r.height >= 24.0, "key {key}: {r:?}");
        } else {
            let below = r.height - DARK.canvas.controls.key_black[1];
            assert!(below >= 24.0, "key {key}: {below} px below the black keys");
        }
    }
}

/// A press finds the black key over the white ones, the white key below
/// the black ones, and a press in a gap between two white keys still finds
/// one.
#[test]
fn a_press_finds_the_key_on_top() {
    let rect = widget();
    let c_sharp = key_rect(rect, 1, &DARK);
    let centre = |r: Rect| Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
    assert_eq!(key_at(rect, centre(c_sharp), &DARK), Some(1));
    let low = Point::new(c_sharp.x + 1.0, c_sharp.y + c_sharp.height + 5.0);
    assert_eq!(key_at(rect, low, &DARK), Some(0), "C, below C sharp");
    assert_eq!(
        key_at(rect, Point::new(80.0, 80.0), &DARK),
        Some(4),
        "E, at its join with F's gap"
    );
    assert_eq!(
        key_at(rect, Point::new(80.0, 101.0), &DARK),
        None,
        "below the widget is no key"
    );
    let bar = bar_rect(rect, 0, &DARK);
    assert!(
        bar.y >= rect.y + rect.height,
        "the bar is on the tile under the keys: {bar:?}"
    );
    for key in 0..KEYS {
        assert_eq!(key_at(rect, centre(key_rect(rect, key, &DARK)), &DARK), Some(key));
    }
}

/// The black keys are C sharp, D sharp, F sharp, G sharp, and A sharp, and
/// the arrows stop at the ends.
#[test]
fn the_keys_are_in_pitch_order() {
    let black: Vec<usize> = (0..KEYS).filter(|&k| is_black(k)).collect();
    assert_eq!(black, [1, 3, 6, 8, 10]);
    assert_eq!(step(0, false), 0);
    assert_eq!(step(11, true), 11);
    assert_eq!(step(4, true), 5);
}
