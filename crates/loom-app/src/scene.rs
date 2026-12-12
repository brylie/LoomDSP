//! Builds the canvas scene from the engine graph.

use crate::clip::ClipHolds;
use loom_canvas::{
    CableView, CableWidth, HoverText, ModulationView, ModuleView, PanelValues, PanelView, PartText, PartValue,
    PortShape, PortView, Reading, Scene, TransportSignal, WidgetValue, WidgetView, WidgetViewKind,
};
use loom_core::ModuleNames;
use loom_core::{
    Controller, DisplayKind, Graph, InputRef, ModuleDescriptor, ModuleId, OutputRef, ParamSpec, PortDefault, PortSpec,
    SignalType, WidgetKind,
};
use loom_patch::{Direction, End, Hierarchy, ItemRef, ModulePath, Tile};
use loom_style::SignalRole;
use loom_ui_core::Point;
use std::collections::{BTreeMap, BTreeSet};

mod live_positions;
mod live_shape;

pub(crate) use live_positions::{HeldPositions, LiveSource};

/// Light and meter values by module and widget, including the right meter side.
pub type ShownValues = BTreeMap<(u32, usize), (f32, f32, Option<(f32, f32)>)>;

/// The display values a module's own texts read, by module: its readouts'
/// own text and its spoken line, from one reading of the light thread's
/// (`lights::TEXTS`). A module not in it reads 0 for each, as before its
/// first reading.
pub type TextValues = BTreeMap<u32, [f32; loom_core::MAX_DISPLAYS]>;

