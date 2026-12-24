//! File commands: the patch name and unsaved mark, Save, Save As, New,
//! Open, and replacing the patch with another (`docs/design/files.md`).

use crate::dialogs::Waiting;
use crate::opening::Start;
use crate::overlays::Overlay;
use crate::question::{AfterDiscard, Answer, Kind, Message as QuestionMessage, Question};
use crate::saving::Target;
use crate::session::{PatchSession, Started};
use crate::whole_audio::Opens;
use crate::{App, Args, FileAction, Loaded, Message, alerts, bench, control, files, settings};
#[cfg(test)]
use crate::{Source, opening::Read};
use kudelma_core::EngineConfig;
use kudelma_host_desktop::AudioOutput;
use kudelma_patch::Patch;
use kudelma_patch::data::name::{self, visible};
use kudelma_ui_core::UiId;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The status bar text when Save to library is asked with no sub-patch to
/// save: at the top level, or on a tile that is not one.
pub(crate) const SAVE_TO_LIBRARY_INSIDE: &str = "Save to library works on a sub-patch: open one, or use its tile menu";

/// The output that the next patch will play on.
pub(crate) struct NextOutput {
    output: Result<AudioOutput, String>,
    /// Its rate, or with none the rate that the engine has, in Hz.
    pub(crate) rate: f32,
}

impl App {
    /// The name of the patch as the title shows it, without the mark.
    pub(crate) fn patch_name(&self) -> String {
        self.session.document.title_name()
    }

    /// True when the patch differs from the file (`docs/design/files.md`).
    /// An edit in patch info counts too (patch-metadata.md), and so does a
    /// draft still being typed, though it is not in the history yet, so the
    /// title's mark and the unsaved-changes question agree (files.md, Text
    /// still being typed). Autosave does not read this: a draft alone
    /// starts no timer (autosave.md).
    pub(crate) fn unsaved(&self) -> bool {
        !self.session.edits.history.is_saved()
            || self.session.document.info_unsaved()
            || self.session.patch_info.part_authors_dirty()
            || self.has_draft()
    }

    /// The library folder, made if it is missing. `None`, with a status
    /// line, when there is none or it cannot be made: Save As then starts
    /// where the system chooses.
    pub(crate) fn library_folder(&mut self) -> Option<PathBuf> {
        let dir = self.rig.store.saved().library_folder()?;
        match std::fs::create_dir_all(&dir) {
            Ok(()) => Some(dir),
            Err(e) => {
                self.alerts
                    .warn(format!("Could not make the library folder \"{}\": {e}.", dir.display()));
                None
            }
        }
    }

    /// Where a dialog starts with no current file: the last folder used in
    /// one, or else the library folder (files.md, The last folder).
    pub(crate) fn dialog_folder(&mut self) -> Option<PathBuf> {
        match self.rig.recent.last_folder() {
            Some(dir) => Some(dir.to_path_buf()),
            None => self.library_folder(),
        }
    }

    /// Notes the folder of a file picked in a dialog. A failed write costs
    /// only the convenience, so it is only said.
    pub(crate) fn used_folder_of(&mut self, path: &Path) {
        if let Err(e) = self.rig.recent.used_folder_of(path) {
            self.alerts.warn(format!("Could not keep the last folder: {e}."));
        }
    }

    /// Puts the current file at the top of the recent list. It reads the
    /// document, so a copy of an example and a failed open never get there.
    /// Not with the control channel on: a script must not change the
    /// player's list (files.md, What is listed).
    pub(crate) fn remember_current(&mut self) {
        if !self.control.is_empty() {
            return;
        }
        let Some(file) = self.session.document.file() else {
            return;
        };
        // Absolute, so a relative path from the command line still opens
        // from another folder, and the same file is listed once.
        let path = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
        if let Err(e) = self.rig.recent.remember(&path) {
            self.alerts.warn(format!("Could not keep the recent patches: {e}."));
        }
    }

    /// Offers once per patch to add the user's name to its authors, before
    /// the first Save (patch-metadata.md, rule 3). Never with the control
    /// channel on, where nobody could answer a dialog. Returns true when it
    /// asked: the write to `target`, and then `next`, wait for the answer.
    fn offer_credit(&mut self, target: &Target, next: Option<AfterDiscard>) -> bool {
        let name = self.rig.store.saved().author.trim().to_string();
        if !self.control.is_empty() || !self.session.document.should_offer_credit(&name) {
            return false;
        }
        match files::author_question(&name, &self.session.document.info().authors) {
            Some(question) => {
                let waiting = Waiting::Credit {
                    name,
                    target: target.clone(),
                    next,
                };
                if self.ask_question(waiting, question) {
                    return true;
                }
                // Another dialog waits, so this one was not asked: the next
                // Save offers it again, as when no dialog can be shown.
                self.session.document.credit_not_asked();
                false
            }
            None => {
                self.session.document.credit_not_asked();
                false
            }
        }
    }

