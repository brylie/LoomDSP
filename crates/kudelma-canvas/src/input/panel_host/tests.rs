//! Tests for a canvas that shows one panel: what its pointer and keys do,
//! what they leave alone, and where its view can go.

use super::*;
use crate::scene::{HoverText, ModuleView, PanelView, PortShape, PortView, WidgetView};
use kudelma_ui_core::{Code, Event, Key, KeyEvent, Modifiers, PointerButton, PointerEvent};

/// The tile every panel scene here is made from.
const TILE: u32 = 7;

/// The view every test starts with: smaller than the panel both ways.
pub(crate) const VIEW: Rect = Rect {
    x: 40.0,
    y: 20.0,
    width: 160.0,
    height: 60.0,
};

/// One widget of a panel, in the column at `x`, in grid units.
fn widget(kind: WidgetViewKind, x: u8) -> WidgetView {
    WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x,
        y: 0,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: true,
        inert: false,
        unused: None,
        given_size: None,
    }
}

/// A tile with ports, whose panel holds a knob, a toggle, a button, and a
/// meter with a clip light.
fn tile() -> ModuleView {
    let port = || PortView {
        label: "p".into(),
        hover: HoverText::default(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
        unused: false,
    };
    ModuleView {
        size: Some((60, 60)),
        unknown: false,
        voices: 1,
        id: TILE,
        title: "Voice".into(),
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(300.0, 200.0),
        inputs: vec![port(), port()],
        outputs: vec![port()],
        panel: PanelView {
            width: 24,
            height: 9,
            widgets: vec![
                widget(WidgetViewKind::Knob { steps: 0 }, 0),
                widget(WidgetViewKind::TOGGLE, 6),
                widget(WidgetViewKind::Button, 12),
                widget(
                    WidgetViewKind::Meter {
                        zero: 0.0,
                        clips: true,
                        strip: false,
                    },
                    18,
                ),
            ],
            ..PanelView::default()
        },
    }
}

/// A canvas on a panel scene, framed by its first redraw.
pub(crate) struct Pane {
    pub(crate) scene: Scene,
    pub(crate) selection: BTreeSet<u32>,
    pub(crate) state: CanvasInput,
    pub(crate) now: Instant,
    pub(crate) zoom: f32,
    pub(crate) view: Rect,
    /// The level shown, and the patch, as the host numbers them.
    pub(crate) level: u64,
    pub(crate) frame: u64,
    /// What the panel shows of its items.
    pub(crate) edit: Option<PanelEdit>,
}

impl Pane {
    /// A pane in `view`, at `zoom`.
    pub(crate) fn new(view: Rect, zoom: f32) -> Self {
        let mut pane = Self {
            scene: Scene::panel(tile()),
            selection: BTreeSet::from([TILE]),
            state: CanvasInput::default(),
            now: Instant::now(),
            zoom,
            view,
            level: 0,
            frame: 0,
            edit: None,
        };
        pane.send(&Event::Redraw, None);
        pane
    }

    /// Sends one event with the pointer at `at` in the window.
    pub(crate) fn send(&mut self, event: &Event, at: Option<Point>) -> Reaction {
        let model = CanvasModel::new(&self.scene, &self.selection)
            .panel_zoom(self.zoom)
            .level(self.level, None)
            .frame_key(self.frame)
            .panel_edit(self.edit.as_ref());
        let moment = Moment {
            pointer: at,
            bounds: self.view,
            now: self.now,
        };
        let mut out = self.state.handle(&model, event, moment);
        // Where the focus is, the tests read from the state.
        out.events
            .retain(|event| !matches!(event, CanvasEvent::FocusChanged(_)));
        out
    }

    /// The panel with the room round it: what the view scrolls over.
    pub(crate) fn room(&self) -> Rect {
        panel_room(&self.scene, &kudelma_style::DARK, self.edit.is_some(), self.zoom).expect("a panel scene")
    }

    /// The part of the panel that shows, beside its scrollbars.
    pub(crate) fn seen(&self) -> Rect {
        let gutter = kudelma_style::DARK.scroll_gutter();
        self.state
            .camera
            .visible(Size::new(self.view.width - gutter, self.view.height - gutter))
    }

    /// Where the middle of a widget is in the window.
    pub(crate) fn at(&self, widget: usize) -> Point {
        let rect = self.scene.modules()[0].widget_bounds(widget).expect("a widget");
        let at = self.state.camera.to_screen(rect.center());
        Point::new(self.view.x + at.x, self.view.y + at.y)
    }

    /// A press of a key with no pointer in the window.
    pub(crate) fn key(&mut self, key: Key, modifiers: Modifiers) -> Reaction {
        let event = Event::Key(KeyEvent::Pressed {
            key,
            modifiers,
            text: None,
            repeat: false,
            code: Code::Other,
        });
        self.send(&event, None)
    }

    /// A press and release of a button at `at`.
    pub(crate) fn click(&mut self, button: PointerButton, at: Point) -> Vec<CanvasEvent> {
        self.send(&Event::Pointer(PointerEvent::Moved), Some(at));
        let mut events = self
            .send(&Event::Pointer(PointerEvent::Pressed(button)), Some(at))
            .events;
        events.extend(
            self.send(&Event::Pointer(PointerEvent::Released(button)), Some(at))
                .events,
        );
        events
    }

    /// A turn of the wheel or a move of the trackpad, over the pane.
    pub(crate) fn scroll(&mut self, delta: ScrollDelta) -> Reaction {
        let at = self.view.center();
        self.send(&Event::Pointer(PointerEvent::Scrolled(delta)), Some(at))
    }
}

/// A view with room for the whole panel.
pub(crate) const ROOMY: Rect = Rect {
    x: 40.0,
    y: 20.0,
    width: 800.0,
    height: 600.0,
};

/// The modifiers of a shortcut on this system.
fn shortcut() -> Modifiers {
    Modifiers {
        control: !cfg!(target_os = "macos"),
        meta: cfg!(target_os = "macos"),
        ..Modifiers::NONE
    }
}

/// A panel scene keeps the widgets, and leaves the ports and the size the
/// player gave the tile behind.
#[test]
fn a_panel_scene_is_the_panel_alone() {
    let scene = Scene::panel(tile());
    let shown = &scene.modules()[0];
    assert!(shown.inputs.is_empty() && shown.outputs.is_empty());
    assert_eq!(shown.panel.widgets.len(), 4);
    assert!(!shown.is_growable());
    let area = scene.panel_area().expect("a panel scene");
    assert!(area.contains(shown.widget_bounds(0).expect("the knob").center()));
    assert!(area.y >= shown.position.y + HEADER, "the header is outside");
    assert_eq!(Scene::new(vec![tile()], Vec::new()).panel_area(), None);
}

/// The view starts at the panel's corner, with the room round it, at the
/// zoom the host gives, and stays there when the zoom changes.
#[test]
fn the_view_starts_at_the_corner_at_the_hosts_zoom() {
    let mut pane = Pane::new(VIEW, 1.5);
    let area = pane.room();
    assert_eq!(
        pane.state.camera,
        Camera {
            origin: area.position(),
            zoom: 1.5
        }
    );
    pane.zoom = 2.0;
    let out = pane.send(&Event::Redraw, None);
    assert_eq!(pane.state.camera.zoom, 2.0);
    assert!(out.redraw, "the panel draws again at its new zoom");
    assert_eq!(pane.state.camera.origin, pane.room().position());
    pane.zoom = 1.0;
    pane.send(&Event::Redraw, None);
    assert_eq!(pane.state.camera.origin, pane.room().position());
}

/// The wheel and the trackpad scroll both ways, to the panel's edges and no
/// farther, and never zoom.
#[test]
fn scrolling_stops_at_the_panels_edges() {
    let mut pane = Pane::new(VIEW, 1.0);
    let area = pane.room();
    pane.scroll(ScrollDelta::Pixels { x: 0.0, y: -10.0 });
    assert_eq!(pane.state.camera.origin, Point::new(area.x, area.y + 10.0));
    pane.scroll(ScrollDelta::Lines { x: 0.0, y: -1.0 });
    assert!(pane.state.camera.origin.y > area.y + 10.0);
    pane.scroll(ScrollDelta::Pixels { x: -9999.0, y: -9999.0 });
    let end = pane.seen();
    assert_eq!(end.x + end.width, area.x + area.width);
    assert_eq!(end.y + end.height, area.y + area.height);
    pane.scroll(ScrollDelta::Pixels { x: 9999.0, y: 9999.0 });
    assert_eq!(pane.state.camera.origin, area.position());
    assert_eq!(pane.state.camera.zoom, 1.0);
}

/// A wheel with Shift held scrolls sideways, and Ctrl or Cmd with a
/// trackpad does not zoom.
#[test]
fn shift_scrolls_sideways_and_nothing_zooms() {
    let mut pane = Pane::new(VIEW, 1.0);
    let area = pane.room();
    let held = |modifiers| Event::Key(KeyEvent::ModifiersChanged(modifiers));
    pane.send(
        &held(Modifiers {
            shift: true,
            ..Modifiers::NONE
        }),
        None,
    );
    pane.scroll(ScrollDelta::Lines { x: 0.0, y: -1.0 });
    assert!(pane.state.camera.origin.x > area.x);
    assert_eq!(pane.state.camera.origin.y, area.y);
    pane.send(&held(shortcut()), None);
    pane.scroll(ScrollDelta::Pixels { x: 0.0, y: -5.0 });
    assert_eq!(pane.state.camera.zoom, 1.0);
}

/// A panel with room to spare stays at its corner: scrolling moves nothing
/// and reports nothing.
#[test]
fn a_panel_that_fits_does_not_scroll() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let out = pane.scroll(ScrollDelta::Pixels { x: -30.0, y: -30.0 });
    let area = pane.room();
    assert_eq!(pane.state.camera.origin, area.position());
    assert_eq!(out.events, Vec::new());
}

