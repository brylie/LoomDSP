//! Tests for `draw.rs`: what a laid-out panel paints, in what order, and
//! where, with the recording painter.

use crate::element::{Element, Length};
use crate::layout::tests::{STYLE, lay_out};
use crate::paint::PanelStyle;
use crate::paint::testing::{Painted, Recorder};
use crate::view::{Layer, View};
use crate::window::Window;
use kudelma_ui_core::{Color, Point, Rect, Size, UiId};

/// The style the tests paint with: its text colour is one no element sets.
pub(crate) const PANEL: PanelStyle = PanelStyle {
    text: Color::rgb(0.5, 0.5, 0.5),
    caret: Color::rgb(0.9, 0.9, 0.9),
    selection: Color::rgb(0.2, 0.3, 0.6),
    ring: crate::focus::RingStyle {
        color: Color::WHITE,
        width: 2.0,
        offset: 2.0,
    },
    quiet: Color::rgb(0.6, 0.6, 0.6),
    mark: Color::rgb(0.9, 0.9, 0.9),
    primary: Color::rgb(0.3, 0.6, 1.0),
    track: Color::rgb(0.4, 0.4, 0.4),
    check: crate::paint::CheckLook {
        edge: Color::rgb(0.6, 0.6, 0.6),
        fill: Color::rgb(0.3, 0.5, 0.9),
        mark: Color::rgb(0.1, 0.1, 0.1),
        border: 1.0,
        radius: 2.0,
        stroke: 2.0,
    },
    dot: 6.0,
};

/// A red the tests set on boxes and text.
const RED: Color = Color::rgb(1.0, 0.0, 0.0);

/// A blue the tests set on borders.
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);

/// A rectangle from its four numbers.
fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// What `root`, laid out in 200 by 100, paints at `origin`, inside the
/// whole of a 1000 by 1000 host.
fn painted(root: Element, origin: Point) -> Vec<Painted> {
    let layout = lay_out(root, 200.0, 100.0);
    let mut recorder = Recorder::default();
    let count = layout.paint(
        origin,
        rect(0.0, 0.0, 1000.0, 1000.0),
        &mut recorder,
        &PANEL,
        None,
        &mut crate::custom::NoCustoms,
    );
    assert_eq!(count, layout.element_count() as u64, "every element is counted");
    recorder.painted
}

/// A box paints first, under its text, and the text sits inside the border
/// and the padding: a border of 2 and padding of 4 put it at 6. Text with
/// no colour of its own takes the panel style's.
#[test]
fn a_box_paints_under_its_text_inside_border_and_padding() {
    let root = Element::column([Element::text("ab", STYLE)])
        .background(RED)
        .border(2.0, BLUE)
        .radius(3.0)
        .padding(4.0);
    let painted = painted(root, Point::ORIGIN);
    let [Painted::Quad(quad), Painted::Text { text, run }] = painted.as_slice() else {
        panic!("a box, then the text: {painted:?}");
    };
    // The text is 16 by 16; the box adds 6 on each side.
    assert_eq!(quad.rect, rect(0.0, 0.0, 28.0, 28.0));
    assert_eq!(
        (quad.fill, quad.border, quad.border_width, quad.radius),
        (RED, BLUE, 2.0, 3.0)
    );
    assert_eq!(text, "ab");
    assert_eq!(run.anchor, Point::new(6.0, 6.0));
    assert_eq!(run.bounds, Size::new(16.0, 16.0));
    assert_eq!(run.colour, PANEL.text);
}

/// A text's own colour wins over the panel style's, and the origin moves
/// everything painted.
#[test]
fn a_text_colour_and_the_origin_are_kept() {
    let painted = painted(Element::text("ab", STYLE).colour(RED), Point::new(30.0, 40.0));
    let [Painted::Text { run, .. }] = painted.as_slice() else {
        panic!("one text: {painted:?}");
    };
    assert_eq!(run.colour, RED);
    assert_eq!(run.anchor, Point::new(30.0, 40.0));
}

/// An element with no background and no border paints no box.
#[test]
fn an_element_with_no_look_paints_no_box() {
    let painted = painted(
        Element::row([Element::space(Length::Fixed(10.0), Length::Fixed(10.0))]).padding(3.0),
        Point::ORIGIN,
    );
    assert!(painted.is_empty(), "{painted:?}");
}

/// A clipping element opens a layer cut to its bounds before its children
/// and closes it after the last one, so a later sibling is outside it.
/// Text inside carries the clip too.
#[test]
fn a_clip_opens_a_layer_around_its_children_only() {
    let root = Element::column([
        Element::row([Element::text("wide text", STYLE)])
            .width(Length::Fixed(40.0))
            .min_width(0.0)
            .clip(),
        Element::text("after", STYLE),
    ])
    .align_x(crate::Align::Start);
    let painted = painted(root, Point::ORIGIN);
    let [
        Painted::Begin(clip),
        Painted::Text { text: inside, run: cut },
        Painted::End,
        Painted::Text { text: after, run: free },
    ] = painted.as_slice()
    else {
        panic!("a layer around the clipped row only: {painted:?}");
    };
    assert_eq!(*clip, rect(0.0, 0.0, 40.0, 16.0));
    assert_eq!((inside.as_str(), after.as_str()), ("wide text", "after"));
    assert_eq!(cut.clip, rect(0.0, 0.0, 40.0, 16.0), "the text inside is cut");
    assert_eq!(free.clip, rect(0.0, 0.0, 1000.0, 1000.0), "the text after is not");
}

/// A text element that clips cuts its own letters to its bounds, not only
/// what is inside it.
#[test]
fn a_clipping_text_cuts_its_own_letters() {
    let root = Element::row([Element::text("wide text", STYLE)
        .width(Length::Fixed(30.0))
        .min_width(0.0)
        .clip()])
    .align_y(crate::Align::Start);
    let painted = painted(root, Point::ORIGIN);
    let run = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { run, .. } => Some(*run),
            _ => None,
        })
        .expect("the text is painted");
    assert_eq!(run.clip, rect(0.0, 0.0, 30.0, 16.0), "cut to its own 30-wide box");
}

