//! Open asks about unsaved changes last (files.md, Asking before losing work).

use super::looking::{close_question, opened, run_all, status};
use super::*;
use crate::FileAction;
use crate::recent;

/// A window whose patch `Mine.ron` has an unsaved change, beside a patch `Choir.ron`
/// with no audio.
fn changed(name: &str) -> (TempDir, PathBuf, Ui) {
    let dir = TempDir::new(name);
    let choir = dir.join("Choir.ron");
    std::fs::write(&choir, "Patch(version: 1, metadata: Metadata(name: \"Choir\"))").unwrap();
    let mut app = empty_app(&dir);
    assert!(app.write_to(dir.join("Mine.ron")));
    edit(&mut app);
    (dir, choir, Ui::with_app(app))
}

/// The title of the question, if one is open.
fn asked(ui: &Ui) -> Option<String> {
    Some(ui.app().overlays.question.as_ref()?.model().title)
}

/// Answers the question.
fn press(ui: &mut Ui, answer: Answer) {
    assert!(asked(ui).is_some(), "{}", status(ui));
    ui.send(AppMessage::Question(QuestionMessage::Answer(answer)));
}

/// What is asked before `Choir.ron` opens.
const ASKED: &str = "Save changes to \"Mine.ron\" before opening \"Choir.ron\"?";

/// Each way to open a file asks last, with both names. Cancel keeps the patch, and says
/// so. Don't Save opens the other.
#[test]
fn each_way_in_asks_last() {
    let dialog = |ui: &mut Ui, path: &Path| {
        fake::answer_open(Some(path.to_path_buf()));
        ui.send(AppMessage::File(FileAction::Open));
        fake::answer_open(None);
    };
    let recent = |ui: &mut Ui, path: &Path| {
        ui.app_mut().rig.recent.remember(path).unwrap();
        ui.app_mut().open_recent_list();
        ui.send(AppMessage::Recent(recent::Message::Pick(0)));
    };
    let drop = |ui: &mut Ui, path: &Path| {
        ui.app_mut().file_dropped(path.to_path_buf());
        ui.send(AppMessage::DropsDone);
    };
    type Way<'a> = (&'a str, &'a dyn Fn(&mut Ui, &Path));
    let ways: [Way<'_>; 4] = [
        ("dialog", &dialog),
        ("recent", &recent),
        ("patches", &pick_in_your_patches),
        ("drop", &drop),
    ];
    for (way, opens) in ways {
        let (dir, choir, mut ui) = changed("last-ways");
        let mine = dir.join("Mine.ron");
        opens(&mut ui, &choir);
        assert_eq!(asked(&ui).as_deref(), Some(ASKED), "{way}");
        press(&mut ui, Answer::Cancel);
        assert_eq!(status(&ui), "\"Choir.ron\" was not opened.", "{way}");
        assert_eq!(opened(&ui), Some(&*mine), "{way}");
        assert!(ui.app().unsaved(), "{way}");

        opens(&mut ui, &choir);
        press(&mut ui, Answer::DontSave);
        assert_eq!(opened(&ui), Some(&*choir), "{way}");
    }
}

/// An example from module help asks last too, with its own name.
#[test]
fn an_example_from_help_asks_last() {
    let (dir, _, mut ui) = changed("last-example");
    let descriptor = loom_modules::registry().resolve("loom.osc.sine").unwrap();
    let ask = |ui: &mut Ui| {
        ui.app_mut().overlays.help = Some(crate::help::Help::new(descriptor));
        ui.send(AppMessage::HelpExample);
    };
    ask(&mut ui);
    let title = asked(&ui).unwrap();
    assert!(
        title.starts_with("Save changes to \"Mine.ron\" before opening \""),
        "{title}"
    );
    press(&mut ui, Answer::Cancel);
    assert_eq!(opened(&ui), Some(&*dir.join("Mine.ron")));
    assert!(ui.app().unsaved());
    ask(&mut ui);
    press(&mut ui, Answer::DontSave);
    assert_eq!(opened(&ui), None, "an untitled copy");
    assert!(!ui.app().unsaved());
    let modules = ui.app().current_patch().modules;
    assert!(
        modules.iter().any(|module| module.kind.starts_with("loom.osc.sine")),
        "{modules:?}"
    );
}