/// The text values among the lights the light thread last sent.
pub fn text_values(lights: &BTreeMap<crate::lights::Light, f32>) -> TextValues {
    let mut texts = TextValues::new();
    for (&(module, widget, read), &value) in lights {
        if widget == crate::lights::TEXTS && read < loom_core::MAX_DISPLAYS {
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
fn describe_connections(modules: &mut [ModuleView], cables: &[CableView], graph: &loom_core::Graph) {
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
    graph: &loom_core::Graph,
    (module, input): (ModuleId, usize),
    plugged: bool,
    stop: bool,
) {
    if plugged && let Some(words) = d.cabled_text(input) {
        line.push_str(", ");
        line.push_str(words);
    }
    let cabled = |port| graph.source_of(loom_core::InputRef { module, port }).is_some();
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
    loom_core::Family::ALL
        .into_iter()
        .find(|family| family.icon() == icon)
        .map(loom_core::Family::label)
}

fn port_view(spec: &PortSpec, width: loom_core::Width) -> PortView {
    let (min, max) = spec.nominal_range();
    let mut hover = HoverText::new(
        spec.label,
        &format!("{} Usually {min} to {max}.", spec.description),
        spec.name,
    );
    append_width(&mut hover, width);
    PortView {
        label: spec.label.to_string(),
        hover,
        signal: signal_role(spec.signal),
        shape: signal_shape(spec.signal),
        badge: 0,
        follows_transport: None,
    }
}

/// Adds the same width hint to direct and sub-patch output ports.
fn append_width(hover: &mut HoverText, width: loom_core::Width) {
    if let Some(label) = width_label(width) {
        hover.description.push(' ');
        hover.description.push_str(&label);
        hover.description.push('.');
    }
}

/// A non-mono width as the port hover and inspector name it.
pub(crate) fn width_label(width: loom_core::Width) -> Option<String> {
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
                WidgetKind::XyPad { y } => WidgetViewKind::XyPad {
                    parts: Box::new([part_text(d, w.bind()), part_text(d, y)]),
                },
                WidgetKind::Range { high, vertical } => WidgetViewKind::Range {
                    vertical,
                    parts: Box::new([part_text(d, w.bind()), part_text(d, high)]),
                },
                WidgetKind::Meter => WidgetViewKind::Meter {
                    zero: d.meter_display(w).map_or(0.0, |display| display.range.zero()),
                    clips: d.meter_display(w).is_none(),
                },
                WidgetKind::Readout { width, .. } => WidgetViewKind::Readout { width },
                WidgetKind::Scope => WidgetViewKind::Scope {
                    signal: declared_signal(d, w.bind()),
                },
                WidgetKind::LevelHistory => WidgetViewKind::LevelHistory,
                WidgetKind::Spectrum => WidgetViewKind::Spectrum,
                WidgetKind::XyScope { .. } => WidgetViewKind::XyScope,
                WidgetKind::Face { face, width, height } => {
                    WidgetViewKind::Face(Box::new(crate::faces::view(d, face, width, height, values)))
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
                WidgetKind::Grid { spec } => WidgetViewKind::Grid(Box::new(crate::data_widgets::grid_view(d, w, spec))),
                WidgetKind::Curve { spec } => WidgetViewKind::Curve(Box::new(crate::data_widgets::curve_view(spec))),
                WidgetKind::GridShow => crate::data_widgets::picker_view(),
                WidgetKind::ChordField { field } => crate::chord_lists::list_view(field),
                kind if w.is_control() => {
                    let spec = d.param_index(w.bind()).and_then(|index| d.control_spec(index, values));
                    crate::surface::view_kind(kind, spec.as_ref())
                }
                // Light, and any kind this app does not draw yet.
                _ => WidgetViewKind::Light,
            };
            let (label, hover) = if w.is_control() {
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
                // text is its slot's.
                let slot = d.data.iter().find(|s| s.name == slot);
                let caption = match w.kind {
                    WidgetKind::Grid { spec } if spec.lanes.len() == 1 => spec.lanes[0].label,
                    WidgetKind::Curve { .. } => slot.map_or("", |s| s.label),
                    _ => "",
                };
                slot.map_or((caption, HoverText::default()), |s| {
                    (caption, HoverText::new(s.label, s.description, s.name).titled(s.label))
                })
            } else if let Some(face) = w.face_spec() {
                // A face says how to use what only the pointer can do there,
                // and its keyboard twin: Divide's double-click
                // (module-faces.md, Divide near zero).
                let how = match face.draws {
                    loom_core::FaceDraw::NumberLine {
                        form: loom_core::LineForm::Quotient { .. },
                    } => crate::faces::RESET_COUNTS_HOW,
                    loom_core::FaceDraw::NumberLine { .. }
                    | loom_core::FaceDraw::PhaseRing { .. }
                    | loom_core::FaceDraw::ResponseCurve { .. }
                    | loom_core::FaceDraw::Measured { .. }
                    | loom_core::FaceDraw::Taps { .. } => "",
                };
                ("", HoverText::new("", how, "").titled(d.name))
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
            } else {
                let display = d.displays.iter().find(|v| v.name == w.bind());
                display.map_or((w.bind(), HoverText::default()), |v| {
                    (v.label, HoverText::new(v.label, v.description, v.name))
                })
            };
            WidgetView {
                kind,
                x: w.x,
                y: w.y,
                // A widget can caption itself, such as "1" under a mixer
                // strip; the hover text keeps the full label. A meter's peak
                // hold readout takes its caption's row.
                label: if w.kind == WidgetKind::Meter && d.meter_display(w).is_none() {
                    String::new()
                } else {
                    w.caption.unwrap_or(label).to_string()
                },
                hover,
                hidden: false,
                exposed: false,
                inert: false,
                given_size: (w.width.is_some() || w.beside_knobs).then(|| d.widget_size(w)),
                takes_modulation: d.widget_takes_modulation(w),
            }
        })
        .collect();
    PanelView {
        width: d.panel.width,
        height: d.panel.height,
        widgets,
        ..PanelView::default()
    }
}

/// The signal a module's output declares, or audio for one it does not have.
fn declared_signal(d: &ModuleDescriptor, output: &str) -> SignalRole {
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
pub(crate) fn scope_signal(graph: &loom_core::Graph, id: ModuleId, d: &ModuleDescriptor, output: &str) -> SignalRole {
    if d.inputs.len() == 1
        && d.outputs.len() == 1
        && let Some(from) = graph.source_of(InputRef { module: id, port: 0 })
        && let Some(port) = (graph.node(from.module)).and_then(|node| node.descriptor.outputs.get(from.port))
    {
        return signal_role(port.signal);
    }
    declared_signal(d, output)
}

/// Gives the scopes on the panel of module `id` the signal they show.
fn show_cabled_signal(graph: &loom_core::Graph, id: ModuleId, d: &ModuleDescriptor, panel: &mut PanelView) {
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
        .map(|w| !w.is_control() && !d.is_widget_shown(w, values))
        .collect();
    if displays.iter().any(|&h| h) {
        close_up_columns(&mut panel, &displays);
    }
    let hidden: Vec<bool> = d
        .panel
        .widgets
        .iter()
        .map(|w| w.is_control() && d.param_index(w.bind()).is_some_and(|i| !d.is_shown(i, values)))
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
    let covers = |w: &WidgetView, c: u8| w.x <= c && c < w.x + w.size().0;
    let mut removed = 0;
    for c in (0..panel.width).rev() {
        let by_hidden = panel.widgets.iter().any(|w| w.hidden && covers(w, c));
        let by_shown = panel.widgets.iter().any(|w| !w.hidden && covers(w, c));
        if by_hidden && !by_shown {
            for w in panel.widgets.iter_mut().filter(|w| !w.hidden && w.x > c) {
                w.x -= 1;
            }
            removed += 1;
        }
    }
    panel.width -= removed;
    // Past the new edge, so nothing takes it for a widget beside another.
    for widget in panel.widgets.iter_mut().filter(|w| w.hidden) {
        widget.x = widget.x.max(panel.width);
    }
}

/// The width and height of a module's panel at its default values, in grid
/// units, which is the size a new tile gets.
pub fn default_panel_size(d: &ModuleDescriptor) -> (u8, u8) {
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let panel = panel_for(d, &values);
    (panel.width, panel.height)
}

/// Hides the marked widgets and closes the panel up around them, keeping
/// its width (ADR-0030). A row that loses a widget closes its gap, keeps
/// the smallest spacing it had between its widgets, and is centred again in
/// the space the row had. A number one grid row below knobs is in their row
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
    for row in rows {
        let all: Vec<usize> = (0..panel.widgets.len()).filter(|&i| row_of[i] == row).collect();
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
        let shown: Vec<usize> = placed.into_iter().filter(|&i| !panel.widgets[i].hidden).collect();
        let widths: u8 = shown.iter().map(|&i| panel.widgets[i].size().0).sum();
        let gaps = gap.saturating_mul(u8::try_from(shown.len().saturating_sub(1)).unwrap_or(u8::MAX));
        let used = widths.saturating_add(gaps);
        let mut x = start + (end - start - used.min(end - start)) / 2;
        for i in shown {
            panel.widgets[i].x = x;
            x += panel.widgets[i].size().0 + gap;
        }
    }
    // Remove grid rows that no shown widget covers but a hidden one did.
    let covers = |w: &WidgetView, r: u8| w.y <= r && r < w.y + w.size().1;
    let mut removed = 0;
    for r in (0..panel.height).rev() {
        let by_hidden = panel.widgets.iter().any(|w| w.hidden && covers(w, r));
        let by_shown = panel.widgets.iter().any(|w| !w.hidden && covers(w, r));
        if by_hidden && !by_shown {
            for w in panel.widgets.iter_mut().filter(|w| !w.hidden && w.y > r) {
                w.y -= 1;
            }
            removed += 1;
        }
    }
    panel.height -= removed;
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

/// The values the panel layout depends on: each mode parameter that some
/// `shown_when` names, by module (ADR-0030), and each that says what an
/// input plays unplugged, since the port's hover text follows it
/// (ADR-0066). The app rebuilds the scene when this changes, which is a
/// mode click, never a knob turn.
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
            if p.options.shapes_graph || p.options.unplugged.is_some() {
                key.push((id.0, index, node.params[index].round() as i64));
            }
            if let Some(when) = p.options.shown_when
                && let Some(mode) = d.param_index(when.param)
            {
                let value = node.params.get(mode).copied().unwrap_or(d.params[mode].default);
                key.push((id.0, mode, value.round() as i64));
            }
        }
        for w in d.panel.widgets {
            if let Some(when) = w.shown_when
                && let Some(mode) = d.param_index(when.param)
            {
                let value = node.params.get(mode).copied().unwrap_or(d.params[mode].default);
                key.push((id.0, mode, value.round() as i64));
            }
        }
    }
    key.dedup();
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
/// Live positions come from `source`.
pub fn update_live_values(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    scope: LiveScope<'_>,
    source: &mut LiveSource<'_>,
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
    update_live_shapes(values, controller, hierarchy, scope, source, &done);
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
    moved: &BTreeSet<(ModuleId, usize)>,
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

/// Sets one face's picture, description, and bands. The picture is built
/// again only when its parameters, patched outputs, or rate changed. Each
/// band runs from the knob to what the module uses: `reading`, its display
/// value, or for a face that reads none, the modulated parameter; with
/// reduced motion, the last second's range from `reduced` (module-faces.md,
/// The band). The description and the bands are live values (rule 2),
/// and so is the picture when a tempo ramp from `ramped_from` alone moved
/// it.
fn fill_face(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &loom_core::Node, usize, &loom_core::FaceSpec),
    (reading, tempo, ramped_from): (Option<f32>, loom_core::Tempo, Option<loom_core::Tempo>),
    reduced: Option<&FaceRanges>,
) {
    let d = node.descriptor;
    let sample_rate = controller.config().sample_rate;
    let patched = |output: &str| crate::faces::is_patched(controller.graph(), id, d, output);
    let key = crate::faces::face_key(d, face, node, sample_rate, tempo, &patched);
    let kept = values.get(id.0, index).and_then(|v| v.face.as_ref());
    // The ramp alone moved it when the kept picture is the one at the tempo
    // before the ramp.
    let ramped = ramped_from.is_some_and(|from| {
        kept.is_some_and(|kept| {
            kept.key != key && kept.key == crate::faces::face_key(d, face, node, sample_rate, from, &patched)
        })
    });
    let face_value = match kept {
        Some(kept) if kept.key == key => kept.clone(),
        _ => crate::faces::value(d, face, node, sample_rate, tempo, &patched),
    };
    let slot = hierarchy.slot_of_part(id);
    // Its description: the settings, what moves each frequency, and the
    // closing sentence (module-faces.md, rule 2).
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    let mut bands = Vec::new();
    for handle in face.handles {
        let Some(along) = d.param_index(handle.along) else {
            continue;
        };
        let used = match reduced.and_then(|ranges| ranges.get(&(id.0, index, along))) {
            Some(range) => Some(*range),
            None => if face.reads.is_empty() {
                crate::faces::modulated_hz(controller, id, node, along)
            } else {
                reading
            }
            .map(|hz| [hz, hz]),
        };
        // A taps face's time moves with the shown time handle's parameter,
        // Note's in Notes mode (module-faces.md, The band shows modulation).
        let source = crate::faces::taps::band_source(d, face, &node.params, along);
        let sources = crate::faces::BandSources::of(controller.graph(), id, node, source);
        let Some((anchor, axis, spec)) = crate::faces::band_terms(face, node, along, sample_rate, tempo) else {
            continue;
        };
        description.extend(crate::faces::band_sentence(sources, &spec, anchor, used, axis));
        let band = crate::faces::band(sources, anchor, used, axis);
        bands.push((handle.along, band));
    }
    // A measured face's words come with its spectrum, so they are set only
    // before the first (module-faces.md, Spectrum's face).
    let measured = face.measured_output().is_some();
    if measured {
        description.push("Silent.".to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    // The picture is steady; the words move with the readings, so they are
    // a live value (module-faces.md, rule 2).
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let text = description.join(" ");
    if !measured || values.face_text(id.0, index).is_none() {
        if let Some(slot) = slot {
            values.set_face_text(slot.0, index, text.clone());
        }
        values.set_face_text(id.0, index, text);
    }
    for (along, band) in bands {
        if let Some(slot) = slot {
            values.set_band(slot.0, index, along, band);
        }
        values.set_band(id.0, index, along, band);
    }
    // A picture a tempo ramp moved is a live value, as its words are, so
    // a screen reader gets it at most every 250 ms; any other change is
    // steady.
    let set = if ramped {
        PanelValues::set_live
    } else {
        PanelValues::set
    };
    if let Some(slot) = slot {
        set(values, slot.0, index, value.clone());
    }
    set(values, id.0, index, value);
}

/// Sets one number line's picture, description, and live marks: its
/// picture again only when its parameters or chosen ranges changed; each
/// input it draws from the probe on the output its cable comes from, or
/// its fixed normal with no cable (ADR-0043); its output from its own
/// probe; Divide's counts since its reset (module-faces.md, Where a face's
/// live values come from). The marks and the words are live values.
fn fill_line(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &loom_core::Node, usize, &loom_core::FaceSpec),
    form: &loom_core::LineForm,
    readings: &crate::faces::FaceReadings,
) {
    let d = node.descriptor;
    let graph = controller.graph();
    let sample_rate = controller.config().sample_rate;
    let patched = |output: &str| crate::faces::is_patched(graph, id, d, output);
    let key = crate::faces::value_key(d, node, sample_rate, &patched);
    let face_value = match values.get(id.0, index).and_then(|v| v.face.as_ref()) {
        Some(kept) if kept.key == key => kept.clone(),
        _ => crate::faces::value(d, face, node, sample_rate, tempo_now(controller), &patched),
    };
    let now = crate::faces::number_line::inputs_now(controller, id, form, readings);
    let words = crate::faces::number_line::live_words(d, form, node, &now);
    let live = loom_canvas::LineLive {
        marks: crate::faces::number_line::marks(d, form, node, &now),
        notes: crate::faces::number_line::notes(form, &now),
        words: words.clone(),
    };
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.extend(words);
    if crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set_line_live(tile, index, live.clone());
        values.set(tile, index, value.clone());
    }
}

