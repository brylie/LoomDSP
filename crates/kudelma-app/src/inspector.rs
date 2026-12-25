//! The inspector: what it shows for the selection, as plain data. The
//! runtime's panel draws it (`panel.rs`, `panel/rows.rs`; plan 3.2, row
//! 4d), and [`crate::App::ui_snapshot`] reads the same model, so a test of
//! the snapshot checks what the user sees.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use crate::modulation::{self, PolarityChoice};
use crate::{App, param};
use kudelma_core::{
    AssignmentId, MidiEncoding, MidiMappingOptions, MidiMode, ModuleDescriptor, ModuleId, OutputRef, ParamSpec,
    SlotData,
};
use kudelma_modules::sample;
use kudelma_patch::{ItemKind, ItemRef};
use kudelma_ui_core::UiId;
use serde::Serialize;

pub(crate) mod access;
pub(crate) mod chooser;
pub(crate) mod exposure;
pub(crate) mod ids;
pub(crate) mod panel;
mod pick_list;

pub use pick_list::PickList;

/// What the inspector's controls send. The control channel sends the two that
/// set a parameter too.
#[derive(Debug, Clone)]
pub(crate) enum Message {
    /// A slider moved to a position from 0 to 1.
    Param { module: u32, index: usize, position: f32 },
    /// An exact parameter value, in the parameter's units, sent as a knob
    /// turn is. The control channel's `set` with a `value` uses it, so the
    /// stored number is the one sent and not a round trip through a position.
    ParamValue { module: u32, index: usize, value: f32 },
    /// Text typed in a value field (panel-widgets.md, Typing a value).
    ValueText { module: u32, index: usize, text: String },
    /// A value box asked to be typed in: `start` is the character a key
    /// typed on it, or `None` for Enter or a still click, which open it
    /// holding its value.
    ValueOpen {
        module: u32,
        index: usize,
        start: Option<String>,
    },
    /// Enter in a value field.
    ValueSubmit { module: u32, index: usize },
    /// A modulation card's depth box asked to be typed in, as `ValueOpen`
    /// for a value: starting with `start`, or holding the depth.
    DepthOpen { id: AssignmentId, start: Option<String> },
    /// The text in a card's open depth box, as typed.
    DepthText { id: AssignmentId, text: String },
    /// Enter in a card's open depth box.
    DepthSubmit { id: AssignmentId },
    /// Escape with a draft in a value field: it is dropped.
    ValueDraftClear,
    /// A choice name was picked: value `min + choice` of the parameter, as one
    /// undo step (panels.md, Choice names).
    Choice { module: u32, index: usize, choice: usize },
    /// A range was picked in a parameter's **Range** selector: index `range`
    /// of the ranges it offers (`docs/design/control-ranges.md`).
    Range { module: u32, index: usize, range: usize },
    /// A line under **Drives** selects its target module.
    SelectModule(u32),
    /// Edit a placeholder label without changing the patch yet.
    UnknownLabelDraft { module: u32, value: String },
    /// Apply the placeholder label as one undo step.
    UnknownLabelApply { module: u32 },
    /// Edit the text in slot `index` without changing the patch yet.
    TextDraft { module: u32, index: usize, value: String },
    /// Apply the typed text as one undo step (module-data.md, Text).
    TextApply { module: u32, index: usize },
    /// The eligible parameter currently under an output drag.
    DropRow(Option<(u32, usize)>),
    /// Puts a parameter on the enclosing sub-patch's surface: parameter
    /// `index` of module `module`, or the `index`th surface item of the
    /// sub-patch tile `module`, exposed one level further out
    /// (sub-patches.md, Exposing).
    Expose { module: u32, index: usize },
    /// Expose on a row under **Displays**: puts the display `item` of the
    /// tile `module` on the enclosing sub-patch's surface.
    ExposeDisplay { module: u32, item: ItemRef },
    /// Takes the `index`th surface item off the sub-patch tile `module`,
    /// and off every surface above that re-exposed it.
    Unexpose { module: u32, index: usize },
    /// Expose (when `expose`) or Unexpose on widget `widget` of tile
    /// `tile`, from its canvas menu: on the tile's own surface when `own`,
    /// else on the enclosing one (panels.md, Canvas context menu).
    WidgetExposure {
        tile: u32,
        widget: usize,
        own: bool,
        expose: bool,
    },
    /// Edit a sub-patch's name without changing the patch yet.
    SubPatchNameDraft { module: u32, value: String },
    /// Apply the sub-patch's name as one undo step.
    SubPatchNameApply { module: u32 },
    /// The runtime's slider for a parameter moved to `value`, taken from
    /// its position over the range the row shows (an exposed row's
    /// surface range, which can be narrower than the parameter's). The end
    /// of its gesture is `SliderReleased` (ui-layer.md, section 5, rule 16).
    Slid { module: u32, index: usize, value: f32 },
    /// The runtime's depth slider on a modulation's card moved, from -1 to
    /// 1.
    DepthSlid { id: AssignmentId, depth: f32 },
    /// The runtime's slider for a stack's spread moved, from 0 to 1
    /// (sub-patches.md, The editor for modes).
    SpreadSlid { tile: u32, name: String, amount: f32 },
    /// **Full** was picked in a parameter's **Range** select: the
    /// parameter's whole range (control-ranges.md; Brylie, 2026-11-25).
    FullRange { module: u32, index: usize },
}

/// What the inspector shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Inspector {
    /// Nothing selected: patch info, then help text.
    Patch(crate::patch_info::PatchRows),
    /// Several modules selected: how many.
    Several(usize),
    /// One item of the panel in Edit selected.
    PanelItem(crate::pane::edit::inspect::ItemRows),
    /// Several items of the panel in Edit selected: the line that counts
    /// them.
    PanelItems(String),
    /// One module selected.
    Module(ModuleRows),
    /// A missing module and its preserved, read-only data.
    Unknown(UnknownRows),
    /// A sub-patch tile: its name and ports (sub-patches.md, Editor model).
    SubPatch(SubPatchRows),
    /// A slot tile: its part, the parts it can swap to, and the part's
    /// parameters, the role's first (sub-patches.md, Slots).
    Slot(SlotRows),
    /// A Patch input or output tile inside a sub-patch.
    Port(PortRows),
    /// The selected module is gone. Nothing is shown.
    Empty,
}

/// The inspector's view of a sub-patch tile.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SubPatchRows {
    /// The tile's id.
    pub id: u32,
    /// The definition's name, or the name being typed for it.
    pub name: String,
    /// The authors credited on this definition, in order.
    pub authors: Vec<String>,
    /// The input ports, in order.
    pub inputs: Vec<String>,
    /// The output ports, in order.
    pub outputs: Vec<String>,
    /// One row per exposed parameter, in exposure order: the inner
    /// parameter's row, named by its surface name (sub-patches.md,
    /// Exposing). A select's Member control comes first.
    pub params: Vec<ExposedRow>,
    /// The mode (sub-patches.md, The editor for modes).
    pub mode: kudelma_patch::Mode,
    /// Layer and select: the members, in order.
    pub members: Vec<MemberRow>,
    /// Stack: the copy count, 1 to 16.
    pub copies: u32,
    /// Stack: stereo spread on.
    pub stereo_spread: bool,
    /// Stack: one spread row per exposed item.
    pub spread: Vec<SpreadRow>,
    /// The **Add modulation…** button and its chooser, for the surface's
    /// rows, when one takes a new assignment.
    pub add: Option<chooser::AddModulation>,
    /// **Displays**: the displays on the surface, in exposure order.
    pub displays: Vec<DisplayRow>,
    /// True with a meter on an output on the surface, which shows a **Reset
    /// clip** button.
    pub resets_clip: bool,
    /// What the tile says of the whole crossing grids on its surface, which
    /// it does not draw.
    pub grid_note: Option<String>,
}

/// A member of a layer or select, in the sub-patch inspector.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemberRow {
    /// The member tile's id.
    pub id: u32,
    /// Its name.
    pub name: String,
}

/// The spread of one exposed item of a stack, 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpreadRow {
    /// The exposed name.
    pub name: String,
    /// The amount, a share of the knob; 0 is not spread.
    pub amount: f32,
}

/// The inspector's view of a slot tile.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SlotRows {
    /// The tile's id.
    pub id: u32,
    /// The slot's name.
    pub name: String,
    /// The role's display name.
    pub role: String,
    /// The current part's name, or `None` for an empty slot.
    pub part: Option<String>,
    /// An empty slot's note, such as `No part. Passes its input through.
    /// Swap to choose one.`; `None` while it holds a part.
    pub note: Option<String>,
    /// The flat id of the part, whose rows the parameters are.
    pub part_id: Option<u32>,
    /// Every part the slot can take, the current one marked: the **Part**
    /// list. `No part` comes first, and is current for an empty slot
    /// (sub-patches.md, Empty slots).
    pub choices: Vec<crate::slots::SwapChoice>,
    /// The part's parameters that are the role's, as `(label, module, row)`:
    /// the module is the part for a module part, and the inner module an
    /// exposed item stands for on a sub-patch part, as the row's messages
    /// name it.
    pub role_params: Vec<(String, u32, ParamRow)>,
    /// The part's other parameters, under a heading with the part's name.
    pub other_params: Vec<(String, u32, ParamRow)>,
    /// The UI ID the part's rows are under: the slot's, then the part's
    /// key (sub-patches.md, Slots; ui-layer.md, section 4).
    #[serde(skip)]
    pub rows_id: Option<UiId>,
    /// The **Add modulation…** button and its chooser, for the part's
    /// rows, when one takes a new assignment.
    pub add: Option<chooser::AddModulation>,
    /// **Displays**: the part's displays, inside a sub-patch. They cannot be
    /// exposed, and each row's button says why.
    pub displays: Vec<DisplayRow>,
    /// True when the part has a meter on an output, which shows a **Reset
    /// clip** button.
    pub resets_clip: bool,
}