/// Controls work as on a tile: a knob drags, a toggle flips on release, and
/// a button presses and releases. The panel's selection never changes.
#[test]
fn the_controls_work() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let knob = pane.at(0);
    pane.send(&Event::Pointer(PointerEvent::Moved), Some(knob));
    pane.send(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), Some(knob));
    let moved = pane.send(
        &Event::Pointer(PointerEvent::Moved),
        Some(Point::new(knob.x, knob.y - 20.0)),
    );
    assert!(
        matches!(
            moved.events[..],
            [CanvasEvent::SetControl {
                module: TILE,
                widget: 0,
                ..
            }]
        ),
        "{:?}",
        moved.events
    );
    pane.send(&Event::Pointer(PointerEvent::Released(PointerButton::Left)), Some(knob));

    let toggled = pane.click(PointerButton::Left, pane.at(1));
    assert!(toggled.iter().any(|event| matches!(
        event,
        CanvasEvent::SetControl {
            module: TILE,
            widget: 1,
            ..
        }
    )));
    let pressed = pane.click(PointerButton::Left, pane.at(2));
    assert!(pressed.contains(&CanvasEvent::ButtonPressed {
        module: TILE,
        widget: 2
    }));
    assert!(pressed.contains(&CanvasEvent::ButtonReleased {
        module: TILE,
        widget: 2
    }));
    let all = [toggled, pressed].concat();
    assert!(!all.iter().any(|event| matches!(event, CanvasEvent::Select(_))));
}

