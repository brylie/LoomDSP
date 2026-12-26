//! Turns a [`Graph`] into an execution [`Schedule`] (ADR-0002).
//!
//! This runs on the control thread and may allocate freely.
//!
//! `docs/learn/feedback-loops.md` explains why loops need a one-sample delay
//! and run one sample at a time.
//!
//! Steps:
//! 1. Give every output port its own buffer.
//! 2. Find strongly connected components (SCCs) with Tarjan's algorithm.
//!    An SCC with more than one module, or a module wired to itself, is a
//!    feedback loop.
//! 3. Order the SCCs topologically. Modules outside loops run a whole block
//!    at a time. Each loop runs one sample at a time.
//! 4. Inside a loop, user-placed unit delays break the cycle. If cycles
//!    remain, the compiler inserts its own one-sample delays and reports
//!    where, so the UI can show them. A modulation assignment is broken
//!    before a cable, so a modulation loop does not delay the audio path.
//! 5. Give each modulated parameter a buffer, filled from its base value
//!    and its sources just before the target module runs.
//! 6. Bind unconnected inputs to their default (ADR-0015): the zero buffer,
//!    a constant buffer per distinct value, or one shared buffer per
//!    transport signal that the engine fills at the start of each block.
//! 7. Infer stereo widths (ADR-0020, `width.rs`) and allocate right-channel
//!    buffers, module operations and delay taps. Downmix where a mono input
//!    receives stereo.
//!
//! Before step 3, the compiler marks the modules that can reach something
//! the user hears or sees (FR-GRAPH-09, see [`reaches_a_root`]). The others
//! are left out of the schedule. Their instances stay in their engine
//! slots, so a cable that connects them again resumes their state.
//!
//! [`compile`] runs the steps in order. Step 1 is [`Layout::new`], steps 3
//! and 4 are in `steps.rs`, steps 5 and 6 in `inputs.rs`, and `build.rs`
//! allocates the buffers and resolves every index into a pointer. Steps work
//! with buffer indices, so only the last one touches memory.

#![expect(
    clippy::expect_used,
    reason = "control thread (ADR-0001): a broken invariant here is a bug to stop on, and no audio runs on this thread"
)]

use crate::descriptor::{Channels, ModuleRole, ParamMapper, ParamSpec, Polarity, PortDefault};
use crate::graph::{AssignmentId, Graph, InputRef, ModuleId, Node, OutputRef};
use crate::midi_map::{MidiMapOp, MidiMappingId};
use crate::module::RightPtr;
use crate::names::ModuleNames;
use crate::signal::SignalType;
use crate::telemetry::{PairProbe, ProbeId, ProbeKind, ProbeTarget};
use crate::width::{self, Width, Widths};
use kudelma_rt::Smoothed;
use std::collections::{BTreeMap, BTreeSet};

mod build;
mod fades;
mod inputs;
mod keys;
mod midi_maps;
mod order;
mod schedule;
mod steps;

use build::Builder;
use fades::FadePlan;
pub(crate) use fades::{FadeKey, Wiring};
use inputs::{CompiledAssignment, DefaultKey, DownmixSpec, Inputs, compile_assignments};
pub(crate) use keys::{FillKey, SourceKey, TapKey};
use midi_maps::compile_midi_maps;
pub(crate) use order::{partner, partners};
use order::{reaches_a_root, tarjan};
pub(crate) use schedule::{
    AssignmentRuntime, AssignmentSettings, DownmixKind, DownmixOp, ModSource, ModuleOp, OutputOp, PairOp, ParamFill,
    PlayedOp, ProbeOp, Read, Schedule, Step, Tap, TransportBuffers, VoiceWatch,
};
use steps::{Plan, StepSpec, successors};

/// A feedback loop found by the compiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackLoop {
    /// Every module in the loop, sorted by ID.
    pub modules: Vec<ModuleId>,
    /// The order used for each sample. Explicit unit delays supply their
    /// held samples first, then the DSP modules run in dependency order.
    /// Compiler-inserted delays have no module ID and are listed separately.
    pub run_order: Vec<ModuleId>,
    /// Cables where the compiler inserted a one-sample delay. Empty when the
    /// loop already contains a user unit delay in every cycle.
    pub inserted_delays: Vec<(OutputRef, InputRef)>,
    /// Modulation assignments where the compiler inserted a one-sample delay.
    pub inserted_assignment_delays: Vec<AssignmentId>,
    /// True when the loop runs through the follow edge from the Scale and
    /// tuning module to a module that follows the patch scale, which no
    /// cable on the canvas shows (scale-and-tuning.md).
    pub through_follow: bool,
}