/// Clips nest: a clip inside a clip is cut to both.
#[test]
fn a_clip_inside_a_clip_is_cut_to_both() {
    let inner = Element::row([Element::text("abcdefgh", STYLE)])
        .width(Length::Fixed(30.0))
        .min_width(0.0)
        .clip();
    // The spacer keeps its 20: a fixed size shrinks too when space is short.
    let spacer = Element::space(Length::Fixed(20.0), Length::Fixed(1.0)).min_width(20.0);
    let root = Element::row([spacer, inner])
        .width(Length::Fixed(35.0))
        .min_width(0.0)
        .clip();
    let painted = painted(root, Point::ORIGIN);
    let run = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { run, .. } => Some(*run),
            _ => None,
        })
        .expect("the text is painted");
    // The inner row is at 20, 30 wide; the outer clip ends at 35.
    assert_eq!(run.clip, rect(20.0, 0.0, 15.0, 16.0));
}

/// The key of a test panel.
fn panel(key: &str) -> UiId {
    UiId::panel(key)
}

/// A window of a parent with a slot 40 wide, a child too wide for it, and
/// a panel in another layer, laid out at 300 by 200.
fn window() -> Window {
    fn parent(_: &u8) -> Element {
        Element::row([
            Element::text("p", STYLE).background(RED),
            Element::slot(panel("child"))
                .width(Length::Fixed(40.0))
                .height(Length::Fixed(20.0)),
        ])
        .align_y(crate::Align::Start)
    }
    fn child(_: &u8) -> Element {
        Element::text("child text", STYLE)
    }
    fn menu(_: &u8) -> Element {
        Element::text("menu", STYLE)
    }
    let mut view = View::new();
    view.panel_with(panel("parent"), Layer::Panels, 0, parent);
    view.panel_with(panel("child"), Layer::Panels, 0, child);
    view.panel_with(panel("menu"), Layer::Overlays, 0, menu);
    let mut window = Window::default();
    window.sync(view.built(&view.changes(None)));
    window.lay_out(Size::new(300.0, 200.0), &mut crate::layout::tests::Mono::default());
    window
}

/// A layer's panels paint in draw order: the parent's elements, then the
/// panel in its slot, inside a layer cut to the slot. Other layers' panels
/// are not painted.
#[test]
fn a_layer_paints_its_panels_in_draw_order_cut_to_their_slots() {
    let window = window();
    let mut recorder = Recorder::default();
    let painted = window.paint(
        Layer::Panels,
        &mut recorder,
        &PANEL,
        crate::window::Shown::STILL,
        &mut crate::custom::NoCustoms,
    );
    assert_eq!(
        (painted.panels, painted.elements),
        (2, 4),
        "a row, a text, and a slot, then a text"
    );
    let texts = recorder.texts();
    assert_eq!(texts, ["p", "child text"], "the menu is in another layer");
    let begins: Vec<Rect> = recorder
        .painted
        .iter()
        .filter_map(|piece| match piece {
            Painted::Begin(clip) => Some(*clip),
            _ => None,
        })
        .collect();
    // The parent is cut to the window; the child to its slot, after the
    // 8-pixel "p".
    assert_eq!(begins, [rect(0.0, 0.0, 300.0, 200.0), rect(8.0, 0.0, 40.0, 20.0)]);
    let Some(Painted::Text { run, .. }) = recorder.painted.iter().rev().find(|piece| piece.as_text().is_some()) else {
        panic!("the child's text is painted");
    };
    assert_eq!(
        run.clip,
        rect(8.0, 0.0, 40.0, 20.0),
        "the child's text is cut to its slot"
    );
}

/// A panel too wide for its slot is not hit outside the slot, as it is not
/// drawn there.
#[test]
fn a_panel_is_hit_only_inside_its_slot() {
    fn parent(_: &u8) -> Element {
        Element::row([Element::slot(panel("child"))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(20.0))])
        .align_y(crate::Align::Start)
    }
    fn child(_: &u8) -> Element {
        Element::space(Length::Fixed(100.0), Length::Fixed(20.0)).key("wide")
    }
    let mut view = View::new();
    view.panel_with(panel("parent"), Layer::Panels, 0, parent);
    view.panel_with(panel("child"), Layer::Panels, 0, child);
    let mut window = Window::default();
    window.sync(view.built(&view.changes(None)));
    window.lay_out(Size::new(300.0, 200.0), &mut crate::layout::tests::Mono::default());
    assert!(window.hit(Point::new(30.0, 10.0)).is_some(), "inside the slot");
    assert_eq!(
        window.hit(Point::new(60.0, 10.0)),
        None,
        "past the slot, though the child reaches there"
    );
}

/// A test panel: its key, its layer, and how its elements are built.
type TestPanel = (&'static str, Layer, fn(&u8) -> Element);

/// A window laid out at 300 by 200 from `panels`.
fn window_of(panels: &[TestPanel]) -> Window {
    let mut view = View::new();
    for (key, layer, build) in panels {
        view.panel_with(panel(key), *layer, 0, *build);
    }
    let mut window = Window::default();
    window.sync(view.built(&view.changes(None)));
    window.lay_out(Size::new(300.0, 200.0), &mut crate::layout::tests::Mono::default());
    window
}

/// What a point hits, as text: its UI ID, `"blocked"`, or `"nothing"`.
fn hit_at(window: &Window, x: f32, y: f32) -> String {
    match window.hit(Point::new(x, y)) {
        Some((_, crate::Hit::Element(id))) => id.to_string(),
        Some((_, crate::Hit::Blocked)) => "blocked".to_string(),
        None => "nothing".to_string(),
    }
}

/// The clips the layers began, in order.
fn begins(recorder: &Recorder) -> Vec<Rect> {
    recorder
        .painted
        .iter()
        .filter_map(|piece| match piece {
            Painted::Begin(clip) => Some(*clip),
            _ => None,
        })
        .collect()
}

/// A slot with a border and padding holds its panel inside them, as CSS
/// puts a child in the content box: the panel is laid out at the content
/// size, painted inside it, and a point on the frame hits the parent.
#[test]
fn a_framed_slot_holds_its_panel_inside_the_frame() {
    fn parent(_: &u8) -> Element {
        Element::stack([Element::slot(panel("child"))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(30.0))
            .border(2.0, BLUE)
            .padding(3.0)])
        .key("frame")
        .align_x(crate::Align::Start)
        .align_y(crate::Align::Start)
    }
    fn child(_: &u8) -> Element {
        Element::space(Length::FILL, Length::FILL).key("inside")
    }
    let window = window_of(&[("parent", Layer::Panels, parent), ("child", Layer::Panels, child)]);
    assert_eq!(
        window.bounds(&panel("child").with("inside")),
        Some(rect(5.0, 5.0, 30.0, 20.0))
    );
    let mut recorder = Recorder::default();
    window.paint(
        Layer::Panels,
        &mut recorder,
        &PANEL,
        crate::window::Shown::STILL,
        &mut crate::custom::NoCustoms,
    );
    assert_eq!(
        begins(&recorder)[1],
        rect(5.0, 5.0, 30.0, 20.0),
        "painted inside the frame"
    );
    assert_eq!(hit_at(&window, 1.0, 10.0), "parent/frame", "the border is the parent's");
    assert_eq!(hit_at(&window, 4.0, 10.0), "parent/frame", "so is the padding");
    assert_eq!(hit_at(&window, 6.0, 10.0), "child/inside");
}

