use super::*;

/// Every test in the crate that needs a folder makes it with this guard.
use kudelma_test::TempDir;

/// Starts autosave under `root`, with no encoded audio.
fn start(root: &Path) -> Result<Startup, String> {
    super::start(root, &EncodedAudio::default())
}

fn patch(name: &str) -> Patch {
    Patch::new(name)
}

/// A failure that a later try may not meet.
fn other() -> Failure {
    Failure::Other("disk full".to_string())
}

/// Session folders under `root`.
pub(crate) fn sessions(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<_> = fs::read_dir(root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// Waits until `done` holds, calling `tick` in between, for up to 5 s.
fn wait_for(mut tick: impl FnMut(), mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < until, "timed out");
        tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Leaves a folder as a crashed session would: a copy and no live lock.
pub(crate) fn crashed_session(root: &Path, copy: &Patch, info: Option<&Info>) -> PathBuf {
    let Startup { mut session, orphan } = start(root).unwrap();
    drop(orphan);
    let t = Instant::now();
    let info = info.cloned();
    session.schedule.write_now();
    session.tick(t, Some(copy.clone()), |_| {
        info.clone().unwrap_or_else(|| Info::new(None, None, SystemTime::now()))
    });
    let dir = session.dir.clone();
    wait_for(|| {}, || dir.join(INFO).is_file());
    // No clean exit: dropping keeps the folder and frees the lock.
    drop(session);
    dir
}

// --- Schedule ---

/// A change is written after 2 s of quiet, not before.
#[test]
fn writes_after_two_quiet_seconds() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    let p = Some(patch("a"));
    assert_eq!(s.tick(t0, p.clone()), None);
    assert_eq!(s.tick(t0 + Duration::from_millis(1500), p.clone()), None);
    assert_eq!(s.tick(t0 + QUIET, p.clone()), Some(Action::Write(Box::new(patch("a")))));
}

/// The schedule is settled, so the app's autosave timer can stop, only
/// while the folder holds the target and no job is under way (#90).
#[test]
fn settled_only_when_nothing_is_due() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    assert!(!s.settled(), "no tick yet");
    // No unsaved changes, and nothing on disk: nothing to do.
    assert_eq!(s.tick(t0, None), None);
    assert!(s.settled());
    // A change is due once it has been quiet, then under way, then done.
    let p = Some(patch("a"));
    assert_eq!(s.tick(t0, p.clone()), None);
    assert!(!s.settled(), "waiting for quiet");
    assert!(s.tick(t0 + QUIET, p.clone()).is_some());
    s.sent(1, p.clone());
    assert!(!s.settled(), "the job is under way");
    s.done(1, Ok(()), t0 + QUIET);
    assert_eq!(s.tick(t0 + QUIET + TICK, p.clone()), None);
    assert!(s.settled());
    // A failed job leaves the folder unknown until a job succeeds.
    let q = Some(patch("b"));
    assert!(s.tick(t0 + QUIET * 3, q.clone()).is_none());
    assert!(s.tick(t0 + QUIET * 5, q.clone()).is_some());
    s.sent(2, q.clone());
    s.done(2, Err(&other()), t0 + QUIET * 5);
    assert!(!s.settled(), "after a failure");
}

/// Changes every 500 ms never give 2 s of quiet, but a copy is written no
/// later than 10 s after the first.
#[test]
fn writes_within_ten_seconds_while_changes_keep_coming() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    let mut written = None;
    for i in 0..30u32 {
        let now = t0 + Duration::from_millis(500) * i;
        if let Some(Action::Write(_)) = s.tick(now, Some(patch(&format!("v{i}")))) {
            written = Some(now - t0);
            break;
        }
    }
    let after = written.expect("a copy was written");
    assert!(after <= LONGEST, "written after {after:?}");
    assert!(after >= LONGEST - Duration::from_millis(500), "not early: {after:?}");
}

/// A gesture that never pauses writes every 10 s, not on every tick once
/// the first 10 s are over.
#[test]
fn a_long_gesture_writes_every_ten_seconds() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    let mut writes = Vec::new();
    for i in 0..120u32 {
        let now = t0 + TICK * i;
        if let Some(Action::Write(p)) = s.tick(now, Some(patch(&format!("v{i}")))) {
            writes.push(now - t0);
            s.sent(i.into(), Some(*p));
            s.done(i.into(), Ok(()), now);
        }
    }
    // Changes for 59.5 s: one write each 10 s, at 10 s to 50 s.
    assert_eq!(writes.len(), 5, "{writes:?}");
    for pair in writes.windows(2) {
        assert!(pair[1] - pair[0] >= LONGEST, "{writes:?}");
    }
}