/// A drag from a toggle moves no tile, and cancels its click.
#[test]
fn a_drag_from_a_choice_moves_nothing_and_cancels() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let at = pane.at(1);
    let far = Point::new(at.x + 100.0, at.y);
    pane.send(&Event::Pointer(PointerEvent::Moved), Some(at));
    let mut events = pane
        .send(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), Some(at))
        .events;
    events.extend(pane.send(&Event::Pointer(PointerEvent::Moved), Some(far)).events);
    events.extend(
        pane.send(&Event::Pointer(PointerEvent::Released(PointerButton::Left)), Some(far))
            .events,
    );
    assert_eq!(events, [CanvasEvent::GestureStart, CanvasEvent::GestureEnd]);
}

/// A press on the panel between its controls, below it, or with another
/// button does nothing: no selection, move, menu, browser, or pan. Pressing
/// twice opens nothing either.
#[test]
fn a_press_beside_the_controls_does_nothing() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let camera = pane.state.camera;
    let between = Point::new(pane.at(0).x, pane.view.y + 2.0);
    let below = Point::new(pane.view.x + 500.0, pane.view.y + 500.0);
    for button in [PointerButton::Left, PointerButton::Right, PointerButton::Middle] {
        for at in [between, below] {
            for _ in 0..2 {
                assert_eq!(pane.click(button, at), Vec::new(), "{button:?} at {at:?}");
            }
        }
    }
    let at = pane.at(0);
    for button in [PointerButton::Right, PointerButton::Middle] {
        pane.send(&Event::Pointer(PointerEvent::Pressed(button)), Some(at));
        let far = Point::new(at.x + 60.0, at.y);
        assert_eq!(
            pane.send(&Event::Pointer(PointerEvent::Moved), Some(far)).events,
            Vec::new()
        );
        assert_eq!(
            pane.send(&Event::Pointer(PointerEvent::Released(button)), Some(far))
                .events,
            Vec::new()
        );
    }
    assert_eq!(pane.state.camera, camera);
}

