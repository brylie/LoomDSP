use super::*;
use crate::audio_file::MB;

/// What needs this much, in MB.
fn needs(files: u64, originals: u64, converted: u64, silent: usize) -> Needs {
    Needs {
        amounts: Amounts {
            files: files * MB,
            originals: originals * MB,
            converted: converted * MB,
            ..Amounts::default()
        },
        silent,
        rate: 192_000.0,
        limits: Limits::PATCH,
    }
}

/// The titles and the sentences of the question, in their order.
#[test]
fn the_question_says_what_applies() {
    let trust = "Open it only if you trust where it came from.";
    let silent = "At 192 kHz, 3 files will be silent. A lower sample rate brings them back.";
    let large = "\"Choir.ron\" holds 180 MB of audio. The usual limit is 64 MB. It needs about 350 MB of memory.";
    let tiny = "\"Choir.ron\" holds 2 MB of audio, but needs about 690 MB of memory.";
    let titles = [
        "Open \"Choir.ron\" with large audio?",
        "Open \"Choir.ron\" with some audio silent?",
    ];
    let cases = [
        (needs(180, 200, 150, 0), titles[0], format!("{large} {trust}")),
        (needs(2, 345, 345, 0), titles[0], format!("{tiny} {trust}")),
        (needs(180, 200, 150, 3), titles[0], format!("{large} {silent} {trust}")),
        (needs(64, 256, 256, 3), titles[1], format!("{silent} {trust}")),
    ];
    for (needs, title, text) in cases {
        assert!(needs.asks());
        assert_eq!(
            (
                needs.title(Way::Open, "Choir.ron").as_str(),
                needs.question(Way::Open, "Choir.ron", None)
            ),
            (title, text)
        );
    }
    assert!(!needs(64, 256, 256, 0).asks());
    let one = needs(0, 0, 0, 1).question(Way::Open, "a", Some("Song.ron"));
    let silent = "At 192 kHz, 1 file will be silent. A lower sample rate brings it back.";
    assert_eq!(one, format!("{silent} Opening it replaces \"Song.ron\". {trust}"));
}

/// A recovery copy is restored.
#[test]
fn a_copy_is_restored() {
    let needs = needs(180, 200, 150, 0);
    assert_eq!(
        needs.title(Way::Restore, "Untitled"),
        "Restore \"Untitled\" with large audio?"
    );
    let text = needs.question(Way::Restore, "Untitled", Some("Song.ron"));
    let end = "Restoring it replaces \"Song.ron\". Restore it only if you trust the patch it came from.";
    assert!(text.ends_with(end), "{text}");
}

/// Memory is left out when there is none.
#[test]
fn no_memory_is_not_said() {
    let needs = needs(70, 0, 0, 0);
    let text = needs.question(Way::Open, "a", None);
    let start = "\"a\" holds 70 MB of audio. The usual limit is 64 MB. Open it only";
    assert!(text.starts_with(start), "{text}");
    assert_eq!(needs.reasons(), "it holds 70 MB of audio");
}

/// The lines in the terminal, for a run with nobody to ask and for one that a control
/// client drives.
#[test]
fn the_terminal_hears_why() {
    let holds = "it holds 180 MB of audio and needs about 350 MB of memory";
    let silent = "3 files would be silent at 192 kHz";
    let one = "1 file would be silent at 192 kHz";
    let cases = [
        (needs(180, 200, 150, 0), holds.to_string(), ""),
        (needs(180, 200, 150, 3), format!("{holds}, and {silent}"), ""),
        (needs(0, 0, 0, 3), silent.to_string(), " without them"),
        (needs(0, 0, 0, 1), one.to_string(), " without it"),
    ];
    for (needs, why, without) in cases {
        assert_eq!(
            needs.not_opened("big.ron"),
            format!("Could not open \"big.ron\": {why}. Use --large-audio to open it{without}.")
        );
        assert_eq!(
            needs.not_open_yet("big.ron"),
            format!("\"big.ron\" is not open yet: {why}. Answer with open-anyway or cancel.")
        );
    }
}

/// A name in a question can not read as a sentence, hides nothing, and is cut.
#[test]
fn names_stand_in_quotes() {
    let needs = needs(180, 200, 150, 0);
    let title = needs.title(Way::Open, "a\" b\u{202e}.ron");
    assert_eq!(title, "Open \"a' b.ron\" with large audio?");
    let text = needs.question(Way::Open, "a", Some("b\"\u{1b}c"));
    assert!(text.contains("Opening it replaces \"b'c\"."), "{text}");
    let long = "x".repeat(10_000);
    let said = [
        needs.title(Way::Open, &long),
        needs.question(Way::Open, &long, Some(&long)),
        needs.not_open_yet(&long),
    ];
    assert!(said.iter().all(|said| said.chars().count() < 500), "{said:?}");
}