/// A shrink slot with a border is as large as its panel plus the border,
/// and the panel is laid out at its own size, not the slot's.
#[test]
fn a_shrink_slot_with_a_border_lays_its_panel_out_at_its_own_size() {
    fn parent(_: &u8) -> Element {
        Element::row([Element::slot(panel("child")).border(2.0, BLUE)]).align_y(crate::Align::Start)
    }
    fn child(_: &u8) -> Element {
        Element::space(Length::Fixed(20.0), Length::Fixed(10.0)).key("inside")
    }
    let window = window_of(&[("parent", Layer::Panels, parent), ("child", Layer::Panels, child)]);
    assert_eq!(
        window.bounds(&panel("child").with("inside")),
        Some(rect(2.0, 2.0, 20.0, 10.0))
    );
}

/// A slot inside a clipping element of its parent is cut by that clip too,
/// when painted and when hit, and the cut carries down to a panel in a slot
/// of that panel.
#[test]
fn a_slot_inside_a_clip_is_cut_by_it_two_levels_down() {
    fn parent(_: &u8) -> Element {
        Element::column([Element::row([Element::slot(panel("child"))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(20.0))
            .min_width(40.0)])
        .width(Length::Fixed(30.0))
        .min_width(0.0)
        .clip()])
        .align_x(crate::Align::Start)
    }
    fn child(_: &u8) -> Element {
        Element::row([Element::slot(panel("grandchild"))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(20.0))])
        .align_y(crate::Align::Start)
    }
    fn grandchild(_: &u8) -> Element {
        Element::space(Length::FILL, Length::FILL).key("deep")
    }
    let window = window_of(&[
        ("parent", Layer::Panels, parent),
        ("child", Layer::Panels, child),
        ("grandchild", Layer::Panels, grandchild),
    ]);
    let mut recorder = Recorder::default();
    window.paint(
        Layer::Panels,
        &mut recorder,
        &PANEL,
        crate::window::Shown::STILL,
        &mut crate::custom::NoCustoms,
    );
    let cut = rect(0.0, 0.0, 30.0, 20.0);
    let begins = begins(&recorder);
    // The parent, its row's clip, the child, and the grandchild.
    assert_eq!(begins.len(), 4, "{begins:?}");
    assert_eq!(begins[2], cut, "the child is cut by the row around its slot");
    assert_eq!(begins[3], cut, "and so is the grandchild, a level further down");
    assert_eq!(hit_at(&window, 20.0, 10.0), "grandchild/deep", "inside the clip");
    assert_eq!(
        hit_at(&window, 35.0, 10.0),
        "nothing",
        "inside the slots, past the clip"
    );
}

/// A wrapping text is wrapped at the width it was measured at, before
/// rounding, so painting cannot break a line the measure kept whole.
#[test]
fn a_wrapping_text_wraps_at_its_measured_width() {
    let leaf = Element::text("ab cd", STYLE)
        .wrap()
        .width(Length::Fixed(40.4))
        .min_width(0.0)
        .padding(0.3);
    let painted = painted(leaf, Point::ORIGIN);
    let [Painted::Text { run, .. }] = painted.as_slice() else {
        panic!("one text: {painted:?}");
    };
    assert!(run.wrap, "the run wraps");
    assert!(
        (run.bounds.width - 39.8).abs() < 1e-4,
        "40.4 less two paddings of 0.3, not the rounded 40: {}",
        run.bounds.width
    );
}

/// Text sits at its content edge as taffy rounds it: a fractional padding
/// or border is not added on its own, so the text is where a child at that
/// edge would be, on a whole pixel.
#[test]
fn text_sits_on_the_rounded_content_edge() {
    let padded = painted(Element::text("ab", STYLE).padding(2.5), Point::ORIGIN);
    let [Painted::Text { run, .. }] = padded.as_slice() else {
        panic!("one text: {padded:?}");
    };
    assert_eq!(run.anchor, Point::new(3.0, 3.0), "2.5 rounds to the content edge");
    let framed = painted(
        Element::column([Element::text("ab", STYLE)])
            .border(1.5, BLUE)
            .padding(1.0),
        Point::ORIGIN,
    );
    let text = framed
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { run, .. } => Some(*run),
            _ => None,
        })
        .expect("the text is painted");
    assert_eq!(text.anchor, Point::new(3.0, 3.0), "1.5 and 1 make 2.5, rounded once");
}

/// A fill for each state, and a text colour, so a test can tell which
/// look painted.
fn looks() -> crate::element::Looks {
    use crate::element::StateLook;
    let state = |grey: f32| StateLook {
        shadow: None,
        relief: Default::default(),
        background: Some(Color::rgb(grey, grey, grey)),
        text: Some(Color::rgb(grey, 0.0, 0.0)),
        quiet: None,
    };
    crate::element::Looks {
        normal: state(0.1),
        hovered: state(0.2),
        pressed: state(0.3),
        off: state(0.4),
    }
}

/// A button keyed `b` with `looks()`, its label a child text, turned off
/// when `off`.
fn button_with_looks(off: bool) -> Element {
    use crate::access::{Access, Action, Role};
    let access = if off {
        Access::new(Role::Button, "b").states(crate::access::States {
            disabled: true,
            ..Default::default()
        })
    } else {
        Access::new(Role::Button, "b").action(Action::Click)
    };
    Element::row([Element::text("b", STYLE)])
        .key("b")
        .looks(looks())
        .access(access)
}

