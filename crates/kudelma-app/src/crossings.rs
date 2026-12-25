//! The crossing grid in the app (panel-widgets.md, Crossing grid): its
//! view from the descriptor, and each crossing's level and mute as the
//! cells draw them.

use kudelma_canvas::{CrossingCell, CrossingsValue, CrossingsView};
use kudelma_core::{CrossingSpec, ModuleDescriptor, ModuleId, Node, WidgetKind};

/// The view of a crossing grid: its size, its headings from the ports'
/// labels, and each crossing's name from its level's label.
pub fn view(d: &ModuleDescriptor, spec: &CrossingSpec) -> CrossingsView {
    let label = |ports: &[kudelma_core::PortSpec], name: &str| {
        ports
            .iter()
            .find(|port| port.name == name)
            .map_or_else(|| name.to_string(), |port| port.label.to_string())
    };
    CrossingsView {
        size: spec.size(),
        rows: spec.rows.iter().map(|name| label(d.inputs, name)).collect(),
        columns: spec.columns.iter().map(|name| label(d.outputs, name)).collect(),
        names: spec
            .cells
            .iter()
            .map(|cell| bound(d, cell.level).map_or_else(|| cell.level.to_string(), |p| d.params[p].label.to_string()))
            .collect(),
        on_surface: false,
    }
}

/// The value a crossing grid of the module `id` shows: its cells from
/// [`value`], each level's modulation from `reaches`, and the live level of
/// one an assignment moves from `source`. A grid on a surface shows the
/// value of the module inside, so both sides draw the same.
pub(crate) fn grid_value(
    controller: &kudelma_core::Controller,
    reaches: &std::collections::BTreeMap<(kudelma_core::ModuleId, usize), Vec<crate::modulation::Reach>>,
    source: &mut crate::scene::LiveSource<'_>,
    (id, node): (kudelma_core::ModuleId, &Node),
    spec: &CrossingSpec,
) -> kudelma_canvas::WidgetValue {
    let d = node.descriptor;
    kudelma_canvas::WidgetValue {
        crossings: Some(value(d, node, spec, &mut |p, gain| {
            let all = reaches.get(&(id, p)).map_or(&[][..], Vec::as_slice);
            let modulated = all.iter().any(|r| r.enabled);
            let reach = match crate::modulation::mark(WidgetKind::Knob, &d.params[p], gain, all) {
                kudelma_canvas::ModulationMark::Range { low, high } => Some((low, high)),
                _ => None,
            };
            let live = modulated.then(|| source.position(controller, id, p)).flatten();
            let assignments_off = !all.is_empty() && !modulated;
            Modulation {
                modulated,
                assignments_off,
                reach,
                live,
            }
        })),
        ..kudelma_canvas::WidgetValue::default()
    }
}

/// Each crossing's state, row by row, from the module's parameters: its
/// set values, never a modulated one, so the numbers never flicker.
/// `modulation` gives, for a level parameter at its set value, whether an
/// assignment that is on moves it, the range the assignments reach, and
/// its live place.
pub fn value(
    d: &ModuleDescriptor,
    node: &Node,
    spec: &CrossingSpec,
    modulation: &mut dyn FnMut(usize, f32) -> Modulation,
) -> CrossingsValue {
    let cells = spec
        .cells
        .iter()
        .map(|cell| {
            let level = bound(d, cell.level);
            let mute = bound(d, cell.mute);
            let (Some(level), Some(mute)) = (level, mute) else {
                return CrossingCell::default();
            };
            let spec = &d.params[level];
            let gain = node.params[level];
            let Modulation {
                modulated,
                assignments_off,
                reach,
                live,
            } = modulation(level, gain);
            CrossingCell {
                position: crate::scene::control_position(WidgetKind::Knob, spec, gain),
                number: whole_decibels(gain),
                text: crate::param::format(spec, gain),
                value: gain,
                muted: node.params[mute] >= 0.5,
                silent: gain <= 0.0,
                modulated,
                assignments_off,
                reach,
                live,
                pass: None,
            }
        })
        .collect();
    CrossingsValue {
        cells,
        ..CrossingsValue::default()
    }
}

