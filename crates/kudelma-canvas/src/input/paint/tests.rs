//! Tests for what the canvas paints above its GPU shapes, with a painter
//! that records each piece in order and a measure with fixed widths.

use super::*;
use crate::scene::{HoverText, ModuleView, PanelView, PortShape, PortView, WidgetView};
use crate::{Camera, WidgetValue};
use kudelma_ui::paint::testing::{Painted, Recorder};
use kudelma_ui_core::{Code, Event, Key, KeyEvent, Modifiers, PointerButton, PointerEvent};

/// The canvas's place in the tests: not at the window's corner, so a
/// missing offset shows.
const BOUNDS: Rect = Rect {
    x: 100.0,
    y: 50.0,
    width: 800.0,
    height: 600.0,
};

/// A widget with a label and a one-sentence description.
fn widget(kind: WidgetViewKind, label: &str) -> WidgetView {
    WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x: 0,
        y: 0,
        label: label.into(),
        hover: HoverText {
            description: "What it does.".into(),
            ..HoverText::default()
        },
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    }
}

/// One module titled "Osc" with one port on each side and the widgets
/// given.
fn scene(widgets: Vec<WidgetView>) -> Scene {
    scene_with_ports(widgets, HoverText::default())
}

/// The same module, its ports' hover text `hover`.
fn scene_with_ports(widgets: Vec<WidgetView>, hover: HoverText) -> Scene {
    scene_with_ports_at(widgets, hover, Point::new(40.0, 40.0))
}

/// The same module at `position`, with no port hover text.
fn scene_at(widgets: Vec<WidgetView>, position: Point) -> Scene {
    scene_with_ports_at(widgets, HoverText::default(), position)
}

/// The module with its ports' hover text `hover`, at `position`.
fn scene_with_ports_at(widgets: Vec<WidgetView>, hover: HoverText, position: Point) -> Scene {
    let port = |label: &str| PortView {
        label: label.into(),
        hover: hover.clone(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
    };
    Scene::new(
        vec![ModuleView {
            size: None,
            unknown: false,
            voices: 1,
            id: 1,
            title: "Osc".into(),
            hover: HoverText::default(),
            icon: None,
            position,
            inputs: vec![port("in")],
            outputs: vec![port("out")],
            panel: PanelView {
                width: 6,
                height: 3,
                widgets,
                ..PanelView::default()
            },
        }],
        Vec::new(),
    )
}

/// What the canvas paints in this state.
fn painted(model: &CanvasModel<'_>, input: &CanvasInput) -> Recorder {
    let mut recorder = Recorder::default();
    input.paint(model, BOUNDS, &mut recorder);
    recorder
}

/// Sends one event with the pointer at `at`, a world point at zoom 1.
fn send(model: &CanvasModel<'_>, input: &mut CanvasInput, event: Event, at: Point) {
    let moment = Moment {
        pointer: Some(Point::new(BOUNDS.x + at.x, BOUNDS.y + at.y)),
        bounds: BOUNDS,
        now: Instant::now(),
    };
    let _ = input.handle(model, &event, moment);
}

/// A key press that types `text`.
fn typed(key: Key, text: &str) -> Event {
    Event::Key(KeyEvent::Pressed {
        key,
        modifiers: Modifiers::NONE,
        repeat: false,
        text: Some(text.into()),
        code: Code::Other,
    })
}

/// The canvas held still at zoom 1 with the origin at its corner.
fn still(model: &CanvasModel<'_>, still: Still) -> CanvasInput {
    CanvasInput::still(model, still, Instant::now())
}

/// The kinds of what was painted from `from` on, as one letter each:
/// `B`egin, `Q`uad, `S`egment, shadow (`D`), `T`ext, `I`con, `E`nd.
fn kinds(recorder: &Recorder, from: usize) -> String {
    recorder.painted[from..]
        .iter()
        .map(|piece| match piece {
            Painted::Begin(_) => 'B',
            Painted::Quad(_) => 'Q',
            Painted::Segment(_) => 'S',
            Painted::Shadow(_) => 'D',
            Painted::Text { .. } | Painted::Spans { .. } => 'T',
            Painted::Icon(_) => 'I',
            Painted::End => 'E',
        })
        .collect()
}

/// A panel alone paints its controls' captions, and no title and no port.
#[test]
fn a_panel_alone_paints_its_captions_only() {
    let canvas = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let panel = Scene::panel(canvas.modules()[0].clone());
    let none = BTreeSet::new();
    let model = CanvasModel::new(&panel, &none);
    let recorder = painted(&model, &still(&model, Still::default()));
    assert_eq!(recorder.texts(), ["gain"]);
}

/// Close up, a tile paints its title, its port labels, and its control
/// captions, with no box and no layer, each run clipped to the tile and
/// placed by the canvas's offset in the window.
#[test]
fn a_tile_paints_its_title_ports_and_captions() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let recorder = painted(&model, &still(&model, Still::default()));
    let texts = recorder.texts();
    assert_eq!(texts[0], "Osc", "the title is first");
    for text in ["in", "out", "gain"] {
        assert!(texts.contains(&text), "{text} in {texts:?}");
    }
    assert_eq!(kinds(&recorder, 0), "T".repeat(texts.len()));

    let tile = scene.module(1).unwrap().bounds();
    let on_screen = Rect::new(Point::new(BOUNDS.x + tile.x, BOUNDS.y + tile.y), tile.size());
    for piece in &recorder.painted {
        let Painted::Text { run, .. } = piece else {
            panic!("only text");
        };
        assert_eq!(run.clip, on_screen);
        assert!(on_screen.expand(1.0).contains(run.anchor), "{run:?}");
        assert!(!run.wrap);
        assert_eq!(run.vertical, Vertical::Center);
    }
}

/// Zoomed out until the title is too small to read, the canvas paints no
/// text. A little closer, at the header-and-jacks step, titles show and
/// labels do not. At Reduced, labels show too.
#[test]
fn text_too_small_to_read_is_not_painted() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let at = |zoom| {
        let input = still(
            &model,
            Still {
                camera: Camera {
                    origin: Point::ORIGIN,
                    zoom,
                },
                ..Still::default()
            },
        );
        painted(&model, &input)
            .texts()
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert!(at(0.2).is_empty());
    assert_eq!(at(0.5), ["Osc"]);
    assert!(at(0.7).len() > 1, "{:?}", at(0.7));
}