/// A failed job may have changed the folder part way. Going back to what
/// was on disk before still writes it again once the retry is due.
#[test]
fn after_a_failure_the_folder_is_not_trusted() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    s.tick(t0, Some(patch("a")));
    s.tick(t0 + QUIET, Some(patch("a")));
    s.sent(1, Some(patch("a")));
    s.done(1, Ok(()), t0 + QUIET);
    // An edit to b fails, perhaps after patch.ron was replaced.
    let t1 = t0 + QUIET * 2;
    s.tick(t1, Some(patch("b")));
    s.tick(t1 + QUIET, Some(patch("b")));
    s.sent(2, Some(patch("b")));
    s.done(2, Err(&other()), t1 + QUIET);
    // Undo back to a: the copy is written again, not taken as on disk.
    let after = t1 + QUIET + RETRY;
    s.tick(after, Some(patch("a")));
    assert_eq!(
        s.tick(after + QUIET, Some(patch("a"))),
        Some(Action::Write(Box::new(patch("a"))))
    );
}

/// Nothing to keep and nothing on disk: nothing to do.
#[test]
fn no_unsaved_work_writes_nothing() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    for i in 0..30 {
        assert_eq!(s.tick(t0 + Duration::from_secs(i), None), None);
    }
}

/// Once the patch is saved again, the copy is deleted at the next tick.
#[test]
fn saved_work_deletes_the_copy_at_once() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    s.tick(t0, Some(patch("a")));
    let Some(Action::Write(_)) = s.tick(t0 + QUIET, Some(patch("a"))) else {
        panic!("written")
    };
    s.sent(1, Some(patch("a")));
    s.done(1, Ok(()), t0 + QUIET);
    assert_eq!(s.tick(t0 + QUIET + TICK, None), Some(Action::Delete));
}

/// A job on its way is not sent again; a newer target is.
#[test]
fn a_job_in_flight_is_not_repeated() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    s.tick(t0, Some(patch("a")));
    assert!(s.tick(t0 + QUIET, Some(patch("a"))).is_some());
    s.sent(1, Some(patch("a")));
    assert_eq!(s.tick(t0 + QUIET + TICK, Some(patch("a"))), None);
    // An older job's report does not count for the newer one.
    s.tick(t0 + QUIET + TICK * 2, Some(patch("b")));
    let Some(Action::Write(_)) = s.tick(t0 + QUIET * 3, Some(patch("b"))) else {
        panic!("b is due")
    };
    s.sent(2, Some(patch("b")));
    s.done(1, Ok(()), t0 + QUIET * 3);
    assert_eq!(
        s.tick(t0 + QUIET * 3 + TICK, Some(patch("b"))),
        None,
        "b still on its way"
    );
    s.done(2, Ok(()), t0 + QUIET * 3 + TICK);
    assert_eq!(s.tick(t0 + QUIET * 4, Some(patch("b"))), None, "b on disk");
}

/// After a failure, the next try comes 10 s later, with no new change.
#[test]
fn a_failed_write_is_tried_again_after_ten_seconds() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    s.tick(t0, Some(patch("a")));
    s.tick(t0 + QUIET, Some(patch("a")));
    s.sent(1, Some(patch("a")));
    s.done(1, Err(&other()), t0 + QUIET);
    let mut now = t0 + QUIET;
    while now < t0 + QUIET + RETRY {
        assert_eq!(s.tick(now, Some(patch("a"))), None, "too early at {:?}", now - t0);
        now += TICK;
    }
    assert!(s.tick(t0 + QUIET + RETRY, Some(patch("a"))).is_some());
}