/// The fill of the first box and the colour of the first text that
/// `root` paints, with `hovered` and `pressed` (keys under the panel `p`),
/// or with no state at all when `live` is false.
fn painted_state(root: Element, hovered: Option<&str>, pressed: Option<&str>, live: bool) -> (Color, Color) {
    let layout = lay_out(root, 200.0, 100.0);
    let fields = crate::field::Fields::default();
    let (hovered, pressed) = (
        hovered.map(crate::layout::tests::id),
        pressed.map(crate::layout::tests::id),
    );
    let state = crate::draw::PaintState {
        fields: &fields,
        focus: None,
        hovered: hovered.as_ref(),
        pressed: pressed.as_ref(),
        scale: 1.0,
        live: &crate::live::LiveValues::default(),
    };
    let mut recorder = Recorder::default();
    layout.paint(
        Point::ORIGIN,
        rect(0.0, 0.0, 1000.0, 1000.0),
        &mut recorder,
        &PANEL,
        live.then_some(&state),
        &mut crate::custom::NoCustoms,
    );
    let fill = recorder
        .painted
        .iter()
        .find_map(|painted| match painted {
            Painted::Quad(quad) => Some(quad.fill),
            _ => None,
        })
        .expect("a box");
    let text = recorder
        .painted
        .iter()
        .find_map(|painted| match painted {
            Painted::Text { run, .. } => Some(run.colour),
            _ => None,
        })
        .expect("a text");
    (fill, text)
}

/// An element with looks paints the look of its state, chosen when it is
/// painted: normal, hovered under the pointer, pressed while a press is
/// held over it, and the text inside takes the state's colour
/// (visual-system.md, Role tokens).
#[test]
fn an_element_paints_the_look_of_its_state() {
    let grey = |g: f32| (Color::rgb(g, g, g), Color::rgb(g, 0.0, 0.0));
    assert_eq!(painted_state(button_with_looks(false), None, None, true), grey(0.1));
    assert_eq!(
        painted_state(button_with_looks(false), Some("b"), None, true),
        grey(0.2)
    );
    assert_eq!(
        painted_state(button_with_looks(false), Some("b"), Some("b"), true),
        grey(0.3)
    );
    assert_eq!(
        painted_state(button_with_looks(false), Some("other"), Some("other"), true),
        grey(0.1),
        "another element's hover and press leave it normal"
    );
}

/// Quiet text takes the quiet colour of the state look around it, so a
/// menu key reads on the row's highlight, and the panel style's quiet
/// colour where the look sets none (visual-system.md, Menus).
#[test]
fn quiet_text_takes_its_states_quiet_colour() {
    let lit = Color::rgb(0.9, 0.9, 0.0);
    let mut looks = looks();
    looks.hovered.quiet = Some(lit);
    let row = || {
        Element::row([Element::text("key", STYLE).quiet()])
            .key("b")
            .looks(looks)
            .access(crate::access::Access::new(crate::access::Role::Button, "b").action(crate::access::Action::Click))
    };
    assert_eq!(painted_state(row(), Some("b"), None, true).1, lit, "hovered");
    assert_eq!(
        painted_state(row(), None, None, true).1,
        PANEL.quiet,
        "normal sets none"
    );
}

/// Off wins over everything: a turned-off button hovered and pressed
/// still paints its off look.
#[test]
fn off_wins_over_hover_and_press() {
    let off = (Color::rgb(0.4, 0.4, 0.4), Color::rgb(0.4, 0.0, 0.0));
    assert_eq!(painted_state(button_with_looks(true), None, None, true), off);
    assert_eq!(painted_state(button_with_looks(true), Some("b"), Some("b"), true), off);
}

/// Text with a colour of its own keeps it inside an element with looks,
/// and a layout painted with no state at all, as hover text is, paints
/// the normal look.
#[test]
fn own_text_colour_wins_and_no_state_is_normal() {
    let root = Element::row([Element::text("b", STYLE).colour(RED)])
        .key("b")
        .looks(looks())
        .access(crate::access::Access::new(crate::access::Role::Button, "b").action(crate::access::Action::Click));
    assert_eq!(painted_state(root, Some("b"), None, true).1, RED);
    assert_eq!(
        painted_state(button_with_looks(false), Some("b"), Some("b"), false),
        (Color::rgb(0.1, 0.1, 0.1), Color::rgb(0.1, 0.0, 0.0))
    );
}

/// Section 5, rule 15: an element's shadow paints first, under its box,
/// moved by its offset, with the box's corners and the token's colour and
/// blur.
#[test]
fn a_shadow_paints_under_its_box_moved_by_its_offset() {
    let shadow = crate::element::ShadowStyle {
        colour: Color::rgba(0.0, 0.0, 0.0, 0.35),
        offset: kudelma_ui_core::Vector::new(0.0, 4.0),
        blur: 12.0,
    };
    let root = Element::column([Element::text("ab", STYLE)])
        .background(RED)
        .radius(6.0)
        .padding(4.0)
        .shadow(shadow);
    let painted = painted(root, Point::new(10.0, 20.0));
    let [Painted::Shadow(cast), Painted::Quad(quad), Painted::Text { .. }] = painted.as_slice() else {
        panic!("the shadow, the box, then the text: {painted:?}");
    };
    assert_eq!(quad.rect, rect(10.0, 20.0, 24.0, 24.0));
    assert_eq!(cast.rect, rect(10.0, 24.0, 24.0, 24.0), "moved by its offset");
    assert_eq!((cast.radius, cast.colour, cast.blur), (6.0, shadow.colour, 12.0));
}

/// A grey the placeholder tests set, unlike the panel's text colour.
const HINT: Color = Color::rgb(0.6, 0.6, 0.6);

/// What a window with one search field showing `text`, with a placeholder,
/// paints in the panels layer, after the input method composes `composing`
/// in it, when that is given.
fn search_field(text: &str) -> Vec<Painted> {
    search_field_composing(text, None)
}