/// A knob with keyboard focus shows its value where its caption was, in
/// the full text colour.
#[test]
fn a_focused_knob_paints_its_value_for_its_caption() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.5,
            text: "-6.0 dB".into(),
            ..WidgetValue::default()
        },
    );
    let model = CanvasModel::new(&scene, &selected).values(&values);
    let input = still(
        &model,
        Still {
            focus: Some((1, 0)),
            ..Still::default()
        },
    );
    let recorder = painted(&model, &input);
    let texts = recorder.texts();
    assert!(texts.contains(&"-6.0 dB") && !texts.contains(&"gain"), "{texts:?}");
    let value = recorder
        .painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { text, run } if text == "-6.0 dB" => Some(run),
            _ => None,
        })
        .unwrap();
    assert_eq!(value.colour, model.style.surfaces.text);
}

/// A focused knob that went inert, such as one bound to a slot whose part
/// was just removed, keeps its caption: it shows no value
/// (sub-patches.md, Empty slots).
#[test]
fn a_focused_inert_knob_keeps_its_caption() {
    let mut knob = widget(WidgetViewKind::Knob { steps: 0 }, "gain");
    knob.inert = true;
    let scene = scene(vec![knob]);
    let selected = BTreeSet::from([1]);
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            text: "-6.0 dB".into(),
            dimmed: true,
            ..WidgetValue::default()
        },
    );
    let model = CanvasModel::new(&scene, &selected).values(&values);
    let input = still(
        &model,
        Still {
            focus: Some((1, 0)),
            ..Still::default()
        },
    );
    let recorder = painted(&model, &input);
    let texts = recorder.texts();
    assert!(texts.contains(&"gain") && !texts.contains(&"-6.0 dB"), "{texts:?}");
}

/// An open choice list is one layer after all tile text: its box, the
/// highlight under the highlighted row, then each row's text, with a check
/// mark on the chosen one. The rows need full shaping for the mark.
#[test]
fn an_open_choice_list_paints_in_its_own_layer_over_the_tile_text() {
    let scene = scene(vec![widget(
        WidgetViewKind::Select {
            name: crate::NameSide::Above,
            app: None,
            options: vec!["ADSR".into(), "AD".into()],
        },
        "shape",
    )]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let mut input = still(&model, Still::default());
    let tile_text = painted(&model, &input).painted.len();
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    send(
        &model,
        &mut input,
        Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        centre,
    );
    send(
        &model,
        &mut input,
        Event::Pointer(PointerEvent::Released(PointerButton::Left)),
        centre,
    );

    let recorder = painted(&model, &input);
    assert_eq!(kinds(&recorder, 0)[..tile_text], "T".repeat(tile_text));
    assert_eq!(
        kinds(&recorder, tile_text),
        "BQQTTTE",
        "box, highlight, check mark, two names"
    );
    assert_eq!(recorder.painted[tile_text], Painted::Begin(BOUNDS));
    let rows: Vec<_> = recorder.painted[tile_text..]
        .iter()
        .filter_map(Painted::as_text)
        .collect();
    assert_eq!(rows, ["✓", "ADSR", "AD"]);
    let left = |at: usize| match &recorder.painted[tile_text + at] {
        Painted::Text { run, .. } => run.anchor.x,
        _ => panic!("a text"),
    };
    assert_eq!(left(4), left(5), "both names start at one place");
    assert!(left(3) < left(4), "the check mark has its own column");
    let Painted::Quad(highlight) = &recorder.painted[tile_text + 2] else {
        panic!("the highlight follows the box");
    };
    assert_eq!(highlight.border, kudelma_style::DARK.surfaces.control_edge);
    let Painted::Quad(list) = &recorder.painted[tile_text + 1] else {
        panic!("the box is first in the layer");
    };
    assert_eq!(list.border_width, 1.0);
    assert!(BOUNDS.contains(list.rect.position()), "placed by the canvas's offset");
    let Painted::Text { run, .. } = &recorder.painted[tile_text + 3] else {
        panic!("a row");
    };
    assert_eq!(run.clip, BOUNDS);
}

/// An open typed field is one layer: its box, its text, then the caret
/// after the text as the measure sizes it. Bad text gets a thicker outline
/// and a second box with the reason, after the caret.
#[test]
fn a_typed_field_paints_its_box_text_caret_and_reason_in_order() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected)
        .typed_check(|_, _, text| text.parse::<f32>().map(|_| ()).map_err(|_| "Not a number".to_string()));
    let mut input = still(
        &model,
        Still {
            focus: Some((1, 0)),
            ..Still::default()
        },
    );
    let tile_text = painted(&model, &input).painted.len();
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    send(&model, &mut input, typed(Key::Character('5'), "5"), centre);
    send(&model, &mut input, typed(Key::Character('0'), "0"), centre);

    let recorder = painted(&model, &input);
    assert_eq!(kinds(&recorder, tile_text), "BQTQE", "box, text, caret");
    let layer = &recorder.painted[tile_text..];
    let (Painted::Quad(field), Painted::Text { text, run }, Painted::Quad(caret)) = (&layer[1], &layer[2], &layer[3])
    else {
        panic!("box, text, caret");
    };
    assert_eq!(text, "50");
    assert_eq!(field.border_width, 1.0);
    assert_eq!(run.clip.x, field.rect.x + FIELD_PADDING_PX);
    assert_eq!(run.clip.width, field.rect.width - 2.0 * FIELD_PADDING_PX);
    // Two characters, each half of the field's text size wide.
    assert_eq!(caret.rect.x, run.anchor.x + FIELD_TEXT_PX);
    assert_eq!(caret.rect.width, 1.0);

    send(&model, &mut input, typed(Key::Character('x'), "x"), centre);
    let recorder = painted(&model, &input);
    assert_eq!(kinds(&recorder, tile_text), "BQTQQTE", "then the reason's box and text");
    let layer = &recorder.painted[tile_text..];
    let (Painted::Quad(field), Painted::Quad(reason)) = (&layer[1], &layer[4]) else {
        panic!("the field and the reason's box");
    };
    assert_eq!(field.border_width, 2.0);
    assert_eq!(field.border, model.style.roles.warning);
    assert_eq!(layer[5].as_text(), Some("Not a number"));
    assert!(reason.rect.y > field.rect.y, "the reason is under the field");
}

