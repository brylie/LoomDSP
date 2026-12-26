//! Builds the canvas scene from the engine graph.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use crate::clip::ClipHolds;
use kudelma_canvas::{
    BandsView, CableView, CableWidth, HoverText, ModulationView, ModuleView, NameSide, PanelValues, PanelView,
    PartText, PartValue, PortShape, PortSymbol, PortView, Reading, Scene, TransportSignal, WidgetValue, WidgetView,
    WidgetViewKind,
};
use kudelma_core::ModuleNames;
use kudelma_core::{
    Controller, DisplayKind, Graph, InputRef, ModuleDescriptor, ModuleId, Node, OutputRef, PanelSpan, ParamKey,
    ParamSpec, PortDefault, PortSpec, ProbeTarget, SignalType, WidgetKind, closed_lines, param,
};
use kudelma_modules::{display, structure};
use kudelma_patch::subpatch::{INPUT_OUT, OUTPUT_IN};
use kudelma_patch::{Direction, End, Hierarchy, ItemRef, ModulePath, Tile};
use kudelma_style::SignalRole;
use kudelma_ui_core::Point;
use std::collections::{BTreeMap, BTreeSet};

mod driven;
mod face_fill;
mod live_curves;
mod live_positions;
mod live_shape;
mod port_view;
mod sounding;
use driven::{driven_run, driven_tiles};
pub(crate) use face_fill::update_drawn_waves;
use face_fill::{fill_any_face, fill_face};
use port_view::{output_indexes, port_view};

pub(crate) use driven::{driven_ports, driven_toggle};
pub(crate) use live_curves::update_live_curves;
pub(crate) use live_positions::{HeldPositions, LiveSource};
pub(crate) use sounding::update_sounding;

/// Light and meter values by module and widget, including the right meter side.
pub type ShownValues = BTreeMap<(u32, usize), (f32, f32, Option<(f32, f32)>)>;

/// The display values a module's own texts read, by module: its readouts'
/// own text and its spoken line, from one reading of the light thread's
/// (`lights::TEXTS`). A module not in it reads 0 for each, as before its
/// first reading.
pub type TextValues = BTreeMap<u32, [f32; kudelma_core::MAX_DISPLAYS]>;

/// The text values among the lights the light thread last sent.
pub fn text_values(lights: &BTreeMap<crate::lights::Light, f32>) -> TextValues {
    let mut texts = TextValues::new();
    for (&(module, widget, read), &value) in lights {
        if widget == crate::lights::TEXTS && read < kudelma_core::MAX_DISPLAYS {
            texts.entry(module).or_default()[read] = value;
        }
    }
    texts
}

/// Each face's lowest and highest reading over the last second, in Hz, by
/// module, widget, and the index of the handle parameter it moves, while
/// motion is reduced (module-faces.md, The band).
pub type FaceRanges = BTreeMap<(u32, usize, usize), [f32; 2]>;

/// The role of a signal type (ADR-0007, ADR-0052): the scene's ports and
/// cables hold it, and the canvas draws it in the role's colour from the
/// style definition (ADR-0054). A trigger is a Gate port and a level a
/// Modulation port, so five types make five roles.
pub fn signal_role(signal: SignalType) -> SignalRole {
    match signal {
        SignalType::Audio => SignalRole::Audio,
        SignalType::Modulation => SignalRole::Modulation,
        SignalType::Pitch => SignalRole::Pitch,
        SignalType::Gate => SignalRole::Gate,
        SignalType::Phase => SignalRole::Phase,
    }
}

/// The jack shape of a signal type (ADR-0052, rule 2): Audio a circle,
/// Modulation a diamond, Pitch a pill, Gate a square, and Phase a ring with
/// a hand, so each type differs by shape as well as colour (NFR-UX-03).
/// The style definition holds the map (`SignalRole::jack`), so the token
/// export reports it.
pub(crate) fn signal_shape(signal: SignalType) -> PortShape {
    signal_role(signal).jack()
}

/// A signal role's word, as a port's name and hover text say it.
pub(crate) fn role_word(role: SignalRole) -> &'static str {
    match role {
        SignalRole::Audio => "audio",
        SignalRole::Modulation => "modulation",
        SignalRole::Pitch => "pitch",
        SignalRole::Gate => "gate",
        SignalRole::Phase => "phase",
    }
}

/// What a port is, in words: its type and its side, such as "audio
/// input", or only its side when its module is unknown and it has no type.
pub(crate) fn port_kind(role: Option<SignalRole>, output: bool) -> String {
    let side = if output { "output" } else { "input" };
    match role {
        Some(role) => format!("{} {side}", role_word(role)),
        None => side.to_string(),
    }
}

/// Gives every port its connection line: its type and side, whether a
/// cable reaches it, and for an unconnected input of a known module what it
/// reads, its normal (ADR-0043): "Audio input. Not connected, reads 0." So
/// the hover text says what the jack's shape and fill show
/// (visual-system.md, Jacks).
fn describe_connections(modules: &mut [ModuleView], cables: &[CableView], graph: &kudelma_core::Graph) {
    let connected: BTreeSet<(u32, bool, usize)> = cables
        .iter()
        .flat_map(|c| [(c.from.0, true, c.from.1), (c.to.0, false, c.to.1)])
        .collect();
    for module in modules {
        let node = graph.node(ModuleId(module.id));
        let unknown = module.unknown;
        for (output, ports) in [(false, &mut module.inputs), (true, &mut module.outputs)] {
            for (index, port) in ports.iter_mut().enumerate() {
                let role = (!unknown).then_some(port.signal);
                let kind = port_kind(role, output);
                let mut kind = kind[..1].to_uppercase() + &kind[1..];
                kind.push('.');
                let plugged = connected.contains(&(module.id, output, index));
                let mut line = if plugged {
                    format!("{kind} Connected")
                } else {
                    // What plays now: the normal, or what the mode plays
                    // with no cable (ADR-0066).
                    let normal = node
                        .filter(|n| !output && index < n.descriptor.inputs.len())
                        .map(|n| format!(", {}", n.descriptor.unplugged_text(index, &n.params)))
                        .unwrap_or_default();
                    format!("{kind} Not connected{normal}")
                };
                match node.filter(|n| !output && index < n.descriptor.inputs.len()) {
                    Some(n) => add_cable_words(
                        &mut line,
                        n.descriptor,
                        graph,
                        (ModuleId(module.id), index),
                        plugged,
                        true,
                    ),
                    None => line.push('.'),
                }
                let port_use = crate::faces::lamps::port_use(graph, ModuleId(module.id), output, index);
                port.unused = port_use.as_ref().is_some_and(|port_use| port_use.unused);
                if let Some(port_use) = port_use {
                    line.push_str(&format!(" {}.", port_use.words));
                }
                port.hover.connection = Some(line);
            }
        }
    }
}

/// Ends an input's connection line, "Connected" or "Not connected, ...",
/// with what a cable that overrides the mode means (ADR-0066): a cabled
/// input that drives the module in every mode says so, and an
/// input such a cable leaves unused says that. With `stop`, each sentence
/// ends in a full stop, as the hover text and the inspector write it;
/// without, the line has none at its end, as the screen reader's
/// description has none. The three end their line here, so they say the
/// same.
pub(crate) fn add_cable_words(
    line: &mut String,
    d: &ModuleDescriptor,
    graph: &kudelma_core::Graph,
    (module, input): (ModuleId, usize),
    plugged: bool,
    stop: bool,
) {
    if plugged && let Some(words) = d.cabled_text(input) {
        line.push_str(", ");
        line.push_str(words);
    }
    let cabled = |port| graph.source_of(kudelma_core::InputRef { module, port }).is_some();
    let unused = d.cable_unused_text(d.inputs[input].name, cabled);
    if stop || unused.is_some() {
        line.push('.');
    }
    if let Some(unused) = unused {
        line.push(' ');
        line.push_str(&unused);
        if stop {
            line.push('.');
        }
    }
}

/// The name of the sub-patch's icon, a box inside a box: a sub-patch has
/// no family, so the app names it (visual-system.md, Family icons).
pub const SUB_PATCH_ICON: &str = "sub_patch";

/// The word for the family an icon stands for: the family's name, or
/// "Sub-patch". The word a screen reader hears beside the icon, which is
/// decorative (visual-system.md, Family icons).
pub fn family_word(icon: &str) -> Option<&'static str> {
    if icon == SUB_PATCH_ICON {
        return Some("Sub-patch");
    }
    kudelma_core::Family::ALL
        .into_iter()
        .find(|family| family.icon() == icon)
        .map(kudelma_core::Family::label)
}

/// Adds the same width hint to direct and sub-patch output ports.
fn append_width(hover: &mut HoverText, width: kudelma_core::Width) {
    if let Some(label) = width_label(width) {
        hover.description.push(' ');
        hover.description.push_str(&label);
        hover.description.push('.');
    }
}

/// A non-mono width as the port hover and inspector name it.
pub(crate) fn width_label(width: kudelma_core::Width) -> Option<String> {
    match (width.voices > 1, width.sides == 2) {
        (true, true) => Some(format!("{} voices, stereo", width.voices)),
        (true, false) => Some(format!("{} voices", width.voices)),
        (false, true) => Some("Stereo".to_string()),
        (false, false) => None,
    }
}

/// The transport signal an input follows while it has no cable, if its
/// default is one (clock.md, Default inputs).
fn transport_default(spec: &PortSpec) -> Option<TransportSignal> {
    match spec.default {
        PortDefault::BarPhase => Some(TransportSignal::BarPhase),
        PortDefault::BeatPhase => Some(TransportSignal::BeatPhase),
        PortDefault::Playing => Some(TransportSignal::Playing),
        PortDefault::TransportReset => Some(TransportSignal::Reset),
        PortDefault::Value(_) | PortDefault::OwnPhase => None,
    }
}

/// One parameter's text, for an edge of an XY pad or a handle of a range.
fn part_text(d: &ModuleDescriptor, name: &str) -> PartText {
    d.params
        .iter()
        .find(|p| p.name == name)
        .map_or_else(PartText::default, |p| PartText {
            label: p.label.to_string(),
            hover: HoverText::new(p.label, p.description, p.name),
        })
}

