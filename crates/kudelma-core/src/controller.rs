//! The control-thread side of the engine.
//!
//! [`Controller`] has one flat list of methods, grouped by what they edit.
//! Each group is an `impl Controller` block in its own child module, with a
//! heading that the API docs show as a section:
//!
//! | Group | File |
//! |---|---|
//! | The graph, commit, and engine state | this file |
//! | Modules | `controller/modules.rs` |
//! | Cables | `controller/cables.rs` |
//! | Modulation assignments | `controller/assignments.rs` |
//! | Parameters | `controller/params.rs` |
//! | MIDI mappings, learn, and inputs | `controller/midi.rs` |
//! | Transport | `controller/transport.rs` |
//! | Display values and probes | `controller/displays.rs` |
//! | Audio output and input | `controller/audio.rs` |
//!
//! State with rules of its own is a typed part with private fields, owned
//! by the controller: `Slots` (in `modules.rs`), `MidiSync` (`midi.rs`), and
//! `Probes` and `LiveValues` (`displays.rs`). The methods coordinate parts
//! and the graph, borrowing them as separate fields. The graph and the
//! command queue stay shared, because nearly every edit uses both. Helpers
//! that more than one group uses, such as `send` and the `check_*`
//! functions, stay in this file, because a child module cannot see its
//! siblings' private items. Why: ADR-0034.

#![expect(
    clippy::expect_used,
    reason = "control thread (ADR-0001): a broken invariant here is a bug to stop on, and no audio runs on this thread"
)]

use crate::compile::{CompileReport, FadeKey, Fades, Wiring, compile_with_fades};
use crate::descriptor::{
    DisplayKey, InputKey, ModuleConfig, ModuleDescriptor, OutputKey, ParamKey, ParamRange, Polarity,
};
use crate::display::{DisplayReader, DisplaySource, DisplayTable};
use crate::engine::{Command, Engine, EngineConfig, EngineStats, Garbage};
use crate::error::KudelmaError;
use crate::graph::{Assignment, AssignmentId, Graph, InputRef, ModuleId, Node, OutputRef};
use crate::live::{LiveCells, LiveTable, NO_CELL};
use crate::midi::MidiEvent;
use crate::midi_map::{
    ControlChangeSeen, ControlOutcome, ControlState, MidiControl, MidiFeedback, MidiMapping, MidiMappingId,
    MidiMappingOptions, MidiReader, MidiWaiting, later,
};
use crate::names::ModuleNames;
use crate::registry::Registry;
use crate::safety::OutputSafety;
use crate::telemetry::{PairProbe, ProbeId, ProbeKind, ProbeTarget, Telemetry, TelemetrySender};
use crate::transport::{TimeSignature, TransportSettings, clamp_tempo};
use crate::width;
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The handles returned by [`create_engine`].
pub struct EngineParts {
    /// Edits the graph. Keep it on a control thread.
    pub controller: Controller,
    /// Renders audio. Move it to the audio thread.
    pub engine: Engine,
    /// Sends MIDI to the engine. Move it to the MIDI input thread.
    pub midi: MidiSender,
    /// Meter and scope data from the engine. Read it on a control thread.
    pub telemetry: Telemetry,
}

