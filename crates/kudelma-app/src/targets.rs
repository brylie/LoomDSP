//! Names for what is on a tile: `MODULE:NAME` as `--pointer`, `--center`,
//! and the control channel's `locate`, `screenshot`, and pointer commands
//! take it (`docs/design/control-channel.md`, rule 10).
//!
//! A name is looked up in a fixed order: a control by its parameter, an
//! output, an input, then a light or a meter by its display value. A
//! script reaches a display that shares its name with something earlier
//! with the `display:` prefix: the Level Meter's `11:out` is its output,
//! and `11:display:out` is its meter. In the same way `input:NAME` and
//! `output:NAME` name a port whose name a parameter or an output also has:
//! the Multimode Filter's `4:cutoff` is its knob, and `4:input:cutoff` its input.
//! `badge:OUTPUT` names an output's assignment count badge, such as
//! `5:badge:out`. A display's kind tells apart displays that show the same
//! thing: the Level Meter's `11:display:out` is its first display, its
//! meter, and `11:display:level_history:out` its level history. Two
//! displays of one kind on one name are counted: `display:meter:out:2`.
//! `param:NAME` names a module's own parameter only, and
//! `exposed:NAME` an item a sub-patch exposes on its tile, as the kinds
//! of a UI ID name them (`docs/design/ui-layer.md`, section 4, rule 2).
//! A data widget, such as a step grid, is found by its slot's name, last;
//! `data:NAME` finds a data widget only, for a slot that shares its name
//! with a parameter, a port, or a display value. `show:SLOT` names the
//! attribute picker of the step grid on slot SLOT, as its UI ID does, and
//! `cases:NAME` the rule squares of parameter NAME, whose own name finds the
//! number beside them.

use kudelma_canvas::{ControlPart, PORT_HIT_RADIUS, PanelValues, PortRef, Scene};
use kudelma_core::ModuleNames;
use kudelma_core::WidgetKind;
use kudelma_core::{Graph, ModuleId};
use kudelma_patch::{Hierarchy, Tile};

/// The word a display widget's kind has in its names and its UI ID, such
/// as `meter` or `level_history` (ui-layer.md, section 4, rule 2).
pub fn display_word(kind: &WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Light => "light",
        WidgetKind::Ring { .. } => "ring",
        WidgetKind::Readout { .. } => "readout",
        WidgetKind::Meter => "meter",
        WidgetKind::Scope => "scope",
        WidgetKind::LevelHistory => "level_history",
        WidgetKind::Spectrum => "spectrum",
        WidgetKind::XyScope { .. } => "xy_scope",
        WidgetKind::Shape { .. } => "shape",
        WidgetKind::Face { .. } => crate::surface::FACE,
        // A control is never a display: it has no display word.
        _ => "control",
    }
}

/// The prefix that names a light or a meter only.
pub const DISPLAY_PREFIX: &str = "display:";
/// The prefix that names an output's assignment count badge.
pub const BADGE_PREFIX: &str = "badge:";
/// The prefix that names an input only.
pub const INPUT_PREFIX: &str = "input:";
/// The prefix that names an output only.
pub const OUTPUT_PREFIX: &str = "output:";
/// The prefix that names a module's own parameter only: a control on a
/// module tile.
pub const PARAM_PREFIX: &str = "param:";
/// The prefix that names an exposed item only: a control on a sub-patch
/// tile's surface.
pub const EXPOSED_PREFIX: &str = "exposed:";
/// The prefix that names a data widget only, such as a step grid, by its
/// data slot's name.
pub const DATA_PREFIX: &str = "data:";
/// The prefix that names a step grid's attribute picker, by its grid's
/// slot: the picker's only name, as its UI ID's word is `show`.
pub const SHOW_PREFIX: &str = "show:";

/// The prefix that names a chord list, by its field's word and its grid's
/// slot (`chord:root:chords`): its only name, as its UI ID's word is
/// `chord`.
pub const CHORD_PREFIX: &str = "chord:";