/// One row under **Displays**: a light, a readout, a meter, or a scope on
/// the tile, with its Expose buttons (panels.md, Exposing a display). A
/// display takes no focus on the canvas, so a player without a pointer
/// exposes it here.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayRow {
    /// The display's label, or the name it is exposed as on a sub-patch.
    pub label: String,
    /// What it shows.
    pub description: String,
    /// The Unexpose button for a sub-patch tile's own surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<ExposureRow>,
    /// The Expose or Unexpose button for the enclosing sub-patch, or for the
    /// front panel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposure: Option<ExposureRow>,
    /// True when the label's hover text ends with the drag tip, as on a
    /// parameter's row.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drag_tip: bool,
    /// The row's UI ID (`ids.rs`).
    #[serde(skip)]
    pub ui: UiId,
}

/// A surface item's row on a sub-patch tile's inspector.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExposedRow {
    /// The inner module whose parameter the row edits.
    pub module: u32,
    /// The surface name, shown in place of the parameter's label.
    pub label: String,
    /// The Unexpose button for this tile's own surface. The row's own
    /// `exposure` is for the enclosing sub-patch, or for the front panel.
    pub own: ExposureRow,
    /// The parameter's row, with the inner parameter's index.
    pub row: ParamRow,
    /// True for a select's Member control, which cannot be unexposed.
    pub member: bool,
    /// The name of the whole crossing grid the row is a part of, if any:
    /// the rows go under its heading, each showing only its crossing.
    pub grid: Option<String>,
}

/// What the Expose button calls the patch's own surface (panels.md, Adding
/// and removing).
const FRONT_PANEL_NAME: &str = "front panel";

/// What a button or a status line calls a sub-patch's surface: its name,
/// or "this sub-patch" where a patch file gave it none, so no button reads
/// "Expose on " with nothing after it.
pub(crate) fn surface_name(name: &str) -> String {
    if name.trim().is_empty() {
        "this sub-patch".to_string()
    } else {
        name.to_string()
    }
}

/// The Expose or Unexpose button on a parameter's or a display's row
/// (sub-patches.md, Exposing). The button names the surface it acts on: "Expose on Voice",
/// or "as Cutoff" and "Unexpose on Voice".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExposureRow {
    /// The tile the message names: for Expose, the row's own tile (a
    /// module, or a sub-patch tile whose surface item is exposed further
    /// out); for Unexpose, the sub-patch tile or the front panel that holds
    /// the item.
    pub module: u32,
    /// The row's index on that tile: the parameter's index on a module, or
    /// the item's index on the sub-patch's surface.
    pub index: usize,
    /// The surface name it is exposed as, or `None` when it is not exposed.
    pub name: Option<String>,
    /// The name of the sub-patch whose surface the button acts on, or
    /// "front panel".
    pub surface: String,
    /// What Expose puts on the surface, on a display's row. `None` on a
    /// parameter's row, whose `index` says it.
    #[serde(skip)]
    pub display: Option<ItemRef>,
    /// Why the button is off, or `None` when it is on. An off button says
    /// this in its hover text and its accessible name, and the keys still
    /// reach it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<&'static str>,
}

impl ExposureRow {
    /// The pin's name for the row's `item`: "Show Cutoff on the panel" at
    /// the top, "Show Cutoff on Voice" inside a sub-patch, the same whether
    /// it is pressed or not, as a toggle's name is (visual-system.md, The
    /// inspector, Pins).
    pub(crate) fn pin_name(&self, item: &str) -> String {
        let surface = if self.surface == FRONT_PANEL_NAME {
            "the panel"
        } else {
            self.surface.as_str()
        };
        format!("Show {item} on {surface}")
    }

    /// The canvas menu's words for it: "Expose on Voice", "Unexpose on
    /// front panel".
    pub(crate) fn button_label(&self) -> String {
        let verb = if self.name.is_some() { "Unexpose" } else { "Expose" };
        format!("{verb} on {}", self.surface)
    }
}

/// The inspector's view of a port tile.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PortRows {
    /// The tile's id.
    pub id: u32,
    /// "Patch input" or "Patch output".
    pub direction: String,
    /// The port's name, which the sub-patch tile shows outside.
    pub name: String,
}

/// The inspector's view of a placeholder.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnknownRows {
    /// Module ID for removing a MIDI mapping.
    pub id: u32,
    /// Original module kind and version.
    pub kind: String,
    /// The saved label or its unapplied inspector draft.
    pub label: String,
    /// Saved parameter values: a number, or the name of a choice.
    pub params: Vec<(String, String)>,
    /// Existing modulation and MIDI links.
    pub links: Vec<UnknownLink>,
}

/// A preserved link and the action that removes it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UnknownLink {
    /// Modulation assignment touching the placeholder.
    Assignment { id: u32, text: String },
    /// MIDI mapping to a placeholder parameter.
    Midi { index: usize, text: String },
}

/// The inspector for one module.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModuleRows {
    pub id: u32,
    pub name: String,
    /// The family icon before the name, 16 px, decorative: the name's text
    /// and the description say the family (visual-system.md, Module
    /// families; round G, G27).
    pub icon: &'static str,
    /// The module's kind and ID, under its name.
    pub kind: String,
    pub description: &'static str,
    /// Input and output descriptions with their nominal ranges.
    pub ports: Vec<PortRow>,
    /// One row per parameter, in descriptor order. Empty shows "No
    /// parameters."
    pub params: Vec<ParamRow>,
    /// One row per data slot that holds audio, in descriptor order
    /// (module-data.md, Loading audio into a slot).
    pub buffers: Vec<BufferRow>,
    /// One row per data slot that holds an imported tuning, after the audio
    /// slots (scale-and-tuning.md, Import).
    pub tunings: Vec<TuningRow>,
    /// One row per text slot, after the tunings (module-data.md, Text).
    pub text_slots: Vec<TextRow>,
    /// Under the audio slots, the patch's audio files against their limit:
    /// `Patch audio: 3 MB of 10 MB`, also at 0 MB. `None` with no audio slot
    /// (module-data.md, Limits).
    pub patch_audio: Option<String>,
    /// **Drives**: one group per output that drives at least one
    /// assignment. Empty shows no **Drives** section.
    pub drives: Vec<DrivesGroup>,
    /// True for a module with a meter on an output, which shows a **Reset
    /// clip** button: a display takes no keyboard focus (panels.md, Meter
    /// widget).
    pub resets_clip: bool,
    /// True for a module whose face counts events, Divide's, which shows a
    /// **Reset counts** button: a Tab stop that Enter and Space press, the
    /// keyboard's way to the face's double-click (module-faces.md, Divide
    /// near zero).
    pub resets_counts: bool,
    /// The **Add modulation…** button and its chooser, when a parameter
    /// takes a new assignment.
    pub add: Option<chooser::AddModulation>,
    /// **Displays**: the module's displays, inside a sub-patch. Empty shows
    /// no **Displays** section.
    pub displays: Vec<DisplayRow>,
}

/// One audio slot of a module.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BufferRow {
    /// The slot's place in the descriptor.
    pub index: usize,
    /// Its name, which its UI ID is made from.
    pub name: &'static str,
    /// Its label.
    pub label: &'static str,
    /// What it is for, shown in hover text.
    pub description: &'static str,
    /// What it holds, as `1.20 s, stereo`, or what loads.
    pub text: String,
    /// True while audio the player picked loads: the button then does
    /// nothing.
    pub loading: bool,
    /// The Table and Frame length lists of a wavetable slot
    /// (`docs/design/wavetables.md`, In the inspector).
    pub table: Option<crate::audio_data::TableRow>,
}

/// One tuning slot of a module: what it holds, **Import Scala file**, and
/// **Clear** while it holds a tuning.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TuningRow {
    /// The slot's place in the descriptor.
    pub index: usize,
    /// Its name, which its UI ID is made from.
    pub name: &'static str,
    /// Its label.
    pub label: &'static str,
    /// What it is for, shown in hover text.
    pub description: &'static str,
    /// What it holds, as the row shows it: `None`, or the name, cut to fit,
    /// and `12 notes`, with the period when it is not an octave.
    pub text: String,
    /// The same with the whole name, for hover text and a screen reader.
    pub whole: String,
    /// Whether it holds a tuning, which **Clear** empties.
    pub holds: bool,
}

/// One text slot of a module: its field and **Apply**.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextRow {
    /// The slot's place in the descriptor.
    pub index: usize,
    /// Its name, which its UI ID is made from.
    pub name: &'static str,
    /// Its label.
    pub label: &'static str,
    /// What it is for, shown in hover text.
    pub description: &'static str,
    /// The text the field shows: the draft while one is typed, else the
    /// slot's text.
    pub text: String,
}

/// One port shown in the inspector.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PortRow {
    /// Whether the port is an input or an output.
    pub direction: &'static str,
    /// Human-readable port label.
    pub label: &'static str,
    /// Port description and nominal range, shown in hover text.
    pub description: String,
    /// Signal kind and nominal range, such as "audio, −1 to 1", shown on
    /// the port's line.
    pub details: String,
    /// Where it connects, in the canvas hover's words: "From Saw Out.",
    /// "To Multimode Filter In and Scope In.", or for an unpatched input what it reads,
    /// "Not connected, reads 0." (visual-system.md, The inspector).
    pub connects: String,
    /// Its jack, drawn first on its line as on the tile: its type's shape
    /// and colour, filled when patched and hollow when not.
    pub jack: JackView,
}

/// A port's jack as the inspector draws it (visual-system.md, The
/// inspector, Ports).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JackView {
    /// Its shape's name: `circle`, `diamond`, `pill`, `square`, or
    /// `phase_ring`.
    pub shape: &'static str,
    /// Filled when the port is patched.
    pub filled: bool,
    /// Its colour as `#RRGGBB`: its signal's, or Phase's tint on a raised
    /// fill.
    pub colour: String,
    /// The shape, for drawing.
    #[serde(skip)]
    pub kind: kudelma_style::JackShape,
    /// The colour it is drawn in, the one `colour` names, so what is
    /// painted and what the snapshot reports cannot differ.
    #[serde(skip)]
    pub paint: kudelma_ui_core::Color,
}