/// Creates a connected controller, engine, MIDI sender, and telemetry reader.
pub fn create_engine(registry: Arc<Registry>, config: EngineConfig) -> EngineParts {
    let (command_tx, command_rx) = RingBuffer::new(config.command_capacity);
    // Every command can produce at most one piece of garbage, so a garbage
    // queue as large as the command queue plus the one initial MIDI snapshot
    // cannot overflow while the controller drains it before sending more commands.
    let (garbage_tx, garbage_rx) = RingBuffer::new(config.command_capacity + 1);
    let (midi_tx, midi_rx) = RingBuffer::new(config.midi_capacity);
    let (config_tx, config_rx) = RingBuffer::new(1);
    let (meter_tx, meter_rx) = RingBuffer::new(config.meter_capacity);
    let (scope_tx, scope_rx) = RingBuffer::new(config.scope_capacity);
    let (pair_tx, pair_rx) = RingBuffer::new(config.pair_capacity);
    let stats = Arc::new(EngineStats::default());
    let displays = Arc::new(DisplayTable::new(config.max_modules));
    let live = Arc::new(LiveTable::new(config.max_live_values));
    let midi_feedback = Arc::new(MidiFeedback::new());
    let panic_request = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let midi_releases = Arc::new(crate::midi::releases::Releases::new());
    let engine = Engine::new(
        config,
        command_rx,
        garbage_tx,
        crate::engine::MidiChannels {
            input: midi_rx,
            config: config_rx,
            feedback: midi_feedback.clone(),
            releases: midi_releases.clone(),
        },
        TelemetrySender {
            meters: meter_tx,
            scope: scope_tx,
            pairs: pair_tx,
        },
        (displays.clone(), live.clone()),
        (stats.clone(), panic_request.clone()),
    );
    let controller = Controller {
        registry,
        graph: Graph::default(),
        commands: command_tx,
        garbage: garbage_rx,
        slots: Slots::new(config.max_modules),
        pending_copy_params: BTreeMap::new(),
        midi: MidiSync::new(midi_feedback),
        midi_releases: midi_releases.clone(),
        probes: Probes::new(),
        voice_watched: BTreeSet::new(),
        live: LiveValues::new(displays, live, config.max_live_values),
        next_id: 1,
        next_assignment: 1,
        dirty: false,
        revision: 0,
        data_revision: 0,
        last_report: CompileReport::default(),
        transport: TransportSettings::default(),
        following_midi_clock: false,
        config,
        stats: stats.clone(),
        panic_request,
        cable_fades: CableFades::default(),
        tables: BTreeMap::new(),
        readouts: BTreeMap::new(),
    };
    EngineParts {
        controller,
        engine,
        midi: MidiSender {
            tx: midi_tx,
            config: config_tx,
            releases: midi_releases,
            position: 1,
            stats,
        },
        telemetry: Telemetry::new(meter_rx, scope_rx, pair_rx),
    }
}

/// Sends MIDI events to the engine from any single thread.
pub struct MidiSender {
    tx: Producer<MidiEvent>,
    releases: Arc<crate::midi::releases::Releases>,
    position: u64,
    stats: Arc<EngineStats>,
    config: Producer<Box<crate::MidiConfigTable>>,
}

impl MidiSender {
    /// Seeds a newly attached engine before any events are sent to it.
    /// The host calls this once while holding its ingress lock.
    ///
    /// # Errors
    ///
    /// Returns the table unchanged if the one-slot configuration queue still
    /// contains an earlier table that the engine has not read.
    pub fn seed_config(&mut self, config: Box<crate::MidiConfigTable>) -> Result<(), Box<crate::MidiConfigTable>> {
        self.config.push(config).map_err(|rtrb::PushError::Full(config)| config)
    }

    /// Queues an event. A full queue defers note offs for tracked keys and
    /// drops other events. Until a deferred release plays, a new note on
    /// for that key is also dropped. Returns true for accepted events.
    pub fn send(&mut self, event: MidiEvent) -> bool {
        let message = event.message();
        let retrigger = matches!(message, crate::MidiMessage::NoteOn { channel, note, .. }
            if self.releases.pending(event.input, channel, note));
        if !retrigger && self.tx.push(event).is_ok() {
            self.position = crate::midi::releases::next_position(self.position);
            return true;
        }
        if let crate::MidiMessage::NoteOff { channel, note } = message
            && self.releases.defer(event.input, channel, note, self.position)
        {
            self.stats.deferred_midi_releases.fetch_add(1, Ordering::Relaxed);
            return true;
        }
        self.stats.dropped_midi_ingress.fetch_add(1, Ordering::Relaxed);
        false
    }
}