/// A field opened with its value selected paints the selection behind the
/// text and no caret.
#[test]
fn a_selected_field_paints_its_selection_under_the_text() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.5,
            text: "1.00".into(),
            ..WidgetValue::default()
        },
    );
    let model = CanvasModel::new(&scene, &selected).values(&values);
    let mut input = still(
        &model,
        Still {
            focus: Some((1, 0)),
            ..Still::default()
        },
    );
    let tile_text = painted(&model, &input).painted.len();
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let enter = Event::Key(KeyEvent::Pressed {
        key: Key::Enter,
        modifiers: Modifiers::NONE,
        repeat: false,
        text: None,
        code: Code::Other,
    });
    send(&model, &mut input, enter, centre);

    let recorder = painted(&model, &input);
    assert_eq!(kinds(&recorder, tile_text), "BQQTE", "box, selection, text");
    let layer = &recorder.painted[tile_text..];
    let (Painted::Quad(selection), Painted::Text { text, run }) = (&layer[2], &layer[3]) else {
        panic!("selection, then text");
    };
    assert_eq!(text, "1.00");
    // Four characters at half the text size, and one pixel on each side.
    assert_eq!(selection.rect.width, 2.0 * FIELD_TEXT_PX + 2.0);
    assert_eq!(selection.rect.x, run.anchor.x - 1.0);
}

/// Hover text is one layer: its box, then the label, then the description,
/// each wrapped to the box and anchored at its top, one under the other.
#[test]
fn hover_text_paints_its_box_then_its_lines_top_down() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let input = still(
        &model,
        Still {
            pointer: Some(centre),
            hover_text: true,
            ..Still::default()
        },
    );
    let recorder = painted(&model, &input);
    let start = recorder
        .painted
        .iter()
        .position(|piece| matches!(piece, Painted::Begin(_)))
        .expect("hover text opens a layer");
    assert_eq!(kinds(&recorder, start), "BQTTTE");
    assert!(matches!(&recorder.painted[start + 4], Painted::Text { text, .. } if text == "Enter to type a value"));
    let layer = &recorder.painted[start..];
    let (
        Painted::Quad(frame),
        Painted::Text {
            text: label,
            run: first,
        },
        Painted::Text {
            text: about,
            run: second,
        },
    ) = (&layer[1], &layer[2], &layer[3])
    else {
        panic!("box, label, description");
    };
    assert_eq!((label.as_str(), about.as_str()), ("gain", "What it does."));
    assert!(first.wrap && second.wrap);
    assert_eq!(first.vertical, Vertical::Top);
    assert_eq!(first.style.weight, Weight::Regular);
    assert_eq!(first.anchor.x, frame.rect.x + kudelma_style::DARK.canvas.hover.padding);
    assert_eq!(first.anchor.y, frame.rect.y + kudelma_style::DARK.canvas.hover.padding);
    assert!(second.anchor.y >= first.anchor.y + first.bounds.height);
    assert!(
        frame.rect.x >= BOUNDS.x && frame.rect.y >= BOUNDS.y,
        "inside the canvas"
    );
}

/// A port's hover text says what it carries and whether it is connected,
/// in the text colour, under its description (visual-system.md, Jacks).
#[test]
fn a_ports_hover_text_paints_its_connection_line() {
    let words = "Audio output. Not connected.";
    let scene = scene_with_ports(
        Vec::new(),
        HoverText {
            description: "What it gives.".into(),
            connection: Some(words.into()),
            ..HoverText::default()
        },
    );
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let out = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    let input = still(
        &model,
        Still {
            pointer: scene.port_position(out),
            hover_text: true,
            ..Still::default()
        },
    );
    let recorder = painted(&model, &input);
    let start = recorder
        .painted
        .iter()
        .position(|piece| matches!(piece, Painted::Begin(_)))
        .expect("hover text opens a layer");
    let lines: Vec<_> = recorder.painted[start..]
        .iter()
        .filter_map(|piece| match piece {
            Painted::Text { text, run } => Some((text.as_str(), run.colour)),
            _ => None,
        })
        .collect();
    let description = lines.iter().position(|(text, _)| *text == "What it gives.");
    let connection = lines.iter().position(|(text, _)| *text == words);
    assert!(
        description.is_some() && connection > description,
        "the connection line under the description: {lines:?}"
    );
    assert_eq!(lines[connection.unwrap()].1, kudelma_style::DARK.surfaces.text);
}

/// Long input moves the text left and keeps the caret in the field.
#[test]
fn the_typed_field_scrolls_to_the_caret() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let mut input = still(
        &model,
        Still {
            focus: Some((1, 0)),
            ..Still::default()
        },
    );
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    send(&model, &mut input, typed(Key::Character('1'), &"1".repeat(35)), centre);
    let recorder = painted(&model, &input);
    let layer = recorder
        .painted
        .iter()
        .position(|piece| matches!(piece, Painted::Begin(_)))
        .unwrap();
    let (Painted::Text { run, .. }, Painted::Quad(caret)) =
        (&recorder.painted[layer + 2], &recorder.painted[layer + 3])
    else {
        panic!("text and caret")
    };
    assert!(run.anchor.x < run.clip.x);
    assert!(caret.rect.x >= run.clip.x);
    assert!(caret.rect.x + caret.rect.width <= run.clip.x + run.clip.width);
}