    /// The answer to the credit question: adds the name or not, then writes.
    pub(crate) fn credit_answered(&mut self, name: String, added: bool, target: Target, next: Option<AfterDiscard>) {
        if added {
            self.session.document.edit_info(|info| info.authors.push(name));
            // The authors box shows the new name, so its next edit
            // keeps it.
            // Only the authors box: a tag being typed stays.
            self.session.patch_info.authors = self.session.document.info().authors.join("\n");
        }
        self.begin_save(target, next);
    }

    /// Lists a patch given on the command line, in a normal windowed run.
    /// Not in a run that only measures or is driven by a script.
    pub(crate) fn remember_opened_at_start(&mut self, args: &Args) {
        let measuring = args.bench.bench || args.bench.measure || args.bench.measure_idle;
        if !measuring && args.patch.is_some() {
            self.remember_current();
        }
    }

    /// Save: to the current file, or Save As when there is none. Returns
    /// true if the patch was written by the time this returns, or is once its
    /// audio is.
    pub(crate) fn save(&mut self) -> bool {
        self.save_then(None)
    }

    /// Saves, then runs `next`. If the save fails or its dialog is cancelled,
    /// `next` never runs, so nothing is lost. A Replace question waits for
    /// its answer and carries `next` with it (files.md, Asking before losing
    /// work).
    ///
    /// Each draft commits first, and one that cannot commit stops the save
    /// (files.md, Text still being typed).
    pub(crate) fn save_then(&mut self, next: Option<AfterDiscard>) -> bool {
        if !self.ready_to_save() {
            return false;
        }
        // It joins one that waits, and asks nothing again.
        if self.saves.patch_waits() {
            return self.join_save(next).is_fine();
        }
        match self.session.document.file().map(Path::to_path_buf) {
            Some(path) => self.write_then(Target::known(path), next),
            None => self.save_as_then(next),
        }
    }

    pub(crate) fn save_as(&mut self) -> bool {
        self.save_as_then(None)
    }

    /// Asks where to save, saves there, then runs `next`. With the control
    /// channel on it stops, because a native picker would stop the app with
    /// nobody to close it (control-channel.md, rule 9).
    /// Each draft commits first, as for Save.
    pub(crate) fn save_as_then(&mut self, next: Option<AfterDiscard>) -> bool {
        if !self.ready_to_save() {
            return false;
        }
        if !self.control.is_empty() {
            self.alerts
                .warn("Save As opens a file dialog; use the `save` command instead.".to_string());
            return false;
        }
        // A patch with no file yet starts in the last folder used, or else
        // the library folder, made when it is missing, under a free name
        // taken from the patch name (files.md, The last folder).
        // The current file wins, then a hint with a folder (a recovered
        // copy's). A bare hint, as an example copy suggests, goes in the
        // library like a new patch, keeping its name.
        let start = match (
            self.session.document.file().map(Path::to_path_buf),
            self.session.document.save_start().map(Path::to_path_buf),
        ) {
            // The current file always wins, even one opened by a bare name.
            (Some(file), _) => Some(file),
            (None, Some(path)) if path.parent().is_some_and(|dir| !dir.as_os_str().is_empty()) => Some(path),
            (None, hint) => {
                let name = hint.as_deref().and_then(Path::file_stem).map_or_else(
                    || self.session.document.name().to_string(),
                    |stem| stem.to_string_lossy().into_owned(),
                );
                let folder = self.dialog_folder();
                let taken = |path: &Path| self.saves.library_writes(path);
                folder.map(|dir| files::free_path(&dir, &name, taken)).or(hint)
            }
        };
        // The answer comes on a later turn (`dialogs.rs`).
        self.ask_file(Waiting::SaveAs { next }, files::save_request(start.as_deref()));
        false
    }

    /// The Save As dialog's answer: saves there, then runs `next`, or asks
    /// first about a file the dialog did not ask about.
    pub(crate) fn save_as_chosen(&mut self, saving: files::Saving, next: Option<AfterDiscard>) -> bool {
        match saving {
            files::Saving::Cancelled => {
                if let Some(next) = &next {
                    self.cancel_open(next);
                }
                false
            }
            // The dialog did not ask about a file that is still to come.
            files::Saving::Chosen(path) if !path.exists() && self.saves.library_writes(&path) => {
                self.save_as_chosen(files::Saving::Confirm(path), next)
            }
            files::Saving::Chosen(path) => {
                self.used_folder_of(&path);
                self.write_then(Target::chosen(path), next)
            }
            files::Saving::Confirm(path) => {
                self.used_folder_of(&path);
                self.overlays.ask(Question::replace(Target::chosen(path), next));
                false
            }
        }
    }

