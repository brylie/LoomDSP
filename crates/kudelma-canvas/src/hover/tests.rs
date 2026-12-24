use super::*;

const PORT: HoverTarget = HoverTarget::Port(PortRef {
    module: 1,
    output: false,
    index: 0,
});
const KNOB: HoverTarget = HoverTarget::Control(1, 0);

#[test]
fn shows_after_resting_for_the_delay() {
    let start = Instant::now();
    let mut timer = HoverTimer::default();
    assert!(!timer.rest(Some(PORT), start));
    assert_eq!(timer.due(), Some(start + HOVER_DELAY));
    assert!(!timer.tick(start + HOVER_DELAY - Duration::from_millis(1)));
    assert_eq!(timer.shown(), None);
    assert!(timer.tick(start + HOVER_DELAY));
    assert_eq!(timer.shown(), Some(PORT));
}

#[test]
fn a_shown_text_asks_for_no_more_frames() {
    let start = Instant::now();
    let mut timer = HoverTimer::default();
    timer.rest(Some(PORT), start);
    timer.tick(start + HOVER_DELAY);
    assert_eq!(timer.due(), None);
    // Resting on the same target, or redrawing, changes nothing.
    assert!(!timer.rest(Some(PORT), start + HOVER_DELAY * 4));
    assert!(!timer.tick(start + HOVER_DELAY * 4));
    assert_eq!(timer.shown(), Some(PORT));
}

#[test]
fn leaving_hides_at_once_and_a_new_target_waits_again() {
    let start = Instant::now();
    let mut timer = HoverTimer::default();
    timer.rest(Some(PORT), start);
    timer.tick(start + HOVER_DELAY);
    let later = start + HOVER_DELAY * 2;
    assert!(timer.rest(Some(KNOB), later), "hides the port's text");
    assert_eq!(timer.shown(), None);
    assert_eq!(timer.due(), Some(later + HOVER_DELAY));
    assert!(!timer.rest(None, later), "nothing was shown");
    assert_eq!(timer.due(), None);
}

#[test]
fn moving_within_a_target_does_not_restart_the_wait() {
    let start = Instant::now();
    let mut timer = HoverTimer::default();
    timer.rest(Some(PORT), start);
    timer.rest(Some(PORT), start + Duration::from_millis(300));
    assert!(timer.tick(start + HOVER_DELAY));
}

#[test]
fn pan_and_zoom_hide_and_wait_again() {
    let start = Instant::now();
    let mut timer = HoverTimer::default();
    timer.rest(Some(KNOB), start);
    timer.tick(start + HOVER_DELAY);
    let later = start + HOVER_DELAY * 3;
    assert!(timer.restart(later));
    assert_eq!(timer.shown(), None);
    assert_eq!(timer.due(), Some(later + HOVER_DELAY));
}

#[test]
fn hover_text_stays_inside_the_canvas_at_every_edge() {
    let bounds = Rect::new(Point::new(10.0, 20.0), Size::new(800.0, 600.0));
    let size = Size::new(kudelma_style::DARK.canvas.hover.max_width, 60.0);
    let inside = |at: Point| {
        at.x >= bounds.x
            && at.y >= bounds.y
            && at.x + size.width <= bounds.x + bounds.width
            && at.y + size.height <= bounds.y + bounds.height
    };
    let port = |x: f32, y: f32| Rect::new(Point::new(x - 4.0, y - 4.0), Size::new(8.0, 8.0));
    for anchor in [
        port(12.0, 300.0),  // left edge
        port(808.0, 300.0), // right edge
        port(400.0, 22.0),  // top edge
        port(400.0, 618.0), // bottom edge
        port(12.0, 22.0),   // corner
    ] {
        let at = place(size, anchor, bounds, &kudelma_style::DARK);
        assert!(inside(at), "{anchor:?} -> {at:?}");
    }
}

#[test]
fn a_narrow_canvas_narrows_the_text_and_the_box_fits() {
    assert_eq!(
        text_width(1_000.0, &kudelma_style::DARK),
        kudelma_style::DARK.canvas.hover.max_width - 2.0 * kudelma_style::DARK.canvas.hover.padding
    );
    let bounds = Rect::new(Point::new(0.0, 0.0), Size::new(150.0, 400.0));
    let width = text_width(bounds.width, &kudelma_style::DARK) + 2.0 * kudelma_style::DARK.canvas.hover.padding;
    assert!(
        width <= bounds.width - 2.0 * kudelma_style::DARK.canvas.hover.gap,
        "{width}"
    );
    let size = Size::new(width, 80.0);
    let anchor = Rect::new(Point::new(140.0, 200.0), Size::new(8.0, 8.0));
    let at = place(size, anchor, bounds, &kudelma_style::DARK);
    assert!(at.x >= 0.0 && at.x + size.width <= bounds.width, "{at:?}");
    // Even a canvas too small for padding leaves a positive width.
    assert!(text_width(4.0, &kudelma_style::DARK) > 0.0);
}