/// The canvas view of a module's panel (ADR-0013). Controls show their
/// parameter's label, meters their output's, and lights their display
/// value's, each with its description as hover text
/// (port-and-parameter-text.md, Display values).
fn panel_view(d: &ModuleDescriptor, values: &[f32]) -> PanelView {
    let widgets = d
        .panel
        .widgets
        .iter()
        .map(|w| {
            let kind = match w.kind {
                WidgetKind::XyPad { y, corners } => WidgetViewKind::XyPad {
                    parts: Box::new([part_text(d, w.bind()), part_text(d, y)]),
                    corners: corners.map(|names| output_indexes(d, names)),
                },
                WidgetKind::Range { high, vertical } => WidgetViewKind::Range {
                    vertical,
                    name: NameSide::Above,
                    parts: Box::new([part_text(d, w.bind()), part_text(d, high)]),
                },
                WidgetKind::Meter if w.beside.is_some() => port_meter_view(d, w),
                WidgetKind::Meter => WidgetViewKind::Meter {
                    zero: d.meter_display(w).map_or(0.0, |display| display.range.zero()),
                    clips: d.meter_display(w).is_none(),
                    strip: d
                        .panel
                        .widgets
                        .iter()
                        .any(|w| matches!(w.kind, WidgetKind::Fader { meters: Some(_), .. })),
                },
                WidgetKind::Readout {
                    width,
                    height,
                    status,
                    strip,
                    lines,
                    ..
                } => WidgetViewKind::Readout {
                    width,
                    height,
                    status: status.is_some(),
                    strip,
                    lines,
                },
                WidgetKind::Scope => WidgetViewKind::Scope {
                    signal: declared_signal(d, w.bind()),
                },
                WidgetKind::LevelHistory => WidgetViewKind::LevelHistory,
                WidgetKind::Spectrum => WidgetViewKind::Spectrum,
                WidgetKind::XyScope { state, .. } => WidgetViewKind::XyScope {
                    // A state is no port, so it takes the colour of what the
                    // module makes from it: its first output.
                    signal: if state {
                        d.outputs
                            .first()
                            .map_or(SignalRole::Audio, |port| signal_role(port.signal))
                    } else {
                        declared_signal(d, w.bind())
                    },
                },
                WidgetKind::Face { face, width, height } => {
                    WidgetViewKind::Face(Box::new(crate::faces::tile_view(d, w, (face, width, height), values)))
                }
                WidgetKind::Shape { width, decorative, .. } => WidgetViewKind::Shape {
                    width,
                    decorative,
                    signal: d
                        .outputs
                        .iter()
                        .find(|port| port.name == w.bind())
                        .map(|port| signal_role(port.signal)),
                },
                WidgetKind::Grid { spec } => WidgetViewKind::Grid(Box::new(crate::data_widgets::grid_view(
                    d,
                    w,
                    spec,
                    kudelma_core::ScaleTables::DEFAULT.tuning.count(),
                    values,
                ))),
                WidgetKind::Crossings { spec } => WidgetViewKind::Crossings(Box::new(crate::crossings::view(d, spec))),
                WidgetKind::Curve { spec } => {
                    WidgetViewKind::Curve(Box::new(crate::data_widgets::curve_view(spec, d.outputs)))
                }
                WidgetKind::GridShow => crate::data_widgets::picker_view(),
                // A ring's length is its parameter's value now.
                WidgetKind::Ring { steps } => WidgetViewKind::Ring {
                    steps: d
                        .param_index(steps)
                        .and_then(|index| values.get(index))
                        .map_or(0, |&value| value.round().clamp(0.0, f32::from(u16::MAX)) as u16),
                },
                WidgetKind::ChordField { field } => crate::chord_lists::list_view(field),
                WidgetKind::Keys { .. } => WidgetViewKind::Keys,
                kind if w.is_control() => {
                    let spec = d.param_index(w.bind()).and_then(|index| d.control_spec(index, values));
                    crate::surface::view_kind(kind, d.id, spec.as_ref())
                }
                // Light, and any kind this app does not draw yet.
                _ => WidgetViewKind::Light {
                    name: NameSide::Above,
                    beside: w.beside.and_then(|port| d.output_index(port)),
                },
            };
            let kind = match (kind, w.letter) {
                (WidgetViewKind::Toggle { name, .. }, Some(letter)) => WidgetViewKind::Toggle {
                    letter: Some(letter),
                    name,
                },
                (kind, _) => kind,
            };
            let row = w.beside.filter(|_| w.is_control()).and_then(|port| d.input_index(port));
            let kind = kind.named(if let Some(row) = row {
                NameSide::InPortRow(row)
            } else if d.in_title_band(w) {
                NameSide::OnFace
            } else if d.names_below(w, values) {
                NameSide::Below
            } else {
                NameSide::Above
            });
            let (label, hover) = if matches!(w.kind, WidgetKind::Keys { .. } | WidgetKind::Crossings { .. }) {
                // No caption and no hover text of the whole: the name on the
                // C key says where the keys are, and a crossing grid's
                // headings and cells name its parts (panel-widgets.md).
                ("", HoverText::default())
            } else if w.kind == WidgetKind::Cases {
                // No caption: the number for the same parameter has it. Each
                // square says its own case.
                ("", HoverText::default())
            } else if w.is_control() {
                let param = d.params.iter().find(|p| p.name == w.bind());
                param.map_or((w.bind(), HoverText::default()), |p| {
                    (p.label, HoverText::new(p.label, p.description, p.name))
                })
            } else if let WidgetKind::Shape { label, .. } = w.kind {
                let output = d.outputs.iter().find(|p| p.name == w.bind());
                output.map_or((label, HoverText::default()), |p| {
                    (label, HoverText::new(label, p.description, p.name))
                })
            } else if w.shows_grid().is_some() {
                crate::data_widgets::picker_words()
            } else if let Some((_, field)) = w.picks_chord() {
                crate::chord_lists::list_words(field)
            } else if let Some(slot) = w.data_slot() {
                // A step grid of one lane has its lane's name as its
                // caption; one of more lanes names them in a column and has
                // none. A curve's caption is its slot's label. Its hover
                // text is its slot's. Bars are read as one picture, whose
                // words name the lane, so they have none either.
                let slot = d.data.iter().find(|s| s.name == slot);
                let caption = match w.kind {
                    WidgetKind::Grid { spec } if matches!(spec.layout, kudelma_core::GridLayout::Bars { .. }) => "",
                    WidgetKind::Grid { spec } if spec.lanes.len() == 1 => spec.lanes[0].label,
                    WidgetKind::Curve { .. } => slot.map_or("", |s| s.label),
                    _ => "",
                };
                slot.map_or((caption, HoverText::default()), |s| {
                    (caption, HoverText::new(s.label, s.description, s.name).titled(s.label))
                })
            } else if w.kind == WidgetKind::Meter && w.beside.is_some() {
                // It says what it measures, and its value line the peak
                // (module-faces.md, The meter in a port row).
                ("", HoverText::default().titled(port_meter_words(d, w)))
            } else if let Some(port) = w.beside.and_then(|port| d.outputs.iter().find(|p| p.name == port)) {
                // A lamp beside a jack draws no caption, and its hover text
                // is its port's, as one output has one name (module-faces.md,
                // A lamp beside one jack).
                (
                    "",
                    HoverText::new(port.label, port.description, port.name).titled(port.label),
                )
            } else if matches!(w.kind, WidgetKind::Ring { .. }) {
                // A ring draws no caption, as the row beside it names it; its
                // caption names its node and titles its hover text
                // (panel-widgets.md, Ring).
                let display = d.displays.iter().find(|v| v.name == w.bind());
                let name = w.caption.or(display.map(|v| v.label)).unwrap_or("");
                let about = display.map_or("", |v| v.description);
                ("", HoverText::new(name, about, w.bind()).titled(name))
            } else if let Some(face) = w.face_spec() {
                // A face says how to use it where its picture does not show
                // it (module-faces.md, Divide near zero, The slopes face).
                let how = crate::faces::hover_how(d, face);
                ("", HoverText::new("", &how, "").titled(d.name))
            } else if let WidgetKind::XyScope { state: true, .. } = w.kind {
                // A scope of the module's state has no output to take its
                // words from, and no caption, as a framed display has none
                // (panel-widgets.md, XY scope, A module's state).
                ("", HoverText::new("State", STATE_SCOPE_HOVER, "").titled("State"))
            } else if w.shows_output() && d.meter_display(w).is_none() {
                // A display's text is its output's: two texts for one signal
                // could disagree. A display drawn in a frame has no caption:
                // the frame fills the widget.
                let output = d.outputs.iter().find(|p| p.name == w.bind());
                let framed = matches!(
                    w.kind,
                    WidgetKind::Scope | WidgetKind::LevelHistory | WidgetKind::Spectrum | WidgetKind::XyScope { .. }
                );
                let caption = |label| if framed { "" } else { label };
                output.map_or((caption(w.bind()), HoverText::default()), |p| {
                    (
                        caption(p.label),
                        HoverText::new(p.label, p.description, p.name).titled(p.label),
                    )
                })
            } else if let Some(slot) = d.data.iter().find(|s| s.name == w.bind()) {
                // A readout of a data slot, such as a Send's name, takes the
                // slot's label and description (panel-widgets.md, Readout).
                (slot.label, HoverText::new(slot.label, slot.description, slot.name))
            } else {
                let display = d.displays.iter().find(|v| v.name == w.bind());
                display.map_or((w.bind(), HoverText::default()), |v| {
                    (v.label, HoverText::new(v.label, v.description, v.name))
                })
            };
            // The letter and the symbol say it in place of a name, so the
            // name leads the hover text.
            let marked = matches!(w.kind, WidgetKind::Number { symbol: Some(_) }) || w.letter.is_some();
            // A short caption, such as "1" under a mixer strip, keeps the
            // full name as the hover text's title.
            let caption = w.caption.or_else(|| d.mode_caption(w, values));
            let short = caption.is_some_and(|caption| caption != label);
            let hover = if marked || short { hover.titled(label) } else { hover };
            WidgetView {
                kind,
                x: w.x,
                y: w.y,
                // A widget can caption itself, such as "1" under a mixer
                // strip; the hover text keeps the full label. A meter's peak
                // hold readout takes its caption's row.
                // A ring's caption names its node, not drawn.
                label: if (w.kind == WidgetKind::Meter && d.meter_display(w).is_none())
                    || matches!(w.kind, WidgetKind::Ring { .. })
                    || marked
                {
                    String::new()
                } else {
                    caption.unwrap_or(label).to_string()
                },
                hover,
                hidden: false,
                exposed: false,
                inert: false,
                unused: None,
                given_size: (w.width.is_some()
                    || w.height.is_some()
                    || w.letter.is_some()
                    || w.level
                    || w.beside.is_some())
                .then(|| d.widget_size(w)),
                takes_modulation: d.widget_takes_modulation(w),
                level: w.level,
                joined: w.joined.map(str::to_string),
            }
        })
        .collect();
    // A label is read before the first widget, in the descriptor's order,
    // that stands beside it to its right or starts below it: a row's
    // heading before the row, a column's before the first row
    // (panel-widgets.md, Label).
    let labels = d
        .panel
        .labels
        .iter()
        .map(|label| kudelma_canvas::LabelView {
            x: label.x,
            y: label.y,
            width: label.width,
            centred: false,
            text: label.text.to_string(),
            before: d
                .panel
                .widgets
                .iter()
                .position(|w| {
                    let beside = w.y + d.widget_size(w).1 > label.y && w.x >= label.x + label.width;
                    (beside && w.y <= label.y) || w.y > label.y
                })
                .unwrap_or(d.panel.widgets.len()),
            frames_before: 0,
            frame: None,
        })
        .collect();
    PanelView {
        width: d.panel.width,
        height: d.panel.height,
        widgets,
        labels,
        beside_ports: d.panel.beside_ports,
        half_right: d.panel.half_right.to_vec(),
        bands: d.panel.bands.map(|bands| BandsView {
            symbols: bands
                .symbols
                .iter()
                .map(|symbol| match symbol {
                    kudelma_core::PortSymbol::Gate => PortSymbol::Gate,
                    kudelma_core::PortSymbol::Value => PortSymbol::Value,
                    kudelma_core::PortSymbol::Accent => PortSymbol::Accent,
                })
                .collect(),
            rows: bands.rows.to_vec(),
            from: bands.from,
        }),
        ..PanelView::default()
    }
}

/// The signal a module's output declares, or audio for one it does not have.
pub(crate) fn declared_signal(d: &ModuleDescriptor, output: &str) -> SignalRole {
    d.outputs
        .iter()
        .find(|port| port.name == output)
        .map_or(SignalRole::Audio, |port| signal_role(port.signal))
}

/// The signal a scope on the output `output` of module `id` shows, on its own
/// tile and on a sub-patch's surface: on a module that passes its one input on
/// to its one output, as Scope does, the signal of the output cabled into it,
/// so the line matches the cable. With nothing cabled in, and on any other
/// module, the type the output declares (panels.md, Drawing the scope trace).
pub(crate) fn scope_signal(
    graph: &kudelma_core::Graph,
    id: ModuleId,
    d: &ModuleDescriptor,
    output: &str,
) -> SignalRole {
    if d.inputs.len() == 1
        && d.outputs.len() == 1
        && let Some(from) = graph.source_of(InputRef { module: id, port: 0 })
        && let Some(port) = (graph.node(from.module)).and_then(|node| node.descriptor.outputs.get(from.port))
    {
        return signal_role(port.signal);
    }
    declared_signal(d, output)
}

/// Gives the curves on the panel of `d` that run over bars the snap grid of
/// the bar the patch plays, `signature` (panel-widgets.md, Curve, Snap).
fn snap_to_the_bar(signature: kudelma_core::TimeSignature, d: &ModuleDescriptor, panel: &mut PanelView) {
    for (w, view) in d.panel.widgets.iter().zip(&mut panel.widgets) {
        if let (kudelma_core::WidgetKind::Curve { spec }, WidgetViewKind::Curve(curve)) = (&w.kind, &mut view.kind) {
            curve.snap = crate::data_widgets::snap_steps(spec.snap, signature);
        }
    }
}

/// Lays out the keys grids on the panel of `d`, whose parameters are at
/// `values`, for a tuning of `steps` steps
/// (panel-widgets.md, Step grid, Layouts, Keys).
fn lay_out_notes(steps: usize, d: &ModuleDescriptor, values: &[f32], panel: &mut PanelView) {
    for (w, view) in d.panel.widgets.iter().zip(&mut panel.widgets) {
        if let (kudelma_core::WidgetKind::Grid { spec }, WidgetViewKind::Grid(grid)) = (&w.kind, &mut view.kind) {
            **grid = crate::data_widgets::grid_view(d, w, spec, steps, values);
        }
    }
}

/// Gives the scopes on the panel of module `id` the signal they show.
fn show_cabled_signal(graph: &kudelma_core::Graph, id: ModuleId, d: &ModuleDescriptor, panel: &mut PanelView) {
    for (w, view) in d.panel.widgets.iter().zip(&mut panel.widgets) {
        if let WidgetViewKind::Scope { signal } = &mut view.kind {
            *signal = scope_signal(graph, id, d, w.bind());
        }
    }
}

/// The panel for a module with these parameter values: widgets whose mode
/// does not use them are hidden, and the panel closes up around them
/// (ADR-0030, panels.md, Panel layout, principle 5).
pub fn panel_for(d: &ModuleDescriptor, values: &[f32]) -> PanelView {
    let mut panel = panel_view(d, values);
    let displays: Vec<bool> = d
        .panel
        .widgets
        .iter()
        .map(|w| !w.is_control() && w.data_slot().is_none() && !d.is_widget_shown(w, values))
        .collect();
    if displays.iter().any(|&h| h) {
        close_up_columns(&mut panel, &displays);
    }
    let hidden: Vec<bool> = d
        .panel
        .widgets
        .iter()
        .map(|w| {
            let control = w.is_control() && d.param_index(w.bind()).is_some_and(|i| !d.is_shown(i, values));
            // A step grid or a curve closes up as a control does: its rows
            // go, and the tile keeps its width.
            control || (w.data_slot().is_some() && !d.is_widget_shown(w, values))
        })
        .collect();
    if hidden.iter().any(|&h| h) {
        close_up(&mut panel, &hidden);
    }
    panel
}

/// Hides the marked displays and removes the grid columns only they used, so
/// the panel gets narrower (panel-widgets.md, Level history). A hidden
/// display stays in the list, past the panel's new edge.
fn close_up_columns(panel: &mut PanelView, hidden: &[bool]) {
    for (widget, &h) in panel.widgets.iter_mut().zip(hidden) {
        widget.hidden = h;
    }
    let closed = closed_by(&panel.widgets, panel.width, |w| (w.x, w.size().0));
    for w in panel.widgets.iter_mut().filter(|w| !w.hidden) {
        w.x -= lines_before(&closed, w.x);
    }
    panel.width -= lines_before(&closed, panel.width);
    // Past the new edge, so nothing takes it for a widget beside another.
    for widget in panel.widgets.iter_mut().filter(|w| w.hidden) {
        widget.x = widget.x.max(panel.width);
    }
}

/// The width and height of a module's panel at its default values, in grid
/// units, which is the size a new tile gets.
pub fn default_panel_size(d: &ModuleDescriptor) -> (u8, u8) {
    d.panel_size(&[])
}

/// Hides the marked widgets and closes the panel up around them, keeping
/// its width (ADR-0030). A row that loses a widget closes its gap, each
/// widget keeps the gap it had to the next one, up to one unit more than
/// the row's smallest (the smallest alone when that would not fit), or what
/// two knobs' names need to stand centred, and the row is centred again in
/// the space it had. A number one grid row below knobs is in their row
/// (panels.md, Panel layout, principle 7), so it closes up with them. Grid
/// rows that only hidden widgets used are removed, so the panel gets
/// shorter.
pub fn close_up(panel: &mut PanelView, hidden: &[bool]) {
    for (widget, &h) in panel.widgets.iter_mut().zip(hidden) {
        widget.hidden |= h;
    }
    // Close up each row that lost a widget: rows are the widgets that start
    // on the same grid row, with a number one row below knobs joining them.
    let row_of: Vec<u8> = panel.widgets.iter().map(|w| layout_row(&panel.widgets, w)).collect();
    let rows: std::collections::BTreeSet<u8> = row_of
        .iter()
        .zip(hidden)
        .filter(|(_, h)| **h)
        .map(|(&row, _)| row)
        .collect();
    // A contour face and the controls in its title band keep their places:
    // the mode is the face's title at its top left, whatever else hides
    // (module-faces.md, The contour form).
    let pinned: Vec<bool> = panel.widgets.iter().map(|w| on_a_contour(&panel.widgets, w)).collect();
    for row in rows {
        let all: Vec<usize> = (0..panel.widgets.len())
            .filter(|&i| row_of[i] == row && !pinned[i])
            .collect();
        let start = all.iter().map(|&i| panel.widgets[i].x).min().unwrap_or(0);
        let end = all
            .iter()
            .map(|&i| panel.widgets[i].x + panel.widgets[i].size().0)
            .max()
            .unwrap_or(0);
        // The smallest gap the panel left between two widgets of the row is
        // kept between the widgets that stay, so a caption that used it is
        // not cut. Touching widgets keep touching. Two widgets that share a
        // place (panels.md, A shared place) leave no gap, so only pairs
        // that stand apart count.
        let mut placed = all.clone();
        placed.sort_by_key(|&i| panel.widgets[i].x);
        let gap = placed
            .iter()
            .flat_map(|&a| placed.iter().map(move |&b| (a, b)))
            .filter_map(|(a, b)| {
                let (a, b) = (&panel.widgets[a], &panel.widgets[b]);
                (b.x >= a.x + a.size().0).then(|| b.x - (a.x + a.size().0))
            })
            .min()
            .unwrap_or(0);
        // Each widget that stays keeps the gap it had to the next widget
        // standing apart from it, up to one unit more than the row's
        // smallest gap: a unit the layout left for a long caption
        // ("Hardness" beside "Position") stays, and a wider space closes,
        // so the row still closes up and centres. A row that would not fit
        // so takes the smallest gap between every pair.
        let own_gap = |a: usize| {
            let a = &panel.widgets[a];
            placed
                .iter()
                .map(|&b| &panel.widgets[b])
                .filter(|b| b.x >= a.x + a.size().0)
                .map(|b| b.x - (a.x + a.size().0))
                .min()
                .unwrap_or(0)
                .min(gap + 1)
        };
        let shown: Vec<usize> = placed.iter().copied().filter(|&i| !panel.widgets[i].hidden).collect();
        let widths: u8 = shown.iter().map(|&i| panel.widgets[i].size().0).sum();
        let mut gaps: Vec<u8> = shown.iter().map(|&i| own_gap(i)).collect();
        gaps.pop();
        if widths.saturating_add(gaps.iter().sum()) > end - start {
            gaps.iter_mut().for_each(|g| *g = gap);
        }
        // A gap too narrow for the names of the two knobs beside it widens,
        // so each name stands centred under its own knob. The last name
        // must still fit before the edge.
        let named: Vec<u8> = (gaps.iter().zip(shown.windows(2)))
            .map(|(&gap, pair)| gap.max(gap_for_names(&panel.widgets[pair[0]], &panel.widgets[pair[1]])))
            .collect();
        let room = (end - start).checked_sub(widths.saturating_add(named.iter().sum()));
        let last = shown.last().map_or(0.0, |&i| past_its_knob(&panel.widgets[i]));
        // The tile reaches half a unit past its panel, and a name stops
        // short of its edge.
        let margin = kudelma_canvas::GRID * 0.5 - kudelma_style::DARK.chrome.space.gap;
        if room.is_some_and(|room| last <= f32::from(room.div_ceil(2)) * kudelma_canvas::GRID + margin) {
            gaps = named;
        }
        let used = widths.saturating_add(gaps.iter().sum());
        let mut x = start + (end - start - used.min(end - start)) / 2;
        for (n, &i) in shown.iter().enumerate() {
            panel.widgets[i].x = x;
            x += panel.widgets[i].size().0 + gaps.get(n).copied().unwrap_or(0);
        }
    }
    // Remove grid rows that no shown widget covers but a hidden one did.
    let closed = closed_by(&panel.widgets, panel.height, |w| (w.y, w.size().1));
    for w in panel.widgets.iter_mut().filter(|w| !w.hidden) {
        w.y -= lines_before(&closed, w.y);
    }
    // A row moved half a unit right moves up with its widgets, and goes
    // with them when they all hide (panels.md, Half a unit).
    panel.half_right = panel
        .half_right
        .iter()
        .filter(|row| !closed.contains(row))
        .map(|&row| row - lines_before(&closed, row))
        .collect();
    panel.height -= lines_before(&closed, panel.height);
}

