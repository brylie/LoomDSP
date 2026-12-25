//! Send and receive (ADR-0083, routing.md, Send and receive): named links
//! loaded from a patch and edited live, played through a real engine.

use crate::Patch;
use kudelma_core::{Controller, EngineConfig, ModuleId, SlotData, create_engine};
use std::sync::Arc;

/// An engine with no output limiter, so the output is what the patch makes.
fn engine() -> kudelma_core::EngineParts {
    let config = EngineConfig {
        output_safety: kudelma_core::OutputSafety::Off,
        ..EngineConfig::default()
    };
    create_engine(kudelma_modules::registry(), config)
}

/// The left output of `patch`, `frames` long, in blocks of `block`.
fn render_in(patch: &str, frames: usize, block: usize) -> Vec<f32> {
    let mut parts = engine();
    Patch::from_ron(patch)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    play(&mut parts, frames, block)
}

/// The left output of `patch`, 1024 frames in blocks of 64.
fn render(patch: &str) -> Vec<f32> {
    render_in(patch, 1024, 64)
}

/// Runs the engine for `frames` frames in blocks of `block`.
fn play(parts: &mut kudelma_core::EngineParts, frames: usize, block: usize) -> Vec<f32> {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    for (left, right) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        parts.engine.process(left, right);
    }
    left
}

/// A patch of `modules` and `rest` (cables, modulation) at the top level.
fn patch(modules: &str, rest: &str) -> String {
    format!("Patch(version: 1, modules: [{modules}], {rest})")
}

/// A Send named `name` with id `id`.
fn send(id: u32, name: &str) -> String {
    format!(r#"PatchModule(id: {id}, kind: "core.route.send@1", data: {{"name": Text("{name}")}}),"#)
}

/// A Receive named `name` with id `id`.
fn receive(id: u32, name: &str) -> String {
    format!(r#"PatchModule(id: {id}, kind: "core.route.receive@1", data: {{"name": Text("{name}")}}),"#)
}

/// A Constant of `value` with id `id`.
fn constant(id: u32, value: f32) -> String {
    format!(r#"PatchModule(id: {id}, kind: "core.math.constant@1", params: {{"value": {value}}}),"#)
}

/// The audio output, id 9.
const OUT: &str = r#"PatchModule(id: 9, kind: "core.io.audio-out@1"),"#;

/// A sine into the audio output: through a link, and through a cable.
fn sine_patches() -> (String, String) {
    let sine = r#"PatchModule(id: 1, kind: "core.osc.oscillator@1"),"#;
    let linked = patch(
        &format!("{sine}{}{}{OUT}", send(2, "osc"), receive(3, "osc")),
        r#"cables: [PatchCable(from: (1, "out"), to: (2, "in")), PatchCable(from: (3, "out"), to: (9, "in"))]"#,
    );
    let cabled = patch(
        &format!("{sine}{OUT}"),
        r#"cables: [PatchCable(from: (1, "out"), to: (9, "in"))]"#,
    );
    (linked, cabled)
}

/// A Receive plays what feeds its Send bit for bit as a cable would, at
/// every block size (rule 1).
#[test]
fn a_link_plays_as_a_cable() {
    let (linked, cabled) = sine_patches();
    let expected = render_in(&cabled, 1024, 512);
    assert!(expected.iter().any(|&x| x.abs() > 0.1), "the sine plays");
    for block in [1, 77, 512] {
        assert_eq!(render_in(&linked, 1024, block), expected, "block {block}");
    }
}

/// A constant through the link named `sent` to a Receive named `received`,
/// into the audio output: what it plays.
fn constant_through(sent: &str, received: &str) -> Vec<f32> {
    render(&patch(
        &format!("{}{}{}{OUT}", constant(1, 0.5), send(2, sent), receive(3, received)),
        r#"cables: [PatchCable(from: (1, "out"), to: (2, "in")), PatchCable(from: (3, "out"), to: (9, "in"))]"#,
    ))
}

/// A Receive with no Send of its name, or an empty name, outputs 0, and so
/// does one whose Send has nothing at its input (rules 3 and 5).
#[test]
fn an_unjoined_receive_outputs_zero() {
    assert!(constant_through("bus", "bus").iter().skip(512).all(|&x| x == 0.5));
    assert!(constant_through("bus", "drums").iter().all(|&x| x == 0.0));
    assert!(constant_through("bus", "Bus").iter().all(|&x| x == 0.0), "case counts");
    assert!(
        constant_through("", "").iter().all(|&x| x == 0.0),
        "an empty name joins nothing"
    );
    let unfed = render(&patch(
        &format!("{}{}{OUT}", send(2, "bus"), receive(3, "bus")),
        r#"cables: [PatchCable(from: (3, "out"), to: (9, "in"))]"#,
    ));
    assert!(unfed.iter().all(|&x| x == 0.0));
}

/// Of two Sends of one name, the lower id is the Send (rule 4).
#[test]
fn the_lowest_send_of_a_name_wins() {
    let played = render(&patch(
        &format!(
            "{}{}{}{}{}{OUT}",
            constant(1, 0.25),
            constant(4, 0.75),
            send(5, "bus"),
            send(2, "bus"),
            receive(3, "bus")
        ),
        r#"cables: [
            PatchCable(from: (1, "out"), to: (2, "in")),
            PatchCable(from: (4, "out"), to: (5, "in")),
            PatchCable(from: (3, "out"), to: (9, "in")),
        ]"#,
    ));
    assert_eq!(played[1000], 0.25);
}

/// A chain of links is followed, and a loop of links carries nothing
/// (rule 6).
#[test]
fn chains_are_followed_and_loops_carry_nothing() {
    let chain = render(&patch(
        &format!(
            "{}{}{}{}{}{OUT}",
            constant(1, 0.5),
            send(2, "a"),
            receive(3, "a"),
            send(4, "b"),
            receive(5, "b")
        ),
        r#"cables: [
            PatchCable(from: (1, "out"), to: (2, "in")),
            PatchCable(from: (3, "out"), to: (4, "in")),
            PatchCable(from: (5, "out"), to: (9, "in")),
        ]"#,
    ));
    assert_eq!(chain[1000], 0.5);
    let looped = render(&patch(
        &format!(
            "{}{}{}{}{OUT}",
            send(2, "a"),
            receive(3, "a"),
            send(4, "b"),
            receive(5, "b")
        ),
        r#"cables: [
            PatchCable(from: (3, "out"), to: (4, "in")),
            PatchCable(from: (5, "out"), to: (2, "in")),
            PatchCable(from: (3, "out"), to: (9, "in")),
        ]"#,
    ));
    assert!(looped.iter().all(|&x| x == 0.0));
}