/// A patch that cannot open costs no save: the player is not asked.
#[test]
fn a_patch_that_cannot_open_asks_nothing() {
    let (dir, choir, mut ui) = changed("last-fails");
    for text in [None, Some("Patch(version: 1, modules: 3)")] {
        match text {
            Some(text) => std::fs::write(&choir, text).unwrap(),
            None => std::fs::remove_file(&choir).unwrap(),
        }
        assert!(!ui.app_mut().open_path(&choir));
        let question = ui.app().overlays.question.as_ref().unwrap();
        assert_eq!(question.answers(), [Answer::Ok]);
        assert!(status(&ui).starts_with("Could not open"), "{}", status(&ui));
        close_question(&mut ui);
        assert_eq!(opened(&ui), Some(&*dir.join("Mine.ron")));
        assert!(ui.app().unsaved());
    }

    // A patch past a limit is refused before the player is asked about the edits.
    let own = crate::audio_data::tests::saved_song(&dir, "Own.ron");
    ui.app_mut().session.audio.store.limits.files = 1;
    ui.app_mut().open_path(&own);
    ui.send(AppMessage::Tick);
    run_all(&mut ui);
    let question = ui.app().overlays.question.as_ref().unwrap();
    assert_eq!(question.answers(), [Answer::Ok], "only the error shows");
    let limit = loom_host_desktop::audio_file::Limit::Files.of_opened();
    let refused = format!("Could not open \"Own.ron\": {limit}. The current patch is unchanged.");
    assert_eq!(status(&ui), refused);
    close_question(&mut ui);
    assert_eq!(opened(&ui), Some(&*dir.join("Mine.ron")));
    assert!(ui.app().unsaved());
}

/// Save writes the patch first, and then the other opens. The file that is opened may be
/// the one that was written: it is read again.
#[test]
fn save_writes_and_reads_again() {
    let (dir, choir, mut ui) = changed("last-save");
    let mine = dir.join("Mine.ron");
    let edited = ui.app().current_patch();
    let before = ui.app().session.id;
    ui.app_mut().open_path(&mine);
    press(&mut ui, Answer::Save);
    assert_ne!(ui.app().session.id, before);
    assert_eq!(ui.app().current_patch().modules, edited.modules, "as it was written");
    assert!(!ui.app().unsaved());

    ui.app_mut().open_path(&choir);
    assert_eq!(opened(&ui), Some(&*choir), "nothing to ask about");
}

/// A Save whose dialog is cancelled does not open the other.
#[test]
fn no_save_means_no_open() {
    let dir = TempDir::new("last-no-save");
    let choir = dir.join("Choir.ron");
    std::fs::write(&choir, "Patch(version: 1)").unwrap();
    let mut app = crate::tests::app();
    edit(&mut app);
    let mut ui = Ui::with_app(app);
    fake::answer_save(None);
    ui.app_mut().open_path(&choir);
    press(&mut ui, Answer::Save);
    assert_eq!(status(&ui), "\"Choir.ron\" was not opened.");
    assert!(!ui.app().checks.open_waits());
    assert_eq!(opened(&ui), None);
}

/// A file that is written under the question is read again after Don't Save, and the
/// player is not asked a second time about what they gave up.
#[test]
fn a_write_under_the_question_reads_again() {
    let (_dir, choir, mut ui) = changed("last-written");
    ui.app_mut().open_path(&choir);
    std::fs::write(&choir, "Patch(version: 1, metadata: Metadata(name: \"Newer\"))").unwrap();
    ui.app_mut().checks.saved();
    press(&mut ui, Answer::DontSave);
    assert_eq!(asked(&ui), None);
    assert_eq!(ui.app().session.document.name(), "Newer");
}

/// While a save that Open waits for is under way, a newer open takes the place of the
/// older one. The save goes on alone.
#[test]
fn a_newer_open_takes_the_place_of_one_that_waits_for_its_save() {
    let dir = TempDir::new("last-newer");
    let files = ["Song.ron", "First.ron", "Second.ron"].map(|file| dir.join(file));
    for file in &files[1..] {
        std::fs::write(file, "Patch(version: 1)").unwrap();
    }
    let (mut app, module) = crate::audio_data::tests::app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let mut ui = Ui::with_app(app);
    let held = hold_work();
    fake::answer_save(Some(files[0].clone()));
    ui.app_mut().open_path(&files[1]);
    press(&mut ui, Answer::Save);
    assert_eq!(status(&ui), "Saving \"Song.ron\", then opening \"First.ron\"");
    ui.app_mut().open_path(&files[2]);
    ui.send(AppMessage::Tick);
    assert_eq!(status(&ui), "Saving \"Song.ron\". \"First.ron\" was not opened.");
    let newer = "Save changes to \"Untitled\" before opening \"Second.ron\"?";
    assert_eq!(asked(&ui).as_deref(), Some(newer), "the save waits still");
    press(&mut ui, Answer::Cancel);
    run_all(&mut ui);
    assert_eq!(opened(&ui), Some(&*files[0]), "saved, and nothing opened");
    drop(held);
}