/// The gap, in grid units, that knobs `a` and `b` side by side need for each
/// name to stand centred under its own knob with a space between the two
/// (panels.md, Panel layout, principle 5). 0 for any other pair.
fn gap_for_names(a: &WidgetView, b: &WidgetView) -> u8 {
    let (a, b) = (past_its_knob(a), past_its_knob(b));
    if a.max(b) <= 0.0 {
        return 0;
    }
    // Two names that both reach out get half the gap each, so the longer one
    // sets it.
    let reach = if a > 0.0 && b > 0.0 { 2.0 * a.max(b) } else { a + b };
    // The room a caption may give up in any row (panels.md, Captions): a
    // small shift off its knob, and a hair of the space beside it. The row
    // does not widen for that.
    let chrome = &kudelma_style::DARK.chrome.space;
    let space = chrome.gap - chrome.tight - chrome.hair;
    ((reach + space) / kudelma_canvas::GRID).ceil().max(0.0) as u8
}

/// How far the name of `w` reaches past each side of its knob, in world
/// units. Below 0 it stays inside, and it is far below for a widget that is
/// no knob, whose name is not under it.
fn past_its_knob(w: &WidgetView) -> f32 {
    if !matches!(w.kind, WidgetViewKind::Knob { .. }) {
        return f32::NEG_INFINITY;
    }
    let name = kudelma_canvas::text_width(&w.label, kudelma_style::DARK.canvas.text.label);
    (name - f32::from(w.size().0) * kudelma_canvas::GRID) * 0.5
}

/// True for a face with a title band, and for a widget that stands in
/// such a face's title band (module-faces.md, The title band).
fn on_a_contour(widgets: &[WidgetView], w: &WidgetView) -> bool {
    let band = |face: &WidgetView| match &face.kind {
        kudelma_canvas::WidgetViewKind::Face(view) => Some(view.archetype.band()).filter(|band| *band > 0),
        _ => None,
    };
    band(w).is_some()
        || widgets.iter().any(|face| {
            band(face).is_some_and(|band| {
                let (fw, _) = face.size();
                let (ww, wh) = w.size();
                w.x >= face.x && w.x + ww <= face.x + fw && w.y >= face.y && w.y + wh <= face.y + band
            })
        })
}

/// The lines a panel `count` lines long loses to its hidden widgets, where
/// `span` gives a widget's first line and how many it covers
/// ([`closed_lines`]).
fn closed_by(widgets: &[WidgetView], count: u8, span: impl Fn(&WidgetView) -> (u8, u8)) -> Vec<u8> {
    let spans: Vec<PanelSpan> = widgets
        .iter()
        .map(|w| {
            let (start, len) = span(w);
            PanelSpan {
                start,
                len,
                hidden: w.hidden,
            }
        })
        .collect();
    closed_lines(count, &spans)
}

/// How many of the `closed` lines come before `line`.
fn lines_before(closed: &[u8], line: u8) -> u8 {
    closed.iter().filter(|&&c| c < line).count() as u8
}

/// The layout row of `widget` among `widgets`: its own grid row, except that
/// a number one grid row below a knob stands beside the knobs and belongs to
/// their row (panels.md, Panel layout, principle 7). A knob is 3 rows high,
/// so a number there cannot be under one.
fn layout_row(widgets: &[WidgetView], widget: &WidgetView) -> u8 {
    let beside_knobs = matches!(widget.kind, WidgetViewKind::Number { .. })
        && widgets
            .iter()
            .any(|w| matches!(w.kind, WidgetViewKind::Knob { .. }) && w.y + 1 == widget.y);
    if beside_knobs { widget.y - 1 } else { widget.y }
}

/// Where port `id` is among the ports of its direction on the sub-patch
/// `level` is inside: "Input 2 of 3", in the order the sub-patch's tile
/// shows them. A port at the top level is no sub-patch's
/// (sub-patches.md, Ports).
fn port_place(hierarchy: &Hierarchy, level: &ModulePath, id: ModuleId, direction: Direction) -> String {
    let ports = hierarchy.level_ports(level, direction);
    match ports.iter().position(|(port, _)| *port == id) {
        Some(place) if !level.is_root() => {
            let side = match direction {
                Direction::Input => "Input",
                Direction::Output => "Output",
            };
            format!("{side} {} of {}", place + 1, ports.len())
        }
        _ => NO_PORT_PLACE.to_string(),
    }
}

/// The panel of a port's tile: one row that says `place`, in the middle.
fn port_place_panel(place: &str) -> PanelView {
    PanelView {
        width: PORT_PLACE_UNITS,
        height: 1,
        labels: vec![kudelma_canvas::LabelView {
            x: 0,
            y: 0,
            width: PORT_PLACE_UNITS,
            centred: true,
            text: place.to_string(),
            before: 0,
            frames_before: 0,
            frame: None,
        }],
        ..PanelView::default()
    }
}

/// What a port at the top level says.
const NO_PORT_PLACE: &str = "Not in a sub-patch";

/// The width of a port tile's words, in grid units: "Not in a sub-patch".
pub(crate) const PORT_PLACE_UNITS: u8 = 7;

/// The values the panel layout depends on: each mode parameter that some
/// `shown_when` names, by module (ADR-0030), and each that says what an
/// input plays unplugged or is called, since the port's texts follow it
/// (ADR-0066, and port-and-parameter-text.md, A label that follows a
/// mode). The app rebuilds the scene when this changes, which is a mode
/// click, never a knob turn.
pub fn mode_key(controller: &Controller) -> Vec<(u32, usize, i64)> {
    let mut key = Vec::new();
    for (id, node) in controller.graph().nodes() {
        let d = node.descriptor;
        for (index, p) in d.params.iter().enumerate() {
            if let Some(filter) = p.options.count_choices
                && let Some(count) = d.param_index(filter.param)
            {
                key.push((id.0, count, node.params[count].round() as i64));
            }
            // A parameter with no choices that sets an input's source
            // says the same words at every value (ADR-0078), so only a
            // mode's choice is part of the key.
            // The choice that picks the icon on the header (ADR-0110).
            let picks_icon = kudelma_style::icon_param(d.id) == Some(p.name);
            if picks_icon
                || p.options.shapes_graph
                || !p.options.input_labels.is_empty()
                || (p.options.unplugged.is_some() && !p.options.choices.is_empty())
            {
                key.push((id.0, index, node.params[index].round() as i64));
            }
            for (mode, _) in p.options.shown_when.into_iter().flat_map(|when| when.conditions()) {
                let Some(mode) = d.param_index(mode) else {
                    continue;
                };
                let value = node.params.get(mode).copied().unwrap_or(d.params[mode].default);
                key.push((id.0, mode, value.round() as i64));
            }
        }
        // The count of a lamp column says which of its ports are in use.
        if let Some((count, now)) = crate::faces::lamps::set_count(controller.graph(), id) {
            key.push((id.0, count, now.map_or(-1, |now| now as i64)));
        }
        for w in d.panel.widgets {
            // A button's caption says its mode.
            if let WidgetKind::Button { mode, .. } = w.kind
                && let Some(mode) = d.param_index(mode)
            {
                key.push((id.0, mode, node.params[mode].round() as i64));
            }
            // A grid's column says what each lane is for.
            if let WidgetKind::Grid { spec } = w.kind {
                for kind in spec.lanes.iter().filter_map(|lane| d.param_index(lane.kind?)) {
                    key.push((id.0, kind, node.params[kind].round() as i64));
                }
            }
            for (mode, _) in w.shown_when.into_iter().flat_map(|when| when.conditions()) {
                let Some(mode) = d.param_index(mode) else {
                    continue;
                };
                let value = node.params.get(mode).copied().unwrap_or(d.params[mode].default);
                key.push((id.0, mode, value.round() as i64));
            }
        }
    }
    key.dedup();
    // The steps of the patch's tuning, which lay out every keys grid. Read
    // from the tables, as an imported file changes them with no parameter.
    key.push((u32::MAX, 0, controller.graph().scale_tables().tuning.count() as i64));
    key
}

/// A control's position for the canvas: the knob position from 0 to 1, the
/// toggle state, or the choice's index.
pub fn control_position(kind: WidgetKind, spec: &ParamSpec, value: f32) -> f32 {
    let value = spec.effective_choice(value);

    if kind.is_mapped() {
        spec.normalize(value)
    } else {
        value - spec.min
    }
}

/// Where a knob's value arc starts, from 0 to 1: the place of 0 when the
/// span holds 0 inside it and 0 means "no change", so a value that goes
/// both ways shows which way and how far it has moved from rest; otherwise
/// the minimum, 0, as for an absolute value such as a note
/// (visual-system.md, Knobs).
pub fn arc_origin(spec: &ParamSpec) -> f32 {
    if spec.min < 0.0 && spec.max > 0.0 && !spec.options.arc_from_minimum {
        spec.normalize(0.0)
    } else {
        0.0
    }
}

/// The parameter value for a control position from the canvas. A position
/// that is exactly where one of `known` sits gives that value.
pub fn control_value(kind: WidgetKind, spec: &ParamSpec, position: f32, known: &[f32]) -> f32 {
    if !kind.is_mapped() {
        return spec.clamp(spec.min + position.round());
    }
    // A value that was set is not rounded to a step: 120.37 BPM stays 120.37.
    if let Some(value) = crate::param::known_at(spec, position, known) {
        return value;
    }
    let value = spec.denormalize(position);
    // A declared step lands on tenths of itself, because adding steps as
    // positions leaves rounding errors: 121 BPM would become 120.99998
    // (panel-widgets.md, Number). Multiplying and then dividing keeps tenths
    // exact where a multiply by 0.1 would not.
    match spec.options.key_step {
        Some(step) => {
            let per_unit = 10.0 / step;
            spec.clamp((value * per_unit).round() / per_unit)
        }
        None => value,
    }
}

/// Updates the live value of every panel widget: parameter values and
/// modulation marks for controls, and `shown` (position and peak, by module
/// and widget) for lights and meters. Values that did not change keep the generation, so the
/// canvas uploads nothing new.
pub fn update_panel_values(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    shown: &ShownValues,
) {
    update_panel_values_dragging(
        values,
        controller,
        hierarchy,
        shown,
        &TextValues::new(),
        &ClipHolds::default(),
        None,
        None,
        &crate::faces::FaceReadings::default(),
        &mut LiveSource::Now,
    );
}

/// Which tiles' live dots a refresh moves.
#[derive(Debug, Clone, Copy)]
pub enum LiveScope<'a> {
    /// Every tile's, for a reader that reads any control, such as the
    /// control channel's `sample`.
    All,
    /// Only the tiles with these module IDs, the ones on screen at a zoom
    /// where their controls are drawn (ui-layer.md, section 2, rule 8).
    Shown(&'a BTreeSet<u32>),
}

impl LiveScope<'_> {
    /// The scope the canvas reported, or every tile before it reported.
    pub fn of(shown: Option<&BTreeSet<u32>>) -> LiveScope<'_> {
        shown.map_or(LiveScope::All, LiveScope::Shown)
    }

    /// True when the tile of `module`, or of the stack slot that shows it,
    /// is in the scope.
    pub fn takes(&self, module: ModuleId, hierarchy: &Hierarchy) -> bool {
        match self {
            Self::All => true,
            Self::Shown(shown) => {
                shown.contains(&module.0)
                    || hierarchy
                        .slot_of_part(module)
                        .is_some_and(|slot| shown.contains(&slot.0))
            }
        }
    }
}

/// True when an enabled assignment has a live dot in `scope`: on its
/// target's tile, or on a sub-patch surface or stack slot that shows its
/// parameter. While none has, a live frame would move nothing, so the app
/// asks for none (ui-layer.md, section 3, rule 8).
pub fn live_dots_in(controller: &Controller, hierarchy: &Hierarchy, scope: LiveScope<'_>) -> bool {
    let graph = controller.graph();
    graph.assignments().filter(|(_, a)| a.enabled).any(|(_, a)| {
        scope.takes(a.target, hierarchy)
            || graph.node(a.target).is_some_and(|node| {
                let name = node.descriptor.params[a.param].name;
                crate::surface::surface_in_scope(hierarchy, (a.target, name), &scope)
            })
    })
}

/// Updates only the live dots and the live shapes, for the refresh on every
/// frame: the knobs bound to a parameter with an enabled assignment, on
/// module tiles and on the sub-patch surfaces that expose the parameter, and
/// those modules' shape previews, in `scope`. Values that
/// did not change leave the panel generation alone, so the canvas rebuilds
/// nothing, and a dot off screen or at the header-and-jacks step asks for no frame.
/// Live positions come from `source`; `newest` is a stroke's data that the
/// engine does not have yet.
pub fn update_live_values(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    scope: LiveScope<'_>,
    source: &mut LiveSource<'_>,
    newest: crate::data_widgets::Newest<'_>,
) {
    let graph = controller.graph();
    let mut done = BTreeSet::new();
    for (_, a) in graph.assignments().filter(|(_, a)| a.enabled) {
        if !done.insert((a.target, a.param)) {
            continue;
        }
        let Some(d) = graph.node(a.target).map(|n| n.descriptor) else {
            continue;
        };
        let name = d.params[a.param].name;
        let own = scope.takes(a.target, hierarchy);
        if !own && !crate::surface::surface_in_scope(hierarchy, (a.target, name), &scope) {
            continue;
        }
        let live = source.position(controller, a.target, a.param);
        crate::surface::surface_live_values(values, hierarchy, (a.target, name), live, &scope);
        if !own {
            continue;
        }
        for (index, w) in d.panel.widgets.iter().enumerate() {
            if !w.kind.has_range() || !w.binds(name) {
                continue;
            }
            let Some(value) = values.get(a.target.0, index) else {
                continue;
            };
            let mut next = value.clone();
            match next.second.as_mut().filter(|_| w.second() == Some(name)) {
                Some(second) => second.live = live,
                None => next.live = live,
            }
            // The live dot moves while audio plays: a live value.
            if &next != value {
                if let Some(slot) = hierarchy.slot_of_part(a.target) {
                    values.set_live(slot.0, index, next.clone());
                }
                values.set_live(a.target.0, index, next);
            }
        }
    }
    update_live_shapes(values, controller, hierarchy, scope, source, (&done, newest));
}