/// A loop of cables joined by a link is a real loop, broken by a
/// one-sample delay (rule 7).
#[test]
fn a_loop_through_a_link_is_broken() {
    let mut parts = engine();
    let text = patch(
        &format!(
            r#"{}PatchModule(id: 4, kind: "core.math.add@1"),{}{}{OUT}"#,
            constant(1, 0.5),
            send(2, "back"),
            receive(3, "back")
        ),
        r#"cables: [
            PatchCable(from: (1, "out"), to: (4, "a")),
            PatchCable(from: (3, "out"), to: (4, "b")),
            PatchCable(from: (4, "out"), to: (2, "in")),
            PatchCable(from: (4, "out"), to: (9, "in")),
        ]"#,
    );
    Patch::from_ron(&text)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let loops = &parts.controller.last_report().loops;
    assert_eq!(loops.len(), 1, "{loops:?}");
    assert!(loops[0].modules.contains(&ModuleId(4)));
    assert!(!loops[0].inserted_delays.is_empty());
}

/// A Receive as a modulation source moves its target as its Send's source
/// would.
#[test]
fn a_receive_modulates_as_its_source() {
    let target = r#"PatchModule(id: 6, kind: "core.math.constant@1", params: {"value": 0.0}),"#;
    let cables = r#"cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (6, "out"), to: (9, "in")),
    ]"#;
    let linked = render(&patch(
        &format!("{}{}{}{target}{OUT}", constant(1, 0.5), send(2, "m"), receive(3, "m")),
        &format!(r#"{cables}, modulation: [PatchModulation(source: (3, "out"), target: (6, "value"), depth: 0.5)]"#),
    ));
    let direct = render(&patch(
        &format!("{}{}{}{target}{OUT}", constant(1, 0.5), send(2, "m"), receive(3, "m")),
        &format!(r#"{cables}, modulation: [PatchModulation(source: (1, "out"), target: (6, "value"), depth: 0.5)]"#),
    ));
    assert!(direct[1000] != 0.0, "the assignment moves the target");
    assert_eq!(linked, direct);
}

/// A sub-patch `inner` with a Send and a Receive of `name` inside, the
/// Send fed by a Constant of 0.25 and the Receive out of the sub-patch.
const INNER: &str = r#"subpatches: {
    "inner": SubPatch(
        metadata: Metadata(name: "Inner"),
        modules: [
            PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 0.25}),
            PatchModule(id: 2, kind: "core.route.send@1", data: {"name": Text("bus")}),
            PatchModule(id: 3, kind: "core.route.receive@1", data: {"name": Text("bus")}),
            PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
        ],
        cables: [
            PatchCable(from: (1, "out"), to: (2, "in")),
            PatchCable(from: (3, "out"), to: (4, "in")),
        ],
    ),
},"#;