/// The chord list `FIELD:SLOT` names, drawn on tile `module`: the list of
/// that field of the step grid on that slot.
fn chord_list(graph: &Graph, hierarchy: &Hierarchy, module: u32, name: &str) -> Option<Part> {
    let (field, slot) = name.split_once(':')?;
    let part = crate::surface::part_tile(hierarchy, module);
    let widgets = graph.node(ModuleId(part))?.descriptor.panel.widgets;
    let index = widgets
        .iter()
        .position(|w| w.picks_chord().is_some_and(|(on, of)| on == slot && of.word() == field))?;
    Some(Part::Data(module, index))
}

/// The attribute picker of the step grid on slot `slot`, drawn on tile
/// `module`: on a module tile or a slot's tile, whose part draws it.
fn show(graph: &Graph, hierarchy: &Hierarchy, module: u32, slot: &str) -> Option<Part> {
    let part = crate::surface::part_tile(hierarchy, module);
    let widgets = graph.node(ModuleId(part))?.descriptor.panel.widgets;
    let index = widgets.iter().position(|w| w.shows_grid() == Some(slot))?;
    Some(Part::Data(module, index))
}

/// The slot of the step grid that widget `widget` of tile `module` picks
/// the attribute of, when it is an attribute picker.
fn shown_slot(graph: &Graph, hierarchy: &Hierarchy, module: u32, widget: usize) -> Option<&'static str> {
    let part = crate::surface::part_tile(hierarchy, module);
    graph
        .node(ModuleId(part))?
        .descriptor
        .panel
        .widgets
        .get(widget)?
        .shows_grid()
}

/// The grid slot and the field of the chord list that widget `widget` of
/// tile `module` is, when it is one.
fn picked_chord(
    graph: &Graph,
    hierarchy: &Hierarchy,
    module: u32,
    widget: usize,
) -> Option<(&'static str, kudelma_core::ChordField)> {
    let part = crate::surface::part_tile(hierarchy, module);
    graph
        .node(ModuleId(part))?
        .descriptor
        .panel
        .widgets
        .get(widget)?
        .picks_chord()
}

/// The prefix that names a parameter's rule squares (panel-widgets.md,
/// Rule squares).
pub const CASES_PREFIX: &str = "cases:";
/// What a `MODULE:NAME` names on a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// A control on the panel, by widget index, bound to a parameter.
    Control(u32, usize),
    /// The second parameter of an XY pad or a range, by widget index.
    Second(u32, usize),
    /// A port.
    Port(PortRef),
    /// A light, a meter, or another display on the panel, by widget index.
    Display(u32, usize),
    /// A data widget on the panel, such as a step grid, by widget index:
    /// found by its data slot's name. A step grid's attribute picker is
    /// one too, named `show:SLOT`.
    Data(u32, usize),
    /// The assignment count badge of an output.
    Badge(PortRef),
}