/// With a choice list open, hover text is not painted.
#[test]
fn an_open_list_hides_hover_text() {
    let scene = scene(vec![widget(
        WidgetViewKind::Select {
            name: crate::NameSide::Above,
            app: None,
            options: vec!["ADSR".into(), "AD".into()],
        },
        "shape",
    )]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let mut input = still(
        &model,
        Still {
            pointer: Some(centre),
            hover_text: true,
            ..Still::default()
        },
    );
    send(
        &model,
        &mut input,
        Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        centre,
    );
    send(
        &model,
        &mut input,
        Event::Pointer(PointerEvent::Released(PointerButton::Left)),
        centre,
    );
    let recorder = painted(&model, &input);
    let layers = recorder
        .painted
        .iter()
        .filter(|piece| matches!(piece, Painted::Begin(_)))
        .count();
    assert_eq!(layers, 1, "only the list");
}

/// The canvas's own painter sets an open field's text and measures it
/// between pieces of one layer. It borrows its text only inside each call,
/// so painting the field, its caret, and its reason never finds the text
/// already borrowed (a `RefCell` panic in a debug build).
#[test]
fn the_canvas_painter_measures_inside_a_layer_without_a_borrow_clash() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected)
        .typed_check(|_, _, text| text.parse::<f32>().map(|_| ()).map_err(|_| "Not a number".to_string()));
    let mut input = still(
        &model,
        Still {
            focus: Some((1, 0)),
            ..Still::default()
        },
    );
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    send(&model, &mut input, typed(Key::Character('x'), "x"), centre);

    let text = std::cell::RefCell::new(kudelma_ui::paint::Typesetter::new());
    let mut list = kudelma_ui::paint::PaintList::new(BOUNDS);
    input.paint(
        &model,
        BOUNDS,
        &mut kudelma_ui::paint::ListPainter::new(&text, &mut list),
    );
    assert!(!list.is_empty());
    // The text is free again once painting ends.
    assert!(text.try_borrow_mut().is_ok());
}

/// A tile's family icon is painted before its name, in the icon colour,
/// with the 1.5 px stroke at every zoom; while it is at least
/// `canvas.detail.icon` across on screen, and not below, whatever the
/// title does (visual-system.md, Family icons; criterion 956's own edge).
#[test]
fn the_header_icon_shows_before_the_name_down_to_its_edge() {
    let style = kudelma_style::DARK;
    let mut scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let module = scene.modules()[0].clone();
    scene = Scene::new(
        vec![ModuleView {
            icon: Some("sources"),
            ..module
        }],
        Vec::new(),
    );
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let at = |zoom: f32| {
        let input = still(
            &model,
            Still {
                camera: Camera {
                    origin: Point::ORIGIN,
                    zoom,
                },
                ..Still::default()
            },
        );
        painted(&model, &input)
    };
    let edge = style.canvas.detail.icon / style.icons.header;
    let close = at(1.0);
    let icons: Vec<_> = close
        .painted
        .iter()
        .filter_map(|piece| match piece {
            Painted::Icon(run) => Some(*run),
            _ => None,
        })
        .collect();
    assert_eq!(icons.len(), 1, "one icon on the header");
    let icon = icons[0];
    assert_eq!(icon.icon.stroke, style.icons.sources.0);
    assert_eq!(icon.colour, style.icons.colour);
    assert_eq!(icon.stroke, style.icons.stroke);
    assert_eq!(icon.rect.width, style.icons.header, "16 at 100% zoom");
    let title = close
        .painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { text, run } if text == "Osc" => Some(*run),
            _ => None,
        })
        .expect("the title");
    assert!(
        icon.rect.x + icon.rect.width < title.anchor.x,
        "before the name: {icon:?} {title:?}"
    );
    let just_above = at(edge * 1.01);
    assert!(
        just_above.painted.iter().any(|p| matches!(p, Painted::Icon(_))),
        "at its edge"
    );
    let below = at(edge * 0.99);
    assert!(
        !below.painted.iter().any(|p| matches!(p, Painted::Icon(_))),
        "under its edge"
    );
}

/// The focused tile draws at Full at every step: its title, labels, and
/// captions paint at the farthest zoom, the Reduced step, and the default
/// zoom, while an unfocused copy far out paints none of them (visual-
/// system.md, Level of detail, F4; criterion 936).
#[test]
fn the_focused_tile_paints_in_full_at_every_zoom() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let id = scene.modules()[0].id;
    let texts = |model: &CanvasModel<'_>, zoom| {
        let input = still(
            model,
            Still {
                camera: Camera {
                    origin: Point::ORIGIN,
                    zoom,
                },
                ..Still::default()
            },
        );
        painted(model, &input)
            .texts()
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let plain = CanvasModel::new(&scene, &none);
    let full = texts(&plain, 1.0);
    assert!(full.contains(&"gain".to_string()), "{full:?}");
    let focused = CanvasModel::new(&scene, &none).focused_tile(Some(id));
    for zoom in [crate::camera::MIN_ZOOM, 0.6, 0.7, DEFAULT_ZOOM] {
        assert_eq!(texts(&focused, zoom), full, "at {zoom}");
    }
    assert!(texts(&plain, crate::camera::MIN_ZOOM).is_empty());
}

