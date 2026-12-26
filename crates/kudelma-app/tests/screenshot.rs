//! Smoke test for `kudelma-app --screenshot` and `--screenshot-window`: they
//! render an example patch to a PNG file and exit with status 0. Skipped
//! where no GPU adapter is found, unless `KUDELMA_REQUIRE_GPU=1` is set: then a
//! missing adapter fails the test. The macOS and Windows CI jobs set it, so
//! a skip there cannot pass for a test that drew the canvas (#5).

use std::path::{Path, PathBuf};
use std::process::Command;

fn subtractive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron")
}

/// The subtractive example with modulation, so it has badges, modulation
/// lines, and range arcs. Cutoff has two sources, so an arc drag that
/// picks one changes its arc. Module 12 is a button whose `on` is
/// modulated, which has no range arc. Written next to the images, as
/// `name`: tests run in parallel, so each needs its own file.
fn modulated(name: &str) -> PathBuf {
    let source = std::fs::read_to_string(subtractive()).expect("example patch");
    // No newline in it: a checkout on Windows may end its lines with CRLF.
    let modules = "    modules: [";
    assert!(source.contains(modules), "the patch lists its modules");
    let source = source.replacen(
        modules,
        &format!("{modules}\n        PatchModule(id: 12, kind: \"core.control.button@1\"),"),
        1,
    );
    let end = source.rfind(')').expect("a patch ends with `)`");
    let patch = format!(
        "{}    modulation: [\n        \
         (source: (5, \"out\"), target: (4, \"cutoff\"), depth: 0.25),\n        \
         (source: (7, \"out\"), target: (4, \"cutoff\"), depth: -0.5),\n        \
         (source: (7, \"out\"), target: (4, \"resonance\"), depth: 0.4),\n        \
         (source: (5, \"out\"), target: (12, \"on\"), depth: 1.0),\n    ],\n)\n",
        &source[..end]
    );
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, patch).expect("patch written");
    path
}

/// Runs the app on the subtractive example with these arguments and returns
/// the decoded image as (width, height, RGBA pixels), or `None` when there
/// is no GPU.
fn screenshot(name: &str, args: &[&str]) -> Option<(u32, u32, Vec<u8>)> {
    screenshot_of(&subtractive(), name, args)
}

fn screenshot_of(patch: &Path, name: &str, args: &[&str]) -> Option<(u32, u32, Vec<u8>)> {
    capture(patch, "--screenshot", name, args)
}

/// Like [`screenshot`], for the whole window.
fn window(name: &str, args: &[&str]) -> Option<(u32, u32, Vec<u8>)> {
    capture(&subtractive(), "--screenshot-window", name, args)
}

/// The `--frames` test patch: see the comment at its top.
fn running() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/patches/running.ron")
}

/// True when `KUDELMA_REQUIRE_GPU` is set to `1`: a missing GPU adapter is
/// then a failure, not a skip.
fn gpu_required() -> bool {
    std::env::var("KUDELMA_REQUIRE_GPU").is_ok_and(|value| value == "1")
}

fn capture(patch: &Path, flag: &str, name: &str, args: &[&str]) -> Option<(u32, u32, Vec<u8>)> {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&out);
    let result = Command::new(env!("CARGO_BIN_EXE_kudelma-app"))
        .arg(patch)
        .arg(flag)
        .arg(&out)
        .args(args)
        .output()
        .expect("kudelma-app runs");
    let stderr = String::from_utf8_lossy(&result.stderr);
    // Must match `screenshot::NO_GPU`.
    if stderr.contains("no GPU adapter") {
        assert!(!gpu_required(), "KUDELMA_REQUIRE_GPU is set, but {stderr}");
        eprintln!("skipped: {stderr}");
        return None;
    }
    assert!(result.status.success(), "kudelma-app failed: {stderr}");

    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&out).expect("PNG written")));
    let mut reader = decoder.read_info().expect("a PNG header");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a sane size")];
    let info = reader.next_frame(&mut pixels).expect("PNG data");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    pixels.truncate(info.buffer_size());
    Some((info.width, info.height, pixels))
}