/// Finds `name` on module `module`, in the order of rule 10: parameter,
/// output, input, display value, then data slot. `display:NAME` finds a
/// display value only, `data:NAME` a data widget, `input:NAME` an input,
/// `output:NAME` an output, and `badge:NAME` an output's badge. On a sub-patch tile a parameter or a
/// display is an exposed name, and the ports are the tile's; a port tile has
/// its one port.
pub fn find(graph: &Graph, hierarchy: &Hierarchy, module: u32, name: &str) -> Result<Part, String> {
    let Some(node) = graph.node(ModuleId(module)) else {
        return find_on_tile(graph, hierarchy, module, name);
    };
    let descriptor = node.descriptor;
    let widgets = descriptor.panel.widgets;
    let display = |name: &str| {
        let face = (name == crate::surface::FACE)
            .then(|| widgets.iter().position(|w| w.face_spec().is_some()))
            .flatten();
        // A Keys widget is found by its first key's name, as it is named;
        // it binds no one name (`Widget::binds`).
        let keys = |w: &kudelma_core::Widget| matches!(w.kind, WidgetKind::Keys { .. }) && w.bind() == name;
        face.or_else(|| {
            widgets
                .iter()
                .position(|w| (w.reads_display() && w.binds(name)) || keys(w))
        })
        .map(|index| Part::Display(module, index))
    };
    if let Some(name) = name.strip_prefix(DISPLAY_PREFIX) {
        return kinded_display(name, widgets.len(), |index, plain| {
            let w = &widgets[index];
            (w.reads_display() && w.binds(plain)).then(|| display_word(&w.kind))
        })
        .map(|index| Part::Display(module, index))
        .or_else(|| display(name))
        .ok_or_else(|| format!("module {module} ({}) has no display `{name}`", descriptor.name));
    }
    if let Some(name) = name.strip_prefix(BADGE_PREFIX) {
        return (0..node.output_count())
            .find(|&index| node.output_name(index) == Some(name))
            .map(|index| {
                Part::Badge(PortRef {
                    module,
                    output: true,
                    index,
                })
            })
            .ok_or_else(|| format!("module {module} ({}) has no output `{name}`", descriptor.name));
    }
    let port = |name: &str, output: bool| {
        let count = if output {
            node.output_count()
        } else {
            node.input_count()
        };
        (0..count)
            .find(|&index| if output { node.output_name(index) } else { node.input_name(index) } == Some(name))
            .map(|index| Part::Port(PortRef { module, output, index }))
    };
    for (prefix, output) in [(INPUT_PREFIX, false), (OUTPUT_PREFIX, true)] {
        if let Some(name) = name.strip_prefix(prefix) {
            let kind = if output { "output" } else { "input" };
            return port(name, output)
                .ok_or_else(|| format!("module {module} ({}) has no {kind} `{name}`", descriptor.name));
        }
    }
    let param = |name: &str| {
        widgets
            .iter()
            .position(|w| w.is_control() && w.bind() == name && w.kind != WidgetKind::Cases)
            .map(|index| Part::Control(module, index))
            .or_else(|| {
                let second = widgets.iter().position(|w| w.second() == Some(name))?;
                Some(Part::Second(module, second))
            })
    };
    if let Some(name) = name.strip_prefix(PARAM_PREFIX) {
        return param(name).ok_or_else(|| {
            format!(
                "module {module} ({}) has no control for a parameter `{name}`",
                descriptor.name
            )
        });
    }
    if let Some(name) = name.strip_prefix(CASES_PREFIX) {
        return widgets
            .iter()
            .position(|w| w.kind == WidgetKind::Cases && w.bind() == name)
            .map(|index| Part::Control(module, index))
            .ok_or_else(|| format!("module {module} ({}) has no rule squares for `{name}`", descriptor.name));
    }
    if let Some(name) = name.strip_prefix(EXPOSED_PREFIX) {
        return Err(format!(
            "module {module} ({}) is a module, so it exposes nothing: use `{PARAM_PREFIX}{name}`",
            descriptor.name
        ));
    }
    // A data widget, such as a step grid, binds no parameter or display:
    // it is found by its slot's name, last, since a slot may share its name
    // with either (control-channel.md, rule 10).
    let data = |name: &str| {
        widgets
            .iter()
            .position(|w| w.data_slot() == Some(name))
            .map(|index| Part::Data(module, index))
    };
    if let Some(name) = name.strip_prefix(DATA_PREFIX) {
        return data(name).ok_or_else(|| format!("module {module} ({}) has no data widget `{name}`", descriptor.name));
    }
    if let Some(name) = name.strip_prefix(SHOW_PREFIX) {
        return show(graph, hierarchy, module, name).ok_or_else(|| {
            format!(
                "module {module} ({}) has no attribute picker on `{name}`",
                descriptor.name
            )
        });
    }
    if let Some(name) = name.strip_prefix(CHORD_PREFIX) {
        return chord_list(graph, hierarchy, module, name)
            .ok_or_else(|| format!("module {module} ({}) has no chord list `{name}`", descriptor.name));
    }
    param(name)
        .or_else(|| port(name, true))
        .or_else(|| port(name, false))
        .or_else(|| display(name))
        .or_else(|| data(name))
        .ok_or_else(|| {
            format!(
                "module {module} ({}) has no control, port, light, meter, or data widget `{name}`",
                descriptor.name
            )
        })
}

