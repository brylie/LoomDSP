//! The editable patch graph, owned by the control thread.

use crate::descriptor::{ModuleDescriptor, ModuleRole, ParamRange, ParamSpec, Polarity};
use crate::midi_map::{MidiControl, MidiMapping, MidiMappingId};
use std::collections::BTreeMap;
use std::fmt;

/// Patch data for a module this build cannot identify.
///
/// Port and parameter names are owned on the control thread. The audio
/// thread sees only the compiled buffers and a silent module instance.
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownModule {
    /// Original versioned module kind.
    pub kind: String,
    /// Original parameter values, preserved even when they are defaults.
    pub params: BTreeMap<String, crate::SavedValue>,
    /// Original selected ranges, preserved without interpretation.
    pub ranges: BTreeMap<String, (f32, f32)>,
    /// Original data by slot name, as the patch's own text. Nothing here
    /// reads it.
    pub data: BTreeMap<String, crate::RawData>,
    /// Inputs named by cables, in first-seen order.
    pub inputs: Vec<String>,
    /// Outputs named by cables or assignments, in first-seen order.
    pub outputs: Vec<String>,
    /// Parameter names referenced by values, assignments, or MIDI mappings.
    pub parameters: Vec<String>,
}

impl UnknownModule {
    /// Checks that the engine can address every input in its cable mask.
    pub fn check_inputs(&self) -> Result<(), crate::KudelmaError> {
        if self.inputs.len() > 64 {
            return Err(crate::KudelmaError::InvalidDescriptor {
                id: self.kind.clone(),
                reason: "more than 64 inputs".into(),
            });
        }
        Ok(())
    }

    /// The shared execution descriptor for a placeholder.
    pub fn descriptor() -> &'static ModuleDescriptor {
        &UNKNOWN_DESCRIPTOR
    }
}

/// Silent engine instance shared by all unknown module kinds.
struct UnknownDsp;

impl crate::Module for UnknownDsp {
    fn process(&mut self, _ctx: &crate::ProcessContext<'_>, io: &mut crate::PortIo<'_>) {
        for index in 0..io.output_count() {
            io.output(index).fill(0.0);
        }
    }
}

/// Creates the stateless audio-thread half of a placeholder.
fn unknown_factory(_: &crate::ModuleConfig) -> Box<dyn crate::Module> {
    Box::new(UnknownDsp)
}

/// The shared execution descriptor; original names live in [`UnknownModule`].
pub(crate) static UNKNOWN_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.internal.unknown",
    version: 1,
    name: "Unknown module",
    category: "Unknown",
    family: crate::Family::Interface,
    description: "This version does not have this module.",
    inputs: &[],
    outputs: &[],
    params: &[],
    role: ModuleRole::Dsp(unknown_factory),
    panel: crate::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// Stable identifier of a module in a patch. Saved in patch files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleId(pub u32);

impl ModuleId {
    /// The largest ID a module may have. `u32::MAX` is kept to mean "no
    /// module" in the display table, and the next free ID must still fit
    /// after the largest one (#44).
    pub const MAX: ModuleId = ModuleId(u32::MAX - 1);
}

impl fmt::Display for ModuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// An output port: module plus output index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OutputRef {
    /// The module.
    pub module: ModuleId,
    /// Output index.
    pub port: usize,
}

/// An input port: module plus input index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InputRef {
    /// The module.
    pub module: ModuleId,
    /// Input index.
    pub port: usize,
}

/// Stable identifier of one modulation assignment. Saved only for the
/// session: patch files identify an assignment by its source and target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssignmentId(pub u32);

impl fmt::Display for AssignmentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// One modulation assignment: an output moving a parameter, without a cable.
///
/// Spec: `docs/design/modulation.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assignment {
    /// The output that drives the parameter.
    pub source: OutputRef,
    /// The module whose parameter is moved.
    pub target: ModuleId,
    /// Parameter index on [`Self::target`].
    pub param: usize,
    /// Share of the control's full range, from -1 to 1.
    pub depth: f32,
    /// Forces a polarity. `None` follows the source output.
    pub polarity: Option<Polarity>,
    /// False skips this assignment without removing the scheduling edge.
    pub enabled: bool,
}