/// The bar of what passes each crossing of a grid now, row by row: the
/// louder side of `level`, the RMS of the probe on the cable into its row's
/// input on the meter's scale, times the crossing's gain at its set value,
/// as a place on the level's mapping. `None` for an unpatched input
/// (`level` gives `None`), a muted crossing, or silence
/// (panel-widgets.md, Crossing grid).
pub fn passes(
    d: &ModuleDescriptor,
    node: &Node,
    spec: &CrossingSpec,
    level: &dyn Fn(usize) -> Option<f32>,
) -> Vec<Option<f32>> {
    let across = spec.columns.len().max(1);
    spec.cells
        .iter()
        .enumerate()
        .map(|(index, cell)| {
            let port = d.inputs.iter().position(|p| p.name == spec.rows[index / across])?;
            let (gain, mute) = (bound(d, cell.level)?, bound(d, cell.mute)?);
            if node.params[mute] >= 0.5 {
                return None;
            }
            let (place, _, db) = crate::scene::slot_place(level(port)?, node.params[gain], &d.params[gain]);
            db.is_finite().then_some(place)
        })
        .collect()
}

/// The most open crossings the spoken line names one by one; past it, it
/// counts them.
const NAMED: usize = 6;

/// A crossing grid's spoken line: `name`, "Turned 1." while turned, then
/// the crossings that pass, by input and then by the output each feeds
/// now: "Matrix. Turned 1. In 1 to out 2, in 2 to out 3." Past six it
/// counts them, "9 open crossings.", and with none it says "Nothing
/// passes." Open means not muted and set above 0. It reads the settings
/// and the rotation a fade reaches, never the sound (panel-widgets.md,
/// Crossing grid, Screen reader). The Matrix's own tile names it by the
/// module's name, a surface by the grid's name there, so both lines come
/// from this one function and cannot drift apart.
pub fn spoken_line(name: &str, d: &ModuleDescriptor, node: &Node, spec: &CrossingSpec, rotation: usize) -> String {
    fn label(ports: &[kudelma_core::PortSpec], name: &'static str) -> &'static str {
        ports
            .iter()
            .find(|port| port.name == name)
            .map_or(name, |port| port.label)
    }
    let across = spec.columns.len().max(1);
    let mut open = Vec::new();
    for (index, cell) in spec.cells.iter().enumerate() {
        let (Some(level), Some(mute)) = (bound(d, cell.level), bound(d, cell.mute)) else {
            continue;
        };
        if node.params[mute] >= 0.5 || node.params[level] <= 0.0 {
            continue;
        }
        let (row, column) = (index / across, (index % across + rotation) % across);
        open.push((row, column));
    }
    open.sort_unstable();
    let mut line = format!("{name}.");
    if !rotation.is_multiple_of(across) {
        line.push_str(&format!(" Turned {}.", rotation % across));
    }
    let lower = |word: &str| {
        let mut letters = word.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_lowercase().chain(letters).collect::<String>()
        })
    };
    let words = match open.len() {
        0 => "Nothing passes.".to_string(),
        n if n > NAMED => format!("{n} open crossings."),
        _ => {
            let named: Vec<String> = open
                .iter()
                .enumerate()
                .map(|(n, &(row, column))| {
                    let input = label(d.inputs, spec.rows[row]);
                    let output = lower(label(d.outputs, spec.columns[column]));
                    let input = if n == 0 { input.to_string() } else { lower(input) };
                    format!("{input} to {output}")
                })
                .collect();
            format!("{}.", named.join(", "))
        }
    };
    format!("{line} {words}")
}

/// What a crossing's level shows of its modulation.
#[derive(Debug, Clone, Copy, Default)]
pub struct Modulation {
    /// True while an assignment that is on moves the level.
    pub modulated: bool,
    /// True while it has assignments and every one is off.
    pub assignments_off: bool,
    /// The lowest and highest places the assignments reach, low first.
    pub reach: Option<(f32, f32)>,
    /// The live level's place on its mapping.
    pub live: Option<f32>,
}

/// A gain as whole dB with its sign and no unit: "+6", "0", "−13", with
/// the true minus sign. Halves round away from 0, so −12.5 dB is "−13".
pub fn whole_decibels(gain: f32) -> String {
    let db = (20.0 * gain.log10()).round();
    if db > 0.0 {
        format!("+{db}")
    } else if db < 0.0 {
        format!("\u{2212}{}", -db)
    } else {
        "0".to_string()
    }
}

/// An item of a crossing cell's menu that the app carries out itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuPick {
    /// Mute the crossing, or unmute it when it is muted.
    Mute,
    /// Put its level and its mute back to their defaults.
    Reset,
}

/// The label of a crossing cell's menu item that opens the typed field on
/// its level.
pub(crate) const SET_LEVEL: &str = "Set level…";

