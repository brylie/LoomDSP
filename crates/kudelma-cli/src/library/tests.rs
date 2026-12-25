use super::*;
use kudelma_modules::{filter, io, osc};
use kudelma_test::TempDir;

/// A change to a patch, for the metadata checks.
type Edit = fn(&mut Patch);

/// The repository's library folder, `patch-library/patches`.
fn library_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches")
}

/// A load check that passes every patch, for tests about the rest of the
/// build.
fn loads(_: &Path) -> Result<Picture, String> {
    Ok(Picture {
        svg: "<svg/>".into(),
        description: "1 module.".into(),
    })
}

/// A small library patch with all the metadata the library needs.
const GOOD: &str = r#"Patch(
    version: 1,
    metadata: Metadata(
        name: "Drone",
        description: "A held sine.",
        authors: ["Kudelma contributors"],
        credit_to: [Credit(name: "Ada Example", work: "Held tones", url: "https://video.example/a")],
        tags: ["drone"],
        license: "CC0-1.0",
    ),
    modules: [(id: 1, kind: "core.osc.oscillator@1"), (id: 2, kind: "core.io.audio-out@1")],
)
"#;

/// A folder holding `files`, each a name and its text.
fn folder_with(label: &str, files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new(label);
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

/// Stems are lower-case letters and digits joined by single hyphens, and
/// never a name the site uses for its own folders.
#[test]
fn a_stem_is_url_safe_and_not_reserved() {
    for good in ["fm-feedback", "polysynth", "fm-feedback-delay1", "a1"] {
        assert!(stem_is_valid(good), "{good}");
    }
    for bad in [
        "",
        "FM",
        "fm feedback",
        "fm--feedback",
        "-fm",
        "fm-",
        "fm_feedback",
        "drône",
        "../x",
    ] {
        assert!(!stem_is_valid(bad), "{bad:?}");
    }
    for reserved in RESERVED_STEMS {
        assert!(!stem_is_valid(reserved), "{reserved} is reserved");
    }
}

/// A credit links only over http or https.
#[test]
fn a_credit_link_is_http_or_https() {
    assert!(link_is_valid("https://video.example/watch?v=1"));
    assert!(link_is_valid("http://ada.example"));
    for bad in [
        "",
        "https://",
        "javascript:alert(1)",
        "ftp://a.example",
        "ada.example",
        "https://a b",
    ] {
        assert!(!link_is_valid(bad), "{bad:?}");
    }
}

/// The build refuses a patch with no name, description, tag, or licence,
/// a credit with no name, and a credit link that is not http or https.
#[test]
fn the_build_refuses_missing_metadata_and_bad_credits() {
    let good = Patch::from_ron(GOOD).unwrap();
    assert_eq!(check_metadata("drone.ron", &good), Ok(()));
    let edits: [(&str, Edit); 7] = [
        ("a name", |p| p.metadata.name.clear()),
        ("a description", |p| p.metadata.description = " ".into()),
        ("at least one tag", |p| p.metadata.tags.clear()),
        ("at least one tag", |p| p.metadata.tags = vec![" ".into()]),
        ("a licence", |p| p.metadata.license = None),
        ("no name", |p| p.metadata.credit_to[0].name.clear()),
        ("http or https", |p| {
            p.metadata.credit_to[0].url = "javascript:alert(1)".into()
        }),
    ];
    for (what, edit) in edits {
        let mut patch = good.clone();
        edit(&mut patch);
        let problem = check_metadata("drone.ron", &patch).expect_err(what);
        assert!(problem.to_string().contains(what), "{problem} names {what}");
        assert!(
            problem.to_string().starts_with("drone.ron: "),
            "{problem} names the file"
        );
    }
}

/// The modules a patch uses include those inside its sub-patch
/// definitions, sorted and once each, and leave out the instance's own
/// structural kind.
#[test]
fn module_kinds_reach_inside_sub_patches() {
    let text = std::fs::read_to_string(library_folder().join("nested-subtractive.ron")).unwrap();
    let patch = Patch::from_ron(&text).unwrap();
    let kinds = module_kinds(&patch);
    assert!(kinds.contains(&filter::SVF.kind()), "the Filter inside: {kinds:?}");
    assert!(
        !kinds.iter().any(|k| k == kudelma_patch::SUBPATCH_KIND),
        "no instance kind: {kinds:?}"
    );
    let mut sorted = kinds.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(kinds, sorted, "sorted, each once");
}

/// The hash is SHA-256, checked against the FIPS 180-4 example for "abc".
#[test]
fn the_hash_is_sha256() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

/// Acceptance: the index holds only what search and the filters need
/// (rule 11), with credited names apart from the authors (ADR-0085).
#[test]
fn the_index_holds_only_the_search_fields() {
    let dir = folder_with("library-index", &[("drone.ron", GOOD)]);
    let entries = read_folder(dir.path(), loads).unwrap();
    let index = index_json(&entries, "2026-12-14T10:00:00Z");
    assert_eq!(index["format"], 1);
    assert_eq!(index["built"], "2026-12-14T10:00:00Z");
    let row = index["patches"][0].as_object().unwrap();
    let keys: Vec<&str> = row.keys().map(String::as_str).collect();
    assert_eq!(keys, ["authors", "credit_to", "license", "name", "stem", "tags"]);
    assert_eq!(row["credit_to"], json!(["Ada Example"]));
    assert_eq!(row["authors"], json!(["Kudelma contributors"]));
}

/// Acceptance: a detail file opens its patch with no index: it names the
/// file, and its size and hash match the copy written beside it.
#[test]
fn a_detail_file_opens_its_patch_alone() {
    let dir = folder_with("library-detail", &[("drone.ron", GOOD)]);
    let out = TempDir::new("library-detail-out");
    let entries = read_folder(dir.path(), loads).unwrap();
    assert_eq!(write(&entries, out.path(), "2026-12-14T10:00:00Z"), Ok(1));
    let details = out.path().join("details");
    let detail: Value = serde_json::from_str(&std::fs::read_to_string(details.join("drone.json")).unwrap()).unwrap();
    let patch = std::fs::read(details.join(detail["file"].as_str().unwrap())).unwrap();
    assert_eq!(patch, GOOD.as_bytes(), "the patch file, unchanged");
    let picture = std::fs::read_to_string(details.join(detail["picture"].as_str().unwrap())).unwrap();
    assert_eq!(picture, "<svg/>");
    assert_eq!(detail["picture_description"], "1 module.");
    assert_eq!(detail["bytes"], patch.len());
    assert_eq!(detail["sha256"], sha256_hex(&patch));
    assert_eq!(detail["description"], "A held sine.");
    assert_eq!(detail["self_playing"], false);
    assert_eq!(detail["featured"], false);
    assert_eq!(
        detail["credit_to"],
        json!([{
            "name": "Ada Example",
            "work": "Held tones",
            "url": "https://video.example/a",
            "sentence": "Idea from Held tones by Ada Example. Ada Example did not make this patch and does not endorse Kudelma.",
        }])
    );
    assert_eq!(detail["modules"], json!([io::AUDIO_OUT.kind(), osc::OSCILLATOR.kind()]));
}

/// A bad stem, a file that is not a patch, a failed load, and an empty
/// folder each stop the build, naming the file.
#[test]
fn the_build_stops_on_a_bad_file() {
    let reserved = folder_with("library-reserved", &[("details.ron", GOOD)]);
    assert_eq!(
        read_folder(reserved.path(), loads).err(),
        Some(Problem::Stem("details.ron".into()))
    );
    let upper = folder_with("library-upper", &[("Drone.ron", GOOD)]);
    assert_eq!(
        read_folder(upper.path(), loads).err(),
        Some(Problem::Stem("Drone.ron".into()))
    );
    let broken = folder_with("library-broken", &[("drone.ron", "Patch(")]);
    assert!(matches!(read_folder(broken.path(), loads), Err(Problem::Patch(file, _)) if file == "drone.ron"));
    let good = folder_with("library-load", &[("drone.ron", GOOD)]);
    let refused = read_folder(good.path(), |_| Err("uses modules this build does not have: x".into()));
    assert!(matches!(refused, Err(Problem::Patch(_, why)) if why.contains("does not have")));
    let empty = folder_with("library-empty", &[("notes.txt", "not a patch")]);
    assert_eq!(read_folder(empty.path(), loads).err(), Some(Problem::Empty));
}

/// The real library builds, and building it twice writes the same bytes:
/// sorted stems, sorted keys, and the time given, not read.
#[test]
fn the_library_builds_the_same_files_twice() {
    let entries = read_folder(&library_folder(), loads).expect("the library builds");
    let stems: Vec<&str> = entries.iter().map(|e| e.stem.as_str()).collect();
    assert!(stems.is_sorted(), "sorted by stem");
    let first = TempDir::new("library-first");
    let second = TempDir::new("library-second");
    write(&entries, first.path(), "2026-12-14T10:00:00Z").unwrap();
    write(&entries, second.path(), "2026-12-14T10:00:00Z").unwrap();
    for relative in ["index.json", "details/fm-feedback.json", "patches/fm-feedback.ron"] {
        let a = std::fs::read(first.path().join(relative)).unwrap();
        let b = std::fs::read(second.path().join(relative)).unwrap();
        assert_eq!(a, b, "{relative} is the same both times");
    }
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(first.path().join("index.json")).unwrap()).unwrap();
    assert_eq!(index["patches"].as_array().unwrap().len(), entries.len());
}

