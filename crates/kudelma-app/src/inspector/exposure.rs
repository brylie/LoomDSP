//! The Expose and Unexpose buttons of one widget on a tile, for its canvas
//! menu (panels.md, Canvas context menu). They are built from the same
//! buttons as the inspector's rows, so both say the same words and are off
//! for the same reason.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use super::{ExposureRow, Message, surface_names};
use crate::App;
use crate::surface::WidgetIndex;
use kudelma_core::{Graph, ModuleId};
use kudelma_patch::{Hierarchy, ItemRef, Tile};

#[cfg(test)]
mod tests;

/// Why the buttons of a whole grid's part are off on its sub-patch tile
/// (sub-patches.md, Exposing a whole crossing grid).
pub(crate) const PART_OF_GRID: &str = "Part of a crossing grid";

/// Why a crossing's own Expose is off while its whole grid is exposed.
pub(crate) const EXPOSED_WITH_GRID: &str = "Exposed with its crossing grid";

/// The label of a sub-patch tile's row for its surface item `exposed`: its
/// name, or for a part of a whole grid the grid's name and `label`, the
/// crossing's own, as "Routing: In 1 to out 2".
pub(super) fn surface_label(exposed: &kudelma_patch::Exposed, label: &str) -> String {
    match &exposed.grid {
        Some(grid) => format!("{}: {label}", grid.name),
        None => exposed.name.clone(),
    }
}

/// Why the Expose or Unexpose button `row` of the item `param` of `tile` is
/// off, when a whole grid has the item: on the tile's own surface, or on
/// the surface that exposes it further out. A grid's parts go with it,
/// never alone (sub-patches.md, Exposing a whole crossing grid).
fn grid_off(hierarchy: &Hierarchy, tile: u32, param: &str, row: &ExposureRow) -> Option<&'static str> {
    let part = |instance: u32, name: &str| {
        let item = hierarchy.exposed_index(ModuleId(instance), name)?;
        hierarchy.exposed_item(ModuleId(instance), item)?.grid.as_ref()
    };
    if part(tile, param).is_some() {
        return Some(PART_OF_GRID);
    }
    let further = row.name.as_deref().and_then(|name| part(row.module, name));
    further.map(|_| EXPOSED_WITH_GRID)
}

/// What the inspector of the sub-patch tile `instance` says of the whole
/// crossing grids on its surface that the tile does not draw, and why: one
/// on a module this build does not know, and one that a designed panel has
/// no room for (panels.md, A crossing grid on a designed panel). Their
/// values are its rows. A grid the tile draws needs no note.
pub(super) fn grid_note(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId) -> Option<String> {
    let map = hierarchy.surface_map(instance);
    let level = hierarchy.surface_path(instance)?;
    let (mut missing, mut no_room): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    for (item, entry) in hierarchy.exposed_items(instance) {
        let Some(grid) = entry.grid.as_ref().filter(|_| map.widget(item).is_none()) else {
            continue;
        };
        let names = match hierarchy.grid_behind(graph, level, entry) {
            Some(_) => &mut no_room,
            None => &mut missing,
        };
        if !names.contains(&grid.name.as_str()) {
            names.push(&grid.name);
        }
    }
    let lines: Vec<String> = [grid_missing_line(&missing), grid_no_room_line(&no_room)]
        .into_iter()
        .flatten()
        .collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// The note's line for grids on a module this build does not know.
fn grid_missing_line(names: &[&str]) -> Option<String> {
    match names {
        [] => None,
        [one] => Some(format!(
            "{one} is a crossing grid on a module this build does not have. The tile does not draw it. Its values still play."
        )),
        [rest @ .., last] => Some(format!(
            "{} and {last} are crossing grids on modules this build does not have. The tile does not draw them. Their values still play.",
            rest.join(", ")
        )),
    }
}

/// The note's line for grids a designed panel has no room for. A panel
/// takes a new widget below the others until it is as tall as a panel can
/// be, so only then is there no room.
fn grid_no_room_line(names: &[&str]) -> Option<String> {
    match names {
        [] => None,
        [one] => Some(format!(
            "{one} is a crossing grid. The panel is as tall as a panel can be and has no room for it. Move or remove widgets to make room, and the panel draws it."
        )),
        [rest @ .., last] => Some(format!(
            "{} and {last} are crossing grids. The panel is as tall as a panel can be and has no room for them. Move or remove widgets to make room, and the panel draws them.",
            rest.join(", ")
        )),
    }
}

impl App {
    /// The Expose or Unexpose button of a row: for `param` of the tile
    /// `tile` (a module's parameter, or a sub-patch tile's surface item
    /// named `param`), where `index` is what the button's message names. At
    /// the top level it acts on the front panel.
    pub(super) fn exposure_row(&self, tile: u32, index: usize, param: &str) -> Option<ExposureRow> {
        let mut row = self.item_exposure(tile, index, &ItemRef::param(param))?;
        row.off = row.off.or_else(|| grid_off(&self.session.hierarchy, tile, param, &row));
        Some(row)
    }
}

/// Expose or Unexpose for one widget, on one surface: one button for each
/// item the widget shows, so two for an XY pad or a range.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WidgetExposure {
    /// The inspector's buttons it acts as, all on one surface.
    pub rows: Vec<ExposureRow>,
    /// True for the tile's own surface (a sub-patch tile's Unexpose), false
    /// for the enclosing sub-patch or the front panel.
    pub own: bool,
    /// The item's name, as its inspector row shows it, where the item acts
    /// on one half of an XY pad or a range only: the other half is in the
    /// other state.
    pub named: Option<String>,
}