/// Updates the live shape of each shape preview in `scope` whose module has
/// a parameter in `moved`, those with an enabled assignment: once per module,
/// however many of its parameters move.
fn update_live_shapes(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    scope: LiveScope<'_>,
    source: &mut LiveSource<'_>,
    (moved, newest): (&BTreeSet<(ModuleId, usize)>, crate::data_widgets::Newest<'_>),
) {
    // The set is in module order, so a module's parameters are together.
    let moved: Vec<(ModuleId, usize)> = moved.iter().copied().collect();
    for params in moved.chunk_by(|a, b| a.0 == b.0) {
        let id = params[0].0;
        let Some(node) = controller.graph().node(id) else {
            continue;
        };
        if !scope.takes(id, hierarchy) {
            continue;
        }
        for (index, w) in node.descriptor.panel.widgets.iter().enumerate() {
            // A contour's, a transfer face's, a waveform's, and a taps
            // face's tail at the modulated values, dashed over the still
            // curve. It moves while audio plays: a live value.
            // With nothing modulated, the curve at the knobs' values is the
            // still one, so the dashed curve goes.
            if let Some(face) = w.face_spec() {
                let moved = params.iter().map(|&(_, param)| param);
                let live = live_shape::live_params(controller, (id, node), moved, source);
                let live = live.as_deref().unwrap_or(&node.params);
                face_fill::live_note_words(values, hierarchy, (id, node, index, face), live);
                let side = face_fill::fan_side(values, id, index);
                if let Some(points) = face_fill::modulated(face, (id, node), (controller, newest), live, side) {
                    set_contour_live_shape(values, hierarchy, (id, index), points, true);
                }
                // A bell's beat at the played Beats, dashed over the set
                // line by the overlay: a live value, which builds no tile
                // again (module-faces.md, The bells form, The beat).
                // A shaken shell's size at the played Size, the same way
                // (module-faces.md, The body form, A shaken shell).
                if let kudelma_core::FaceDraw::Body { .. } = face.draws {
                    let played = crate::faces::body::played_rate(face, node, live);
                    let size = crate::faces::body::played_size(face, node, live);
                    let tiles = hierarchy.slot_of_part(id).map(|slot| slot.0).into_iter().chain([id.0]);
                    for tile in tiles {
                        if let Some(now) = values
                            .body_live(tile, index)
                            .filter(|now| now.played != played || now.size != size)
                        {
                            let next = kudelma_canvas::BodyLive {
                                played,
                                size,
                                ..now.clone()
                            };
                            values.set_body_live(tile, index, next);
                        }
                    }
                }
                continue;
            }
            let WidgetKind::Shape { sample, .. } = w.kind else {
                continue;
            };
            let Some(value) = values.get(id.0, index) else {
                continue;
            };
            let moved = params.iter().map(|&(_, param)| param);
            let live_shape = live_shape::live_samples(controller, (id, node), sample, moved, &value.shape, source);
            if live_shape == value.live_shape {
                continue;
            }
            // It moves while audio plays: a live value.
            let next = WidgetValue {
                live_shape,
                ..value.clone()
            };
            if let Some(slot) = hierarchy.slot_of_part(id) {
                values.set_live(slot.0, index, next.clone());
            }
            values.set_live(id.0, index, next);
        }
    }
}

/// Puts `live`, the curve at the modulated values, into the contour or
/// transfer face `index` of module `id`, and of the slot that holds it,
/// when it changed.
/// `as_live` sets it as a live value, which a frame's refresh does.
fn set_contour_live_shape(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, index): (ModuleId, usize),
    live: Vec<[f32; 2]>,
    as_live: bool,
) {
    let Some(value) = values.get(id.0, index) else {
        return;
    };
    let mut next = value.clone();
    // A contour's, a transfer face's, and a waveform's modulated curve,
    // dashed over it.
    let shown = match next.face.as_mut().map(|f| &mut f.picture) {
        Some(kudelma_canvas::FacePicture::Contour(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Transfer(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Wave(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Taps(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::StateSpace(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Split(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Slopes(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Sweep(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Notes(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Fan(picture)) => &mut picture.live,
        Some(kudelma_canvas::FacePicture::Splits(picture)) => &mut picture.live,
        _ => return,
    };
    if *shown == live {
        return;
    }
    *shown = live;
    let slot = hierarchy.slot_of_part(id).map(|slot| slot.0);
    for tile in slot.into_iter().chain([id.0]) {
        if as_live {
            values.set_live(tile, index, next.clone());
        } else {
            values.set(tile, index, next.clone());
        }
    }
}

/// Puts each waiting pickup's ghost mark on its knob or fader, and on the
/// surface controls of every sub-patch level that exposes it, each at the
/// hardware's value on its own scale (sub-patches.md, Exposing). Other
/// controls have no single travel to mark (midi-learn.md, Mapping modes).
/// Call it after the values are updated, which clears the marks.
pub fn set_ghosts(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    ghosts: &BTreeMap<(u32, usize), f32>,
) {
    let graph = controller.graph();
    let mark = |values: &mut PanelValues, tile: u32, widget: usize, kind: WidgetKind, at: f32| {
        if matches!(kind, WidgetKind::Knob | WidgetKind::Fader { .. })
            && let Some(value) = values.get(tile, widget)
        {
            let next = WidgetValue {
                ghost: Some(at.clamp(0.0, 1.0)),
                ..value.clone()
            };
            values.set(tile, widget, next);
        }
    };
    for (&(module, param), &value) in ghosts {
        let Some(node) = graph.node(ModuleId(module)) else {
            continue;
        };
        let (Some(spec), Some(knob)) = (node.descriptor.params.get(param), node.spec(param)) else {
            continue;
        };
        for (index, widget) in node.descriptor.panel.widgets.iter().enumerate() {
            if widget.binds(spec.name) {
                mark(
                    values,
                    module,
                    index,
                    widget.kind,
                    control_position(widget.kind, &knob, value),
                );
            }
        }
        // The surfaces above it, as `surface::surface_live_values` walks them.
        let mut at = (ModuleId(module), spec.name.to_string());
        while let Some((instance, name)) = hierarchy.exposure_of(at.0, &ItemRef::param(&at.1)) {
            if let Some(item) = hierarchy.exposed_index(instance, &name)
                && let Some(target) = crate::surface::item_target(graph, hierarchy, instance, item)
            {
                let position = control_position(target.kind, &target.spec, value);
                if let Some(widget) = crate::surface::widget_named(hierarchy, instance, &name) {
                    mark(values, instance.0, widget.0, target.kind, position);
                }
            }
            at = (instance, name);
        }
    }
}

/// Whether a phase ring of `visible` modules reads the transport's bar
/// phase: an unpatched phase input whose normal it is, on a ring that reads
/// its phase input, so not Euclidean Rhythm in Clock mode, which has no
/// phase cable there. Its probe exists
/// only then (module-faces.md, Only while drawn).
pub fn rings_read_the_bar(controller: &Controller, visible: &[u32]) -> bool {
    let graph = controller.graph();
    visible.iter().any(|&module| {
        let id = ModuleId(module);
        let Some(node) = graph.node(id) else {
            return false;
        };
        let d = node.descriptor;
        d.panel.widgets.iter().any(|w| {
            let Some(kudelma_core::FaceDraw::PhaseRing { form }) = w.face_spec().map(|face| face.draws) else {
                return false;
            };
            if crate::faces::phase_ring::clocked(&form, node, false) {
                return false;
            }
            form.input().and_then(|name| d.input_index(name)).is_some_and(|port| {
                d.inputs[port].default == kudelma_core::PortDefault::BarPhase
                    && graph.source_of(kudelma_core::InputRef { module: id, port }).is_none()
            })
        })
    })
}

/// The outputs the number lines of `visible` modules read: each one's own
/// output, and the output each patched input it draws comes from, so a
/// face and a meter on one output share one probe (module-faces.md, Only
/// while drawn).
pub fn line_outputs(controller: &Controller, visible: &[u32]) -> Vec<OutputRef> {
    let graph = controller.graph();
    let mut outputs = Vec::new();
    for &module in visible {
        let id = ModuleId(module);
        let Some(node) = graph.node(id) else {
            continue;
        };
        let d = node.descriptor;
        for w in d.panel.widgets {
            let (own, inputs) = match w.face_spec().map(|face| face.draws) {
                Some(kudelma_core::FaceDraw::NumberLine { form }) => (vec![form.output()], form.inputs()),
                // A sweep's dot reads the module's own pitch output.
                Some(kudelma_core::FaceDraw::Sweep(draw)) => (vec![draw.now], Vec::new()),
                Some(kudelma_core::FaceDraw::PhaseRing { form }) => {
                    // Euclidean Rhythm in Clock mode reads no phase input
                    // unless a cable drives it (ADR-0066).
                    let cabled = crate::faces::phase_ring::phase_cabled(graph, id, &form);
                    let reads = !crate::faces::phase_ring::clocked(&form, node, cabled);
                    let inputs = form.input().filter(|_| reads).into_iter().collect();
                    (form.outputs(), inputs)
                }
                Some(
                    kudelma_core::FaceDraw::ResponseCurve { .. }
                    | kudelma_core::FaceDraw::Measured { .. }
                    | kudelma_core::FaceDraw::Taps { .. }
                    | kudelma_core::FaceDraw::Chain { .. }
                    | kudelma_core::FaceDraw::ChordKeys { .. }
                    | kudelma_core::FaceDraw::Body { .. }
                    | kudelma_core::FaceDraw::Rows(_)
                    | kudelma_core::FaceDraw::Contour(_)
                    | kudelma_core::FaceDraw::Bar(_)
                    | kudelma_core::FaceDraw::Lamps(_)
                    | kudelma_core::FaceDraw::Voices(_)
                    | kudelma_core::FaceDraw::Fan(_)
                    | kudelma_core::FaceDraw::Transfer(_)
                    | kudelma_core::FaceDraw::Waveform(_)
                    | kudelma_core::FaceDraw::TimeTrace(_)
                    | kudelma_core::FaceDraw::Split(_)
                    | kudelma_core::FaceDraw::Slopes(_)
                    | kudelma_core::FaceDraw::Notes(_)
                    | kudelma_core::FaceDraw::StateSpace(_)
                    | kudelma_core::FaceDraw::Splits(_),
                )
                | None => {
                    continue;
                }
            };
            for name in own {
                if let Some(port) = d.outputs.iter().position(|p| p.name == name) {
                    outputs.push(OutputRef { module: id, port });
                }
            }
            for name in inputs {
                if let Some(port) = d.input_index(name)
                    && let Some(from) = graph.source_of(kudelma_core::InputRef { module: id, port })
                {
                    outputs.push(from);
                }
            }
        }
    }
    outputs
}

/// The faces that read no display value and whose handle frequencies an
/// enabled assignment moves, in `scope`: EQ's sections and Crossover's
/// splits. Their band follows `Controller::modulated`, which no light
/// reading brings, so a live frame moves it (module-faces.md, The band).
/// Each comes with the handle parameters an assignment moves.
pub fn modulated_faces<'g>(
    controller: &'g Controller,
    hierarchy: &'g Hierarchy,
    scope: LiveScope<'g>,
) -> impl Iterator<Item = (ModuleId, usize, Vec<usize>)> + 'g {
    let graph = controller.graph();
    graph
        .nodes()
        .filter(move |(id, _)| scope.takes(*id, hierarchy))
        .flat_map(move |(id, node)| {
            let d = node.descriptor;
            d.panel.widgets.iter().enumerate().filter_map(move |(index, w)| {
                // A note picture and a voice fan have no band: a live line
                // shows what moves.
                let face = w.face_spec().filter(|face| {
                    use kudelma_core::FaceDraw::{Fan, Notes};
                    face.reads.is_empty() && !matches!(face.draws, Notes(_) | Fan(_))
                })?;
                let moved: Vec<usize> = face
                    .handles
                    .iter()
                    .filter_map(|handle| d.param_index(handle.along))
                    .filter(|&along| crate::faces::BandSources::of(graph, id, node, along).assignments > 0)
                    .collect();
                (!moved.is_empty()).then_some((id, index, moved))
            })
        })
}

/// Moves the bands and descriptions of [`modulated_faces`], for the
/// refresh on every live frame. Values that did not change keep the
/// generation, so the canvas rebuilds nothing.
pub fn update_face_bands(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    scope: LiveScope<'_>,
    (reduced, tempo): (Option<&FaceRanges>, Option<kudelma_core::Tempo>),
) {
    let tempo = tempo.unwrap_or_else(|| tempo_now(controller));
    let faces: Vec<_> = modulated_faces(controller, hierarchy, scope).collect();
    for (id, index, _) in faces {
        let Some(node) = controller.graph().node(id) else {
            continue;
        };
        let Some(face) = node.descriptor.panel.widgets[index].face_spec() else {
            continue;
        };
        fill_face(
            values,
            controller,
            hierarchy,
            (id, node, index, face),
            (None, tempo, None),
            reduced,
        );
    }
}

/// What [`update_tempo_faces`] draws with: a face's last display value
/// by (module, widget), the tempo now, and the tempo before, for a ramp.
pub type TempoReadings<'a> = (
    &'a dyn Fn(u32, usize) -> Option<f32>,
    kudelma_core::Tempo,
    Option<kudelma_core::Tempo>,
);

/// The faces whose picture follows the tempo, by module and widget: those
/// with `FaceDraw::Taps::follows_tempo`, the Delay's and the Simple Delay's, and
/// the note pictures whose time is a note length.
fn tempo_faces(graph: &kudelma_core::Graph) -> impl Iterator<Item = (ModuleId, usize)> + '_ {
    graph.nodes().flat_map(|(id, node)| {
        node.descriptor
            .panel
            .widgets
            .iter()
            .enumerate()
            .filter_map(move |(index, w)| {
                let face = w.face_spec()?;
                let follows = matches!(
                    face.draws,
                    kudelma_core::FaceDraw::Taps {
                        follows_tempo: true,
                        ..
                    }
                ) || crate::faces::notes::follows_tempo(face, node);
                follows.then_some((id, index))
            })
    })
}

/// True while an enabled assignment moves the Transport's tempo and a face
/// whose picture follows the tempo is in `scope`: then a live frame steps
/// the faces' tempo, though the Transport's own tile may be off screen
/// (module-faces.md, The taps face, Drawing).
pub fn tempo_ramps_a_face(controller: &Controller, hierarchy: &Hierarchy, scope: LiveScope<'_>) -> bool {
    let graph = controller.graph();
    let Some(transport) = controller.transport_module() else {
        return false;
    };
    let tempo = controller.param(transport, crate::TRANSPORT_TEMPO).ok();
    let ramped = graph
        .assignments()
        .any(|(_, a)| a.enabled && a.target == transport && Some(a.param) == tempo);
    ramped && tempo_faces(graph).any(|(id, _)| scope.takes(id, hierarchy))
}

/// True while `shown`, the tempo the faces draw at, is behind the tempo
/// playing now and a face whose picture follows the tempo is in `scope`.
/// A change within the cap, such as the MIDI clock's last, waits for a
/// later step; a live frame takes that step, though nothing else moves
/// (module-faces.md, The taps face, Drawing).
pub fn face_tempo_behind(
    controller: &Controller,
    hierarchy: &Hierarchy,
    scope: LiveScope<'_>,
    shown: Option<kudelma_core::Tempo>,
) -> bool {
    shown.is_some_and(|shown| shown != tempo_now(controller))
        && tempo_faces(controller.graph()).any(|(id, _)| scope.takes(id, hierarchy))
}

/// Fills again every face whose picture follows the tempo, the Delay's
/// with its beat ticks, at `tempo`, for a live frame on which the faces'
/// tempo moved: in Seconds mode the Delay's time is still, so no light
/// refreshes it. Faces off screen are filled too, so the next refresh,
/// which fills every face, finds each picture already at this tempo, and
/// a ramp never reaches a face as a steady change. `ramped_from` is the
/// tempo before, for a ramp; `reading` gives a face's last display value
/// by (module, widget) (module-faces.md, The taps face, Drawing).
pub fn update_tempo_faces(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (reading, tempo, ramped_from): TempoReadings<'_>,
    reduced: Option<&FaceRanges>,
) {
    let graph = controller.graph();
    let faces: Vec<(ModuleId, usize)> = tempo_faces(graph).collect();
    for (id, index) in faces {
        let Some(node) = graph.node(id) else { continue };
        let Some(face) = node.descriptor.panel.widgets[index].face_spec() else {
            continue;
        };
        if let kudelma_core::FaceDraw::Notes(_) = face.draws {
            // A picture whose time follows the tempo reads no read-out.
            let playing = crate::faces::notes::Playing::default();
            let face = (id, node, index, face);
            face_fill::fill_notes(
                values,
                controller,
                hierarchy,
                face,
                tempo,
                (None, ramped_from.is_some(), playing),
            );
            continue;
        }
        let read = reading(id.0, index);
        fill_face(
            values,
            controller,
            hierarchy,
            (id, node, index, face),
            (read, tempo, ramped_from),
            reduced,
        );
    }
}

/// As [`update_panel_values`], while the arc of a knob is dragged: that
/// knob's arc shows only `dragging`, the assignment being changed, so the
/// user sees what moves (`docs/design/modulation.md`, Arc drag). `reduced`
/// holds the faces' ranges over the last second while motion is reduced.
/// Live positions come from `source`. A readout's own text and a module's
/// spoken line read their display values from `texts`, so the words a
/// screen reader is given change only with the live generation.
#[expect(
    clippy::too_many_arguments,
    reason = "reads each source of a panel value; a struct would hold borrows only for this call"
)]
pub fn update_panel_values_dragging(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    shown: &ShownValues,
    texts: &TextValues,
    holds: &ClipHolds,
    dragging: Option<kudelma_core::AssignmentId>,
    reduced: Option<&FaceRanges>,
    readings: &crate::faces::FaceReadings,
    source: &mut LiveSource<'_>,
) {
    let reaches = crate::modulation::reaches(controller.graph());
    let sample_rate = controller.config().sample_rate;
    // The dragged knob's arc shows only the dragged assignment. Whether it
    // shows the live dot still depends on all of them.
    let dragged = dragging
        .and_then(|id| controller.graph().assignment(id))
        .and_then(|a| Some(((a.target, a.param), crate::modulation::reach(controller.graph(), a)?)));
    for (id, node) in controller.graph().nodes() {
        let d = node.descriptor;
        for (index, w) in d.panel.widgets.iter().enumerate() {
            // A data widget, neither a control nor a display: a step
            // grid's cells are the data views', not panel values, and an
            // attribute picker's choice is the data widgets' too
            // (`DataWidgets::fill_pickers`).
            if !w.is_control() && !w.reads_display() {
                continue;
            }
            // A display's reading is a live value; a control's value and
            // a shape are not.
            let mut display = false;
            // A face's picture, and its bands: each handle's frequency from
            // the knob to what the module uses, from its `cutoff` reading
            // or, for a face that reads none, the modulated parameter
            // (module-faces.md, The band). The band is a live value.
            if let WidgetKind::Face { face, .. } = w.kind {
                let modulation = (&reaches, &mut *source);
                fill_any_face(
                    values,
                    (controller, hierarchy),
                    shown,
                    (id, node, index, face),
                    (reduced, readings),
                    modulation,
                );
                continue;
            }
            let value = if let WidgetKind::Crossings { spec } = w.kind {
                crate::crossings::grid_value(controller, &reaches, source, (id, node), spec)
            } else if let WidgetKind::Shape { sample, .. } = w.kind {
                let shape = live_shape::samples(sample, &node.params, sample_rate);
                let moved = (0..node.params.len())
                    .filter(|&p| reaches.get(&(id, p)).is_some_and(|all| all.iter().any(|r| r.enabled)));
                let live_shape = live_shape::live_samples(controller, (id, node), sample, moved, &shape, source);
                WidgetValue {
                    shape,
                    live_shape,
                    ..WidgetValue::default()
                }
            } else {
                match d.control_param(w, &node.params) {
                    Some(p) => {
                        // The knob spans the selected range (control-ranges.md),
                        // and a choice filtered by a voice count offers only
                        // the choices for that count (ADR-0030), so its
                        // position counts from the first one offered.
                        let spec = &node
                            .control_spec(p)
                            .expect("node.control_spec covers every parameter index of the node");
                        // The value the module plays: a stored choice the
                        // count does not offer reads as the first one offered,
                        // so the position and the text agree.
                        let value = spec.effective_choice(node.params[p]);
                        let all = reaches.get(&(id, p)).map_or(&[][..], Vec::as_slice);
                        let assigned = match &dragged {
                            Some((key, reach)) if *key == (id, p) => std::slice::from_ref(reach),
                            _ => all,
                        };
                        // Only a control with a range shows the live value,
                        // and only while an assignment is on (modulation.md,
                        // Live value).
                        let live = (w.kind.shows_reach() && all.iter().any(|r| r.enabled))
                            .then(|| source.position(controller, id, p))
                            .flatten();
                        // The second value of an XY pad or a range, worked out
                        // the same way from its own parameter.
                        let second = w.second().and_then(|name| d.param_index(name)).and_then(|q| {
                            let spec = node.spec(q)?;
                            let all = reaches.get(&(id, q)).map_or(&[][..], Vec::as_slice);
                            let assigned = match &dragged {
                                Some((key, reach)) if *key == (id, q) => std::slice::from_ref(reach),
                                _ => all,
                            };
                            let value = node.params[q];
                            Some(PartValue {
                                position: control_position(w.kind, &spec, value),
                                text: crate::param::format(&spec, value),
                                modulation: crate::modulation::mark(w.kind, &spec, value, assigned),
                                live: all
                                    .iter()
                                    .any(|r| r.enabled)
                                    .then(|| source.position(controller, id, q))
                                    .flatten(),
                            })
                        });
                        // While a cable drives the Transport's run input, the
                        // Run toggle shows the state it sets (clock.md).
                        let value = if controller.follows_midi_clock()
                            && d.role.is_transport()
                            && w.binds(crate::TRANSPORT_TEMPO.name())
                        {
                            ((controller.rendered_tempo().unwrap_or(f64::from(value)) * 10.0).round() / 10.0) as f32
                        } else {
                            driven_run(controller, id, w).unwrap_or(value)
                        };
                        // A cable that decides over a toggle sets what it
                        // shows (panel-widgets.md, A toggle a cable drives).
                        let driven = driven_toggle(controller, id, w);
                        let value = driven.as_ref().map_or(value, |(state, _)| *state);
                        WidgetValue {
                            position: control_position(w.kind, spec, value),
                            peak: 0.0,
                            right: None,
                            text: both_values_text(w.kind, crate::param::format(spec, value), second.as_ref()),
                            modulation: crate::modulation::mark(w.kind, spec, value, assigned),
                            live,
                            ghost: None,
                            shape: Vec::new(),
                            second,
                            driven: driven.map(|(_, why)| why),
                            origin: arc_origin(spec),
                            ..WidgetValue::default()
                        }
                    }
                    _ => {
                        display = true;
                        let shown_as = crate::surface::TileDisplay {
                            key: (id.0, index),
                            module: id,
                            node,
                            widget: *w,
                        };
                        display_value(&shown_as, controller, shown, texts, holds)
                    }
                }
            };
            // A slot tile draws its part's panel under its own id.
            let set = if display {
                PanelValues::set_live
            } else {
                PanelValues::refresh
            };
            if let Some(slot) = hierarchy.slot_of_part(id) {
                set(values, slot.0, index, value.clone());
            }
            set(values, id.0, index, value);
        }
        // The spoken line, from the same text values as the readout
        // (canvas-accessibility.md, rule 19).
        if let Some(line) = d.panel.spoken {
            values.set_spoken(id.0, panel_text(controller, (id, node), line, texts.get(&id.0)));
        }
    }
    crate::surface::surface_values(
        values,
        controller,
        hierarchy,
        &reaches,
        dragged.as_ref(),
        shown,
        texts,
        holds,
        source,
    );
}

/// What a light, readout, meter, or scope shows, on a module's tile or on a
/// sub-patch's surface: the reading kept for it, and its own clip light.
/// A readout's own text reads the module's display values from `texts`.
pub fn display_value(
    display: &crate::surface::TileDisplay<'_>,
    controller: &Controller,
    shown: &ShownValues,
    texts: &TextValues,
    holds: &ClipHolds,
) -> WidgetValue {
    let (d, w) = (display.node.descriptor, &display.widget);
    let kept = shown.get(&display.key).copied();
    let (stored, peak, right) = kept.unwrap_or_default();
    // A ring's value is the step playing, from 1, and it says it out of
    // the length (panel-widgets.md, Ring).
    if let WidgetKind::Ring { steps } = w.kind {
        let length = d
            .param_index(steps)
            .and_then(|index| display.node.params.get(index))
            .map_or(0, |&value| value.round().max(0.0) as u32);
        let step = stored.round().max(0.0) as u32;
        let text = if step == 0 {
            "not playing".to_owned()
        } else {
            format!("step {step} of {length}")
        };
        return WidgetValue {
            position: stored,
            text,
            ..WidgetValue::default()
        };
    }
    // A readout with words for no value yet says them until a value
    // arrives, as a value that is not a number or none kept at all
    // (panel-widgets.md, Readout).
    if let WidgetKind::Readout { empty: Some(words), .. } = w.kind
        && kept.is_none_or(|(value, ..)| !value.is_finite())
    {
        return WidgetValue {
            position: stored,
            text: words.to_string(),
            empty: true,
            ..WidgetValue::default()
        };
    }
    if let WidgetKind::Readout {
        text: Some(text),
        status,
        ..
    } = w.kind
    {
        // A readout's own text, and its status line (panel-widgets.md,
        // Readout).
        let place = (display.module, display.node);
        let stored_texts = texts.get(&display.module.0);
        let line = status
            .map(|status| panel_text(controller, place, status, stored_texts))
            .unwrap_or_default();
        return WidgetValue {
            position: stored,
            text: panel_text(controller, place, text, stored_texts),
            status: line.text,
            status_warning: line.warning,
            ..WidgetValue::default()
        };
    }
    // A display value arrives as stored. A meter draws its place in the
    // range (panel-widgets.md), and its text says the value, even past the
    // end of the range.
    let position = d
        .meter_display(w)
        .map_or(stored, |display| display.range.position(stored));
    // A meter in a port row says its peak in words, not one level.
    let reading = meter_reading(d, w, stored, right).filter(|_| w.kind != WidgetKind::Meter || w.beside.is_none());
    let mut text = display_text(d, w, stored, right);
    let clips = w.kind == WidgetKind::Meter && d.meter_display(w).is_none();
    let hold = holds.get(display.key);
    if clips && w.beside.is_some() {
        text = port_meter_text(hold);
    } else if clips && hold.lit {
        text.push_str(". Would clip at the output");
    }
    WidgetValue {
        position,
        peak,
        right,
        text,
        reading,
        clip: clips && hold.lit,
        hold: if clips { hold.text() } else { String::new() },
        ..WidgetValue::default()
    }
}

/// A control's value as text. A widget that binds two says both, as a screen
/// reader reads them: "0.20 to 0.70" on a range, and "0.20, 0.70" on an XY pad.
fn both_values_text(kind: WidgetKind, first: String, second: Option<&PartValue>) -> String {
    match (second, kind) {
        (Some(second), WidgetKind::Range { .. }) => format!("{first} to {}", second.text),
        (Some(second), _) => format!("{first}, {}", second.text),
        (None, _) => first,
    }
}

/// The one number a meter's text says, with the range the meter draws, or
/// `None` for any other widget and for a meter whose text names no single
/// number: a stereo meter says two, and a level under the meter's floor is
/// "below −60 dB". [`display_text`] writes its number from this, so the
/// text and the number a screen reader is given come from one place.
fn meter_reading(
    d: &ModuleDescriptor,
    w: &kudelma_core::Widget,
    stored: f32,
    right: Option<(f32, f32)>,
) -> Option<Reading> {
    if let Some(display) = d.meter_display(w) {
        // The text says the value even past the end of the range, so the
        // bounds reach out to it: a number outside its own bounds would be
        // an invalid reading.
        let value = shown_number(stored);
        return Some(Reading {
            value,
            min: display.range.min.min(value),
            max: display.range.max.max(value),
        });
    }
    if w.kind != WidgetKind::Meter || right.is_some() || stored <= 0.0 {
        return None;
    }
    Some(Reading {
        value: shown_number(crate::live::position_db(stored)),
        min: crate::live::position_db(0.0),
        max: crate::live::position_db(1.0),
    })
}

/// What a module's own [`kudelma_core::PanelText`] says now: its display
/// values as `stored` holds them (0 for each before the first reading), its
/// parameters, and the tempo and time signature. It reads no display value
/// from the engine, so the text changes only when `stored` does. A trigger
/// reads 0, because reading one takes it.
pub(crate) fn panel_text<T>(
    controller: &Controller,
    (module, node): (ModuleId, &kudelma_core::Node),
    text: fn(&kudelma_core::PanelRead<'_>) -> T,
    stored: Option<&[f32; kudelma_core::MAX_DISPLAYS]>,
) -> T {
    let d = node.descriptor;
    let values = stored.copied().unwrap_or_default();
    let tempo = tempo_now(controller);
    let graph = controller.graph();
    let inputs_cabled = (0..d.inputs.len().min(64))
        .filter(|&port| graph.source_of(kudelma_core::InputRef { module, port }).is_some())
        .fold(0u64, |mask, port| mask | 1 << port);
    text(&kudelma_core::PanelRead {
        data: node.all_data(),
        displays: &values[..d.displays.len().min(values.len())],
        params: &node.params,
        tempo: tempo.bpm,
        quarters_per_bar: tempo.quarters_per_bar,
        inputs_cabled,
        link: graph.link_state(module),
    })
}

/// The tempo the transport plays, in quarter notes per minute: the MIDI
/// clock's while the patch follows one and it has a tempo, else the
/// patch's own.
pub(crate) fn played_tempo(controller: &kudelma_core::Controller) -> f64 {
    controller
        .follows_midi_clock()
        .then(|| controller.rendered_tempo())
        .flatten()
        .unwrap_or_else(|| asked_transport(controller).0)
}

/// The time signature the transport plays: the one the patch's Transport
/// module sets.
pub(crate) fn played_signature(controller: &kudelma_core::Controller) -> kudelma_core::TimeSignature {
    asked_transport(controller).1
}

/// The tempo and time signature the patch's Transport module asks for, from
/// its parameters, so an edit on its tile counts at once. Without a
/// Transport, the controller's own settings.
fn asked_transport(controller: &kudelma_core::Controller) -> (f64, kudelma_core::TimeSignature) {
    controller
        .transport_module()
        .and_then(|id| controller.graph().node(id))
        .map(|node| kudelma_modules::transport::settings_of(&node.params))
        .unwrap_or_else(|| {
            let transport = controller.transport();
            (transport.tempo, transport.time_signature)
        })
}

/// The tempo the patch plays at now: the MIDI clock's while the patch
/// follows it and it has one, else the Transport module's tempo as an
/// assignment moves it or as it is set, which the engine takes from it,
/// else the transport's last sent settings; with the quarter notes in a bar
/// of the time signature. A module's words and a taps face's time read it,
/// so an edit on the Transport shows at once.
pub(crate) fn tempo_now(controller: &Controller) -> kudelma_core::Tempo {
    tempo_of(controller, true)
}

/// The tempo as the Transport's settings give it, with no assignment and no
/// MIDI clock: what an edit changes. A taps face takes an edit at once and
/// a live change at most every 100 ms ([`crate::faces::FaceTempo`]).
pub(crate) fn edited_tempo(controller: &Controller) -> kudelma_core::Tempo {
    tempo_of(controller, false)
}

/// The tempo now, `live` with what an assignment or the MIDI clock does to
/// it, or as the settings give it ([`asked_transport`]).
fn tempo_of(controller: &Controller, live: bool) -> kudelma_core::Tempo {
    let (asked, signature) = asked_transport(controller);
    // An assignment on the Transport's tempo moves the tempo the engine plays.
    let modulated = controller.transport_module().filter(|_| live).and_then(|id| {
        let node = controller.graph().node(id)?;
        let index = controller.param(id, crate::TRANSPORT_TEMPO).ok()?;
        Some(f64::from(
            node.spec(index)?.denormalize(controller.modulated(id, index)?),
        ))
    });
    let tempo = kudelma_core::clamp_tempo(modulated.unwrap_or(asked));
    let bpm = controller
        .follows_midi_clock()
        .then(|| controller.rendered_tempo())
        .flatten()
        .filter(|_| live)
        .unwrap_or(tempo);
    kudelma_core::Tempo {
        bpm,
        quarters_per_bar: signature.quarters_per_bar(),
    }
}

/// A meter's value as its text writes it, with one decimal: the number
/// read back from that text, so the two agree in every digit. A value
/// that is not a number is passed on as it is.
fn shown_number(value: f32) -> f32 {
    format!("{value:.1}").parse().unwrap_or(value)
}

/// The value line of a light's or meter's hover text: the label and the
/// value. A light shows its brightness as a number, or "lit" and "dark" for
/// a trigger. A meter shows its RMS level in dB, and a meter on a display value
/// shows that value. `position` is the value as stored. A meter's number
/// is the one [`meter_reading`] gives.
fn display_text(d: &ModuleDescriptor, w: &kudelma_core::Widget, position: f32, right: Option<(f32, f32)>) -> String {
    let reading = meter_reading(d, w, position, right);
    if let WidgetKind::Readout { .. } = w.kind {
        // A readout's text is what it shows. The registry checked its binding.
        return d
            .displays
            .iter()
            .find(|display| display.name == w.bind())
            .map_or_else(String::new, |display| display.range.text(position));
    }
    if let WidgetKind::XyScope { state: true, .. } = w.kind {
        return "XY scope of the system's state".to_string();
    }
    if let WidgetKind::XyScope { y, .. } = w.kind {
        // What a screen reader says: the two inputs that feed it.
        let label = |output: &str| {
            let port = d.outputs.iter().position(|p| p.name == output);
            port.and_then(|port| d.inputs.get(port))
                .map_or(output, |input| input.label)
                .to_string()
        };
        return format!("XY scope of {} and {}", label(w.bind()), label(y));
    }
    if matches!(
        w.kind,
        WidgetKind::Scope | WidgetKind::LevelHistory | WidgetKind::Spectrum
    ) {
        // The trace is the value.
        return String::new();
    }
    if let Some(display) = d.meter_display(w) {
        let value = reading.map_or(position, |reading| reading.value);
        return crate::param::with_minus_signs(&format!("{}: {value:.1} {}", display.label, display.range.unit))
            .trim_end()
            .to_string();
    }
    if w.kind == WidgetKind::Meter {
        let label = d
            .outputs
            .iter()
            .find(|p| p.name == w.bind())
            .map_or(w.bind(), |p| p.label);
        let level = |position| {
            if position > 0.0 {
                crate::param::with_minus_signs(&format!("{:.1} dB", crate::live::position_db(position)))
            } else {
                "below \u{2212}60 dB".to_string()
            }
        };
        return match (right, reading) {
            (Some((rms, _)), _) => format!("{label}: L {}, R {}", level(position), level(rms)),
            (None, Some(reading)) => crate::param::with_minus_signs(&format!("{label}: {:.1} dB", reading.value)),
            (None, None) => format!("{label}: {}", level(position)),
        };
    }
    let Some(display) = d.displays.iter().find(|v| v.name == w.bind()) else {
        return String::new();
    };
    // A lamp beside a jack says its port and whether that output is on now
    // (module-faces.md, A lamp beside one jack).
    if let Some(port) = w.beside.and_then(|port| d.outputs.iter().find(|p| p.name == port)) {
        let word = match display.kind {
            DisplayKind::Trigger if position > 0.0 => "fired",
            DisplayKind::Trigger => "off",
            // A gate's light fades after it, but its value says whether
            // the gate is high now (lights::GATE_LOW_TOP).
            DisplayKind::Gate if crate::lights::gate_is_on(position) => "on",
            DisplayKind::Gate => "off",
            _ if position >= 0.5 => "on",
            _ => "off",
        };
        return format!("{}: {word}", port.label);
    }
    match display.kind {
        // A value with names says its name (panels.md, Lights).
        DisplayKind::Level | DisplayKind::Voices
            if matches!(display.range.format, kudelma_core::DisplayFormat::Choices(_)) =>
        {
            format!("{}: {}", display.label, display.range.text(position))
        }
        DisplayKind::Level | DisplayKind::Voices => format!("{}: {position:.2}", display.label),
        DisplayKind::Trigger if position > 0.0 => format!("{}: lit", display.label),
        DisplayKind::Trigger => format!("{}: dark", display.label),
        DisplayKind::Gate if crate::lights::gate_is_on(position) => format!("{}: on", display.label),
        DisplayKind::Gate => format!("{}: off", display.label),
    }
}

/// The view of a meter in a port row, with the port whose row it shares.
fn port_meter_view(d: &ModuleDescriptor, w: &kudelma_core::Widget) -> WidgetViewKind {
    let output = d.output_index(w.bind());
    WidgetViewKind::PortMeter {
        output: output.is_some(),
        port: output.or_else(|| d.input_index(w.bind())).unwrap_or(0),
    }
}

/// What a meter in a port row measures, which titles its hover text and is
/// its name to a screen reader (module-faces.md, The meter in a port row).
fn port_meter_words(d: &ModuleDescriptor, w: &kudelma_core::Widget) -> &'static str {
    if d.output_index(w.bind()).is_none() {
        "Level before output safety"
    } else if d.id == kudelma_modules::io::AUDIO_IN.id {
        "Level after Gain and Mute"
    } else {
        "Level"
    }
}

/// What a meter in a port row says: its highest peak since the last reset,
/// with none before any signal, and that it reached 0 dB once its light is
/// on. It never says that the sound clipped, which only the output safety
/// stage knows.
fn port_meter_text(hold: crate::clip::Hold) -> String {
    let peak = (hold.peak > 0.0).then(|| format!("Peak {}.", hold.text()));
    let reached = hold.lit.then(|| "Reached 0 dB.".to_string());
    [peak, reached].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// What the meters on these tiles read, with the widget each one feeds: an
/// output, or what an audio output module plays. A meter on a sub-patch's
/// surface reads the inner output, so it and the inner meter share one
/// probe.
pub fn meter_targets(
    controller: &Controller,
    hierarchy: &Hierarchy,
    tiles: &[u32],
) -> Vec<((u32, usize), ProbeTarget)> {
    crate::surface::tile_displays(controller.graph(), hierarchy, tiles)
        .filter(|display| display.widget.kind == WidgetKind::Meter)
        .filter_map(|display| Some((display.key, display.metered()?)))
        .collect()
}

/// A fader on screen that meters its input (module-faces.md, Levels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotSource {
    /// Module ID and widget index.
    pub widget: (u32, usize),
    /// The output that feeds the metered input, or `None` while no cable
    /// reaches it.
    pub source: Option<OutputRef>,
    /// The fader's gain at its set value, as a linear factor. A fader that
    /// modulation moves shows the level for its set value.
    pub gain: f32,
    /// The fader's parameter, whose travel the slot's level shares.
    pub level: Option<&'static kudelma_core::ParamSpec>,
    /// False while the strip is not heard, muted or left out by a solo.
    pub heard: bool,
}

/// The metering faders on these tiles, each with the output it reads. A
/// sub-patch's surface shows plain faders.
pub fn slot_sources(controller: &Controller, tiles: &[u32]) -> Vec<SlotSource> {
    let graph = controller.graph();
    let mut sources = Vec::new();
    for &tile in tiles {
        let Some(node) = graph.node(ModuleId(tile)) else {
            continue;
        };
        let d = node.descriptor;
        // The module's own map says which strip an input feeds.
        let map = kudelma_modules::mix::strip_map(d);
        let heard = map.map(|map| map.heard(&node.params));
        for (index, w) in d.panel.widgets.iter().enumerate() {
            let WidgetKind::Fader {
                meters: Some(input), ..
            } = w.kind
            else {
                continue;
            };
            let Some(port) = d.inputs.iter().position(|p| p.name == input) else {
                continue;
            };
            let param = d.params.iter().position(|p| w.binds(p.name));
            let gain = param.and_then(|param| node.params.get(param).copied()).unwrap_or(1.0);
            let strip = map.and_then(|map| map.strip_of_input(port));
            let heard = match (heard, strip) {
                (Some(heard), Some(n)) => heard.get(n).copied().unwrap_or(true),
                _ => true,
            };
            sources.push(SlotSource {
                widget: (tile, index),
                source: graph.source_of(kudelma_core::InputRef {
                    module: ModuleId(tile),
                    port,
                }),
                gain,
                level: param.map(|param| &d.params[param]),
                heard,
            });
        }
    }
    sources
}

/// A mixer tile's line while a strip is soloed: "Channel 2 soloed." or
/// "Channels 1 and 3 soloed."; empty with no solo (module-faces.md, The
/// Levels face).
pub fn soloed_line(soloed: &[bool]) -> String {
    let numbers: Vec<String> = soloed
        .iter()
        .enumerate()
        .filter(|(_, on)| **on)
        .map(|(n, _)| (n + 1).to_string())
        .collect();
    match numbers.as_slice() {
        [] => String::new(),
        [one] => format!("Channel {one} soloed."),
        [rest @ .., last] => format!("Channels {} and {last} soloed.", rest.join(", ")),
    }
}

/// The widgets of tile `tile` in the same strip as widget `widget`: those
/// whose column starts at its column (module-faces.md, The Levels face).
pub fn strip_column(controller: &Controller, tile: u32, widget: usize) -> Vec<usize> {
    let Some(node) = controller.graph().node(ModuleId(tile)) else {
        return Vec::new();
    };
    let widgets = node.descriptor.panel.widgets;
    let Some(x) = widgets.get(widget).map(|w| w.x) else {
        return Vec::new();
    };
    (0..widgets.len()).filter(|&i| widgets[i].x == x).collect()
}

/// Where a meter level sits in a fader's slot, by one scale for the bar
/// and the cap (module-faces.md, The Levels face): the level, from 0 to 1
/// on the meter's -60 to 0 dB scale, moved by the fader's `gain`, as a
/// place on the fader's own travel (`level`'s mapping). The bar meets the
/// cap where the strip passes a full-scale input. Gives that place, whether
/// the level is at or past 0 dB, full scale, and the level in dB, negative
/// infinity in silence. On the one scale the 0 dB line is the unity point
/// of the fader's travel, so "past it" reads as "past full scale", as on
/// the output's meter.
pub fn slot_place(level: f32, gain: f32, spec: &kudelma_core::ParamSpec) -> (f32, bool, f32) {
    if gain <= 0.0 || level <= 0.0 || !level.is_finite() {
        return (0.0, false, f32::NEG_INFINITY);
    }
    let db = level * 60.0 - 60.0 + 20.0 * gain.log10();
    let passed = 10.0_f32.powf(db / 20.0);
    // Within 0.05 dB counts, so rounding in the dB sum cannot keep a
    // full-scale level from warning.
    (spec.normalize(passed), db >= -0.05, db)
}

/// The time a level history shows, by its `window` choice
/// (panel-widgets.md, Level history).
const HISTORY_WINDOWS: [f32; 3] = [1.0, 5.0, 30.0];

/// A level history on screen and what it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryOutput {
    /// Module ID and widget index.
    pub widget: (u32, usize),
    /// The output it shows.
    pub output: OutputRef,
    /// Seconds across the frame.
    pub window: f32,
}

/// The level histories these modules show now: a hidden one needs no probe.
pub fn history_outputs(controller: &Controller, modules: &[u32]) -> Vec<HistoryOutput> {
    let mut histories = Vec::new();
    for &id in modules {
        let Some(node) = controller.graph().node(ModuleId(id)) else {
            continue;
        };
        let d = node.descriptor;
        let window = param!(display::METER, "window");
        let window = window
            .is_of(d)
            .then(|| node.params[window.index()])
            .map_or(HISTORY_WINDOWS[1], |value| {
                HISTORY_WINDOWS[(value.round().max(0.0) as usize).min(HISTORY_WINDOWS.len() - 1)]
            });
        for (index, w) in d.panel.widgets.iter().enumerate() {
            if w.kind != WidgetKind::LevelHistory || !d.is_widget_shown(w, &node.params) {
                continue;
            }
            let Some(port) = d.outputs.iter().position(|p| p.name == w.bind()) else {
                continue;
            };
            histories.push(HistoryOutput {
                widget: (id, index),
                output: OutputRef {
                    module: ModuleId(id),
                    port,
                },
                window,
            });
        }
    }
    histories
}

/// The value at each edge of an XY scope, by its `range` choice
/// (panel-widgets.md, XY scope).
const XY_RANGES: [f32; 3] = [0.1, 1.0, 10.0];

/// An XY scope on screen and what it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XyOutput {
    /// Module ID and widget index.
    pub widget: (u32, usize),
    /// What it draws: two outputs, or the module's state.
    pub source: crate::live::XySource,
    /// Seconds of history.
    pub time: f32,
    /// The value at each edge of the frame.
    pub range: f32,
    /// The value at the middle of the frame: 0, or 0.5 for a unipolar
    /// scope.
    pub centre: f32,
    /// True to draw each point as a dot, not a line through them.
    pub dots: bool,
    /// True to turn the trace by 45 degrees.
    pub rotate: bool,
    /// The most points of a state space face's path; `None` for a scope
    /// (module-faces.md, The shape form).
    pub path: Option<usize>,
    /// The arms a state space face's body has, which read the two outputs and
    /// give the path its points; `None` for every other display.
    pub arms: Option<kudelma_core::StateArms>,
    /// How many of the module's state points make one live picture; 0 for a
    /// path.
    pub points: usize,
}

/// The path a state space face at `widget` draws: its view's two outputs,
/// in its frame, over the time its cycles take at the rate the module is
/// set to. A cable on the phase or the rate can move the point much faster,
/// and the path then ends at its most points, so it is about as long as at
/// the set rate. A map keeps a point for each cycle. `None` if the
/// module lacks an output.
fn state_path(node: &kudelma_core::Node, draw: &kudelma_core::StateDraw, widget: (u32, usize)) -> Option<XyOutput> {
    let d = node.descriptor;
    let view = draw.view_at(&node.params);
    if let Some(live) = draw.live {
        return Some(XyOutput {
            widget,
            source: crate::live::XySource::State(ModuleId(widget.0)),
            time: 0.0,
            range: 1.0,
            centre: 0.0,
            dots: false,
            rotate: false,
            // The point alone: the module gives the shape under it.
            path: Some(1),
            arms: None,
            points: live.points,
        });
    }
    let trail = draw.trail(&node.params);
    // A body's arms read their own two outputs, and the trace turns them into
    // the path of its tip (`xy.rs`).
    let [x, y] = view.arms.map_or([view.x, view.y], |arms| arms.reads);
    let [low, high] = view.frame;
    let module = ModuleId(widget.0);
    let output = |name: &str| {
        let port = d.outputs.iter().position(|p| p.name == name)?;
        Some(OutputRef { module, port })
    };
    Some(XyOutput {
        widget,
        source: crate::live::XySource::Ports {
            x: output(x)?,
            y: output(y)?,
            y_input: None,
        },
        time: d
            .param_index(trail.rate)
            .and_then(|index| node.params.get(index).copied())
            .map_or(kudelma_core::XY_LONGEST_TRAIL, |hz| trail.seconds(hz)),
        range: (high - low) * 0.5,
        centre: (high + low) * 0.5,
        // A map's points are steps apart, and a flow's lie on one line.
        dots: view.path != kudelma_core::StatePath::Line,
        rotate: false,
        path: Some(match view.path {
            kudelma_core::StatePath::Line => kudelma_core::STATE_PATH_POINTS,
            kudelma_core::StatePath::Point => 1,
            kudelma_core::StatePath::Dots | kudelma_core::StatePath::Stairs => usize::from(view.cycles),
        }),
        arms: view.arms,
        points: 0,
    })
}

/// The hover text of an XY scope of a module's state.
const STATE_SCOPE_HOVER: &str =
    "The system's own state, before the sound is shaped: a dot for each step of a map, a line through a flow.";

/// The XY scopes on these modules, and the paths of their state space faces
/// (panel-widgets.md, XY scope; module-faces.md, The shape form).
pub fn xy_outputs(controller: &Controller, modules: &[u32]) -> Vec<XyOutput> {
    let mut scopes = Vec::new();
    for &id in modules {
        let Some(node) = controller.graph().node(ModuleId(id)) else {
            continue;
        };
        let d = node.descriptor;
        let param = |key: ParamKey, default: f32| key_value(node, key).unwrap_or(default);
        let module = ModuleId(id);
        for (index, w) in d.panel.widgets.iter().enumerate() {
            if let Some(draw) = w.face_spec().and_then(|face| face.state_space()) {
                scopes.extend(state_path(node, &draw, (id, index)));
                continue;
            }
            let WidgetKind::XyScope {
                y,
                trail,
                unipolar,
                dots,
                state,
            } = w.kind
            else {
                continue;
            };
            // A hidden scope asks for nothing. Two scopes on one module that
            // take turns, such as dots for a map and a line for a flow, may
            // read the same probe, and the hidden one's settings must not
            // win (panel-widgets.md, XY scope).
            if !d.is_widget_shown(w, &node.params) {
                continue;
            }
            let choice = param(param!(display::XY, "range"), 1.0).round().max(0.0) as usize;
            let source = if state {
                crate::live::XySource::State(module)
            } else {
                let port = |name: &str| d.outputs.iter().position(|p| p.name == name);
                let (Some(x_port), Some(y_port)) = (port(w.bind()), port(y)) else {
                    continue;
                };
                crate::live::XySource::Ports {
                    x: OutputRef { module, port: x_port },
                    y: OutputRef { module, port: y_port },
                    y_input: (y_port < d.inputs.len()).then_some(kudelma_core::InputRef { module, port: y_port }),
                }
            };
            scopes.push(XyOutput {
                widget: (id, index),
                source,
                time: match trail {
                    // A module's own window follows its rate (panel-widgets.md,
                    // XY scope, A module's own window).
                    Some(trail) => d
                        .param_index(trail.rate)
                        .and_then(|index| node.params.get(index).copied())
                        .map_or(kudelma_core::XY_LONGEST_TRAIL, |hz| trail.seconds(hz)),
                    // A state scope keeps its last points by count, none older
                    // than the longest trail (panel-widgets.md, XY scope, A
                    // module's state).
                    None if state => kudelma_core::XY_LONGEST_TRAIL,
                    None => param(param!(display::XY, "window"), 0.02),
                },
                // A unipolar scope frames 0 to 1: half a unit either side of
                // the middle at 0.5.
                range: if unipolar {
                    0.5
                } else {
                    XY_RANGES[choice.min(XY_RANGES.len() - 1)]
                },
                centre: if unipolar { 0.5 } else { 0.0 },
                dots,
                rotate: param(param!(display::XY, "rotate"), 0.0) >= 0.5,
                path: None,
                arms: None,
                points: 0,
            });
        }
    }
    scopes
}

/// A spectrum on screen and what it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumOutput {
    /// Module ID and widget index.
    pub widget: (u32, usize),
    /// The output it shows.
    pub output: OutputRef,
    /// True to tilt the drawing by +4.5 dB per octave.
    pub tilt: bool,
    /// True to draw the peak hold line.
    pub hold: bool,
}

