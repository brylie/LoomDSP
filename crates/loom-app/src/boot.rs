//! Building the app: from the command line at start, and a new engine
//! and loaded patch for each patch it opens (`docs/design/files.md`,
//! `docs/design/autosave.md`).

use crate::opening::{Read, Start};
use crate::session::{self, Started};
use crate::{
    App, Args, Loaded, Source, alerts, bench, devices, document, files, layout, matrix, pointer, recovery, registry,
    settings, stream,
};
use loom_core::{EngineConfig, EngineParts, create_engine};
use loom_host_desktop::AudioOutput;
use loom_host_desktop::audio_folder::{AudioStore, EncodedAudio};
use loom_host_desktop::opening::{Consent, Decision};
use loom_patch::{Hierarchy, Library, Metadata, ModulePath};
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

impl App {
    /// Starts the app on the real devices. Tests get the real audio but no
    /// MIDI inputs, so connected hardware cannot change their results. It does not
    /// start to measure a patch that does not open.
    pub(crate) fn start(args: Args) -> Result<Self, String> {
        #[cfg(test)]
        let host: Rc<dyn devices::Host> = Rc::new(devices::fake::NoMidi);
        #[cfg(not(test))]
        let host: Rc<dyn devices::Host> = Rc::new(devices::System);
        Self::start_with(args, host)
    }

    /// [`App::start`], for a run that starts.
    #[cfg(test)]
    pub(crate) fn new(args: Args) -> Self {
        Self::start(args).expect("it starts")
    }

    /// [`App::start_with`], for a run that starts.
    #[cfg(test)]
    pub(crate) fn boot_with(args: Args, host: Rc<dyn devices::Host>) -> Self {
        Self::start_with(args, host).expect("it starts")
    }

    /// Starts as [`App::new`] does, then answers the crash recovery
    /// question with `prompt`, through the same two turns the app takes
    /// (`dialogs.rs`).
    #[cfg(test)]
    pub(crate) fn boot(args: Args, prompt: &mut dyn recovery::Prompt) -> Self {
        let mut app = Self::new(args);
        app.answer_recovery_with(prompt);
        app
    }