impl JackView {
    /// The jack of a port carrying `signal`, `patched` or not, on a panel
    /// fill, or a raised one when `raised`.
    pub(crate) fn new(signal: kudelma_core::SignalType, patched: bool, raised: bool) -> Self {
        let kind = crate::scene::signal_shape(signal);
        let paint = jack_colour(crate::scene::signal_role(signal), raised);
        Self {
            shape: jack_shape_name(kind),
            filled: patched,
            colour: crate::snapshot::colour_text(paint),
            kind,
            paint,
        }
    }
}

/// The name of a jack's shape, as the snapshot gives it.
fn jack_shape_name(shape: kudelma_style::JackShape) -> &'static str {
    match shape {
        kudelma_style::JackShape::Circle => "circle",
        kudelma_style::JackShape::Diamond => "diamond",
        kudelma_style::JackShape::Pill => "pill",
        kudelma_style::JackShape::Square => "square",
        kudelma_style::JackShape::PhaseRing => "phase_ring",
    }
}

/// A jack's colour in the inspector: its signal's, and on a raised fill
/// Phase's own tint, since the Phase colour is under 3:1 there; a role
/// colour under its floor takes its own tint, never another hue
/// (visual-system.md, The inspector, On a raised fill).
pub(crate) fn jack_colour(role: kudelma_style::SignalRole, raised: bool) -> kudelma_ui_core::Color {
    let style = crate::canvas::canvas_style();
    if raised && role == kudelma_style::SignalRole::Phase {
        style.roles.phase_text
    } else {
        style.signal(role)
    }
}

/// One parameter.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParamRow {
    pub index: usize,
    pub label: &'static str,
    /// Hover text on the label: the parameter's description, or on a
    /// sub-patch tile the exposed control's own hover text.
    pub description: std::borrow::Cow<'static, str>,
    /// The name in patch files, under the description, when it differs
    /// from the label.
    pub name: Option<String>,
    /// The value as text, with its unit.
    pub value: String,
    /// The value field beside the slider, for a parameter with no choice
    /// names, outside MIDI learn mode (panel-widgets.md, Typing a value).
    pub field: Option<ValueField>,
    /// The MIDI control mapped to it.
    pub mapping: Option<String>,
    /// The mapping's mode and range.
    pub mapping_options: Option<MappingRow>,
    /// The **Range** selector, for a parameter that offers ranges.
    pub range: Option<RangeRow>,
    /// "Not used in AD" while the module's mode hides this parameter's
    /// control on the tile (ADR-0030). The row stays, so it can be set.
    pub unused: Option<String>,
    pub mode: ParamMode,
    /// Whether a dragged output can target this row.
    #[serde(skip)]
    pub accepts_drop: bool,
    /// The Expose or Unexpose button: for the enclosing sub-patch, or at the
    /// top level for the front panel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposure: Option<ExposureRow>,
    /// True when the label's hover text ends with the drag tip: the pane is
    /// open and a drag of the label would expose the row's item (panels.md,
    /// Expose by drag, From the inspector).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drag_tip: bool,
    /// The parameter as this row's control maps it: the module's selected
    /// range, or the range an enclosing surface exposes.
    #[serde(skip)]
    pub spec: ParamSpec,
    /// The row's UI ID, from what it shows: the tile, the kind of item,
    /// and its name (`ids.rs`). The view names the row's parts by it, and
    /// the accessibility tree gives the same ID to its nodes.
    #[serde(skip)]
    pub ui: UiId,
}

/// A MIDI mapping's options on a parameter's row (midi-learn.md, Mapping
/// modes).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MappingRow {
    /// The mode's name.
    pub mode: &'static str,
    /// The encoding's name, for a Relative mapping.
    pub encoding: Option<&'static str>,
    /// The low field's text.
    pub low: String,
    /// The high field's text.
    pub high: String,
    /// Why the range text is not a range, if it is not.
    pub range_error: Option<String>,
    /// Whether Invert is on.
    pub invert: bool,
    /// Whether the rows are open.
    pub open: bool,
    /// A friendly note when a sub-patch surface narrows what MIDI sweeps:
    /// the range and the surface that gives it (sub-patches.md, MIDI follows
    /// the range). `None` for a parameter no surface narrows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range_note: Option<String>,
    /// The options as the controller holds them, for the messages that
    /// change one field.
    #[serde(skip)]
    pub options: MidiMappingOptions,
}

/// What a parameter's value field shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValueField {
    /// The draft being typed, or else the value as text.
    pub text: String,
    /// A draft is being typed: the row shows the text field in its value
    /// box's place (panel-widgets.md, Typing a value).
    pub editing: bool,
    /// Why the draft is not a value, if it is not.
    pub error: Option<String>,
}

/// The **Range** selector next to a parameter's slider
/// (`docs/design/control-ranges.md`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RangeRow {
    /// Each offered range's name, such as "-0.1 to 0.1", from the smallest
    /// up.
    pub choices: Vec<String>,
    /// The place of each of `choices` in the parameter's own list.
    pub places: Vec<usize>,
    /// Index into `choices` of the selected range, or `None` for the parameter's full
    /// range when no listed range held a loaded value.
    pub selected: Option<usize>,
}

/// The Range selector of parameter `index`: the ranges that hold what the
/// surfaces around the module narrow it to, and the selected one
/// (control-ranges.md, rule 11). The other parameter of a range widget
/// shares the range, so its narrower one counts too.
fn range_row(node: &kudelma_core::Node, index: usize) -> RangeRow {
    let ranges = node.descriptor.params[index].options.ranges;
    let selected = node.range(index);
    let narrower: Vec<f32> = [Some(index), node.descriptor.range_partner(index)]
        .into_iter()
        .flatten()
        .filter_map(|index| node.limit(index))
        .flat_map(|limit| [limit.min, limit.max])
        .collect();
    let offered = |range: &kudelma_core::ParamRange| {
        // A file can select one that does not hold it, and that one shows.
        selected == Some(*range) || narrower.iter().all(|&end| range.contains(end))
    };
    let places: Vec<usize> = (0..ranges.len()).filter(|&at| offered(&ranges[at])).collect();
    RangeRow {
        choices: places.iter().map(|&at| ranges[at].to_string()).collect(),
        selected: places.iter().position(|&at| selected == Some(ranges[at])),
        places,
    }
}

/// How a parameter row behaves.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamMode {
    /// The value is governed by the selected external clock.
    MidiClock,
    /// MIDI learn mode: the row arms its parameter, and shows `detail` in
    /// place of the value (`docs/design/midi-learn.md`).
    Learn { armed: bool, detail: String },
    /// A slider, or the choice names, then the assignments on the
    /// parameter, and **Add modulation**.
    Edit {
        /// Slider position from 0 to 1.
        position: f32,
        /// Slider step, as a position.
        step: f32,
        /// What edits the value: a slider, or its choice names.
        control: ParamControl,
        /// One per assignment, in engine order.
        assignments: Vec<AssignmentRow>,
        /// How far the assignments that are on can move it, as positions
        /// `(low, high)` with `low < high`: the range a tile's arc shows,
        /// drawn as the bar under the value box (visual-system.md, The
        /// inspector, Modulation). `None` with no assignment on, or a range
        /// of no length.
        reach: Option<(f32, f32)>,
    },
}

/// What edits a parameter in the inspector (panels.md, Choice names).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamControl {
    /// A slider, for a parameter without choice names.
    Slider,
    /// A switch, for the names Off and On.
    Switch {
        /// True for On.
        on: bool,
    },
    /// A list of the choice names it offers, and the current one's.
    PickList(PickList),
}

impl ParamControl {
    /// The control for `spec`, showing `value`.
    pub fn of(spec: &kudelma_core::ParamSpec, value: f32) -> Self {
        if spec.options.choices.is_empty() {
            return Self::Slider;
        }
        let selected = (spec.clamp(value) - spec.min).max(0.0) as usize;
        if spec.is_off_on() {
            Self::Switch { on: selected == 1 }
        } else {
            Self::PickList(PickList::of(spec, selected))
        }
    }
}

/// One modulation assignment on a parameter.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssignmentRow {
    #[serde(skip)]
    pub id: AssignmentId,
    /// The source output's name.
    pub source: String,
    pub depth: f32,
    /// The depth as text.
    pub depth_text: String,
    #[serde(serialize_with = "crate::snapshot::display")]
    pub polarity: PolarityChoice,
    /// The polarity choices offered.
    #[serde(skip)]
    pub polarities: [PolarityChoice; 3],
    pub enabled: bool,
    /// The depth box's open field while it is typed in: the text and why
    /// it is not a depth yet. `None` shows the box.
    pub typing: Option<ValueField>,
}

/// One output in the **Add modulation** list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceRow {
    #[serde(skip)]
    pub source: OutputRef,
    pub name: String,
    /// False when it already drives the parameter: greyed out, and it
    /// cannot be picked.
    pub enabled: bool,
}

/// What one output drives.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrivesGroup {
    /// The output's label.
    pub output: &'static str,
    pub lines: Vec<DrivesLine>,
}

/// One line under **Drives**. It selects its target.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DrivesLine {
    /// The assignment the line shows, which keys its UI ID: a line keeps
    /// its node while the lines before it come and go.
    #[serde(skip)]
    pub id: AssignmentId,
    pub target: u32,
    pub text: String,
    /// False for an assignment that is off: its text ends in "(off)" and
    /// is dimmed.
    pub enabled: bool,
}

impl App {
    /// Whether MIDI clock owns this parameter, leaving no editor on its row.
    fn midi_clock_owns(&self, node: &kudelma_core::Node, spec: &ParamSpec) -> bool {
        node.descriptor.role.is_transport()
            && self.session.controller.follows_midi_clock()
            && crate::MIDI_CLOCK_OWNS.iter().any(|key| key.name() == spec.name)
    }

