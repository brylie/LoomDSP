//! What the app says about the patch's Scale and Tuning module
//! (`docs/design/scale-and-tuning.md`).

use crate::tests::app_with_text;

/// A patch with two Scale and Tuning modules, 1 and 4, and a follower in a
/// loop through the follow edge of module 1.
const TWO_SCALES: &str = r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 1, kind: "core.pitch.scale@1"),
        PatchModule(id: 2, kind: "test.follow@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.pitch.scale@1"),
    ],
    cables: [
        PatchCable(from: (2, "root"), to: (1, "trigger")),
        PatchCable(from: (2, "root"), to: (3, "in")),
    ],
)"#;

/// The status line says a loop runs through the patch scale, and warns that
/// the second Scale and Tuning module is not used.
#[test]
fn the_status_line_names_the_follow_loop_and_the_unused_scale() {
    let app = app_with_text(TWO_SCALES);
    let loops = app.loops_text();
    assert_eq!(
        loops,
        "1 feedback loop, 1 automatic 1-sample delay (dashed), 1 loop through the patch scale"
    );
    assert_eq!(
        app.unused_scales_text().as_deref(),
        Some("This patch has 2 Scale and Tuning modules. Only Scale and Tuning 1 is used.")
    );
}

/// The patch map's loop says it runs through the patch scale, which no
/// cable on the canvas shows.
#[test]
fn the_patch_map_says_the_loop_runs_through_the_patch_scale() {
    let app = app_with_text(TWO_SCALES);
    let group = app.session.patch_map.structure.loops.first().expect("one loop");
    assert!(
        group
            .delays
            .ends_with("Runs through the patch scale, which no cable shows"),
        "{}",
        group.delays
    );
}

/// With one Scale and Tuning module there is no warning.
#[test]
fn one_scale_module_gives_no_warning() {
    let one = TWO_SCALES.replace(
        r#"        PatchModule(id: 4, kind: "core.pitch.scale@1"),
"#,
        "",
    );
    let app = app_with_text(&one);
    assert_eq!(app.unused_scales_text(), None);
}