/// While motion is reduced, a scope labels its still snapshot "1 s ago" in
/// the dim text at the bottom right, in a row of its own under its wave, and
/// its hover text says why; with full motion it has no label (module-faces.md,
/// Reduced motion, The age label).
#[test]
fn a_snapshot_is_labelled_with_its_age_while_motion_is_reduced() {
    let scene = scene(vec![widget(
        WidgetViewKind::Scope {
            signal: kudelma_style::SignalRole::Audio,
        },
        "scope",
    )]);
    let none = BTreeSet::new();
    let full = CanvasModel::new(&scene, &none);
    let texts = painted(&full, &still(&full, Still::default())).texts().join("|");
    assert!(!texts.contains(crate::Trace::SNAPSHOT_AGE), "{texts}");

    let reduced = CanvasModel::new(&scene, &none).reduced_motion(true);
    let recorder = painted(&reduced, &still(&reduced, Still::default()));
    let area = crate::trace::trace_area(scene.module(1).unwrap().widget_bounds(0).unwrap());
    let on_screen = Rect::new(Point::new(BOUNDS.x + area.x, BOUNDS.y + area.y), area.size());
    let at = recorder
        .painted
        .iter()
        .position(|piece| matches!(piece, Painted::Text { text, .. } if text == crate::Trace::SNAPSHOT_AGE))
        .expect("the age label");
    let Painted::Text { run, .. } = &recorder.painted[at] else {
        unreachable!("the age label is text");
    };
    assert_eq!(run.colour, kudelma_style::DARK.surfaces.text_dim);
    assert_eq!(run.align, Align::Right);
    let backed = |recorder: &Recorder, at: usize| matches!(&recorder.painted[at - 1], Painted::Quad(quad) if quad.fill == kudelma_style::DARK.surfaces.canvas);
    assert!(!backed(&recorder, at), "over no wave, so no backing");
    assert!(on_screen.contains(run.anchor), "inside the frame: {run:?}");
    let wave = crate::trace::trace_draw_area(
        scene.module(1).unwrap().widget_bounds(0).unwrap(),
        &scene.module(1).unwrap().panel.widgets[0].kind,
        true,
    );
    let half = run.style.size * crate::face::LINE_HEIGHT * 0.5;
    assert!(
        run.anchor.y - half >= BOUNDS.y + wave.y + wave.height,
        "under the wave: {run:?}"
    );
    assert!(
        run.anchor.x > on_screen.center().x && run.anchor.y > on_screen.center().y,
        "bottom right"
    );

    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let hovered = still(
        &reduced,
        Still {
            pointer: Some(centre),
            hover_text: true,
            ..Still::default()
        },
    );
    let texts = painted(&reduced, &hovered).texts().join("|");
    assert!(texts.contains(crate::Trace::REDUCED_MOTION), "{texts}");
}

/// The texts of the hover text's layer, in the order painted.
fn hover_lines(model: &CanvasModel<'_>, centre: Point) -> Vec<String> {
    let input = still(
        model,
        Still {
            pointer: Some(centre),
            hover_text: true,
            ..Still::default()
        },
    );
    let recorder = painted(model, &input);
    let start = (recorder.painted.iter())
        .position(|piece| matches!(piece, Painted::Begin(_)))
        .expect("hover text opens a layer");
    (recorder.painted[start..].iter())
        .take_while(|piece| !matches!(piece, Painted::End))
        .filter_map(|piece| piece.as_text().map(str::to_owned))
        .collect()
}

/// While the pane is open the hover text ends with how to expose the
/// control. With the pane closed it has no such line, and where the app
/// says a drag would expose nothing new it has none either (panels.md,
/// Expose by drag, How a player finds it).
#[test]
fn the_hover_text_ends_with_the_expose_tip_where_a_drag_exposes() {
    const TIP: &str = "Ctrl-drag to the panel to expose it.";
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let closed = hover_lines(&CanvasModel::new(&scene, &none), centre);
    assert!(!closed.is_empty());
    let with_tip = [closed.clone(), vec![TIP.to_string()]].concat();
    let open = CanvasModel::new(&scene, &none).expose_tip(Some(TIP));
    assert_eq!(hover_lines(&open, centre), with_tip, "the tip is the last line");
    let asked = std::cell::Cell::new(None);
    let says_yes = CanvasModel::new(&scene, &none)
        .expose_tip(Some(TIP))
        .expose_check(|module, widgets| {
            asked.set(Some((module, widgets.to_vec())));
            true
        });
    assert_eq!(hover_lines(&says_yes, centre), with_tip);
    assert_eq!(asked.take(), Some((1, vec![0])), "asked about the knob");
    let says_no = CanvasModel::new(&scene, &none)
        .expose_tip(Some(TIP))
        .expose_check(|_, _| false);
    assert_eq!(hover_lines(&says_no, centre), closed);
}

/// Sends one event with the pointer at `at`, a world point at zoom 1, at
/// the time `now`.
fn send_at(model: &CanvasModel<'_>, input: &mut CanvasInput, event: Event, at: Point, now: Instant) -> Reaction {
    let moment = Moment {
        pointer: Some(Point::new(BOUNDS.x + at.x, BOUNDS.y + at.y)),
        bounds: BOUNDS,
        now,
    };
    input.handle(model, &event, moment)
}

/// The world point under the window point `at`, on a canvas held still at
/// zoom 1 with the origin at its corner.
fn world(at: Point) -> Point {
    Point::new(at.x - BOUNDS.x, at.y - BOUNDS.y)
}

/// The pointer moving.
fn moved() -> Event {
    Event::Pointer(PointerEvent::Moved)
}

/// A plain Escape press.
fn escape() -> Event {
    Event::Key(KeyEvent::Pressed {
        key: Key::Escape,
        modifiers: Modifiers::NONE,
        repeat: false,
        text: None,
        code: Code::Other,
    })
}

/// The box of the hover text painted now, in window pixels.
fn hover_box(model: &CanvasModel<'_>, input: &CanvasInput) -> Rect {
    let recorder = painted(model, input);
    let start = recorder
        .painted
        .iter()
        .position(|piece| matches!(piece, Painted::Begin(_)))
        .expect("hover text opens a layer");
    let Painted::Quad(frame) = &recorder.painted[start + 1] else {
        panic!("the hover text's box");
    };
    frame.rect
}

/// The knob's hover text shown for the pointer resting on it, and where
/// its box was painted. The pointer then moves within the knob, as a
/// resting pointer does, so the text is the pointer's.
fn knob_text_shown(model: &CanvasModel<'_>, scene: &Scene) -> (CanvasInput, Rect) {
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let mut input = still(
        model,
        Still {
            pointer: Some(centre),
            hover_text: true,
            ..Still::default()
        },
    );
    send(model, &mut input, moved(), centre);
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));
    let text_box = hover_box(model, &input);
    (input, text_box)
}