/// A module added since the last commit, with what the engine needs to
/// take it in.
struct Fresh {
    module: Box<dyn crate::Module>,
    /// The module's ID, which owns its display values.
    id: u32,
    /// How many display values it publishes.
    displays: u8,
    /// Which display values latch, as triggers or gates.
    latches: crate::display::Latches,
    /// One value per data slot, handed to the engine with the module.
    data: Box<[crate::SlotData]>,
    /// The store its face reads, for a module whose face names a read-out;
    /// the controller keeps another handle to it (telemetry.md, Module
    /// read-outs). None for every copy: voice 1 is the module's own slot.
    readout: Option<Arc<crate::ReadoutStore>>,
}

/// Edits the graph and keeps the engine in sync.
///
/// Structural edits (add, remove, connect, disconnect, add or remove a
/// modulation assignment) take effect when you call [`Controller::commit`].
/// Batch several edits, then commit once. Parameter changes, and changes to
/// an assignment's depth, polarity, or enabled flag, take effect at the next
/// buffer without a recompile.
pub struct Controller {
    registry: Arc<Registry>,
    graph: Graph,
    commands: Producer<Command>,
    garbage: Consumer<Garbage>,
    /// The engine's module slots: free, held by new modules, or retiring.
    slots: Slots,
    /// Initial values of copies queued in an earlier attempt without a swap.
    pending_copy_params: BTreeMap<usize, Vec<f32>>,
    /// MIDI mapping ids, and the order of screen edits and control changes.
    midi: MidiSync,
    /// The controller prepares each input's release storage before opening it.
    midi_releases: Arc<crate::midi::releases::Releases>,
    /// The ports the UI watches.
    probes: Probes,
    /// The modules whose voice values a face on screen watches
    /// (telemetry.md, Voice values). View state, as probes are.
    voice_watched: BTreeSet<ModuleId>,
    /// Display values and live modulated values from the engine.
    live: LiveValues,
    next_id: u32,
    next_assignment: u32,
    dirty: bool,
    /// Goes up by one with every structural edit; see
    /// [`Controller::revision`].
    revision: u64,
    /// Goes up with every data change. See [`Controller::data_revision`].
    data_revision: u64,
    last_report: CompileReport,
    /// What the engine's transport is set to, as of the last command sent.
    transport: TransportSettings,
    following_midi_clock: bool,
    config: EngineConfig,
    stats: Arc<EngineStats>,
    /// The panic request the engine reads at each buffer (panic.md, rule 1).
    panic_request: Arc<std::sync::atomic::AtomicBool>,
    /// What the next compile needs to fade the changes since the last one.
    cable_fades: CableFades,
    /// What the engine plays for each wavetable place, with the table it was
    /// made from. It keeps each place's levels while the graph holds the
    /// table alone, and lets places that hold one table share one build.
    tables: BTreeMap<(ModuleId, usize), wavetables::Playing>,
    /// The read-out store of each module whose face names one; the engine
    /// holds the other handle (telemetry.md, Module read-outs).
    readouts: BTreeMap<ModuleId, Arc<crate::ReadoutStore>>,
}

/// What the last schedule sent was compiled from, and the fades that may
/// still run in it (live patching spec, rule 9). Updated only after the
/// engine was sent the schedule.
#[derive(Default)]
struct CableFades {
    /// `None` before the first schedule, so nothing fades after a load.
    wiring: Option<Wiring>,
    /// The generation of the last schedule sent.
    generation: u64,
    /// Every fade and contribution ramp in that schedule.
    fading: Vec<FadeKey>,
}

impl CableFades {
    /// The fades the next schedule carries: none once the engine says the
    /// last schedule's fades have all ended.
    fn carried(&self, stats: &EngineStats) -> &[FadeKey] {
        if stats.cable_fades_settled.load(Ordering::Relaxed) >= self.generation {
            &[]
        } else {
            &self.fading
        }
    }
}

/// # The graph, commit, and engine state
///
/// What the controller holds, [`commit`](Controller::commit), which sends
/// structural edits to the engine, and the helpers every group uses.
impl Controller {
    /// The module registry.
    pub fn registry(&self) -> &Arc<Registry> {
        &self.registry
    }

    /// How many fades and contribution ramps of the last schedule sent the
    /// controller still keeps, because the engine has not said they ended
    /// (live patching spec, rule 9). For tests and diagnostics.
    pub fn cable_fades_in_flight(&self) -> usize {
        self.cable_fades.carried(&self.stats).len()
    }

