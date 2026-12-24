//! Tests of the shared folder of recordings, with made-up files.

use super::*;
use crate::review::read::digest_bytes;

/// Two made-up recordings whose listed hashes are those of `first` and
/// `second`.
fn list(first: &[u8], second: &[u8]) -> Vec<Recording> {
    let mut list = recordings();
    list.truncate(2);
    list[0].sha256 = digest_bytes(first);
    list[1].sha256 = digest_bytes(second);
    list
}

/// A folder that is given wins over the variable, the variable is used
/// when none is given, and with neither the error names the variable.
#[test]
fn the_folder_is_given_or_set_once() {
    let given = Path::new("/given");
    assert_eq!(folder(Some(given), Some("/set".into())).unwrap(), given);
    assert_eq!(folder(None, Some("/set".into())).unwrap(), Path::new("/set"));
    for variable in [None, Some(OsString::new())] {
        assert!(folder(None, variable).unwrap_err().to_string().contains(VARIABLE));
    }
}

/// A file is ready only when its bytes are the listed ones, and a missing
/// file is not an error.
#[test]
fn each_recording_is_ready_missing_or_changed() {
    let temp = tempfile::tempdir().unwrap();
    let list = list(b"one", b"two");
    assert_eq!(states(temp.path(), &list).unwrap(), [State::Missing, State::Missing]);
    let text = check(temp.path(), &list).unwrap();
    assert!(text.contains("0 ready, 2 missing, 0 changed"));
    assert!(text.contains(&list[0].source) && text.contains(&list[0].terms));

    std::fs::write(temp.path().join(&list[0].file), b"one").unwrap();
    assert_eq!(states(temp.path(), &list).unwrap(), [State::Ready, State::Missing]);
    let text = check(temp.path(), &list).unwrap();
    assert!(text.contains("1 ready, 1 missing, 0 changed"));
    assert!(!text.contains(&list[0].source));

    std::fs::write(temp.path().join(&list[1].file), b"not two").unwrap();
    assert_eq!(states(temp.path(), &list).unwrap(), [State::Ready, State::Changed]);
    let error = check(temp.path(), &list).unwrap_err().to_string();
    assert!(error.contains("CHANGED") && error.contains("not the listed recording"));
}

/// The supplementary catalogue is independent of the fixed Iowa study.
#[test]
fn the_vcsl_catalogue_has_safe_unique_paths_and_known_hashes() {
    use std::collections::HashSet;
    let list = vcsl_recordings();
    assert_eq!(list.len(), 21);
    let mut ids = HashSet::new();
    for item in &list {
        assert!(ids.insert(&item.id));
        assert!(item.file.starts_with("vcsl/audio/"));
        assert!(
            Path::new(&item.file)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        );
        assert_eq!(item.sha256.len(), 64);
        assert!(item.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(item.split, "reference");
    }
    assert!(recordings().iter().all(|item| !item.id.starts_with("vcsl-")));
}

/// Extra bowed strings do not alter the fixed fit or duplicate identifiers.
#[test]
fn additional_strings_are_safe_and_separate() {
    use std::collections::HashSet;
    let fixed = recordings();
    let list = string_recordings();
    assert_eq!(list.len(), 6);
    let mut ids: HashSet<_> = fixed.iter().map(|item| item.id.as_str()).collect();
    for item in &list {
        assert!(ids.insert(&item.id));
        assert!(matches!(item.voice.as_str(), "Viola" | "Cello" | "Double bass"));
        assert_eq!(item.module, "bowed-string");
        assert_eq!(item.split, "reference");
        assert_eq!(Path::new(&item.file).components().count(), 1);
        assert_eq!(item.sha256.len(), 64);
        assert!(item.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}