impl crate::App {
    /// The outputs whose probes feed the crossing grids' bars on screen:
    /// the cables into each grid's rows.
    pub(crate) fn crossing_sources(&self) -> Vec<kudelma_core::OutputRef> {
        let graph = self.session.controller.graph();
        let mut sources = Vec::new();
        for (module, spec) in self
            .grids_on_screen()
            .into_iter()
            .map(|(_, _, module, spec)| (module, spec))
        {
            let Some(node) = graph.node(module) else {
                continue;
            };
            for row in spec.rows {
                let Some(port) = node.descriptor.inputs.iter().position(|p| p.name == *row) else {
                    continue;
                };
                sources.extend(graph.source_of(kudelma_core::InputRef { module, port }));
            }
        }
        sources
    }

    /// Every crossing grid on screen: its tile, its widget there, the
    /// module whose grid it is, and the grid. A grid on a surface is the
    /// grid of the module inside (panel-widgets.md, Crossing grid, Exposed
    /// on a surface).
    fn grids_on_screen(&self) -> Vec<(u32, usize, kudelma_core::ModuleId, &'static CrossingSpec)> {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let mut out = Vec::new();
        for tile in self.visible_owners() {
            let id = kudelma_core::ModuleId(tile);
            match graph.node(id) {
                Some(node) => {
                    for (index, widget) in node.descriptor.panel.widgets.iter().enumerate() {
                        if let WidgetKind::Crossings { spec } = widget.kind {
                            out.push((tile, index, id, spec));
                        }
                    }
                }
                None => {
                    for (item, _) in hierarchy.exposed_items(id) {
                        let Some((module, spec)) = hierarchy.grid_at(graph, id, item) else {
                            continue;
                        };
                        if let Some(widget) = hierarchy.surface_map(id).widget(item) {
                            out.push((tile, widget, module, spec));
                        }
                    }
                }
            }
        }
        out
    }

    /// Puts the bar of what passes each crossing now in the grids on
    /// screen, from the probes on the cables into their rows, and a
    /// turning grid's turn, from its reads.
    pub(crate) fn fill_crossing_meters(&mut self) {
        let graph = self.session.controller.graph();
        let mut updates = Vec::new();
        // A surface's lines, one for each grid on it, in reading order.
        let mut surfaces: std::collections::BTreeMap<u32, std::collections::BTreeMap<usize, String>> =
            std::collections::BTreeMap::new();
        for (tile, index, module, spec) in self.grids_on_screen() {
            let Some(node) = graph.node(module) else {
                continue;
            };
            let d = node.descriptor;
            // A surface reads the turn under its own widget.
            let own = module.0 == tile;
            let level = |port: usize| {
                let output = graph.source_of(kudelma_core::InputRef { module, port })?;
                let probe = self.session.engine.live.probe(output)?;
                let level = self.session.meter_levels.get(&probe).copied().unwrap_or_default();
                // A stereo source shows its louder side.
                Some(level.right.map_or(level.rms, |(rms, _)| level.rms.max(rms)))
            };
            let read = |read: usize| self.session.lights.get(&(tile, index, read)).copied();
            let turn = spec.turns.map_or_else(kudelma_canvas::CrossingTurn::default, |_| {
                let rotation = read(0).unwrap_or(0.0).round().max(0.0) as usize;
                kudelma_canvas::CrossingTurn {
                    rotation,
                    fading: read(1).map_or(rotation, |fading| fading.round().max(0.0) as usize),
                    mix: read(2).unwrap_or(1.0),
                }
            });
            if own {
                self.session
                    .values
                    .set_spoken(tile, spoken_line(d.name, d, node, spec, turn.rotation));
            } else {
                // Named as the player named it on the surface.
                let name = crate::surface::widget_name(graph, &self.session.hierarchy, tile, index);
                let line = spoken_line(name.as_deref().unwrap_or(d.name), d, node, spec, turn.rotation);
                surfaces.entry(tile).or_default().insert(index, line);
            }
            updates.push((tile, index, passes(d, node, spec, &level), turn));
        }
        // A surface's description ends with each grid's line (panel-
        // widgets.md, Crossing grid, Exposed on a surface). A surface with
        // no grid left has none.
        for tile in self.visible_owners() {
            if self.session.controller.graph().node(ModuleId(tile)).is_some() {
                continue;
            }
            let lines = surfaces.remove(&tile).unwrap_or_default();
            let line = lines.into_values().collect::<Vec<_>>().join(" ");
            self.session.values.set_spoken(tile, line);
        }
        for (tile, widget, passes, turn) in updates {
            let Some(value) = self.session.values.get(tile, widget) else {
                continue;
            };
            let Some(crossings) = &value.crossings else {
                continue;
            };
            if crossings.turn == turn && crossings.cells.iter().map(|cell| cell.pass).eq(passes.iter().copied()) {
                continue;
            }
            let mut next = value.clone();
            if let Some(crossings) = &mut next.crossings {
                crossings.turn = turn;
                for (cell, pass) in crossings.cells.iter_mut().zip(passes) {
                    cell.pass = pass;
                }
            }
            self.session.values.set_live(tile, widget, next);
        }
    }

