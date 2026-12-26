//! An open, an item, and a part while their audio is looked at.

use super::*;
use crate::audio_data::tests::saved_song;

/// What follows the name of a patch whose look took too long.
const TOO_LONG_SAID: &str = "checking its audio took too long. The current patch is unchanged.";
/// The same where earlier looks hang.
const HANGS_SAID: &str =
    "earlier checks of audio have not ended. Check the disk, or restart Kudelma. The current patch is unchanged.";

/// Answers the question that is open, if one is: an error is read, and unsaved changes
/// go.
pub(super) fn close_question(ui: &mut Ui) {
    let Some(question) = &ui.app().overlays.question else {
        return;
    };
    let known = [Answer::Ok, Answer::DontSave];
    let chosen = known.into_iter().find(|known| question.answers().contains(known));
    ui.deliver(AppMessage::Question(QuestionMessage::Answer(chosen.unwrap())));
}

/// Asks to open the patch at `path`. Its look is held.
fn ask(ui: &mut Ui, path: &Path) {
    close_question(ui);
    ui.app_mut().open_path(path);
    ui.deliver(AppMessage::Tick);
    if !matches!(&ui.app().overlays.question, Some(question) if question.answers() == [Answer::Ok]) {
        close_question(ui);
    }
}

/// Adds the item `Sampler`, which has audio of its own. Its look is held.
fn add(ui: &mut Ui, dir: &TempDir) {
    add_from(ui, dir);
}

/// Adds the item `Sampler` in `folder`.
fn add_from(ui: &mut Ui, folder: &Path) {
    close_question(ui);
    let item = browser::LibraryItem {
        path: folder.join("Sampler.ron"),
        library: "Sampler.ron".to_string(),
        name: "Sampler".to_string(),
        roles: Vec::new(),
        group: false,
    };
    let place = BrowserPlacement::Pointer(Point::new(0.0, 0.0));
    ui.app_mut().insert_library_item(&item, false, place);
    ui.deliver(AppMessage::Tick);
}

/// Runs the work that is held, the oldest first, until the newest look has ended.
fn end_look(ui: &mut Ui) {
    let newest = ui.app().checks.looks.newest().expect("a look runs");
    while ui.app().checks.looks.runs(newest) {
        assert!(ui.run_held_work(0));
    }
}

/// Runs all the work that is held.
pub(super) fn run_all(ui: &mut Ui) {
    while ui.run_held_work(0) {}
}

/// The file that is open.
pub(super) fn opened(ui: &Ui) -> Option<&Path> {
    ui.app().session.document.file()
}

/// What the status bar says.
pub(super) fn status(ui: &Ui) -> &str {
    ui.app().alerts.status()
}

/// How many items of the patch are on its top level.
fn items(ui: &Ui) -> usize {
    tiles(ui.app(), &ModulePath::root())
}

/// A folder with one patch with audio, `Own.ron`, and an app beside it.
fn own(name: &str) -> (TempDir, PathBuf, Ui) {
    let dir = TempDir::new(name);
    let path = saved_song(&dir, "Own.ron");
    let ui = Ui::with_app(empty_app(&dir));
    (dir, path, ui)
}

/// A look that does not end is not waited for past 30 seconds, and its late result is
/// not used. So it is for an item, which says so in its own words.
#[test]
fn a_look_that_does_not_end_is_not_waited_for() {
    let (_dir, path, mut ui) = own("look-limit");
    let host = opened(&ui).map(Path::to_path_buf);
    let held = hold_work();
    ask(&mut ui, &path);
    assert_eq!(held.len(), 1);
    ui.wake_after(Duration::from_millis(29_900));
    assert!(ui.app().checks.open_waits());
    ui.wake_after(Duration::from_millis(200));
    assert!(!ui.app().checks.open_waits());
    assert_eq!(status(&ui), format!("Could not open \"Own.ron\": {TOO_LONG_SAID}"));
    run_all(&mut ui);
    assert_eq!(opened(&ui), host.as_deref(), "what came late opens nothing");
    drop(held);

    let dir = library("look-limit-item");
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    add(&mut ui, &dir);
    ui.wake_after(Duration::from_millis(30_100));
    assert_eq!(
        status(&ui),
        "\"Sampler\" was not added: checking its audio took too long"
    );
    run_all(&mut ui);
    assert_eq!(items(&ui), 0);
    drop(held);
}