    /// The current graph (including uncommitted edits).
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Engine settings.
    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Engine counters.
    pub fn stats(&self) -> &Arc<EngineStats> {
        &self.stats
    }

    /// The report from the last successful [`Controller::commit`].
    pub fn last_report(&self) -> &CompileReport {
        &self.last_report
    }

    /// True if there are structural or probe edits not yet committed.
    pub fn has_uncommitted_changes(&self) -> bool {
        self.dirty || !self.slots.detached().is_empty()
    }

    /// A count that goes up with every structural or probe edit, committed
    /// or not, including graph-shaping parameter edits. Ordinary parameter
    /// values do not change it. Two equal readings mean
    /// the graph's structure did not change between them, so a caller that
    /// derives something from it (the editor's sync of stack copies,
    /// ADR-0040) can skip the work.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Marks the graph changed: it needs a commit, and its revision moves on.
    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.revision = self.revision.wrapping_add(1);
    }

    fn send(&mut self, command: Command) -> Result<(), KudelmaError> {
        self.commands.push(command).map_err(|_| KudelmaError::QueueFull)
    }

    /// Compiles the graph and sends it to the engine. The engine switches to
    /// it at the start of its next buffer, with no dropout (FR-GRAPH-02).
    pub fn commit(&mut self) -> Result<&CompileReport, KudelmaError> {
        self.collect_garbage();
        // The compiled base values come from the graph, so it must hold what
        // MIDI mappings set in the engine first.
        self.sync_midi();
        self.commit_synced(None)
    }

    /// The engine slots the next commit would take for stereo and voice
    /// copies: one for each copy a module's width now needs and does not
    /// have yet (sub-patches.md, The module limit). Worked out by the same
    /// plan the commit follows, so an edit fits exactly when this is at
    /// most [`Controller::free_module_slots`].
    pub fn slots_needed(&self) -> usize {
        self.copy_plan().starting.len()
    }

    /// The engine slots the module `id` took at the last commit: 1 for a
    /// module that runs DSP, plus one for each stereo or voice copy. 0 for
    /// a module with no slot or one the graph does not hold. Undo records
    /// it with a step, so it can count a module it puts back at its width.
    pub fn slots_of(&self, id: ModuleId) -> usize {
        self.graph
            .nodes
            .get(&id)
            .map_or(0, |node| usize::from(node.slot.is_some()) + node.copy_slots.len())
    }

    /// The copies the graph's widths need that are not running yet, and
    /// the running copies they no longer need, by module and `(voice,
    /// side)`. The commit starts and stops these; [`Controller::slots_needed`]
    /// counts the first.
    fn copy_plan(&self) -> CopyPlan {
        // Widths follow the cables the compiler sees, links joined (ADR-0083).
        let widths = width::infer(&crate::link::wired(&self.graph));
        let mut plan = CopyPlan::default();
        for (&id, node) in &self.graph.nodes {
            if node.descriptor.role.factory().is_none() {
                continue;
            }
            let sides = if widths.per_channel.contains(&id) { 2 } else { 1 };
            for voice in 0..widths.voices[&id] {
                for side in 0..sides {
                    let key = (voice, side);
                    if key != (0, 0) && !node.copy_slots.contains_key(&key) {
                        plan.starting.push((id, key));
                    }
                }
            }
            for (&key, &slot) in &node.copy_slots {
                if key.0 >= widths.voices[&id] || key.1 >= sides {
                    plan.stopping.push((id, key, slot));
                }
            }
        }
        plan
    }

    /// Compiles a graph whose MIDI feedback was already reconciled before
    /// staging edits. Importing feedback again would overwrite staged values.
    fn commit_synced(&mut self, plan: Option<CopyPlan>) -> Result<&CompileReport, KudelmaError> {
        self.send_detached();
        if !self.dirty {
            return self.commit_report();
        }
        // Prepare voice/side copies before the swap. Removed copies retire
        // after the new schedule no longer names their slots.
        let CopyPlan { starting, stopping } = plan.unwrap_or_else(|| self.copy_plan());
        if self.slots.free_count() < starting.len() {
            return Err(KudelmaError::TooManyModules(self.config.max_modules));
        }
        // New modules go in first, after `reset()` snaps their smoothing to
        // the values set since they were added (live patching spec, rule
        // 7). An instance the schedule does not use yet changes nothing, so
        // when they do not all fit with the swap, the ones that fit go now
        // and the rest wait for the next commit. Their later edits are
        // commands, as for any module in the engine.
        self.send_waiting_modules(self.commands.slots());
        if self.slots.waiting() != 0 {
            return Err(KudelmaError::QueueFull);
        }
        let room = self.commands.slots();
        let copies = starting.len();
        for (id, key) in starting.into_iter().take(room) {
            let (slot, fresh) = self.fresh_copy(id, key);
            if room <= copies {
                self.pending_copy_params
                    .insert(slot, self.graph.nodes[&id].params.clone());
            }
            self.send_module(slot, fresh);
        }
        if room <= copies {
            return Err(KudelmaError::QueueFull);
        }
        for (id, key, slot) in stopping {
            self.graph
                .nodes
                .get_mut(&id)
                .expect("listed above")
                .copy_slots
                .remove(&key);
            self.slots.retire(slot);
        }
        // What the graph holds per mapping. With a screen edit on its way,
        // every control change so far is older than the graph's value.
        let synced = self.midi.synced(&self.graph);
        // The graph with its named links joined as cables: what the
        // compiler, the fades, and the widths see (ADR-0083). Made after
        // the copies above, which it holds.
        let wired = crate::link::wired(&self.graph);
        let (probes, pairs) = crate::link::watched(&self.graph, self.probes.as_map(), self.probes.pairs());
        // Swap fades that leave with this edit and had finished: a cable
        // moved off one onto its new part switches (rule 9).
        let reader = self.display_reader();
        let done: BTreeSet<ModuleId> = self
            .cable_fades
            .wiring
            .as_ref()
            .map(|wiring| {
                wiring
                    .leaving_fades(&wired)
                    .into_iter()
                    .filter(|&(_, source)| reader.read(source) >= 0.5)
                    .map(|(id, _)| id)
                    .collect()
            })
            .unwrap_or_default();
        let generation = self.cable_fades.generation + 1;
        let (mut schedule, mut report, wiring) = compile_with_fades(
            &wired,
            (&probes, &pairs, &synced),
            self.config.sample_rate,
            self.config.max_block,
            Fades {
                previous: self.cable_fades.wiring.as_ref(),
                carried: self.cable_fades.carried(&self.stats),
                done,
            },
        );
        // SetParam and MIDI reach only the copies in the current schedule.
        // Bring copies queued on earlier attempts up to date in this swap.
        if !self.pending_copy_params.is_empty() {
            for node in self.graph.nodes.values() {
                for &slot in node.copy_slots.values() {
                    let Some(initial) = self.pending_copy_params.get(&slot) else {
                        continue;
                    };
                    let edits: Vec<_> = initial
                        .iter()
                        .zip(&node.params)
                        .enumerate()
                        .filter(|&(index, (initial, value))| {
                            initial.to_bits() != value.to_bits() && !node.descriptor.params[index].options.shapes_graph
                        })
                        .map(|(index, (_, &value))| (index, value))
                        .collect();
                    if !edits.is_empty() {
                        schedule.copy_param_updates.push((slot, edits));
                    }
                }
            }
        }
        schedule.generation = generation;
        self.fill_voice_watch(&mut schedule);
        let fading = schedule.fade_keys();
        // Live value cells, kept from the last compile where the parameter
        // is still modulated.
        // A right copy's fills get none: the knob shows copy 0. Nor does a
        // fill kept only while an assignment ramps out (rule 9).
        let keys: Vec<u64> = schedule
            .fills
            .iter()
            .filter(|fill| !fill.is_extra_copy() && fill.is_modulated())
            .map(|fill| fill.key.live())
            .collect();
        let (released, missing) = self.live.assign(&keys);
        for fill in &mut schedule.fills {
            fill.live = if fill.is_extra_copy() || !fill.is_modulated() {
                NO_CELL
            } else {
                self.live.cell(fill.key.live()).unwrap_or(NO_CELL)
            };
        }
        schedule.live_release = released;
        report.without_live_value = missing;
        // Order matters: swap first (the new schedule no longer uses the
        // removed slots), then remove the instances.
        let swapped = self.commands.push(Command::SwapSchedule(Box::new(schedule))).is_ok();
        // The engine runs the schedule once it is sent, so what the next
        // compile fades from follows that push alone (rule 9).
        if swapped {
            self.pending_copy_params.clear();
            self.cable_fades = CableFades {
                wiring: Some(wiring),
                generation,
                fading,
            };
        }
        debug_assert!(swapped, "capacity was checked above");
        self.slots.detach_retired();
        self.send_detached();
        self.dirty = false;
        self.last_report = report;
        self.commit_report()
    }

    /// Reports success once the schedule and all of its retirements are queued.
    fn commit_report(&self) -> Result<&CompileReport, KudelmaError> {
        if self.slots.detached().is_empty() {
            Ok(&self.last_report)
        } else {
            Err(KudelmaError::QueueFull)
        }
    }

    /// Queues removals after the swap. Each command still returns at most
    /// one object, so a large deletion cannot overflow the garbage queue.
    fn send_detached(&mut self) {
        let sent = self.commands.slots().min(self.slots.detached().len());
        for &slot in &self.slots.detached()[..sent] {
            let pushed = self.commands.push(Command::RemoveModule { slot }).is_ok();
            debug_assert!(pushed, "capacity was checked before removing modules");
        }
        self.slots.free_detached(sent);
    }

    /// Constructs a voice or side copy with the base module's parameters.
    /// The caller has reserved a free slot. Displays always read copy zero.
    fn fresh_copy(&mut self, id: ModuleId, key: (usize, usize)) -> (usize, Fresh) {
        let slot = self.slots.take().expect("capacity checked before making copies");
        let node = self.graph.nodes.get_mut(&id).expect("copy plan names a live node");
        let factory = node.descriptor.role.factory().expect("copy plan lists DSP modules");
        let mut module = factory(&ModuleConfig {
            sample_rate: self.config.sample_rate,
            max_block: self.config.max_block,
        });
        for (index, &value) in node.params.iter().enumerate() {
            module.set_param(index, value);
        }
        node.copy_slots.insert(key, slot);
        // Every copy reads the same allocations as the module's other
        // instances (module-data.md, Copies).
        let data = self.copy_data(id);
        (
            slot,
            Fresh {
                module,
                id: id.0,
                displays: 0,
                latches: crate::display::Latches::default(),
                data,
                readout: None,
            },
        )
    }

    /// Sends up to `room` modules already staged in their slots.
    fn send_waiting_modules(&mut self, room: usize) {
        for (slot, fresh) in self.slots.send_fresh(room) {
            self.send_module(slot, fresh);
        }
    }

    /// Resets a new instance and sends it to a queue with room reserved.
    fn send_module(&mut self, slot: usize, mut fresh: Fresh) {
        fresh.module.reset();
        let pushed = self
            .commands
            .push(Command::InsertModule {
                slot,
                module: fresh.module,
                id: fresh.id,
                displays: fresh.displays,
                latches: fresh.latches,
                data: fresh.data,
                readout: fresh.readout,
            })
            .is_ok();
        debug_assert!(pushed, "capacity was checked before sending the module");
    }

    /// The new modules still waiting on the controller for command space.
    pub fn staged_modules(&self) -> usize {
        self.slots.waiting()
    }

    /// Frees memory the engine has handed back. Called automatically by
    /// edits and commits. Call it now and then when idle.
    pub fn collect_garbage(&mut self) {
        while let Ok(garbage) = self.garbage.pop() {
            drop(garbage);
        }
    }

    fn node(&self, id: ModuleId) -> Result<&Node, KudelmaError> {
        self.graph.nodes.get(&id).ok_or(KudelmaError::UnknownModule(id))
    }

    /// Checks that `module` is of type `key`, the descriptor a typed key was
    /// looked up on (ADR-0080). Descriptors are statics, so the same type
    /// is the same address.
    fn check_key(
        &self,
        module: ModuleId,
        key: &'static ModuleDescriptor,
        what: &'static str,
    ) -> Result<(), KudelmaError> {
        let descriptor = self.node(module)?.descriptor;
        if std::ptr::eq(descriptor, key) {
            Ok(())
        } else {
            Err(KudelmaError::WrongModuleType {
                module,
                module_kind: descriptor.id,
                key: key.id,
                what,
            })
        }
    }

    fn check_output(&self, output: OutputRef) -> Result<(), KudelmaError> {
        let node = self.node(output.module)?;
        if output.port >= node.output_count() {
            return Err(KudelmaError::NoSuchPort {
                module: output.module,
                direction: "output",
                port: output.port.to_string(),
            });
        }
        Ok(())
    }

    /// The index of parameter `key` of `module`, checked to be of the
    /// module's type (ADR-0080).
    pub fn param(&self, module: ModuleId, key: ParamKey) -> Result<usize, KudelmaError> {
        self.check_key(module, key.descriptor(), "parameter")?;
        Ok(key.index())
    }

    /// The index of display `key` of `module`, checked to be of the
    /// module's type (ADR-0080).
    pub fn display_slot(&self, module: ModuleId, key: DisplayKey) -> Result<usize, KudelmaError> {
        self.check_key(module, key.descriptor(), "display")?;
        Ok(key.index())
    }

    /// Resolves a named parameter on a graph module. An edge (ADR-0080);
    /// code uses [`param`](Self::param).
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: looks up a name the caller read from data (ADR-0080)"
    )]
    pub fn param_index(&self, module: ModuleId, name: &str) -> Result<usize, KudelmaError> {
        let node = self.node(module)?;
        node.parameter_index(name).ok_or_else(|| KudelmaError::NoSuchParam {
            module,
            param: name.to_string(),
        })
    }

    /// Checks a parameter that modulation or a MIDI mapping will drive. A
    /// transient parameter is a live gesture, so it is refused
    /// (transient-params.md).
    fn check_target(&self, module: ModuleId, index: usize) -> Result<(), KudelmaError> {
        self.node(module)?.check_target(module, index)
    }

    /// Checks a parameter a modulation assignment will drive: as
    /// [`check_target`](Self::check_target), and an unmodulated choice is
    /// refused too.
    fn check_modulation_target(&self, module: ModuleId, index: usize) -> Result<(), KudelmaError> {
        self.node(module)?.check_modulation_target(module, index)
    }

    fn check_param(&self, module: ModuleId, index: usize) -> Result<(), KudelmaError> {
        let node = self.node(module)?;
        let count = node.parameter_count();
        if index >= count {
            return Err(KudelmaError::NoSuchParam {
                module,
                param: index.to_string(),
            });
        }
        Ok(())
    }

    fn check_input(&self, input: InputRef) -> Result<(), KudelmaError> {
        let node = self.node(input.module)?;
        if input.port >= node.input_count() {
            return Err(KudelmaError::NoSuchPort {
                module: input.module,
                direction: "input",
                port: input.port.to_string(),
            });
        }
        Ok(())
    }
}

/// What a commit changes in the stereo and voice copies
/// ([`Controller::copy_plan`]).
#[derive(Default)]
struct CopyPlan {
    /// Copies to start, by module and `(voice, side)`.
    starting: Vec<(ModuleId, (usize, usize))>,
    /// Running copies to stop, by module, `(voice, side)`, and slot.
    stopping: Vec<(ModuleId, (usize, usize), usize)>,
}

mod assignments;
mod audio;
mod cables;
mod data;
mod displays;
mod midi;
mod modules;
mod params;
mod transport;
mod wavetables;
pub use wavetables::TableKey;

use displays::{LiveValues, Probes};
use midi::MidiSync;
use modules::Slots;

#[cfg(test)]
mod tests;
