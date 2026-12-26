//! The patch that is open, and everything that lives and dies with it.
//!
//! New and Open replace the [`PatchSession`] whole and leave the rest of `App`
//! alone. So a field that belongs to one patch goes here, and a field that
//! outlives it stays on `App`, and neither needs copying by hand.
//!
//! This is a holder, not a part with rules of its own: its fields are visible
//! to the crate, so `App`'s methods can borrow two of them at once. The rules
//! are in the parts it holds, such as `Learn`, `Gestures`, and `Stream`
//! (ADR-0034).

use crate::live::Live;
use crate::{
    Loaded, clip, controls, document, edits, gestures, learn, lights, matrix, monitor, patch_info, run_is_driven,
    scene, settings, stream,
};
use kudelma_canvas::{Camera, PanelValues, Scene};
use kudelma_core::{Controller, ModuleId, OutputRef, OutputSafety, ProbeId};
use kudelma_host_desktop::{AudioOutput, CallbackStats, SharedMidi};
use kudelma_patch::{Hierarchy, Metadata, ModulePath};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Each placeholder's position in its file, if it had one, and the position it
/// was first shown at. While it stays there, saving writes the original.
pub(crate) type UnknownPositions = BTreeMap<u32, (Option<(f32, f32)>, (f32, f32))>;

/// A commit waiting for the audio callback to make command space.
#[derive(Clone, Copy)]
pub(crate) struct CommitRetry {
    /// The drain count before the failed send.
    pub(crate) before: u64,
    /// Whether this commit also needs to settle a player edit's undo state.
    pub(crate) edit: bool,
}