/// What the compiler found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompileReport {
    /// Number of modules in the graph, including skipped ones.
    pub modules: usize,
    /// Scale and Tuning modules the patch does not use, because one with a
    /// lower ID gives the patch its tables (scale-and-tuning.md). Sorted.
    pub unused_scales: Vec<ModuleId>,
    /// Modules left out of the schedule, because no path leads from them to
    /// something the user hears or sees (FR-GRAPH-09). Sorted by ID.
    pub skipped: BTreeSet<ModuleId>,
    /// Feedback loops, each run one sample at a time.
    pub loops: Vec<FeedbackLoop>,
    /// Modulated parameters with no live value, because the table set by
    /// [`EngineConfig::max_live_values`](crate::EngineConfig::max_live_values)
    /// is full. They sound right, but their knobs show no live dot.
    pub without_live_value: usize,
    /// Modules that run as two copies, one per channel (ADR-0020).
    pub per_channel: BTreeSet<ModuleId>,
    /// Outputs that carry stereo. Every other output is mono.
    pub stereo_outputs: BTreeSet<OutputRef>,
    /// Voice count and stereo sides of every output.
    pub widths: BTreeMap<OutputRef, Width>,
    /// Input channels and modulation contributions planned to start a 5 ms
    /// fade at this swap, because their cable or assignment changed (live
    /// patching spec, rule 9). 0 on the first schedule after a load. The
    /// engine ends them at once if it has not played a block yet.
    pub cable_fades: usize,
}

impl CompileReport {
    /// How many channels an output carries, for drawing its cables and for
    /// hover text (stereo spec, rules 19 and 23).
    pub fn width(&self, output: OutputRef) -> Width {
        self.widths.get(&output).copied().unwrap_or_default()
    }

    /// True when the engine runs `module` as two copies, one per channel.
    pub fn runs_per_channel(&self, module: ModuleId) -> bool {
        self.per_channel.contains(&module)
    }

    /// All delays the compiler inserted, across all loops.
    pub fn inserted_delays(&self) -> impl Iterator<Item = &(OutputRef, InputRef)> {
        self.loops.iter().flat_map(|l| l.inserted_delays.iter())
    }

    /// All assignment delays the compiler inserted, across all loops.
    pub fn inserted_assignment_delays(&self) -> impl Iterator<Item = &AssignmentId> {
        self.loops.iter().flat_map(|l| l.inserted_assignment_delays.iter())
    }
}

/// The bounds of fill `j` in `old`'s fill order.
fn previous_spec(old: &Schedule, j: usize) -> Option<(f32, f32)> {
    let fill = &old.fills[*old.fill_order.get(j)? as usize];
    let spec = fill.mapper.spec();
    Some((spec.min, spec.max))
}

/// Hands out buffer indices in order. The last step allocates them all.
#[derive(Default)]
struct Buffers(usize);

impl Buffers {
    /// The index of a new buffer.
    fn add(&mut self) -> usize {
        self.0 += 1;
        self.0 - 1
    }
}

/// The graph's modules in ID order, with their widths and output buffers,
/// which every step reads. The steps name a module by its index `v` here.
struct Layout<'a> {
    graph: &'a Graph,
    ids: Vec<ModuleId>,
    index_of: BTreeMap<ModuleId, usize>,
    nodes: Vec<&'a Node>,
    widths: Widths,
    /// True for each module that runs as two copies, one per channel.
    copied: Vec<bool>,
    /// The buffer of each output port.
    out_buf: Vec<Vec<usize>>,
    /// The right-channel buffer of each stereo output port.
    right_buf: Vec<Vec<Option<usize>>>,
    /// Buffers beyond voice 1, keyed by output and canonical voice/side index.
    voice_buf: BTreeMap<(OutputRef, usize), usize>,
    /// Silence for a modulation source narrower than its target, only in poly graphs.
    padding_zero: Option<usize>,
    /// The patch's Scale and Tuning module, the one with the lowest ID, and
    /// the modules that follow it (scale-and-tuning.md).
    scale: Option<ScaleSource>,
}

/// The Scale and Tuning module the compiler uses, and its followers.
struct ScaleSource {
    /// Its index in the layout.
    v: usize,
    /// Its active-scale output.
    output: usize,
    /// Builds the patch's tables from it.
    tables: crate::ScaleTablesFn,
    /// The modules whose scale setting is Patch, by index. Each has a follow
    /// edge from the Scale and Tuning module.
    followers: Vec<usize>,
}