/// The sub-patch's output plus a top-level Receive of "bus", with a
/// top-level Send of "bus" fed by 0.5 when `top_send` is true.
fn levels(top_send: bool) -> f32 {
    let send = if top_send {
        format!("{}{}", constant(6, 0.5), send(10, "bus"))
    } else {
        String::new()
    };
    let played = render(&format!(
        r#"Patch(version: 1, {INNER} modules: [
            PatchModule(id: 5, kind: "core.struct.subpatch@1", subpatch: Some("inner")),
            {send}{}
            PatchModule(id: 8, kind: "core.math.add@1"),
            {OUT}
        ], cables: [
            PatchCable(from: (5, "out"), to: (8, "a")),
            PatchCable(from: (7, "out"), to: (8, "b")),
            PatchCable(from: (8, "out"), to: (9, "in")),
            {}
        ])"#,
        receive(7, "bus"),
        if top_send {
            r#"PatchCable(from: (6, "out"), to: (10, "in")),"#
        } else {
            ""
        },
    ));
    played[1000]
}

/// A link joins on its own level only: a Send in a sub-patch never feeds
/// a Receive above it, a Send above never feeds a Receive inside, and a
/// link inside the sub-patch works there (rule 2).
#[test]
fn a_link_never_crosses_a_sub_patch() {
    // Inside, 0.25 through the sub-patch's own link; above, nothing.
    assert_eq!(levels(false), 0.25);
    // Above, 0.5 through the top level's link; inside, still 0.25.
    assert_eq!(levels(true), 0.75);
}

/// What a live engine plays around an edit: the last frame before it, and
/// the frames after it.
fn around(parts: &mut kudelma_core::EngineParts, edit: impl FnOnce(&mut Controller)) -> (f32, Vec<f32>) {
    let before = *play(parts, 1024, 64).last().unwrap();
    edit(&mut parts.controller);
    parts.controller.commit().unwrap();
    (before, play(parts, 1024, 64))
}

/// Whether `after` glides from `from` to `to` (rule 8, live patching rule
/// 9): it starts away from `to`, passes between the two, and ends at `to`.
fn glides(from: f32, after: &[f32], to: f32) -> bool {
    let between = |x: f32| (x - from).abs() > 1e-4 && (x - to).abs() > 1e-4;
    after[0] != to && after.iter().any(|&x| between(x)) && after[1023] == to
}

/// A Receive added, a Send renamed, and a Send deleted live each change the
/// wiring with the 5 ms fade of a cable change (rule 8).
#[test]
fn live_edits_change_the_wiring_with_a_fade() {
    let mut parts = engine();
    let text = patch(
        &format!("{}{}{}{OUT}", constant(1, 0.5), send(2, "bus"), receive(3, "other")),
        r#"cables: [PatchCable(from: (1, "out"), to: (2, "in")), PatchCable(from: (3, "out"), to: (9, "in"))]"#,
    );
    Patch::from_ron(&text)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let name = |text: &str| SlotData::Text(Arc::from(text));
    // The Receive takes the Send's name: it joins.
    let (before, after) = around(&mut parts, |c| c.set_data(ModuleId(3), 0, name("bus")).unwrap());
    assert_eq!(before, 0.0);
    assert!(glides(0.0, &after, 0.5), "{:?}", &after[..8]);
    // The Send is renamed: the Receive is left with no Send.
    let (before, after) = around(&mut parts, |c| c.set_data(ModuleId(2), 0, name("drums")).unwrap());
    assert_eq!(before, 0.5);
    assert!(glides(0.5, &after, 0.0), "{:?}", &after[..8]);
    // Renamed back, then deleted.
    let (_, after) = around(&mut parts, |c| c.set_data(ModuleId(2), 0, name("bus")).unwrap());
    assert_eq!(after[1023], 0.5);
    let (before, after) = around(&mut parts, |c| c.remove_module(ModuleId(2)).unwrap());
    assert_eq!(before, 0.5);
    assert!(glides(0.5, &after, 0.0), "{:?}", &after[..8]);
}