/// Hover text stays while the pointer moves onto it, by way of the strip
/// between it and its knob, even where the box covers the tile's header,
/// which has hover text of its own; it goes when the pointer leaves both
/// (ui-layer.md, section 5, rule 11; WCAG 2.2, SC 1.4.13, Hoverable).
#[test]
fn moving_onto_hover_text_keeps_it_and_leaving_both_hides_it() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    let knob = scene.module(1).unwrap().widget_bounds(0).unwrap();
    let anchor = Rect::new(Point::new(BOUNDS.x + knob.x, BOUNDS.y + knob.y), knob.size());
    assert!(text_box.intersection(anchor).is_none(), "the box is beside its knob");

    // The strip: between the knob and the box, where they line up.
    let x = text_box
        .x
        .max(anchor.x)
        .midpoint((text_box.x + text_box.width).min(anchor.x + anchor.width));
    let y = if text_box.y > anchor.y {
        (anchor.y + anchor.height).midpoint(text_box.y)
    } else {
        (text_box.y + text_box.height).midpoint(anchor.y)
    };
    let strip = world(Point::new(x, y));
    // The move leaves the hover on the knob, as the runtime's does: its
    // ring and its cursor stay, not those of what is under the box.
    let ring = input.hover;
    let cursor = model.hover_interaction(&input);
    assert_eq!(ring, Some(Hit::Widget { module: 1, widget: 0 }));
    send(&model, &mut input, moved(), strip);
    assert_eq!(input.hover, ring, "the ring stays on the knob");
    assert_eq!(model.hover_interaction(&input), cursor, "and so does the cursor");
    assert_eq!(
        input.hover_text_shown(),
        Some(HoverTarget::Control(1, 0)),
        "on the strip"
    );
    // A redraw or a window event with the pointer still there keeps it too.
    send(&model, &mut input, Event::Redraw, strip);
    let moment = Moment {
        pointer: Some(Point::new(BOUNDS.x + strip.x, BOUNDS.y + strip.y)),
        bounds: BOUNDS,
        now: Instant::now(),
    };
    let _ = input.pass(&model, moment);
    assert_eq!(
        input.hover_text_shown(),
        Some(HoverTarget::Control(1, 0)),
        "after a redraw"
    );

    // Each corner of the box, inside it, keeps the text too.
    for at in [
        Point::new(text_box.x + 1.0, text_box.y + 1.0),
        Point::new(text_box.x + text_box.width - 1.0, text_box.y + 1.0),
        Point::new(text_box.x + 1.0, text_box.y + text_box.height - 1.0),
        Point::new(text_box.x + text_box.width - 1.0, text_box.y + text_box.height - 1.0),
    ] {
        send(&model, &mut input, moved(), world(at));
        assert_eq!(input.hover, ring, "{at:?}");
        assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)), "{at:?}");
    }
    // Back on the knob it stays, and off both it goes at once.
    send(&model, &mut input, moved(), world(anchor.center()));
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));
    send(&model, &mut input, moved(), Point::new(700.0, 500.0));
    assert_eq!(input.hover_text_shown(), None);
}

/// A move onto another part with hover text, outside the box, switches to
/// that part's text after the usual wait: here a port of a second tile,
/// since the box may cover the knob's own tile.
#[test]
fn moving_onto_another_target_switches_to_its_text() {
    let one = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let mut other = one.modules()[0].clone();
    other.id = 2;
    other.position = Point::new(400.0, 300.0);
    let scene = Scene::new(vec![one.modules()[0].clone(), other], Vec::new());
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    let port = PortRef {
        module: 2,
        output: false,
        index: 0,
    };
    let at = scene.port_position(port).unwrap();
    assert!(!text_box.contains(Point::new(BOUNDS.x + at.x, BOUNDS.y + at.y)));
    let now = Instant::now();
    send_at(&model, &mut input, moved(), at, now);
    assert_eq!(input.hover_text_shown(), None, "the knob's text goes at once");
    send_at(&model, &mut input, Event::Redraw, at, now + crate::hover::HOVER_DELAY);
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Port(port)));
}

/// If the knob moved between painting and the move, the box is not where
/// it was drawn, so the pointer on the old box keeps nothing: the text
/// hides rather than staying where it no longer belongs.
#[test]
fn a_target_that_moved_since_painting_keeps_no_text() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    let moved_scene = scene_at(
        vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")],
        Point::new(400.0, 300.0),
    );
    let moved_model = CanvasModel::new(&moved_scene, &none);
    send(&moved_model, &mut input, moved(), world(text_box.center()));
    assert_eq!(input.hover_text_shown(), None);
}

/// Escape hides hover text and does nothing else: the selection stays, so
/// no Select is reported. The text stays hidden while the pointer rests on
/// the same knob, and shows again once the pointer has left and come back.
/// With no text showing, the next Escape clears the selection as before.
#[test]
fn escape_hides_hover_text_until_the_target_changes() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let (mut input, _) = knob_text_shown(&model, &scene);
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let now = Instant::now();
    let out = send_at(&model, &mut input, escape(), centre, now);
    assert_eq!(input.hover_text_shown(), None);
    assert!(out.events.is_empty() && out.taken && out.redraw, "{out:?}");
    let later = now + crate::hover::HOVER_DELAY * 2;
    send_at(&model, &mut input, moved(), centre, later);
    send_at(
        &model,
        &mut input,
        Event::Redraw,
        centre,
        later + crate::hover::HOVER_DELAY,
    );
    assert_eq!(input.hover_text_shown(), None, "still dismissed");
    assert_eq!(input.next_deadline(&model), None, "nothing waits");

    let out = send_at(&model, &mut input, escape(), centre, later);
    assert_eq!(out.events, vec![CanvasEvent::Select(Vec::new())]);

    send_at(&model, &mut input, moved(), Point::new(700.0, 500.0), later);
    send_at(&model, &mut input, moved(), centre, later);
    send_at(
        &model,
        &mut input,
        Event::Redraw,
        centre,
        later + crate::hover::HOVER_DELAY,
    );
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));
}

/// On a control focused with Tab, the first Escape hides its hover text
/// and the second leaves the control, as on panels (ui-layer.md, section 5,
/// rule 11). Text shown for the focus keeps nothing.
#[test]
fn on_a_focused_control_escape_hides_the_text_first() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let mut input = still(
        &model,
        Still {
            focus: Some((1, 0)),
            hover_text: true,
            ..Still::default()
        },
    );
    let far = Point::new(700.0, 500.0);
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));
    send(&model, &mut input, escape(), far);
    assert_eq!(input.hover_text_shown(), None);
    assert!(input.focus.control().is_some(), "the focus stays");
    send(&model, &mut input, escape(), far);
    assert!(input.focus.control().is_none(), "the second Escape leaves the control");
}