/// A module in the graph.
#[derive(Debug, Clone)]
pub struct Node {
    /// The module type.
    pub descriptor: &'static ModuleDescriptor,
    /// Original data for an unknown module, if this node is a placeholder.
    pub unknown: Option<UnknownModule>,
    /// The user's name for this module, kept exactly as written. `None` for
    /// no label. Control thread data: the engine never reads it
    /// (clipboard.md, rule 9).
    pub label: Option<String>,
    /// Current parameter values, one per [`ModuleDescriptor::params`].
    pub params: Vec<f32>,
    /// Current data, one value per [`ModuleDescriptor::data`] slot.
    pub(crate) data: Vec<crate::SlotData>,
    /// Data in the patch that this build does not know, by slot name, as the
    /// patch's own text. Kept to be written back, and never read here.
    pub raw_data: BTreeMap<String, crate::RawData>,
    /// Engine slot holding the instance. `None` for engine-handled roles.
    pub(crate) slot: Option<usize>,
    /// The selected control range of each parameter, or `None` for one that
    /// offers no ranges (`docs/design/control-ranges.md`).
    pub(crate) ranges: Vec<Option<ParamRange>>,
    /// The range MIDI sweeps for each parameter, inside its selected range:
    /// a sub-patch surface's exposed range, or `None` (sub-patches.md,
    /// Exposing). Set by the owner of the graph with
    /// [`Controller::set_limits`](crate::Controller::set_limits) and never
    /// saved, because the patch file holds the range on the surface. Any
    /// path that creates an instance must end in a call that sets the
    /// limits again (in `kudelma-patch`, `Hierarchy::sync` or `Flat::apply_to`),
    /// or its parameters get none.
    pub(crate) limits: Vec<Option<ParamRange>>,
    /// Extra engine slots keyed by zero-based voice and stereo side.
    /// The original instance is (0, 0); the controller prepares the rest.
    pub(crate) copy_slots: BTreeMap<(usize, usize), usize>,
    /// The level of the patch the module is on: the ids of the instances
    /// it is inside, from the top. Empty at the top level. A named link
    /// joins a Send and a Receive of one scope only (ADR-0083). Set with
    /// [`Controller::set_scope`](crate::Controller::set_scope).
    pub(crate) scope: Vec<u32>,
}

impl crate::ModuleNames for Node {
    fn descriptor(&self) -> &'static ModuleDescriptor {
        self.descriptor
    }

    fn unknown(&self) -> Option<&UnknownModule> {
        self.unknown.as_ref()
    }
}

impl Node {
    /// True when the module follows the patch's active scale: its Patch or
    /// Own setting (TR-08) is Patch. The compiler then runs it after the
    /// Scale and Tuning module (the follow edge, scale-and-tuning.md).
    pub fn follows_patch_scale(&self) -> bool {
        self.descriptor
            .params
            .iter()
            .zip(&self.params)
            .any(|(spec, &value)| spec.follows_patch_scale(value))
    }

    /// Parameter view for a UI choice control, including count filtering.
    pub fn control_spec(&self, index: usize) -> Option<ParamSpec> {
        let spec = self.descriptor.control_spec(index, &self.params)?;
        Some(match self.range(index) {
            Some(range) => spec.in_range(range),
            None => spec,
        })
    }

    /// A node with default parameter values and default ranges.
    pub(crate) fn new(descriptor: &'static ModuleDescriptor, slot: Option<usize>) -> Self {
        Self {
            descriptor,
            unknown: None,
            label: None,
            params: descriptor.default_params(),
            data: vec![crate::SlotData::Empty; descriptor.data.len()],
            raw_data: BTreeMap::new(),
            slot,
            copy_slots: BTreeMap::new(),
            scope: Vec::new(),
            ranges: descriptor.params.iter().map(ParamSpec::default_range).collect(),
            limits: vec![None; descriptor.params.len()],
        }
    }