/// [`search_field`], with `composing` given to the input method first.
fn search_field_composing(text: &str, composing: Option<&str>) -> Vec<Painted> {
    use crate::access::{Access, Role};
    let mut window = Window::default();
    let field = Element::field(text, STYLE, 0.0)
        .key("search")
        .width(Length::Fixed(200.0))
        .placeholder("Search modules", HINT)
        .access(Access::new(Role::TextInput, "Search modules"));
    window.sync(vec![(
        UiId::panel("browser"),
        Layer::Panels,
        Some(Element::column([field])),
    )]);
    window.lay_out(Size::new(400.0, 100.0), &mut crate::layout::tests::Mono::default());
    if let Some(composing) = composing {
        let preedit = kudelma_ui_core::ImeEvent::Preedit {
            text: composing.to_owned(),
            cursor: Some((composing.len(), composing.len())),
        };
        let id = UiId::panel("browser").with("search");
        window.fields.ime(&id, &preedit, std::time::Instant::now());
    }
    let mut recorder = Recorder::default();
    window.paint(
        Layer::Panels,
        &mut recorder,
        &PANEL,
        crate::window::Shown::STILL,
        &mut crate::custom::NoCustoms,
    );
    recorder.painted
}

/// While the input method composes in an empty field, the field shows the
/// composition and no placeholder under it (ui-layer.md, section 8,
/// rule 4).
#[test]
fn a_composition_hides_the_placeholder() {
    let painted = search_field_composing("", Some("にほ"));
    assert!(
        painted.iter().all(|piece| piece.as_text() != Some("Search modules")),
        "{painted:?}"
    );
    assert!(
        painted.iter().any(|piece| piece.as_text() == Some("にほ")),
        "{painted:?}"
    );
}

/// An empty field paints its placeholder in its own colour, before the
/// field's own text, so the caret comes after both; a field with text
/// paints no placeholder.
#[test]
fn an_empty_field_shows_its_placeholder() {
    let painted = search_field("");
    let texts: Vec<(&str, Color)> = painted
        .iter()
        .filter_map(|piece| match piece {
            Painted::Text { text, run } | Painted::Spans { text, run, .. } => Some((text.as_str(), run.colour)),
            _ => None,
        })
        .collect();
    assert_eq!(texts, [("Search modules", HINT), ("", PANEL.text)]);
    let typed = search_field("saw");
    assert!(
        typed.iter().all(|piece| piece.as_text() != Some("Search modules")),
        "no placeholder over typed text: {typed:?}"
    );
}

/// The boxes `painted` holds, in order.
fn quads(painted: &[Painted]) -> Vec<crate::paint::Quad> {
    painted
        .iter()
        .filter_map(|piece| match piece {
            Painted::Quad(quad) => Some(*quad),
            _ => None,
        })
        .collect()
}

/// A slider at `slider` keyed `key`, with its node.
fn slider(slider: crate::Slider, key: &str) -> Element {
    use crate::access::{Access, Action, Role, Value};
    Element::slider(slider).key(key).access(
        Access::new(Role::Slider, key)
            .value(Value::Number {
                value: 0.0,
                min: 0.0,
                max: 1.0,
                step: None,
            })
            .action(Action::Increment),
    )
}

/// Section 5, rule 16: a slider at 0.25 in 200 px paints its 4 px track
/// across its middle and its whole width, so it starts at the left edge
/// the rows around it share, the part from that edge to the thumb in the
/// primary colour, then its 14 px round thumb there.
#[test]
fn a_slider_paints_its_track_fill_and_thumb() {
    let painted = quads(&painted(
        Element::column([slider(
            crate::Slider::new(
                0.25,
                crate::SliderLook {
                    thumb: 14.0,
                    target: 24.0,
                    track: 4.0,
                    ghost: 10.0,
                    ghost_border: 1.5,
                },
            ),
            "level",
        )])
        .width(Length::FILL),
        Point::ORIGIN,
    ));
    // The thumb's centre travels from 7 to 193, inset by half the thumb so
    // it stays inside: at 0.25 it is at 53.5. The track runs from 0 to 200.
    assert_eq!(painted.len(), 3, "{painted:?}");
    // In the 24 px element, the track and the thumb are centred.
    assert_eq!(painted[0].rect, rect(0.0, 10.0, 200.0, 4.0));
    assert_eq!(painted[0].fill, PANEL.track);
    assert_eq!(painted[1].rect, rect(0.0, 10.0, 53.5, 4.0));
    assert_eq!(painted[1].fill, PANEL.primary);
    assert_eq!(painted[2].rect, rect(46.5, 5.0, 14.0, 14.0));
    assert_eq!((painted[2].fill, painted[2].radius), (PANEL.primary, 7.0));
}

/// A slider centred on 0 fills from the middle: below it at 0.25, from the
/// thumb up to the middle.
#[test]
fn a_centred_slider_fills_from_the_middle() {
    let painted = quads(&painted(
        Element::column([slider(
            crate::Slider::new(
                0.25,
                crate::SliderLook {
                    thumb: 14.0,
                    target: 24.0,
                    track: 4.0,
                    ghost: 10.0,
                    ghost_border: 1.5,
                },
            )
            .centred(),
            "depth",
        )])
        .width(Length::FILL),
        Point::ORIGIN,
    ));
    assert_eq!(painted[1].rect, rect(53.5, 10.0, 46.5, 4.0));
}