/// A patch that is too large is not tried again, whatever the time, until it
/// changes. What was on disk before is not trusted.
#[test]
fn a_patch_that_is_too_large_is_tried_once() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    s.tick(t0, Some(patch("a")));
    s.tick(t0 + QUIET, Some(patch("a")));
    s.sent(1, Some(patch("a")));
    assert!(!s.settled(), "the job is under way");
    s.done(1, Err(&Failure::TooLarge), t0 + QUIET);
    assert!(s.settled(), "nothing is due until the patch changes");
    s.write_now();
    for i in 1..20 {
        assert_eq!(s.tick(t0 + RETRY * i, Some(patch("a"))), None);
        assert!(s.settled());
    }
    // A change is tried as any other: after it was quiet, without a wait for
    // the failure.
    let t1 = t0 + RETRY * 20;
    assert_eq!(s.tick(t1, Some(patch("b"))), None);
    assert!(!s.settled());
    assert!(s.tick(t1 + QUIET, Some(patch("b"))).is_some());
    s.sent(2, Some(patch("b")));
    s.done(2, Ok(()), t1 + QUIET);
    assert!(s.settled());
    // So is the patch that was refused, when it comes back.
    s.tick(t1 + RETRY, Some(patch("a")));
    assert!(s.tick(t1 + RETRY + QUIET, Some(patch("a"))).is_some());
}

/// Once the player saves or undoes to what is saved, the copy goes, also after
/// a patch that was too large.
#[test]
fn a_refused_copy_is_deleted_when_nothing_needs_it() {
    let mut s = Schedule::default();
    let t0 = Instant::now();
    s.tick(t0, Some(patch("a")));
    s.tick(t0 + QUIET, Some(patch("a")));
    s.sent(1, Some(patch("a")));
    s.done(1, Err(&Failure::TooLarge), t0 + QUIET);
    assert_eq!(s.tick(t0 + QUIET, None), Some(Action::Delete));
}

/// After a restore, the copy is written at the next tick.
#[test]
fn write_now_skips_the_quiet_time() {
    let mut s = Schedule::default();
    s.write_now();
    assert!(s.tick(Instant::now(), Some(patch("a"))).is_some());
}

// --- Folders and locks ---

/// Each start gets its own folder, locked while the session lives.
#[test]
fn a_session_folder_is_locked_while_it_runs() {
    let root = TempDir::new("lock");
    let Startup { session, orphan } = start(&root.0).unwrap();
    assert!(orphan.is_none());
    let other = lock_file(&session.dir.join(LOCK)).unwrap();
    assert!(other.try_lock().is_err(), "held by the session");
    assert!(session.finish());
    assert!(sessions(&root.0).is_empty(), "a clean exit deletes the folder");
}

/// A running session's folder is never offered, changed, or deleted.
#[test]
fn a_running_session_is_left_alone() {
    let root = TempDir::new("running");
    let Startup { mut session, .. } = start(&root.0).unwrap();
    session.schedule.write_now();
    session.tick(Instant::now(), Some(patch("live")), |_| {
        Info::new(None, None, SystemTime::now())
    });
    let dir = session.dir.clone();
    wait_for(|| {}, || dir.join(INFO).is_file());
    let before = fs::read_to_string(dir.join(PATCH)).unwrap();

    let second = start(&root.0).unwrap();
    assert!(second.orphan.is_none(), "not offered");
    assert_eq!(fs::read_to_string(dir.join(PATCH)).unwrap(), before, "not changed");
    assert!(second.session.finish());
    assert!(dir.is_dir(), "not deleted");
    assert!(session.finish());
}

/// A crashed session with a copy is offered; one with no copy is deleted
/// without a question.
#[test]
fn orphans_with_a_copy_are_offered_and_empty_ones_deleted() {
    let root = TempDir::new("orphans");
    let with_copy = crashed_session(&root.0, &patch("work"), None);
    let empty = {
        let Startup { session, .. } = start(&root.0).unwrap();
        let dir = session.dir.clone();
        drop(session);
        dir
    };
    // A new start finds both.
    let Startup { session, orphan } = start(&root.0).unwrap();
    let orphan = orphan.expect("the copy is offered");
    assert_eq!(orphan.dir, with_copy);
    assert_eq!(orphan.load().unwrap(), patch("work"));
    assert!(!empty.exists(), "an orphan with no copy is deleted");
    drop(orphan);
    assert!(session.finish());
}

