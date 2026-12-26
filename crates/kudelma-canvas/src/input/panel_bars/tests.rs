//! Tests for the scrollbars of a panel shown alone, and for the arrow keys
//! that scroll it.

use super::super::panel_host::tests::{Pane, ROOMY, VIEW};
use super::*;
use kudelma_style::DARK;
use kudelma_ui_core::{Modifiers, PointerButton};

/// The bar of `axis` on `pane` now.
fn bar(pane: &Pane, axis: Axis) -> Option<Bar> {
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_zoom(pane.zoom);
    model.bar(pane.state.camera, pane.view, axis)
}

/// How far `pane` is scrolled, in logical pixels.
fn offset(pane: &Pane) -> (f32, f32) {
    let area = pane.room();
    let at = pane.state.camera;
    ((at.origin.x - area.x) * at.zoom, (at.origin.y - area.y) * at.zoom)
}

/// Presses the left button at `at`.
fn press(pane: &mut Pane, at: Point) -> Reaction {
    pane.send(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), Some(at))
}

/// Lets the left button go at `at`.
fn release(pane: &mut Pane, at: Point) {
    let up = Event::Pointer(PointerEvent::Released(PointerButton::Left));
    pane.send(&up, Some(at));
}

/// A thumb shows in each direction the panel is larger in, as long as the
/// part that shows is of the panel, in the gutter, and never shorter than its
/// least. The gutters stay when nothing scrolls.
#[test]
fn a_thumb_shows_where_the_panel_is_larger() {
    let mut pane = Pane::new(VIEW, 1.0);
    let area = pane.room();
    let style = DARK.chrome.scroll;
    let gutter = DARK.scroll_gutter();
    for axis in Axis::BOTH {
        let bar = bar(&pane, axis).expect("larger both ways");
        let (_, long) = axis.span(bar.thumb);
        let (_, room) = axis.span(bar.gutter);
        let (_, whole) = axis.span(area);
        let share = (room - 2.0 * style.inset) * room / whole;
        assert_eq!(long, share.max(style.min_thumb), "{axis:?}");
        assert!(bar.gutter.contains(bar.thumb.center()));
        let across = match axis {
            Axis::Across => bar.gutter.height,
            Axis::Down => bar.gutter.width,
        };
        assert_eq!(across, gutter, "{axis:?}");
    }
    // Wide enough and not tall enough: one bar, and the same gutters.
    pane.view.width = 2000.0;
    pane.send(&Event::Redraw, None);
    assert!(bar(&pane, Axis::Across).is_none());
    assert!(bar(&pane, Axis::Down).is_some());
    let roomy = Pane::new(ROOMY, 1.0);
    for axis in Axis::BOTH {
        assert!(bar(&roomy, axis).is_none(), "{axis:?}");
    }
    let model = CanvasModel::new(&roomy.scene, &roomy.selection);
    assert_eq!(model.panel_view(ROOMY).width, ROOMY.width - gutter);
    assert_eq!(model.panel_view(ROOMY).height, ROOMY.height - gutter);
}

/// A panel exactly as large as the part it shows in has no bar, at any zoom.
#[test]
fn a_panel_that_fits_exactly_has_no_bar() {
    for zoom in [1.0, 1.1, 1.3, 1.7] {
        let mut pane = Pane::new(ROOMY, zoom);
        let area = pane.room();
        let gutter = DARK.scroll_gutter();
        pane.view.width = area.width * zoom + gutter;
        pane.view.height = area.height * zoom + gutter;
        pane.send(&Event::Redraw, None);
        for axis in Axis::BOTH {
            assert!(bar(&pane, axis).is_none(), "{axis:?} at {zoom}");
        }
    }
}

