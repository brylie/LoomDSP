//! Open recent's submenu beside File (visual-system.md, Submenus): its
//! keys, clicks, delays, rows, and Clear recent.

use super::{open_by_keys, patches};
use crate::Message as AppMessage;
use crate::menus::{clear_recent_id, open_recent_id, recent_id, recent_row_id};
use crate::recent::{Hover, Message as Recent};
use crate::tests::app;
use crate::toolbar::BarMenu;
use crate::ui_test::Ui;
use kudelma_test::TempDir;
use kudelma_ui_core::{Key, Modifiers, UiId};
use std::path::PathBuf;
use std::time::Duration;

/// An app that has opened `count` patches in `dir`, newest last, laid out.
fn with_recent(dir: &std::path::Path, count: usize) -> (Ui, Vec<PathBuf>) {
    let files = patches(dir, count);
    let mut ui = Ui::with_app(app());
    for file in &files {
        assert!(ui.app_mut().open_path(file));
    }
    ui.redraw();
    (ui, files)
}

/// The File button.
fn file_button() -> UiId {
    crate::toolbar::toolbar_id().with(BarMenu::File.name())
}

/// True while File is open.
fn file_open(ui: &Ui) -> bool {
    ui.app().overlays.bar_menu() == Some(BarMenu::File)
}

/// True while the submenu is open.
fn submenu_open(ui: &Ui) -> bool {
    ui.app().ui_snapshot().recent.is_some()
}

/// From the keys: Enter on Open recent opens the submenu with File still
/// open and focuses its first row; Left goes back to Open recent with the
/// submenu closed; Right opens it again; Escape in it goes back, and
/// Escape again closes File (the WAI-ARIA menu pattern).
#[test]
fn the_keys_go_in_and_out_of_the_submenu() {
    let dir = TempDir::new("recent-sub-keys");
    let (mut ui, files) = with_recent(&dir.0, 2);
    ui.a11y_action(&file_button(), accesskit::Action::Focus);
    ui.redraw();
    open_by_keys(&mut ui);
    let newest = recent_row_id(&files[1]);
    assert!(file_open(&ui) && submenu_open(&ui), "File stays open beside it");
    assert_eq!(ui.runtime().focused(), Some(&newest), "on its first row");

    for back in [Key::Left, Key::Escape] {
        ui.tap(back, Modifiers::NONE);
        ui.redraw();
        assert!(!submenu_open(&ui), "{back:?} closed it");
        assert!(file_open(&ui), "{back:?} kept File");
        assert_eq!(ui.runtime().focused(), Some(&open_recent_id()), "{back:?} went back");
        assert!(ui.runtime().focus_ring().is_some(), "with a ring");
        ui.tap(Key::Right, Modifiers::NONE);
        ui.redraw();
        assert!(submenu_open(&ui), "Right opened it");
        assert_eq!(ui.runtime().focused(), Some(&newest), "and went in");
    }
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.redraw();
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.redraw();
    assert!(!file_open(&ui) && !submenu_open(&ui), "the second Escape closed File");
}

/// Right on another item of File opens nothing, and Up or Down in File
/// closes a submenu the pointer opened, as the keys have left Open recent.
#[test]
fn right_elsewhere_does_nothing_and_a_move_in_file_closes_the_submenu() {
    let dir = TempDir::new("recent-sub-right");
    let (mut ui, _) = with_recent(&dir.0, 1);
    ui.a11y_action(&file_button(), accesskit::Action::Focus);
    ui.redraw();
    ui.tap(Key::Enter, Modifiers::NONE);
    ui.redraw();
    let first = ui.runtime().focused().cloned();
    ui.tap(Key::Right, Modifiers::NONE);
    ui.redraw();
    assert!(!submenu_open(&ui), "Right on New opens nothing");
    assert_eq!(ui.runtime().focused().cloned(), first, "and moves nothing");

    ui.click_at(&open_recent_id());
    ui.redraw();
    assert!(submenu_open(&ui), "the click opened it");
    ui.tap(Key::Down, Modifiers::NONE);
    ui.redraw();
    assert!(!submenu_open(&ui), "Down in File closed it");
    assert!(file_open(&ui), "and kept File");
}

/// A click on Open recent opens the submenu at once and leaves the focus
/// on the item, with no ring; a second click keeps it open (rule 4). A
/// click on a row opens that patch, closes both menus, and gives the
/// focus to the File button.
#[test]
fn a_click_opens_it_and_a_row_click_chooses() {
    let dir = TempDir::new("recent-sub-click");
    let (mut ui, files) = with_recent(&dir.0, 2);
    ui.click_at(&file_button());
    ui.redraw();
    for click in ["first", "second"] {
        ui.click_at(&open_recent_id());
        ui.redraw();
        assert!(submenu_open(&ui), "the {click} click leaves it open");
        assert!(file_open(&ui));
        assert_eq!(ui.runtime().focused(), Some(&open_recent_id()), "{click}");
    }
    let oldest = recent_row_id(&files[0]);
    ui.click_at(&oldest);
    ui.redraw();
    ui.redraw();
    assert!(!file_open(&ui) && !submenu_open(&ui), "choosing closed both");
    assert_eq!(
        ui.app().session.document.file(),
        Some(files[0].as_path()),
        "and opened it"
    );
    assert_eq!(ui.runtime().focused(), Some(&file_button()), "the focus is on File");
}