/// A meter's clip light clears on a click, and a double-click on the meter
/// resets it, as on a tile.
#[test]
fn a_meters_clip_light_clears_and_the_meter_resets() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let rect = pane.scene.modules()[0].widget_bounds(3).expect("the meter");
    let at = pane.state.camera.to_screen(Point::new(rect.center_x(), rect.y + 2.0));
    let at = Point::new(pane.view.x + at.x, pane.view.y + at.y);
    let first = pane.click(PointerButton::Left, at);
    assert!(first.contains(&CanvasEvent::ClearClip {
        module: TILE,
        widget: 3
    }));
    let second = pane.click(PointerButton::Left, at);
    assert!(second.contains(&CanvasEvent::ResetMeter {
        module: TILE,
        widget: 3
    }));
    let third = pane.click(PointerButton::Left, at);
    assert!(
        !third.iter().any(|e| matches!(e, CanvasEvent::ResetMeter { .. })),
        "a double-click counts once"
    );
}

/// Tab walks the controls from the first one, and leaves the panel past the
/// last; Shift+Tab walks back and leaves past the first. Entering the panel
/// backwards is the host's, which asks for the last control.
#[test]
fn tab_walks_the_controls_and_leaves_at_the_ends() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    for widget in 0..3 {
        let out = pane.key(Key::Tab, Modifiers::NONE);
        assert!(out.taken);
        assert_eq!(out.events, Vec::new());
        assert_eq!(pane.state.focus.control(), Some((TILE, widget)));
    }
    let out = pane.key(Key::Tab, Modifiers::NONE);
    assert_eq!(out.events, [CanvasEvent::TabOut { back: false }]);
    assert_eq!(pane.state.focus.control(), None);

    let out = pane.key(Key::Tab, shift);
    assert_eq!(out.events, [CanvasEvent::TabOut { back: true }]);
    pane.key(Key::Tab, Modifiers::NONE);
    pane.key(Key::Tab, Modifiers::NONE);
    pane.key(Key::Tab, shift);
    assert_eq!(pane.state.focus.control(), Some((TILE, 0)));
    let out = pane.key(Key::Tab, shift);
    assert_eq!(out.events, [CanvasEvent::TabOut { back: true }]);
}