/// The open patch: its graph and layout, its edits, what the canvas shows of
/// it, and the engine that plays it.
pub(crate) struct PatchSession {
    /// Which patch this is: a number no other session of this run has. New,
    /// Open, and a restore make a new session, and with it a new number; a
    /// new engine for the same patch (a device change) keeps it. What waits
    /// on a dialog keeps it, so its answer goes to the patch it was asked
    /// about (`dialogs::Pending`).
    pub(crate) id: u64,
    pub(crate) controller: Controller,
    /// The sub-patch hierarchy beside the flat graph (ADR-0039): where
    /// each module sits, the definitions, the instance and port tiles, and
    /// the cables through ports. Every tile id comes from its table.
    pub(crate) hierarchy: Hierarchy,
    /// The level the canvas shows: the top, or the inside of a sub-patch.
    pub(crate) level: ModulePath,
    /// Each level's camera, kept for the session (sub-patches.md, Make,
    /// open, and dissolve). A level not here is framed when first shown.
    pub(crate) cameras: BTreeMap<ModulePath, Camera>,
    /// Changes when the shown level does, so the canvas adopts that
    /// level's camera.
    pub(crate) level_key: u64,
    /// A full command queue left graph work for a later commit.
    pub(crate) retry_commit: Option<CommitRetry>,
    /// A step grid's edit in progress: its newest pattern, while the engine
    /// does not have it, and the slot as the press found it.
    pub(crate) grid: crate::grid_edits::GridSend,
    /// The copy or cut waiting for the clipboard's answer
    /// (`clipboard_write.rs`). It goes with the session, so an answer that
    /// comes after New or Open finds nothing to act on.
    pub(crate) clipboard_write: Option<crate::clipboard_write::PendingWrite>,
    /// How many clipboard writes this session asked for: the latest one's
    /// number.
    pub(crate) clipboard_writes: u64,
    pub(crate) positions: BTreeMap<u32, (f32, f32)>,
    /// Original placeholder positions and their initial displayed positions.
    pub(crate) unknown_positions: UnknownPositions,
    /// Saved tile dimensions in grid units, keyed by module ID.
    pub(crate) sizes: BTreeMap<u32, (u8, u8)>,
    pub(crate) selection: BTreeSet<u32>,
    /// The patch's file, title, and saved state.
    pub(crate) document: document::Document,
    /// Patch info's fields being typed in (`docs/design/patch-metadata.md`).
    pub(crate) patch_info: patch_info::State,
    /// Undo and redo (`docs/design/undo.md`): the history, and the edit
    /// or gesture being recorded.
    pub(crate) edits: edits::Edits,
    /// The name for the step the edit in progress makes, when a command
    /// names it (cut, paste, duplicate) rather than what changed.
    pub(crate) step_name: Option<String>,
    /// What each linked sub-patch would save as, taken when the edit in
    /// progress began, by definition key: an edit that changes one unlinks
    /// it when the step is recorded (sub-patches.md, Copies and editing).
    /// `None` outside an edit, and empty while nothing is linked.
    pub(crate) linked_before: Option<BTreeMap<String, String>>,
    /// The tile sizes the edit in progress began with, and the last tile
    /// that grew in one and made room (`growth.rs`).
    pub(crate) growth: crate::growth::Growth,
    /// Modulation gestures in progress: the Add modulation list, an output
    /// dragged onto the inspector, an arc drag, a placeholder label.
    pub(crate) gestures: gestures::Gestures,
    /// Text typed in an inspector value field, not committed yet.
    pub(crate) value_draft: Option<controls::ValueDraft>,
    /// MIDI learn mode, the armed parameter, and what the canvas shows.
    pub(crate) learn: learn::Learn,
    /// The matrix's filters, selection, and pending edit, for this patch.
    pub(crate) matrix: matrix::State,
    /// True when the last commit had a cable on the Transport's `run`
    /// input. When the cable goes, the Run toggle takes the state the input
    /// left (clock.md, Starting and stopping).
    pub(crate) run_driven: bool,
    /// The patch shows one module on purpose: the module view's
    /// (`--module`) or a module sheet's. Its canvas never says how to add a
    /// module (`App::level_is_new`). A new patch is a new session, so it
    /// starts false.
    pub(crate) one_module: bool,
    pub(crate) scene: Scene,
    /// Icons view's map of the level on screen, while one is wanted
    /// (zoom-to-icons.md).
    pub(crate) icons: crate::canvas::icons::Icons,
    /// The Panel pane's panel, and what is held in it.
    pub(crate) pane: crate::pane::Pane,
    /// The larger view of a curve or a step grid, and its scene
    /// (panel-widgets.md, Larger view).
    pub(crate) larger: crate::larger::Larger,
    /// The buttons held down now.
    pub(crate) holds: Vec<crate::holds::Hold>,
    pub(crate) patch_map: crate::patch_map::PatchMap,
    /// The outline and cable-follow state for the open patch.
    pub(crate) outline: crate::outline::State,
    /// The mode values the scene was built with (ADR-0030). A change
    /// rebuilds the scene, so hidden controls follow the mode.
    pub(crate) mode_key: Vec<(u32, usize, i64)>,
    /// Live values of panel controls and lights, apart from the scene so a
    /// knob turn does not rebuild tiles or cables.
    pub(crate) values: PanelValues,
    /// The cells of every step grid, apart from the scene and the values,
    /// so a grid's picture builds again only when its data changes.
    pub(crate) data_widgets: crate::data_widgets::DataWidgets,
    /// Each step grid's current cell, as the canvas reports it: view
    /// state, gone with the patch (panel-widgets.md, Step grid, The
    /// current cell).
    pub(crate) grid_cells: crate::grid_current::GridCells,
    /// Chord's chord lists as the app last published them: view state,
    /// gone with the patch (p2-modules.md, The chord picker).
    pub(crate) chord_lists: crate::chord_lists::ChordLists,
    /// Last brightness of each light, by module and widget.
    pub(crate) lights: BTreeMap<lights::Light, f32>,
    /// While motion is reduced, each face's range over the last second, by
    /// module, widget, and handle parameter (module-faces.md, The band).
    pub(crate) face_ranges: crate::scene::FaceRanges,
    /// What each face of voice cells shows, by module, as the light thread
    /// last woke it (module-faces.md, The voice cells).
    pub(crate) voice_cells: BTreeMap<u32, crate::faces::voice_cells::Shown>,
    /// What each face of part cells shows, by module (module-faces.md, The
    /// part cells).
    pub(crate) part_cells: BTreeMap<u32, crate::faces::parts::Shown>,
    /// While motion is reduced, the last second of the faces whose band
    /// follows a modulated parameter, which no light reading brings: EQ's
    /// and Crossover's. A face that reads a display value keeps its ring on
    /// the light thread (`lights.rs`).
    pub(crate) band_rings: std::collections::HashMap<(u32, usize, usize), crate::faces::BandRing>,
    /// When each response curve's live curve was last apart from the solid
    /// one (module-faces.md, The live curve).
    pub(crate) held_curves: crate::faces::HeldCurves,
    /// The live positions taken at the last 250 ms boundary, while motion is
    /// reduced (module-faces.md, Reduced motion). Empty in full motion.
    pub(crate) held_positions: scene::HeldPositions,
    /// The cycle each capturing waveform face last received, as it draws
    /// it, by (module, widget) (`wave_capture.rs`).
    pub(crate) wave_captures: BTreeMap<(u32, usize), Vec<[f32; 2]>>,
    /// Latest level of each meter probe.
    pub(crate) meter_levels: std::collections::HashMap<ProbeId, crate::live::Level>,
    /// Each meter's clip light and peak hold. By widget, not by probe, because
    /// a probe goes away with the meter on screen (`clip.rs`).
    pub(crate) clip_holds: clip::ClipHolds,
    /// Each Divide's counts as read at its last reset, with the engine
    /// generation they were read from: its face shows each count less
    /// these. A reset sends nothing to the engine, and one kept from
    /// another engine is dropped (module-faces.md, How the counts are
    /// kept).
    pub(crate) count_resets: BTreeMap<u32, crate::faces::CountReset>,
    /// The probed outputs' last samples the number lines show while
    /// motion is reduced, taken at 250 ms boundaries, so their dots step
    /// (module-faces.md, the number line's reduced-motion form).
    pub(crate) line_lasts: BTreeMap<kudelma_core::OutputRef, f32>,
    /// The 250 ms boundaries those steps fall on.
    pub(crate) line_step: crate::motion::Gate,
    /// While motion is reduced, what each note picture shows of its module,
    /// with the reading of its light that it was read at, by (module,
    /// widget).
    pub(crate) note_steps: BTreeMap<(u32, usize), (Option<f32>, crate::faces::notes::Playing)>,
    /// The 250 ms boundaries the time traces' live words are said on.
    pub(crate) trace_words: crate::motion::Gate,
    /// The 250 ms boundaries the state space faces' live words are said on.
    pub(crate) path_words: crate::motion::Gate,
    /// The tempo the taps faces draw at, which a live change moves at most
    /// every 100 ms (module-faces.md, The taps face, Drawing).
    pub(crate) face_tempo: crate::faces::FaceTempo,
    /// The phase rings' steps while motion is reduced: once per beat on a
    /// ring the transport drives, every 250 ms otherwise (module-faces.md,
    /// Reduced motion).
    pub(crate) ring_steps: crate::faces::phase_ring::RingSteps,
    /// When each phase of a ring of runners last started a cycle.
    pub(crate) runner_fires: crate::faces::phase_ring::RunnerFires,
    /// What each slice face shows, held between its steps (module-faces.md,
    /// The slice form).
    pub(crate) slice_steps: crate::faces::slice::SliceSteps,
    /// What each stems face shows, held between its steps (module-faces.md,
    /// The response curve's stems form).
    pub(crate) stems_steps: crate::faces::stems::StemsSteps,
    /// The traces of the scopes on screen (`docs/design/panels.md`, Drawing
    /// the scope trace).
    pub(crate) traces: kudelma_canvas::ScopeTraces,
    /// The newest pictures of the moving faces, Spectrum's, apart from
    /// `traces`: the canvas takes from here only on the frame budget's
    /// tick, so a new picture rebuilds nothing until then (module-faces.md,
    /// rule 5). Empty while motion is reduced, when faces show snapshots
    /// through `traces`.
    pub(crate) face_traces: kudelma_canvas::ScopeTraces,
    /// Outputs carrying a signal (`docs/design/panels.md`, Signal activity
    /// on ports).
    pub(crate) carrying: BTreeSet<OutputRef>,
    /// What is on screen, as each view of the patch reports it.
    pub(crate) seen: crate::seen::SeenBy,
    /// The trigger lights on screen at the last look
    /// (`App::darken_new_triggers`).
    pub(crate) shown_triggers: BTreeSet<crate::lights::Light>,
    /// Audio in data slots: what loads, and which files hold it.
    pub(crate) audio: crate::audio_data::Audio,
    /// The engine that plays this patch, and what reads from it.
    pub(crate) engine: EngineLink,
}