/// A press outside both menus closes both.
#[test]
fn a_press_outside_closes_both() {
    let dir = TempDir::new("recent-sub-outside");
    let (mut ui, _) = with_recent(&dir.0, 1);
    ui.click_at(&file_button());
    ui.click_at(&open_recent_id());
    ui.redraw();
    assert!(submenu_open(&ui));
    ui.move_to(kudelma_ui_core::Point::new(900.0, 600.0));
    ui.press();
    ui.release();
    ui.redraw();
    assert!(!file_open(&ui) && !submenu_open(&ui));
}

/// The pointer resting on Open recent opens the submenu after the open
/// delay, not before (rule 1); resting on another item of File closes it
/// after the close delay, and coming back first keeps it (rule 2).
#[test]
fn the_pointer_opens_and_closes_it_after_its_delays() {
    let dir = TempDir::new("recent-sub-delays");
    let (mut ui, _) = with_recent(&dir.0, 1);
    ui.click_at(&file_button());
    ui.redraw();
    let open_recent = ui.box_of(&open_recent_id());
    ui.move_to(open_recent.center());
    ui.wake_after(crate::style::MENU_OPEN_DELAY - Duration::from_millis(50));
    ui.redraw();
    assert!(!submenu_open(&ui), "not before the delay");
    ui.wake_after(Duration::from_millis(60));
    ui.redraw();
    assert!(submenu_open(&ui), "after it");

    // Straight down onto Browse library, outside the way to the submenu.
    let browse = ui.box_of(&crate::toolbar::menu::item_id(BarMenu::File, "browse"));
    let below = kudelma_ui_core::Point::new(open_recent.x + 4.0, browse.center().y);
    ui.move_to(below);
    ui.wake_after(crate::style::MENU_CLOSE_DELAY - Duration::from_millis(50));
    ui.redraw();
    assert!(submenu_open(&ui), "not before the delay");
    ui.move_to(open_recent.center());
    ui.wake_after(crate::style::MENU_CLOSE_DELAY);
    ui.redraw();
    assert!(submenu_open(&ui), "coming back kept it");
    ui.move_to(below);
    ui.wake_after(crate::style::MENU_CLOSE_DELAY + Duration::from_millis(10));
    ui.redraw();
    assert!(!submenu_open(&ui), "after the delay away it closed");
    assert!(file_open(&ui), "and File stayed");
}

/// A submenu the keys opened stays while the pointer moves to another
/// item of File (rule 6).
#[test]
fn a_submenu_the_keys_opened_stays_for_the_pointer() {
    let dir = TempDir::new("recent-sub-keys-stay");
    let (mut ui, _) = with_recent(&dir.0, 1);
    ui.a11y_action(&file_button(), accesskit::Action::Focus);
    ui.redraw();
    open_by_keys(&mut ui);
    ui.send(AppMessage::Recent(Recent::Hovered(Hover::Other)));
    ui.wake_after(crate::style::MENU_CLOSE_DELAY * 2);
    ui.redraw();
    assert!(submenu_open(&ui));
}

/// Clear recent empties the list, keeps the last folder, closes both menus,
/// gives the focus to the File button, and turns Open recent off.
#[test]
fn clear_recent_empties_the_list_only() {
    let dir = TempDir::new("recent-sub-clear");
    let (mut ui, files) = with_recent(&dir.0, 2);
    ui.app_mut().rig.recent.used_folder_of(&files[0]).unwrap();
    let folder = ui.app().rig.recent.last_folder().map(std::path::Path::to_path_buf);
    assert!(folder.is_some());
    ui.click_at(&file_button());
    ui.click_at(&open_recent_id());
    ui.redraw();
    ui.click_at(&clear_recent_id());
    ui.redraw();
    assert!(ui.app().rig.recent.files().is_empty(), "the list is empty");
    assert_eq!(
        ui.app().rig.recent.last_folder().map(std::path::Path::to_path_buf),
        folder,
        "the folder stays"
    );
    assert!(!file_open(&ui) && !submenu_open(&ui), "both closed");
    assert_eq!(ui.runtime().focused(), Some(&file_button()));
    let model = ui.app().toolbar_model();
    let recent = model.buttons.iter().find(|button| button.name == "recent").unwrap();
    assert!(!recent.enabled, "Open recent is off");
}