/// With no control focused, the panel takes Space and does nothing with it,
/// Enter focuses the first control, and Escape and the arrows are left for
/// the window.
#[test]
fn a_bare_panel_takes_space_and_leaves_escape() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let out = pane.key(Key::Space, Modifiers::NONE);
    assert!(out.taken);
    assert_eq!(out.events, Vec::new());
    for key in [Key::Escape, Key::Up, Key::Left] {
        let out = pane.key(key, Modifiers::NONE);
        assert!(!out.taken, "{key:?}");
        assert_eq!(out.events, Vec::new(), "{key:?}");
    }
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    assert_eq!(pane.key(Key::Right, alt).events, Vec::new());
    assert!(pane.key(Key::Enter, Modifiers::NONE).taken);
    assert_eq!(pane.state.focus.control(), Some((TILE, 0)));
    assert!(
        pane.key(Key::Escape, Modifiers::NONE).taken,
        "it leaves the control first"
    );
    assert_eq!(pane.state.focus.control(), None);
    assert!(!pane.key(Key::Escape, Modifiers::NONE).taken);
}

/// The keys that act on the patch do nothing on a panel. A paste is taken,
/// so the window does not hand it to the patch's canvas.
#[test]
fn the_canvass_own_keys_do_nothing() {
    let mut pane = Pane::new(ROOMY, 1.0);
    pane.key(Key::Tab, Modifiers::NONE);
    let camera = pane.state.camera;
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    let over = pane.view.center();
    for (key, modifiers) in [
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::NONE),
        (Key::Character('a'), shortcut()),
        (Key::Character('0'), shortcut()),
        (Key::Character('='), shortcut()),
        (Key::Enter, alt),
        (crate::shortcuts::ADD.key, Modifiers::NONE),
    ] {
        let event = Event::Key(KeyEvent::Pressed {
            key,
            modifiers,
            text: None,
            repeat: false,
            code: Code::Other,
        });
        let out = pane.send(&event, Some(over));
        assert_eq!(out.events, Vec::new(), "{key:?}");
        assert!(!out.taken, "{key:?}");
    }
    let out = pane.key(Key::Character('v'), shortcut());
    assert!(out.taken);
    assert_eq!(out.events, Vec::new());
    assert_eq!(pane.state.camera, camera);
}

/// A control the keys reach scrolls into view, and only as far as it has
/// to, within the panel's edges.
#[test]
fn the_focused_control_scrolls_into_view() {
    let mut pane = Pane::new(VIEW, 1.0);
    for widget in 0..3 {
        pane.key(Key::Tab, Modifiers::NONE);
        pane.send(&Event::Redraw, None);
        let rect = pane.scene.modules()[0].widget_bounds(widget).expect("a control");
        let seen = pane.seen();
        assert!(
            seen.x <= rect.x && rect.x + rect.width <= seen.x + seen.width,
            "control {widget}: {rect:?} in {seen:?}"
        );
        let area = pane.room();
        assert!(seen.x >= area.x && seen.x + seen.width <= area.x + area.width + 0.01);
        assert!(seen.y >= area.y);
    }
}

/// The frame holds the panel's controls and nothing of a tile: no card, no
/// shadow, no header, no title bar, and no selection edge, on the card's own
/// colour.
#[test]
fn a_frame_draws_no_tile() {
    let pane = Pane::new(ROOMY, 1.0);
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_zoom(1.0);
    let frame = pane.state.frame(&model, ROOMY.size(), &FrameCache::default());
    assert!(frame.geometry.shapes.is_empty());
    assert!(frame.bars.is_empty());
    assert!(frame.overlay.shapes.is_empty());
    assert!(frame.controls.is_some_and(|controls| !controls.shapes.is_empty()));
    assert_eq!(frame.background, model.style.surfaces.tile);

    let canvas = Scene::new(vec![tile()], Vec::new());
    let model = CanvasModel::new(&canvas, &pane.selection);
    let frame = pane.state.frame(&model, ROOMY.size(), &FrameCache::default());
    assert!(!frame.geometry.shapes.is_empty(), "a tile draws its card");
}

/// A press on the panel's body shows the plain pointer, never the hand that
/// drags a tile.
#[test]
fn the_panel_shows_the_plain_pointer() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let inset = kudelma_style::DARK.canvas.panel_edit.margin + 2.0;
    let at = Point::new(pane.view.x + inset, pane.view.y + inset);
    pane.send(&Event::Pointer(PointerEvent::Moved), Some(at));
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_zoom(1.0);
    assert_eq!(pane.state.hover, Some(Hit::Module(TILE)));
    assert_eq!(pane.state.cursor(&model, true), kudelma_ui_core::Cursor::default());
}

