use super::*;
use crate::descriptor::{Panel, PortDefault, PortSpec};
use crate::signal::SignalType;

const fn port(name: &'static str, signal: SignalType, channels: Channels) -> PortSpec {
    PortSpec {
        name,
        label: name,
        signal,
        description: "A test port.",
        default: PortDefault::Value(0.0),
        range: crate::PortRange::Signal,
        channels,
    }
}

struct Silent;

impl crate::Module for Silent {
    fn process(&mut self, _: &crate::ProcessContext<'_>, _: &mut crate::PortIo<'_>) {}
}

macro_rules! descriptor {
    ($id:literal, $role:expr, $inputs:expr, $outputs:expr) => {
        ModuleDescriptor {
            id: $id,
            version: 1,
            name: $id,
            category: "Test",
            family: crate::Family::Interface,
            description: "",
            inputs: $inputs,
            outputs: $outputs,
            params: &[],
            role: $role,
            panel: Panel::EMPTY,
            displays: &[],
            data: &[],
            roles: &[],
        }
    };
}

const DSP: ModuleRole = ModuleRole::Dsp(|_| Box::new(Silent));

/// Makes stereo, like Join.
static SOURCE: ModuleDescriptor = descriptor!(
    "test.stereo-source",
    DSP,
    &[],
    &[port("out", SignalType::Audio, Channels::Stereo)]
);
/// A mono source, like an LFO.
static LFO: ModuleDescriptor = descriptor!(
    "test.lfo",
    DSP,
    &[],
    &[port("out", SignalType::Modulation, Channels::PerChannel)]
);
/// Audio in, a cutoff that downmixes, audio out.
static FILTER: ModuleDescriptor = descriptor!(
    "test.filter",
    DSP,
    &[
        port("in", SignalType::Audio, Channels::PerChannel),
        port("cutoff", SignalType::Pitch, Channels::Downmix),
    ],
    &[port("out", SignalType::Audio, Channels::PerChannel)]
);
/// Two audio inputs, one output.
static MIXER: ModuleDescriptor = descriptor!(
    "test.mixer",
    DSP,
    &[
        port("a", SignalType::Audio, Channels::PerChannel),
        port("b", SignalType::Audio, Channels::PerChannel),
    ],
    &[port("out", SignalType::Audio, Channels::PerChannel)]
);
static DELAY: ModuleDescriptor = descriptor!(
    "test.delay1",
    ModuleRole::UnitDelay,
    &[port("in", SignalType::Audio, Channels::PerChannel)],
    &[port("out", SignalType::Audio, Channels::PerChannel)]
);
/// Handles stereo itself, like a stereo reverb.
static WIDE: ModuleDescriptor = descriptor!(
    "test.wide",
    DSP,
    &[port("in", SignalType::Audio, Channels::Stereo)],
    &[port("out", SignalType::Audio, Channels::Stereo)]
);
static OUT: ModuleDescriptor = descriptor!(
    "test.out",
    ModuleRole::AudioOutput(None),
    &[port("in", SignalType::Audio, Channels::Stereo)],
    &[]
);

fn add(graph: &mut Graph, id: u32, descriptor: &'static ModuleDescriptor) -> ModuleId {
    let id = ModuleId(id);
    graph.nodes.insert(
        id,
        crate::Node {
            descriptor,
            unknown: None,
            label: None,
            params: Vec::new(),
            data: Vec::new(),
            raw_data: BTreeMap::new(),
            slot: matches!(descriptor.role, ModuleRole::Dsp(_)).then_some(id.0 as usize),
            ranges: Vec::new(),
            limits: Vec::new(),
            // Distinct from every left slot, for graphs that compile.
            copy_slots: if matches!(descriptor.role, ModuleRole::Dsp(_)) {
                BTreeMap::from([((0, 1), id.0 as usize + 100_000)])
            } else {
                BTreeMap::new()
            },
            scope: Vec::new(),
        },
    );
    id
}

fn cable(graph: &mut Graph, from: ModuleId, to: ModuleId, input: usize) {
    graph.cables.insert(
        InputRef {
            module: to,
            port: input,
        },
        OutputRef { module: from, port: 0 },
    );
}

fn out(module: ModuleId) -> OutputRef {
    OutputRef { module, port: 0 }
}

#[test]
fn a_patch_without_a_stereo_source_is_all_mono() {
    let mut graph = Graph::default();
    let lfo = add(&mut graph, 1, &LFO);
    let filter = add(&mut graph, 2, &FILTER);
    let mixer = add(&mut graph, 3, &MIXER);
    let output = add(&mut graph, 4, &OUT);
    cable(&mut graph, lfo, filter, 1);
    cable(&mut graph, lfo, mixer, 0);
    cable(&mut graph, filter, mixer, 1);
    cable(&mut graph, mixer, output, 0);
    let widths = infer(&graph);
    assert!(widths.per_channel.is_empty());
    assert!(widths.stereo_outputs.is_empty());
    assert_eq!(widths.visited, 0);
}

#[test]
fn stereo_spreads_through_per_channel_inputs() {
    let mut graph = Graph::default();
    let source = add(&mut graph, 1, &SOURCE);
    let first = add(&mut graph, 2, &FILTER);
    let second = add(&mut graph, 3, &FILTER);
    let lfo = add(&mut graph, 4, &LFO);
    let output = add(&mut graph, 5, &OUT);
    cable(&mut graph, source, first, 0);
    cable(&mut graph, first, second, 0);
    cable(&mut graph, lfo, second, 1);
    cable(&mut graph, second, output, 0);
    let widths = infer(&graph);
    assert_eq!(widths.per_channel, BTreeSet::from([first, second]));
    assert_eq!(
        widths.stereo_outputs,
        BTreeSet::from([out(source), out(first), out(second)])
    );
}