    /// The crossing grid `widget` of `module` draws, or `None` when it is
    /// no crossing grid.
    pub(crate) fn crossing_view(&self, module: u32, widget: usize) -> Option<&CrossingsView> {
        match &self.session.scene.module(module)?.panel.widgets.get(widget)?.kind {
            kudelma_canvas::WidgetViewKind::Crossings(view) => Some(view),
            _ => None,
        }
    }

    /// A crossing cell's own menu items, first on its menu: Set level…,
    /// Mute or Unmute, and Reset to default (panel-widgets.md, Crossing
    /// grid, Context menu). `None` when `widget` is no crossing grid.
    pub(crate) fn crossing_menu_items(
        &self,
        module: u32,
        widget: usize,
        (row, column): (usize, usize),
    ) -> Option<Vec<crate::menus::MenuItem>> {
        let view = self.crossing_view(module, widget)?;
        let cell = view.cell(row, column);
        let mute = self.control_target(
            module,
            crate::surface::WidgetIndex(widget),
            kudelma_canvas::ControlPart::Mute(u16::try_from(cell).ok()?),
        )?;
        let muted = self.session.controller.graph().node(mute.module)?.params[mute.index] >= 0.5;
        let id = crate::menus::tile_id(module);
        let item = |key: &str, label: &str, message| crate::menus::MenuItem {
            id: id.clone().with(key.to_string()),
            label: label.to_string(),
            description: None,
            key: None,
            checked: None,
            parted: false,
            message: Some(message),
        };
        let pick = |item| crate::Message::CrossingMenu {
            tile: module,
            widget,
            cell,
            item,
        };
        Some(vec![
            item(
                "set_cell",
                SET_LEVEL,
                crate::Message::GridSetValue {
                    tile: module,
                    widget,
                    lane: row,
                    step: column,
                },
            ),
            item("mute_cell", if muted { "Unmute" } else { "Mute" }, pick(MenuPick::Mute)),
            item("reset_cell", crate::menus::RESET_CELL, pick(MenuPick::Reset)),
        ])
    }

    /// Carries out a crossing cell's menu item, as one undo step of its
    /// own, and closes the menu.
    pub(crate) fn crossing_menu(&mut self, tile: u32, widget: usize, cell: usize, item: MenuPick) {
        self.overlays.close_tile_menu();
        self.close_slider_gesture();
        let Ok(cell) = u16::try_from(cell) else {
            return;
        };
        let part = kudelma_canvas::ControlPart::Mute(cell);
        self.edit(|app| match item {
            MenuPick::Mute => {
                let Some(target) = app.control_target(tile, crate::surface::WidgetIndex(widget), part) else {
                    return;
                };
                let Some(node) = app.session.controller.graph().node(target.module) else {
                    return;
                };
                let muted = node.params[target.index] >= 0.5;
                app.set_param(target.module.0, target.index, if muted { 0.0 } else { 1.0 });
            }
            MenuPick::Reset => app.reset_control(tile, widget, part),
        });
    }
}

#[cfg(test)]
mod input_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod turn_tests;

/// The cell of crossing grid `widget` whose level or mute is parameter
/// `name`. `None` when the widget is no crossing grid.
pub fn cell_of(d: &ModuleDescriptor, widget: usize, name: &str) -> Option<usize> {
    let WidgetKind::Crossings { spec } = d.panel.widgets.get(widget)?.kind else {
        return None;
    };
    spec.cells
        .iter()
        .position(|cell| cell.level == name || cell.mute == name)
}

/// The index of the parameter a crossing binds by name, as a panel widget
/// binds its parameter (scene.rs, `widget_kind`).
fn bound(d: &ModuleDescriptor, name: &str) -> Option<usize> {
    d.params.iter().position(|p| p.name == name)
}