/// Another level's panel ends what was held on this one, and the host hears
/// it: a knob being turned, and a button held by the pointer.
#[test]
fn another_level_ends_what_is_held() {
    let mut pane = Pane::new(Rect::new(Point::ORIGIN, Size::new(600.0, 400.0)), 1.0);
    let knob = pane.at(0);
    pane.send(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), Some(knob));
    pane.send(
        &Event::Pointer(PointerEvent::Moved),
        Some(knob + Vector::new(0.0, -40.0)),
    );
    pane.level += 1;
    let moved = pane.send(&Event::Redraw, None);
    assert!(moved.events.contains(&CanvasEvent::GestureEnd), "{:?}", moved.events);
    let after = pane.send(&Event::Pointer(PointerEvent::Released(PointerButton::Left)), Some(knob));
    assert!(!after.events.contains(&CanvasEvent::GestureEnd), "it ended once");

    let button = pane.at(2);
    pane.send(
        &Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        Some(button),
    );
    pane.level += 1;
    let moved = pane.send(&Event::Redraw, None);
    let released = CanvasEvent::ButtonReleased {
        module: TILE,
        widget: 2,
    };
    assert!(moved.events.contains(&released), "{:?}", moved.events);
}

/// Another patch's panel drops what was held on this one: the old patch's
/// modules are gone, and their numbers may name others now.
#[test]
fn another_patch_drops_what_is_held() {
    let mut pane = Pane::new(Rect::new(Point::ORIGIN, Size::new(600.0, 400.0)), 1.0);
    let knob = pane.at(0);
    pane.send(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), Some(knob));
    pane.send(
        &Event::Pointer(PointerEvent::Moved),
        Some(knob + Vector::new(0.0, -40.0)),
    );
    pane.frame += 1;
    let moved = pane.send(&Event::Redraw, None);
    assert!(!moved.events.contains(&CanvasEvent::GestureEnd), "{:?}", moved.events);
    let after = pane.send(&Event::Pointer(PointerEvent::Released(PointerButton::Left)), Some(knob));
    assert!(after.events.is_empty(), "{:?}", after.events);
}

/// A right press on a meter with a clip light asks for its menu, where the
/// pointer is in the window. On a control it asks for nothing.
#[test]
fn a_right_press_on_a_meter_asks_for_its_menu() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let rect = pane.scene.modules()[0].widget_bounds(3).expect("the meter");
    let at = pane.state.camera.to_screen(rect.center());
    let at = Point::new(pane.view.x + at.x, pane.view.y + at.y);
    let events = pane.click(PointerButton::Right, at);
    assert_eq!(
        events,
        [CanvasEvent::MeterMenu {
            module: TILE,
            widget: 3,
            at
        }]
    );
    let knob = pane.at(0);
    assert_eq!(pane.click(PointerButton::Right, knob), Vec::new());
}

/// The pane's own controls have no expose drag: a drag with the shortcut
/// key there reports no expose event (panels.md, Expose by drag).
#[test]
fn the_panes_controls_have_no_expose_drag() {
    let mut pane = Pane::new(ROOMY, 1.0);
    let knob = pane.at(0);
    let away = Point::new(knob.x + 60.0, knob.y);
    let mut events = pane
        .send(&Event::Key(KeyEvent::ModifiersChanged(shortcut())), Some(knob))
        .events;
    for (event, at) in [
        (Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), knob),
        (Event::Pointer(PointerEvent::Moved), away),
        (Event::Pointer(PointerEvent::Released(PointerButton::Left)), away),
    ] {
        events.extend(pane.send(&event, Some(at)).events);
    }
    assert!(
        !events.iter().any(|event| matches!(
            event,
            CanvasEvent::ExposeDrag { .. } | CanvasEvent::ExposeDrop { .. } | CanvasEvent::ExposeCancel { .. }
        )),
        "{events:?}"
    );
}