/// Only the newest orphan is offered; the others stay for later starts.
#[test]
fn the_newest_orphan_is_offered_first() {
    let root = TempDir::new("newest");
    let old = Info::new(None, None, SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000));
    let new = Info::new(None, None, SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000));
    let old_dir = crashed_session(&root.0, &patch("old"), Some(&old));
    let new_dir = crashed_session(&root.0, &patch("new"), Some(&new));
    let first = start(&root.0).unwrap();
    assert_eq!(first.orphan.as_ref().unwrap().dir, new_dir);
    first.orphan.unwrap().discard().unwrap();
    assert!(first.session.finish());
    let second = start(&root.0).unwrap();
    assert_eq!(second.orphan.as_ref().unwrap().dir, old_dir, "the older one waited");
    drop(second.orphan);
    assert!(second.session.finish());
}

/// Instances starting at the same moment never delete or offer each
/// other's folders.
#[test]
fn simultaneous_starts_leave_each_other_alone() {
    let root = TempDir::new("race");
    for _ in 0..50 {
        let starts: Vec<_> = (0..4)
            .map(|_| {
                let root = root.0.clone();
                std::thread::spawn(move || start(&root).unwrap())
            })
            .collect();
        let startups: Vec<Startup> = starts.into_iter().map(|t| t.join().unwrap()).collect();
        for s in &startups {
            assert!(s.orphan.is_none(), "a live session was offered");
            assert!(s.session.dir.join(LOCK).is_file(), "a live session folder was deleted");
        }
        for s in startups {
            assert!(s.session.finish());
        }
    }
    assert!(sessions(&root.0).is_empty());
}

/// A recovery folder that cannot be made turns autosave off with a reason.
#[test]
fn an_unusable_folder_is_an_error() {
    let root = TempDir::new("blocked");
    let file = root.0.join("not-a-folder");
    fs::write(&file, "x").unwrap();
    let error = start(&file).err().expect("a file is not a folder");
    assert!(error.contains("cannot"), "{error}");
}

// --- The copy and its file ---

/// A relative file path is kept as an absolute one, so a start from
/// another folder still finds the file.
#[test]
fn info_keeps_an_absolute_path() {
    let info = Info::new(Some(Path::new("drone.ron")), None, SystemTime::now());
    let file = info.file.unwrap();
    assert!(file.is_absolute(), "{}", file.display());
    assert_eq!(file, std::env::current_dir().unwrap().join("drone.ron"));
}

/// `info.ron` round-trips, and times keep their full precision.
#[test]
fn info_round_trips() {
    let root = TempDir::new("info");
    let file = root.0.join("drone.ron");
    fs::write(&file, "x").unwrap();
    let info = Info::new(Some(&file), Stamp::of(&file), SystemTime::now());
    let text = ron::ser::to_string_pretty(&info, ron::ser::PrettyConfig::new()).unwrap();
    let back: Info = ron::from_str(&text).unwrap();
    assert_eq!(back, info);
    assert_eq!(back.stamp(), Stamp::of(&file));
    assert!(text.contains("version: 1"), "{text}");
}

/// An orphan left in `root` by a crashed session, with a copy of `file`.
pub(crate) fn orphan_for(root: &Path, file: Option<&Path>) -> Orphan {
    let info = Info::new(file, file.and_then(Stamp::of), SystemTime::now());
    crashed_session(root, &patch("copy"), Some(&info));
    start(root).unwrap().orphan.unwrap()
}

#[test]
fn an_unchanged_file_is_kept() {
    let root = TempDir::new("unchanged");
    let file = root.0.join("drone.ron");
    fs::write(&file, "saved").unwrap();
    let orphan = orphan_for(&root.0, Some(&file));
    assert_eq!(orphan.file_state(), FileState::Unchanged(file));
    let (title, text) = orphan.question();
    assert_eq!(title, "Restore unsaved changes to \"drone.ron\"?");
    assert!(text.starts_with("Kudelma did not close properly. A copy of your unsaved changes from "));
    assert!(!text.contains("changed"), "{text}");
}

fn set_modified(file: &Path, time: SystemTime) {
    File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

#[test]
fn a_later_time_means_changed() {
    let root = TempDir::new("later");
    let file = root.0.join("drone.ron");
    fs::write(&file, "saved").unwrap();
    let orphan = orphan_for(&root.0, Some(&file));
    set_modified(&file, SystemTime::now() + Duration::from_secs(60));
    assert_eq!(orphan.file_state(), FileState::Changed(file));
    assert!(
        orphan
            .question()
            .1
            .contains("\"drone.ron\" has changed since this copy was taken. Restoring will not overwrite it.")
    );
}

#[test]
fn an_earlier_time_means_changed() {
    let root = TempDir::new("earlier");
    let file = root.0.join("drone.ron");
    fs::write(&file, "saved").unwrap();
    let orphan = orphan_for(&root.0, Some(&file));
    set_modified(&file, SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000));
    assert_eq!(orphan.file_state(), FileState::Changed(file));
}