/// The licence terms answer the licence filters as the app does: CC0
/// allows both, a no-derivatives licence allows no change, and a
/// non-commercial one no commercial use.
#[test]
fn license_terms_answer_the_licence_filters() {
    let cc0 = license_terms(Some("CC0-1.0"));
    assert_eq!(
        (cc0["lets_me_change"].as_bool(), cc0["allows_commercial_use"].as_bool()),
        (Some(true), Some(true))
    );
    assert!(
        cc0["url"].as_str().is_some_and(|url| url.starts_with("https://")),
        "{cc0}"
    );
    let nd = license_terms(Some("CC-BY-ND-4.0"));
    assert_eq!(nd["lets_me_change"], false);
    assert_eq!(nd["allows_commercial_use"], true);
    let nc = license_terms(Some("CC-BY-NC-4.0"));
    assert_eq!(nc["lets_me_change"], true);
    assert_eq!(nc["allows_commercial_use"], false);
    let unknown = license_terms(Some("LicenseRef-mine"));
    assert_eq!(unknown["lets_me_change"], false);
    assert_eq!(unknown["allows_commercial_use"], false);
}

/// A `.ron` entry the build cannot look at stops it, rather than leaving
/// that patch out without a word. A folder named like a patch is no patch.
#[cfg(unix)]
#[test]
fn a_file_the_build_cannot_look_at_stops_it() {
    let dir = folder_with("library-dangling", &[("drone.ron", GOOD)]);
    std::fs::create_dir(dir.path().join("folder.ron")).unwrap();
    assert_eq!(read_folder(dir.path(), loads).map(|e| e.len()).ok(), Some(1));
    std::os::unix::fs::symlink(dir.path().join("gone"), dir.path().join("lost.ron")).unwrap();
    let problem = read_folder(dir.path(), loads).err();
    assert!(
        matches!(&problem, Some(Problem::Io(why)) if why.contains("lost.ron")),
        "{problem:?}"
    );
}

