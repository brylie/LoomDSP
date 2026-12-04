use super::*;

/// Amounts of audio, in this order: files, originals, converted, length, places.
fn amounts([files, originals, converted, micros, places]: [u64; 5]) -> Amounts {
    Amounts {
        files,
        originals,
        converted,
        micros,
        places,
    }
}

/// Each hard limit is past with one more than it allows, and only then. Converted
/// audio is past none.
#[test]
fn a_limit_is_past_with_one_more() {
    let limits = Limits::PATCH;
    let full = limits.room();
    assert_eq!(full.past(&limits), None);
    let one = [
        ([1, 0, 0, 0, 0], Some(Limit::Files)),
        ([0, 1, 0, 0, 0], Some(Limit::Memory)),
        ([0, 0, 1, 0, 0], None),
        ([0, 0, 0, 1, 0], Some(Limit::Length)),
        ([0, 0, 0, 0, 1], Some(Limit::Places)),
    ];
    for (more, past) in one {
        assert_eq!(full.plus(amounts(more)).past(&limits), past);
    }
    assert_eq!(full.files, 512_000_000);
    assert_eq!(full.micros, 1_800_000_000);
}

/// What is past a limit already may stay, and may become less.
#[test]
fn only_more_than_now_is_past() {
    let limits = Limits::PATCH;
    let now = limits.room().plus(amounts([2, 0, 0, 0, 0]));
    assert_eq!(now.past_more(&now, &limits), None);
    let more = now.plus(amounts([0, 0, 0, 1, 0]));
    assert_eq!(more.past_more(&now, &limits), Some(Limit::Length));
}

/// The asking points are past with one byte more. Memory is both kinds together.
#[test]
fn an_asking_point_asks_with_one_more() {
    let limits = Limits::PATCH;
    assert!(!amounts([limits.ask_files, 0, 0, 0, 0]).asks(&limits));
    assert!(amounts([limits.ask_files + 1, 0, 0, 0, 0]).asks(&limits));
    let half = limits.ask_memory / 2;
    assert!(!amounts([0, half, half, 0, 0]).asks(&limits));
    assert!(amounts([0, half, half + 1, 0, 0]).asks(&limits));
}

/// Numbers that are too large stay at the largest, so they cannot come out small.
#[test]
fn amounts_never_wrap() {
    let all = Amounts::ALL.plus(Amounts::ALL);
    assert_eq!(all, Amounts::ALL);
    assert_eq!(all.memory(), u64::MAX);
    assert_eq!(Amounts::default().beyond(all), Amounts::default());
    assert_eq!(all.past(&Limits::PATCH), Some(Limit::Files));
}

/// The words for each limit, when a patch opens and when audio is added.
#[test]
fn each_limit_has_its_words() {
    let words = [
        (
            Limit::Files,
            "it holds more than 512 MB of audio",
            "the patch would hold more than 512 MB of audio",
        ),
        (
            Limit::Memory,
            "its audio needs more than 1 GB of memory",
            "the patch's audio would need more than 1 GB of memory",
        ),
        (
            Limit::Length,
            "it holds more than 30 minutes of audio",
            "the patch would hold more than 30 minutes of audio",
        ),
        (
            Limit::Places,
            "it has audio in more than 4,096 places",
            "the patch would have audio in more than 4,096 places",
        ),
    ];
    for (limit, opened, added) in words {
        assert_eq!((limit.of_opened(), limit.to_string()), (opened, added.to_string()));
    }
    assert_eq!(
        Limit::Rate(192_000).to_string(),
        "the patch's audio would need more than 1 GB of memory at 192 kHz. Choose a lower sample rate in Preferences"
    );
    assert_eq!(rate_text(44_100.0), "44.1 kHz");
}

/// Sizes are rounded up, so what is past a limit never reads as the limit.
#[test]
fn sizes_are_rounded_up() {
    let files = [0, 1, 64 * MB, 64 * MB + 200_000, 71 * MB, 512 * MB];
    assert_eq!(
        files.map(size_text),
        ["0 MB", "1 MB", "64 MB", "65 MB", "71 MB", "512 MB"]
    );
    let memory = [0, 1, 512 * MB, 513 * MB, 690 * MB, 990 * MB];
    assert_eq!(
        memory.map(memory_text),
        ["0 MB", "10 MB", "520 MB", "520 MB", "690 MB", "990 MB"]
    );
    let large = [999 * MB, 1_000 * MB, 1_000 * MB + 1, 1_450 * MB, 2 * GB];
    assert_eq!(large.map(memory_text), ["1 GB", "1 GB", "1.1 GB", "1.5 GB", "2 GB"]);
}