impl WidgetExposure {
    /// True when its items are exposed, so it takes them off. Otherwise it
    /// exposes them.
    pub(crate) fn unexposes(&self) -> bool {
        self.rows.iter().all(|row| row.name.is_some())
    }

    /// What the menu item says: "Expose on Voice", "Unexpose on front
    /// panel", with "(this tile)" or "(outer)" where two surfaces have one
    /// name, and "Expose Resonance on Voice" for one half of a widget.
    pub(crate) fn label(&self) -> String {
        let Some(row) = self.rows.first() else {
            return String::new();
        };
        match &self.named {
            Some(name) => {
                let verb = if self.unexposes() { "Unexpose" } else { "Expose" };
                format!("{verb} {name} on {}", row.surface)
            }
            // The inspector's own words, so the two cannot drift apart.
            None => row.button_label(),
        }
    }

    /// Why it cannot act, as the inspector's button says, or `None`.
    pub(crate) fn off(&self) -> Option<&'static str> {
        self.rows.iter().find_map(|row| row.off)
    }
}

impl ExposureRow {
    /// What the button sends: Unexpose where the item is exposed, else
    /// Expose for a parameter or a display.
    pub(crate) fn message(&self) -> Message {
        let (module, index) = (self.module, self.index);
        match (&self.name, &self.display) {
            (Some(_), _) => Message::Unexpose { module, index },
            (None, Some(item)) => Message::ExposeDisplay {
                module,
                item: item.clone(),
            },
            (None, None) => Message::Expose { module, index },
        }
    }
}

impl App {
    /// The Expose and Unexpose items of widget `widget` on tile `tile`: the
    /// enclosing surface's first, then the tile's own surface's. Empty for a
    /// widget that cannot be exposed, such as a curve or a step grid.
    pub(crate) fn widget_exposures(&self, tile: u32, widget: usize) -> Vec<WidgetExposure> {
        let session = &self.session;
        let (graph, hierarchy) = (session.controller.graph(), &session.hierarchy);
        let id = ModuleId(tile);
        match hierarchy.tile(graph, id) {
            Some(Tile::Instance(_)) => self.surface_exposures(tile, widget, false),
            // A slot's tile shows its part's widgets.
            Some(Tile::Slot(_)) => match hierarchy.part_of_slot(id) {
                Some(part) if graph.node(part).is_some() => self.module_exposures(part.0, widget, true),
                Some(part) => self.surface_exposures(part.0, widget, true),
                None => Vec::new(),
            },
            Some(Tile::Port(..)) | None => Vec::new(),
            Some(Tile::Module) => self.module_exposures(tile, widget, false),
        }
    }