    /// The parent of a slot's parameter rows, keyed by its current part so
    /// a swap makes new elements (ui-layer.md, section 4).
    fn slot_param_parent(&self, slot: u32, part: ModuleId) -> Option<UiId> {
        let panel = ids::panel(slot);
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        match graph.node(part) {
            Some(node) => Some(panel.with(node.descriptor.id)),
            None => hierarchy
                .key_at(&hierarchy.path_of(part))
                .map(|key| panel.with("subpatch").with(key)),
        }
    }

    /// The selected inspector row that edits this parameter, without building
    /// the inspector model. On a slot, role rows come before other rows.
    pub(crate) fn inspected_param_id(&self, module: ModuleId, index: usize) -> Option<UiId> {
        let mut selected = self.session.selection.iter();
        let (Some(&tile), None) = (selected.next(), selected.next()) else {
            return None;
        };
        if self.right_tab != crate::RightTab::Inspector {
            return None;
        }
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let node = graph.node(module)?;
        let spec = node.control_spec(index)?;
        if self.midi_clock_owns(node, &spec) {
            return None;
        }
        let own = || ids::row(module.0, ids::Kind::Param, spec.name);
        let slot = hierarchy.slot(ModuleId(tile));
        let part = if slot.is_some() {
            hierarchy.part_of_slot(ModuleId(tile))?
        } else {
            ModuleId(tile)
        };
        if part == module {
            if spec.is_transient() || (slot.is_none() && node.unknown.is_some()) {
                return None;
            }
            // A part's other rows are in its `others` group (the slot's
            // model, `slot_rows`).
            let other = slot.is_some_and(|slot| slot.role_param_of(spec.name).is_none());
            return Some(
                slot.and_then(|_| self.slot_param_parent(tile, part))
                    .map(|parent| if other { parent.with("others") } else { parent })
                    .map_or_else(own, |parent| parent.with(ids::Kind::Param.key()).with(spec.name)),
            );
        }
        let (_, exposed) = hierarchy
            .exposed_items(part)
            .filter(|(item, _)| {
                crate::surface::item_target(graph, hierarchy, part, *item)
                    .is_some_and(|target| target.module == module && target.index == index)
            })
            .min_by_key(|(_, exposed)| slot.is_some_and(|slot| slot.role.param(&exposed.name).is_none()))?;
        let kind = ids::Kind::Exposed;
        Some(match slot {
            Some(slot) => self
                .slot_param_parent(tile, part)
                .map(|parent| {
                    if slot.role.param(&exposed.name).is_none() {
                        parent.with("others")
                    } else {
                        parent
                    }
                })
                .map_or_else(own, |parent| parent.with(kind.key()).with(exposed.name.as_str())),
            None => ids::exposed_row(tile, exposed),
        })
    }

    /// **Apply** or Enter in a text field: the typed text replaces the
    /// slot's, as one undo step, and the draft is dropped. The text is a
    /// label: nothing reads it as code (module-data.md, Text).
    fn apply_text(&mut self, module: u32, index: usize) {
        let Some(text) = self.session.gestures.text_draft(module, index).map(str::to_string) else {
            return;
        };
        let graph = self.session.controller.graph();
        let Some(node) = graph.node(ModuleId(module)) else {
            return;
        };
        self.session.gestures.clear_text();
        // What the field showed before: the slot's text, or the declared
        // default while the slot is at its default.
        let declared = match node.descriptor.data.get(index).map(|spec| spec.default) {
            Some(kudelma_core::DataDefault::Text(text)) => text,
            _ => "",
        };
        let shown = node
            .data(index)
            .and_then(kudelma_core::SlotData::text)
            .unwrap_or(declared);
        if shown == text {
            return;
        }
        // A Send's Receives take its new name with it, in the same undo
        // step, so the links hold (routing.md, Send and receive, rule 9).
        let followers = graph.receives_of(ModuleId(module));
        let value = kudelma_core::SlotData::Text(text.into());
        let sent = if followers.is_empty() || index != 0 {
            self.set_module_data(ModuleId(module), index, value)
        } else {
            // Each with its stack copies, as `set_module_data` does.
            let hierarchy = &self.session.hierarchy;
            let changes = std::iter::once(ModuleId(module))
                .chain(followers)
                .flat_map(|id| std::iter::once(id).chain(hierarchy.copies_of(id).iter().map(|&(copy, _)| copy)))
                .map(|id| (id, index, value.clone()))
                .collect();
            let mut sent = Ok(());
            self.edit(|app| sent = app.session.controller.set_data_all(changes));
            sent
        };
        match sent {
            // The tile's readout reads the text, and no display value
            // changes with it, so the scene is built again now.
            Ok(()) => self.refresh(),
            Err(error) => self.alerts.warn(error.to_string()),
        }
    }

    /// Handles a message from the inspector. A submitted value also moves
    /// focus, as an effect.
    pub(crate) fn inspector_message(&mut self, message: Message) {
        match message {
            Message::ValueSubmit { module, index } => self.value_submit(module, index),
            Message::UnknownLabelDraft { module, value } => self.session.gestures.draft_label(module, value),
            Message::UnknownLabelApply { module } => {
                if let Some(value) = self.session.gestures.take_label(module) {
                    let label = (!value.is_empty()).then_some(value);
                    self.edit(|app| {
                        if app.session.controller.set_label(ModuleId(module), label) {
                            app.refresh();
                        }
                    });
                }
            }
            Message::TextDraft { module, index, value } => {
                self.session.gestures.draft_text(module, index, value);
            }
            Message::TextApply { module, index } => self.apply_text(module, index),
            Message::DropRow(row) => {
                let allowed = !self.session.learn.is_on();
                self.session.gestures.hover_row(row, allowed);
            }
            Message::Expose { module, index } => self.expose(module, index),
            Message::ExposeDisplay { module, item } => self.expose_display(module, &item),
            Message::Unexpose { module, index } => self.keeping_row_focus(|app| app.unexpose(module, index)),
            Message::WidgetExposure {
                tile,
                widget,
                own,
                expose,
            } => self.widget_exposure(tile, widget, own, expose),
            Message::SubPatchNameDraft { module, value } => self.session.gestures.draft_label(module, value),
            Message::SubPatchNameApply { module } => {
                if let Some(value) = self.session.gestures.take_label(module) {
                    self.rename_subpatch(module, &value);
                }
            }
            Message::Param {
                module,
                index,
                position,
            } => {
                let value = self
                    .session
                    .controller
                    .graph()
                    .node(ModuleId(module))
                    .and_then(|n| n.spec(index))
                    .map(|spec| {
                        // A known value's place gives that value (ui-layer.md,
                        // section 7, rule 5).
                        let known = self.known_values(ModuleId(module), index, &spec);
                        param::value_at(&spec, position, &known)
                    });
                if let Some(value) = value {
                    self.turn_param(module, index, value);
                }
            }
            Message::ParamValue { module, index, value } => {
                let value = self
                    .session
                    .controller
                    .graph()
                    .node(ModuleId(module))
                    .and_then(|n| n.spec(index))
                    .map(|spec| spec.clamp(value));
                if let Some(value) = value {
                    self.turn_param(module, index, value);
                }
            }
            Message::Choice { module, index, choice } => {
                let value = self
                    .session
                    .controller
                    .graph()
                    .node(ModuleId(module))
                    .and_then(|n| n.control_spec(index))
                    .map(|spec| spec.clamp(spec.min + choice as f32));
                if let Some(value) = value {
                    self.turn_param(module, index, value);
                    self.close_slider_gesture();
                }
            }
            Message::ValueText { module, index, text } => self.type_value_draft(module, index, text),
            Message::ValueOpen { module, index, start } => self.open_value(module, index, start),
            Message::DepthOpen { id, start } => self.open_depth(id, start),
            Message::DepthText { id, text } => self.type_depth_draft(id, text),
            Message::DepthSubmit { id } => self.submit_depth_draft(id),
            Message::ValueDraftClear => self.clear_value_draft(),
            Message::Range { module, index, range } => self.set_range(module, index, range),
            Message::FullRange { module, index } => self.set_full_range(module, index),
            Message::Slid { module, index, value } => {
                self.inspector_message(Message::ParamValue { module, index, value });
            }
            Message::SpreadSlid { tile, name, amount } => {
                self.mode_message(crate::modes::Message::SetSpread { tile, name, amount });
            }
            Message::DepthSlid { id, depth } => {
                // On the percent grid, as the card says the depth, by drag
                // and by key alike.
                let depth = (depth * 100.0).round() / 100.0;
                self.modulation_message(crate::modulation::Message::Depth { id, depth });
            }
            Message::SelectModule(id) => {
                if self.session.controller.graph().node(ModuleId(id)).is_some() {
                    self.session.selection = std::collections::BTreeSet::from([id]);
                }
            }
        }
    }
}