/// A look that ends after its 30 seconds is not used, also when its result is handled
/// before the deadline that ends it.
#[test]
fn a_late_look_is_not_used() {
    let (_dir, path, mut ui) = own("look-late");
    let host = opened(&ui).map(Path::to_path_buf);
    let held = hold_work();
    ask(&mut ui, &path);
    let newest = ui.app().checks.looks.newest().unwrap();
    ui.app().clock.advance(LIMIT);
    ui.deliver(AppMessage::AudioLooked(newest, Default::default()));
    assert!(!ui.app().checks.open_waits());
    assert_eq!(status(&ui), format!("Could not open \"Own.ron\": {TOO_LONG_SAID}"));
    assert_eq!(opened(&ui), host.as_deref());
    drop(held);
}

/// An item whose look took too long is read again when a save wrote meanwhile, as that
/// may be what was read. A new version with no audio then goes in.
#[test]
fn an_item_saved_while_its_look_hangs_is_read_again() {
    let dir = library("look-limit-saved");
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    add(&mut ui, &dir);
    let item = "Patch(version: 1, metadata: Metadata(name: \"Sampler\"), \
                modules: [(id: 1, kind: \"core.osc.oscillator@1\")])";
    std::fs::write(dir.join("Sampler.ron"), item).unwrap();
    ui.app_mut().checks.saved();
    ui.wake_after(Duration::from_millis(30_100));
    run_all(&mut ui);
    assert!(!status(&ui).contains("took too long"), "{}", status(&ui));
    assert_eq!(items(&ui), 1, "{}", status(&ui));
    drop(held);
}

/// A newer open, New, and Quit drop a look: it is told to stop, and its result is not
/// used.
#[test]
fn a_dropped_look_is_not_used() {
    for next in [AfterDiscard::New, AfterDiscard::Close] {
        let (_dir, path, mut ui) = own("look-dropped");
        let held = hold_work();
        ask(&mut ui, &path);
        let newest = ui.app().checks.looks.newest().unwrap();
        let stop = ui.app().checks.looks.stop(newest).unwrap();
        ui.app_mut().after_discard(next);
        ui.deliver(AppMessage::Tick);
        assert!(stop.load(Ordering::Relaxed));
        assert!(!ui.app().checks.open_waits());
        run_all(&mut ui);
        assert_ne!(opened(&ui), Some(&*path));
        drop(held);
    }
}

/// Two files opened quickly, and one file twice, open once the dropped look has
/// stopped. However many are asked for, one waits, and one look runs in the folder.
#[test]
fn a_newer_open_waits_for_a_dropped_look() {
    let (dir, path, mut ui) = own("look-newer");
    let other = saved_song(&dir, "Other.ron");
    let held = hold_work();
    for newest in [&other, &path] {
        for _ in 0..50 {
            ask(&mut ui, &path);
            ask(&mut ui, &other);
        }
        ask(&mut ui, newest);
        assert_eq!(held.len(), 1);
        assert_eq!(ui.app().checks.looks.count(), 1);
        end_look(&mut ui);
        assert_eq!(held.len(), 1, "the newest one's");
        run_all(&mut ui);
        assert_eq!(opened(&ui), Some(&**newest), "{}", status(&ui));
    }
    drop(held);
}

/// When a dropped look does not stop, the newer open fails after its 30 seconds, and
/// those after it at once, until the look ends.
#[test]
fn a_dropped_look_that_hangs_closes_its_folder() {
    let (dir, path, mut ui) = own("look-hangs");
    let other = saved_song(&dir, "Other.ron");
    let held = hold_work();
    ask(&mut ui, &path);
    ui.wake_after(Duration::from_secs(10));
    ask(&mut ui, &other);
    ui.wake_after(Duration::from_millis(29_900));
    assert!(ui.app().checks.open_waits(), "its own 30 seconds");
    ui.wake_after(Duration::from_millis(200));
    assert_eq!(status(&ui), format!("Could not open \"Other.ron\": {TOO_LONG_SAID}"));
    for _ in 0..4 {
        ask(&mut ui, &path);
        assert_eq!(status(&ui), format!("Could not open \"Own.ron\": {HANGS_SAID}"));
        assert!(!ui.app().checks.open_waits());
    }
    assert_eq!(held.len(), 1, "they start no look");
    end_look(&mut ui);
    ask(&mut ui, &path);
    run_all(&mut ui);
    assert_eq!(opened(&ui), Some(&*path));
    drop(held);
}