    /// The data in slot `index`, if the module declares one.
    pub fn data(&self, index: usize) -> Option<&crate::SlotData> {
        self.data.get(index)
    }

    /// The level of the patch the module is on (ADR-0083): the ids of the
    /// instances it is inside. Empty at the top level.
    pub fn scope(&self) -> &[u32] {
        &self.scope
    }

    /// The name of a Send or a Receive: its name slot's text, or the text
    /// its descriptor declares while the slot is at its default. `None`
    /// for another module, and for an empty name (ADR-0083).
    pub fn link_name(&self) -> Option<&str> {
        self.descriptor.role.link()?;
        let spec = self.descriptor.data.first()?;
        let name = match self.data.first() {
            Some(crate::SlotData::Text(text)) => text,
            _ => match spec.default {
                crate::DataDefault::Text(text) => text,
                _ => "",
            },
        };
        (!name.is_empty()).then_some(name)
    }

    /// Every slot's current data, in the descriptor's order.
    pub fn all_data(&self) -> &[crate::SlotData] {
        &self.data
    }

    /// The selected control range of parameter `index`, if it offers ranges.
    pub fn range(&self, index: usize) -> Option<ParamRange> {
        self.ranges.get(index).copied().flatten()
    }

    /// Parameter `index` as its control maps it: with this node's dB span
    /// ([`ModuleDescriptor::spec_at`]), and limited to the selected range,
    /// if it has one (control-ranges.md, rule 4). `None` if there is no
    /// such parameter.
    pub fn spec(&self, index: usize) -> Option<ParamSpec> {
        self.spec_held(index, &self.params)
    }

    /// Parameter `index` as [`Node::spec`] gives it, at `values` in place of
    /// the held ones: for a group of changes that sets a choice and a value
    /// whose bounds follow it together, as a patch load does (ADR-0095).
    pub fn spec_held(&self, index: usize, values: &[f32]) -> Option<ParamSpec> {
        let spec = self.descriptor.spec_at(index, values)?;
        Some(match self.range(index) {
            Some(range) => spec.in_range(range),
            None => spec,
        })
    }

    /// The range MIDI sweeps on parameter `index`, if a sub-patch surface
    /// narrows it. See [`Node::midi_spec`].
    pub fn limit(&self, index: usize) -> Option<ParamRange> {
        self.limits.get(index).copied().flatten()
    }

    /// Parameter `index` as a MIDI mapping sweeps it: [`Node::spec`],
    /// narrowed to the [`Node::limit`] when there is one, so hardware sweeps
    /// what the surface control spans (sub-patches.md, Exposing). The
    /// overlap of the two ranges is used; when they do not overlap the
    /// limit wins, because the file saves the value clamped to it. Knobs and
    /// modulation read [`Node::spec`], never this.
    pub fn midi_spec(&self, index: usize) -> Option<ParamSpec> {
        let spec = self.spec(index)?;
        Some(match self.limit(index) {
            Some(limit) => {
                let overlap = ParamRange::new(spec.min.max(limit.min), spec.max.min(limit.max));
                spec.in_range(if overlap.min < overlap.max { overlap } else { limit })
            }
            None => spec,
        })
    }

    /// True for modules the engine runs itself (unit delay, audio output).
    pub fn is_intrinsic(&self) -> bool {
        self.descriptor.role.factory().is_none()
    }
}