/// Dragging a thumb scrolls in proportion, to both ends and no farther, and
/// takes nothing else: no control turns, and the focus stays.
#[test]
fn dragging_a_thumb_scrolls_in_proportion() {
    for axis in Axis::BOTH {
        let mut pane = Pane::new(VIEW, 1.0);
        pane.key(Key::Tab, Modifiers::NONE);
        let focus = pane.state.focus.control();
        assert!(focus.is_some());
        // From the start: the keys scrolled a little, to show the whole knob.
        pane.scroll(ScrollDelta::Pixels { x: 9999.0, y: 9999.0 });
        assert_eq!(offset(&pane), (0.0, 0.0));
        let first = bar(&pane, axis).expect("a bar");
        let from = first.thumb.center();
        assert!(press(&mut pane, from).taken);
        let to = |by: f32| match axis {
            Axis::Across => Point::new(from.x + by, from.y),
            Axis::Down => Point::new(from.x, from.y + by),
        };
        let drag = |pane: &mut Pane, by: f32| {
            let out = pane.send(&Event::Pointer(PointerEvent::Moved), Some(to(by)));
            assert!(
                out.events.iter().all(|event| matches!(event, CanvasEvent::Camera(_))),
                "{:?}",
                out.events
            );
            match axis {
                Axis::Across => offset(pane).0,
                Axis::Down => offset(pane).1,
            }
        };
        let half = drag(&mut pane, first.travel / 2.0);
        assert!((half - first.most / 2.0).abs() < 0.01, "{axis:?}: {half}");
        let end = drag(&mut pane, 9999.0);
        assert!((end - first.most).abs() < 0.01, "{axis:?}: {end}");
        assert_eq!(drag(&mut pane, -9999.0), 0.0);
        release(&mut pane, from);
        assert!(matches!(pane.state.interaction, Interaction::Idle));
        pane.send(&Event::Pointer(PointerEvent::Moved), Some(to(30.0)));
        assert_eq!(offset(&pane), (0.0, 0.0), "let go");
        assert_eq!(pane.state.focus.control(), focus);
    }
}

/// A press beside the thumb moves one page toward it, and a press with
/// another button, or where nothing scrolls, does nothing.
#[test]
fn a_press_beside_the_thumb_moves_a_page() {
    let mut pane = Pane::new(VIEW, 1.0);
    let down = bar(&pane, Axis::Down).expect("a bar");
    let below = Point::new(down.thumb.center().x, down.gutter.y + down.gutter.height - 1.0);
    let out = pane.send(
        &Event::Pointer(PointerEvent::Pressed(PointerButton::Right)),
        Some(below),
    );
    assert!(out.taken && out.events.is_empty());
    assert_eq!(offset(&pane), (0.0, 0.0));
    press(&mut pane, below);
    release(&mut pane, below);
    assert_eq!(offset(&pane), (0.0, down.page.min(down.most)));
    let above = Point::new(below.x, down.gutter.y + 1.0);
    press(&mut pane, above);
    assert_eq!(offset(&pane), (0.0, 0.0));
    // The corner the two meet in is in neither.
    let corner = Point::new(VIEW.x + VIEW.width - 1.0, VIEW.y + VIEW.height - 1.0);
    press(&mut pane, corner);
    assert_eq!(offset(&pane), (0.0, 0.0));
}

/// The wheel scrolls over a bar as it does over the panel.
#[test]
fn the_wheel_scrolls_over_a_bar() {
    let mut pane = Pane::new(VIEW, 1.0);
    let at = bar(&pane, Axis::Down).expect("a bar").thumb.center();
    let wheel = Event::Pointer(PointerEvent::Scrolled(ScrollDelta::Pixels { x: 0.0, y: -10.0 }));
    assert!(pane.send(&wheel, Some(at)).taken);
    assert_eq!(offset(&pane), (0.0, 10.0));
}