/// Section 5, rule 17: a check box paints its box, 14 px with a 1 px
/// border in this host's look:
/// off, in its edge colour and empty; on, filled, with its check mark on
/// the fill, in the mark's colour.
#[test]
fn a_check_box_paints_its_box_and_its_mark_when_on() {
    let segments = |painted: &[Painted]| {
        painted
            .iter()
            .filter_map(|piece| match piece {
                Painted::Segment(segment) => Some(*segment),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let on = painted(
        Element::checkbox("Follow", STYLE, true, crate::MarkSize { size: 14.0, gap: 6.0 }).key("follow"),
        Point::ORIGIN,
    );
    let boxes = quads(&on);
    assert_eq!(boxes[0].rect.size(), Size::new(14.0, 14.0));
    assert_eq!(
        (boxes[0].fill, boxes[0].border, boxes[0].border_width),
        (PANEL.check.fill, PANEL.check.fill, 1.0)
    );
    let marks = segments(&on);
    assert_eq!(marks.len(), 2, "a tick of two strokes");
    assert!(marks.iter().all(|mark| mark.colour == PANEL.check.mark));
    let off = painted(
        Element::checkbox("Follow", STYLE, false, crate::MarkSize { size: 14.0, gap: 6.0 }).key("follow"),
        Point::ORIGIN,
    );
    assert!(segments(&off).is_empty(), "no mark when off");
    let off = quads(&off);
    assert_eq!(
        (off[0].fill, off[0].border, off[0].border_width),
        (Color::TRANSPARENT, PANEL.check.edge, 1.0)
    );
}

/// What `root` paints in `style`, laid out as [`painted`] lays it out.
fn painted_in(root: Element, style: &PanelStyle) -> Vec<Painted> {
    let layout = lay_out(root, 200.0, 100.0);
    let mut recorder = Recorder::default();
    layout.paint(
        Point::ORIGIN,
        rect(0.0, 0.0, 1000.0, 1000.0),
        &mut recorder,
        style,
        None,
        &mut crate::custom::NoCustoms,
    );
    recorder.painted
}

/// A check box takes every size from its host: the box's size from the
/// `MarkSize` it is built with, and the box's edge, its radius, and the
/// tick's stroke from the panel style, so the runtime holds no size of its
/// own (visual-system.md, The literal rule).
#[test]
fn a_check_box_takes_its_hosts_sizes() {
    let mark = crate::MarkSize { size: 18.0, gap: 4.0 };
    let mut style = PANEL;
    style.check.border = 2.5;
    style.check.radius = 3.0;
    style.check.stroke = 3.5;
    let off = painted_in(Element::checkbox("Follow", STYLE, false, mark).key("follow"), &style);
    let boxes = quads(&off);
    assert_eq!(boxes[0].rect.size(), Size::new(18.0, 18.0));
    assert_eq!((boxes[0].border_width, boxes[0].radius), (2.5, 3.0));
    let on = painted_in(Element::checkbox("Follow", STYLE, true, mark).key("follow"), &style);
    assert!(
        on.iter()
            .any(|piece| matches!(piece, Painted::Segment(s) if s.width == 3.5))
    );
}

/// Section 5, rule 18: a select paints its box from its style, its label,
/// and the mark that says it opens: two strokes in the mark's colour.
#[test]
fn a_select_paints_its_box_label_and_mark() {
    let style = crate::select::tests::SELECT;
    let options = vec!["48 kHz".to_string(), "96 kHz".to_string()];
    let select = Element::select(crate::Select::new("Rate", options, Some(1), style)).key("rate");
    let painted = painted(Element::column([select]).width(Length::FILL), Point::ORIGIN);
    let boxes = quads(&painted);
    assert_eq!((boxes[0].fill, boxes[0].border), (style.background, style.border));
    assert!(
        painted.iter().any(|piece| piece.as_text() == Some("96 kHz")),
        "{painted:?}"
    );
    let marks: Vec<_> = painted
        .iter()
        .filter_map(|piece| match piece {
            Painted::Segment(segment) => Some(segment.colour),
            _ => None,
        })
        .collect();
    assert_eq!(marks, [style.mark, style.mark]);
}

/// Section 5, rule 16: a slider's ghost mark is a hollow 10 px ring in
/// the text colour, where the thumb would be at its position, over the
/// thumb; a slider with none paints no ring.
#[test]
fn a_slider_paints_its_ghost_mark_where_the_thumb_would_be() {
    let shown = |ghost| {
        let element = slider(
            crate::Slider::new(
                0.25,
                crate::SliderLook {
                    thumb: 14.0,
                    target: 24.0,
                    track: 4.0,
                    ghost: 10.0,
                    ghost_border: 1.5,
                },
            )
            .ghost(ghost),
            "level",
        );
        painted(Element::column([element]).width(Length::FILL), Point::ORIGIN)
    };
    let plain = quads(&shown(None));
    let marked = quads(&shown(Some(0.75)));
    assert_eq!(marked.len(), plain.len() + 1, "one ring more");
    let ring = marked.last().expect("the ring is painted last");
    assert_eq!(ring.fill, Color::TRANSPARENT);
    assert_eq!((ring.border, ring.border_width), (PANEL.text, 1.5));
    assert_eq!(ring.rect.size(), Size::new(10.0, 10.0));
    // The thumb's centre travels from 7 to 193: at 0.75 it is at 146.5.
    assert!((ring.rect.x + 5.0 - 146.5).abs() < 1e-3, "{:?}", ring.rect);
}

/// A text made from pieces and kept on one line paints each piece's look,
/// a bold word and the plain words after it, as one run that does not
/// wrap, so a box narrower than it cuts it as a plain text is cut.
#[test]
fn a_one_line_rich_text_paints_its_bold_run_unwrapped() {
    let line = Element::rich(
        [
            crate::Inline::new("Error:").bold(),
            crate::Inline::new(" the patch did not save"),
        ],
        STYLE,
    )
    .rich_line();
    let painted = painted(Element::column([line]).width(Length::FILL), Point::ORIGIN);
    let (text, spans, run) = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Spans { text, spans, run } => Some((text.clone(), spans.clone(), *run)),
            _ => None,
        })
        .expect("a run of spans");
    assert_eq!(text, "Error: the patch did not save");
    assert!(!run.wrap, "one line");
    assert_eq!(spans[0].len, "Error:".len());
    assert_eq!(spans[0].weight, kudelma_ui_core::Weight::Bold);
    assert_eq!(spans[1].weight, kudelma_ui_core::Weight::Regular);
}

/// An icon element paints its icon over its laid-out square, in its look,
/// and has no node: it is decorative, the word beside it read instead
/// (ui-layer.md, section 8, rule 11).
#[test]
fn an_icon_element_paints_its_icon_in_its_square() {
    let look = crate::IconLook {
        icon: crate::paint::VectorIcon {
            stroke: "M2 8H14",
            fill: "",
        },
        grid: 16.0,
        stroke: 1.5,
        colour: Color::rgb(0.8, 0.8, 0.8),
    };
    let icon = Element::icon(look, 12.0).key("icon");
    assert!(icon.access.is_none(), "no node of its own");
    let row = Element::row([icon, Element::text("Sources", STYLE)]).spacing(4.0);
    let painted = painted(row, Point::ORIGIN);
    let run = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Icon(run) => Some(*run),
            _ => None,
        })
        .expect("the icon is painted");
    assert_eq!(run.rect, rect(0.0, 0.0, 12.0, 12.0));
    assert_eq!(
        (run.icon, run.grid, run.stroke, run.colour),
        (look.icon, 16.0, 1.5, look.colour)
    );
}