    /// [`App::widget_exposures`] for a module's own widget: its parameter,
    /// both parameters of an XY pad or a range, or its display.
    fn module_exposures(&self, tile: u32, widget: usize, in_slot: bool) -> Vec<WidgetExposure> {
        let Some(node) = self.session.controller.graph().node(ModuleId(tile)) else {
            return Vec::new();
        };
        let d = node.descriptor;
        let Some(w) = d.panel.widgets.get(widget) else {
            return Vec::new();
        };
        // A crossing grid is exposed whole or not at all, never as its
        // first level (sub-patches.md, Exposing a whole crossing grid).
        if let Some(spec) = w.crossing_spec() {
            let caption = kudelma_patch::control_caption(d, spec.key);
            return self.grid_exposure(tile, spec.key, caption, in_slot);
        }
        let rows = if let Some(main) = d.control_param(w, &node.params) {
            let second = w.second().and_then(|name| d.param_index(name));
            // A transient parameter has no row, so it cannot be exposed
            // (transient-params.md).
            let halves = [Some(main), second]
                .into_iter()
                .flatten()
                .filter(|&index| !d.params[index].is_transient())
                .map(|index| {
                    let row = self.exposure_row(tile, index, d.params[index].name)?;
                    Some((d.params[index].label, row))
                })
                .collect::<Option<Vec<_>>>();
            // With one half exposed and the other not, each half has an
            // item of its own, which names it as its inspector row does:
            // Expose first, then Unexpose.
            if let Some(halves) = &halves
                && halves.iter().any(|(_, row)| row.name.is_some())
                && halves.iter().any(|(_, row)| row.name.is_none())
            {
                let (to_expose, exposed): (Vec<_>, Vec<_>) = halves.iter().partition(|(_, row)| row.name.is_none());
                let half = |(label, row): &(&str, ExposureRow)| WidgetExposure {
                    rows: vec![row.clone()],
                    own: false,
                    named: Some(label.to_string()),
                };
                return to_expose.into_iter().chain(exposed).map(half).collect();
            }
            halves.map(|halves| halves.into_iter().map(|(_, row)| row).collect())
        } else if let Some(item) = kudelma_patch::shown_item(d, w) {
            self.item_exposure(tile, 0, &item).map(|mut row| {
                // As the inspector's Displays row of a slot says.
                if in_slot {
                    row.off = Some(kudelma_patch::hierarchy::DISPLAY_IN_SLOT);
                }
                vec![row]
            })
        } else {
            None
        };
        rows.filter(|rows| !rows.is_empty())
            .map(|rows| {
                vec![WidgetExposure {
                    rows,
                    own: false,
                    named: None,
                }]
            })
            .unwrap_or_default()
    }

    /// The Expose or Unexpose of the whole grid `key`, captioned `caption`,
    /// of the module tile `tile`, named for the grid: "Expose Crossings on
    /// Voice". Its Unexpose names the grid's first part, which takes the
    /// whole grid off. Off inside a slot. A tile with no surface around it
    /// has none.
    pub(super) fn grid_exposure(&self, tile: u32, key: &str, caption: &str, in_slot: bool) -> Vec<WidgetExposure> {
        let hierarchy = &self.session.hierarchy;
        let Some(mut row) = self.item_exposure(tile, 0, &ItemRef::control(key)) else {
            return Vec::new();
        };
        if let Some(name) = &row.name {
            let part = |(_, e): &(kudelma_patch::ItemIndex, &kudelma_patch::Exposed)| {
                e.grid.as_ref().is_some_and(|g| g.name == *name)
            };
            let mut items = hierarchy.exposed_items(ModuleId(row.module));
            row.index = items.find(part).map_or(row.index, |(at, _)| at.0);
        }
        if in_slot {
            row.off = Some(kudelma_patch::CONTROL_IN_SLOT);
        }
        let named = row.name.clone().unwrap_or_else(|| caption.to_string());
        vec![WidgetExposure {
            rows: vec![row],
            own: false,
            named: Some(named),
        }]
    }

    /// [`App::widget_exposures`] for the whole grid `name` on the surface of
    /// the sub-patch tile `tile`, whose part `part` the widget shows: its
    /// Expose on the enclosing surface, then its Unexpose from the tile's
    /// own, each for the whole grid. No grid is reached through a slot.
    fn surface_grid_exposures(&self, tile: u32, part: usize, name: &str) -> Vec<WidgetExposure> {
        let hierarchy = &self.session.hierarchy;
        let mut outer = self.grid_exposure(tile, name, name, false);
        let row = outer.first_mut().and_then(|exposure| exposure.rows.first_mut());
        let surface = surface_names(hierarchy, ModuleId(tile), row);
        let own = ExposureRow {
            module: tile,
            index: part,
            name: Some(name.to_string()),
            surface,
            display: Some(ItemRef::control(name)),
            off: None,
        };
        outer.push(WidgetExposure {
            rows: vec![own],
            own: true,
            named: Some(name.to_string()),
        });
        outer
    }

