//! Tests of how an open choice list is painted.

use super::*;

/// An open choice list is one layer after all tile text: its box, the
/// highlight under the highlighted row, then each row's text, with a check
/// mark on the chosen one. The rows need full shaping for the mark.
#[test]
fn an_open_choice_list_paints_in_its_own_layer_over_the_tile_text() {
    let scene = scene(vec![widget(
        WidgetViewKind::Select {
            icons: Vec::new(),
            held: &[],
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

/// An open list that leaves choices out ticks the chosen option's own row,
/// not the row with its number, and a list whose rows all show has no bar
/// (panels.md, Choices held back).
#[test]
fn a_list_that_leaves_choices_out_ticks_the_chosen_one() {
    let options: Vec<String> = ["A", "B", "C", "D"].map(String::from).into();
    let scene = scene(vec![widget(
        WidgetViewKind::Select {
            icons: Vec::new(),
            held: &[0, 1],
            name: crate::NameSide::Above,
            app: None,
            options,
        },
        "shape",
    )]);
    let selected = BTreeSet::from([1]);
    for (at, shown) in [
        (0.0, vec!["✓", "A", "C", "D"]),
        (2.0, vec!["✓", "C", "D"]),
        (3.0, vec!["C", "✓", "D"]),
    ] {
        let mut values = PanelValues::new();
        values.set(
            1,
            0,
            WidgetValue {
                position: at,
                ..WidgetValue::default()
            },
        );
        let model = CanvasModel::new(&scene, &selected).values(&values);
        let mut input = still(&model, Still::default());
        let tile_text = painted(&model, &input).painted.len();
        let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
        for event in [
            PointerEvent::Pressed(PointerButton::Left),
            PointerEvent::Released(PointerButton::Left),
        ] {
            send(&model, &mut input, Event::Pointer(event), centre);
        }
        let recorder = painted(&model, &input);
        let rows: Vec<_> = recorder.painted[tile_text..]
            .iter()
            .filter_map(Painted::as_text)
            .collect();
        assert_eq!(rows, shown);
        let drawn = kinds(&recorder, tile_text);
        assert_eq!(drawn.matches('Q').count(), 2, "the box and the highlight: {drawn}");
    }
}

/// Where each choice has an icon, the closed box and each row draw it before
/// the word, 12 px across, in the dim text colour; the lit row's is as bright
/// as its word. The icon sits on the middle of the word's line and touches
/// neither the word nor the box's edge (panel-widgets.md, Select list).
#[test]
fn a_list_shows_its_choices_icons() {
    let icons: Vec<kudelma_style::Icon> = vec![("M1 1L15 15", ""), ("M1 15L15 1", "")];
    let scene = scene(vec![widget(
        WidgetViewKind::Select {
            held: &[],
            icons: icons.clone(),
            name: crate::NameSide::Above,
            app: None,
            options: vec!["Sine".into(), "Saw".into()],
        },
        "shape",
    )]);
    let selected = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selected);
    let mut input = still(&model, Still::default());
    let style = &kudelma_style::DARK;
    // Each icon painted, with the run of the word after it.
    let drawn = |pieces: &[Painted]| -> Vec<(&'static str, Rect, Color, f32)> {
        pieces
            .iter()
            .filter_map(|piece| match piece {
                Painted::Icon(run) if icons.iter().any(|icon| icon.0 == run.icon.stroke) => Some(run),
                _ => None,
            })
            .map(|run| {
                let word = if run.icon.stroke == icons[0].0 { "Sine" } else { "Saw" };
                let at = pieces.iter().find_map(|piece| match piece {
                    Painted::Text { text, run } if text == word => Some(run.anchor),
                    _ => None,
                });
                let at = at.expect("its word");
                assert!((run.rect.center().y - at.y).abs() < 2.0, "{word}: on the word's line");
                (word, run.rect, run.colour, at.x)
            })
            .collect()
    };
    let closed = painted(&model, &input).painted;
    let shown = drawn(&closed);
    assert_eq!(shown.len(), 1, "the chosen one alone");
    let (word, rect, colour, x) = shown[0];
    assert_eq!((word, colour), ("Sine", style.surfaces.text_dim));
    assert!((rect.width - style.icons.row).abs() < 0.01, "at 100%: {rect:?}");
    assert!((x - (rect.x + rect.width) - style.canvas.header_icon_gap).abs() < 0.01);

    let centre = scene.module(1).unwrap().widget_bounds(0).unwrap().center();
    for event in [
        PointerEvent::Pressed(PointerButton::Left),
        PointerEvent::Released(PointerButton::Left),
    ] {
        send(&model, &mut input, Event::Pointer(event), centre);
    }
    let open = painted(&model, &input).painted;
    let rows = drawn(&open[closed.len()..]);
    let looks: Vec<_> = rows.iter().map(|(word, _, colour, _)| (*word, *colour)).collect();
    assert_eq!(
        looks,
        [("Sine", style.surfaces.text), ("Saw", style.surfaces.text_dim)],
        "the lit row's is as bright as its word"
    );
    assert_eq!(rows[0].1.x, rows[1].1.x, "the icons have a column");
    assert_eq!(rows[0].3, rows[1].3, "and so have the words");
}

/// A two-way box whose choices have icons draws the chosen one before its
/// word, at a list's size and gap, and the word still keeps clear of the
/// pips. A click swaps the icon with the word (panel-widgets.md, Two-way
/// box, Icons).
#[test]
fn a_two_way_box_shows_its_choices_icons() {
    let icons: Vec<kudelma_style::Icon> = vec![("M1 1L15 15", ""), ("M1 15L15 1", "")];
    let scene = scene(vec![widget(
        WidgetViewKind::TwoWay {
            icons: icons.clone(),
            name: crate::NameSide::Above,
            options: vec!["Low".into(), "High".into()],
        },
        "response",
    )]);
    let selected = BTreeSet::from([1]);
    let style = &kudelma_style::DARK;
    for (chosen, (icon, word)) in icons.iter().zip(["Low", "High"]).enumerate() {
        let mut values = PanelValues::new();
        values.set(
            1,
            0,
            WidgetValue {
                position: chosen as f32,
                ..WidgetValue::default()
            },
        );
        let model = CanvasModel::new(&scene, &selected).values(&values);
        let input = still(&model, Still::default());
        let pieces = painted(&model, &input).painted;
        let drawn: Vec<_> = pieces
            .iter()
            .filter_map(|piece| match piece {
                Painted::Icon(run) if icons.iter().any(|icon| icon.0 == run.icon.stroke) => Some(run),
                _ => None,
            })
            .collect();
        assert_eq!(drawn.len(), 1, "the chosen one alone");
        assert_eq!(drawn[0].icon.stroke, icon.0);
        assert_eq!(drawn[0].colour, style.surfaces.text_dim);
        assert!((drawn[0].rect.width - style.icons.row).abs() < 0.01);
        let run = pieces.iter().find_map(|piece| match piece {
            Painted::Text { text, run } if text == word => Some(run),
            _ => None,
        });
        let run = run.expect("its word");
        let gap = run.anchor.x - (drawn[0].rect.x + drawn[0].rect.width);
        assert!((gap - style.canvas.header_icon_gap).abs() < 0.01, "{gap}");
    }
}