/// The spectra on these modules (panel-widgets.md, Spectrum). The drawing's
/// settings come from the module's `tilt` and `hold` parameters.
pub fn spectrum_outputs(controller: &Controller, modules: &[u32]) -> Vec<SpectrumOutput> {
    let mut spectra = Vec::new();
    for &id in modules {
        let Some(node) = controller.graph().node(ModuleId(id)) else {
            continue;
        };
        let d = node.descriptor;
        let on = |key: ParamKey| key_value(node, key).is_some_and(|value| value >= 0.5);
        for (index, w) in d.panel.widgets.iter().enumerate() {
            // The Spectrum widget, or a face that measures, as Spectrum's
            // does from the same probe (module-faces.md, Spectrum's face).
            let measured = w.face_spec().and_then(|face| face.measured_output());
            if w.kind != WidgetKind::Spectrum && measured.is_none() {
                continue;
            }
            let Some(probed) = w.probed_output() else {
                continue;
            };
            let Some(port) = d.outputs.iter().position(|p| p.name == probed) else {
                continue;
            };
            spectra.push(SpectrumOutput {
                widget: (id, index),
                output: OutputRef {
                    module: ModuleId(id),
                    port,
                },
                tilt: on(param!(display::SPECTRUM, "tilt")),
                hold: on(param!(display::SPECTRUM, "peak_hold")),
            });
        }
    }
    spectra
}

