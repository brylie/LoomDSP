//! What a sub-patch's port says in the inspector and on its tile.

use super::*;

/// The inspector shows a sub-patch tile by name with its ports, and a port
/// tile by its name and direction.
#[test]
fn the_inspector_shows_a_sub_patch_and_a_port() {
    let mut app = nested_app();
    app.session.selection = [2].into_iter().collect();
    match app.inspector_model() {
        Inspector::SubPatch(rows) => {
            assert_eq!(rows.id, 2);
            assert_eq!(rows.name, "Voice");
            assert_eq!(rows.inputs, ["Pitch"]);
            assert_eq!(rows.outputs, ["Out"]);
        }
        other => panic!("{other:?}"),
    }
    app.show_level(&voice());
    let port = app.session.hierarchy.id_at(&voice(), 3).unwrap();
    app.session.selection = [port.0].into_iter().collect();
    match app.inspector_model() {
        Inspector::Port(rows) => {
            assert_eq!(rows.name, "out");
            assert_eq!(rows.direction, "Sub-patch Output");
        }
        other => panic!("{other:?}"),
    }
}

/// A port's tile inside a sub-patch says which of the sub-patch's ports it
/// is, counted as the sub-patch's tile shows them, and one at the top level
/// says that it is in none (sub-patches.md, Ports).
#[test]
fn a_port_says_its_place_on_the_sub_patch() {
    let text = r#"Patch(version: 1, subpatches: {
        "voice": SubPatch(metadata: Metadata(name: "Voice"), modules: [
            PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch")),
            PatchModule(id: 2, kind: "core.struct.input@1", label: Some("gate")),
            PatchModule(id: 3, kind: "core.struct.output@1", label: Some("out")),
        ]),
    }, modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((200.0, 0.0))),
        PatchModule(id: 2, kind: "core.struct.input@1", position: Some((0.0, 0.0))),
        PatchModule(id: 3, kind: "core.clock.transport@1", position: Some((0.0, 300.0))),
    ])"#;
    let mut ui = Ui::with_app(app_with(text));
    // The words on each port tile of the level shown, by its title.
    let places = |ui: &Ui| -> Vec<(String, String)> {
        let modules = ui.app().session.scene.modules();
        let mut places: Vec<_> = (modules.iter())
            .flat_map(|module| (module.panel.labels.iter()).map(|label| (module.title.to_string(), label.text.clone())))
            .collect();
        places.sort();
        places
    };
    let expected = |places: &[(&str, &str)]| -> Vec<(String, String)> {
        places.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    };
    let top = [("Sub-patch Input", "Not in a sub-patch"), ("Voice", "Nothing exposed")];
    assert_eq!(places(&ui), expected(&top));
    assert_eq!(centred_places(&ui), 1);
    ui.send(Message::OpenLevel(ModulePath::top(1)));
    ui.redraw();
    let inside = [
        ("gate", "Input 2 of 2"),
        ("out", "Output 1 of 1"),
        ("pitch", "Input 1 of 2"),
    ];
    assert_eq!(places(&ui), expected(&inside));
    assert_eq!(centred_places(&ui), 3);
    ui.reader_starts();
    let read = ui.a11y_update().nodes;
    let said = read.iter().any(|(_, node)| node.value() == Some("Input 2 of 2"));
    assert!(said, "a screen reader reads it");
    // The longest words are drawn whole in their room on the tile.
    let style = &kudelma_style::DARK;
    let room = f32::from(crate::scene::PORT_PLACE_UNITS) * kudelma_canvas::GRID - 2.0 * style.chrome.space.small;
    let longest = kudelma_canvas::text_width("Not in a sub-patch", style.canvas.text.label);
    assert!(longest <= room, "{longest} in {room}");
}

/// Checks that each port tile's words stand in the middle of the tile, and
/// says how many port tiles there are.
fn centred_places(ui: &Ui) -> usize {
    let mut found = 0;
    let modules = ui.app().session.scene.modules();
    for module in modules.iter().filter(|module| module.title != "Voice") {
        kudelma_canvas::for_each_tile_text(module, &kudelma_style::DARK, |item| {
            if matches!(item.kind, kudelma_canvas::TextKind::Label(_)) {
                let off = item.bounds().center().x - module.bounds().center().x;
                assert!(off.abs() < 1e-3, "{} is {off} off the middle", item.content);
                found += 1;
            }
        });
    }
    found
}