/// A Receive added live to a patch with a Send joins it with the fade.
#[test]
fn a_receive_added_live_joins() {
    let mut parts = engine();
    let text = patch(
        &format!("{}{}{OUT}", constant(1, 0.5), send(2, "bus")),
        r#"cables: [PatchCable(from: (1, "out"), to: (2, "in"))]"#,
    );
    Patch::from_ron(&text)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let (before, after) = around(&mut parts, |c| {
        let receive = &kudelma_modules::route::RECEIVE;
        c.add_module_with_id(ModuleId(3), receive).unwrap();
        c.set_data(ModuleId(3), 0, SlotData::Text(Arc::from("bus"))).unwrap();
        let from = kudelma_core::OutputRef {
            module: ModuleId(3),
            port: kudelma_core::output_index!(kudelma_modules::route::RECEIVE, "out"),
        };
        let to = kudelma_core::InputRef {
            module: ModuleId(9),
            port: kudelma_core::input_index!(kudelma_modules::io::AUDIO_OUT, "in"),
        };
        c.connect(from, to).unwrap();
    });
    assert_eq!(before, 0.0);
    assert_eq!(after[1023], 0.5);
}

/// Each copy of a stack is its own level: its Send has its own Receive,
/// and no copy's Send is taken by another's (rule 2).
#[test]
fn each_stack_copy_keeps_its_own_links() {
    let mut parts = engine();
    let text = format!(
        r#"Patch(version: 1, {} modules: [
            PatchModule(id: 5, kind: "core.struct.subpatch@1", subpatch: Some("inner")),
            {OUT}
        ], cables: [PatchCable(from: (5, "out"), to: (9, "in"))])"#,
        INNER.replace(
            r#"metadata: Metadata(name: "Inner"),"#,
            r#"metadata: Metadata(name: "Inner"), mode: Stack, copies: 3,"#
        )
    );
    Patch::from_ron(&text)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let graph = parts.controller.graph();
    let sends: Vec<ModuleId> = graph
        .nodes()
        .filter(|(_, node)| node.descriptor.role.link() == Some(kudelma_core::LinkEnd::Send))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(sends.len(), 3);
    for send in sends {
        assert_eq!(
            graph.link_state(send),
            Some(kudelma_core::LinkState::Send { receives: 1 }),
            "{send:?}"
        );
    }
}

/// A probe on a joined Receive's output reads what it plays, as a cable
/// from it does, though the Receive itself does not run (rule 1).
#[test]
fn a_probe_on_a_receive_reads_its_signal() {
    let mut parts = engine();
    let text = patch(
        &format!("{}{}{}{OUT}", constant(1, 0.5), send(2, "bus"), receive(3, "bus")),
        r#"cables: [PatchCable(from: (1, "out"), to: (2, "in")), PatchCable(from: (3, "out"), to: (9, "in"))]"#,
    );
    Patch::from_ron(&text)
        .unwrap()
        .load_into(&mut parts.controller)
        .unwrap();
    let out = kudelma_core::OutputRef {
        module: ModuleId(3),
        port: kudelma_core::output_index!(kudelma_modules::route::RECEIVE, "out"),
    };
    let probe = parts.controller.add_probe(out, kudelma_core::ProbeKind::Meter).unwrap();
    parts.controller.commit().unwrap();
    play(&mut parts, 1024, 64);
    let last = parts
        .telemetry
        .meters()
        .filter(|reading| reading.probe == probe)
        .last()
        .expect("readings");
    assert_eq!(last.last, 0.5);
}