/// A scope widget on screen and what it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeOutput {
    /// Module ID and widget index.
    pub widget: (u32, usize),
    /// The output it shows.
    pub output: OutputRef,
    /// Seconds across the frame: the module's `window`, or 20 ms.
    pub window: f32,
    /// Where the trace starts: from the module's `auto` and `level`, or
    /// automatic.
    pub trigger: crate::live::Trigger,
    /// The edge that starts the trace: from the module's `slope`, or rising.
    pub slope: crate::live::Slope,
}

/// The value of parameter `key` of `node`, when `node` is of the key's
/// module type.
fn key_value(node: &Node, key: ParamKey) -> Option<f32> {
    key.is_of(node.descriptor).then(|| node.params[key.index()])
}

/// The scopes on these tiles (`docs/design/panels.md`, Scope module). The
/// window and trigger come from the `window`, `auto`, `threshold`, and `edge`
/// parameters of the Scope it reads, so a scope on a sub-patch's surface
/// shows what the inner one shows.
pub fn scope_outputs(controller: &Controller, hierarchy: &Hierarchy, tiles: &[u32]) -> Vec<ScopeOutput> {
    crate::surface::tile_displays(controller.graph(), hierarchy, tiles)
        .filter(|display| display.widget.kind == WidgetKind::Scope)
        .filter_map(|display| {
            let node = display.node;
            let param = |key: ParamKey, default: f32| key_value(node, key).unwrap_or(default);
            Some(ScopeOutput {
                widget: display.key,
                output: display.output()?,
                window: param(param!(display::SCOPE, "window"), 0.02),
                trigger: crate::live::Trigger::from_params(
                    param(param!(display::SCOPE, "auto"), 1.0),
                    param(param!(display::SCOPE, "threshold"), 0.0),
                ),
                slope: crate::live::Slope::from_param(param(param!(display::SCOPE, "edge"), 0.0)),
            })
        })
        .collect()
}

