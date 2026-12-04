//! The Expose and Unexpose buttons of one widget on a tile, for its canvas
//! menu (panels.md, Canvas context menu). They are built from the same
//! buttons as the inspector's rows, so both say the same words and are off
//! for the same reason.

use super::{ExposureRow, Message, surface_names};
use crate::App;
use crate::surface::WidgetIndex;
use loom_core::ModuleId;
use loom_patch::{Hierarchy, ItemRef, Tile};

#[cfg(test)]
mod tests;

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
        } else if let Some(item) = loom_patch::shown_item(d, w) {
            self.item_exposure(tile, 0, &item).map(|mut row| {
                // As the inspector's Displays row of a slot says.
                if in_slot {
                    row.off = Some(loom_patch::hierarchy::DISPLAY_IN_SLOT);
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
        let param = exposed.item.as_param().is_some();
        let mut outer = if param {
            self.exposure_row(tile, item.0, &exposed.name)
        } else {
            self.item_exposure(tile, item.0, &exposed.outward())
        };
        if in_slot {
            if let Some(row) = outer.as_mut().filter(|_| !param) {
                row.off = Some(loom_patch::hierarchy::DISPLAY_IN_SLOT);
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
