//! Tests of how an open choice list is painted.

use super::*;

/// An open choice list is one layer after all tile text: its box, the
/// highlight under the highlighted row, then each row's text, with a check
/// mark on the chosen one. The rows need full shaping for the mark.
#[test]
fn an_open_choice_list_paints_in_its_own_layer_over_the_tile_text() {
    let scene = scene(vec![widget(
        WidgetViewKind::Select {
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