    /// Starts the app: reads the preferences, opens this run's recovery
    /// folder, keeps a copy left by a crash to offer once the window is
    /// open, then opens the patch and the devices (`docs/design/autosave.md`,
    /// `docs/design/preferences.md`).
    pub(crate) fn start_with(args: Args, host: Rc<dyn devices::Host>) -> Result<Self, String> {
        let (store, mut notes) = settings::open_store(&args.devices);
        let (recent, recent_note) = crate::recent::RecentList::open(store.path());
        notes.extend(recent_note);
        let mut rig = settings::Rig::new(host, store, args.devices.clone(), args.output_safety.is_some());
        rig.recent = recent;
        let mut session_folder = None;
        let mut autosave_off = None;
        let mut offer = None;
        let encoded = EncodedAudio::default();
        if let Some(root) = args.recovery_root() {
            match root.and_then(|root| recovery::start(&root, &encoded)) {
                Ok(startup) => {
                    session_folder = Some(startup.session);
                    match startup.orphan {
                        Some(orphan) if files::dialogs_available() => offer = Some(orphan),
                        Some(orphan) => notes.push(format!(
                            "Unsaved changes from a crash were kept. Install zenity or kdialog to restore them, or open {}.",
                            orphan.patch_path().display()
                        )),
                        None => {}
                    }
                }
                Err(e) => autosave_off = Some(format!("Autosave is off: {e}.")),
            }
        }
        let (output, audio_notes) = settings::open_output(&rig, args.no_audio, args.fake_audio);
        notes.extend(audio_notes);
        if let (Some(path), Ok(output)) = (&args.record, &output) {
            match loom_host_desktop::Recorder::start(path, output.sample_rate()) {
                Ok(recorder) => rig.output.recorder = Some(recorder),
                Err(e) => {
                    let note = format!("Not recording: {e}.");
                    eprintln!("loom-app: {note}");
                    notes.push(note);
                }
            }
        }
        let sample_rate = output.as_ref().map(|o| o.sample_rate() as f32).unwrap_or(48_000.0);
        // While a copy waits to be offered, nothing opens: the answer
        // decides between it and the patch asked for (autosave.md, Crash
        // recovery).
        let source = if offer.is_some() { Source::Empty } else { args.source() };
        let mut status = String::new();
        let config = EngineConfig {
            output_safety: args.output_safety.unwrap_or(rig.store.saved().output_safety),
            ..EngineConfig::with_sample_rate(sample_rate)
        };
        let registry = registry(args.test_modules);
        let mut first_open = None;
        let mut first_asked = None;
        let start = match source.read(&rig.library(), args.test_modules) {
            Ok(Read::Ready(start)) => Ok(start),
            // Its first command must find the patch, or the question.
            Ok(Read::Patch(read)) if args.is_driven() && !args.is_measured() => {
                let (name, stamp) = (read.name(), read.stamp);
                match read.decide_soon(&registry, sample_rate) {
                    Ok(Decision::Open(opening)) => Ok(Start::Opening(opening, stamp)),
                    Ok(Decision::Ask(asked)) => {
                        crate::terminal::line(&asked.needs().not_open_yet(&name));
                        first_asked = args.patch.clone().map(|path| (path, asked, stamp));
                        Ok(Start::Empty)
                    }
                    Err(refused) => Err(refused.line(&name)),
                }
            }
            // Its first frame must find the patch.
            Ok(Read::Patch(read)) if args.is_measured() || !read.names_audio() => {
                let name = read.name();
                let start = read.open_soon(&registry, sample_rate, args.consent());
                start.map_err(|refused| refused.line(&name))
            }
            // It opens once its audio was looked at.
            Ok(Read::Patch(_)) => {
                first_open = args.patch.clone();
                Ok(Start::Empty)
            }
            Err(error) => Err(error),
        };
        let loaded = start.and_then(|start| Loaded::load(config, args.test_modules, start));
        let mut loaded = match loaded {
            Ok(loaded) => loaded,
            // An empty patch is not what is measured.
            Err(error) if args.is_measured() => return Err(error),
            Err(error) => {
                status = error;
                Loaded::load(config, args.test_modules, Start::Empty).expect("an empty patch always loads")
            }
        };
        loaded.log();
        loaded.audio_store = loaded.audio_store.with_encoded(encoded);
        let (mut app, buffer_note) = Self::assemble_with_startup_note(output, sample_rate, loaded, 1, &args, rig, true);
        let preserve_session_warning = buffer_note.is_some() && app.alerts.severity() != alerts::Severity::Normal;
        notes.extend(buffer_note);
        // Tests have no bundled folder unless they set one: the checkout's
        // examples must open as plain files there.
        #[cfg(test)]
        app.run_files.set_examples(files::fake::examples());
        #[cfg(not(test))]
        app.run_files.set_examples(files::bundled_examples());
        app.run_files.copy_if_example(&mut app.session.document);
        // The compile report gives way to anything that needs reading.
        let keep = !status.is_empty();
        if keep {
            app.alerts.error(alerts::Cause::File, status);
        }
        app.run_files.start_autosave(session_folder);
        if let Some(path) = &first_open {
            app.open_path(path);
        }
        if let Some((path, asked, stamp)) = first_asked {
            first_open = Some(path.clone());
            app.ask_at_start(path, asked, stamp);
        }
        app.recovery_offer = offer.map(|orphan| crate::dialogs::RecoveryOffer::new(orphan, &args));
        if !notes.is_empty() {
            let notes = notes.join(" ");
            // They are said again beside the patch that opens later.
            app.start_notes = first_open.map(|path| (path, notes.clone()));
            if keep || preserve_session_warning {
                app.alerts.append_warning(&format!(" {notes}"));
            } else {
                app.alerts.warn(notes);
            }
        }
        // It stays for the whole run, beside whatever the line says.
        if let Some(off) = autosave_off {
            app.alerts.keep_warning(alerts::Cause::Autosave, off);
        }
        // A measured run opens at the default zoom, or the one asked for,
        // so it measures what a player sees there (module-faces.md, rule 5).
        // With --module it looks at that module: the middle of the patch is
        // empty.
        if args.bench.measure {
            let asked = args.view.center.as_ref().and_then(|centre| {
                crate::screenshot::world_point(
                    &app.session.controller,
                    &app.session.hierarchy,
                    &app.session.scene,
                    centre,
                )
                .map_err(|e| eprintln!("loom-app: --center: {e}"))
                .ok()
            });
            let module = args.module_view.module.as_ref();
            let centre = asked.or_else(|| crate::module_view::centre(module.map(|_| &app.session.scene)?));
            app.opening = Some(loom_canvas::Opening::At {
                zoom: args.view.zoom,
                centre,
            });
        }
        app.play_module_view(&args);
        Ok(app)
    }