/// Builds the scene of a flat patch at its top level, for tests.
#[cfg(test)]
pub fn build_flat(
    controller: &Controller,
    positions: &BTreeMap<u32, (f32, f32)>,
    sizes: &BTreeMap<u32, (u8, u8)>,
) -> Scene {
    let mut hierarchy = Hierarchy::flat();
    hierarchy.adopt(controller.graph());
    build(controller, &hierarchy, &ModulePath::root(), positions, sizes)
}

/// Builds the scene of one level: its modules as tiles, each nested
/// sub-patch as a tile with its name and ports, each Sub-patch Input and
/// output of the level as a port tile, and the cables between them as the
/// level shows them (sub-patches.md, Editor model). A modulation line is
/// drawn only between two modules of the level.
pub fn build(
    controller: &Controller,
    hierarchy: &Hierarchy,
    level: &ModulePath,
    positions: &BTreeMap<u32, (f32, f32)>,
    sizes: &BTreeMap<u32, (u8, u8)>,
) -> Scene {
    build_with_clock(controller, hierarchy, level, positions, sizes, None)
}

/// Builds the level with the current rig clock shown on the Transport tile.
pub fn build_with_clock(
    controller: &Controller,
    hierarchy: &Hierarchy,
    level: &ModulePath,
    positions: &BTreeMap<u32, (f32, f32)>,
    sizes: &BTreeMap<u32, (u8, u8)>,
    clock_source: Option<&str>,
) -> Scene {
    let graph = controller.graph();
    let signature = played_signature(controller);
    let tuning_steps = graph.scale_tables().tuning.count();
    // Follows through slots and ports, kept for this build, so a long chain
    // of empty thru slots is walked once, not once per end on it.
    let behind = kudelma_patch::hierarchy::behind::Behind::new(hierarchy, graph);
    let delayed: BTreeSet<InputRef> = controller.last_report().inserted_delays().map(|(_, to)| *to).collect();
    // A slot's part, a part that is leaving, and a swap fade are hidden
    // behind the slot's tile (sub-patches.md, Slots).
    let hidden = hierarchy.hidden();
    let on_level = |id: ModuleId| hierarchy.level_of(id) == *level && !hidden.contains(id);

    // Assignments each output drives, counting those that are off.
    let mut badges: BTreeMap<OutputRef, u32> = BTreeMap::new();
    for (_, a) in graph.assignments() {
        *badges.entry(a.source).or_default() += 1;
    }
    // Inputs with a cable: they no longer follow their default, so they
    // show no clock mark (panels.md, Clock mark on transport inputs).
    let cabled: BTreeSet<InputRef> = graph.cables().map(|(_, to)| to).collect();
    let names = crate::modulation::Names::new(graph, hierarchy);
    let mut modules: Vec<ModuleView> = graph
        .nodes()
        .filter(|(id, _)| on_level(*id))
        .map(|(id, node)| {
            let d = node.descriptor;
            let report = controller.last_report();
            let input_width = |port: usize| {
                graph
                    .source_of(InputRef { module: id, port })
                    .map_or(kudelma_core::Width::MONO, |source| report.width(source))
            };
            // The module runs as as many voices as its widest port carries,
            // in or out: the compiler gives no count of its own
            // (visual-system.md, Module anatomy, POLY).
            let voices = (0..d.inputs.len())
                .map(input_width)
                .chain((0..d.outputs.len()).map(|port| report.width(OutputRef { module: id, port })))
                .map(|width| width.voices)
                .max()
                .unwrap_or(1);
            let mut inputs: Vec<PortView> = d
                .inputs
                .iter()
                .enumerate()
                .map(|(port, spec)| PortView {
                    follows_transport: transport_default(spec)
                        .filter(|_| !cabled.contains(&InputRef { module: id, port })),
                    ..port_view(
                        d.input_label(port, &node.params),
                        spec,
                        d,
                        &node.params,
                        input_width(port),
                    )
                })
                .collect();
            let mut outputs: Vec<PortView> = d
                .outputs
                .iter()
                .enumerate()
                .map(|(port, spec)| PortView {
                    badge: badges.get(&OutputRef { module: id, port }).copied().unwrap_or(0),
                    ..port_view(
                        spec.label,
                        spec,
                        d,
                        &node.params,
                        controller.last_report().width(OutputRef { module: id, port }),
                    )
                })
                .collect();
            if let Some(unknown) = &node.unknown {
                let port = |name: &str| {
                    let hover = HoverText::new(name, "Not known to this version of Kudelma", name);
                    let signal = signal_role(SignalType::Modulation);
                    PortView::new(name.to_string(), hover, signal, PortShape::Circle)
                };
                inputs = unknown.inputs.iter().map(|name| port(name)).collect();
                outputs = unknown
                    .outputs
                    .iter()
                    .enumerate()
                    .map(|(i, name)| PortView {
                        badge: badges.get(&OutputRef { module: id, port: i }).copied().unwrap_or(0),
                        ..port(name)
                    })
                    .collect();
            }
            ModuleView {
                size: sizes.get(&id.0).copied(),
                unknown: node.unknown.is_some(),
                voices: u32::try_from(voices).unwrap_or(u32::MAX),
                id: id.0,
                title: if let Some(source) = clock_source.filter(|_| d.role.is_transport()) {
                    format!("Following {source} clock")
                } else {
                    names.module(id)
                },
                // A module missing from this build has no family to show.
                icon: node.unknown.is_none().then(|| d.family.icon()),
                choice_icon: kudelma_picture::set_choice_icon(node),
                // The header's hover text: the family word first, since the
                // header's icon is decorative and stands for it, and the
                // type ID as the name.
                hover: kudelma_canvas::HoverText {
                    description: format!("{}. {}", d.family.label(), d.description),
                    name: Some(d.id.to_string()),
                    ..HoverText::default()
                },
                position: positions.get(&id.0).map_or(Point::ORIGIN, |&(x, y)| Point::new(x, y)),
                inputs,
                outputs,
                panel: if node.unknown.is_some() {
                    PanelView {
                        width: 10,
                        height: 4,
                        widgets: Vec::new(),
                        ..PanelView::default()
                    }
                } else {
                    // A port here is a plain module, which no sub-patch has.
                    let mut panel = if [structure::INPUT.id, structure::OUTPUT.id].contains(&d.id) {
                        port_place_panel(NO_PORT_PLACE)
                    } else {
                        panel_for(d, &node.params)
                    };
                    show_cabled_signal(graph, id, d, &mut panel);
                    snap_to_the_bar(signature, d, &mut panel);
                    lay_out_notes(tuning_steps, d, &node.params, &mut panel);
                    for (w, view) in d.panel.widgets.iter().zip(panel.widgets.iter_mut()) {
                        if clock_source.is_some()
                            && d.role.is_transport()
                            && crate::MIDI_CLOCK_OWNS.iter().any(|key| w.binds(key.name()))
                        {
                            view.inert = true;
                            view.hover.description = "Controlled by MIDI clock".into();
                        }
                    }
                    // A control exposed on the sub-patch's surface gets its
                    // mark and says so in its hover text (sub-patches.md,
                    // Exposing).
                    crate::surface::mark_exposed(graph, hierarchy, id, d, &mut panel);
                    panel
                },
            }
        })
        .collect();

    let level_cables = hierarchy.level_cables(graph, level);
    // The sub-patch and port tiles of the level. A port is coloured by the
    // signal behind it: the inner input it feeds, or the output behind it.
    let signal_into = |end: &End| -> SignalType {
        behind
            .first_input(level, end)
            .and_then(|(id, name)| {
                let node = graph.node(id)?;
                node.input_index(&name).and_then(|i| node.descriptor.inputs.get(i))
            })
            .map_or(SignalType::Modulation, |spec| spec.signal)
    };
    let signal_from = |end: &End| -> SignalType {
        behind
            .source(level, end)
            .and_then(|(id, name)| {
                let node = graph.node(id)?;
                node.output_index(&name).and_then(|i| node.descriptor.outputs.get(i))
            })
            .map_or(SignalType::Modulation, |spec| spec.signal)
    };
    // A sub-patch port is named by its ID, which a file and a cable keep as
    // written; the tile, its hover text, and a screen reader show it with a
    // capital first letter, as every module's port label is (sub-patches.md,
    // Ports, rule 3).
    let tile_port = |name: &str, signal: SignalType, description: &str| {
        let label = crate::chord_words::capitalised(name);
        let hover = HoverText::new(&label, description, name);
        PortView::new(label, hover, signal_role(signal), signal_shape(signal))
    };
    let flat_source = |end: &End| {
        let (module, name) = behind.source(level, end)?;
        Some(OutputRef {
            module,
            port: graph.node(module)?.output_index(&name)?,
        })
    };
    let width_from = |end: &End| {
        flat_source(end).map_or(kudelma_core::Width::MONO, |source| {
            controller.last_report().width(source)
        })
    };
    let output_port = |name: &str, end: &End, description: &str| {
        let mut port = tile_port(name, signal_from(end), description);
        append_width(&mut port.hover, width_from(end));
        port
    };
    let place = |id: ModuleId| positions.get(&id.0).map_or(Point::ORIGIN, |&(x, y)| Point::new(x, y));
    for (id, tile) in hierarchy.structural_tiles(level) {
        // A slot that holds a sub-patch shows its surface on the slot's tile.
        if hidden.contains(id) {
            continue;
        }
        let lid = hierarchy.path_of(id).last();
        let view = match tile {
            Tile::Instance(_) => {
                let name = hierarchy.tile_name(id).unwrap_or_default();
                let (inputs, outputs) = hierarchy.instance_ports(id);
                ModuleView {
                    id: id.0,
                    title: name.clone(),
                    hover: HoverText {
                        description: format!("Sub-patch. {name} is a patch inside this one. Double-click to open it."),
                        name: Some(kudelma_patch::SUBPATCH_KIND.to_string()),
                        ..HoverText::default()
                    },
                    choice_icon: None,
                    icon: Some(SUB_PATCH_ICON),
                    position: place(id),
                    size: sizes.get(&id.0).copied(),
                    unknown: false,
                    inputs: inputs
                        .iter()
                        .map(|(_, port)| {
                            tile_port(port, signal_into(&(lid, port.clone())), "An input of the sub-patch.")
                        })
                        .collect(),
                    outputs: outputs
                        .iter()
                        .map(|(_, port)| output_port(port, &(lid, port.clone()), "An output of the sub-patch."))
                        .collect(),
                    // A sub-patch runs as as many voices as its widest output
                    // carries.
                    voices: outputs
                        .iter()
                        .map(|(_, port)| width_from(&(lid, port.clone())).voices)
                        .max()
                        .map_or(1, |voices| u32::try_from(voices).unwrap_or(u32::MAX)),
                    panel: crate::surface::surface_panel(graph, hierarchy, id),
                }
            }
            Tile::Port(direction, name) => {
                let d = controller.registry().resolve(direction.kind()).ok();
                let description = match direction {
                    Direction::Input => "A Sub-patch Input: what comes in through this port of the sub-patch.",
                    Direction::Output => "A Sub-patch Output: what goes out through this port of the sub-patch.",
                };
                let (inputs, outputs) = match direction {
                    Direction::Input => (
                        Vec::new(),
                        vec![tile_port(
                            INPUT_OUT,
                            signal_into(&(lid, INPUT_OUT.to_string())),
                            description,
                        )],
                    ),
                    Direction::Output => (
                        vec![
                            level_cables
                                .iter()
                                .find(|cable| cable.to == (lid, OUTPUT_IN.to_string()))
                                .map_or_else(
                                    || tile_port(OUTPUT_IN, SignalType::Modulation, description),
                                    |cable| output_port(OUTPUT_IN, &cable.from, description),
                                ),
                        ],
                        Vec::new(),
                    ),
                };
                ModuleView {
                    id: id.0,
                    title: name,
                    hover: HoverText {
                        description: d.map_or_else(
                            || description.to_string(),
                            |d| format!("{}. {}", d.family.label(), d.description),
                        ),
                        name: Some(direction.kind().to_string()),
                        ..HoverText::default()
                    },
                    choice_icon: None,
                    icon: Some(d.map_or(kudelma_core::Family::Interface, |d| d.family).icon()),
                    position: place(id),
                    size: sizes.get(&id.0).copied(),
                    unknown: false,
                    voices: 1,
                    inputs,
                    outputs,
                    panel: port_place_panel(&port_place(hierarchy, level, id, direction)),
                }
            }
            Tile::Slot(_) => {
                let Some(state) = hierarchy.slot(id) else { continue };
                let name = hierarchy.tile_name(id).unwrap_or_default();
                let part = hierarchy.part_of_slot(id);
                let part_node = part.and_then(|part| graph.node(part));
                let part_name = part.and_then(|part| match part_node {
                    Some(node) => Some(node.descriptor.name.to_string()),
                    None => hierarchy.tile_name(part),
                });
                let note = kudelma_patch::hierarchy::no_part_text(state.role);
                let role_port = |port: &kudelma_core::RolePort, into: bool| PortView {
                    label: port.label.to_string(),
                    hover: HoverText::new(port.label, port.description, port.name),
                    signal: signal_role(port.signal),
                    shape: signal_shape(port.signal),
                    badge: if into {
                        0
                    } else {
                        behind
                            .source(level, &(lid, port.name.to_string()))
                            .and_then(|(module, output)| {
                                let index = graph.node(module)?.output_index(&output)?;
                                badges.get(&OutputRef { module, port: index }).copied()
                            })
                            .unwrap_or(0)
                    },
                    follows_transport: None,
                    unused: false,
                };
                let panel = match (part, part_node) {
                    (Some(part), Some(node)) => {
                        let mut panel = panel_for(node.descriptor, &node.params);
                        show_cabled_signal(graph, part, node.descriptor, &mut panel);
                        snap_to_the_bar(signature, node.descriptor, &mut panel);
                        lay_out_notes(tuning_steps, node.descriptor, &node.params, &mut panel);
                        crate::surface::mark_exposed(graph, hierarchy, part, node.descriptor, &mut panel);
                        panel
                    }
                    (Some(part), None) => crate::surface::surface_panel(graph, hierarchy, part),
                    // An empty slot draws its note, one sentence a line, as
                    // text that is not a control (sub-patches.md, Empty slots).
                    (None, _) => {
                        let lines: Vec<&str> = note.split_inclusive(". ").map(str::trim).collect();
                        PanelView {
                            width: 10,
                            height: lines.len().max(3) as u8,
                            widgets: lines
                                .iter()
                                .enumerate()
                                .map(|(row, line)| WidgetView {
                                    kind: WidgetViewKind::Note { width: 10 },
                                    takes_modulation: false,
                                    level: false,
                                    joined: None,
                                    x: 0,
                                    y: row as u8,
                                    label: (*line).to_string(),
                                    hover: HoverText::default(),
                                    hidden: false,
                                    exposed: false,
                                    inert: false,
                                    unused: None,
                                    given_size: None,
                                })
                                .collect(),
                            ..PanelView::default()
                        }
                    }
                };
                ModuleView {
                    id: id.0,
                    title: name.clone(),
                    hover: HoverText {
                        description: match &part_name {
                            Some(part) => format!("Slot for {}. Holds {part}. Swap from its menu.", state.role.name),
                            None => format!("Slot for {}. {note}", state.role.name),
                        },
                        name: Some(state.role.kind()),
                        ..HoverText::default()
                    },
                    // A filled slot shows its part's family; an empty one
                    // has none to show.
                    icon: part_node.map(|node| node.descriptor.family.icon()),
                    choice_icon: part_node.and_then(kudelma_picture::set_choice_icon),
                    position: place(id),
                    size: sizes.get(&id.0).copied(),
                    unknown: false,
                    voices: 1,
                    inputs: state.role.inputs.iter().map(|port| role_port(port, true)).collect(),
                    outputs: state.role.outputs.iter().map(|port| role_port(port, false)).collect(),
                    panel,
                }
            }
            Tile::Module => continue,
        };
        modules.push(view);
    }

    // The port an end of the level names on its tile: a module's by name,
    // an instance's by its place in the port list, a port tile's one port.
    let port_of = |end: &End, input: bool| -> Option<(u32, usize, SignalType)> {
        let id = hierarchy.id_at(level, end.0)?;
        if let Some(node) = graph.node(id) {
            let (index, signal) = if input {
                let i = node.input_index(&end.1)?;
                (
                    i,
                    node.descriptor
                        .inputs
                        .get(i)
                        .map_or(SignalType::Modulation, |p| p.signal),
                )
            } else {
                let i = node.output_index(&end.1)?;
                (
                    i,
                    node.descriptor
                        .outputs
                        .get(i)
                        .map_or(SignalType::Modulation, |p| p.signal),
                )
            };
            return Some((id.0, index, signal));
        }
        match hidden.tile(graph, id)? {
            Tile::Instance(_) => {
                let (inputs, outputs) = hierarchy.instance_ports(id);
                let list = if input { inputs } else { outputs };
                let index = list.iter().position(|(_, name)| *name == end.1)?;
                let signal = if input { signal_into(end) } else { signal_from(end) };
                Some((id.0, index, signal))
            }
            Tile::Port(direction, _) => {
                let fits = match direction {
                    Direction::Input => !input && end.1 == INPUT_OUT,
                    Direction::Output => input && end.1 == OUTPUT_IN,
                };
                fits.then(|| (id.0, 0, if input { signal_from(end) } else { signal_into(end) }))
            }
            Tile::Slot(_) => {
                let state = hierarchy.slot(id)?;
                let list = if input { state.role.inputs } else { state.role.outputs };
                let index = list.iter().position(|port| port.name == end.1)?;
                Some((id.0, index, list[index].signal))
            }
            Tile::Module => None,
        }
    };
    let cables: Vec<CableView> = level_cables
        .into_iter()
        .filter_map(|cable| {
            let (from_id, from_index, signal) = port_of(&cable.from, false)?;
            let (to_id, to_index, _) = port_of(&cable.to, true)?;
            // A unit delay is marked where the engine put it: on a module's
            // input, or on the first inner input behind a port.
            let delayed_at = if graph.node(ModuleId(to_id)).is_some() {
                Some(InputRef {
                    module: ModuleId(to_id),
                    port: to_index,
                })
            } else {
                behind.first_input(level, &cable.to).and_then(|(id, name)| {
                    graph
                        .node(id)?
                        .input_index(&name)
                        .map(|port| InputRef { module: id, port })
                })
            };
            Some(CableView {
                from: (from_id, from_index),
                to: (to_id, to_index),
                signal: signal_role(signal),
                width: {
                    let width = width_from(&cable.from);
                    match (width.voices > 1, width.sides == 2) {
                        (false, false) => CableWidth::Mono,
                        (false, true) => CableWidth::Stereo,
                        (true, false) => CableWidth::Bundle,
                        (true, true) => CableWidth::StereoBundle,
                    }
                },
                delayed: delayed_at.is_some_and(|input| delayed.contains(&input)),
            })
        })
        .collect();

    // Lines use the level's own endpoints, as the Matrix and file do.
    let modulations = hierarchy
        .level_assignments(graph, level)
        .filter_map(|(id, a, shown)| {
            graph.node(a.target)?.descriptor.params.get(a.param)?;
            let (module, port, _) = port_of(&shown.source, false)?;
            let to = hierarchy.id_at(level, shown.target.0)?;
            let name = hierarchy
                .slot(to)
                .map_or(shown.target.1.clone(), |slot| slot.own_param(&shown.target.1));
            let widget = crate::surface::find_control(graph, hierarchy, to.0, &name);
            let cell = widget.and_then(|w| crate::crossings::cell_of(graph.node(to)?.descriptor, w, &name));
            Some(ModulationView {
                id: id.0,
                from: (module, port),
                to: to.0,
                widget,
                cell,
                enabled: a.enabled,
            })
        })
        .collect();

    let non_live: Vec<_> = modules
        .iter()
        .flat_map(|module| non_live_controls(graph, hierarchy, module))
        .collect();
    let driven = driven_tiles(graph, hierarchy, &modules);
    describe_connections(&mut modules, &cables, graph);
    Scene::new(modules, cables)
        .with_modulations(modulations)
        .with_non_live_controls(non_live)
        .with_driven_tiles(driven)
}