/// A linked item on a drive that hangs: a song in the same folder that links nothing
/// opens, and four songs that link it, one after the other, use one look.
#[test]
fn a_hung_library_closes_only_itself() {
    let dir = library("look-library");
    std::fs::create_dir(dir.join("Songs")).unwrap();
    let songs = dir.join("Songs");
    let own = saved_song(&songs, "Own.ron");
    for name in ["One.ron", "Two.ron", "Three.ron", "Four.ron"] {
        std::fs::copy(dir.join("Linked.ron"), songs.join(name)).unwrap();
    }
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    ask(&mut ui, &songs.join("One.ron"));
    ui.wake_after(Duration::from_millis(30_100));
    assert_eq!(status(&ui), format!("Could not open \"One.ron\": {TOO_LONG_SAID}"));
    for name in ["Two", "Three", "Four"] {
        ask(&mut ui, &songs.join(format!("{name}.ron")));
        assert_eq!(status(&ui), format!("Could not open \"{name}.ron\": {HANGS_SAID}"));
    }
    assert_eq!(held.len(), 1, "one look");
    ask(&mut ui, &own);
    assert_eq!(held.len(), 2);
    assert!(ui.run_held_work(1));
    assert_eq!(opened(&ui), Some(&*own), "{}", status(&ui));
    drop(held);
}

/// With looks that hang in four folders, an open in a fifth fails at once, and so does
/// an item. One that ends makes room.
#[test]
fn a_fifth_look_does_not_start() {
    let dir = library("look-five");
    let songs: Vec<PathBuf> = (0..5)
        .map(|number| {
            let folder = dir.join(format!("{number}"));
            std::fs::create_dir(&folder).unwrap();
            saved_song(&folder, "Own.ron")
        })
        .collect();
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    for song in &songs[..4] {
        ask(&mut ui, song);
        ui.wake_after(Duration::from_millis(30_100));
        assert_eq!(status(&ui), format!("Could not open \"Own.ron\": {TOO_LONG_SAID}"));
    }
    ask(&mut ui, &songs[4]);
    assert_eq!(status(&ui), format!("Could not open \"Own.ron\": {HANGS_SAID}"));
    add(&mut ui, &dir);
    let said = "\"Sampler\" was not added: earlier checks of audio have not ended. Check the disk, or restart Kudelma";
    assert_eq!(status(&ui), said);
    assert_eq!(held.len(), 4);
    assert!(ui.run_held_work(0));
    ask(&mut ui, &songs[4]);
    assert!(ui.run_held_work(3));
    assert_eq!(opened(&ui), Some(&*songs[4]));
    drop(held);
}

/// An item behind a dropped look that does not end is refused after 30 seconds, and the
/// next from that folder at once. An item of another folder then goes in.
#[test]
fn an_item_behind_a_dropped_look_is_refused() {
    let dir = library("look-behind");
    let good = library("look-behind-good");
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    add(&mut ui, &dir);
    ui.app_mut().after_discard(AfterDiscard::New);
    ui.deliver(AppMessage::Tick);
    let empty = items(&ui);
    add(&mut ui, &dir);
    assert_eq!(held.len(), 1, "it waits for the dropped look");
    ui.wake_after(Duration::from_secs(10));
    add_from(&mut ui, &good);
    assert!(ui.run_held_work(1));
    ui.wake_after(Duration::from_millis(19_900));
    assert_eq!(ui.app().checks.parts.len(), 2, "{}", status(&ui));
    ui.wake_after(Duration::from_millis(200));
    assert!(ui.app().checks.parts.is_empty());
    assert_eq!(items(&ui), empty + 1, "the one of the other folder");
    add(&mut ui, &dir);
    assert_eq!(status(&ui), format!("\"Sampler\" was not added: {HANGS}"));
    end_look(&mut ui);
    add(&mut ui, &dir);
    run_all(&mut ui);
    assert_eq!(items(&ui), empty + 2, "{}", status(&ui));
    drop(held);
}