/// A patch dropped from the library loses its files at the next build into
/// the same folder. A file the library did not write stays.
#[test]
fn a_dropped_patch_leaves_no_files_behind() {
    let dir = folder_with("library-drop", &[("a.ron", GOOD), ("b.ron", GOOD)]);
    let out = TempDir::new("library-drop-out");
    let build = || {
        write(
            &read_folder(dir.path(), loads).unwrap(),
            out.path(),
            "2026-12-14T10:00:00Z",
        )
    };
    assert_eq!(build(), Ok(2));
    let mine = out.path().join("patches/mine.ron");
    std::fs::write(&mine, "mine").unwrap();
    std::fs::remove_file(dir.path().join("b.ron")).unwrap();
    assert_eq!(build(), Ok(1));
    for (file, there) in [
        ("details/a.json", true),
        ("patches/a.ron", true),
        ("pictures/a.svg", true),
        ("details/b.json", false),
        ("pictures/b.svg", false),
        ("patches/b.ron", false),
    ] {
        assert_eq!(out.path().join(file).exists(), there, "{file}");
    }
    assert!(mine.exists(), "a file no index lists stays");
}

/// An earlier index cannot lead the clean-up out of the output folder.
#[test]
fn an_earlier_index_names_only_valid_stems() {
    let text = r#"{"patches": [{"stem": "../../x"}, {"stem": "ok"}, {}]}"#;
    let out = folder_with("library-stems", &[("index.json", text)]);
    assert_eq!(stems_built_before(out.path()), ["ok"]);
    let bad = folder_with("library-no-index", &[("index.json", "not JSON")]);
    assert!(stems_built_before(bad.path()).is_empty());
}

/// A patch that names audio files is refused, wherever the audio is: in a
/// module, or in the part a slot holds inside a sub-patch. A built-in table
/// has no file, so it is fine.
#[test]
fn a_patch_with_audio_files_is_refused() {
    let modules = "modules: [(id: 1, kind: \"core.osc.oscillator@1\")";
    let with = |data: &str| {
        let text = GOOD.replace(
            modules,
            &format!("modules: [(id: 1, kind: \"core.osc.oscillator@1\", {data})"),
        );
        assert_ne!(text, GOOD);
        text
    };
    let audio = r#"data: {"table": Buffer(file: "Drone.audio/a-1-table.1.flac")}"#;
    let plain = with(audio);
    let held = with(&format!(
        r#"slot: Some(Slot(role: "oscillator", held: {{Module("core.osc.oscillator@1"): Held({audio})}}))"#
    ));
    let definition = format!(
        "subpatches: {{\"x\": SubPatch(modules: [(id: 1, kind: \"core.osc.oscillator@1\", {audio})])}},\n    modules:"
    );
    let inside = GOOD.replace("modules:", &definition);
    for (place, text) in [("a module", plain), ("a held part", held), ("a sub-patch", inside)] {
        let dir = folder_with("library-audio", &[("drone.ron", &text)]);
        let problem = read_folder(dir.path(), loads).err();
        assert_eq!(problem, Some(Problem::Audio("drone.ron".into())), "{place}");
    }
    let builtin = with(r#"data: {"table": Buffer(builtin: "harmonics")}"#);
    let dir = folder_with("library-builtin", &[("drone.ron", &builtin)]);
    assert_eq!(read_folder(dir.path(), loads).map(|e| e.len()).ok(), Some(1));
}