/// The controls of a tile that change how the graph is built, which take no
/// MIDI learn and no modulation.
fn non_live_controls(graph: &Graph, hierarchy: &Hierarchy, tile: &ModuleView) -> Vec<(u32, usize)> {
    (0..tile.panel.widgets.len())
        .filter_map(|widget| {
            let target = crate::surface::control_target(
                graph,
                hierarchy,
                tile.id,
                crate::surface::WidgetIndex(widget),
                kudelma_canvas::ControlPart::Main,
            )?;
            target.spec.options.shapes_graph.then_some((tile.id, widget))
        })
        .collect()
}

/// The scene of the Panel pane: the surface `tile` shows, alone, named
/// `title` (panels.md, The Panel pane).
pub(crate) fn panel_scene(controller: &Controller, hierarchy: &Hierarchy, tile: ModuleId, title: String) -> Scene {
    let graph = controller.graph();
    let mut panel = crate::surface::surface_panel(graph, hierarchy, tile);
    // The pane says itself that its panel is empty, in its own words.
    if crate::surface::shows_nothing(&panel) {
        panel.labels.clear();
    }
    let view = ModuleView {
        id: tile.0,
        title,
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::ORIGIN,
        size: None,
        unknown: false,
        inputs: Vec::new(),
        outputs: Vec::new(),
        voices: 1,
        panel,
    };
    let non_live = non_live_controls(graph, hierarchy, &view);
    let driven = driven_tiles(graph, hierarchy, std::slice::from_ref(&view));
    Scene::panel(view)
        .with_non_live_controls(non_live)
        .with_driven_tiles(driven)
}

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod tests;