    /// Writes the patch to `target`. If that worked, runs `next`. The first
    /// save of a patch by others may ask to credit the user first; the
    /// write then waits for the answer (`dialogs.rs`).
    pub(crate) fn write_then(&mut self, target: Target, next: Option<AfterDiscard>) -> bool {
        if self.offer_credit(&target, next.clone()) {
            return false;
        }
        self.begin_save(target, next).is_fine()
    }

    /// Ends any edit in progress, so the history and the saved mark see it.
    /// A canvas drag stays open: the rest of it becomes a step of its own
    /// when it ends.
    pub(crate) fn finish_edits(&mut self) {
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            self.record();
        }
    }

    /// Runs `next`, a New or a Quit, which would drop the patch, asking first if it has
    /// unsaved changes, or a save that waits (files.md, Asking before losing
    /// work).
    pub(crate) fn after_discard(&mut self, next: AfterDiscard) {
        self.finish_edits();
        if self.unsaved() || self.saves.patch_waits() {
            self.overlays.ask(Question::discard(self.patch_name(), next));
        } else {
            self.proceed(next);
        }
    }

    /// Does what was asked for, now that unsaved changes are dealt with.
    pub(crate) fn proceed(&mut self, next: AfterDiscard) {
        match next {
            AfterDiscard::New => {
                self.replace_with_empty_patch();
            }
            AfterDiscard::Close => self.quit_after_saves(),
            AfterDiscard::Open { id, .. } => self.open_answered(id),
        }
    }

    /// Handles a question message. An answer closes the question first, so
    /// that what it starts can ask another. Returns false when a Save or
    /// Replace answer wrote nothing: the status bar says why, and the control
    /// channel's reply says so too (control-channel.md, rule 9).
    pub(crate) fn question_message(&mut self, message: QuestionMessage) -> bool {
        if let QuestionMessage::Move(by) = message {
            if let Some(question) = self.overlays.question.as_mut() {
                question.step(by);
                // The highlight is the runtime's focus (row 3b).
                let answer = question.highlighted_id();
                self.effect(kudelma_ui::Effects::focus(answer));
            }
            return true;
        }
        let Some(question) = self.overlays.question.take() else {
            return true;
        };
        let answer = match message {
            QuestionMessage::Answer(answer) => answer,
            QuestionMessage::Activate => question.highlighted(),
            QuestionMessage::Escape | QuestionMessage::Move(_) => question.safe_answer(),
        };
        let kind = question.into_kind();
        match (kind, answer) {
            (Kind::Discard { next, .. }, Answer::Save) => self.save_then(Some(next)),
            (Kind::Discard { next, .. }, Answer::DontSave) => {
                self.stop_save();
                self.proceed(next);
                true
            }
            (Kind::Discard { next, .. }, Answer::Cancel) => {
                self.forget_after_save();
                self.cancel_open(&next);
                true
            }
            (Kind::QuitAnyway { .. }, Answer::Cancel) => {
                self.forget_after_save();
                true
            }
            (Kind::QuitAnyway { .. }, Answer::QuitAnyway) => {
                self.quit = true;
                true
            }
            (Kind::Replace { target, next }, Answer::Replace) => self.write_then(target, next),
            (Kind::Replace { next: Some(next), .. }, Answer::Cancel) => {
                self.cancel_open(&next);
                true
            }
            (
                Kind::ReplaceLibrary {
                    target,
                    file,
                    name,
                    lost_audio,
                },
                Answer::Replace,
            ) => self.save_library_written(*file, target, name, lost_audio).is_fine(),
            _ => true,
        }
    }

    /// Replaces the patch (and its engine) with `source`, here and now. If the source does
    /// not load, the running patch is unchanged.
    #[cfg(test)]
    pub(crate) fn replace(&mut self, source: Source) -> bool {
        let replaced = self.try_replace(source);
        self.report_replaced(replaced, |_| {})
    }

    /// A new empty patch, with the same final status for the window and the control channel.
    pub(crate) fn replace_with_empty_patch(&mut self) -> bool {
        let replaced = self.try_replace_with(Start::Empty);
        self.report_replaced(replaced, |app| app.alerts.say("new patch"))
    }

    /// Reports a replacement, then adds any warning about a superseded drop.
    pub(crate) fn report_replaced(&mut self, replaced: Result<bool, String>, report: impl FnOnce(&mut Self)) -> bool {
        let message = match replaced {
            Ok(skipped_drop) => {
                report(self);
                if skipped_drop {
                    self.warn_skipped_drop();
                }
                return true;
            }
            Err(e) => visible(&format!(
                "Could not open the patch: {e}. The current patch is unchanged."
            )),
        };
        self.show_error(&message);
        self.alerts.error(alerts::Cause::File, message);
        false
    }

    /// [`App::replace`], but says nothing when it cannot.
    #[cfg(test)]
    pub(crate) fn try_replace(&mut self, source: Source) -> Result<bool, String> {
        let next = self.next_output()?;
        let start = match source.read(&self.rig.library(), self.test_modules)? {
            Read::Ready(start) => start,
            Read::Patch(read) => {
                let registry = self.session.controller.registry();
                let opened = read.open_soon(registry, next.rate);
                opened.map_err(|refused| refused.why())?
            }
        };
        self.try_replace_on(next, start)
    }

    /// Chooses the output of the next patch. That starts no stream, so the old patch
    /// keeps playing.
    ///
    /// # Errors
    ///
    /// It plays now, and there would be no device to play on.
    pub(crate) fn next_output(&self) -> Result<NextOutput, String> {
        let playback = self.session.engine.stream.playback();
        // A lost named device is being waited for, so the new patch stays idle
        // too, rather than coming out of other speakers (device-changes.md).
        let (output, _) = match self
            .rig
            .output
            .lost_audio
            .as_ref()
            .filter(|lost| !lost.was_system_default)
        {
            Some(lost) => (Err(format!("waiting for \"{}\"", lost.device)), Vec::new()),
            None => settings::open_output(&self.rig, playback.is_off(), playback.is_fake()),
        };
        // Playing now and no device to play on afterwards: keep what plays.
        if let (Err(e), true) = (&output, self.session.engine.stream.is_playing()) {
            return Err(format!("the audio device is not available ({e})"));
        }
        let rate = output
            .as_ref()
            .map(|o| o.sample_rate() as f32)
            .unwrap_or(self.session.engine.stream.sample_rate());
        Ok(NextOutput { output, rate })
    }

    /// Replaces the patch (and its engine), and says nothing: the caller words why it
    /// could not. The running patch is unchanged then. On success, returns whether the
    /// replacement discarded a pending drop.
    pub(crate) fn try_replace_with(&mut self, start: Start) -> Result<bool, String> {
        let next = self.next_output()?;
        self.try_replace_on(next, start)
    }

    /// [`App::try_replace_with`], with the output that was chosen for it. The engine is
    /// built at its rate.
    pub(crate) fn try_replace_on(&mut self, next: NextOutput, start: Start) -> Result<bool, String> {
        // A recording goes on into the same file (rig.output.recorder).
        let NextOutput {
            output,
            rate: sample_rate,
        } = next;
        let playback = self.session.engine.stream.playback();
        let config = EngineConfig {
            output_safety: self.session.engine.stream.output_safety(),
            ..EngineConfig::with_sample_rate(sample_rate)
        };
        let mut loaded = Loaded::load(config, self.test_modules, start)?;
        loaded.log();
        // The history goes with its patch. What the last copy holds stays.
        let encoded = self.session.audio.store.encoded().clone();
        loaded.audio_store = loaded.audio_store.with_encoded(encoded);
        // A device can still refuse to start. Keep the old document and its
        // undo history until audio has accepted the replacement.
        let was_playing = self.session.engine.stream.is_playing();
        let previous_output = self.rig.output.playing.clone();
        self.stop_audio();
        self.session.engine.midi = None;
        let generation = self.generation + 1;
        let status = loaded.status();
        let output_safety = self.session.engine.stream.output_safety();
        let Started {
            session,
            start_error,
            buffer_note: _,
            first_midi,
            recording_stopped,
            fresh,
            repaired,
        } = PatchSession::start(
            loaded,
            crate::session::SessionOutput::Replace(output),
            sample_rate,
            generation,
            playback,
            output_safety,
            &mut self.rig,
        );
        if let Some(reason) = start_error.filter(|_| was_playing) {
            drop(session);
            let state = match self.restore_output(previous_output.as_ref()) {
                Ok(()) => "The previous output restarted".to_owned(),
                Err(restore) => {
                    self.session.engine.holding = false;
                    self.keep_engine_idle();
                    self.session.engine.stream.output_unavailable(&restore);
                    format!("Audio is off ({restore})")
                }
            };
            self.sync_audio_input();
            return Err(format!("the replacement audio stream failed ({reason}). {state}"));
        }
        self.generation = generation;
        self.checks.stop();
        self.stop_save();
        self.take_back_quit();
        self.alerts.begin_patch(status);
        // Goes last, as the threads of the old engine's watchers end with it.
        let mut old = std::mem::replace(&mut self.session, session);
        self.carry_expose_drag(old.pane.expose.take());
        self.a11y.patch_replaced();
        // The new patch's tiles and Outline rows are new elements, even where
        // a module ID repeats: they get new node IDs, and the canvas keeps
        // its own (ui-layer.md, section 4, rule 4).
        self.effect(kudelma_ui::Effects::renew_ids(crate::canvas::canvas_id()));
        self.effect(kudelma_ui::Effects::renew_ids(crate::pane::controls_id()));
        self.effect(kudelma_ui::Effects::renew_ids(crate::outline::tree_id()));
        // The canvas keeps its state across the swap and compares this key
        // with the one it saw. A new frame key resets pan and zoom to show the
        // whole patch.
        self.frame_key += 1;
        // The module view's framing is for its own patch only.
        if matches!(self.opening, Some(kudelma_canvas::Opening::Fit { .. })) {
            self.opening = None;
        }
        self.meter = bench::FrameMeter::default();
        // A part of the old patch's inspector lets go of the focus too, so
        // the runtime does not move it to the new inspector's first stop
        // and the canvas holds the keys of the new patch.
        if self
            .focus
            .as_ref()
            .is_some_and(|focus| focus.is_under(&crate::inspector::panel::inspector_id()))
        {
            self.effect(kudelma_ui::Effects::unfocus());
        }
        let skipped_drop = !std::mem::take(&mut self.drops).is_empty();
        self.alerts.clear(alerts::Cause::Commit);
        self.overlays.close_for_new_patch();
        // Commands waiting to be drawn still get their answer, except a
        // `sample`, which would measure a module of the new patch.
        self.control_pending = control::end_samples(std::mem::take(&mut self.control_pending));
        self.settle_session(first_midi, true, recording_stopped, fresh, repaired);
        // Nothing of the old patch waits for the engine now.
        self.refresh_engine_busy();
        self.run_files.copy_if_example(&mut self.session.document);
        self.run_files.another_patch();
        // The file that could not be read or written no longer matters.
        self.alerts.clear(alerts::Cause::File);
        // A kept problem with the devices stays only if it is still true.
        if self.session.engine.stream.is_playing() {
            self.audio_back();
        }
        if self.rig.input.open().is_some() || !self.input_wanted() {
            self.alerts.clear(alerts::Cause::AudioInput);
        }
        drop(old);
        // The new patch has no unsaved changes: the copy goes.
        self.autosave(Instant::now());
        Ok(skipped_drop)
    }

    /// Adds the drop explanation to the command's final status.
    pub(crate) fn warn_skipped_drop(&mut self) {
        self.add_warning("The dropped file was not opened: the patch changed first.");
    }

    /// Adds a sentence to the status, as a warning.
    pub(crate) fn add_warning(&mut self, warning: &str) {
        let status = self.alerts.status();
        if status.is_empty() {
            self.alerts.warn(warning);
        } else {
            let separator = if status.ends_with('.') { " " } else { ". " };
            self.alerts.append_warning(&format!("{separator}{warning}"));
        }
    }

    /// Tells the user that something failed, in the window, unless the
    /// control channel is on: the reply says so, and a question left open
    /// would block every later command (`docs/design/control-channel.md`,
    /// rule 9). A question already open stays: the status bar has this too.
    pub(crate) fn show_error(&mut self, message: &str) {
        if self.control.is_empty() && self.overlays.question.is_none() {
            self.overlays.ask(Question::error(message.to_string()));
        }
    }

    /// Runs a file command from the toolbar, a shortcut, or the window.
    pub(crate) fn file_action(&mut self, action: FileAction) {
        match action {
            FileAction::New => self.new_patch(),
            FileAction::Open => self.open(),
            FileAction::Save => {
                self.save();
            }
            FileAction::SaveAs => {
                self.save_as();
            }
            FileAction::SaveToLibrary => {
                if let Some(instance) = self.shown_instance() {
                    self.save_to_library(instance);
                } else {
                    self.alerts.warn(SAVE_TO_LIBRARY_INSIDE.to_string());
                }
            }
            // Opening the browser starts a task, so `App::update` handles
            // it before it reaches here.
            FileAction::Browse => {}
            FileAction::Close => self.after_discard(AfterDiscard::Close),
        }
    }

    pub(crate) fn new_patch(&mut self) {
        self.after_discard(AfterDiscard::New);
    }

    /// Asks for a patch file, and opens it. What that costs is asked about later, when the
    /// file is known to open.
    pub(crate) fn open(&mut self) {
        let current = self.session.document.file().map(Path::to_path_buf);
        // Only if the current file has no folder to start in: looking up the library
        // folder makes it.
        let has_folder = current.as_deref().and_then(Path::parent).is_some_and(Path::is_dir);
        let fallback = if has_folder { None } else { self.dialog_folder() };
        self.ask_file(
            Waiting::Open,
            files::open_request(current.as_deref(), fallback.as_deref()),
        );
    }

    /// Opens Open recent's submenu beside File, opening File first when it
    /// is closed, if the list has anything to show. Whether a file is
    /// missing is looked up here, not on every frame. From the keys the
    /// focus goes to its first item, as the WAI-ARIA menu pattern does
    /// (visual-system.md, Submenus); from the pointer it stays on Open
    /// recent, and a second click leaves the submenu open (rule 4).
    pub(crate) fn open_recent(&mut self, by_keys: bool) {
        if self.rig.recent.files().is_empty() {
            return;
        }
        let file = crate::toolbar::BarMenu::File;
        if self.overlays.bar_menu() != Some(file) {
            self.overlays
                .open(Overlay::Menu(crate::overlays::ContextMenu::Bar(file)));
        }
        let rows = crate::recent::rows(self.rig.recent.files(), self.rig.recent.home());
        self.overlays.open_submenu(rows, by_keys);
        if by_keys {
            self.menu_move_to_item(crate::menus::open_recent_id(), false);
            if let Some(submenu) = self.overlays.submenu_mut() {
                submenu.highlight = Some(0);
            }
            if let Some(first) = self.recent_model().and_then(|menu| menu.items.into_iter().next()) {
                self.effect(kudelma_ui::Effects::focus(first.id));
            }
        }
    }

    /// Notes File's highlight on its item `id`, and with `focus`, moves the
    /// focus there with a ring.
    fn menu_move_to_item(&mut self, id: UiId, focus: bool) {
        let at = self
            .parent_menu_model()
            .and_then(|menu| menu.items.iter().position(|item| item.id == id));
        if let Some(at) = at {
            self.overlays.set_menu_highlight(Some(at));
            if focus {
                self.effect(kudelma_ui::Effects::focus(id));
            }
        }
    }

    /// Handles a message for Open recent's submenu.
    pub(crate) fn recent_message(&mut self, message: crate::recent::Message) {
        use crate::recent::{Hover, Message as Recent};
        let file_button = crate::toolbar::toolbar_id().with(crate::toolbar::BarMenu::File.name());
        match message {
            Recent::Open { by_keys } => self.open_recent(by_keys),
            Recent::Pick(index) => {
                let rows = self.overlays.take_recent_rows();
                self.effect(kudelma_ui::Effects::focus_as_input(file_button));
                if let Some(path) = rows.and_then(|rows| rows.into_iter().nth(index)).map(|row| row.path) {
                    self.open_recent_path(&path);
                }
            }
            // The list only: the last folder stays, as it is a place, not
            // a file (files.md, Recent files).
            Recent::Clear => {
                self.overlays.close_tile_menu();
                self.effect(kudelma_ui::Effects::focus_as_input(file_button));
                if let Err(e) = self.rig.recent.clear() {
                    self.alerts.warn(format!("Could not clear the recent patches: {e}."));
                }
            }
            Recent::Back => {
                self.overlays.close_submenu();
                self.menu_move_to_item(crate::menus::open_recent_id(), true);
            }
            Recent::Close => self.overlays.close_submenu(),
            Recent::Hovered(hover) => self.overlays.set_hover(hover, self.clock.now()),
            Recent::OpenDue => {
                if self.overlays.hover().is_some_and(|(hover, _)| hover == Hover::Item)
                    && self.overlays.submenu().is_none()
                {
                    self.open_recent(false);
                }
            }
            Recent::CloseDue => {
                if self.overlays.hover().is_some_and(|(hover, _)| hover == Hover::Other)
                    && self.overlays.submenu().is_some_and(|submenu| !submenu.by_keys)
                {
                    self.overlays.close_submenu();
                }
            }
        }
    }

    /// Where the pointer is for the submenu's delays, as it comes onto
    /// (`on`) or leaves the item `id` of File or the submenu. `None` for
    /// any other element.
    pub(crate) fn submenu_hovered(&self, id: &UiId, on: bool) -> Option<Message> {
        use crate::recent::Hover;
        let file = crate::toolbar::menu::menu_id(crate::toolbar::BarMenu::File);
        let hover = if !on {
            Hover::Nowhere
        } else if *id == crate::menus::open_recent_id() {
            Hover::Item
        } else if id.is_under(&crate::menus::recent_id()) {
            Hover::Submenu
        } else if id.is_under(&file) {
            Hover::Other
        } else {
            return None;
        };
        (id.is_under(&file) || id.is_under(&crate::menus::recent_id()))
            .then_some(Message::Recent(crate::recent::Message::Hovered(hover)))
    }

    /// When the submenu's next delay ends, and what it sends: the pointer
    /// resting on Open recent opens it (rule 1), and the pointer on another
    /// item of File closes one the pointer opened (rules 2 and 6).
    pub(crate) fn submenu_deadline(&self) -> Option<kudelma_ui::Deadline<Message>> {
        use crate::recent::{Hover, Message as Recent};
        let (hover, since) = self.overlays.hover()?;
        let submenu = self.overlays.submenu();
        let (delay, message) = match hover {
            Hover::Item if submenu.is_none() && !self.rig.recent.files().is_empty() => {
                (crate::style::MENU_OPEN_DELAY, Recent::OpenDue)
            }
            Hover::Other if submenu.is_some_and(|submenu| !submenu.by_keys) => {
                (crate::style::MENU_CLOSE_DELAY, Recent::CloseDue)
            }
            _ => return None,
        };
        Some(kudelma_ui::Deadline {
            at: since + delay,
            message: Message::Recent(message),
        })
    }

    /// Opens the recent patch at `path`, or, when it has gone since the
    /// list opened, takes it off the list and says so.
    fn open_recent_path(&mut self, path: &Path) {
        if !path.is_file() {
            if let Err(e) = self.rig.recent.forget(path) {
                self.alerts.warn(format!("Could not keep the recent patches: {e}."));
                return;
            }
            let name = crate::recent::patch_name(path);
            self.alerts
                .warn(format!("\"{name}\" is no longer there, so it is off the list."));
            return;
        }
        self.open_path(path);
    }

    /// Adds a file to the drop being collected. A drop while a question is
    /// open is ignored, because the question must be answered first.
    pub(crate) fn file_dropped(&mut self, path: PathBuf) {
        if self.overlays.question.is_some() {
            self.alerts
                .warn("The dropped file was not opened: answer the question first.".to_string());
        } else {
            self.drops.push(path);
        }
    }

    /// The moment for collecting a drop is over: acts on what came.
    pub(crate) fn drops_done(&mut self) {
        let drops = std::mem::take(&mut self.drops);
        if drops.is_empty() {
            return;
        }
        if self.overlays.question.is_some() {
            self.alerts
                .warn("The dropped file was not opened: answer the question first.".to_string());
            return;
        }
        match crate::recent::dropped(&drops) {
            crate::recent::Dropped::Open { path, several } => {
                self.begin_open(Opens::Dropped { path, several }, true);
            }
            crate::recent::Dropped::NoPatch => {
                self.alerts
                    .warn("Only Kudelma patches (.ron) can be opened here.".to_string());
            }
        }
    }
}