/// A row shows the patch's name over its folder, from "~" inside the home
/// folder; a screen reader hears, and the hover text shows, the whole
/// path. Open recent says it has a menu, and whether it is open.
#[test]
fn a_row_shows_its_folder_from_home() {
    let dir = TempDir::new("recent-sub-home");
    let (mut ui, files) = with_recent(&dir.0, 1);
    let home = dir.0.parent().expect("a parent").to_path_buf();
    ui.app_mut().rig.recent.set_home(Some(home.clone()));
    ui.click_at(&file_button());
    ui.redraw();
    let tree = ui.a11y_tree();
    let open_recent = tree.node_by_id(&open_recent_id());
    assert!(open_recent.opens_menu(), "it says it has a menu");
    assert_eq!(open_recent.expanded(), Some(false));

    ui.click_at(&open_recent_id());
    ui.redraw();
    let rows = ui.app().ui_snapshot().recent.expect("open");
    let rest = dir.0.strip_prefix(&home).unwrap();
    let shown = format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display());
    assert_eq!(rows[0].folder, shown);
    assert!(ui.text(&shown).is_some(), "the row shows it");
    let tree = ui.a11y_tree();
    let whole = files[0].display().to_string();
    assert_eq!(
        tree.node_by_id(&recent_row_id(&files[0])).description(),
        Some(whole.as_str())
    );
    assert_eq!(tree.node_by_id(&open_recent_id()).expanded(), Some(true), "open now");
}

/// "~" alone stands for the home folder itself, and a folder outside it
/// shows whole.
#[test]
fn the_home_folder_is_a_tilde() {
    let home = PathBuf::from("/home/player");
    assert_eq!(crate::recent::shown_folder(&home, Some(&home)), "~");
    let elsewhere = PathBuf::from("/srv/patches");
    assert_eq!(crate::recent::shown_folder(&elsewhere, Some(&home)), "/srv/patches");
    assert_eq!(crate::recent::shown_folder(&home, None), "/home/player");
}

/// A folder too long for the row loses its middle to "…", and the
/// submenu keeps its width.
#[test]
fn a_long_folder_is_cut_in_its_middle() {
    let deep: PathBuf = std::iter::repeat_n("a-folder-with-a-long-name", 8).collect();
    let dir = TempDir::new("recent-sub-long");
    let folder = dir.0.join(deep);
    std::fs::create_dir_all(&folder).unwrap();
    let (mut ui, _) = with_recent(&folder, 1);
    ui.click_at(&file_button());
    ui.click_at(&open_recent_id());
    ui.redraw();
    let menu = ui.box_of(&recent_id());
    assert!(
        menu.width <= crate::recent::LIST_WIDTH + crate::style::scroll_gutter() + 1.0,
        "{menu:?}"
    );
    let texts = ui.painted_texts(kudelma_ui::Layer::Overlays);
    let cut = texts
        .iter()
        .map(|(text, _)| text)
        .find(|text| text.contains('…') && text.ends_with("long-name"))
        .expect("a folder cut in its middle, its end shown");
    assert!(cut.starts_with(std::path::MAIN_SEPARATOR), "its start shows: {cut}");
}

/// On the way to the submenu, the pointer crosses Browse library inside
/// the safe triangle and rests there past the close delay: the submenu
/// stays, and Browse library is neither hovered nor focused (rule 3).
#[test]
fn the_way_to_the_submenu_crosses_browse_library() {
    let dir = TempDir::new("recent-sub-triangle");
    let (mut ui, _) = with_recent(&dir.0, 3);
    ui.click_at(&file_button());
    ui.click_at(&open_recent_id());
    ui.redraw();
    let item = ui.box_of(&open_recent_id());
    let submenu = ui.box_of(&recent_id());
    let browse_id = crate::toolbar::menu::item_id(BarMenu::File, "browse");
    let browse = ui.box_of(&browse_id);
    ui.move_to(kudelma_ui_core::Point::new(item.x + item.width - 20.0, item.center().y));
    let on_the_way = kudelma_ui_core::Point::new(submenu.x - 12.0, browse.center().y);
    assert!(browse.contains(on_the_way), "{on_the_way:?} is over Browse library");
    ui.move_to(on_the_way);
    ui.wake_after(crate::style::MENU_CLOSE_DELAY * 2);
    ui.redraw();
    assert!(submenu_open(&ui), "the submenu stays");
    assert_ne!(
        ui.runtime().hovered(),
        Some(&browse_id),
        "Browse library is not hovered"
    );
    assert_ne!(ui.runtime().focused(), Some(&browse_id), "nor focused");
}

/// A screen reader's Click on Open recent opens the submenu and moves into
/// it, as Enter does, so the reader is not left outside it.
#[test]
fn a_screen_readers_click_goes_into_the_submenu() {
    let dir = TempDir::new("recent-sub-reader");
    let (mut ui, files) = with_recent(&dir.0, 1);
    ui.a11y_action(&file_button(), accesskit::Action::Focus);
    ui.redraw();
    ui.tap(Key::Enter, Modifiers::NONE);
    ui.redraw();
    ui.a11y_action(&open_recent_id(), accesskit::Action::Click);
    ui.redraw();
    ui.redraw();
    assert!(submenu_open(&ui));
    assert_eq!(ui.runtime().focused(), Some(&recent_row_id(&files[0])));
}
