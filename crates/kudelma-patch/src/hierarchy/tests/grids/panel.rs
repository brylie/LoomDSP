//! A whole crossing grid on a designed panel: one widget of its own kind,
//! bound to the grid's name, that the file and the open patch settle alike
//! (panels.md, A crossing grid on a designed panel).

use super::*;
use crate::{ItemIndex, PanelKind};
use kudelma_core::WidgetKind;

/// [`GRID`] with two filters' cutoffs around the grid, on a designed panel
/// that `widgets` fill: the grid between two ordinary entries.
fn between(widgets: &str) -> String {
    GRID.replace(
        r#"                PatchModule(id: 3, kind: "core.route.matrix@1"),"#,
        r#"                PatchModule(id: 3, kind: "core.route.matrix@1"),
                PatchModule(id: 4, kind: "core.filter.multimode@2"),
                PatchModule(id: 5, kind: "core.filter.multimode@2"),"#,
    )
    .replace(
        r#"                Exposed(name: "Routing", module: 3, control: "crossings"),
            ],"#,
        &format!(
            r#"                Exposed(name: "Cutoff A", module: 4, param: "cutoff"),
                Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Cutoff B", module: 5, param: "cutoff"),
            ],
            panel: Some(Panel(size: (3, 3), widgets: [{widgets}])),"#
        ),
    )
}

/// The file `text`, settled as loading settles it.
fn settled(text: &str) -> Patch {
    let mut file = Patch::from_ron(text).unwrap();
    let _ = file.settle_panels(&kudelma_modules::registry());
    file
}

/// `file` needs no repair, at the file's level and in the open patch after
/// a sync, and it opens and saves the same.
fn needs_no_repair(file: &Patch) {
    assert_eq!(file.clone().settle_panels(&kudelma_modules::registry()), [], "the file");
    let (mut controller, mut hierarchy) = load(file);
    let _ = hierarchy.sync(&mut controller).expect("the sync");
    assert_eq!(hierarchy.take_panel_notes(), Vec::<String>::new(), "the open patch");
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches, file.subpatches, "it saves as it was read");
}

/// A designed panel saved before a grid could have a widget gets one when
/// it opens, of the grid's own kind and bound to its name, and the knobs
/// stay where they were. No upgrade step is needed: the widget is only
/// added.
#[test]
fn a_panel_saved_before_grids_had_widgets_gets_the_grid_added() {
    let old = between(
        r#"Widget(kind: Knob, at: (0, 0), bind: "Cutoff A"), Widget(kind: Knob, at: (3, 0), bind: "Cutoff B")"#,
    );
    let file = settled(&old);
    let panel = file.subpatches["voice"].panel.as_ref().expect("the panel");
    let grid = panel.widget("Routing").expect("a widget for the grid");
    assert_eq!(grid.kind, PanelKind::Crossings);
    let read = Patch::from_ron(&old).unwrap();
    let knobs = read.subpatches["voice"].panel.as_ref().unwrap();
    for name in ["Cutoff A", "Cutoff B"] {
        assert_eq!(
            panel.widget(name).map(|w| w.at),
            knobs.widget(name).map(|w| w.at),
            "{name}"
        );
    }
    let (mut controller, mut hierarchy) = load(&Patch::from_ron(&old).unwrap());
    let _ = hierarchy.sync(&mut controller).expect("the sync");
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(
        saved.subpatches["voice"].panel, file.subpatches["voice"].panel,
        "open and file agree"
    );
    needs_no_repair(&file);
}

/// A grid between two ordinary entries: the panel's items are by name and
/// in the order exposed, one for the grid, and each widget maps to its own
/// item. Every part of the grid maps to the grid's widget, and the grid's
/// widget to its first part.
#[test]
fn a_grid_between_ordinary_entries_maps_by_name_not_by_position() {
    let file = settled(&between(""));
    needs_no_repair(&file);
    let (controller, hierarchy) = load(&file);
    let level = ModulePath::top(2);
    let names: Vec<String> = (hierarchy.item_facts_at(controller.graph(), &level).into_iter())
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["Cutoff A", "Routing", "Cutoff B"]);
    let instance = hierarchy.id_at(&ModulePath::root(), 2).expect("the tile");
    let map = hierarchy.surface_map(instance);
    assert_eq!(map.len(), 3);
    let panel = hierarchy.panel_at(&level).expect("the panel");
    let items = hierarchy.surface_items(&level);
    for (widget, saved) in panel.widgets.iter().enumerate() {
        let item = map.item(widget).expect("an item");
        let entry = &items[item.0];
        let name = entry.grid.as_ref().map_or(&entry.name, |grid| &grid.name);
        assert_eq!(*name, saved.bind, "widget {widget}");
    }
    let grid = panel.widgets.iter().position(|w| w.bind == "Routing").unwrap();
    assert_eq!(map.item(grid), Some(ItemIndex(1)), "the first part");
    for part in 1..=32 {
        assert_eq!(map.widget(ItemIndex(part)), Some(grid), "part {part}");
    }
    assert_eq!(
        hierarchy.shown_kind(controller.graph(), instance, ItemIndex(1)),
        WidgetKind::Crossings {
            spec: MATRIX.crossing_grid("crossings").unwrap()
        }
    );
}