impl App {
    /// One parameter's row: parameter `index` of module `id`, edited
    /// through `spec` (the module's selected control range, or the exposed
    /// range on a sub-patch surface), with `exposure` as its Expose button
    /// and the Range selector only when `show_range`. `None` when the module
    /// is gone.
    fn param_row(
        &self,
        names: &modulation::Names<'_>,
        id: u32,
        index: usize,
        spec: &ParamSpec,
        exposure: Option<ExposureRow>,
        show_range: bool,
    ) -> Option<ParamRow> {
        let graph = self.session.controller.graph();
        let node = graph.node(ModuleId(id))?;
        let d = node.descriptor;
        let filtered = if spec.options.count_choices.is_some() {
            node.control_spec(index)?
        } else {
            *spec
        };
        let spec = &filtered;
        let stored = *node.params.get(index)?;
        let clock = self.midi_clock_owns(node, spec);
        let value = match spec.name {
            name if clock && name == crate::TRANSPORT_TEMPO.name() => self
                .session
                .controller
                .rendered_tempo()
                .map_or(stored, |tempo| (tempo * 10.0).round() as f32 / 10.0),
            name if clock && name == crate::TRANSPORT_RUN.name() => {
                f32::from(crate::transport_running(&self.session.controller).unwrap_or(false))
            }
            _ => spec.effective_choice(stored),
        };
        let range = (show_range && !spec.options.ranges.is_empty()).then(|| range_row(node, index));
        // Hovering the label shows what the canvas hover text shows
        // (panels.md, Labels and hover text).
        let hover = kudelma_canvas::HoverText::new(spec.label, spec.description, spec.name);
        let mapping = graph
            .midi_mapping_of(ModuleId(id), index)
            .map(|(_, m)| m.control.to_string());
        let mapping_options = graph.midi_mapping_of(ModuleId(id), index).map(|(_, m)| {
            let draft = self.session.learn.range_draft((id, index));
            MappingRow {
                mode: mode_name(m.options.mode),
                encoding: encoding_of(m.options.mode).map(encoding_name),
                low: draft.map_or_else(|| m.options.low.to_string(), |d| d.low.clone()),
                high: draft.map_or_else(|| m.options.high.to_string(), |d| d.high.clone()),
                range_error: draft.and_then(|d| d.error.clone()),
                invert: m.options.invert,
                open: self.session.learn.options_open((id, index)),
                range_note: self.range_note(id, index, m.options.mode),
                options: m.options,
            }
        });
        let mode = if clock {
            ParamMode::MidiClock
        } else if self.session.learn.is_on() && !spec.options.shapes_graph {
            // In learn mode a row arms its parameter, and its value
            // does not change (midi-learn.md).
            let armed = self.session.learn.is_armed((id, index));
            let detail = match (armed, &mapping) {
                (true, _) => "Waiting for MIDI...".to_string(),
                (false, Some(control)) => control.clone(),
                (false, None) => param::format(spec, value),
            };
            ParamMode::Learn { armed, detail }
        } else {
            let reaches: Vec<_> = modulation::on_param(graph, ModuleId(id), index)
                .iter()
                .filter_map(|(_, a)| modulation::reach(graph, a))
                .collect();
            let reach = reaches
                .iter()
                .any(|r| r.enabled)
                .then(|| modulation::range_positions(spec, value, &reaches))
                .filter(|(low, high)| high > low);
            ParamMode::Edit {
                position: spec.normalize(value),
                step: param::slider_step(spec),
                control: ParamControl::of(spec, value),
                assignments: self.assignment_rows(names, id, index),
                reach,
            }
        };
        let unused = unused_text(graph, ModuleId(id), index);
        // The field keeps the value's precision for typing.
        let shown = param::format_exact(spec, value);
        let field = (matches!(mode, ParamMode::Edit { .. }) && spec.options.choices.is_empty()).then(|| {
            match self
                .session
                .value_draft
                .as_ref()
                .filter(|d| d.value() == Some((id, index)))
            {
                Some(value) => ValueField {
                    text: value.draft.text.clone(),
                    editing: true,
                    error: value.draft.error().map(str::to_string),
                },
                None => ValueField {
                    text: shown.clone(),
                    editing: false,
                    error: None,
                },
            }
        });
        Some(ParamRow {
            index,
            label: spec.label,
            description: spec.description.into(),
            name: hover.name,
            unused,
            field,
            value: shown,
            mapping,
            mapping_options,
            range,
            mode,
            accepts_drop: d.param_takes_modulation(spec),
            exposure,
            drag_tip: false,
            spec: *spec,
            ui: ids::row(id, ids::Kind::Param, spec.name),
        })
    }

    /// The note on a mapping row when a sub-patch surface narrows what MIDI
    /// sweeps on parameter `index` of `module`: the span the engine sweeps
    /// ([`Node::midi_spec`](kudelma_core::Node::midi_spec), the function the
    /// compiler uses, so the text cannot drift from what plays), and the
    /// outermost surface with a range of its own, which is the one that sets
    /// the span, as `fold_ranges` composes it. `None` when no surface
    /// narrows it.
    fn range_note(&self, module: u32, index: usize, mode: MidiMode) -> Option<String> {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let node = graph.node(ModuleId(module))?;
        node.limit(index)?;
        let spec = node.spec(index)?;
        let swept = node.midi_spec(index)?;
        // Every surface with a range, from the inside out.
        let mut at = (ModuleId(module), node.descriptor.params.get(index)?.name.to_string());
        let mut chain = Vec::new();
        while let Some((instance, name)) = hierarchy.exposure_of(at.0, &kudelma_patch::ItemRef::param(&at.1)) {
            let range = hierarchy
                .exposed_index(instance, &name)
                .and_then(|item| hierarchy.exposed_item(instance, item))
                .and_then(|e| e.range);
            if let Some(range) = range {
                chain.push((instance, range));
            }
            at = (instance, name);
        }
        // Folded outer first, as `fold_ranges` does: a range that does not
        // overlap what came before replaces it, so the surface named is the
        // outermost one whose range still takes part in the span.
        let mut folded: Option<((f32, f32), ModuleId)> = None;
        for &(instance, (min, max)) in chain.iter().rev() {
            folded = Some(match folded {
                Some(((outer_min, outer_max), surface)) if outer_min.max(min) < outer_max.min(max) => {
                    ((outer_min.max(min), outer_max.min(max)), surface)
                }
                _ => ((min, max), instance),
            });
        }
        let surface = folded?.1;
        let name = if surface == kudelma_patch::FRONT_PANEL {
            format!("the {FRONT_PANEL_NAME}")
        } else {
            hierarchy.tile_name(surface)?
        };
        let span = format!(
            "{} to {}",
            crate::param::range_end(&spec, swept.min),
            crate::param::range_end(&spec, swept.max)
        );
        Some(match mode {
            MidiMode::Relative(_) => format!("Each step is a share of {span}, the range exposed on {name}."),
            _ => format!("Low and High are a share of {span}, the range exposed on {name}."),
        })
    }

    /// [`App::exposure_row`] for any kind of item.
    fn item_exposure(&self, tile: u32, index: usize, item: &ItemRef) -> Option<ExposureRow> {
        let hierarchy = &self.session.hierarchy;
        let level = hierarchy.level_of(ModuleId(tile));
        let surface = match hierarchy.definition_at(&level) {
            Some(definition) => surface_name(&definition.metadata.name),
            None if level.is_root() => FRONT_PANEL_NAME.to_string(),
            None => return None,
        };
        let display = (item.as_param().is_none()).then(|| item.clone());
        Some(match hierarchy.exposure_of(ModuleId(tile), item) {
            // Unexpose names the item on the enclosing tile's surface.
            Some((enclosing, name)) => ExposureRow {
                module: enclosing.0,
                index: hierarchy.exposed_index(enclosing, &name).map_or(index, |item| item.0),
                name: Some(name),
                surface,
                display,
                off: None,
            },
            None => ExposureRow {
                module: tile,
                index,
                name: None,
                surface,
                display,
                off: None,
            },
        })
    }

    /// The rows under **Displays** for a module on the tile `id`, inside
    /// `parent`: one for each display value or output a widget on its panel
    /// shows.
    fn module_displays(&self, id: u32, parent: &UiId) -> Vec<DisplayRow> {
        let Some(node) = self.session.controller.graph().node(ModuleId(id)) else {
            return Vec::new();
        };
        let d = node.descriptor;
        let mut shown: Vec<ItemRef> = Vec::new();
        for item in d.panel.widgets.iter().filter_map(|w| kudelma_patch::shown_item(d, w)) {
            if !shown.contains(&item) {
                shown.push(item);
            }
        }
        shown
            .into_iter()
            .filter_map(|item| {
                let exposure = self.item_exposure(id, 0, &item)?;
                let (label, description) = crate::surface::item_text(d, &item)?;
                let kind = match item.kind {
                    ItemKind::Output => "output",
                    _ => "display",
                };
                Some(DisplayRow {
                    label: label.to_string(),
                    description: description.to_string(),
                    own: None,
                    exposure: Some(exposure),
                    drag_tip: false,
                    ui: ids::display(parent, kind, &item.name),
                })
            })
            .collect()
    }

    /// The rows of the shown sub-patch's surface that have an Unexpose button
    /// of their own, in the order shown.
    fn own_rows(&self) -> Vec<UiId> {
        let Inspector::SubPatch(rows) = self.inspector_model() else {
            return Vec::new();
        };
        let params = rows.params.iter().filter(|row| !row.member);
        let displays = rows.displays.iter().filter(|row| row.own.is_some());
        params
            .map(|row| row.row.ui.clone())
            .chain(displays.map(|row| row.ui.clone()))
            .collect()
    }

    /// The value of the parameter row whose choices show or hide the
    /// selected module's data slot that holds `focused`, or `None` when no
    /// mode shows it. A parameter's row is never hidden in the inspector,
    /// only marked as not used, so only a slot's row can go.
    fn mode_hiding(&self, focused: &UiId) -> Option<UiId> {
        let mut selected = self.session.selection.iter();
        let (Some(&tile), None) = (selected.next(), selected.next()) else {
            return None;
        };
        let descriptor = self.session.controller.graph().node(ModuleId(tile))?.descriptor;
        let data = ids::part(&ids::panel(tile), "data");
        let mode = descriptor.data.iter().find_map(|slot| {
            let when = slot.shown_when?;
            focused.is_under(&data.clone().with(slot.name)).then_some(when.param)
        })?;
        Some(ids::part(&ids::row(tile, ids::Kind::Param, mode), "value"))
    }