/// What is tied to one engine. A new patch gets a new engine, so these go with
/// it.
pub(crate) struct EngineLink {
    /// The output stream or idle engine, its counters, and how this run
    /// plays.
    pub(crate) stream: stream::Stream,
    /// Meter and scope data from the engine, drained on the telemetry
    /// thread so the queues never fill.
    pub(crate) monitor: monitor::Monitor,
    pub(crate) live: Live,
    /// Note input shared by every MIDI port and the "Hold note" button.
    pub(crate) midi: Option<SharedMidi>,
    pub(crate) holding: bool,
    /// The stream and its callback count at the last control `snapshot`,
    /// for its `advanced` field.
    pub(crate) control_seen: Option<(Arc<CallbackStats>, u64)>,
    /// The watcher threads that read this engine (`watching.rs`). Dropped
    /// with the engine, which stops them.
    pub(crate) watchers: crate::watching::EngineWatchers,
}

/// Opening the initial device allows one fallback to its default buffer.
pub(crate) enum SessionOutput {
    Boot(Result<AudioOutput, String>),
    Replace(Result<AudioOutput, String>),
}

/// A session just built, and what `App::settle_session` needs to finish it.
pub(crate) struct Started {
    pub(crate) session: PatchSession,
    /// A selected audio device opened but refused the stream. At boot the
    /// engine can stay idle. Open uses the reason to restore the previous patch.
    pub(crate) start_error: Option<String>,
    /// The device refused the requested buffer at boot and started on its default.
    pub(crate) buffer_note: Option<String>,
    /// The rig had no MIDI inputs open yet.
    pub(crate) first_midi: bool,
    /// Why the recording ended, if the new stream refused it.
    pub(crate) recording_stopped: Option<String>,
    /// A new, empty patch, which takes the user's defaults.
    pub(crate) fresh: bool,
    /// A saved panel was put right, so the patch is not what the file holds.
    pub(crate) repaired: bool,
}