#[test]
fn a_mono_input_on_a_copied_module_does_not_change_its_source() {
    let mut graph = Graph::default();
    let source = add(&mut graph, 1, &SOURCE);
    let lfo = add(&mut graph, 2, &LFO);
    let mixer = add(&mut graph, 3, &MIXER);
    cable(&mut graph, source, mixer, 0);
    cable(&mut graph, lfo, mixer, 1);
    let widths = infer(&graph);
    assert_eq!(widths.per_channel, BTreeSet::from([mixer]));
    assert!(!widths.stereo_outputs.contains(&out(lfo)));
}

#[test]
fn a_downmix_input_does_not_copy_its_module() {
    let mut graph = Graph::default();
    let source = add(&mut graph, 1, &SOURCE);
    let filter = add(&mut graph, 2, &FILTER);
    cable(&mut graph, source, filter, 1);
    let widths = infer(&graph);
    assert!(widths.per_channel.is_empty());
    assert_eq!(widths.stereo_outputs, BTreeSet::from([out(source)]));
}

#[test]
fn modules_that_handle_stereo_themselves_are_never_copied() {
    let mut graph = Graph::default();
    let source = add(&mut graph, 1, &SOURCE);
    let wide = add(&mut graph, 2, &WIDE);
    let lfo = add(&mut graph, 3, &LFO);
    let mono_fed = add(&mut graph, 4, &WIDE);
    let output = add(&mut graph, 5, &OUT);
    cable(&mut graph, source, wide, 0);
    cable(&mut graph, lfo, mono_fed, 0);
    cable(&mut graph, wide, output, 0);
    let widths = infer(&graph);
    assert!(widths.per_channel.is_empty());
    // A `Stereo` output is stereo whatever feeds the module.
    assert_eq!(
        widths.stereo_outputs,
        BTreeSet::from([out(source), out(wide), out(mono_fed)])
    );
}

/// mixer.a <- delay <- filter <- mixer: a loop through `PerChannel` inputs.
fn audio_loop(graph: &mut Graph) -> [ModuleId; 3] {
    let mixer = add(graph, 10, &MIXER);
    let filter = add(graph, 11, &FILTER);
    let delay = add(graph, 12, &DELAY);
    cable(graph, mixer, filter, 0);
    cable(graph, filter, delay, 0);
    cable(graph, delay, mixer, 0);
    [mixer, filter, delay]
}

#[test]
fn a_loop_that_no_stereo_enters_stays_mono() {
    let mut graph = Graph::default();
    let [mixer, ..] = audio_loop(&mut graph);
    let lfo = add(&mut graph, 1, &LFO);
    cable(&mut graph, lfo, mixer, 1);
    let widths = infer(&graph);
    assert!(widths.per_channel.is_empty());
    assert!(widths.stereo_outputs.is_empty());
}

#[test]
fn stereo_into_a_per_channel_input_makes_the_whole_loop_stereo() {
    let mut graph = Graph::default();
    let [mixer, filter, delay] = audio_loop(&mut graph);
    let source = add(&mut graph, 1, &SOURCE);
    cable(&mut graph, source, mixer, 1);
    let widths = infer(&graph);
    assert_eq!(widths.per_channel, BTreeSet::from([mixer, filter, delay]));
    assert_eq!(
        widths.stereo_outputs,
        BTreeSet::from([out(source), out(mixer), out(filter), out(delay)])
    );
    assert_eq!(widths.visited, 4);
}

#[test]
fn stereo_only_into_a_downmix_input_leaves_the_loop_mono() {
    let mut graph = Graph::default();
    let [_, filter, _] = audio_loop(&mut graph);
    let source = add(&mut graph, 1, &SOURCE);
    cable(&mut graph, source, filter, 1);
    let widths = infer(&graph);
    assert!(widths.per_channel.is_empty());
    assert_eq!(widths.stereo_outputs, BTreeSet::from([out(source)]));
}

#[test]
fn each_module_is_handled_at_most_once() {
    // A long chain whose IDs run against the signal, so a pass in ID
    // order would move stereo forward one module per pass.
    const LENGTH: u32 = 500;
    let mut graph = Graph::default();
    let source = add(&mut graph, LENGTH + 1, &SOURCE);
    let mut previous = source;
    for id in (1..=LENGTH).rev() {
        let filter = add(&mut graph, id, &FILTER);
        cable(&mut graph, previous, filter, 0);
        previous = filter;
    }
    let widths = infer(&graph);
    assert_eq!(widths.per_channel.len(), LENGTH as usize);
    assert_eq!(widths.visited, LENGTH as usize + 1);
}

#[test]
fn the_compile_report_lists_the_widths() {
    let mut graph = Graph::default();
    let source = add(&mut graph, 1, &SOURCE);
    let filter = add(&mut graph, 2, &FILTER);
    let lfo = add(&mut graph, 3, &LFO);
    cable(&mut graph, source, filter, 0);
    cable(&mut graph, lfo, filter, 1);
    let report = crate::compile::compile(
        &graph,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        48_000.0,
        64,
    )
    .1;
    assert_eq!(report.width(out(filter)), Width::STEREO);
    assert_eq!(report.width(out(lfo)), Width::MONO);
    assert!(report.runs_per_channel(filter));
    assert!(!report.runs_per_channel(lfo));
}