impl App {
    /// The sub-patch tile whose inside the canvas shows. `None` at the top.
    pub(crate) fn shown_instance(&self) -> Option<kudelma_core::ModuleId> {
        let level = &self.session.level;
        (!level.is_root())
            .then(|| self.session.hierarchy.ids().get(level))
            .flatten()
    }

    /// Save to library: writes the sub-patch tile `instance` as a patch
    /// file in the library folder (`docs/design/sub-patches.md`, Library).
    /// A linked tile writes to the file it follows, with no dialog; a copy
    /// asks where, starting in the library folder under the sub-patch's
    /// name. Not an edit: the open patch, and every other tile in it, stays
    /// as it is (rule 3). Refused when the file would contain itself
    /// through a linked sub-patch inside. Returns true when the file was
    /// written, or is once its audio is.
    pub(crate) fn save_to_library(&mut self, instance: kudelma_core::ModuleId) -> bool {
        self.finish_edits();
        // A patch file has no place for a mode yet (sub-patches.md, How modes
        // meet the rest).
        if let Some(mode) = self
            .session
            .hierarchy
            .modes_of(instance)
            .map(|m| m.mode)
            .filter(|m| !m.is_single())
        {
            self.alerts.warn(kudelma_patch::modes::no_library(mode));
            return false;
        }
        let Some(file) =
            self.session
                .hierarchy
                .definition_file(self.session.controller.graph(), self.layout_fn(), instance)
        else {
            self.alerts.warn(SAVE_TO_LIBRARY_INSIDE.to_string());
            return false;
        };
        let name = file.metadata.name.clone();
        let folder = self
            .library_folder()
            .map(|root| crate::patch_file::FolderLibrary { root });
        let target = match self.session.hierarchy.library_of(instance).map(str::to_string) {
            Some(path) => {
                let Some(target) = folder.as_ref().and_then(|folder| folder.file(&path)) else {
                    self.alerts.warn(format!(
                        "Cannot save {} to the library: no library folder holds \"{}\".",
                        name::shown(&name),
                        visible(&path)
                    ));
                    return false;
                };
                Target::known(target)
            }
            None => {
                if !self.control.is_empty() {
                    self.alerts
                        .warn("Save to library opens a file dialog, which a script cannot answer.".to_string());
                    return false;
                }
                let taken = |path: &Path| self.saves.writes(path);
                let start = folder
                    .as_ref()
                    .map(|folder| files::free_path(&folder.root, &name, taken));
                // The answer comes on a later turn (`dialogs.rs`).
                let waiting = Waiting::SaveToLibrary {
                    file: Box::new(file),
                    name,
                    lost_audio: None,
                };
                self.ask_file(waiting, files::save_request(start.as_deref()));
                return false;
            }
        };
        self.library_target(file, name, None, target)
    }