/// A row too narrow for its icon and its words shrinks the words, never
/// the icon or a drawing: both are rasterised from their width, so they
/// keep their size as their least.
#[test]
fn a_tight_row_keeps_an_icon_and_a_drawing_at_their_size() {
    let look = crate::IconLook {
        icon: crate::paint::VectorIcon {
            stroke: "M2 8H14",
            fill: "",
        },
        grid: 16.0,
        stroke: 1.5,
        colour: Color::rgb(0.8, 0.8, 0.8),
    };
    let mark = crate::paint::Quad::filled(rect(0.0, 0.0, 12.0, 12.0), Color::WHITE, 1.0);
    let words = "Filters and effects, a long family word that cannot fit";
    let row = Element::row([
        Element::icon(look, 12.0).key("icon"),
        Element::drawing(vec![mark], 12.0, 12.0).key("jack"),
        Element::text(words, STYLE),
    ])
    .width(Length::Fixed(30.0));
    let painted = painted(row, Point::ORIGIN);
    let run = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Icon(run) => Some(*run),
            _ => None,
        })
        .expect("the icon is painted");
    assert_eq!(run.rect.size(), Size::new(12.0, 12.0));
    let quad = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Quad(quad) if quad.fill == Color::WHITE => Some(*quad),
            _ => None,
        })
        .expect("the drawing is painted");
    assert_eq!(quad.rect, rect(12.0, 0.0, 12.0, 12.0));
}

/// A drawing paints the host's boxes from its own top left corner, each
/// turned as it says, and has no node.
#[test]
fn a_drawing_paints_its_boxes_from_its_corner() {
    let diamond = crate::paint::Quad::filled(rect(2.0, 2.0, 8.0, 8.0), Color::WHITE, 1.0).turned(0.5);
    let drawing = Element::drawing(vec![diamond], 12.0, 12.0).key("jack");
    assert!(drawing.access.is_none(), "no node of its own");
    let row = Element::row([Element::space(Length::Fixed(20.0), Length::Fixed(12.0)), drawing]);
    let painted = painted(row, Point::ORIGIN);
    let quad = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Quad(quad) if quad.fill == Color::WHITE => Some(*quad),
            _ => None,
        })
        .expect("the box is painted");
    assert_eq!(quad.rect, rect(22.0, 2.0, 8.0, 8.0), "placed from the drawing's corner");
    assert_eq!(quad.angle, 0.5, "turned as it says");
}

/// A menu mark shows only what is on, in the colour it is given: a dot
/// for a chosen radio, a tick for a checked item, and nothing at all for
/// one that is off, though it keeps its room.
#[test]
fn a_menu_mark_shows_only_what_is_on() {
    let colour = Color::rgb(0.9, 0.9, 0.9);
    let marks = |radio: bool, on: bool| painted(Element::menu_mark(radio, on, colour, 12.0), Point::new(0.0, 0.0));
    let dot = marks(true, true);
    assert!(
        matches!(dot.as_slice(), [Painted::Quad(quad)] if quad.fill == colour && quad.rect.width == PANEL.dot),
        "{dot:?}"
    );
    let tick = marks(false, true);
    assert!(
        tick.len() == 2
            && tick
                .iter()
                .all(|paint| matches!(paint, Painted::Segment(line) if line.colour == colour)),
        "{tick:?}"
    );
    assert!(marks(true, false).is_empty(), "an off radio draws nothing");
    assert!(marks(false, false).is_empty(), "an off check draws nothing");
    let room = lay_out(
        Element::row([Element::menu_mark(false, false, colour, 12.0)]),
        200.0,
        100.0,
    );
    assert_eq!(room.records()[1].bounds.width, 12.0, "but keeps its room");
}

/// A line cut in the middle keeps as many letters as fit, from both ends,
/// the end a letter longer where they cannot be even; it is whole when it
/// fits, and "…" alone when nothing more does. Each letter here is 8 wide.
#[test]
fn a_line_is_cut_in_its_middle_to_fit() {
    let mut recorder = Recorder::default();
    let cut = |width: f32, recorder: &mut Recorder| crate::draw::cut_middle("abcdefghij", STYLE, width, recorder);
    assert_eq!(cut(80.0, &mut recorder), "abcdefghij", "it fits whole");
    assert_eq!(cut(40.0, &mut recorder), "ab…ij", "five letters' room: four kept");
    assert_eq!(cut(48.0, &mut recorder), "ab…hij", "the end keeps the odd letter");
    assert_eq!(cut(8.0, &mut recorder), "…", "the mark alone");
    assert_eq!(cut(0.0, &mut recorder), "…", "and with no room");
}

/// A text cut in the middle never widens what holds it: in a window 200
/// wide, a line 400 wide is cut to the window and painted that way.
#[test]
fn a_cut_line_never_widens_its_holder() {
    let words = "a/very/long/folder/name/that/goes/on/and/on/x.ron";
    let root = Element::column([Element::text(words, STYLE).cut_middle().key("path")]).width(Length::FILL);
    let layout = lay_out(root, 200.0, 100.0);
    assert!(layout.size().width <= 200.0, "{:?}", layout.size());
    let mut recorder = Recorder::default();
    layout.paint(
        Point::new(0.0, 0.0),
        rect(0.0, 0.0, 1000.0, 1000.0),
        &mut recorder,
        &PANEL,
        None,
        &mut crate::custom::NoCustoms,
    );
    let shown: Vec<_> = recorder
        .painted
        .iter()
        .filter_map(|paint| match paint {
            Painted::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].contains('…') && shown[0].ends_with("x.ron") && shown[0].starts_with("a/very"),
        "{shown:?}"
    );
    assert!(shown[0].chars().count() as f32 * 8.0 <= 200.0, "{shown:?}");
}