/// With no hover text showing, Escape goes where it went before: it
/// cancels a cable drag, though the port's text showed before the drag.
#[test]
fn escape_still_cancels_a_wire_drag() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let port = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    let at = scene.port_position(port).unwrap();
    let mut input = still(
        &model,
        Still {
            pointer: Some(at),
            hover_text: true,
            ..Still::default()
        },
    );
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Port(port)));
    send(
        &model,
        &mut input,
        Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        at,
    );
    send(&model, &mut input, moved(), Point::new(at.x + 120.0, at.y + 80.0));
    assert!(matches!(input.interaction, Interaction::Wiring { .. }));
    assert_eq!(input.hover_text_shown(), None, "no text during a drag");
    send(&model, &mut input, escape(), Point::new(at.x + 120.0, at.y + 80.0));
    assert!(matches!(input.interaction, Interaction::Idle));
}

/// Two knobs side by side, on one tile: the first at the left, the second
/// at the right.
fn two_knobs() -> Scene {
    let mut second = widget(WidgetViewKind::Knob { steps: 0 }, "tone");
    second.x = 3;
    scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain"), second])
}

/// The latest input wins: a Tab to the other knob while the pointer is on
/// the first knob's text shows the focused knob's text instead. Focus that
/// was there before, with the pointer resting on the text, takes nothing
/// from the pointer, even on a redraw.
#[test]
fn a_tab_press_wins_over_text_the_pointer_keeps() {
    let scene = two_knobs();
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    let on_box = world(Point::new(text_box.x + 1.0, text_box.y + 1.0));
    send(&model, &mut input, moved(), on_box);
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));

    // Focus on the second knob from before: the pointer's text stays.
    input.focus = focus::FocusState::at(1, 1, true, focus::FocusMode::Browse);
    input.focus_first = false;
    send(&model, &mut input, Event::Redraw, on_box);
    assert_eq!(
        input.hover_text_shown(),
        Some(HoverTarget::Control(1, 0)),
        "resting focus"
    );

    // A Tab press just now: the focused knob's text comes after the wait.
    input.focus_first = true;
    let now = Instant::now();
    send_at(&model, &mut input, Event::Redraw, on_box, now);
    assert_eq!(input.hover_text_shown(), None, "the pointer's text goes");
    send_at(
        &model,
        &mut input,
        Event::Redraw,
        on_box,
        now + crate::hover::HOVER_DELAY,
    );
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 1)));
}

/// In MIDI learn mode, hover text shows, so the first Escape hides it and
/// the canvas takes the key; the second goes on to the app, which ends
/// learn mode (ui-layer.md, section 5, rule 11).
#[test]
fn in_learn_mode_the_first_escape_hides_the_text() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let learn = LearnView::default();
    let model = CanvasModel::new(&scene, &none).learn(Some(&learn));
    let (mut input, _) = knob_text_shown(&model, &scene);
    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    let out = send_at(&model, &mut input, escape(), centre, Instant::now());
    assert!(out.taken && out.events.is_empty(), "{out:?}");
    assert_eq!(input.hover_text_shown(), None);
    let out = send_at(&model, &mut input, escape(), centre, Instant::now());
    assert!(!out.taken, "the second Escape goes on to the app: {out:?}");
}

/// A point inside the box `text_box` where the scene under it has `want`,
/// in world coordinates.
fn box_point_over(scene: &Scene, text_box: Rect, want: impl Fn(Hit) -> bool) -> Point {
    let steps = 12;
    (1..steps)
        .flat_map(|i| (1..steps).map(move |j| (i, j)))
        .map(|(i, j)| {
            world(Point::new(
                text_box.x + text_box.width * i as f32 / steps as f32,
                text_box.y + text_box.height * j as f32 / steps as f32,
            ))
        })
        .find(|&p| want(scene.hit(p, 8.0)))
        .expect("a point of the box over that")
}

/// A point inside the box `text_box` over the header of tile 1, where the
/// pointer alone would show the tile's title text, not the knob's: checked
/// on a fresh canvas state with the pointer there and no focus, so a test
/// ending there cannot pass through the knob's own text or the focus's.
fn box_point_over_header(model: &CanvasModel<'_>, scene: &Scene, text_box: Rect) -> Point {
    let top = scene.module(1).unwrap().bounds().y;
    let steps = 12;
    let point = (1..steps)
        .flat_map(|i| (1..steps).map(move |j| (i, j)))
        .map(|(i, j)| {
            world(Point::new(
                text_box.x + text_box.width * i as f32 / steps as f32,
                text_box.y + text_box.height * j as f32 / steps as f32,
            ))
        })
        .find(|&p| scene.hit(p, 8.0) == Hit::Module(1) && p.y < top + crate::scene::HEADER)
        .expect("a point of the box over the header");
    let fresh = still(
        model,
        Still {
            pointer: Some(point),
            hover_text: true,
            ..Still::default()
        },
    );
    assert_eq!(
        model.hover_target(&fresh),
        Some(HoverTarget::Title(1)),
        "the pointer alone there shows the title's text"
    );
    point
}

/// Escape on text the pointer keeps over the tile's header hides it, and
/// it stays hidden: the hover stayed on the knob, so the header's own
/// text does not show 500 ms later.
#[test]
fn escape_on_a_kept_box_shows_nothing_later() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    let header = box_point_over_header(&model, &scene, text_box);
    let now = Instant::now();
    send_at(&model, &mut input, moved(), header, now);
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));
    send_at(&model, &mut input, escape(), header, now);
    assert_eq!(input.hover_text_shown(), None);
    let later = now + crate::hover::HOVER_DELAY * 2;
    send_at(&model, &mut input, Event::Redraw, header, later);
    assert_eq!(input.hover_text_shown(), None, "nothing shows later");
    assert_eq!(input.next_deadline(&model), None, "nothing waits");
}