    /// Sets up a patch restored from a recovery copy (autosave.md, After a
    /// restore): marked unsaved, with its file only if that is unchanged.
    /// `before` knows the audio files of that file as the player pressed Restore.
    pub(crate) fn restored(
        &mut self,
        state: recovery::FileState,
        orphan: recovery::Orphan,
        asked_for: &Source<'_>,
        before: Option<Box<AudioStore>>,
    ) {
        // A save to the same file may delete what it no longer uses there, when
        // the copy has all of its audio. What it lacks may be in that file's folder only.
        let mut to_check = None;
        if let recovery::FileState::Unchanged(_) = &state
            && let Some(files) = orphan.files_to_check()
            && let Some(before) = before
        {
            self.session.audio.store.opened_unchecked(*before);
            to_check = Some(files);
        }
        self.session.document.restore(state);
        // Nothing on disk holds this patch.
        self.session.edits.history.clear();
        let when = recovery::local_time(orphan.written());
        self.alerts.say(match asked_for {
            Source::File(path) => format!(
                "Restored unsaved changes from {when}. {} was not opened.",
                loom_patch::data::name::quoted(&files::display_name(Some(path)))
            ),
            _ => format!("Restored unsaved changes from {when}."),
        });
        let notes = self.session.document.load_notes();
        if !notes.is_empty() {
            let details = format!(" {}", crate::file_commands::join_notes(notes));
            if notes
                .iter()
                .any(|note| note.level() == loom_patch::LoadLevel::Warning || crate::clipboard::is_panel_note(note))
            {
                self.alerts.append_warning(&details);
            } else {
                self.alerts.append(&details);
            }
        }
        self.run_files.adopt(orphan);
        if let Some(files) = to_check {
            self.check_restored(files);
        }
        // This session's own copy, at once: the orphan goes when it is on disk.
        self.autosave(Instant::now());
    }

    /// Builds the app around a loaded patch. A rig that has MIDI inputs open
    /// already keeps them, pointed at the new engine. Otherwise its inputs are
    /// opened, unless `connect_midi` is false.
    pub(crate) fn assemble(
        output: Result<AudioOutput, String>,
        sample_rate: f32,
        loaded: Loaded,
        generation: u64,
        args: &Args,
        rig: settings::Rig,
        connect_midi: bool,
    ) -> Self {
        let (mut app, buffer_note) =
            Self::assemble_with_startup_note(output, sample_rate, loaded, generation, args, rig, connect_midi);
        if let Some(note) = buffer_note {
            app.alerts.warn(note);
        }
        app
    }