    /// Runs `change`, and gives the focus a place when `change` takes the
    /// inspector's part that had it away. For a surface row it is the
    /// Unexpose button of the next row, else of the one before. With no row
    /// beside, it is the canvas, where the shortcuts work, and never a text
    /// field, which would take the next keys as text (sub-patches.md, Focus
    /// after Unexpose).
    pub(crate) fn keeping_row_focus(&mut self, change: impl FnOnce(&mut Self)) {
        let has = |app: &Self, part: &UiId| {
            let parts = access::items(&app.inspector_model());
            crate::panel_actions::find(&parts, part).is_some()
        };
        let focused = self
            .focus
            .clone()
            .filter(|focus| focus.is_under(&panel::inspector_id()) && has(self, focus));
        let Some(focused) = focused else {
            change(self);
            return;
        };
        let before = self.own_rows();
        change(self);
        if has(self, &focused) {
            return;
        }
        // A wavetable's Frame length list that goes leaves the focus on its
        // Table list (wavetables.md, Accessibility).
        if let Some(table) = ids::table_beside(&focused).filter(|table| has(self, table)) {
            self.effect(kudelma_ui::Effects::focus(table));
            return;
        }
        // A slot that its module's mode hides gives the focus to the mode's
        // list, as the LFO's Table row gives it to Shape (wavetables.md,
        // Accessibility).
        if let Some(mode) = self.mode_hiding(&focused).filter(|mode| has(self, mode)) {
            self.effect(kudelma_ui::Effects::focus(mode));
            return;
        }
        let place = before.iter().position(|row| focused.is_under(row));
        let near = place.and_then(|place| {
            let after = self.own_rows();
            let (earlier, later) = before.split_at(place);
            let mut beside = later.iter().chain(earlier.iter().rev());
            beside.find(|row| after.contains(row)).cloned()
        });
        self.effect(match near {
            Some(row) => kudelma_ui::Effects::focus(ids::expose(&row, true)),
            None => kudelma_ui::Effects::unfocus(),
        });
    }

    /// The rows under **Displays** for the sub-patch tile `id`, inside
    /// `parent`: one for each display on its surface, in exposure order. Each
    /// has Unexpose for that surface, and Expose or Unexpose for the one
    /// outside.
    fn surface_displays(&self, id: u32, parent: &UiId) -> Vec<DisplayRow> {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let instance = ModuleId(id);
        hierarchy
            .exposed_items(instance)
            .filter(|(_, exposed)| exposed.item.as_param().is_none())
            .map(|(item, exposed)| {
                let mut exposure = self.item_exposure(id, item.0, &exposed.outward());
                let surface = surface_names(hierarchy, instance, exposure.as_mut());
                DisplayRow {
                    label: exposed.name.clone(),
                    description: crate::surface::display_description(graph, hierarchy, instance, item),
                    own: Some(ExposureRow {
                        module: id,
                        index: item.0,
                        name: Some(exposed.name.clone()),
                        surface,
                        display: Some(exposed.outward()),
                        off: None,
                    }),
                    exposure,
                    drag_tip: false,
                    ui: ids::display(parent, ids::Kind::Exposed.key(), &exposed.name),
                }
            })
            .collect()
    }

    /// The inspector's rows for the slot tile `id`: its part, the Part
    /// list, and the part's parameter rows, the role's first (sub-patches.md,
    /// Slots). A sub-patch part shows its surface items as the role's rows.
    fn slot_rows(&self, id: u32) -> Inspector {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let Some(state) = hierarchy.slot(ModuleId(id)) else {
            return Inspector::Empty;
        };
        let names = modulation::Names::new(graph, hierarchy);
        let part = hierarchy.part_of_slot(ModuleId(id));
        // Every row is under the slot's part, by its kind and name; the
        // part's other rows are in its `others` group, under their
        // heading, as the panel nests them (ui-layer.md, section 4).
        let under = part.map(|part| {
            self.slot_param_parent(id, part)
                .unwrap_or_else(|| ids::panel(id).with(part.0))
        });
        let keyed = |mut row: ParamRow, kind: ids::Kind, name: &str, other: bool| {
            if let Some(under) = &under {
                let group = if other {
                    under.clone().with("others")
                } else {
                    under.clone()
                };
                row.ui = group.with(kind.key()).with(name);
            }
            row
        };
        let mut role_params = Vec::new();
        let mut other_params = Vec::new();
        let mut part_name = None;
        if let Some(part) = part {
            if let Some(node) = graph.node(part) {
                part_name = Some(node.descriptor.name.to_string());
                for (index, spec) in node.descriptor.params.iter().enumerate() {
                    if spec.is_transient() {
                        continue;
                    }
                    let Some(spec) = node.spec(index) else { continue };
                    let exposure = self.exposure_row(part.0, index, spec.name);
                    let exposed = exposure.as_ref().is_some_and(|e| e.name.is_some());
                    let Some(row) = self.param_row(&names, part.0, index, &spec, exposure, !exposed) else {
                        continue;
                    };
                    let role = state.role_param_of(spec.name).is_some();
                    let row = keyed(row, ids::Kind::Param, spec.name, !role);
                    if role {
                        role_params.push((spec.label.to_string(), part.0, row));
                    } else {
                        other_params.push((spec.label.to_string(), part.0, row));
                    }
                }
            } else if let Some(definition) = hierarchy.definition_of(part) {
                part_name = Some(definition.metadata.name.clone());
                for (item, exposed) in hierarchy.exposed_items(part) {
                    let Some(target) = crate::surface::item_target(graph, hierarchy, part, item) else {
                        continue;
                    };
                    let exposure = self.exposure_row(part.0, item.0, &exposed.name);
                    let Some(row) =
                        self.param_row(&names, target.module.0, target.index, &target.spec, exposure, false)
                    else {
                        continue;
                    };
                    let role = state.role.param(&exposed.name).is_some();
                    let row = keyed(row, ids::Kind::Exposed, &exposed.name, !role);
                    if role {
                        role_params.push((exposed.name.clone(), target.module.0, row));
                    } else {
                        other_params.push((exposed.name.clone(), target.module.0, row));
                    }
                }
            }
        }
        // A display inside a slot has no Expose that works: the slot's tile
        // has no widget of its own, and a swap would change what it shows.
        let mut displays = match (part, &under) {
            (Some(part), Some(under)) if graph.node(part).is_some() => self.module_displays(part.0, under),
            (Some(part), Some(under)) => self.surface_displays(part.0, under),
            _ => Vec::new(),
        };
        displays.retain(|row| row.exposure.is_some());
        for row in &mut displays {
            row.own = None;
            if let Some(exposure) = &mut row.exposure {
                exposure.off = Some(kudelma_patch::hierarchy::DISPLAY_IN_SLOT);
            }
        }
        Inspector::Slot(SlotRows {
            id,
            displays,
            resets_clip: part.is_some_and(|part| self.resets_clip(part)),
            name: state.name(),
            role: state.role.name.to_string(),
            note: part
                .is_none()
                .then(|| kudelma_patch::hierarchy::no_part_text(state.role).to_string()),
            part: part_name,
            part_id: part.map(|p| p.0),
            rows_id: under,
            choices: std::iter::once(crate::slots::SwapChoice {
                label: crate::slots::NO_PART_CHOICE.to_string(),
                to: crate::slots::SwapTarget::Empty,
                current: part.is_none(),
            })
            .chain(self.swap_choices(id))
            .collect(),
            role_params,
            other_params,
            add: None,
        })
    }

    /// True when the panel of the tile that owns its widgets `owner` has a
    /// meter on an output, whose clip light **Reset clip** clears.
    fn resets_clip(&self, owner: ModuleId) -> bool {
        let session = &self.session;
        !crate::scene::meter_outputs(&session.controller, &session.hierarchy, &[owner.0]).is_empty()
    }

    /// The inspector's content for the current selection, with the tile's
    /// **Add modulation…** button and chooser beside its rows.
    pub(crate) fn inspector_model(&self) -> Inspector {
        let mut model = self.inspector_rows();
        let graph = self.session.controller.graph();
        let names = modulation::Names::new(graph, &self.session.hierarchy);
        match &mut model {
            Inspector::Module(m) => {
                let rows = m.params.iter().map(|p| (m.id, p.label.to_string(), p));
                m.add = self.add_modulation(&names, m.id, rows);
            }
            Inspector::SubPatch(s) => {
                let rows = s.params.iter().map(|e| (e.module, e.label.clone(), &e.row));
                s.add = self.add_modulation(&names, s.id, rows);
            }
            Inspector::Slot(s) => {
                let rows = s
                    .role_params
                    .iter()
                    .chain(&s.other_params)
                    .map(|(label, module, row)| (*module, label.clone(), row));
                s.add = self.add_modulation(&names, s.id, rows);
            }
            _ => {}
        }
        self.set_row_tips(&mut model);
        model
    }