/// The RGBA pixels of a rectangle in an image `width` pixels wide.
fn crop(pixels: &[u8], width: u32, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> Vec<u8> {
    let row = |r: u32| &pixels[((r * width + x.start) * 4) as usize..((r * width + x.end) * 4) as usize];
    y.flat_map(row).copied().collect()
}

/// Number of distinct colours, to tell a drawn patch from a flat fill.
fn colours(pixels: &[u8]) -> usize {
    let mut seen: Vec<[u8; 4]> = pixels.as_chunks::<4>().0.to_vec();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

#[test]
fn renders_an_example_patch() {
    let Some((width, height, pixels)) = screenshot("subtractive.png", &["--size", "320x200"]) else {
        return;
    };
    assert_eq!((width, height), (320, 200));
    // Tiles, cables, knobs, and text give many colours. A blank canvas has
    // only the background and the grid dots.
    assert!(colours(&pixels) > 50, "only {} colours", colours(&pixels));
}

#[test]
fn renders_at_a_scale_with_focus() {
    let focused = |name, focus| {
        screenshot(
            name,
            &["--size", "240x320", "--scale", "2", "--zoom", "1", "--focus", focus],
        )
    };
    let Some((width, height, cutoff)) = focused("focus-cutoff.png", "4:cutoff") else {
        return;
    };
    assert_eq!((width, height), (480, 640));
    assert!(colours(&cutoff) > 50, "only {} colours", colours(&cutoff));
    // Both views centre on the same module at the same zoom, so only the
    // focus ring and the value text move. If focus were not drawn, the
    // images would be the same.
    let (_, _, resonance) = focused("focus-resonance.png", "4:resonance").expect("a GPU, as above");
    assert_ne!(cutoff, resonance, "focus changed nothing in the image");
}

/// The pointer, a pinned badge, hover text, and a drag change the image.
#[test]
fn renders_pointer_pin_and_drags() {
    let patch = modulated("modulated-drags.ron");
    let view = ["--size", "350x200", "--zoom", "2", "--center", "4:cutoff"];
    let image = |name: &str, extra: &[&str]| screenshot_of(&patch, name, &[&view[..], extra].concat()).map(|i| i.2);
    let Some(plain) = image("plain.png", &[]) else {
        return;
    };
    for (name, extra) in [
        ("hover.png", &["--pointer", "4:cutoff", "--hover-text"][..]),
        ("pin.png", &["--pin", "5:out"]),
        ("wire.png", &["--pointer", "4:resonance", "--wire", "3:out"]),
        // Pulls the cable from the saw off the filter input.
        ("pulled.png", &["--pointer", "4:resonance", "--wire", "4:in"]),
    ] {
        let pixels = image(name, extra).expect("a GPU, as for the plain image");
        assert_ne!(pixels, plain, "{name} looks like the plain image");
    }

    // With 7:out pinned, an arc drag on cutoff shows only 7's assignment,
    // so the arc changes. Nothing else differs between the two images.
    let pinned = image("pinned.png", &["--pin", "7:out"]).expect("a GPU");
    let dragging = image("depth.png", &["--pin", "7:out", "--depth", "4:cutoff"]).expect("a GPU");
    assert_ne!(dragging, pinned, "the arc drag did not change the arc");
}

/// The whole window, at the app's window size, with the inspector showing
/// the selected module. No audio device or MIDI port is opened: the stats
/// bar says so, and the run needs neither.
#[test]
fn renders_the_whole_window_with_a_selection() {
    let Some((width, height, selected)) = window("window.png", &["--select", "4"]) else {
        return;
    };
    assert_eq!((width, height), (1440, 900));
    assert!(colours(&selected) > 50, "only {} colours", colours(&selected));
    // Antialiased text gives each strip hundreds of colours. Without its
    // labels a strip has about ten: the background and widget shapes. The
    // strips stay clear of the canvas, which draws its own text.
    let inspector = 1440 - 270;
    for (name, x, y) in [
        ("toolbar", 0..1440, 0..30),
        ("inspector", inspector..1440, 50..870),
        ("stats bar", 0..1440, 882..900),
    ] {
        let n = colours(&crop(&selected, width, x, y));
        assert!(n > 50, "the {name} has only {n} colours, so its text is missing");
    }
    // Without a selection the inspector shows no module rows, and the
    // selected tile has no outline.
    let (_, _, plain) = window("window-plain.png", &[]).expect("a GPU, as above");
    assert_ne!(selected, plain, "the selection changed nothing in the image");
}

/// --size and --scale set the image size, and the canvas options apply to
/// the canvas inside the window. The zoom leaves room for Multimode Filter's knobs below
/// its face, since the view centres on the focused module.
#[test]
fn renders_the_window_at_a_size_with_canvas_options() {
    let image = |name, focus| {
        window(
            name,
            &["--size", "640x400", "--scale", "2", "--zoom", "1.2", "--focus", focus],
        )
    };
    let Some((width, height, cutoff)) = image("window-cutoff.png", "4:cutoff") else {
        return;
    };
    assert_eq!((width, height), (1280, 800));
    let (_, _, resonance) = image("window-resonance.png", "4:resonance").expect("a GPU, as above");
    assert_ne!(cutoff, resonance, "focus changed nothing in the image");
}

/// --frames runs the engine before the window is drawn, so the lit light,
/// the full meter, and the live dot change the image.
#[test]
fn renders_the_window_after_running_the_engine() {
    let patch = running();
    let Some((_, _, still)) = capture(&patch, "--screenshot-window", "window-still.png", &[]) else {
        return;
    };
    let (_, _, ran) =
        capture(&patch, "--screenshot-window", "window-ran.png", &["--frames", "4800"]).expect("a GPU, as above");
    assert_ne!(still, ran, "running the engine changed nothing in the image");
}

#[test]
fn a_window_with_an_unknown_module_fails() {
    let result = Command::new(env!("CARGO_BIN_EXE_kudelma-app"))
        .arg(subtractive())
        .arg("--screenshot-window")
        .arg(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("unused-window.png"))
        .args(["--select", "999"])
        .output()
        .expect("kudelma-app runs");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("no module 999"));
}

fn fails(patch: &Path, args: &[&str]) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_kudelma-app"))
        .arg(patch)
        .arg("--screenshot")
        .arg(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("unused.png"))
        .args(args)
        .output()
        .expect("kudelma-app runs");
    assert!(!result.status.success());
    String::from_utf8_lossy(&result.stderr).into_owned()
}

#[test]
fn an_unknown_control_fails() {
    assert!(fails(&subtractive(), &["--focus", "4:nope"]).contains("no control for parameter `nope`"));
    assert!(
        fails(&subtractive(), &["--pointer", "4:nope"])
            .contains("no control, port, light, meter, or data widget `nope`")
    );
}

#[test]
fn a_depth_drag_needs_a_knob() {
    let error = fails(&modulated("modulated-knob.ron"), &["--depth", "12:on"]);
    assert!(error.contains("is not a knob"), "{error}");
}

#[test]
fn a_pin_without_a_badge_fails() {
    assert!(fails(&subtractive(), &["--pin", "5:out"]).contains("no badge to pin"));
}
