//! The inspector's rows fit their line: a long name gives way first, and a
//! crossing grid's rows show their crossings whole and apart
//! (visual-system.md, The inspector).

use super::*;
use crate::Message;
use crate::ui_test::Ui;
use kudelma_canvas::CanvasEvent;

/// Every node inside `node`, depth first, `node` first.
fn all_under<'a>(node: crate::ui_test::A11yNode<'a>) -> Vec<crate::ui_test::A11yNode<'a>> {
    let mut out = vec![node];
    for child in node.children() {
        out.extend(all_under(child));
    }
    out
}

/// On a row with a long name, the label gives way first: the value, the ×
/// and the pin at the end of its line all fit, clear of the scroll bar and
/// of each other, as on a sub-patch's rows such as "Routing: Mute in 2 to
/// out 1" (visual-system.md, The inspector, Pins).
#[test]
fn a_long_row_name_gives_way_so_its_value_and_pins_fit() {
    use accesskit::Role;
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(crate::surface::grid_tests::GRID));
    ui.resize(1440.0, 900.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1])));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    // A row is a group named for its label; its value box has the name too.
    let row_of = |name: &str| {
        (all_under(tree.root()).into_iter())
            .find(|node| node.role() == Role::Group && node.name() == Some(name))
            .unwrap_or_else(|| panic!("the row {name}"))
    };
    let top = row_of("Routing: In 2 to out 1").bounds().expect("the row is laid out");
    // The scroll view that holds the rows: the bar takes its right edge.
    let view = (all_under(tree.root()).into_iter())
        .filter(|node| node.role() == Role::ScrollView)
        .filter_map(|node| node.bounds())
        .find(|b| b.x0 <= top.x0 && b.x1 >= top.x1 && b.y0 <= top.y0 && b.y1 >= top.y0)
        .expect("the inspector's scroll view");
    let bar = f64::from(crate::style::scroll_padding(0.0, 0.0).right);
    let edge = view.x1 - bar;
    let parts = [
        Role::Button,
        Role::SpinButton,
        Role::Slider,
        Role::TextInput,
        Role::Switch,
    ];
    let mut checked = 0;
    for name in [
        "Routing: In 2 to out 1",
        "Routing: Mute in 2 to out 1",
        "Routing: In 4 to out 4",
    ] {
        let row = row_of(name);
        let mut controls: Vec<_> = (all_under(row).into_iter())
            .filter(|node| parts.contains(&node.role()))
            .filter_map(|node| Some((node.name().unwrap_or_default().to_owned(), node.bounds()?)))
            .collect();
        assert!(controls.len() >= 2, "{name}: its value and its pins: {controls:?}");
        controls.sort_by(|a, b| a.1.x0.total_cmp(&b.1.x0));
        for (part, at) in &controls {
            assert!(at.x1 <= edge + 0.5, "{name}: {part} ends at {} past {edge}", at.x1);
        }
        for pair in controls.windows(2) {
            assert!(pair[0].1.x1 <= pair[1].1.x0 + 0.5, "{name}: {pair:?} overlap");
        }
        checked += 1;
    }
    assert_eq!(checked, 3);
}

/// Under a crossing grid's heading each row shows only its crossing, whole
/// and never cut, and no two rows of the tile's inspector show the same
/// words, at the inspector's narrowest width too; the grid's rows are a
/// group named by the grid, and each row keeps its whole name for a screen
/// reader (visual-system.md, The inspector, A crossing grid's rows).
#[test]
fn a_grid_s_rows_show_their_crossings_whole_and_apart() {
    use accesskit::Role;
    for (width, height) in [(1440.0, 900.0), (1024.0, 700.0)] {
        let mut ui = Ui::with_app(crate::surface::app_tests::app_of(
            &crate::surface::grid_tests::designed_grid(),
        ));
        ui.resize(width, height);
        ui.send(Message::Canvas(CanvasEvent::Select(vec![1])));
        let _ = ui.redraw();
        let crate::inspector::Inspector::SubPatch(sub) = ui.app().inspector_model().clone() else {
            panic!("the tile's inspector");
        };
        assert!(
            sub.params.iter().any(|row| row.label == "Cutoff"),
            "Cutoff follows the grid"
        );
        ui.lay_out_panels();
        let mut text = kudelma_ui::paint::Typesetter::new();
        let mut seen_words = Vec::new();
        for exposed in &sub.params {
            let seen = match &exposed.grid {
                Some(grid) => exposed
                    .label
                    .strip_prefix(&format!("{grid}: "))
                    .expect("a part's name starts with its grid's"),
                None => exposed.label.as_str(),
            };
            let label = ids::part(&exposed.row.ui, ids::LABEL);
            let at = ui
                .runtime()
                .bounds(&label)
                .unwrap_or_else(|| panic!("{width}: no label for {}", exposed.label));
            let needs = text.measure(seen, style::BODY_TEXT, None).width;
            if exposed.grid.is_some() {
                assert!(
                    at.width + 0.5 >= needs,
                    "{width}: {seen:?} needs {needs} and has {}",
                    at.width
                );
            }
            seen_words.push(seen.to_owned());
        }
        let mut sorted = seen_words.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(
            sorted.len(),
            seen_words.len(),
            "{width}: two rows show the same words: {seen_words:?}"
        );
        // The group and the whole names a screen reader hears.
        let tree = ui.a11y_tree();
        // The canvas's grid has the name too: look inside the inspector.
        let inspector = all_under(tree.root())
            .into_iter()
            .find(|node| node.role() != Role::Tab && node.name() == Some("Inspector"))
            .expect("the inspector");
        let group = all_under(inspector)
            .into_iter()
            .find(|node| node.role() == Role::Group && node.name() == Some("Routing"))
            .expect("the grid's rows are a group named Routing");
        let names: Vec<_> = all_under(group)
            .iter()
            .filter_map(|node| node.name().map(str::to_owned))
            .collect();
        assert!(names.iter().any(|name| name == "Routing: In 2 to out 1"), "{names:?}");
        assert!(
            names.iter().any(|name| name == "Routing: Mute in 2 to out 1"),
            "{names:?}"
        );
        assert!(
            !names.iter().any(|name| name == "Cutoff"),
            "Cutoff is not in the grid's group: {names:?}"
        );
    }
}