    /// Returns the late device warning to the caller that presents the startup notes.
    fn assemble_with_startup_note(
        output: Result<AudioOutput, String>,
        sample_rate: f32,
        loaded: Loaded,
        generation: u64,
        args: &Args,
        mut rig: settings::Rig,
        connect_midi: bool,
    ) -> (Self, Option<String>) {
        let status = loaded.status();
        let Started {
            session,
            start_error: _,
            buffer_note,
            first_midi,
            recording_stopped,
            fresh,
            repaired,
        } = session::PatchSession::start(
            loaded,
            session::SessionOutput::Boot(output),
            sample_rate,
            generation,
            stream::Playback::from_flags(args.no_audio, args.fake_audio),
            args.output_safety.unwrap_or(rig.store.saved().output_safety),
            &mut rig,
        );
        let mut app = Self {
            session,
            run_files: document::RunFiles::default(),
            copied: crate::clipboard::Copied::default(),
            checks: crate::whole_audio::Checks::default(),
            start_notes: None,
            saves: crate::saving::Saves::default(),
            right_tab: matrix::Tab::default(),
            focus: None,
            updates: 0,
            unfocused: 0,
            pressed_outside: crate::canvas::PressedOutside::default(),
            pane_open: false,
            focus_by_key: false,
            focus_left_by_key: false,
            canvas_keys: crate::canvas::CanvasKeys::default(),
            #[cfg(any(test, feature = "test-ui"))]
            message_log: None,
            #[cfg(test)]
            no_watcher_threads: false,
            #[cfg(any(test, feature = "test-ui"))]
            test_panels: None,
            generation,
            test_modules: args.test_modules,
            quit: false,
            rig,
            alerts: alerts::Alerts::with_notes(status),
            // The app's tests load the test modules but never list them.
            modules: if args.test_modules {
                registry(true).browsable().collect()
            } else {
                loom_modules::registry().browsable().collect()
            },
            library: Vec::new(),
            overlays: Default::default(),
            drops: Vec::new(),
            patches_open: 0,
            browser_key: 0,
            frame_key: 0,
            meter: bench::FrameMeter::default(),
            reporter: args.bench.reporter(),
            control: args.control.listeners(),
            control_pending: Vec::new(),
            pointer: pointer::Pointer::new(!args.control.listeners().is_empty()),
            measuring: args.bench.redraws(),
            animating: args.bench.bench,
            dev_tools: args.dev || args.bench.reporter().is_some(),
            still: None,
            opening: None,
            motion_seen: None,
            pending_shortcut: None,
            a11y: crate::a11y::Access::default(),
            effects: loom_ui::Effects::none(),
            posted: Vec::new(),
            clock: crate::clock::Clock::default(),
            window_now: crate::window_now::WindowNow::default(),
            control_replies: crate::control::Replies::new(),
            watching: false,
            timers: crate::timers::Timers::default(),
            control_frame_asked: false,
            window_scale: 1.0,
            toolbar_width: None,
            watchers: crate::watching::AppWatchers::default(),
            waiting: None,
            recovery_offer: None,
        };
        app.settle_session(first_midi, connect_midi, recording_stopped, fresh, repaired);
        app.opening = args.module_view.opening(&app.session.scene);
        (app, buffer_note)
    }

    /// What a new session still needs from the app around it, once it is in
    /// place: the engine idle if its stream failed, audio input, MIDI inputs,
    /// the new patch's defaults, and its saved state.
    pub(crate) fn settle_session(
        &mut self,
        first_midi: bool,
        connect_midi: bool,
        recording_stopped: Option<String>,
        fresh: bool,
        repaired: bool,
    ) {
        if let Some(stopped) = recording_stopped {
            self.alerts.error(alerts::Cause::Other, stopped);
        }
        // A stream that failed to start took the engine with it.
        self.keep_engine_idle();
        self.sync_audio_input();
        self.refresh_library_items();
        self.send_panic_trigger();
        // The Panel pane stays as it is, on the new patch's panel.
        self.session.seen.pane = self.pane_open.then(crate::seen::Seen::default);
        self.refresh_pane();
        if let Some(error) = self.connect_midi(first_midi, connect_midi) {
            self.alerts.warn(error);
        }
        // A new patch credits the user and takes their default licence
        // (patch-metadata.md, Defaults).
        if fresh {
            let saved = self.rig.store.saved();
            let (author, licence) = (saved.author.clone(), saved.licence.clone());
            self.session.document.start_new(&author, licence.as_deref());
        }
        self.session.patch_info = crate::patch_info::State::new(self.session.document.info());
        // A patch just loaded is the one on disk, unless a saved panel was
        // put right: the file gets that only when the player saves
        // (panels.md, Saved format).
        self.session.edits.history.mark_saved();
        if repaired {
            self.session.edits.history.mark_changed();
        }
        let patch = self.current_patch();
        self.session.document.mark_loaded(patch);
        if self.alerts.status().is_empty() {
            self.report();
        }
    }
}

impl Loaded {
    /// Writes what loaded differently to the terminal, once the patch is taken.
    pub(crate) fn log(&self) {
        for note in &self.notes {
            crate::terminal::line(note);
        }
    }

    /// What the status line says about this load, if anything.
    pub(crate) fn status(&self) -> String {
        crate::file_commands::join_notes(&self.notes)
    }

    /// [`Loaded::load`] of `source`, whose audio is looked at and checked here and
    /// now: for a run with no window, with nobody to ask.
    pub(crate) fn read_now(
        config: EngineConfig,
        test_modules: bool,
        source: Source,
        library: &dyn Library,
        consent: Consent,
    ) -> Result<Self, String> {
        let read = match source.read(library, test_modules)? {
            Read::Ready(start) => return Self::load(config, test_modules, start),
            Read::Patch(read) => read,
        };
        let registry = registry(test_modules);
        let name = read.name();
        let start = read.open_now(&registry, config.sample_rate, consent);
        let start = start.map_err(|refused| refused.line(&name))?;
        Self::load(config, test_modules, start)
    }

