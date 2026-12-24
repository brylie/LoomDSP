use super::*;
use std::sync::mpsc;
use std::time::Duration;

/// A waker whose messages land in the returned receiver.
fn waker() -> (Waker<u32>, mpsc::Receiver<u32>) {
    let (sender, inbox) = mpsc::channel();
    (Waker::new(sender, Arc::new(|| {})), inbox)
}

/// An open dialog with nothing set.
fn open_request() -> FileRequest {
    FileRequest {
        action: crate::effect::FileAction::Open,
        title: "Open".into(),
        filters: Vec::new(),
        folder: None,
        file_name: None,
    }
}

/// A clipboard in memory, for the driver's tests: no display needed.
/// Clones are handles onto the same text, as two handles onto the system's
/// clipboard are.
#[derive(Clone, Default)]
struct Memory(std::sync::Arc<std::sync::Mutex<Option<String>>>);

impl crate::clipboard::Backend for Memory {
    fn get(&mut self) -> ClipboardText {
        ClipboardText::from_text(self.0.lock().unwrap().clone())
    }

    fn set(&mut self, text: String) -> bool {
        *self.0.lock().unwrap() = Some(text);
        true
    }
}

/// A driver with no window over `NoServices`, with a clipboard in memory.
fn driver() -> ShellDriver<u32, NoServices> {
    ShellDriver {
        services: NoServices,
        clipboard: crate::clipboard::Clipboard::new({
            let memory = Memory::default();
            move || memory.clone()
        }),
        access: None,
        window: None,
        title: String::new(),
        note: None,
        captures: Vec::new(),
        exit: false,
    }
}

/// With no services, each dialog is dismissed, its answer through the
/// waker.
#[test]
fn no_services_answers_dismissed() {
    let (waker, inbox) = waker();
    let mut services = NoServices;
    services.file_dialog(
        open_request(),
        Reply::new(|path: Option<PathBuf>| 10 + u32::from(path.is_some())),
        &waker,
    );
    services.ask(
        Question {
            level: crate::effect::Level::Info,
            title: "Title".into(),
            text: "Text".into(),
            buttons: vec!["OK".into()],
        },
        Reply::new(|choice: Choice| 20 + u32::from(choice.is_some())),
        &waker,
    );
    assert_eq!(inbox.try_iter().collect::<Vec<_>>(), [10, 20]);
}

/// A capture waits for the end of the turn, when the shell has its layers
/// to draw with; nothing is answered before.
#[test]
fn a_capture_waits_for_the_end_of_the_turn() {
    let (waker, inbox) = waker();
    let mut driver = driver();
    driver.capture(Reply::new(|_image: Result<Image, NoGpu>| 1), &waker);
    assert_eq!(driver.captures.len(), 1);
    assert!(inbox.try_recv().is_err());
}

/// Quitting sets a flag the loop acts on after the turn, since a driver
/// call has no event loop in hand.
#[test]
fn quitting_sets_a_flag() {
    let mut driver = driver();
    Driver::<u32>::exit(&mut driver);
    assert!(driver.exit);
}

/// Work runs on another thread and answers through the waker.
#[test]
fn work_runs_on_another_thread() {
    let (waker, inbox) = waker();
    let mut driver = driver();
    let here = thread::current().id();
    driver.work(
        Job::new(move |waker: &Waker<u32>| {
            waker.send(u32::from(thread::current().id() != here));
        }),
        &waker,
    );
    assert_eq!(inbox.recv_timeout(Duration::from_secs(5)), Ok(1));
}

/// The clipboard and dialogs go to the services; the title and limits go
/// nowhere while there is no window.
#[test]
fn the_rest_goes_to_the_services() {
    let (waker, inbox) = waker();
    let mut driver = driver();
    driver.window(&WindowSpec {
        title: "No window yet".into(),
        min_size: None,
    });
    driver.file_dialog(open_request(), Reply::new(|_: Option<PathBuf>| 4), &waker);
    driver.ask(
        Question {
            level: crate::effect::Level::Info,
            title: String::new(),
            text: String::new(),
            buttons: Vec::new(),
        },
        Reply::new(|_: Choice| 5),
        &waker,
    );
    assert_eq!(inbox.try_iter().collect::<Vec<_>>(), [4, 5]);
}