    /// The inspector's rows for the current selection, before its chooser
    /// and the rows' drag tips.
    pub(crate) fn inspector_rows(&self) -> Inspector {
        if let Some(shown) = self.pane_inspector() {
            return shown;
        }
        let graph = self.session.controller.graph();
        let mut selected = self.session.selection.iter();
        let id = match (selected.next(), selected.next()) {
            (None, _) => return Inspector::Patch(self.patch_rows()),
            (Some(&id), None) => id,
            (Some(_), Some(_)) => return Inspector::Several(self.session.selection.len()),
        };
        let hierarchy = &self.session.hierarchy;
        let names = modulation::Names::new(graph, hierarchy);
        match hierarchy.tile(graph, ModuleId(id)) {
            Some(kudelma_patch::Tile::Instance(_)) => {
                let (inputs, outputs) = hierarchy.instance_ports(ModuleId(id));
                // Each surface item is the inner parameter's row, keyed by
                // the inner module and parameter, so every row message
                // works on it unchanged; the Expose button names the tile
                // and the item, for exposing one level further out.
                let params = hierarchy
                    .exposed_items(ModuleId(id))
                    .filter_map(|(item, exposed)| {
                        let index = item.0;
                        let target = crate::surface::item_target(graph, hierarchy, ModuleId(id), item)?;
                        // A transient parameter, such as a momentary
                        // button's hold, has no row here either: it is
                        // played on its panel widget only
                        // (transient-params.md).
                        if target.spec.is_transient() {
                            return None;
                        }
                        let member = kudelma_patch::Hierarchy::is_member_entry(exposed);
                        let mut exposure = self.exposure_row(id, index, &exposed.name);
                        let outer = exposure.as_mut().filter(|_| !member);
                        let surface = surface_names(hierarchy, ModuleId(id), outer);
                        let mut row =
                            self.param_row(&names, target.module.0, target.index, &target.spec, exposure, false)?;
                        // On this tile the row is the exposed item,
                        // not the inner module's parameter.
                        row.ui = ids::exposed_row(id, exposed);
                        if let Some(hover) = &exposed.hover {
                            row.description = hover.clone().into();
                        }
                        let label = if member {
                            member_label(hierarchy, ModuleId(id), row_value(graph, target.module, target.index))
                        } else {
                            exposure::surface_label(exposed, target.spec.label)
                        };
                        Some(ExposedRow {
                            member,
                            module: target.module.0,
                            label,
                            grid: exposed.grid.as_ref().map(|grid| grid.name.clone()),
                            own: ExposureRow {
                                module: id,
                                index,
                                name: Some(exposed.name.clone()),
                                surface,
                                display: None,
                                off: exposed.grid.as_ref().map(|_| exposure::PART_OF_GRID),
                            },
                            row,
                        })
                    })
                    .collect();
                return Inspector::SubPatch(SubPatchRows {
                    id,
                    name: self
                        .session
                        .gestures
                        .label_draft(id)
                        .map_or_else(|| hierarchy.tile_name(ModuleId(id)).unwrap_or_default(), str::to_string),
                    authors: hierarchy
                        .definition_of(ModuleId(id))
                        .map_or_else(Vec::new, |d| d.metadata.authors.clone()),
                    inputs: shown_ports(&inputs),
                    outputs: shown_ports(&outputs),
                    params,
                    mode: hierarchy.modes_of(ModuleId(id)).map(|m| m.mode).unwrap_or_default(),
                    members: hierarchy
                        .members_of(ModuleId(id))
                        .into_iter()
                        .map(|member| MemberRow {
                            id: member.0,
                            name: hierarchy.tile_name(member).unwrap_or_default(),
                        })
                        .collect(),
                    copies: hierarchy.modes_of(ModuleId(id)).map_or(1, |m| m.copy_count()),
                    stereo_spread: hierarchy.modes_of(ModuleId(id)).is_some_and(|m| m.stereo_spread),
                    spread: spread_rows(hierarchy, ModuleId(id)),
                    add: None,
                    displays: self.surface_displays(id, &ids::panel(id)),
                    resets_clip: self.resets_clip(ModuleId(id)),
                    grid_note: exposure::grid_note(graph, hierarchy, ModuleId(id)),
                });
            }
            Some(kudelma_patch::Tile::Slot(_)) => {
                return self.slot_rows(id);
            }
            Some(kudelma_patch::Tile::Port(direction, name)) => {
                return Inspector::Port(PortRows {
                    id,
                    direction: match direction {
                        kudelma_patch::Direction::Input => "Patch input",
                        kudelma_patch::Direction::Output => "Patch output",
                    }
                    .to_string(),
                    name,
                });
            }
            _ => {}
        }
        let Some(node) = graph.node(ModuleId(id)) else {
            return Inspector::Empty;
        };
        if let Some(unknown) = &node.unknown {
            let mut links = Vec::new();
            for (assignment_id, assignment) in graph.assignments() {
                if assignment.source.module.0 == id || assignment.target.0 == id {
                    links.push(UnknownLink::Assignment {
                        id: assignment_id.0,
                        text: format!(
                            "{} → {}",
                            names.source(assignment.source),
                            names.target(assignment.target, assignment.param)
                        ),
                    });
                }
            }
            for (_, mapping) in graph.midi_mappings() {
                if mapping.target.0 == id {
                    links.push(UnknownLink::Midi {
                        index: mapping.param,
                        text: format!("{} → {}", mapping.control, names.target(mapping.target, mapping.param)),
                    });
                }
            }
            return Inspector::Unknown(UnknownRows {
                id,
                kind: unknown.kind.clone(),
                label: self
                    .session
                    .gestures
                    .label_draft(id)
                    .map_or_else(|| node.label.clone().unwrap_or_default(), str::to_string),
                params: unknown
                    .params
                    .iter()
                    .map(|(name, value)| {
                        let text = match value {
                            kudelma_core::SavedValue::Number(number) => number.to_string(),
                            kudelma_core::SavedValue::Choice(choice) => choice.clone(),
                        };
                        (name.clone(), text)
                    })
                    .collect(),
                links,
            });
        }
        let d = node.descriptor;
        let params = d
            .params
            .iter()
            .enumerate()
            // A transient parameter has no row: it is played on its panel
            // widget only (transient-params.md).
            .filter(|(_, spec)| !spec.is_transient())
            .filter_map(|(index, _)| {
                // The control spans the selected range (control-ranges.md).
                let spec = node.spec(index)?;
                // Inside a sub-patch the row can expose its parameter. An
                // exposed parameter's control range is the surface's, so
                // its Range selector hides (flattening rule 12).
                let exposure = self.exposure_row(id, index, spec.name);
                let exposed = exposure.as_ref().is_some_and(|e| e.name.is_some());
                self.param_row(&names, id, index, &spec, exposure, !exposed)
            })
            .collect();
        let buffers = self.buffer_rows(node, ModuleId(id));
        let tunings = self.tuning_rows(node);
        let text_slots = self.text_rows(id, node);
        let patch_audio = (!buffers.is_empty()).then(|| format!("Patch audio: {}", self.audio_amount().1));
        Inspector::Module(ModuleRows {
            id,
            name: names.module(ModuleId(id)),
            icon: d.family.icon(),
            kind: format!("{} #{id}", d.kind()),
            description: d.description,
            displays: self.module_displays(id, &ids::panel(id)),
            resets_clip: self.resets_clip(ModuleId(id)),
            resets_counts: d.panel.widgets.iter().any(|w| {
                matches!(
                    w.face_spec().map(|face| face.draws),
                    Some(kudelma_core::FaceDraw::NumberLine {
                        form: kudelma_core::LineForm::Quotient { .. }
                    })
                )
            }),
            ports: d
                .inputs
                .iter()
                .enumerate()
                .map(|(port, p)| (false, port, p, d.input_label(port, &node.params)))
                .chain(d.outputs.iter().enumerate().map(|(port, p)| (true, port, p, p.label)))
                .map(|(output, port, p, label)| {
                    let [min, max] = <[f32; 2]>::from(p.range_at(d, &node.params)).map(kudelma_core::shown_number);
                    let module = ModuleId(id);
                    let source = if output {
                        Some(kudelma_core::OutputRef { module, port })
                    } else {
                        graph.source_of(kudelma_core::InputRef { module, port })
                    };
                    let width = source.and_then(|source| {
                        crate::scene::width_label(self.session.controller.last_report().width(source))
                    });
                    let mut details = format!("{}, {min} to {max}", p.signal.name());
                    if let Some(width) = width {
                        details.push_str(" · ");
                        details.push_str(&width);
                    }
                    let reference = kudelma_canvas::PortRef {
                        module: id,
                        output,
                        index: port,
                    };
                    let mut connects =
                        crate::outline::port_neighbours(&self.session.patch_map.structure, reference, true);
                    let patched = crate::outline::port_patched(&self.session.patch_map.structure, reference);
                    if !output && !patched {
                        // What plays now: the normal, or what the mode
                        // plays with no cable (ADR-0066).
                        connects = format!("Not connected, {}", d.unplugged_text(port, &node.params));
                    }
                    if !output {
                        crate::scene::add_cable_words(&mut connects, d, graph, (ModuleId(id), port), patched, true);
                    } else {
                        connects.push('.');
                    }
                    PortRow {
                        direction: if output { "Output" } else { "Input" },
                        label,
                        description: format!("{} Usually {min} to {max}.", p.description),
                        details,
                        connects,
                        // The inspector's port lines sit on the panel fill.
                        jack: JackView::new(p.signal, patched, false),
                    }
                })
                .collect(),
            params,
            buffers,
            tunings,
            text_slots,
            patch_audio,
            drives: self.drives(&names, id),
            add: None,
        })
    }

    /// The audio slots of a module. A slot that is never saved is the
    /// module's own, and has no row, and a slot that its module's mode does
    /// not use is hidden (ADR-0030), as the LFO's table is on shapes 0 to 4.
    fn buffer_rows(&self, node: &kudelma_core::Node, id: ModuleId) -> Vec<BufferRow> {
        let slots = node.descriptor.data.iter().enumerate();
        let rate = self.session.controller.config().sample_rate;
        slots
            .filter(|(_, spec)| spec.saved)
            .filter(|&(index, _)| node.descriptor.is_slot_shown(index, &node.params))
            .filter_map(|(index, spec)| {
                let data = node.data(index)?;
                let limits = spec.buffer()?;
                let (text, loading) = self.session.audio.row(id, index, data, limits, rate);
                let text = with_left_channel(text, node.descriptor, data, row_plays(loading, data, limits, rate));
                // A table's own words, once nothing is loading into it.
                let text = match loading {
                    false => self.table_words(id, index, data).unwrap_or(text),
                    true => text,
                };
                Some(BufferRow {
                    index,
                    name: spec.name,
                    label: spec.label,
                    description: spec.description,
                    text,
                    loading,
                    table: self.table_row(id, index, data),
                })
            })
            .collect()
    }

    /// The text slots of module `id`, with the draft being typed.
    fn text_rows(&self, id: u32, node: &kudelma_core::Node) -> Vec<TextRow> {
        let slots = node.descriptor.data.iter().enumerate();
        slots
            .filter_map(|(index, spec)| {
                let kudelma_core::DataKind::Text(_) = spec.kind else {
                    return None;
                };
                let saved = node.data(index).and_then(kudelma_core::SlotData::text);
                let draft = self.session.gestures.text_draft(id, index);
                // At its default the slot holds nothing, and shows the text
                // its descriptor declares.
                let declared = match spec.default {
                    kudelma_core::DataDefault::Text(text) => text,
                    _ => "",
                };
                let text = draft.or(saved).unwrap_or(declared).to_string();
                Some(TextRow {
                    index,
                    name: spec.name,
                    label: spec.label,
                    description: spec.description,
                    text,
                })
            })
            .collect()
    }