    /// Where a sub-patch goes in the library, from its link or its dialog:
    /// writes it there, or asks first about a file the dialog did not ask
    /// about.
    pub(crate) fn library_target_chosen(
        &mut self,
        mut file: Patch,
        mut name: String,
        lost_audio: Option<String>,
        saving: files::Saving,
    ) -> bool {
        if let files::Saving::Chosen(path) | files::Saving::Confirm(path) = &saving {
            crate::library_group::name_by_file(&mut file, &mut name, path);
        }
        match saving {
            files::Saving::Cancelled => false,
            // The dialog did not ask about a file that is still to come.
            files::Saving::Chosen(path) if !path.exists() && self.saves.writes(&path) => {
                self.library_target_chosen(file, name, lost_audio, files::Saving::Confirm(path))
            }
            files::Saving::Chosen(path) => self.library_target(file, name, lost_audio, Target::chosen(path)),
            // A name typed without its extension that another file has:
            // ask, as Save As does.
            files::Saving::Confirm(path) => {
                if self.library_file_is_sound(&file, &path, &name) {
                    let target = Target::chosen(path);
                    self.overlays
                        .ask(Question::replace_library(target, file, name, lost_audio));
                }
                false
            }
        }
    }

    /// Saves a sub-patch to `target`, unless the file would contain itself.
    fn library_target(&mut self, file: Patch, name: String, lost_audio: Option<String>, target: Target) -> bool {
        self.library_written(file, name, lost_audio, target).is_fine()
    }