/// The clipboard is the shell's own, on its thread: a write, then a read
/// that answers through the waker, and a field's paste that answers its
/// `Paste`. Neither answers in the call itself.
#[test]
fn the_clipboard_is_the_shells_own() {
    let (waker, inbox) = waker();
    let mut driver = driver();
    let (written, took) = mpsc::channel();
    driver.clipboard_write(
        "osc".into(),
        crate::Written::new(move |answer| {
            let _ = written.send(answer);
        }),
    );
    assert_eq!(
        took.recv_timeout(std::time::Duration::from_secs(5)),
        Ok(crate::ClipboardWritten::Accepted)
    );
    driver.clipboard_read(
        Reply::new(|text: ClipboardText| u32::from(text == ClipboardText::Text("osc".into()))),
        &waker,
    );
    assert_eq!(inbox.recv_timeout(std::time::Duration::from_secs(5)), Ok(1));
    let (answers, pasted) = mpsc::channel();
    let wake: crate::Wake = std::sync::Arc::new(|| {});
    driver.clipboard_paste(crate::Paste::new(
        kudelma_ui_core::UiId::panel("form").with("name"),
        0,
        answers,
        wake,
    ));
    let (_, _, text) = pasted
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("a paste answer");
    assert_eq!(text, ClipboardText::Text("osc".into()));
}

/// Each of our shapes becomes its own winit cursor, and the resize shapes
/// the two-way arrows the canvas asks for.
#[test]
fn each_cursor_becomes_its_own_winit_cursor() {
    let icons: Vec<CursorIcon> = Cursor::ALL.into_iter().map(icon).collect();
    for (i, a) in icons.iter().enumerate() {
        for b in &icons[i + 1..] {
            assert_ne!(a, b);
        }
    }
    assert_eq!(icon(Cursor::Default), CursorIcon::Default);
    assert_eq!(icon(Cursor::ResizeHorizontal), CursorIcon::EwResize);
    assert_eq!(icon(Cursor::ResizeVertical), CursorIcon::NsResize);
    assert_eq!(icon(Cursor::ResizeDiagonal), CursorIcon::NwseResize);
}

/// A capture asked for before the first frame waits for it, so it never
/// gives a blank image; once a frame has been shown, every capture waiting
/// is drawn.
#[test]
fn a_capture_waits_for_the_first_frame() {
    let mut captures = vec![1, 2];
    assert!(due_captures(false, &mut captures).is_empty());
    assert_eq!(captures, [1, 2], "still waiting");
    assert_eq!(due_captures(true, &mut captures), [1, 2]);
    assert!(captures.is_empty());
}

/// The driver keeps the app's last title, so the note for lost graphics is
/// added after it and taken away again, and a note that does not change
/// sets nothing (ui-layer.md, section 2, rule 12).
#[test]
fn the_title_note_goes_after_the_apps_title() {
    let mut driver = driver();
    driver.window(&WindowSpec {
        title: "Subtractive - Kudelma".into(),
        min_size: None,
    });
    assert_eq!(driver.title, "Subtractive - Kudelma");
    driver.title_note(Some(gpu::recovery::RESTARTING_NOTE));
    assert_eq!(driver.note, Some(gpu::recovery::RESTARTING_NOTE));
    driver.title_note(Some(gpu::recovery::RESTARTING_NOTE));
    driver.title_note(None);
    assert_eq!(driver.note, None);
}

/// A write answer is shown in debug output by name only.
#[test]
fn a_write_answer_debugs_by_name() {
    assert_eq!(format!("{:?}", crate::Written::new(|_| {})), "Written");
}