/// The widget `KIND:NAME` names, the first display of that kind on `NAME`, or
/// `KIND:NAME:N`, the Nth of that kind. Only a number at the end is a count,
/// so a name with a colon in it stays whole. `word` is the kind's word of the
/// display at an index, when it shows the name, out of `count` widgets.
fn kinded_display(name: &str, count: usize, word: impl Fn(usize, &str) -> Option<&'static str>) -> Option<usize> {
    let (kind, rest) = name.split_once(':')?;
    let (plain, nth) = match rest
        .rsplit_once(':')
        .map(|(plain, count)| (plain, count.parse::<usize>()))
    {
        Some((plain, Ok(nth))) => (plain, nth.checked_sub(1)?),
        _ => (rest, 0),
    };
    (0..count).filter(|&index| word(index, plain) == Some(kind)).nth(nth)
}

/// Finds `name` on a tile that is not a graph module: a sub-patch tile's
/// exposed control, port, or display, a slot's part's control, port,
/// display, or data widget, or a port tile's one port, in the order of
/// rule 10.
fn find_on_tile(graph: &Graph, hierarchy: &Hierarchy, module: u32, name: &str) -> Result<Part, String> {
    let id = ModuleId(module);
    let tile = hierarchy.tile(graph, id).ok_or_else(|| format!("no module {module}"))?;
    let tile_name = hierarchy.tile_name(id).unwrap_or_default();
    let port = |name: &str, output: bool| tile_port(graph, hierarchy, module, name, output);
    for (prefix, output) in [(INPUT_PREFIX, false), (OUTPUT_PREFIX, true)] {
        if let Some(name) = name.strip_prefix(prefix) {
            let kind = if output { "output" } else { "input" };
            return port(name, output).ok_or_else(|| format!("module {module} ({tile_name}) has no {kind} `{name}`"));
        }
    }
    let holds_widgets = matches!(tile, Tile::Instance(_) | Tile::Slot(_));
    let count = if holds_widgets {
        crate::surface::widget_count(graph, hierarchy, module)
    } else {
        0
    };
    let word = |index: usize, plain: &str| {
        // A face binds no name, so it is found by the one it is given.
        let named = crate::surface::widget_binds(graph, hierarchy, module, index, plain)
            || crate::surface::widget_name(graph, hierarchy, module, index).as_deref() == Some(plain);
        // A data widget, such as a step grid, is no display: it is found
        // by its slot's name, below, and its attribute picker by `show:`.
        let shows = named && crate::surface::is_display(graph, hierarchy, module, index);
        shows.then(|| crate::surface::display_word(graph, hierarchy, module, index))
    };
    let display = |name: &str| {
        (0..count)
            .find(|&index| word(index, name).is_some())
            .map(|index| Part::Display(module, index))
    };
    if let Some(name) = name.strip_prefix(DISPLAY_PREFIX) {
        return kinded_display(name, count, word)
            .map(|index| Part::Display(module, index))
            .or_else(|| display(name))
            .ok_or_else(|| format!("module {module} ({tile_name}) has no display `{name}`"));
    }
    if let Some(name) = name.strip_prefix(BADGE_PREFIX) {
        return Err(format!("module {module} ({tile_name}) has no badge `{name}`"));
    }
    let control = |name: &str| match tile {
        Tile::Instance(_) | Tile::Slot(_) => {
            crate::surface::find_control(graph, hierarchy, module, name).map(|i| Part::Control(module, i))
        }
        _ => None,
    };
    // A sub-patch tile's controls are what its inside exposes, never a
    // parameter of its own.
    if let Some(name) = name.strip_prefix(EXPOSED_PREFIX) {
        return control(name).ok_or_else(|| format!("module {module} ({tile_name}) exposes no `{name}`"));
    }
    if let Some(name) = name.strip_prefix(PARAM_PREFIX) {
        return Err(format!(
            "module {module} ({tile_name}) has no parameters of its own: use `{EXPOSED_PREFIX}{name}`"
        ));
    }
    // A slot's part's data widget, such as a step grid, drawn on the slot's
    // tile (control-channel.md, rule 10).
    let data = |name: &str| crate::surface::find_data(graph, hierarchy, module, name).map(|i| Part::Data(module, i));
    if let Some(name) = name.strip_prefix(DATA_PREFIX) {
        return data(name).ok_or_else(|| format!("module {module} ({tile_name}) has no data widget `{name}`"));
    }
    if let Some(name) = name.strip_prefix(SHOW_PREFIX) {
        return show(graph, hierarchy, module, name)
            .ok_or_else(|| format!("module {module} ({tile_name}) has no attribute picker on `{name}`"));
    }
    if let Some(name) = name.strip_prefix(CHORD_PREFIX) {
        return chord_list(graph, hierarchy, module, name)
            .ok_or_else(|| format!("module {module} ({tile_name}) has no chord list `{name}`"));
    }
    control(name)
        .or_else(|| port(name, true))
        .or_else(|| port(name, false))
        .or_else(|| display(name))
        .or_else(|| data(name))
        .ok_or_else(|| {
            format!("module {module} ({tile_name}) has no control, port, light, meter, or data widget `{name}`")
        })
}