/// Modules, cables, modulation assignments, and MIDI mappings. Each input has
/// at most one cable.
#[derive(Debug, Default, Clone)]
pub struct Graph {
    pub(crate) nodes: BTreeMap<ModuleId, Node>,
    /// Cables, keyed by the input they feed.
    pub(crate) cables: BTreeMap<InputRef, OutputRef>,
    /// Modulation assignments, in id order. That order is the order their
    /// depths are added.
    pub(crate) assignments: BTreeMap<AssignmentId, Assignment>,
    /// MIDI mappings. A parameter has at most one, and so does a control.
    pub(crate) midi_mappings: BTreeMap<MidiMappingId, MidiMapping>,
    /// For a mapped parameter, the parameters that take every value its
    /// mapping sets: the same parameter of each copy of a stacked sub-patch
    /// (sub-patches.md, Copies in the editor; ADR-0040). Set by
    /// [`Controller::set_midi_followers`](crate::Controller::set_midi_followers).
    pub(crate) midi_followers: BTreeMap<(ModuleId, usize), Vec<(ModuleId, usize)>>,
}

impl Graph {
    /// The Scale and Tuning module that gives the patch its tables: the one
    /// with the lowest ID, as for the Transport. Any other is not used
    /// (`docs/design/scale-and-tuning.md`, More than one).
    pub fn scale_module(&self) -> Option<ModuleId> {
        self.nodes
            .iter()
            .find(|(_, node)| node.descriptor.role.is_scale())
            .map(|(&id, _)| id)
    }

    /// The patch's tuning and scales, from the stored values of its
    /// [`Self::scale_module`], or [`ScaleTables::DEFAULT`](crate::ScaleTables::DEFAULT)
    /// when it has none. Builds them, so it is for the control thread.
    pub fn scale_tables(&self) -> crate::ScaleTables {
        let node = self.scale_module().and_then(|id| self.nodes.get(&id));
        node.and_then(|node| {
            let (_, build) = node.descriptor.role.scale()?;
            Some(build(&node.params, &node.data))
        })
        .unwrap_or_default()
    }

    /// The parameters that follow the mapping on `module`'s parameter
    /// `param`, or none.
    pub fn midi_followers(&self, module: ModuleId, param: usize) -> &[(ModuleId, usize)] {
        self.midi_followers.get(&(module, param)).map_or(&[], Vec::as_slice)
    }

    /// All modules, sorted by ID.
    pub fn nodes(&self) -> impl Iterator<Item = (ModuleId, &Node)> {
        self.nodes.iter().map(|(id, node)| (*id, node))
    }

    /// One module.
    pub fn node(&self, id: ModuleId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// All cables as `(from, to)`, sorted by input.
    pub fn cables(&self) -> impl Iterator<Item = (OutputRef, InputRef)> + '_ {
        self.cables.iter().map(|(to, from)| (*from, *to))
    }

    /// The cable feeding an input, if any.
    pub fn source_of(&self, input: InputRef) -> Option<OutputRef> {
        self.cables.get(&input).copied()
    }

    /// All modulation assignments, sorted by id.
    pub fn assignments(&self) -> impl Iterator<Item = (AssignmentId, &Assignment)> {
        self.assignments.iter().map(|(id, assignment)| (*id, assignment))
    }

    /// One modulation assignment.
    pub fn assignment(&self, id: AssignmentId) -> Option<&Assignment> {
        self.assignments.get(&id)
    }

    /// All MIDI mappings, sorted by id.
    pub fn midi_mappings(&self) -> impl Iterator<Item = (MidiMappingId, &MidiMapping)> {
        self.midi_mappings.iter().map(|(id, mapping)| (*id, mapping))
    }

    /// The MIDI mapping on a parameter, if any.
    pub fn midi_mapping_of(&self, module: ModuleId, param: usize) -> Option<(MidiMappingId, &MidiMapping)> {
        self.midi_mappings()
            .find(|(_, mapping)| mapping.target == module && mapping.param == param)
    }

    /// The MIDI mapping on a hardware control, if any.
    pub fn midi_mapping_on(&self, control: MidiControl) -> Option<(MidiMappingId, &MidiMapping)> {
        self.midi_mappings().find(|(_, mapping)| mapping.control == control)
    }

    /// Number of modules.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// True when there are no modules.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}