/// The pointer's text on a knob that also has the keyboard focus, from a
/// Tab some time ago, is still the pointer's: crossing the strip to the
/// box keeps it.
#[test]
fn text_on_a_focused_knob_is_kept_on_the_way_to_it() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    input.focus = focus::FocusState::at(1, 0, true, focus::FocusMode::Browse);
    input.focus_first = false;
    let knob = scene.module(1).unwrap().widget_bounds(0).unwrap();
    let above = text_box.y < BOUNDS.y + knob.y;
    let strip_y = if above {
        (text_box.y + text_box.height).midpoint(BOUNDS.y + knob.y)
    } else {
        (BOUNDS.y + knob.y + knob.height).midpoint(text_box.y)
    };
    let strip = world(Point::new(BOUNDS.x + knob.center_x(), strip_y));
    send(&model, &mut input, moved(), strip);
    let header = box_point_over_header(&model, &scene, text_box);
    send(&model, &mut input, moved(), header);
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));
}

/// A press on the box goes to what is under it, as on panels (ui-layer.md,
/// section 5, rule 11): here the tile, which starts to move, and the text
/// hides for the drag.
#[test]
fn a_press_on_the_box_reaches_the_part_under_it() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    let on_tile = box_point_over(&scene, text_box, |hit| hit == Hit::Module(1));
    send(&model, &mut input, moved(), on_tile);
    assert_eq!(input.hover, Some(Hit::Widget { module: 1, widget: 0 }), "kept");
    send(
        &model,
        &mut input,
        Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        on_tile,
    );
    assert!(
        matches!(input.interaction, Interaction::Moving { .. }),
        "{:?}",
        input.interaction
    );
    assert_eq!(input.hover_text_shown(), None);
}

/// The wheel on the box moves the view, so the text hides, as anywhere.
#[test]
fn the_wheel_on_the_box_hides_the_text() {
    let scene = scene(vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")]);
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let (mut input, text_box) = knob_text_shown(&model, &scene);
    let on_box = world(text_box.center());
    send(&model, &mut input, moved(), on_box);
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Control(1, 0)));
    let wheel = Event::Pointer(PointerEvent::Scrolled(kudelma_ui_core::ScrollDelta::Lines {
        x: 0.0,
        y: 1.0,
    }));
    send(&model, &mut input, wheel, on_box);
    assert_eq!(input.hover_text_shown(), None);
}

/// The keep holds only inside the canvas's view: a jack at the view's edge
/// reaches past it, and the pointer leaving onto the inspector over that
/// hidden part hides its text.
#[test]
fn leaving_the_canvas_over_a_jacks_hidden_part_hides_its_text() {
    let scene = scene_at(
        vec![widget(WidgetViewKind::Knob { steps: 0 }, "gain")],
        Point::new(0.0, 40.0),
    );
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let port = PortRef {
        module: 1,
        output: false,
        index: 0,
    };
    let at = scene.port_position(port).unwrap();
    let mut input = still(
        &model,
        Still {
            pointer: Some(at),
            hover_text: true,
            ..Still::default()
        },
    );
    assert_eq!(input.hover_text_shown(), Some(HoverTarget::Port(port)));
    let _ = hover_box(&model, &input);
    let outside = Point::new(BOUNDS.x - 1.0, BOUNDS.y + at.y);
    let anchor = model.hover_anchor(&input, HoverTarget::Port(port), BOUNDS).unwrap();
    assert!(anchor.contains(outside), "the jack reaches past the view: {anchor:?}");
    send(&model, &mut input, moved(), world(outside));
    assert_eq!(input.hover_text_shown(), None);
}

/// A two-state button's letter is light while it stands up and dark while it
/// is on, pressed in and filled with the value colour, so it keeps its
/// contrast (WCAG 2.2, SC 1.4.3; panel-widgets.md, Toggle).
#[test]
fn a_lit_buttons_letter_is_dark() {
    let kind = WidgetViewKind::Toggle {
        letter: Some("M"),
        name: crate::scene::NameSide::Above,
    };
    let scene = scene(vec![widget(kind, "Mute 1")]);
    let selected = BTreeSet::new();
    for (position, colour) in [
        (0.0, kudelma_style::DARK.surfaces.text),
        (1.0, kudelma_style::DARK.surfaces.canvas),
    ] {
        let mut values = PanelValues::new();
        values.set(
            1,
            0,
            WidgetValue {
                position,
                ..WidgetValue::default()
            },
        );
        let model = CanvasModel::new(&scene, &selected).values(&values);
        let recorder = painted(&model, &CanvasInput::default());
        let letter = (recorder.painted.iter())
            .find_map(|piece| match piece {
                Painted::Text { text, run } if text == "M" => Some(run),
                _ => None,
            })
            .expect("the letter");
        assert_eq!(letter.colour, colour, "at {position}");
    }
}

/// A lit button's body is pressed in, so its letter moves down with it by
/// `button_label_drop` and stays centred in the box drawn, as at rest. Run,
/// M, and S are lettered toggles (module designer, 2026-12-19).
#[test]
fn a_lit_buttons_letter_moves_down_with_its_body() {
    let kind = WidgetViewKind::Toggle {
        letter: Some("M"),
        name: crate::scene::NameSide::Above,
    };
    let scene = scene(vec![widget(kind, "Mute 1")]);
    let selected = BTreeSet::new();
    let letter_y = |position: f32| {
        let mut values = PanelValues::new();
        values.set(
            1,
            0,
            WidgetValue {
                position,
                ..WidgetValue::default()
            },
        );
        let model = CanvasModel::new(&scene, &selected).values(&values);
        let recorder = painted(&model, &CanvasInput::default());
        (recorder.painted.iter())
            .find_map(|piece| match piece {
                Painted::Text { text, run } if text == "M" => Some(run.anchor.y),
                _ => None,
            })
            .expect("the letter")
    };
    let zoom = CanvasInput::default().camera.zoom;
    let drop = crate::controls::button_label_drop(&kudelma_style::DARK) * zoom;
    assert!(drop > 0.0);
    let (lit, rest) = (letter_y(1.0), letter_y(0.0));
    assert!(
        (lit - rest - drop).abs() < 1e-3,
        "lit {lit}, at rest {rest}, drop {drop}"
    );
}