/// The top of the first box and of the first text that `button` paints,
/// with the press `pressed` (a key under the panel `p`) held over it.
fn tops(button: Element, pressed: Option<&str>) -> (f32, f32) {
    let layout = lay_out(button, 200.0, 100.0);
    let fields = crate::field::Fields::default();
    let pressed = pressed.map(crate::layout::tests::id);
    let state = crate::draw::PaintState {
        fields: &fields,
        focus: None,
        hovered: pressed.as_ref(),
        pressed: pressed.as_ref(),
        scale: 1.0,
        live: &crate::live::LiveValues::default(),
    };
    let mut recorder = Recorder::default();
    layout.paint(
        Point::ORIGIN,
        rect(0.0, 0.0, 1000.0, 1000.0),
        &mut recorder,
        &PANEL,
        Some(&state),
        &mut crate::custom::NoCustoms,
    );
    let quad = recorder.painted.iter().find_map(|painted| match painted {
        Painted::Quad(quad) => Some(quad.rect.y),
        _ => None,
    });
    let text = recorder.painted.iter().find_map(|painted| match painted {
        Painted::Text { run, .. } => Some(run.anchor.y),
        _ => None,
    });
    (quad.expect("a box"), text.expect("a text"))
}

/// A body pressed in carries its label down with it by its sink, so the
/// label stays centred in the sunk body; the box itself does not move. A
/// lit button, sunk in every state, has its label down at rest too
/// (visual-system.md, Button roles).
#[test]
fn a_sunk_body_carries_its_label_down() {
    let sink = 3.0;
    let mut pressing = looks();
    pressing.pressed.relief = crate::paint::Relief::sunk(sink);
    let button = |looks| button_with_looks(false).looks(looks);
    let (box_up, text_up) = tops(button(pressing), None);
    let (box_down, text_down) = tops(button(pressing), Some("b"));
    assert_eq!(box_down, box_up, "the box stays");
    assert_eq!(text_down, text_up + sink, "the label drops by the sink");
    let mut lit = pressing;
    lit.normal.relief = crate::paint::Relief::sunk(sink);
    let (_, text_lit) = tops(button(lit), None);
    assert_eq!(text_lit, text_up + sink, "a lit label sits down at rest");
}

/// An icon button's icon drops with its body too, as the Sidebar button's
/// does while it is pressed.
#[test]
fn a_sunk_body_carries_its_icon_down() {
    let mut pressing = looks();
    pressing.pressed.relief = crate::paint::Relief::sunk(3.0);
    let icon_top = |pressed: Option<&str>| {
        let button = Element::row([Element::icon(crate::icon::sample(), 16.0)])
            .key("b")
            .looks(pressing)
            .access(crate::access::Access::new(crate::access::Role::Button, "b").action(crate::access::Action::Click));
        let layout = lay_out(button, 200.0, 100.0);
        let fields = crate::field::Fields::default();
        let pressed = pressed.map(crate::layout::tests::id);
        let state = crate::draw::PaintState {
            fields: &fields,
            focus: None,
            hovered: pressed.as_ref(),
            pressed: pressed.as_ref(),
            scale: 1.0,
            live: &crate::live::LiveValues::default(),
        };
        let mut recorder = Recorder::default();
        layout.paint(
            Point::ORIGIN,
            rect(0.0, 0.0, 1000.0, 1000.0),
            &mut recorder,
            &PANEL,
            Some(&state),
            &mut crate::custom::NoCustoms,
        );
        recorder
            .painted
            .iter()
            .find_map(|painted| match painted {
                Painted::Icon(icon) => Some(icon.rect.y),
                _ => None,
            })
            .expect("an icon")
    };
    assert_eq!(icon_top(Some("b")), icon_top(None) + 3.0);
}

/// A body that rests sunk, as a select's well does, keeps its label where
/// it is in every state: only a sink below its rest drops the label, so
/// the value in a select does not sit low (visual-system.md, Selects and
/// fields).
#[test]
fn a_body_that_rests_sunk_keeps_its_label() {
    let sink = 3.0;
    let mut sunk = looks();
    for state in [&mut sunk.normal, &mut sunk.hovered, &mut sunk.pressed, &mut sunk.off] {
        state.relief = crate::paint::Relief::sunk(sink);
    }
    let resting = || {
        button_with_looks(false)
            .looks(sunk)
            .relief(crate::paint::Relief::sunk(sink))
    };
    let (_, text_flat) = tops(button_with_looks(false), None);
    let (_, text_rest) = tops(resting(), None);
    let (_, text_held) = tops(resting(), Some("b"));
    assert_eq!(text_rest, text_flat, "the label stays at rest");
    assert_eq!(text_held, text_flat, "and while held");
}

/// A select with a hover fill draws its well in it under the pointer, and
/// keeps its sunk relief and its resting fill otherwise.
#[test]
fn a_select_lightens_its_well_under_the_pointer() {
    let mut style = crate::select::tests::SELECT;
    let well = Color::rgb(0.1, 0.1, 0.1);
    let lighter = Color::rgb(0.15, 0.15, 0.15);
    style.background = well;
    style.hovered = Some(lighter);
    style.relief = crate::paint::Relief::sunk(3.0);
    let select = || {
        Element::select(crate::select::Select::new(
            "Rate",
            vec!["One".into(), "Two".into()],
            Some(0),
            style,
        ))
        .key("b")
    };
    let first_quad = |over: Option<&str>| {
        let layout = lay_out(select(), 200.0, 100.0);
        let fields = crate::field::Fields::default();
        let over = over.map(crate::layout::tests::id);
        let state = crate::draw::PaintState {
            fields: &fields,
            focus: None,
            hovered: over.as_ref(),
            pressed: None,
            scale: 1.0,
            live: &crate::live::LiveValues::default(),
        };
        let mut recorder = Recorder::default();
        layout.paint(
            Point::ORIGIN,
            rect(0.0, 0.0, 1000.0, 1000.0),
            &mut recorder,
            &PANEL,
            Some(&state),
            &mut crate::custom::NoCustoms,
        );
        recorder
            .painted
            .iter()
            .find_map(|painted| match painted {
                Painted::Quad(quad) => Some(*quad),
                _ => None,
            })
            .expect("the well")
    };
    let rest = first_quad(None);
    assert_eq!(rest.fill, well);
    assert_eq!(rest.relief, crate::paint::Relief::sunk(3.0));
    let hovered = first_quad(Some("b"));
    assert_eq!(hovered.fill, lighter);
    assert_eq!(hovered.relief, crate::paint::Relief::sunk(3.0));
}