impl<'a> Layout<'a> {
    /// Step 1: one buffer per output port, and a second buffer for the right
    /// channel of every stereo output.
    fn new(graph: &'a Graph, buffers: &mut Buffers) -> Self {
        let ids: Vec<ModuleId> = graph.nodes.keys().copied().collect();
        let index_of: BTreeMap<ModuleId, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let nodes: Vec<&Node> = graph.nodes.values().collect();
        // Stereo widths (ADR-0020). A copied DSP module runs a second
        // operation on its copy's slot, which the controller allocated.
        let widths = width::infer(graph);
        let copied = ids.iter().map(|id| widths.per_channel.contains(id)).collect();
        let out_buf = nodes
            .iter()
            .map(|node| (0..node.output_count()).map(|_| buffers.add()).collect())
            .collect();
        let right_buf = ids
            .iter()
            .zip(&nodes)
            .map(|(&module, node)| {
                (0..node.output_count())
                    .map(|port| {
                        widths
                            .stereo_outputs
                            .contains(&OutputRef { module, port })
                            .then(|| buffers.add())
                    })
                    .collect()
            })
            .collect();
        let mut voice_buf = BTreeMap::new();
        for (&output, width) in &widths.outputs {
            for voice in 1..width.voices {
                for side in 0..width.sides {
                    voice_buf.insert((output, voice * 2 + side), buffers.add());
                }
            }
        }
        let padding_zero = widths
            .outputs
            .values()
            .any(|width| width.voices > 1)
            .then(|| buffers.add());
        // The report names the others, which are not used.
        let scale = graph.scale_module().and_then(|id| {
            let v = index_of[&id];
            let (output, tables) = nodes[v].descriptor.role.scale()?;
            let followers = (0..nodes.len())
                .filter(|&f| f != v && nodes[f].follows_patch_scale())
                .collect();
            Some(ScaleSource {
                v,
                output,
                tables,
                followers,
            })
        });
        Self {
            graph,
            ids,
            index_of,
            nodes,
            widths,
            copied,
            out_buf,
            right_buf,
            voice_buf,
            padding_zero,
            scale,
        }
    }

    /// The follow edges, from the Scale and Tuning module to each follower.
    fn follow_edges(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.scale
            .iter()
            .flat_map(|scale| scale.followers.iter().map(move |&f| (scale.v, f)))
    }

    /// The index of a module in the graph.
    fn index(&self, module: ModuleId) -> usize {
        self.index_of[&module]
    }

    /// True when the module at `v` is a DSP module, which runs as an operation.
    fn is_dsp(&self, v: usize) -> bool {
        self.nodes[v].descriptor.role.factory().is_some()
    }

    /// True when `from` carries stereo.
    fn is_stereo(&self, from: OutputRef) -> bool {
        self.widths.stereo_outputs.contains(&from)
    }

    /// How many copies of the module at `v` run.
    fn channels(&self, v: usize) -> usize {
        self.widths.voices[&self.ids[v]] * self.sides(v)
    }

    /// Number of independently processed stereo sides in one voice.
    fn sides(&self, v: usize) -> usize {
        if self.copied[v] { 2 } else { 1 }
    }

    /// Canonical channel index: two positions per voice, even for mono voices.
    fn copy_channel(&self, v: usize, copy: usize) -> usize {
        (copy / self.sides(v)) * 2 + copy % self.sides(v)
    }

    /// How many channels `from` carries.
    fn output_channels(&self, from: OutputRef) -> impl Iterator<Item = usize> {
        let width = self.widths.outputs.get(&from).copied().unwrap_or_default();
        (0..width.voices).flat_map(move |voice| (0..width.sides).map(move |side| voice * 2 + side))
    }

    /// The buffer that channel `ch` of a cable from `from` carries. A mono
    /// output carries the same buffer on both channels.
    fn channel_buffer(&self, from: OutputRef, ch: usize) -> usize {
        let width = self.widths.outputs.get(&from).copied().unwrap_or_default();
        let voice = if width.voices == 1 { 0 } else { ch / 2 };
        let ch = voice * 2 + if width.sides == 2 { ch % 2 } else { 0 };
        if ch >= 2 {
            return self.voice_buf[&(from, ch)];
        }
        let v = self.index(from.module);
        self.right_buf[v][from.port]
            .filter(|_| ch == 1)
            .unwrap_or(self.out_buf[v][from.port])
    }

    /// What `input` reads when no cable is plugged into it.
    fn default_of(&self, input: InputRef) -> PortDefault {
        self.nodes[self.index(input.module)]
            .descriptor
            .inputs
            .get(input.port)
            .map_or(PortDefault::Value(0.0), |port| port.default)
    }
}

/// Compiles the graph. `max_block` is the buffer length. `probes` are output
/// ports to read for telemetry; probes on unknown modules or ports are
/// skipped. `sample_rate` sets the base-value smoother for modulated parameters.
/// Nothing fades: see [`compile_with_fades`].
#[cfg(test)]
pub(crate) fn compile(
    graph: &Graph,
    probes: &BTreeMap<ProbeId, (ProbeTarget, ProbeKind)>,
    pairs: &BTreeMap<ProbeId, PairProbe>,
    midi_synced: &BTreeMap<MidiMappingId, u32>,
    sample_rate: f32,
    max_block: usize,
) -> (Schedule, CompileReport) {
    let (schedule, report, _) = compile_with_fades(
        graph,
        (probes, pairs, midi_synced),
        sample_rate,
        max_block,
        Fades::default(),
    );
    (schedule, report)
}

