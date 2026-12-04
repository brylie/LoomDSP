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

/// Each hard limit is past with one more than it allows, and only then: the 4,097th
/// place, too. Converted audio is past none.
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
    assert_eq!(full.files, FILES);
    assert_eq!(full.micros, LENGTH);
    assert_eq!(full.places, PLACES);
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

/// Numbers that are too large stay at the largest, so they cannot come out small.
#[test]
fn amounts_never_wrap() {
    let all = Amounts::ALL.plus(Amounts::ALL);
    assert_eq!(all, Amounts::ALL);
    assert_eq!(all.memory(), u64::MAX);
    assert_eq!(Amounts::default().beyond(all), Amounts::default());
    assert_eq!(all.past(&Limits::PATCH), Some(Limit::Files));
}

/// The words for each limit, when a patch opens and when audio is added. Each
/// number comes from its constant.
#[test]
fn each_limit_has_its_words() {
    let (files, memory) = (size_text(FILES), memory_text(ORIGINALS));
    let (length, places) = (length_text(LENGTH), count_text(PLACES));
    let never = ", which this app never makes";
    let words = [
        (
            Limit::Files,
            format!("it holds more than {files} of audio{never}"),
            format!("the patch would hold more than {files} of audio"),
        ),
        (
            Limit::Memory,
            format!("its audio needs more than {memory} of memory{never}"),
            format!("the patch's audio would need more than {memory} of memory"),
        ),
        (
            Limit::Length,
            format!("it holds more than {length} of audio{never}"),
            format!("the patch would hold more than {length} of audio"),
        ),
        (
            Limit::Places,
            format!("it has audio in more than {places} places{never}"),
            format!("the patch would have audio in more than {places} places"),
        ),
    ];
    for (limit, opened, added) in words {
        assert_eq!((limit.of_opened(), limit.to_string()), (opened, added));
    }
    let converted = memory_text(CONVERTED);
    assert_eq!(
        Limit::Rate(192_000).to_string(),
        format!(
            "the patch's audio would need more than {converted} of memory at 192 kHz. Choose a lower sample rate in Preferences"
        )
    );
    assert_eq!(rate_text(44_100.0), "44.1 kHz");
}

/// The words of today's limits, as the specification gives them.
#[test]
fn the_words_are_those_of_the_spec() {
    assert_eq!(
        Limit::Files.of_opened(),
        "it holds more than 64 MB of audio, which this app never makes"
    );
    assert_eq!(
        Limit::Length.to_string(),
        "the patch would hold more than 30 minutes of audio"
    );
    assert_eq!(
        Limit::Places.to_string(),
        "the patch would have audio in more than 4,096 places"
    );
    assert_eq!(
        file_too_large(Some(70 * MB), 52 * MB + 999_999),
        "as a patch file it is 70 MB, and the patch has room for 52 MB more. A patch can hold 64 MB of audio"
    );
    assert_eq!(
        file_too_large(None, 52 * MB + 999_999),
        "as a patch file it is more than 52 MB, and the patch has room for 52 MB more. A patch can hold 64 MB of audio"
    );
}

/// A length reads in minutes, and a count with commas.
#[test]
fn lengths_and_counts_read_plainly() {
    let lengths = [0, 30 * MICROS, 60 * MICROS, 10 * 60 * MICROS, 30 * 60 * MICROS];
    assert_eq!(
        lengths.map(length_text),
        ["0 seconds", "30 seconds", "1 minute", "10 minutes", "30 minutes"]
    );
    let counts = [0, 999, 1_000, 4_096, 1_234_567];
    assert_eq!(counts.map(count_text), ["0", "999", "1,000", "4,096", "1,234,567"]);
}

/// The promise of the specification: at `WHOLE_RATE`, the whole length in stereo fits
/// each memory limit, and at the next common rate it does not. So every patch within
/// the limits plays whole up to that rate, and the constant is as high as it can be.
#[test]
fn every_patch_plays_whole_up_to_the_whole_rate() {
    const COMMON: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
    let stereo = |rate: u32| LENGTH * u64::from(rate) / MICROS * 2 * 4;
    let fits = |rate: u32| stereo(rate) <= ORIGINALS.min(CONVERTED);
    let highest = COMMON.into_iter().filter(|&rate| fits(rate)).max();
    assert_eq!(highest, Some(WHOLE_RATE));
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