/// An arrow key on a panel with no control focused scrolls it, ten times as
/// far with Shift, and stops at its edges. It is left for the window when the
/// panel does not scroll that way, and with a control focused it turns it.
#[test]
fn arrow_keys_scroll_a_bare_panel() {
    let mut pane = Pane::new(VIEW, 1.0);
    let most = Axis::BOTH.map(|axis| bar(&pane, axis).expect("a bar").most);
    assert!(pane.key(Key::Down, Modifiers::NONE).taken);
    assert_eq!(offset(&pane), (0.0, ARROW_STEP));
    assert!(pane.key(Key::Right, Modifiers::NONE).taken);
    assert_eq!(offset(&pane), (ARROW_STEP, ARROW_STEP));
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    pane.key(Key::Right, shift);
    assert_eq!(offset(&pane).0, (ARROW_STEP + ARROW_STEP * ARROW_LEAP).min(most[0]));
    for key in [Key::Left, Key::Left, Key::Left, Key::Up, Key::Up] {
        pane.key(key, shift);
    }
    assert_eq!(offset(&pane), (0.0, 0.0));
    assert!(
        pane.key(Key::Up, Modifiers::NONE).taken,
        "at its edge it still has the key"
    );
    pane.key(Key::Tab, Modifiers::NONE);
    let before = offset(&pane);
    let out = pane.key(Key::Up, Modifiers::NONE);
    assert!(
        out.events
            .iter()
            .any(|event| matches!(event, CanvasEvent::SetControl { .. })),
        "{:?}",
        out.events
    );
    assert_eq!(offset(&pane), before);
    let mut roomy = Pane::new(ROOMY, 1.0);
    for key in [Key::Up, Key::Down, Key::Left, Key::Right] {
        assert!(!roomy.key(key, Modifiers::NONE).taken, "{key:?}");
    }
}

/// The index of the select that [`with_select`] adds.
const SELECT: usize = 4;

/// A pane whose panel also holds a select of two choices, low on the panel.
fn with_select() -> Pane {
    let mut pane = Pane::new(ROOMY, 1.0);
    let mut tile = pane.scene.modules()[0].clone();
    let mut select = tile.panel.widgets[0].clone();
    select.kind = WidgetViewKind::Select {
        icons: Vec::new(),
        held: &[],
        name: crate::NameSide::Above,
        app: None,
        options: vec!["One".into(), "Two".into()],
    };
    select.y = 6;
    tile.panel.widgets.push(select);
    pane.scene = Scene::panel(tile);
    pane.send(&Event::Redraw, None);
    pane
}

/// The list open on `pane`, as its events find it, in the window.
fn list(pane: &Pane) -> Option<Rect> {
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_zoom(pane.zoom);
    let rect = model.select_popup_bounds(&pane.state, model.panel_view(pane.view))?;
    Some(Rect::new(
        Point::new(pane.view.x + rect.x, pane.view.y + rect.y),
        rect.size(),
    ))
}

/// An open list is drawn where it is clicked, also when it has no room
/// below beside the gutter and would have had it under the gutter: a click
/// on its first row picks the first choice.
#[test]
fn a_list_is_drawn_where_it_is_clicked() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let mut pane = with_select();
    let at = pane.at(SELECT);
    pane.click(PointerButton::Left, at);
    let below = list(&pane).expect("a list");
    assert!(below.y > at.y, "it opens below");
    // The window is made so low that the list's end is in the gutter.
    pane.view.height = below.y + below.height - pane.view.y + DARK.scroll_gutter() / 2.0;
    pane.send(&Event::Redraw, None);
    let above = list(&pane).expect("still open");
    assert!(above.y < at.y, "it opens above: {above:?}");
    let mut painter = Recorder::default();
    {
        let model = CanvasModel::new(&pane.scene, &pane.selection).panel_zoom(pane.zoom);
        pane.state.paint(&model, pane.view, &mut painter);
    }
    let painted = |rect: Rect| {
        painter
            .painted
            .iter()
            .any(|part| matches!(part, Painted::Quad(quad) if quad.rect == rect))
    };
    assert!(painted(above), "drawn where it is clicked");
    assert!(!painted(below));
    let row = Point::new(above.x + 20.0, above.y + 5.0);
    let events = pane.click(PointerButton::Left, row);
    assert!(
        events.iter().any(|event| matches!(
            event,
            CanvasEvent::SetControl { widget: SELECT, position, .. } if *position == 0.0
        )),
        "{events:?}"
    );
}