/// The next session's number.
static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// What a session shows when it starts: the root level's scene, its map,
/// and the panel values, each read from the loaded patch.
struct FirstViews {
    scene: Scene,
    patch_map: crate::patch_map::PatchMap,
    mode_key: Vec<(u32, usize, i64)>,
    values: PanelValues,
    data_widgets: crate::data_widgets::DataWidgets,
}

impl FirstViews {
    /// Builds the root level's views from the loaded patch.
    fn new(
        controller: &Controller,
        hierarchy: &Hierarchy,
        positions: &BTreeMap<u32, (f32, f32)>,
        sizes: &BTreeMap<u32, (u8, u8)>,
    ) -> Self {
        let scene = scene::build(controller, hierarchy, &ModulePath::root(), positions, sizes);
        let patch_map = crate::patch_map::PatchMap::new(controller, hierarchy, &ModulePath::root(), &scene);
        let mode_key = scene::mode_key(controller);
        let mut values = PanelValues::new();
        scene::update_panel_values(&mut values, controller, hierarchy, &BTreeMap::new());
        let data_widgets = crate::data_widgets::DataWidgets::new(controller, hierarchy);
        data_widgets.fill_pickers(&mut values, controller, hierarchy);
        Self {
            scene,
            patch_map,
            mode_key,
            values,
            data_widgets,
        }
    }
}