    /// [`Loaded::read_now`], for tests.
    #[cfg(test)]
    pub(crate) fn read(
        config: EngineConfig,
        test_modules: bool,
        source: Source,
        library: &dyn Library,
    ) -> Result<Self, String> {
        Self::read_now(config, test_modules, source, library, Consent::Refuse)
    }

    /// Builds an engine and loads a patch into it. On failure nothing else
    /// is touched, so a failed open leaves the running patch alone. Linked
    /// sub-patches opened from a file follow the library. Recovery plays
    /// the embedded copy so the saved sound and wiring survive.
    pub(crate) fn load(config: EngineConfig, test_modules: bool, start: Start) -> Result<Self, String> {
        let fresh = matches!(start, Start::Empty);
        let generated = match start {
            Start::Generated(generate) => Some(generate),
            _ => None,
        };
        let registry = registry(test_modules);
        let mut audio_store = AudioStore::default();
        let (prepared, file, stamp) = match start {
            Start::Opening(opening, stamp) => {
                let file = opening.file().map(Path::to_path_buf);
                let (prepared, store) = opening
                    .prepare(Arc::clone(&registry), config)
                    .map_err(|e| e.to_string())?;
                audio_store = store;
                (Some(prepared), file, stamp)
            }
            Start::Empty | Start::Generated(_) => (None, None, None),
        };
        let mut positions = BTreeMap::new();
        let mut sizes = BTreeMap::new();
        let mut original_unknown_positions = BTreeMap::new();
        let (parts, mut hierarchy, info, notes) = if let Some(mut prepared) = prepared {
            let size = crate::patch_file::check_size(&prepared.patch);
            if matches!(size, Err(crate::patch_file::PatchFileError::TooLargeToSave)) {
                prepared.notes.push(loom_patch::LoadWarning::TooLargeToSave);
            }
            for (id, layout) in prepared.hierarchy.layouts(&prepared.patch) {
                if prepared
                    .parts
                    .controller
                    .graph()
                    .node(id)
                    .is_some_and(|node| node.unknown.is_some())
                {
                    original_unknown_positions.insert(id.0, layout.position);
                }
                if let Some((x, y)) = layout.position {
                    positions.insert(id.0, (x, y));
                }
                if let Some(size) = layout.size {
                    sizes.insert(id.0, size);
                }
            }
            (
                prepared.parts,
                prepared.hierarchy,
                prepared.patch.metadata,
                prepared.notes,
            )
        } else {
            let mut parts = create_engine(registry, config);
            let name = if let Some(generate) = generated {
                layout::generate(&mut parts.controller, generate).map_err(|e| format!("generate failed: {e}"))?;
                layout::generated_layout(&parts.controller, &mut positions);
                format!("Generated ({} modules)", generate.modules)
            } else {
                "Untitled".to_owned()
            };
            (
                parts,
                Hierarchy::flat(),
                Metadata {
                    name,
                    ..Metadata::default()
                },
                Vec::new(),
            )
        };
        let EngineParts {
            mut controller,
            engine,
            midi,
            telemetry,
        } = parts;
        // Every patch has one Transport (clock.md). A loaded file gets one
        // during preparation. A new or generated patch gets it here.
        hierarchy.adopt(controller.graph());
        if controller.transport_module().is_none()
            && let Some(descriptor) = controller.registry().transport()
        {
            let (_, id) = hierarchy.new_module(&ModulePath::root()).map_err(|e| e.to_string())?;
            controller
                .add_module_with_id(id, descriptor.id)
                .map_err(|e| e.to_string())?;
            controller.commit().map_err(|e| e.to_string())?;
        }
        layout::auto_layout_levels(&controller, &hierarchy, &sizes, &mut positions);
        let unknown_positions = original_unknown_positions
            .into_iter()
            .filter_map(|(id, original)| positions.get(&id).copied().map(|initial| (id, (original, initial))))
            .collect();
        Ok(Self {
            controller,
            hierarchy,
            engine,
            midi,
            telemetry,
            positions,
            unknown_positions,
            sizes,
            info,
            fresh,
            file,
            stamp,
            notes,
            audio_store,
        })
    }
}