/// The port named `name` facing `output` on a tile that is not a graph
/// module: one of a sub-patch tile's ports, or a port tile's one port.
pub(crate) fn tile_port(graph: &Graph, hierarchy: &Hierarchy, module: u32, name: &str, output: bool) -> Option<Part> {
    let id = ModuleId(module);
    let index = match hierarchy.tile(graph, id)? {
        Tile::Instance(_) => {
            let (inputs, outputs) = hierarchy.instance_ports(id);
            let list = if output { outputs } else { inputs };
            list.iter().position(|(_, port)| port == name)?
        }
        Tile::Port(direction, _) => {
            let faces_out = direction == kudelma_patch::Direction::Input;
            (faces_out == output && direction.own_port() == name).then_some(0)?
        }
        Tile::Slot(_) => {
            let state = hierarchy.slot(id)?;
            let list = if output { state.role.outputs } else { state.role.inputs };
            list.iter().position(|port| port.name == name)?
        }
        Tile::Module => return None,
    };
    Some(Part::Port(PortRef { module, output, index }))
}

/// The name of a port on a tile, by its place: a module's port, a sub-patch
/// tile's, or a port tile's one port.
pub(crate) fn port_name(graph: &Graph, hierarchy: &Hierarchy, port: PortRef) -> Option<String> {
    let id = ModuleId(port.module);
    if let Some(node) = graph.node(id) {
        return Some(if port.output {
            node.output_name(port.index)?.to_string()
        } else {
            node.input_name(port.index)?.to_string()
        });
    }
    match hierarchy.tile(graph, id)? {
        Tile::Instance(_) => {
            let (inputs, outputs) = hierarchy.instance_ports(id);
            let list = if port.output { outputs } else { inputs };
            Some(list.get(port.index)?.1.clone())
        }
        Tile::Port(direction, _) => {
            let faces_out = direction == kudelma_patch::Direction::Input;
            (faces_out == port.output && port.index == 0).then(|| direction.own_port().to_string())
        }
        Tile::Slot(_) => {
            let state = hierarchy.slot(id)?;
            let list = if port.output {
                state.role.outputs
            } else {
                state.role.inputs
            };
            Some(list.get(port.index)?.name.to_string())
        }
        Tile::Module => None,
    }
}

