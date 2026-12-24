use super::*;

/// A disk that cannot be asked is no failed write, and a full one is.
#[test]
fn only_a_real_failure_counts() {
    let dir = kudelma_test::TempDir::new("durable");
    let file = File::create(dir.path().join("a")).unwrap();
    sync(&file).unwrap();
    sync_folder(dir.path());
    sync_folder(&dir.path().join("missing"));
    assert!(is_unsupported(&io::ErrorKind::Unsupported.into()));
    assert!(!is_unsupported(&io::ErrorKind::StorageFull.into()));
    #[cfg(unix)]
    for (code, unsupported) in [
        (libc::ENOTSUP, true),
        (libc::EINVAL, true),
        (libc::EIO, false),
        (libc::ENOSPC, false),
    ] {
        assert_eq!(is_unsupported(&io::Error::from_raw_os_error(code)), unsupported);
    }
}
