use super::*;

/// A place at the top level.
fn top(module: u32, slot: &str) -> DataPlace {
    DataPlace {
        definition: None,
        module,
        held: None,
        slot: slot.to_string(),
    }
}

/// Names that stay in one folder next to the patch, in any language.
#[test]
fn plain_names_are_allowed() {
    for reference in [
        "Song's best!.audio/a.wav",
        "Song.audio/a-6-table.1.wav",
        "Äänitys 2 (live).audio/kick.wav",
        "日本語.audio/a.wav",
        "Song_~0123456789abcdef.audio/K_i~c%k-1.2.wav",
    ] {
        assert_eq!(check(reference), Ok(()), "{reference}");
    }
}

/// Names that could reach another folder, hide what they are, or not exist on
/// one of the systems.
#[test]
fn other_names_are_refused() {
    let long_folder = format!("{}.audio/a.wav", "x".repeat(95));
    let long_file = format!("Song.audio/{}.wav", "x".repeat(197));
    for reference in [
        "",
        "/",
        "a.wav",
        "Song.audio",
        "Song.audio/",
        "/a.wav",
        "../a.wav",
        "../Song.audio/a.wav",
        "/Song.audio/a.wav",
        "Song.audio//a.wav",
        "Song.audio/../a.wav",
        "Song.audio/b/a.wav",
        "Song.audio/..wav",
        "Song.audio/.a.wav",
        "Song.audio\\a.wav",
        "C:Song.audio/a.wav",
        "C:/Song.audio/a.wav",
        "\\\\host\\share.audio/a.wav",
        ".audio/a.wav",
        ".hidden.audio/a.wav",
        " Song.audio/a.wav",
        "Song.audio /a.wav",
        "Song.audio./a.wav",
        "Song/a.wav",
        "Song.audio/a.mp3",
        "Song.audio/a.wav ",
        "Song.audio/a.wav:stream.wav",
        "Song.audio/ä.wav",
        "Song.audio/a b.wav",
        "Song.audio/a\0.wav",
        "So\nng.audio/a.wav",
        "So\u{202e}ng.audio/a.wav",
        "So\u{fff9}ng.audio/a.wav",
        "So\u{e0041}ng.audio/a.wav",
        "So\u{ad}ng.audio/a.wav",
        "So\"ng.audio/a.wav",
        "So*ng.audio/a.wav",
        "Song?.audio/a.wav",
        "<Song>.audio/a.wav",
        "So|ng.audio/a.wav",
        "CON.audio/a.wav",
        "con .audio/a.wav",
        "Lpt1.x.audio/a.wav",
        "COM\u{b9}.audio/a.wav",
        "Song.audio/nul.wav",
        "Song.audio/COM9.1.wav",
        long_folder.as_str(),
        long_file.as_str(),
    ] {
        assert_eq!(check(reference), Err(BadName), "{reference:?}");
    }
    assert!(folder_is_allowed("common.audio"), "only the whole word is kept");
}

/// Each kind of place has its own name, and each name is one we know again.
#[test]
fn a_name_says_whose_audio_it_is() {
    let voice = DataPlace {
        definition: Some("voice".into()),
        ..top(3, "table")
    };
    let held = DataPlace {
        held: Some("loom.osc.wavetable@1".into()),
        ..top(6, "table")
    };
    let odd = DataPlace {
        definition: Some("ä.b".into()),
        ..top(3, "a_b-c")
    };
    for (place, name) in [
        (top(6, "table"), "a-6-table.1.wav"),
        (voice, "a-voice.3-table.1.wav"),
        (held, "a-6.held.loom%2Eosc%2Ewavetable%401-table.1.wav"),
        (odd, "a-%C3%A4%2Eb.3-a%5Fb%2Dc.1.wav"),
    ] {
        assert_eq!(file_of(&place, 1), name);
        assert!(file_is_allowed(name));
        assert_eq!(number_in(name), Some(1), "{name}");
    }
}

/// A long name is cut, even inside a `%XX`, and its hash keeps two names that
/// start alike apart.
#[test]
fn a_long_name_is_cut_and_hashed() {
    let long = |end: &str| {
        let place = DataPlace {
            definition: Some(format!("x{}{end}", "ä".repeat(60))),
            ..top(3, "table")
        };
        file_of(&place, 4_294_967_295)
    };
    let (first, second) = (long("1"), long("2"));
    assert_ne!(first, second);
    for name in [first, second] {
        assert!(file_is_allowed(&name), "{name}");
        assert_eq!(number_in(&name), Some(u32::MAX), "{name}");
    }
    assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325, "the published start value");
    assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c, "a published result");
}

/// A player's own files are not ours, however close their names are.
#[test]
fn other_files_are_not_ours() {
    for name in [
        "12-kick.wav",
        "kick.wav",
        "a-6-table.wav",
        "a-6-table..wav",
        "a-6-table.x.wav",
        "a-6-table.+1.wav",
        "a-6-table.4294967296.wav",
        "a-6.1.wav",
        "a-.1.wav",
        "a-6-ta%2.1.wav",
        "a-6-ta_ble.1.wav",
        "a-6-table~0123456789abcdef.1.wav",
        "A-6-table.1.wav",
        "a-6-table.1.WAV",
    ] {
        assert_eq!(number_in(name), None, "{name}");
    }
}

/// Every patch name gives a folder that is allowed, and an ordinary one keeps
/// its name.
#[test]
fn every_patch_has_a_folder() {
    assert_eq!(folder_of("Song.ron"), "Song.audio");
    assert_eq!(folder_of("Song.v2.ron"), "Song.v2.audio");
    assert_eq!(folder_of("Äänitys 2 (live).ron"), "Äänitys 2 (live).audio");
    assert_eq!(folder_of("a_b.ron"), "a_b.audio");
    // The hash is part of the name on disk, so it must never change.
    assert_eq!(folder_of("a:b.ron"), "a_b~55e315f70f1bd731.audio");
    let longest = format!("{}.ron", "x".repeat(94));
    assert_eq!(folder_of(&longest), format!("{}.audio", "x".repeat(94)));
    for file in [
        "",
        " ",
        ".ron",
        "\u{202e}.ron",
        "com1.x.ron",
        "nul.ron",
        ".hidden.ron",
        " a.ron",
        "Song",
        "Song.RON",
    ] {
        let folder = folder_of(file);
        assert!(folder_is_allowed(&folder), "{folder:?}");
    }
}

/// Two patch names never give one folder, however they are changed to fit.
#[test]
fn no_two_patches_share_a_folder() {
    let long = "長い名前".repeat(20);
    let made = folder_of("a:b.ron").replace(".audio", ".ron");
    let names = [
        "a_b.ron".to_string(),
        "a:b.ron".into(),
        "a/b.ron".into(),
        "a?b.ron".into(),
        "a\u{200b}b.ron".into(),
        made,
        format!("{long}1.ron"),
        format!("{long}2.ron"),
        "nul.ron".into(),
        "_nul.ron".into(),
        ".hidden.ron".into(),
        "_.hidden.ron".into(),
        "Song.ron".into(),
        "Song".into(),
        "Song.RON".into(),
        "Song.ron.ron".into(),
    ];
    let folders: std::collections::BTreeSet<String> = names.iter().map(|name| folder_of(name)).collect();
    assert_eq!(folders.len(), names.len(), "{folders:?}");
    for folder in &folders {
        assert!(folder_is_allowed(folder), "{folder:?}");
    }
}