#[test]
fn hover_text_sits_above_and_goes_below_near_the_top() {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let size = Size::new(100.0, 40.0);
    let middle = Rect::new(Point::new(395.0, 295.0), Size::new(10.0, 10.0));
    let at = place(size, middle, bounds, &kudelma_style::DARK);
    assert_eq!(
        at,
        Point::new(350.0, 295.0 - kudelma_style::DARK.canvas.hover.gap - 40.0)
    );
    let top = Rect::new(Point::new(395.0, 10.0), Size::new(10.0, 10.0));
    assert_eq!(
        place(size, top, bounds, &kudelma_style::DARK).y,
        20.0 + kudelma_style::DARK.canvas.hover.gap
    );
}

/// Shown text for `target`, painted with its box above `anchor`, as the
/// pointer (`from_pointer`) or keyboard focus chose it.
fn painted_timer(target: HoverTarget, anchor: Rect, from_pointer: bool) -> (HoverTimer, Rect) {
    let start = Instant::now();
    let mut timer = HoverTimer::default();
    timer.rest(Some(target), start);
    timer.set_from_pointer(from_pointer);
    timer.tick(start + HOVER_DELAY);
    let text_box = Rect::new(Point::new(anchor.x - 40.0, anchor.y - 50.0), Size::new(120.0, 40.0));
    timer.painted(Painted {
        target,
        text_box,
        anchor,
    });
    (timer, text_box)
}

/// The pointer keeps text by the runtime's rule: on the box, on its
/// target, or on the strip between them; nowhere else.
#[test]
fn the_pointer_keeps_text_on_its_box_its_target_and_the_strip() {
    let anchor = Rect::new(Point::new(100.0, 100.0), Size::new(20.0, 20.0));
    let (timer, text_box) = painted_timer(KNOB, anchor, true);
    assert!(timer.keeps(text_box.center(), anchor));
    assert!(timer.keeps(anchor.center(), anchor));
    assert!(timer.keeps(Point::new(110.0, 95.0), anchor), "the strip");
    assert!(!timer.keeps(Point::new(130.0, 95.0), anchor), "beside the strip");
    assert!(!timer.keeps(Point::new(400.0, 400.0), anchor));
}

/// Text shown for keyboard focus keeps nothing, and neither does a box
/// whose target has moved since it was painted, or a hidden text.
#[test]
fn focus_text_a_moved_target_and_hidden_text_keep_nothing() {
    let anchor = Rect::new(Point::new(100.0, 100.0), Size::new(20.0, 20.0));
    let (timer, text_box) = painted_timer(KNOB, anchor, false);
    assert!(!timer.keeps(text_box.center(), anchor), "shown for the focus");

    let (mut timer, text_box) = painted_timer(KNOB, anchor, true);
    let moved = Rect::new(Point::new(300.0, 100.0), anchor.size());
    assert!(!timer.keeps(text_box.center(), moved), "the target moved");
    timer.restart(Instant::now());
    assert!(!timer.keeps(text_box.center(), anchor), "hidden for a pan");
}

/// Escape hides the text, which then waits for nothing until the target
/// changes; a new target waits and shows as usual.
#[test]
fn a_dismissed_text_stays_hidden_until_the_target_changes() {
    let start = Instant::now();
    let mut timer = HoverTimer::default();
    assert!(!timer.dismiss(), "nothing shown, nothing to dismiss");
    timer.rest(Some(KNOB), start);
    assert!(!timer.dismiss(), "only shown text is dismissed");
    timer.tick(start + HOVER_DELAY);
    assert!(timer.dismiss());
    assert_eq!(timer.shown(), None);
    assert_eq!(timer.due(), None);
    let later = start + HOVER_DELAY * 4;
    assert!(!timer.rest(Some(KNOB), later));
    assert!(!timer.tick(later));
    assert!(!timer.rest(Some(PORT), later));
    assert!(timer.tick(later + HOVER_DELAY));
    assert_eq!(timer.shown(), Some(PORT));
}

/// `place_below` puts the box under its anchor, and above it only when
/// there is no room below.
#[test]
fn place_below_goes_under_the_anchor_unless_it_runs_out_of_room() {
    let style = &kudelma_style::DARK;
    let gap = style.canvas.hover.gap;
    let bounds = Rect::new(Point::ORIGIN, Size::new(400.0, 300.0));
    let size = Size::new(80.0, 40.0);
    let anchor = Rect::new(Point::new(100.0, 100.0), Size::new(40.0, 40.0));
    let at = place_below(size, anchor, bounds, style);
    assert_eq!(at.y, 140.0 + gap, "under it");
    let low = Rect::new(Point::new(100.0, 250.0), Size::new(40.0, 40.0));
    let at = place_below(size, low, bounds, style);
    assert_eq!(at.y, 250.0 - gap - 40.0, "above it, at the bottom");
}