#[test]
fn a_new_size_at_the_same_time_means_changed() {
    let root = TempDir::new("size");
    let file = root.0.join("drone.ron");
    fs::write(&file, "saved").unwrap();
    let before = Stamp::of(&file).unwrap();
    let orphan = orphan_for(&root.0, Some(&file));
    fs::write(&file, "saved, and longer").unwrap();
    set_modified(&file, before.modified);
    assert_eq!(orphan.file_state(), FileState::Changed(file));
}

#[test]
fn a_missing_file_is_named() {
    let root = TempDir::new("missing");
    let file = root.0.join("drone.ron");
    fs::write(&file, "saved").unwrap();
    let orphan = orphan_for(&root.0, Some(&file));
    fs::remove_file(&file).unwrap();
    assert_eq!(orphan.file_state(), FileState::Missing(file));
    assert!(orphan.question().1.contains("\"drone.ron\" no longer exists."));
}

#[test]
fn a_never_saved_patch_is_untitled() {
    let root = TempDir::new("untitled");
    let orphan = orphan_for(&root.0, None);
    assert_eq!(orphan.file_state(), FileState::NeverSaved);
    assert_eq!(orphan.name(), "Untitled");
}

/// A copy without `info.ron`, or with one that does not parse, is a patch
/// never saved: it is never paired with a file.
#[test]
fn a_copy_without_good_info_has_no_file() {
    let root = TempDir::new("noinfo");
    let file = root.0.join("drone.ron");
    fs::write(&file, "saved").unwrap();
    for broken in [None, Some("not ron")] {
        let info = Info::new(Some(&file), Stamp::of(&file), SystemTime::now());
        let dir = crashed_session(&root.0, &patch("copy"), Some(&info));
        match broken {
            None => fs::remove_file(dir.join(INFO)).unwrap(),
            Some(text) => fs::write(dir.join(INFO), text).unwrap(),
        }
        let Startup { session, orphan } = start(&root.0).unwrap();
        let orphan = orphan.unwrap();
        assert_eq!(orphan.file_state(), FileState::NeverSaved);
        orphan.discard().unwrap();
        assert!(session.finish());
    }
}

// --- The session and its writer ---

/// A write for another file deletes the old pair first: if the write
/// then fails (or the app crashes) before `info.ron` is replaced, no
/// `info.ron` is left naming the old file next to the new patch.
#[test]
fn a_write_for_another_file_clears_the_old_pair_first() {
    let root = TempDir::new("otherfile");
    let (a, b) = (root.0.join("a.ron"), root.0.join("b.ron"));
    let dir = root.0.join("session");
    fs::create_dir(&dir).unwrap();
    let write =
        |file: &Path, name: &str| Job::Write(Box::new(patch(name)), Info::new(Some(file), None, SystemTime::now()));
    let mut perform = writer(EncodedAudio::default());
    perform(&dir, &write(&a, "a")).unwrap();
    // The same file again keeps the pair while it writes.
    perform(&dir, &write(&a, "a2")).unwrap();
    assert_eq!(crate::patch_file::load(dir.join(PATCH)).unwrap(), patch("a2"));
    // Make the next patch write fail: a folder where the temp file goes.
    fs::create_dir(dir.join(format!(".{PATCH}.{}.tmp", std::process::id()))).unwrap();
    assert!(perform(&dir, &write(&b, "b")).is_err());
    assert!(!dir.join(INFO).exists(), "no info.ron names a.ron any more");
}

fn session_with(root: &Path, perform: Perform) -> Session {
    start_with(root, perform).unwrap().session
}

/// Waits for the writer to publish a result. The timeout only detects a
/// hung worker. The simulated schedule clock stays where the test put it.
fn wait_for_write(session: &Session) {
    let writer = &session.writer.shared;
    let (state, _) = writer
        .changed
        .wait_timeout_while(writer.lock(), Duration::from_secs(30), |state| state.done.is_empty())
        .unwrap();
    assert!(!state.done.is_empty(), "the writer did not finish");
}