impl PatchSession {
    /// Attaches audio and MIDI to a loaded patch. The only way to build a
    /// session: each field is named here, so a new one must say how it starts.
    pub(crate) fn start(
        loaded: Loaded,
        output: SessionOutput,
        sample_rate: f32,
        generation: u64,
        playback: stream::Playback,
        output_safety: OutputSafety,
        rig: &mut settings::Rig,
    ) -> Started {
        let Loaded {
            controller,
            hierarchy,
            engine,
            midi: sender,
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
        } = loaded;
        let repaired = notes.iter().any(kudelma_patch::LoadWarning::is_repair);
        let mut recording_stopped = None;
        let mut start_error = None;

        // Every MIDI input plays the patch, and the "Hold note" button works
        // alongside them, so a keyboard is never hidden behind another port.
        // The inputs are opened once the app is built, on its controller.
        let first_midi = rig.midi.attach(sender);
        let midi = rig.midi.input.clone().expect("Rig::attach always sets midi_in");

        let (output, boot) = match output {
            SessionOutput::Boot(output) => (output, true),
            SessionOutput::Replace(output) => (output, false),
        };
        let mut buffer_note = None;
        let (audio, midi, audio_name, idle_engine) = match output {
            Ok(output) => {
                let label = format!("{} at {} Hz", output.name(), output.sample_rate());
                match rig.start_patch_output(output, engine, playback, boot) {
                    Ok(started) => {
                        recording_stopped = started.recording_stopped;
                        buffer_note = started.buffer_note;
                        (Some(started.audio), Some(midi), label, None)
                    }
                    Err(failed) => {
                        let (engine, reason) = *failed;
                        let label = format!("no audio ({reason})");
                        start_error = Some(reason);
                        (None, None, label, Some(engine))
                    }
                }
            }
            Err(e) => (None, None, format!("no audio ({e})"), Some(engine)),
        };

        let views = FirstViews::new(&controller, &hierarchy, &positions, &sizes);
        // The loaded patch may already have a cable on run, before any
        // commit of the app's own (#413 review).
        let run_driven = run_is_driven(&controller);
        let session = Self {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            controller,
            hierarchy,
            level: ModulePath::root(),
            cameras: BTreeMap::new(),
            level_key: 0,
            icons: crate::canvas::icons::Icons::default(),
            retry_commit: None,
            grid: crate::grid_edits::GridSend::default(),
            clipboard_write: None,
            clipboard_writes: 0,
            positions,
            unknown_positions,
            sizes,
            selection: BTreeSet::new(),
            document: document::Document::new(info, file, stamp, notes),
            patch_info: patch_info::State::new(&Metadata::default()),
            edits: edits::Edits::default(),
            step_name: None,
            linked_before: None,
            growth: crate::growth::Growth::default(),
            gestures: gestures::Gestures::default(),
            value_draft: None,
            learn: learn::Learn::default(),
            matrix: matrix::State::default(),
            run_driven,
            one_module: false,
            scene: views.scene,
            pane: crate::pane::Pane::default(),
            larger: crate::larger::Larger::default(),
            holds: Vec::new(),
            patch_map: views.patch_map,
            outline: crate::outline::State::default(),
            mode_key: views.mode_key,
            values: views.values,
            data_widgets: views.data_widgets,
            grid_cells: crate::grid_current::GridCells::default(),
            chord_lists: crate::chord_lists::ChordLists::default(),
            lights: BTreeMap::new(),
            face_ranges: BTreeMap::new(),
            voice_cells: BTreeMap::new(),
            part_cells: BTreeMap::new(),
            band_rings: std::collections::HashMap::new(),
            held_curves: Default::default(),
            held_positions: scene::HeldPositions::default(),
            wave_captures: BTreeMap::new(),
            meter_levels: std::collections::HashMap::new(),
            clip_holds: clip::ClipHolds::default(),
            count_resets: BTreeMap::new(),
            line_lasts: BTreeMap::new(),
            line_step: crate::motion::Gate::default(),
            note_steps: BTreeMap::new(),
            trace_words: crate::motion::Gate::default(),
            path_words: crate::motion::Gate::default(),
            face_tempo: crate::faces::FaceTempo::default(),
            slice_steps: Default::default(),
            stems_steps: Default::default(),
            ring_steps: crate::faces::phase_ring::RingSteps::default(),
            runner_fires: crate::faces::phase_ring::RunnerFires::default(),
            traces: kudelma_canvas::ScopeTraces::new(),
            face_traces: kudelma_canvas::ScopeTraces::new(),
            carrying: BTreeSet::new(),
            seen: crate::seen::SeenBy::default(),
            shown_triggers: BTreeSet::new(),
            audio: crate::audio_data::Audio::new(audio_store),
            engine: EngineLink {
                stream: stream::Stream::new(audio, idle_engine, audio_name, sample_rate, playback, output_safety),
                monitor: monitor::Monitor::new(telemetry, sample_rate, generation),
                live: Live::with_activity(rig.store.saved().show_activity),
                midi,
                holding: false,
                control_seen: None,
                watchers: crate::watching::EngineWatchers::default(),
            },
        };
        Started {
            session,
            start_error,
            buffer_note,
            first_midi,
            recording_stopped,
            fresh,
            repaired,
        }
    }
}

impl PatchSession {
    /// The current cell of the step grid `widget` on `tile`: the cell the
    /// keys were on last, or a press was on, with the generation of its
    /// last move. `None` for a grid no cell was current in yet, or that is
    /// gone (panel-widgets.md, Step grid, The current cell).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the chord lists Chord's panel builds on the app list (G4b-3) read it"
        )
    )]
    pub(crate) fn grid_cell(&self, tile: u32, widget: usize) -> Option<crate::grid_current::GridCurrent> {
        self.data_widgets.views().grid(tile, widget)?;
        self.grid_cells.get(tile, widget)
    }

    /// Adds a module of type `descriptor` to the shown level, with its id from the
    /// hierarchy's table: the only way the app gives out a module id
    /// (ADR-0039, invariant 1). The caller places it and commits.
    pub(crate) fn new_module(
        &mut self,
        descriptor: &'static kudelma_core::ModuleDescriptor,
    ) -> Result<ModuleId, String> {
        // A module added straight to the controller (tests, generated
        // patches) is a top-level module the table must know first.
        self.hierarchy.adopt(self.controller.graph());
        let (_, id) = self.hierarchy.new_module(&self.level).map_err(|e| e.to_string())?;
        self.controller
            .add_module_with_id(id, descriptor)
            .map_err(|e| e.to_string())?;
        Ok(id)
    }
}