/// What the engine reports on besides the audio: probes, pairs, and the
/// MIDI mappings with their synced values.
pub(crate) type Watched<'a> = (
    &'a BTreeMap<ProbeId, (ProbeTarget, ProbeKind)>,
    &'a BTreeMap<ProbeId, PairProbe>,
    &'a BTreeMap<MidiMappingId, u32>,
);

/// What the compiler needs to know about the last schedule to fade the
/// changes since (live patching spec, rule 9).
#[derive(Default)]
pub(crate) struct Fades<'a> {
    /// What the last schedule was compiled from. `None` for the first
    /// schedule after a load or a new engine, which fades nothing.
    pub previous: Option<&'a Wiring>,
    /// Fades that may still run in the engine.
    pub carried: &'a [FadeKey],
    /// Swap fades that are leaving and have finished.
    pub done: BTreeSet<ModuleId>,
}

/// [`compile`], fading what changed since `fades.previous`. Also returns
/// the new schedule's [`Wiring`], for the next compile.
pub(crate) fn compile_with_fades(
    graph: &Graph,
    (probes, pairs, midi_synced): Watched,
    sample_rate: f32,
    max_block: usize,
    fades: Fades,
) -> (Schedule, CompileReport, Wiring) {
    let mut buffers = Buffers::default();
    let layout = Layout::new(graph, &mut buffers);
    let compiled = compile_assignments(&layout);
    let length = crate::cable_fade::fade_frames(sample_rate);
    let fade_plan = match fades.previous {
        Some(previous) => FadePlan::new(previous, &layout, &compiled, fades.carried, &fades.done, length),
        None => FadePlan::none(length),
    };

    // 2. SCCs. Cables and assignments are both edges.
    let (succ, self_loop) = successors(&layout, &compiled);
    let mut sccs = tarjan(&succ);
    // Tarjan emits SCCs in reverse topological order.
    sccs.reverse();
    // A pair keeps its modules scheduled, as any probe does.
    let probed: BTreeSet<ModuleId> = probes
        .values()
        .filter_map(|(target, _)| target.output())
        .map(|from| from.module)
        .chain(pairs.values().flat_map(|pair| pair.modules()))
        .collect();
    let pairs: BTreeMap<ProbeId, (PairProbe, bool)> = pairs
        .iter()
        .map(|(&id, &pair)| {
            let y_empty = match pair {
                PairProbe::Ports { y_input, .. } => y_input.is_some_and(|input| graph.source_of(input).is_none()),
                PairProbe::State(_) => false,
            };
            (id, (pair, y_empty))
        })
        .collect();
    let modulated: BTreeSet<usize> = compiled.iter().map(|a| a.target_node).collect();
    let live = reaches_a_root(&layout.nodes, &succ, |v| {
        probed.contains(&layout.ids[v]) || modulated.contains(&v)
    });

    // 3 and 4. Steps, and the delays that break feedback loops.
    let mut plan = Plan::new(&layout, &compiled, &sccs, &self_loop, &live, &mut buffers);
    // 5 and 6. Fills, downmixes, and defaults.
    let mut inputs = Inputs::new(&layout, &compiled, &plan, &live, &fade_plan, &mut buffers);
    // A probe on a transport phase keeps its buffer, so the engine fills it.
    inputs.keep_probed(probes.values().map(|&(target, _)| target), &mut buffers);

    let mut report = CompileReport {
        modules: layout.ids.len(),
        unused_scales: (0..layout.ids.len())
            .filter(|&v| layout.nodes[v].descriptor.role.is_scale() && layout.scale.as_ref().is_some_and(|s| s.v != v))
            .map(|v| layout.ids[v])
            .collect(),
        skipped: (0..layout.ids.len())
            .filter(|&v| !live[v])
            .map(|v| layout.ids[v])
            .collect(),
        loops: std::mem::take(&mut plan.loops),
        without_live_value: 0,
        per_channel: layout.widths.per_channel.clone(),
        stereo_outputs: layout.widths.stereo_outputs.clone(),
        widths: layout.widths.outputs.clone(),
        cable_fades: 0,
    };
    let (schedule, fresh) = Builder::new(
        &layout,
        &plan,
        &inputs,
        (&compiled, &fade_plan, &live),
        buffers,
        max_block,
        sample_rate,
    )
    .finish(probes, &pairs, midi_synced);
    report.cable_fades = fresh;
    let wiring = Wiring::of(&layout, &schedule.reads);
    (schedule, report, wiring)
}

#[cfg(test)]
mod tests;