    /// [`App::widget_exposures`] for a widget on a sub-patch tile's surface:
    /// the item it shows, on the enclosing surface, and Unexpose from the
    /// tile's own. A part in a slot has no Unexpose of its own, as its
    /// inspector rows have none.
    fn surface_exposures(&self, tile: u32, widget: usize, in_slot: bool) -> Vec<WidgetExposure> {
        let hierarchy = &self.session.hierarchy;
        let instance = ModuleId(tile);
        let Some(item) = crate::surface::item_of(hierarchy, instance, WidgetIndex(widget)) else {
            return Vec::new();
        };
        let Some(exposed) = hierarchy.exposed_item(instance, item) else {
            return Vec::new();
        };
        if let Some(grid) = &exposed.grid {
            return self.surface_grid_exposures(tile, item.0, &grid.name);
        }
        let param = exposed.item.as_param().is_some();
        let mut outer = if param {
            self.exposure_row(tile, item.0, &exposed.name)
        } else {
            self.item_exposure(tile, item.0, &exposed.outward())
        };
        if in_slot {
            if let Some(row) = outer.as_mut().filter(|_| !param) {
                row.off = Some(kudelma_patch::hierarchy::DISPLAY_IN_SLOT);
            }
            return outer
                .map(|row| WidgetExposure {
                    rows: vec![row],
                    own: false,
                    named: None,
                })
                .into_iter()
                .collect();
        }
        // A select's Member control cannot be unexposed.
        let member = Hierarchy::is_member_entry(exposed);
        let surface = surface_names(hierarchy, instance, outer.as_mut().filter(|_| !member));
        let own = (!member).then(|| ExposureRow {
            module: tile,
            index: item.0,
            name: Some(exposed.name.clone()),
            surface,
            display: (!param).then(|| exposed.outward()),
            off: None,
        });
        let outer = outer.map(|row| WidgetExposure {
            rows: vec![row],
            own: false,
            named: None,
        });
        let own = own.map(|row| WidgetExposure {
            rows: vec![row],
            own: true,
            named: None,
        });
        outer.into_iter().chain(own).collect()
    }

    /// Acts on widget `widget` of tile `tile` from its menu, as one undo
    /// step: puts its items on the surface when `expose`, else takes them
    /// off (`own` picks the tile's own surface or the enclosing one).
    pub(crate) fn widget_exposure(&mut self, tile: u32, widget: usize, own: bool, expose: bool) {
        // Picking an item closes its menu, as every tile item does.
        self.overlays.close_tile_menu();
        let Some(exposure) = self
            .widget_exposures(tile, widget)
            .into_iter()
            .find(|exposure| exposure.own == own && exposure.unexposes() != expose && exposure.off().is_none())
        else {
            return;
        };
        if exposure.unexposes() {
            let module = exposure.rows.first().map_or(tile, |row| row.module);
            let indices: Vec<usize> = exposure.rows.iter().map(|row| row.index).collect();
            // A control of the tile with the focus, found again by its name
            // after the unexpose, since the widgets after the one that goes
            // move up. The one that goes has none.
            let focused = (self.a11y.focus_in(crate::canvas::View::Canvas))
                .filter(|&(module, _)| own && module == tile)
                .map(|(_, at)| at);
            let graph = self.session.controller.graph();
            let name = focused
                .filter(|&at| at != widget)
                .and_then(|at| crate::surface::widget_name(graph, &self.session.hierarchy, tile, at));
            self.unexpose_items(module, &indices);
            // Unexpose on the tile's own surface takes the control off the
            // tile. If it had the focus, the focus goes to the tile, which
            // stays selected (panels.md, Canvas context menu). Another
            // control of the tile keeps it.
            if let Some(at) = focused {
                let graph = self.session.controller.graph();
                let now =
                    name.and_then(|name| crate::surface::find_control(graph, &self.session.hierarchy, tile, &name));
                if now != Some(at) {
                    self.a11y.request_control(now.map(|now| (tile, now)));
                }
            }
            return;
        }
        let mut level = None;
        let mut items: Vec<(ItemRef, String)> = Vec::new();
        for row in exposure.rows.iter().filter(|row| row.name.is_none()) {
            let target = match &row.display {
                Some(item) => self.display_target(row.module, item),
                None => self
                    .exposure_target(row.module, row.index)
                    .map(|(level, member, param, label)| (level, member, ItemRef::param(&param), label)),
            };
            if let Some((at, member, item, label)) = target {
                level = Some((at, member));
                items.push((item, label));
            }
        }
        if let Some((level, member)) = level {
            self.expose_items(&level, member, &items);
        }
    }
}