/// An open typed field is reported where it is drawn: beside the gutters.
#[test]
fn a_typed_field_is_reported_beside_the_gutters() {
    let mut pane = Pane::new(VIEW, 1.0);
    pane.key(Key::Tab, Modifiers::NONE);
    pane.key(Key::Enter, Modifiers::NONE);
    // So narrow and low that the field has only the view's corner.
    pane.view.width = FIELD_WIDTH_PX + DARK.scroll_gutter();
    pane.view.height = FIELD_HEIGHT_PX + DARK.scroll_gutter();
    pane.send(&Event::Redraw, None);
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_zoom(pane.zoom);
    let field = pane.state.typed_field(&model, pane.view).expect("a field").bounds;
    assert_eq!(field.position(), pane.view.position());
}

/// An open list is reported where it is drawn, beside the gutters, also in a
/// view so narrow and low that the list is moved to stay in it.
#[test]
fn a_list_is_reported_beside_the_gutters() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let mut pane = with_select();
    let at = pane.at(SELECT);
    pane.click(PointerButton::Left, at);
    let roomy = list(&pane).expect("a list");
    // The list's end and its right edge would be in the gutters.
    pane.view.height = roomy.y + roomy.height - pane.view.y + DARK.scroll_gutter() / 2.0;
    pane.view.width = roomy.x + roomy.width - pane.view.x + DARK.scroll_gutter() / 2.0;
    pane.send(&Event::Redraw, None);
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_zoom(pane.zoom);
    let reported = pane.state.open_list(&model, pane.view).expect("still open").bounds;
    assert_eq!(Some(reported), list(&pane), "where it is clicked");
    assert!(
        reported.x < roomy.x && reported.y < roomy.y,
        "it moved: {reported:?} {roomy:?}"
    );
    let shown = model.panel_view(pane.view);
    assert!(reported.x + reported.width <= pane.view.x + shown.width);
    assert!(reported.y + reported.height <= pane.view.y + shown.height);
    let mut painter = Recorder::default();
    pane.state.paint(&model, pane.view, &mut painter);
    let drawn = |part: &Painted| matches!(part, Painted::Quad(quad) if quad.rect == reported);
    assert!(painter.painted.iter().any(drawn), "where it is drawn");
}

/// A press in a gutter, and a wheel step over one, close an open typed field
/// or list, and change no value.
#[test]
fn a_press_or_a_wheel_step_in_a_gutter_closes_what_is_open() {
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    let wheel = Event::Pointer(PointerEvent::Scrolled(ScrollDelta::Pixels { x: 0.0, y: -10.0 }));
    for event in [press, wheel] {
        for typing in [true, false] {
            let mut pane = with_select();
            if typing {
                pane.key(Key::Tab, Modifiers::NONE);
                pane.key(Key::Enter, Modifiers::NONE);
                assert!(pane.state.focus.typed().is_some());
            } else {
                let at = pane.at(SELECT);
                pane.click(PointerButton::Left, at);
                assert!(pane.state.focus.popup().is_some());
            }
            let gutter = Point::new(pane.view.x + pane.view.width - 2.0, pane.view.y + 20.0);
            let out = pane.send(&event, Some(gutter));
            assert!(!pane.state.focus.has_overlay(), "{event:?}, typing: {typing}");
            assert!(
                !out.events
                    .iter()
                    .any(|event| matches!(event, CanvasEvent::SetControl { .. })),
                "{:?}",
                out.events
            );
            assert!(pane.state.focus.control().is_some(), "the control keeps the keys");
        }
    }
}

/// The thumb stands out at 3:1 or more against the panel behind it, which is
/// its track (WCAG 2.2, SC 1.4.11).
#[test]
fn the_thumb_stands_out() {
    let contrast = kudelma_style::measure::contrast_ratio(DARK.chrome.quiet, DARK.surfaces.tile);
    assert!(contrast >= 3.0, "{contrast}");
}