/// The grid before and after the ordinary entries settles the same way.
#[test]
fn a_grid_first_or_last_settles_alike() {
    for order in [["Routing", "Cutoff A", "Cutoff B"], ["Cutoff A", "Cutoff B", "Routing"]] {
        let text = between("");
        let entry = |name: &str| {
            let line = text
                .lines()
                .find(|l| l.contains(&format!(r#"name: "{name}""#)))
                .unwrap();
            line.to_string()
        };
        let lines: Vec<String> = order.iter().map(|name| entry(name)).collect();
        let original: Vec<String> = ["Cutoff A", "Routing", "Cutoff B"]
            .iter()
            .map(|name| entry(name))
            .collect();
        let reordered = text.replace(&original.join("\n"), &lines.join("\n"));
        let file = settled(&reordered);
        needs_no_repair(&file);
        let (controller, hierarchy) = load(&file);
        let names: Vec<String> = (hierarchy
            .item_facts_at(controller.graph(), &ModulePath::top(2))
            .into_iter())
        .map(|(name, _)| name)
        .collect();
        assert_eq!(names, order);
    }
}

/// A grid on a module this build does not have keeps its widget in the
/// file, at its place in the list and with its kind, so the panel is as it
/// was when the module is there again. While the patch is open, the panel
/// has no widget for it, and no repair is needed.
#[test]
fn a_grids_widget_on_a_missing_module_is_kept_as_written() {
    let drawn = settled(&between(""));
    let missing = text(&drawn).replace(&MATRIX.kind(), "acme.future.router@1");
    let file = Patch::from_ron(&missing).unwrap();
    assert_eq!(file.clone().settle_panels(&kudelma_modules::registry()), [], "the file");
    let (mut controller, mut hierarchy) = load(&file);
    let _ = hierarchy.sync(&mut controller).expect("the sync");
    let level = ModulePath::top(2);
    let panel = hierarchy.panel_at(&level).expect("the panel");
    assert!(panel.widget("Routing").is_none(), "set aside while open");
    let instance = hierarchy.id_at(&ModulePath::root(), 2).expect("the tile");
    assert_eq!(hierarchy.surface_map(instance).len(), 2, "the knobs only");
    let saved = written(&hierarchy, &controller, &file.metadata);
    assert_eq!(saved.subpatches["voice"].panel, file.subpatches["voice"].panel);
    assert_eq!(saved.subpatches, file.subpatches);
}

/// A grid exposed again on a surface outside, on a designed panel there:
/// the outer panel draws it as the inner grid, from the file and in the
/// open patch alike.
#[test]
fn a_grid_exposed_again_outside_has_a_widget_on_a_designed_panel() {
    let text = racked().replace(
        r#"                Exposed(name: "Mixer", module: 2, control: "Routing"),
            ],"#,
        r#"                Exposed(name: "Mixer", module: 2, control: "Routing"),
            ],
            panel: Some(Panel(size: (3, 3), widgets: [])),"#,
    );
    let file = settled(&text);
    let panel = file.subpatches["rack"].panel.as_ref().expect("the panel");
    assert_eq!(panel.widget("Mixer").map(|w| w.kind), Some(PanelKind::Crossings));
    needs_no_repair(&file);
    let (controller, hierarchy) = load(&file);
    let facts = hierarchy.item_facts_at(controller.graph(), &ModulePath::top(1));
    assert_eq!(facts.len(), 1);
    assert!(matches!(facts[0].1.own, WidgetKind::Crossings { .. }), "{facts:?}");
}