/// A failed write is reported once across repeated failures. The first
/// successful retry is reported once too, with no edit to trigger it.
#[test]
fn failures_are_reported_once() {
    let root = TempDir::new("fail");
    let mut attempts = 0;
    let mut perform = writer(EncodedAudio::default());
    let mut session = session_with(
        &root.0,
        Box::new(move |dir, job| {
            attempts += 1;
            if attempts <= 2 {
                Err(Failure::Other("disk full".to_string()))
            } else {
                perform(dir, job)
            }
        }),
    );
    let info = |_: &mut Patch| Info::new(None, None, SystemTime::UNIX_EPOCH);
    let target = Some(patch("a"));
    let t0 = Instant::now();
    let first = t0 + QUIET;
    assert!(session.tick(t0, target.clone(), info).is_empty());
    assert!(session.tick(first, target.clone(), info).is_empty());
    wait_for_write(&session);
    assert_eq!(
        session.tick(first, target.clone(), info),
        [Report::Failed(
            "Autosave failed: disk full. Your changes are not protected against a crash. Save to keep them."
                .to_string()
        )]
    );

    let retry = first + RETRY;
    assert!(session.tick(retry - TICK, target.clone(), info).is_empty());
    assert_eq!(session.writer.next, 1, "no retry before its deadline");
    assert!(session.tick(retry, target.clone(), info).is_empty());
    wait_for_write(&session);
    assert!(
        session.tick(retry, target.clone(), info).is_empty(),
        "failure already reported"
    );

    let recovered = retry + RETRY;
    assert!(session.tick(recovered, target.clone(), info).is_empty());
    wait_for_write(&session);
    assert_eq!(session.tick(recovered, target.clone(), info), [Report::Works]);
    assert!(session.tick(recovered + TICK, target, info).is_empty());
    assert!(session.dir.join(PATCH).is_file());
    assert!(session.finish_within(Duration::from_secs(30)));
}

/// A patch that is too large is told as that: Save would refuse it too. A
/// failure of another kind after it is told as well, as Save helps then.
#[test]
fn each_kind_of_failure_is_reported_once() {
    let root = TempDir::new("kinds");
    let mut attempts = 0;
    let mut session = session_with(
        &root.0,
        Box::new(move |_, _| {
            attempts += 1;
            Err(if attempts <= 2 { Failure::TooLarge } else { other() })
        }),
    );
    let info = |_: &mut Patch| Info::new(None, None, SystemTime::UNIX_EPOCH);
    let mut now = Instant::now();
    let mut said = |name: &str, session: &mut Session| {
        session.tick(now, Some(patch(name)), info);
        now += QUIET;
        assert!(session.tick(now, Some(patch(name)), info).is_empty());
        wait_for_write(session);
        session.tick(now, Some(patch(name)), info)
    };
    let large = "Autosave failed: the patch is too large to save or autosave, because its file would be larger than 64 MB. Your changes are not protected against a crash.";
    let failed = |line: &str| [Report::Failed(line.to_string())];
    assert_eq!(said("a", &mut session), failed(large));
    assert!(session.settled());
    assert!(said("b", &mut session).is_empty(), "said already");
    let full = "Autosave failed: disk full. Your changes are not protected against a crash. Save to keep them.";
    assert_eq!(said("c", &mut session), failed(full));
}

/// The audio of an earlier patch is deleted at the next try when a first one
/// failed: the job stays the same until it worked.
#[test]
fn a_failed_clear_is_tried_again() {
    let root = TempDir::new("clear");
    let jobs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&jobs);
    let mut session = session_with(
        &root.0,
        Box::new(move |_, job| {
            let mut seen = seen.lock().unwrap();
            seen.push(matches!(job, Job::Clear));
            if seen.len() == 2 {
                return Err(Failure::Other("busy".to_string()));
            }
            Ok(Vec::new())
        }),
    );
    let info = |_: &mut Patch| Info::new(None, None, SystemTime::UNIX_EPOCH);
    let t0 = Instant::now();
    let written = t0 + QUIET;
    session.tick(t0, Some(patch("a")), info);
    session.tick(written, Some(patch("a")), info);
    wait_for_write(&session);
    session.tick(written, Some(patch("a")), info);

    session.another_patch();
    session.tick(written, None, info);
    wait_for_write(&session);
    session.tick(written, None, info);
    assert!(!session.settled(), "the earlier audio is still there");
    session.tick(written + RETRY, None, info);
    wait_for_write(&session);
    session.tick(written + RETRY, None, info);
    assert!(session.settled());
    assert_eq!(*jobs.lock().unwrap(), [false, true, true]);
}