    /// [`App::library_target`], saying whether the file was written now or
    /// waits, for a command that answers when it ends.
    pub(crate) fn library_written(
        &mut self,
        file: Patch,
        name: String,
        lost_audio: Option<String>,
        target: Target,
    ) -> crate::saving::Written {
        if !self.library_file_is_sound(&file, &target.path, &name) {
            return crate::saving::Written::Not;
        }
        self.save_library_written(file, target, name, lost_audio)
    }

    /// Refuses, with the reason in the status bar, a library file that
    /// would contain itself: a linked sub-patch inside it follows the very
    /// file being written (sub-patches.md, Patch file). A saved group never
    /// replaces a file that is not one, since patches may link that file
    /// as a sub-patch (sub-patches.md, Saved groups).
    fn library_file_is_sound(&mut self, file: &Patch, target: &Path, name: &str) -> bool {
        if file.group
            && let Some(why) = self.not_a_group(target)
        {
            self.alerts.warn(visible(&why));
            return false;
        }
        let folder = self
            .rig
            .store
            .saved()
            .library_folder()
            .map(|root| crate::patch_file::FolderLibrary { root });
        let relative = folder.as_ref().and_then(|folder| folder.path_of(target));
        if let Some(relative) = &relative
            && let Some(nested) = file
                .subpatches
                .values()
                .find(|d| d.library.as_deref() == Some(relative.as_str()))
        {
            let error = kudelma_patch::PatchError::SubPatchLoop {
                path: vec![name.to_string(), nested.metadata.name.clone()],
            };
            let name = name::shown(name);
            self.alerts
                .warn(visible(&format!("Cannot save {name} to the library: {error}")));
            return false;
        }
        true
    }

    /// Says a patch opened: info, or a warning when it loaded differently
    /// from how it was saved.
    pub(crate) fn say_opened(&mut self, path: &std::path::Path) {
        let status = opened_status(path, self.session.document.load_notes());
        if self.session.document.load_notes().is_empty() {
            self.alerts.say(status);
        } else {
            self.alerts.warn(status);
        }
    }
}

/// The load notes as the status line shows them: each one's text, joined
/// by semicolons.
pub(crate) fn join_notes(notes: &[kudelma_patch::LoadWarning]) -> String {
    notes.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
}

/// `opened <path>`, followed by the load notes when there are any, so a note
/// about what loaded differently stays in view.
pub(crate) fn opened_status(path: &std::path::Path, notes: &[kudelma_patch::LoadWarning]) -> String {
    let path = visible(&path.display().to_string());
    if notes.is_empty() {
        format!("opened {path}")
    } else {
        format!("opened {path}: {}", join_notes(notes))
    }
}

#[cfg(test)]
mod tests;
