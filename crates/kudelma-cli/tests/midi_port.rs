//! Tests for `kudelma midi-port`, run on the built binary
//! (`docs/design/audio-qa.md`, Virtual MIDI controllers).

use std::io::Write;
use std::process::{Command, Stdio};

/// Runs `kudelma midi-port` with `args`, writes `input` to its standard input,
/// and returns the exit status, stdout, and stderr.
fn midi_port(args: &[&str], input: &str) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kudelma"))
        .arg("midi-port")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Err(e) = child.stdin.take().unwrap().write_all(input.as_bytes()) {
        // The command exits at once when it cannot make the port, so its
        // standard input may be closed already. The exit status decides.
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "{e}");
    }
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Where virtual ports exist, the command prints the input name, plays the
/// lines, reports a bad one, and exits with status 0 at the end of input.
/// Where they do not (Windows, or Linux without the ALSA sequencer), it
/// says why and exits with status 2. Either way the run is checked, so the
/// test runs everywhere.
#[test]
fn plays_the_lines_or_says_why_it_cannot() {
    let name = format!("Kudelma cli test {}", std::process::id());
    let (status, stdout, stderr) = midi_port(&[&name, "--channel", "2"], "on 60\nbad\nwait 1\noff 60\non 62\n");
    if status == 2 {
        // The MIDI library may print its own lines first, as ALSA does
        // when it finds no sequencer.
        assert!(stderr.contains("error: "), "{stderr}");
        assert!(stdout.is_empty(), "{stdout}");
        return;
    }
    assert_eq!(status, 0, "stderr: {stderr}");
    assert!(stdout.starts_with("MIDI input: "), "{stdout}");
    assert!(stdout.contains(&name), "{stdout}");
    assert!(stderr.contains("line 2: cannot read `bad`"), "{stderr}");
}

/// A channel outside 1 to 16 is refused before any port is made.
#[test]
fn a_channel_out_of_range_is_refused() {
    let (status, _, stderr) = midi_port(&["Kudelma cli test", "--channel", "17"], "");
    assert_eq!(status, 2, "clap's usage error: {stderr}");
    assert!(stderr.contains("--channel"), "{stderr}");
}