/// The name that finds `part` again: `MODULE:NAME` when that finds it, or
/// else the name with the prefix of its kind (`display:`, `data:`,
/// `input:`, `output:`), for a part whose name something earlier in rule
/// 10 also has. A badge always has `badge:`. `None` when the module or the part is
/// gone.
pub fn name(graph: &Graph, hierarchy: &Hierarchy, part: Part) -> Option<String> {
    if let Part::Data(module, widget) = part
        && let Some(slot) = shown_slot(graph, hierarchy, module, widget)
    {
        return Some(format!("{module}:{SHOW_PREFIX}{slot}"));
    }
    if let Part::Data(module, widget) = part
        && let Some((slot, field)) = picked_chord(graph, hierarchy, module, widget)
    {
        return Some(format!("{module}:{CHORD_PREFIX}{}:{slot}", field.word()));
    }
    let plain: String = match part {
        Part::Control(module, widget) | Part::Display(module, widget) => {
            crate::surface::widget_name(graph, hierarchy, module, widget)?
        }
        Part::Data(module, widget) => crate::surface::data_slot_name(graph, hierarchy, module, widget)?.to_string(),
        Part::Second(module, widget) => graph
            .node(ModuleId(module))?
            .descriptor
            .panel
            .widgets
            .get(widget)?
            .second()?
            .to_string(),
        Part::Port(port) | Part::Badge(port) => port_name(graph, hierarchy, port)?,
    };
    let plain = plain.as_str();
    let module = match part {
        Part::Control(module, _) | Part::Second(module, _) | Part::Display(module, _) | Part::Data(module, _) => module,
        Part::Port(port) | Part::Badge(port) => port.module,
    };
    // A display after another on the same name is named by its kind, and
    // counted only after another of its own kind.
    if let Part::Display(_, widget) = part {
        let word = |index| crate::surface::display_word(graph, hierarchy, module, index);
        let earlier = |same_kind: bool| {
            (0..widget)
                .filter(|&index| {
                    crate::surface::is_display(graph, hierarchy, module, index)
                        && crate::surface::widget_binds(graph, hierarchy, module, index, plain)
                        && (!same_kind || word(index) == word(widget))
                })
                .count()
        };
        if earlier(false) > 0 {
            let word = word(widget);
            return Some(match earlier(true) {
                0 => format!("{module}:{DISPLAY_PREFIX}{word}:{plain}"),
                same => format!("{module}:{DISPLAY_PREFIX}{word}:{plain}:{}", same + 1),
            });
        }
    }
    let prefix = match part {
        Part::Badge(_) => return Some(format!("{module}:{BADGE_PREFIX}{plain}")),
        _ if find(graph, hierarchy, module, plain) == Ok(part) => "",
        Part::Display(..) => DISPLAY_PREFIX,
        Part::Data(..) => DATA_PREFIX,
        Part::Port(port) if port.output => OUTPUT_PREFIX,
        Part::Port(_) => INPUT_PREFIX,
        Part::Control(..) if find(graph, hierarchy, module, &format!("{CASES_PREFIX}{plain}")) == Ok(part) => {
            CASES_PREFIX
        }
        // A control comes first in rule 10. Only a second control bound to
        // the same parameter is not found by its name.
        Part::Control(..) | Part::Second(..) => return None,
    };
    Some(format!("{module}:{prefix}{plain}"))
}

/// Where a part is drawn, in world units: a widget's rectangle, the
/// square a port is hit in, or a badge. An error when it is not drawn.
///
/// A name on an XY pad or a range aims at that value: inside the pad, at the
/// middle of that value's edge, or at the handle (`docs/design/control-channel.md`,
/// rule 10).
pub fn world_bounds(scene: &Scene, values: &PanelValues, part: Part) -> Result<kudelma_ui_core::Rect, String> {
    let not_drawn = || "it is not on the canvas".to_string();
    if let Part::Control(module, widget) | Part::Second(module, widget) = part
        && let Some(aim) = scene.module(module).and_then(|m| {
            let rect = m.widget_bounds(widget)?;
            let control = if matches!(part, Part::Second(..)) {
                ControlPart::Second
            } else {
                ControlPart::Main
            };
            kudelma_canvas::part_bounds(
                &m.panel.widgets.get(widget)?.kind,
                rect,
                values.part_position(module, widget, control),
                control,
                crate::canvas::canvas_style(),
            )
        })
    {
        return Ok(aim);
    }
    match part {
        Part::Control(module, widget)
        | Part::Second(module, widget)
        | Part::Display(module, widget)
        | Part::Data(module, widget) => scene
            .module(module)
            .and_then(|m| m.widget_bounds(widget))
            .ok_or_else(not_drawn),
        Part::Badge(port) => scene
            .badge_bounds(port.module, port.index)
            .ok_or_else(|| "the output shows no badge: it drives no assignment".to_string()),
        Part::Port(port) => {
            let centre = scene.port_position(port).ok_or_else(not_drawn)?;
            let r = PORT_HIT_RADIUS;
            Ok(kudelma_ui_core::Rect::new(
                kudelma_ui_core::Point::new(centre.x - r, centre.y - r),
                kudelma_ui_core::Size::new(2.0 * r, 2.0 * r),
            ))
        }
    }
}

#[cfg(test)]
mod tests;