/// The same when four dropped looks do not end, in four other folders. They are counted
/// from when the item waits for nothing else.
#[test]
fn an_item_behind_four_dropped_looks_is_refused() {
    let dir = library("look-behind-four");
    let songs: Vec<PathBuf> = (0..4)
        .map(|number| {
            let folder = dir.join(format!("{number}"));
            std::fs::create_dir(&folder).unwrap();
            saved_song(&folder, "Own.ron")
        })
        .collect();
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    for song in &songs {
        ask(&mut ui, song);
    }
    add(&mut ui, &dir);
    ui.wake_after(Duration::from_secs(20));
    assert_eq!(held.len(), 4);
    ui.app_mut().checks.drop_open(None);
    ui.deliver(AppMessage::Tick);
    ui.wake_after(Duration::from_millis(29_900));
    assert_eq!(ui.app().checks.parts.len(), 1, "{}", status(&ui));
    ui.wake_after(Duration::from_millis(200));
    assert_eq!(status(&ui), format!("\"Sampler\" was not added: {HANGS}"));
    assert!(ui.run_held_work(0));
    add(&mut ui, &dir);
    assert!(ui.run_held_work(3));
    assert_eq!(items(&ui), 1, "{}", status(&ui));
    drop(held);
}

/// Slow items from one library folder take turns, and the time of each starts with its
/// turn. An open goes before those that have not started.
#[test]
fn slow_items_all_go_in() {
    let dir = library("look-turns");
    let own = saved_song(&dir, "Own.ron");
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    for _ in 0..3 {
        add(&mut ui, &dir);
    }
    assert_eq!(held.len(), 1);
    ui.wake_after(Duration::from_secs(20));
    end_look(&mut ui);
    assert_eq!(items(&ui), 1, "{}", status(&ui));
    ui.wake_after(Duration::from_secs(20));
    ask(&mut ui, &own);
    assert_eq!(ui.app().checks.looks.count(), 1);
    end_look(&mut ui);
    assert_eq!(items(&ui), 2, "{}", status(&ui));
    // Now the open looks, and the third item waits for it.
    ui.wake_after(Duration::from_secs(20));
    assert_eq!(ui.app().checks.looks.count(), 1);
    let open = ui.app().checks.open.as_ref().expect("it waits");
    assert!(open.looks(), "before the third item");
    assert_eq!(ui.app().checks.parts.len(), 1);
    drop(held);
}

/// The three items go in, with no open between them.
#[test]
fn three_slow_items_go_in() {
    let dir = library("look-three");
    let mut ui = Ui::with_app(empty_app(&dir));
    let held = hold_work();
    for _ in 0..3 {
        add(&mut ui, &dir);
    }
    for number in 1..=3 {
        ui.wake_after(Duration::from_secs(20));
        end_look(&mut ui);
        assert_eq!(items(&ui), number, "{}", status(&ui));
    }
    drop(held);
}

/// Four checks of whole files that hang stop no look.
#[test]
fn checks_that_hang_stop_no_look() {
    let (_dir, path, mut ui) = own("look-checks");
    let hung: Vec<_> = (0..MOST_RUNNING)
        .map(|_| Arc::clone(&ui.app().checks.running))
        .collect();
    let held = hold_work();
    ask(&mut ui, &path);
    run_all(&mut ui);
    assert_eq!(opened(&ui), Some(&*path));
    drop((held, hung));
}

/// A patch past a hard limit is refused after its look, and the open one stays with
/// its edits. An item that does not fit says so after the start it has for any refusal.
#[test]
fn too_much_audio_is_refused_after_the_look() {
    let dir = library("look-full");
    let own = saved_song(&dir, "Own.ron");
    let mut app = empty_app(&dir);
    edit(&mut app);
    app.session.audio.store.limits.originals = 1;
    let before = app.current_patch();
    app.open_path(&own);
    let _ = app.send(AppMessage::Tick);
    let memory = kudelma_host_desktop::audio_file::Limit::Memory.of_opened();
    let said = format!("Could not open \"Own.ron\": {memory}. The current patch is unchanged.");
    assert_eq!(app.alerts.status(), said);
    let asked = app.overlays.question.as_ref().unwrap();
    assert_eq!(asked.answers(), [Answer::Ok], "unsaved changes are not asked about");
    assert_eq!(app.current_patch(), before);

    let mut ui = Ui::with_app(app);
    add(&mut ui, &dir);
    assert_eq!(items(&ui), 0);
    let said = format!(
        "Cannot insert Sampler: {}",
        kudelma_host_desktop::audio_file::Limit::Memory
    );
    assert_eq!(status(&ui), said);
}