/// The writer reports a failed cleanup as a result the caller can use.
#[test]
fn a_failed_cleanup_reports_its_result() {
    let root = TempDir::new("cleanup");
    let Startup { session, .. } = start(&root.0).unwrap();
    let shared = session.writer.shared.clone();
    let dir = session.dir.clone();
    // A file in place of the folder makes remove_dir_all fail.
    fs::remove_dir_all(&dir).unwrap();
    fs::write(&dir, "not a folder").unwrap();
    assert!(!session.finish_within(Duration::from_secs(30)));
    assert_eq!(shared.lock().finished, Some(false));
}

/// Exit can give up on a write that is still blocked and leave its folder.
#[test]
fn exit_does_not_wait_for_a_stuck_write() {
    let root = TempDir::new("stuck");
    let (started, waiting) = std::sync::mpsc::channel();
    let (release, blocked) = std::sync::mpsc::channel();
    let mut session = session_with(
        &root.0,
        Box::new(move |_, _| {
            started.send(()).unwrap();
            let _ = blocked.recv_timeout(Duration::from_secs(30));
            Ok(Vec::new())
        }),
    );
    session.schedule.write_now();
    session.tick(Instant::now(), Some(patch("a")), |_| {
        Info::new(None, None, SystemTime::UNIX_EPOCH)
    });
    waiting.recv_timeout(Duration::from_secs(30)).unwrap();
    let dir = session.dir.clone();
    assert!(!session.finish_within(Duration::ZERO), "the write was still running");
    assert!(dir.is_dir(), "left for the next start");
    release.send(()).unwrap();
}

/// The folder is the one in the spec's table, for this OS, read from the
/// same environment variables the app reads.
#[test]
fn default_root_matches_the_spec() {
    let root = default_root().unwrap();
    let home = PathBuf::from(
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .unwrap(),
    );
    let expected = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Kudelma/recovery")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .join("Kudelma")
            .join("recovery")
    } else {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/state"));
        state.join("kudelma/recovery")
    };
    assert_eq!(root, expected);
}

/// Times show in local time, as "20 October, 14:31".
#[test]
fn local_time_reads_like_a_date() {
    let shown = local_time(SystemTime::now());
    let (day, rest) = shown.split_once(' ').unwrap();
    assert!(day.parse::<u8>().is_ok(), "{shown}");
    assert!(rest.contains(", ") && rest.contains(':'), "{shown}");
}

/// A restored folder stays until this session has a copy of all of it. A write
/// that lacked audio is no such copy, and neither is a job from before the restore.
#[test]
fn a_restored_folder_stays_until_a_whole_copy() {
    let root = TempDir::new("whole");
    let crashed = crashed_session(&root.0, &patch("work"), None);
    let mut jobs = 0;
    let started = start_with(
        &root.0,
        Box::new(move |_, _| {
            jobs += 1;
            let lacking = jobs == 2;
            Ok(lacking.then(|| "no room".to_string()).into_iter().collect())
        }),
    );
    let Startup { mut session, orphan } = started.unwrap();
    let info = |_: &mut Patch| Info::new(None, None, SystemTime::UNIX_EPOCH);
    let now = Instant::now();
    // Sent, and not reported, before the restore.
    session.schedule.write_now();
    session.tick(now, Some(patch("before")), info);
    wait_for_write(&session);
    session.adopt(orphan.unwrap());
    session.tick(now, Some(patch("work")), info);
    assert!(crashed.exists(), "written before the restore");
    wait_for_write(&session);
    session.tick(now, Some(patch("work")), info);
    assert!(crashed.exists(), "written without its audio");
    session.schedule.write_now();
    session.tick(now, Some(patch("more work")), info);
    wait_for_write(&session);
    session.tick(now, Some(patch("more work")), info);
    assert!(!crashed.exists(), "this session has a whole copy");
    assert!(session.finish_within(Duration::from_secs(30)));
}
