//! Tests for `kudelma render`, run on the built binary.

use kudelma_test::TempDir;
use std::path::Path;
use std::process::{Command, Output};

/// Renders `subtractive.ron` with `notes` notes of 4 frames each, so two MIDI
/// events fall in every 4 frames.
fn render(output: &Path, notes: usize, block: usize) -> Output {
    let patch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron");
    let mut command = Command::new(env!("CARGO_BIN_EXE_kudelma"));
    command.arg("render").arg(patch).arg("-o").arg(output);
    command.args(["--seconds", "0.1", "--sample-rate", "48000", "--note-length", "0.0001"]);
    command.arg("--block").arg(block.to_string());
    for _ in 0..notes {
        command.args(["--note", "60"]);
    }
    command.output().unwrap()
}

/// More MIDI events in one buffer than the queue holds would lose notes, so
/// the render fails and an older file stays as it was.
#[test]
fn a_full_midi_queue_is_an_error_and_keeps_the_old_file() {
    let temp = TempDir::new("cli-render-full");
    let wave = temp.path().join("render.wav");
    std::fs::write(&wave, "an older file").unwrap();
    let out = render(&wave, 513, 4096);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("error: 1026 MIDI events fall in one buffer of 4096 frames"),
        "{stderr}"
    );
    assert!(stderr.contains("Use a smaller --block."), "{stderr}");
    assert_eq!(std::fs::read(&wave).unwrap(), b"an older file");
}

/// A buffer with exactly as many events as the queue holds loses none: the file
/// is the same as with small buffers.
#[test]
fn an_exactly_full_midi_queue_renders_every_note() {
    let temp = TempDir::new("cli-render-fits");
    let (large, small) = (temp.path().join("large.wav"), temp.path().join("small.wav"));
    for (path, block) in [(&large, 2048), (&small, 128)] {
        let out = render(path, 512, block);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
    assert!(std::fs::read(&large).unwrap() == std::fs::read(&small).unwrap());
}