    /// The tuning slots of a module.
    fn tuning_rows(&self, node: &kudelma_core::Node) -> Vec<TuningRow> {
        /// The most characters of a tuning's name the row shows.
        const SHOWN: usize = 32;
        let slots = node.descriptor.data.iter().enumerate();
        slots
            .filter(|(_, spec)| spec.saved && spec.kind == kudelma_core::DataKind::Tuning)
            .map(|(index, spec)| {
                let tuning = node.data(index).and_then(kudelma_core::SlotData::tuning);
                let words = |name: &str| match tuning {
                    None => "None".to_string(),
                    Some(tuning) => {
                        let notes = crate::tuning_import::notes(tuning.tuning().count());
                        match tuning.period_word() {
                            // A period in cents says its unit; a ratio stays
                            // as written.
                            Some(period) => {
                                let unit = if period.contains('.') { " cents" } else { "" };
                                let period = kudelma_patch::data::name::shown(period);
                                format!("{name}, {notes}, period {period}{unit}")
                            }
                            None => format!("{name}, {notes}"),
                        }
                    }
                };
                let whole = tuning.map_or(String::new(), |tuning| tuning.name().to_string());
                let mut cut: String = whole.chars().take(SHOWN).collect();
                if whole.chars().count() > SHOWN {
                    cut.push('…');
                }
                TuningRow {
                    index,
                    name: spec.name,
                    label: spec.label,
                    description: spec.description,
                    text: words(&cut),
                    whole: words(&whole),
                    holds: tuning.is_some(),
                }
            })
            .collect()
    }

    /// The assignments on a parameter, in engine order
    /// (`docs/design/modulation.md`, Seeing assignments).
    fn assignment_rows(&self, names: &modulation::Names<'_>, module: u32, index: usize) -> Vec<AssignmentRow> {
        let graph = self.session.controller.graph();
        modulation::on_param(graph, ModuleId(module), index)
            .into_iter()
            .map(|(id, a)| {
                let own = modulation::source_polarity(graph, a.source);
                AssignmentRow {
                    id,
                    source: names.source(a.source),
                    depth: a.depth,
                    depth_text: modulation::depth_text(a.depth),
                    polarity: PolarityChoice::of(a.polarity, own),
                    polarities: PolarityChoice::options(own),
                    enabled: a.enabled,
                    typing: self
                        .session
                        .value_draft
                        .as_ref()
                        .filter(|draft| draft.depth() == Some(id))
                        .map(|draft| ValueField {
                            text: draft.draft.text.clone(),
                            editing: true,
                            error: draft.draft.error().map(str::to_string),
                        }),
                }
            })
            .collect()
    }

    /// Every output at the level of `tile`, for the assignment chooser on
    /// the parameter `index` of `module`: the tile's own, or the inner
    /// module a surface or a slot's row edits, which a source on the tile's
    /// level assigns (sub-patches.md). One that already drives the
    /// parameter cannot be picked.
    pub(crate) fn sources(
        &self,
        names: &modulation::Names<'_>,
        tile: u32,
        module: u32,
        index: usize,
    ) -> Vec<SourceRow> {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        // Only the tile's level's modules: nothing crosses a level (rule 4).
        let level = hierarchy.level_of(ModuleId(tile));
        modulation::sources(graph)
            .into_iter()
            .filter(|source| hierarchy.level_of(source.module) == level)
            .map(|source| SourceRow {
                source,
                name: names.source(source),
                enabled: !modulation::exists(graph, source, ModuleId(module), index),
            })
            .collect()
    }

    /// **Drives**: what each output of `module` drives. Lines for
    /// assignments that are off say "off", so the state does not rest on
    /// colour alone.
    fn drives(&self, names: &modulation::Names<'_>, module: u32) -> Vec<DrivesGroup> {
        let graph = self.session.controller.graph();
        let Some(node) = graph.node(ModuleId(module)) else {
            return Vec::new();
        };
        modulation::drives(graph, ModuleId(module))
            .into_iter()
            .map(|(port, assignments)| DrivesGroup {
                output: node.descriptor.outputs.get(port).map_or("?", |p| p.label),
                lines: assignments
                    .into_iter()
                    .map(|(id, a)| {
                        let mut line = format!(
                            "{}, {}",
                            names.target(a.target, a.param),
                            modulation::depth_text(a.depth)
                        );
                        if !a.enabled {
                            line.push_str(" (off)");
                        }
                        DrivesLine {
                            id,
                            target: a.target.0,
                            text: line,
                            enabled: a.enabled,
                        }
                    })
                    .collect(),
            })
            .collect()
    }
}

/// Whether an audio row's audio is playing: it is not loading, and the
/// engine reads it at `rate`, so the row does not say "silent".
fn row_plays(loading: bool, data: &SlotData, limits: &kudelma_core::BufferSpec, rate: f32) -> bool {
    !loading && matches!(data, SlotData::Buffer(buffer) if buffer.plays_at(limits, rate))
}

/// An audio row's `text`, with "left channel plays" after a stereo
/// recording in the Buffer Reader, which plays mono until a stereo recording
/// widens it (buffer-reader.md, Status and rule 15). Only while it `plays`:
/// a row that is loading names the new file, and a silent one plays nothing.
fn with_left_channel(text: String, descriptor: &ModuleDescriptor, data: &SlotData, plays: bool) -> String {
    let stereo = matches!(data, SlotData::Buffer(buffer) if buffer.channels() > 1);
    if descriptor.id == sample::READER.id && stereo && plays {
        format!("{text}, left channel plays")
    } else {
        text
    }
}

/// A mode's name in the inspector and the snapshot.
fn mode_name(mode: MidiMode) -> &'static str {
    match mode {
        MidiMode::Absolute => "Absolute",
        MidiMode::Pickup => "Pickup",
        MidiMode::Relative(_) => "Relative",
    }
}

/// The encoding of a Relative mode.
fn encoding_of(mode: MidiMode) -> Option<MidiEncoding> {
    match mode {
        MidiMode::Relative(encoding) => Some(encoding),
        _ => None,
    }
}

/// An encoding's name in the inspector and the snapshot.
fn encoding_name(encoding: MidiEncoding) -> &'static str {
    match encoding {
        MidiEncoding::Offset64 => "Offset 64",
        MidiEncoding::TwosComplement => "Two's complement",
        MidiEncoding::SignBit => "Sign bit",
    }
}

/// The value of parameter `index` of `module`, or 0 when it is gone.
fn row_value(graph: &kudelma_core::Graph, module: ModuleId, index: usize) -> f32 {
    graph
        .node(module)
        .and_then(|n| n.params.get(index).copied())
        .unwrap_or(0.0)
}

/// The Member row's label: `Member: 2 (Square)`, naming the chosen member
/// (sub-patches.md, The editor for modes).
fn member_label(hierarchy: &kudelma_patch::Hierarchy, instance: ModuleId, value: f32) -> String {
    let members = hierarchy.members_of(instance);
    let n = (value.round().max(1.0) as usize).min(members.len().max(1));
    match members.get(n - 1).and_then(|m| hierarchy.tile_name(*m)) {
        Some(name) => format!("Member: {n} ({name})"),
        None => format!("Member: {n}"),
    }
}

/// A sub-patch tile's port names as the tile shows them, with a capital
/// first letter.
fn shown_ports<T>(ports: &[(T, String)]) -> Vec<String> {
    ports
        .iter()
        .map(|(_, name)| crate::chord_words::capitalised(name))
        .collect()
}

/// A stack's spread rows: one per exposed item, with its amount or 0.
fn spread_rows(hierarchy: &kudelma_patch::Hierarchy, instance: ModuleId) -> Vec<SpreadRow> {
    let (Some(definition), Some(modes)) = (hierarchy.definition_of(instance), hierarchy.modes_of(instance)) else {
        return Vec::new();
    };
    if modes.mode != kudelma_patch::Mode::Stack {
        return Vec::new();
    }
    definition
        .exposed
        .iter()
        .filter(|e| e.param().is_some() && !kudelma_patch::Hierarchy::is_member_entry(e))
        .map(|e| SpreadRow {
            name: e.name.clone(),
            amount: modes.spread.get(&e.name).copied().unwrap_or(0.0),
        })
        .collect()
}

/// The name of the surface of the sub-patch tile `id`, as its row's own
/// button says it. A tile inside a sub-patch of the same name says which is
/// which, on the enclosing button `outer` too.
fn surface_names(hierarchy: &kudelma_patch::Hierarchy, id: ModuleId, outer: Option<&mut ExposureRow>) -> String {
    let mut surface = surface_name(&hierarchy.tile_name(id).unwrap_or_default());
    if let Some(outer) = outer
        && outer.surface == surface
    {
        surface.push_str(" (this tile)");
        outer.surface.push_str(" (outer)");
    }
    surface
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[cfg(test)]
mod link_tests;

/// Why parameter `index` of module `id` does nothing now, as the inspector
/// and a sub-patch's surface say it: "Not used in AD" while the module's
/// mode does not use it, or the reason a cable that overrides the mode
/// gives (ADR-0066). `None` while it is in use.
pub(crate) fn unused_text(graph: &kudelma_core::Graph, id: ModuleId, index: usize) -> Option<String> {
    let node = graph.node(id)?;
    let d = node.descriptor;
    let spec = d.params.get(index)?;
    // A cable that overrides the mode leaves the mode, and what it
    // names, unused (ADR-0066).
    let cabled = |input| {
        graph
            .source_of(kudelma_core::InputRef {
                module: id,
                port: input,
            })
            .is_some()
    };
    let by_cable = d.cable_unused_text(spec.name, cabled);
    by_cable.or_else(|| {
        (!d.is_shown(index, &node.params)).then(|| {
            let mode = spec.options.shown_when.and_then(|w| d.param_index(w.param));
            match mode.map(|m| (&d.params[m], d.effective_value(m, &node.params))) {
                Some((mode, value)) => match mode.choice_name(value) {
                    Some(choice) => format!("Not used in {choice}"),
                    // An on and off switch, such as Scope's Auto.
                    None => format!(
                        "Not used while {} is {}",
                        mode.label,
                        if value >= 0.5 { "on" } else { "off" }
                    ),
                },
                None => "Not used in this mode".to_string(),
            }
        })
    })
}