/// Sets one phase ring's picture, description, and live phases, as
/// [`fill_line`] does for a number line (module-faces.md, Which phase ring
/// is which).
fn fill_ring(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &loom_core::Node, usize, &loom_core::FaceSpec),
    form: &loom_core::RingForm,
    readings: &crate::faces::FaceReadings,
) {
    let d = node.descriptor;
    let graph = controller.graph();
    let sample_rate = controller.config().sample_rate;
    let patched = |output: &str| crate::faces::is_patched(graph, id, d, output);
    let key = crate::faces::value_key(d, node, sample_rate, &patched);
    let face_value = match values.get(id.0, index).and_then(|v| v.face.as_ref()) {
        Some(kept) if kept.key == key => kept.clone(),
        _ => crate::faces::value(d, face, node, sample_rate, tempo_now(controller), &patched),
    };
    let now = match readings.held_rings.get(&(id.0, index)) {
        Some(held) => held.clone(),
        None => crate::faces::phase_ring::inputs_now(controller, id, index, form, readings),
    };
    let (mut live, handles) = crate::faces::phase_ring::live(form, node, &now);
    let words = crate::faces::phase_ring::live_words(form, node, &now);
    live.words = words.clone();
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.extend(words);
    if crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_ring_live(tile, index, live.clone(), handles.clone());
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
            let Some(loom_core::FaceDraw::PhaseRing { form }) = w.face_spec().map(|face| face.draws) else {
                return false;
            };
            if crate::faces::phase_ring::clocked(&form, node, false) {
                return false;
            }
            form.input().and_then(|name| d.input_index(name)).is_some_and(|port| {
                d.inputs[port].default == loom_core::PortDefault::BarPhase
                    && graph.source_of(loom_core::InputRef { module: id, port }).is_none()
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
                Some(loom_core::FaceDraw::NumberLine { form }) => ([Some(form.output()), None], form.inputs()),
                Some(loom_core::FaceDraw::PhaseRing { form }) => {
                    // Euclidean Rhythm in Clock mode reads no phase input
                    // unless a cable drives it (ADR-0066).
                    let cabled = crate::faces::phase_ring::phase_cabled(graph, id, &form);
                    let reads = !crate::faces::phase_ring::clocked(&form, node, cabled);
                    let inputs = form.input().filter(|_| reads).into_iter().collect();
                    ([form.output(), form.running()], inputs)
                }
                Some(
                    loom_core::FaceDraw::ResponseCurve { .. }
                    | loom_core::FaceDraw::Measured { .. }
                    | loom_core::FaceDraw::Taps { .. },
                )
                | None => {
                    continue;
                }
            };
            for name in own.into_iter().flatten() {
                if let Some(port) = d.outputs.iter().position(|p| p.name == name) {
                    outputs.push(OutputRef { module: id, port });
                }
            }
            for name in inputs {
                if let Some(port) = d.input_index(name)
                    && let Some(from) = graph.source_of(loom_core::InputRef { module: id, port })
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
                let face = w.face_spec().filter(|face| face.reads.is_empty())?;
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
    (reduced, tempo): (Option<&FaceRanges>, Option<loom_core::Tempo>),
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
    loom_core::Tempo,
    Option<loom_core::Tempo>,
);

/// The faces whose picture follows the tempo, by module and widget: those
/// with `FaceDraw::Taps::beats`, the Delay's.
fn tempo_faces(graph: &loom_core::Graph) -> impl Iterator<Item = (ModuleId, usize)> + '_ {
    graph.nodes().flat_map(|(id, node)| {
        node.descriptor
            .panel
            .widgets
            .iter()
            .enumerate()
            .filter_map(move |(index, w)| {
                let face = w.face_spec()?;
                matches!(face.draws, loom_core::FaceDraw::Taps { beats: true, .. }).then_some((id, index))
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
    let tempo = graph
        .node(transport)
        .and_then(|node| node.descriptor.param_index("tempo"));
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
    shown: Option<loom_core::Tempo>,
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
#[allow(clippy::too_many_arguments)]
pub fn update_panel_values_dragging(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    shown: &ShownValues,
    texts: &TextValues,
    holds: &ClipHolds,
    dragging: Option<loom_core::AssignmentId>,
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
                match face.draws {
                    loom_core::FaceDraw::NumberLine { form } => {
                        fill_line(values, controller, hierarchy, (id, node, index, face), &form, readings);
                        continue;
                    }
                    loom_core::FaceDraw::PhaseRing { form } => {
                        fill_ring(values, controller, hierarchy, (id, node, index, face), &form, readings);
                        continue;
                    }
                    loom_core::FaceDraw::ResponseCurve { .. }
                    | loom_core::FaceDraw::Measured { .. }
                    | loom_core::FaceDraw::Taps { .. } => {}
                }
                let reading = shown.get(&(id.0, index)).map(|(stored, _, _)| *stored);
                let tempo = readings.tempo.unwrap_or_else(|| tempo_now(controller));
                let face = (id, node, index, face);
                fill_face(
                    values,
                    controller,
                    hierarchy,
                    face,
                    (reading, tempo, readings.ramped_from),
                    reduced,
                );
                continue;
            }
            let value = if let WidgetKind::Shape { sample, .. } = w.kind {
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
                        let live = (w.kind.has_range() && all.iter().any(|r| r.enabled))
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
                        let value = if controller.follows_midi_clock() && d.role.is_transport() && w.binds("tempo") {
                            ((controller.rendered_tempo().unwrap_or(f64::from(value)) * 10.0).round() / 10.0) as f32
                        } else {
                            driven_run(controller, id, w).unwrap_or(value)
                        };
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
            values.set_spoken(id.0, panel_text(controller, node, line, texts.get(&id.0)));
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
    let (stored, peak, right) = shown.get(&display.key).copied().unwrap_or_default();
    if let WidgetKind::Readout { text: Some(text), .. } = w.kind {
        // A readout's own text (panel-widgets.md, Readout).
        return WidgetValue {
            position: stored,
            text: panel_text(controller, display.node, text, texts.get(&display.module.0)),
            ..WidgetValue::default()
        };
    }
    // A display value arrives as stored. A meter draws its place in the
    // range (panel-widgets.md), and its text says the value, even past the
    // end of the range.
    let position = d
        .meter_display(w)
        .map_or(stored, |display| display.range.position(stored));
    let reading = meter_reading(d, w, stored, right);
    let mut text = display_text(d, w, stored, right);
    let clips = w.kind == WidgetKind::Meter && d.meter_display(w).is_none();
    let hold = holds.get(display.key);
    if clips && hold.lit {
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

/// For the Transport's Run toggle while a cable drives its `run` input:
/// 1 or 0, from the module's `running` display value. `None` otherwise.
fn driven_run(controller: &Controller, id: ModuleId, w: &loom_core::Widget) -> Option<f32> {
    if controller.transport_module() != Some(id) || !w.binds("run") {
        return None;
    }
    let driven = controller
        .graph()
        .cables()
        .any(|(_, to)| to == InputRef { module: id, port: 0 });
    if !driven && !controller.follows_midi_clock() {
        return None;
    }
    let d = controller.graph().node(id)?.descriptor;
    let running = controller.display(id, d.display_index("running")?)?;
    Some(if running >= 0.5 { 1.0 } else { 0.0 })
}

/// The one number a meter's text says, with the range the meter draws, or
/// `None` for any other widget and for a meter whose text names no single
/// number: a stereo meter says two, and a level under the meter's floor is
/// "below -60 dB". [`display_text`] writes its number from this, so the
/// text and the number a screen reader is given come from one place.
fn meter_reading(
    d: &ModuleDescriptor,
    w: &loom_core::Widget,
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

/// What a module's own [`loom_core::PanelText`] says now: its display
/// values as `stored` holds them (0 for each before the first reading), its
/// parameters, and the tempo and time signature. It reads no display value
/// from the engine, so the text changes only when `stored` does. A trigger
/// reads 0, because reading one takes it.
pub(crate) fn panel_text(
    controller: &Controller,
    node: &loom_core::Node,
    text: loom_core::PanelText,
    stored: Option<&[f32; loom_core::MAX_DISPLAYS]>,
) -> String {
    let d = node.descriptor;
    let values = stored.copied().unwrap_or_default();
    let tempo = tempo_now(controller);
    text(&loom_core::PanelRead {
        displays: &values[..d.displays.len().min(values.len())],
        params: &node.params,
        tempo: tempo.bpm,
        quarters_per_bar: tempo.quarters_per_bar,
    })
}

/// The tempo the transport plays, in quarter notes per minute: the MIDI
/// clock's while the patch follows one and it has a tempo, else the
/// patch's own.
pub(crate) fn played_tempo(controller: &loom_core::Controller) -> f64 {
    controller
        .follows_midi_clock()
        .then(|| controller.rendered_tempo())
        .flatten()
        .unwrap_or_else(|| asked_transport(controller).0)
}

/// The time signature the transport plays: the one the patch's Transport
/// module sets.
pub(crate) fn played_signature(controller: &loom_core::Controller) -> loom_core::TimeSignature {
    asked_transport(controller).1
}

/// The tempo and time signature the patch's Transport module asks for, from
/// its parameters, so an edit on its tile counts at once. Without a
/// Transport, the controller's own settings.
fn asked_transport(controller: &loom_core::Controller) -> (f64, loom_core::TimeSignature) {
    controller
        .transport_module()
        .and_then(|id| controller.graph().node(id))
        .map(|node| loom_modules::transport::settings_of(&node.params))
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
pub(crate) fn tempo_now(controller: &Controller) -> loom_core::Tempo {
    tempo_of(controller, true)
}

/// The tempo as the Transport's settings give it, with no assignment and no
/// MIDI clock: what an edit changes. A taps face takes an edit at once and
/// a live change at most every 100 ms ([`crate::faces::FaceTempo`]).
pub(crate) fn edited_tempo(controller: &Controller) -> loom_core::Tempo {
    tempo_of(controller, false)
}

/// The tempo now, `live` with what an assignment or the MIDI clock does to
/// it, or as the settings give it ([`asked_transport`]).
fn tempo_of(controller: &Controller, live: bool) -> loom_core::Tempo {
    let (asked, signature) = asked_transport(controller);
    // An assignment on the Transport's tempo moves the tempo the engine plays.
    let modulated = controller.transport_module().filter(|_| live).and_then(|id| {
        let node = controller.graph().node(id)?;
        let index = node.descriptor.param_index("tempo")?;
        Some(f64::from(
            node.spec(index)?.denormalize(controller.modulated(id, index)?),
        ))
    });
    let tempo = loom_core::clamp_tempo(modulated.unwrap_or(asked));
    let bpm = controller
        .follows_midi_clock()
        .then(|| controller.rendered_tempo())
        .flatten()
        .filter(|_| live)
        .unwrap_or(tempo);
    loom_core::Tempo {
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
fn display_text(d: &ModuleDescriptor, w: &loom_core::Widget, position: f32, right: Option<(f32, f32)>) -> String {
    let reading = meter_reading(d, w, position, right);
    if let WidgetKind::Readout { .. } = w.kind {
        // A readout's text is what it shows. The registry checked its binding.
        return d
            .displays
            .iter()
            .find(|display| display.name == w.bind())
            .map_or_else(String::new, |display| display.range.text(position));
    }
    if let WidgetKind::XyScope { y } = w.kind {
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
        return format!("{}: {value:.1} {}", display.label, display.range.unit)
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
                format!("{:.1} dB", crate::live::position_db(position))
            } else {
                "below -60 dB".to_string()
            }
        };
        return match (right, reading) {
            (Some((rms, _)), _) => format!("{label}: L {}, R {}", level(position), level(rms)),
            (None, Some(reading)) => format!("{label}: {:.1} dB", reading.value),
            (None, None) => format!("{label}: {}", level(position)),
        };
    }
    let Some(display) = d.displays.iter().find(|v| v.name == w.bind()) else {
        return String::new();
    };
    match display.kind {
        // A value with names says its name (panels.md, Lights).
        DisplayKind::Level if matches!(display.range.format, loom_core::DisplayFormat::Choices(_)) => {
            format!("{}: {}", display.label, display.range.text(position))
        }
        DisplayKind::Level => format!("{}: {position:.2}", display.label),
        DisplayKind::Trigger if position > 0.0 => format!("{}: lit", display.label),
        DisplayKind::Trigger => format!("{}: dark", display.label),
    }
}

/// The outputs that meters on these tiles show, with the widget each one
/// feeds. A meter on a sub-patch's surface reads the inner output, so it and
/// the inner meter share one probe.
pub fn meter_outputs(controller: &Controller, hierarchy: &Hierarchy, tiles: &[u32]) -> Vec<((u32, usize), OutputRef)> {
    crate::surface::tile_displays(controller.graph(), hierarchy, tiles)
        .filter(|display| display.widget.kind == WidgetKind::Meter)
        .filter_map(|display| Some((display.key, display.output()?)))
        .collect()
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
        let window = d.param_index("window").map_or(HISTORY_WINDOWS[1], |i| {
            HISTORY_WINDOWS[(node.params[i].round().max(0.0) as usize).min(HISTORY_WINDOWS.len() - 1)]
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
    /// The output drawn across.
    pub x: OutputRef,
    /// The output drawn up.
    pub y: OutputRef,
    /// The input that feeds `y`, if the module has one at its port.
    pub y_input: Option<loom_core::InputRef>,
    /// Seconds of history.
    pub time: f32,
    /// The value at each edge of the frame.
    pub range: f32,
    /// True to turn the trace by 45 degrees.
    pub rotate: bool,
}

/// The XY scopes on these modules (panel-widgets.md, XY scope).
pub fn xy_outputs(controller: &Controller, modules: &[u32]) -> Vec<XyOutput> {
    let mut scopes = Vec::new();
    for &id in modules {
        let Some(node) = controller.graph().node(ModuleId(id)) else {
            continue;
        };
        let d = node.descriptor;
        let param = |name: &str, default: f32| d.param_index(name).map_or(default, |i| node.params[i]);
        let module = ModuleId(id);
        for (index, w) in d.panel.widgets.iter().enumerate() {
            let WidgetKind::XyScope { y } = w.kind else {
                continue;
            };
            let port = |name: &str| d.outputs.iter().position(|p| p.name == name);
            let (Some(x_port), Some(y_port)) = (port(w.bind()), port(y)) else {
                continue;
            };
            let choice = param("range", 1.0).round().max(0.0) as usize;
            scopes.push(XyOutput {
                widget: (id, index),
                x: OutputRef { module, port: x_port },
                y: OutputRef { module, port: y_port },
                y_input: (y_port < d.inputs.len()).then_some(loom_core::InputRef { module, port: y_port }),
                time: param("window", 0.02),
                range: XY_RANGES[choice.min(XY_RANGES.len() - 1)],
                rotate: param("rotate", 0.0) >= 0.5,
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
        let on = |name: &str| d.param_index(name).is_some_and(|i| node.params[i] >= 0.5);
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
                tilt: on("tilt"),
                hold: on("hold"),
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

/// The scopes on these tiles (`docs/design/panels.md`, Scope module). The
/// window and trigger come from the `window`, `auto`, `level`, and `slope`
/// parameters of the module it reads, when that has them, so a scope on a
/// sub-patch's surface shows what the inner one shows.
pub fn scope_outputs(controller: &Controller, hierarchy: &Hierarchy, tiles: &[u32]) -> Vec<ScopeOutput> {
    crate::surface::tile_displays(controller.graph(), hierarchy, tiles)
        .filter(|display| display.widget.kind == WidgetKind::Scope)
        .filter_map(|display| {
            let node = display.node;
            let param = |name: &str, default: f32| {
                let index = node.descriptor.param_index(name);
                index.map_or(default, |i| node.params[i])
            };
            Some(ScopeOutput {
                widget: display.key,
                output: display.output()?,
                window: param("window", 0.02),
                trigger: crate::live::Trigger::from_params(param("auto", 1.0), param("level", 0.0)),
                slope: crate::live::Slope::from_param(param("slope", 0.0)),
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
/// sub-patch as a tile with its name and ports, each Patch input and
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
    // Follows through slots and ports, kept for this build, so a long chain
    // of empty thru slots is walked once, not once per end on it.
    let behind = loom_patch::hierarchy::behind::Behind::new(hierarchy, graph);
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
                    .map_or(loom_core::Width::MONO, |source| report.width(source))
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
                    ..port_view(spec, input_width(port))
                })
                .collect();
            let mut outputs: Vec<PortView> = d
                .outputs
                .iter()
                .enumerate()
                .map(|(port, spec)| PortView {
                    badge: badges.get(&OutputRef { module: id, port }).copied().unwrap_or(0),
                    ..port_view(spec, controller.last_report().width(OutputRef { module: id, port }))
                })
                .collect();
            if let Some(unknown) = &node.unknown {
                let port = |name: &str| PortView {
                    label: name.to_string(),
                    hover: HoverText::new(name, "Not known to this version of LoomDSP", name),
                    signal: signal_role(SignalType::Modulation),
                    shape: PortShape::Circle,
                    badge: 0,
                    follows_transport: None,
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
                // The header's hover text: the family word first, since the
                // header's icon is decorative and stands for it, and the
                // type ID as the name.
                hover: loom_canvas::HoverText {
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
                    let mut panel = panel_for(d, &node.params);
                    show_cabled_signal(graph, id, d, &mut panel);
                    for (w, view) in d.panel.widgets.iter().zip(panel.widgets.iter_mut()) {
                        if clock_source.is_some()
                            && d.role.is_transport()
                            && ["tempo", "run", "reset"].iter().any(|param| w.binds(param))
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
    let tile_port = |name: &str, signal: SignalType, description: &str| PortView {
        label: name.to_string(),
        hover: HoverText::new(name, description, name),
        signal: signal_role(signal),
        shape: signal_shape(signal),
        badge: 0,
        follows_transport: None,
    };
    let flat_source = |end: &End| {
        let (module, name) = behind.source(level, end)?;
        Some(OutputRef {
            module,
            port: graph.node(module)?.output_index(&name)?,
        })
    };
    let width_from =
        |end: &End| flat_source(end).map_or(loom_core::Width::MONO, |source| controller.last_report().width(source));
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
                        name: Some(loom_patch::SUBPATCH_KIND.to_string()),
                        ..HoverText::default()
                    },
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
                    Direction::Input => "A Patch input: what comes in through this port of the sub-patch.",
                    Direction::Output => "A Patch output: what goes out through this port of the sub-patch.",
                };
                let (inputs, outputs) = match direction {
                    Direction::Input => (
                        Vec::new(),
                        vec![tile_port("out", signal_into(&(lid, "out".to_string())), description)],
                    ),
                    Direction::Output => (
                        vec![
                            level_cables
                                .iter()
                                .find(|cable| cable.to == (lid, "in".to_string()))
                                .map_or_else(
                                    || tile_port("in", SignalType::Modulation, description),
                                    |cable| output_port("in", &cable.from, description),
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
                    icon: Some(d.map_or(loom_core::Family::Interface, |d| d.family).icon()),
                    position: place(id),
                    size: sizes.get(&id.0).copied(),
                    unknown: false,
                    voices: 1,
                    inputs,
                    outputs,
                    panel: d.map_or_else(
                        || PanelView {
                            width: 10,
                            height: 2,
                            widgets: Vec::new(),
                            ..PanelView::default()
                        },
                        |d| panel_for(d, &[]),
                    ),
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
                let note = loom_patch::hierarchy::no_part_text(state.role);
                let role_port = |port: &loom_core::RolePort, into: bool| PortView {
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
                };
                let panel = match (part, part_node) {
                    (Some(part), Some(node)) => {
                        let mut panel = panel_for(node.descriptor, &node.params);
                        show_cabled_signal(graph, part, node.descriptor, &mut panel);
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
                                    x: 0,
                                    y: row as u8,
                                    label: (*line).to_string(),
                                    hover: HoverText::default(),
                                    hidden: false,
                                    exposed: false,
                                    inert: false,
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
                    Direction::Input => !input && end.1 == "out",
                    Direction::Output => input && end.1 == "in",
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
            Some(ModulationView {
                id: id.0,
                from: (module, port),
                to: to.0,
                widget,
                enabled: a.enabled,
            })
        })
        .collect();

    let non_live: Vec<_> = modules
        .iter()
        .flat_map(|module| non_live_controls(graph, hierarchy, module))
        .collect();
    describe_connections(&mut modules, &cables, graph);
    Scene::new(modules, cables)
        .with_modulations(modulations)
        .with_non_live_controls(non_live)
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
                loom_canvas::ControlPart::Main,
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
    Scene::panel(view).with_non_live_controls(non_live)
}

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod tests;
