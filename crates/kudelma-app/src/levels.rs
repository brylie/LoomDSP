//! Moving between levels: the top patch and the inside of a sub-patch
//! (`docs/design/sub-patches.md`, Make, open, and dissolve; Editor model).

use crate::library_group::SAVE_SELECTION;
use crate::opening::ReadFile;
use crate::whole_audio::Request;
use crate::{App, Message, browser};
use kudelma_canvas::{BrowserPlacement, GRID, PortRef, TILE_WIDTH};
use kudelma_core::{ModuleDescriptor, ModuleId, OutputRef};
use kudelma_host_desktop::opening::Added;
use kudelma_patch::data::name;
use kudelma_patch::{Direction, End, Hierarchy, INPUT_KIND, ItemRef, LoadWarning, ModulePath, OUTPUT_KIND, Tile};
use kudelma_ui_core::{Point, Rect, Size};
use std::collections::BTreeSet;

/// The status bar text when the Transport is added inside a sub-patch
/// (sub-patches.md, rule 8).
pub(crate) const NO_TRANSPORT_INSIDE: &str = "A sub-patch cannot hold the Transport. Add it at the top level.";

/// The status bar text when a second Scale and Tuning module is added
/// (`docs/design/scale-and-tuning.md`, One per patch).
pub(crate) const ONE_SCALE: &str = "A patch has one Scale and Tuning module.";

/// The status bar text when the Scale and Tuning module is added inside a
/// sub-patch, even when the patch has none (sub-patches.md, rule 8).
pub(crate) const NO_SCALE_INSIDE: &str =
    "A sub-patch cannot hold the Scale and Tuning module. Add it at the top level.";

/// The status bar text when a modulation would cross a sub-patch boundary
/// (sub-patches.md, rule 4).
pub(crate) const NO_MODULATION_ACROSS: &str =
    "Modulation cannot cross a sub-patch boundary; expose the parameter instead";

/// The status bar text when a linked sub-patch becomes a copy, after an
/// edit inside it or Unlink (sub-patches.md, Copies and editing).
pub(crate) fn now_a_copy(name: &str) -> String {
    format!("{name} is now a copy. It no longer follows the library.")
}

impl App {
    /// Shows `level` on the canvas. The selection belongs to the level it
    /// was made on, so it clears. The canvas takes the level's camera, or
    /// frames the level on a first visit.
    pub(crate) fn show_level(&mut self, level: &ModulePath) {
        if self.session.level == *level {
            return;
        }
        let refused = self.leaving_edit();
        self.keeping_row_focus(|app| {
            app.session.level = level.clone();
            app.session.level_key += 1;
            app.session.selection.clear();
            app.session.outline.level_changed();
            app.session.pane.level_changed();
            app.refresh();
        });
        if self.pane_open {
            let title = self.pane_title();
            match refused {
                Some(_) => self.say_with(&title, refused),
                None => self.alerts.say(title),
            }
        }
    }
}

impl App {
    /// Opens the sub-patch tile `id`: the canvas shows its inside. A plain
    /// module or a port tile opens nothing.
    pub(crate) fn open_tile(&mut self, id: u32) {
        let id = kudelma_core::ModuleId(id);
        let session = &self.session;
        if !matches!(
            session.hierarchy.tile(session.controller.graph(), id),
            Some(kudelma_patch::Tile::Instance(_))
        ) {
            return;
        }
        let inside = session.hierarchy.path_of(id);
        self.show_level(&inside);
    }
}

impl App {
    /// Shows the level above the one shown. At the top, nothing.
    pub(crate) fn go_up(&mut self) {
        if let Some(parent) = self.session.level.parent() {
            self.show_level(&parent);
        }
    }

    /// Opens the selected sub-patch, when exactly one tile is selected and
    /// it is one (Ctrl+Enter).
    pub(crate) fn open_selected(&mut self) {
        let mut selected = self.session.selection.iter();
        if let (Some(&id), None) = (selected.next(), selected.next()) {
            self.open_tile(id);
        }
    }
}

impl App {
    /// The end a port of a tile stands for in the shown level's ids: a
    /// module's port by name, an instance's by its place in the port list,
    /// a port tile's one port.
    pub(crate) fn level_end(&self, port: PortRef) -> Option<End> {
        let session = &self.session;
        let graph = session.controller.graph();
        let id = ModuleId(port.module);
        let lid = session.hierarchy.path_of(id).last();
        if let Some(node) = graph.node(id) {
            use kudelma_core::ModuleNames;
            let name = if port.output {
                node.output_name(port.index)?
            } else {
                node.input_name(port.index)?
            };
            return Some((lid, name.to_string()));
        }
        match session.hierarchy.tile(graph, id)? {
            Tile::Instance(_) => {
                let (inputs, outputs) = session.hierarchy.instance_ports(id);
                let list = if port.output { outputs } else { inputs };
                Some((lid, list.get(port.index)?.1.clone()))
            }
            Tile::Port(direction, _) => Some((lid, direction.own_port().to_string())),
            Tile::Slot(_) => {
                let state = session.hierarchy.slot(id)?;
                let list = if port.output {
                    state.role.outputs
                } else {
                    state.role.inputs
                };
                Some((lid, list.get(port.index)?.name.to_string()))
            }
            Tile::Module => None,
        }
    }

    /// Runs `change` on a copy of the hierarchy, with the graph to read,
    /// makes the controller's cables and assignment order follow it, and
    /// keeps it only when both worked. Returns whether it did; a refusal is
    /// in the status bar.
    pub(crate) fn change_hierarchy(
        &mut self,
        verb: &str,
        change: impl FnOnce(&mut Hierarchy, &kudelma_core::Graph) -> Result<(), String>,
    ) -> bool {
        self.try_change_hierarchy(verb, change).is_ok()
    }

    /// [`App::change_hierarchy`], which also returns the refusal it put in
    /// the status bar, for a caller that shows it in another place too.
    pub(crate) fn try_change_hierarchy(
        &mut self,
        verb: &str,
        change: impl FnOnce(&mut Hierarchy, &kudelma_core::Graph) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut candidate = self.session.hierarchy.clone();
        let tried = change(&mut candidate, self.session.controller.graph())
            .and_then(|()| candidate.sync(&mut self.session.controller).map_err(|e| e.to_string()));
        let renamed = match tried {
            Ok(renamed) => renamed,
            Err(why) => {
                let refusal = format!("Cannot {verb}: {why}");
                self.alerts.warn(refusal.clone());
                return Err(refusal);
            }
        };
        self.session.hierarchy = candidate;
        self.assignments_renumbered(&renamed);
        Ok(())
    }

    /// After a sync gave assignments new ids: what keeps an id follows,
    /// so the matrix's selection and edit and an arc drag in progress
    /// still mean the same assignment.
    pub(crate) fn assignments_renumbered(
        &mut self,
        renamed: &[(kudelma_core::AssignmentId, kudelma_core::AssignmentId)],
    ) {
        for &(old, new) in renamed {
            if self.session.matrix.selected == Some(old) {
                self.session.matrix.selected = Some(new);
            }
            if let Some(edit) = &mut self.session.matrix.edit
                && edit.id == old
            {
                edit.id = new;
            }
            self.session.gestures.renumber_depth(old, new);
        }
    }

    /// Connects an output to an input where at least one end is a port or
    /// a sub-patch tile: the cable becomes a boundary record, and the
    /// graph follows. The cable into the input goes, whichever side it
    /// was on (ADR-0039, invariant 2). Returns whether it was sent.
    pub(crate) fn connect_through_hierarchy(&mut self, from: PortRef, to: PortRef) -> bool {
        let (Some(from_end), Some(to_end)) = (self.level_end(from), self.level_end(to)) else {
            self.alerts.warn("Cannot connect: the port is gone".to_string());
            return false;
        };
        let level = self.session.level.clone();
        // A direct cable into the same input yields to the record: the
        // sync replaces it, so nothing is removed before the check passes.
        self.change_hierarchy("connect", |h, _| {
            h.connect(&level, from_end, to_end);
            Ok(())
        }) && self.commit()
    }

    /// Removes the cable into an input that a boundary record holds: on a
    /// port or sub-patch tile, or into a module from a port.
    pub(crate) fn disconnect_through_hierarchy(&mut self, to: PortRef) {
        let Some(to_end) = self.level_end(to) else { return };
        let level = self.session.level.clone();
        if self.change_hierarchy("disconnect", |h, _| {
            h.disconnect(&level, &to_end);
            Ok(())
        }) {
            self.commit();
        }
    }

    /// True when a boundary record on the shown level feeds the input
    /// `to`: the canvas draws that cable from a port or sub-patch tile,
    /// whether or not the graph holds a cable for it (a port with nothing
    /// behind it has the record and no cable).
    pub(crate) fn link_into_shown(&self, to: PortRef) -> bool {
        self.level_end(to)
            .is_some_and(|end| self.session.hierarchy.has_link_into(&self.session.level, &end))
    }

    /// Takes tiles out of the patch: modules, with their cables; ports,
    /// with their cables; sub-patches, with everything inside. The cables
    /// are checked and settled first, with the modules still in the graph,
    /// so a refusal changes nothing (ADR-0039, invariant 3). The Transport
    /// stays, as the controller would refuse it. Returns whether the
    /// commit was sent.
    pub(crate) fn delete_tiles(&mut self, ids: &[u32]) -> bool {
        // A layer or select keeps one member, whatever key removes them.
        let tiles: Vec<ModuleId> = ids.iter().map(|id| ModuleId(*id)).collect();
        if let Some(why) = self.session.hierarchy.removal_refusal(&tiles) {
            self.alerts.warn(why);
            return false;
        }
        let playing = self.session.hierarchy.playing_members(self.session.controller.graph());
        let transport = self.session.controller.transport_module();
        let mut candidate = self.session.hierarchy.clone();
        let mut modules: Vec<ModuleId> = Vec::new();
        let mut gone: Vec<ModuleId> = Vec::new();
        for &id in ids {
            if Some(ModuleId(id)) == transport {
                continue;
            }
            let removed = candidate.remove(self.session.controller.graph(), ModuleId(id));
            modules.extend(removed.modules);
            gone.extend(removed.tiles);
        }
        let renamed = match candidate.sync_edit(&mut self.session.controller, &modules, &playing) {
            Ok(renamed) => renamed,
            Err(e) => {
                self.alerts.warn(format!("Cannot delete: {e}"));
                return false;
            }
        };
        self.assignments_renumbered(&renamed);
        for module in &modules {
            let _ = self.session.controller.remove_module(*module);
        }
        for id in &gone {
            self.session.positions.remove(&id.0);
            self.session.sizes.remove(&id.0);
            self.session.selection.remove(&id.0);
            self.session.cameras.remove(&self.session.hierarchy.path_of(*id));
        }
        self.session.hierarchy = candidate;
        self.commit()
    }

    /// The bounding box of tiles on the canvas, in world units.
    fn tiles_bounds(&self, ids: &[ModuleId]) -> Option<Rect> {
        ids.iter()
            .filter_map(|id| self.session.scene.module(id.0).map(|tile| tile.bounds()))
            .reduce(|a, b| a.union(b))
    }

    /// Ctrl+G, Make sub-patch: the selection becomes one sub-patch tile
    /// where it was, as one undo step (sub-patches.md, Collapsing). The
    /// members keep their places inside; the new ports stand left and
    /// right of them.
    pub(crate) fn make_subpatch(&mut self) {
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return;
        }
        let selection: Vec<u32> = self.session.selection.iter().copied().collect();
        let level = self.session.level.clone();
        if let Some(why) = self.session.hierarchy.level_refusal(&level) {
            self.alerts.warn(why);
            return;
        }
        self.finish_all_fades();
        let mut candidate = self.session.hierarchy.clone();
        let made = match candidate.collapse(self.session.controller.graph(), &level, &selection) {
            Ok(made) => made,
            Err(why) => {
                self.alerts.warn(why);
                return;
            }
        };
        let name = candidate.tile_name(made.instance).unwrap_or_default();
        self.session.step_name = Some("make sub-patch".to_string());
        self.edit(|app| {
            let renamed = match candidate.sync(&mut app.session.controller) {
                Ok(renamed) => renamed,
                Err(error) => {
                    app.alerts.warn(format!("Cannot make a sub-patch: {error}"));
                    return;
                }
            };
            let bounds = app
                .tiles_bounds(&made.members)
                .unwrap_or(Rect::new(Point::ORIGIN, Size::ZERO));
            let origin = browser::snap(bounds.position());
            app.session.positions.insert(made.instance.0, (origin.x, origin.y));
            let column = |ids: &[ModuleId], x: f32, positions: &mut std::collections::BTreeMap<u32, (f32, f32)>| {
                for (i, id) in ids.iter().enumerate() {
                    let at = browser::snap(Point::new(x, bounds.y + i as f32 * 6.0 * GRID));
                    positions.insert(id.0, (at.x, at.y));
                }
            };
            column(
                &made.inputs,
                bounds.x - TILE_WIDTH - 4.0 * GRID,
                &mut app.session.positions,
            );
            column(
                &made.outputs,
                bounds.x + bounds.width + 4.0 * GRID,
                &mut app.session.positions,
            );
            // A nested sub-patch among the members keeps its camera under
            // its new path.
            for id in &made.members {
                let new = candidate.path_of(*id);
                let old = level.child(new.last());
                app.rekey_cameras(&old, &new);
            }
            app.session.hierarchy = candidate;
            app.assignments_renumbered(&renamed);
            app.session.selection = BTreeSet::from([made.instance.0]);
            let committed = app.commit();
            app.move_to_free_place(&[made.instance.0], None);
            if committed {
                app.alerts.say(format!(
                    "Made {name} from {} {}",
                    made.members.len(),
                    if made.members.len() == 1 { "module" } else { "modules" }
                ));
            }
        });
    }

    /// Ctrl+Shift+G, Dissolve sub-patch: the selected sub-patch's inside
    /// comes back into the level where its tile was, as one undo step.
    pub(crate) fn dissolve_subpatch(&mut self) {
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return;
        }
        let mut selected = self.session.selection.iter().copied();
        let instance = match (selected.next(), selected.next()) {
            (Some(id), None)
                if matches!(
                    self.session
                        .hierarchy
                        .tile(self.session.controller.graph(), ModuleId(id)),
                    Some(Tile::Instance(_))
                ) =>
            {
                ModuleId(id)
            }
            _ => {
                self.alerts.warn("Select one sub-patch to dissolve".to_string());
                return;
            }
        };
        // A layer or select level holds only its members: a member dissolved
        // would leave plain modules there (sub-patches.md, The editor for
        // modes).
        if let Some(why) = self.session.hierarchy.level_refusal(&self.session.level) {
            self.alerts.warn(why);
            return;
        }
        // Only a single sub-patch dissolves (sub-patches.md, The editor for
        // modes).
        if self
            .session
            .hierarchy
            .modes_of(instance)
            .is_some_and(|m| !m.mode.is_single())
        {
            let name = self.session.hierarchy.tile_name(instance).unwrap_or_default();
            self.alerts.warn(kudelma_patch::modes::dissolve_single_only(&name));
            return;
        }
        let inside = self.session.hierarchy.path_of(instance);
        self.finish_all_fades();
        let mut candidate = self.session.hierarchy.clone();
        let undone = match candidate.dissolve(self.session.controller.graph(), instance) {
            Ok(undone) => undone,
            Err(why) => {
                self.alerts.warn(why);
                return;
            }
        };
        self.session.step_name = Some(format!("dissolve {}", undone.name));
        self.edit(|app| {
            let renamed = match candidate.sync(&mut app.session.controller) {
                Ok(renamed) => renamed,
                Err(error) => {
                    app.alerts.warn(format!("Cannot dissolve: {error}"));
                    return;
                }
            };
            // The members land where the tile was, keeping their layout.
            let at = app.session.positions.get(&instance.0).copied().unwrap_or((0.0, 0.0));
            let top_left = undone
                .members
                .iter()
                .filter_map(|id| app.session.positions.get(&id.0).copied())
                .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))
                .unwrap_or(at);
            let shift = (at.0 - top_left.0, at.1 - top_left.1);
            for id in &undone.members {
                if let Some(p) = app.session.positions.get_mut(&id.0) {
                    p.0 += shift.0;
                    p.1 += shift.1;
                }
                let new = candidate.path_of(*id);
                let old = inside.child(new.last());
                app.rekey_cameras(&old, &new);
            }
            for id in &undone.removed {
                app.session.positions.remove(&id.0);
                app.session.sizes.remove(&id.0);
            }
            app.session.cameras.remove(&inside);
            app.session.hierarchy = candidate;
            app.assignments_renumbered(&renamed);
            let members: Vec<u32> = undone.members.iter().map(|id| id.0).collect();
            app.session.selection = members.iter().copied().collect();
            let committed = app.commit();
            app.move_to_free_place(&members, None);
            if committed {
                app.alerts.say(format!("Dissolved {}", undone.name));
            }
        });
    }

    /// Moves the cameras of the level at `old` and of every level under
    /// it to the same place under `new`.
    fn rekey_cameras(&mut self, old: &ModulePath, new: &ModulePath) {
        if old == new {
            return;
        }
        let moved: Vec<(ModulePath, kudelma_canvas::Camera)> = self
            .session
            .cameras
            .iter()
            .filter(|(path, _)| path.starts_with(old))
            .map(|(path, camera)| (path.clone(), *camera))
            .collect();
        for (path, camera) in moved {
            self.session.cameras.remove(&path);
            self.session.cameras.insert(path.replace_prefix(old, new), camera);
        }
    }

    /// Why the app refuses a module of `descriptor` at the shown level, or
    /// `None` when it can be added: the app's own refusals
    /// ([`App::refuses_kind`]), then the patch's (`Controller::refuses`).
    /// Adding asks this, and so does the module browser, which leaves out
    /// what it refuses, so the two never disagree (module-browser.md, Rows
    /// that cannot be added).
    pub(crate) fn refuses(&self, descriptor: &ModuleDescriptor) -> Option<String> {
        self.refuses_kind(descriptor.id)
            .or_else(|| self.session.controller.refuses(descriptor).map(|why| why.to_string()))
    }

    /// True when a module of `kind` cannot be added at the shown level, with
    /// the reason: the Transport or the Scale and Tuning module inside a
    /// sub-patch (rule 8), or a second Scale and Tuning module
    /// (scale-and-tuning.md, One per patch). The second refusal is here,
    /// not in the controller, because a file with two still loads.
    pub(crate) fn refuses_kind(&self, kind: &str) -> Option<String> {
        if let Some(why) = self.session.hierarchy.level_refusal(&self.session.level) {
            return Some(why);
        }
        let controller = &self.session.controller;
        let root = self.session.level.is_root();
        if controller.registry().is_scale_kind(kind) {
            return if !root {
                Some(NO_SCALE_INSIDE.to_string())
            } else {
                controller.graph().scale_module().map(|_| ONE_SCALE.to_string())
            };
        }
        (!root && controller.registry().is_transport_kind(kind)).then(|| NO_TRANSPORT_INSIDE.to_string())
    }

    /// Inside a sub-patch, a Sub-patch Input or Output from the browser is a
    /// port of the sub-patch. Places it as the browser asked and
    /// selects it, as one undo step. Returns false for any other kind, or
    /// at the top level, where it is an ordinary module.
    pub(crate) fn add_port_tile(&mut self, kind: &str, placement: BrowserPlacement) -> bool {
        let direction = match kind {
            INPUT_KIND => Direction::Input,
            OUTPUT_KIND => Direction::Output,
            _ => return false,
        };
        if self.session.level.is_root() {
            return false;
        }
        let level = self.session.level.clone();
        self.session.step_name = Some(format!(
            "add {}",
            if direction == Direction::Input {
                "Sub-patch Input"
            } else {
                "Sub-patch Output"
            }
        ));
        self.edit(|app| {
            let mut added = None;
            if app.change_hierarchy("add a port", |h, _| {
                added = Some(
                    h.add_port(&level, direction, direction.own_port_fallback())
                        .map_err(|e| e.to_string())?,
                );
                Ok(())
            }) && let Some(id) = added
            {
                app.commit_added_tile(id, placement);
            }
        });
        true
    }

    /// True when an assignment from `source` onto parameter `index` of
    /// `target` is refused, with the reason in the status bar. The endpoints
    /// must be represented together at a patch level (sub-patches.md, Editor model).
    pub(crate) fn refuses_assignment(&mut self, source: OutputRef, target: ModuleId, index: usize) -> bool {
        let allowed = self.allows_assignment(source, target, index);
        if !allowed {
            self.alerts.warn(NO_MODULATION_ACROSS.to_string());
        }
        !allowed
    }

    /// True when an assignment from `source` onto parameter `index` of
    /// `target` would be allowed, by the rule [`refuses_assignment`]
    /// gives, and with nothing said. A screen reader's step through the
    /// matrix's sources and targets skips those it would refuse.
    ///
    /// [`refuses_assignment`]: Self::refuses_assignment
    pub(crate) fn allows_assignment(&self, source: OutputRef, target: ModuleId, index: usize) -> bool {
        let session = &self.session;
        session
            .hierarchy
            .can_save_assignment(session.controller.graph(), source, target, index)
    }

    /// After an assignment is added or retargeted in a nested patch: puts
    /// the live assignments on each parameter in the order the file loads
    /// them (sub-patches.md, Editor model). A flat patch has that order
    /// already. False, with the reason in the status bar, when the
    /// hierarchy could not be written.
    pub(crate) fn sync_hierarchy(&mut self, verb: &str) -> bool {
        if self.session.hierarchy.is_flat() {
            return true;
        }
        self.change_hierarchy(verb, |_, _| Ok(()))
    }

    /// What an Expose on row `index` of tile `tile` names: the enclosing
    /// level, the tile's id in it, the parameter or exposed name, and the
    /// label the step takes. A module's row names its parameter; a
    /// sub-patch tile's row names its surface item.
    pub(crate) fn exposure_target(&self, tile: u32, index: usize) -> Option<(ModulePath, u32, String, String)> {
        let session = &self.session;
        let graph = session.controller.graph();
        let id = ModuleId(tile);
        let level = session.hierarchy.level_of(id);
        let lid = session.hierarchy.path_of(id).last();
        if let Some(node) = graph.node(id) {
            let spec = node.descriptor.params.get(index)?;
            return Some((level, lid, spec.name.to_string(), spec.label.to_string()));
        }
        let exposed = session.hierarchy.exposed_item(id, kudelma_patch::ItemIndex(index))?;
        Some((level, lid, exposed.name.clone(), exposed.name.clone()))
    }

    /// Expose, from the inspector: puts row `index` of tile `tile` on the
    /// enclosing sub-patch's surface, or on the front panel at the top, as
    /// one undo step (sub-patches.md, Exposing).
    pub(crate) fn expose(&mut self, tile: u32, index: usize) {
        if let Some((level, member, param, label)) = self.exposure_target(tile, index) {
            self.expose_items(&level, member, &[(ItemRef::param(&param), label)]);
        }
    }

    /// Expose on a row under **Displays**: puts the display `item` of the
    /// tile `tile` on the enclosing sub-patch's surface, or on the front
    /// panel, as one undo step. A whole control, the other item that is not
    /// a parameter, goes to [`App::expose_control`].
    pub(crate) fn expose_display(&mut self, tile: u32, item: &ItemRef) {
        if item.kind == kudelma_patch::ItemKind::Control {
            return self.expose_control(tile, &item.name);
        }
        if let Some((level, member, item, label)) = self.display_target(tile, item) {
            self.expose_items(&level, member, &[(item, label)]);
        }
    }

    /// What an Expose of the display `item` of tile `tile` names: the
    /// enclosing level, the tile's id in it, the item, and its label.
    pub(crate) fn display_target(&self, tile: u32, item: &ItemRef) -> Option<(ModulePath, u32, ItemRef, String)> {
        let hierarchy = &self.session.hierarchy;
        let id = ModuleId(tile);
        let (level, member) = (hierarchy.level_of(id), hierarchy.path_of(id).last());
        let node = self.session.controller.graph().node(id);
        let label = node.and_then(|node| crate::surface::item_text(node.descriptor, item));
        let mut label = label.map_or(item.name.clone(), |(label, _)| label.to_string());
        // A whole grid is called by its caption, as it is exposed.
        if let Some(node) = node.filter(|_| item.kind == kudelma_patch::ItemKind::Control) {
            label = kudelma_patch::control_caption(node.descriptor, &item.name).to_string();
        }
        Some((level, member, item.clone(), label))
    }

    /// Puts each item of the tile `member` in `level`, with the label that
    /// names it, on the surface of the sub-patch `level` is inside, or on
    /// the front panel, as one undo step.
    pub(crate) fn expose_items(&mut self, level: &ModulePath, member: u32, items: &[(ItemRef, String)]) {
        if items.is_empty() {
            return;
        }
        self.close_slider_gesture();
        let surface = self
            .session
            .hierarchy
            .definition_at(level)
            .map(|d| crate::inspector::surface_name(&d.metadata.name));
        let labels: Vec<&str> = items.iter().map(|(_, label)| label.as_str()).collect();
        self.session.step_name = Some(format!("expose {}", labels.join(" and ")));
        let mut names = Vec::new();
        let mut done = false;
        // What else the edit says, such as a tile that is now a copy, comes
        // after what was exposed, as one message (panels.md, Expose by
        // drag, What is said). A refusal is said by the edit itself.
        let words = self.words_of(|app| {
            app.edit(|app| {
                done = app.change_hierarchy("expose", |h, graph| {
                    for (item, _) in items {
                        names.push(h.expose(graph, level, member, item)?);
                    }
                    Ok(())
                }) && app.commit();
            });
        });
        if done {
            let names = names.join(" and ");
            let are = if items.len() > 1 { "are" } else { "is" };
            // Spoken, as the result of what the player asked for (WCAG
            // 2.2, SC 4.1.3).
            let text = match surface {
                Some(surface) => format!("{names} {are} exposed on {surface}"),
                None => format!("{names} added to the panel"),
            };
            self.say_with(&text, words);
        }
    }

    /// Unexpose, from the inspector: takes the `index`th surface item off the
    /// sub-patch tile `tile` or off the front panel, and off every surface
    /// above that re-exposed it, and with it every assignment onto the parameter from another
    /// level, as one undo step (sub-patches.md, Exposing).
    pub(crate) fn unexpose(&mut self, tile: u32, index: usize) {
        self.unexpose_items(tile, &[index]);
    }

    /// [`App::unexpose`] for several surface items of one tile, as one undo
    /// step.
    pub(crate) fn unexpose_items(&mut self, tile: u32, indices: &[usize]) {
        // A part of a whole control goes with all of its parts.
        let item = |index: usize| {
            self.session
                .hierarchy
                .exposed_item(ModuleId(tile), kudelma_patch::ItemIndex(index))
        };
        if let [index] = indices
            && let Some(grid) = item(*index).and_then(|e| e.grid.clone())
        {
            return self.unexpose_control(tile, &grid.name);
        }
        self.close_slider_gesture();
        let hierarchy = &self.session.hierarchy;
        let Some(inside) = hierarchy.surface_path(ModuleId(tile)).cloned() else {
            return;
        };
        // The names first, since a removed item moves the ones after it.
        let mut names = Vec::new();
        // The flat parameters the surface items stood for, for the
        // assignments.
        let mut targets = Vec::new();
        let graph = self.session.controller.graph();
        for &index in indices {
            let item = kudelma_patch::ItemIndex(index);
            let Some(exposed) = hierarchy.exposed_item(ModuleId(tile), item) else {
                continue;
            };
            names.push(exposed.name.clone());
            let target = crate::surface::item_target(graph, hierarchy, ModuleId(tile), item);
            targets.extend(target.map(|t| (t.module, t.index)));
        }
        if names.is_empty() {
            return;
        }
        let label = names.join(" and ");
        // The surface it leaves, named as the button named it.
        let surface = hierarchy
            .definition_at(&inside)
            .filter(|_| !inside.is_root())
            .map(|d| crate::inspector::surface_name(&d.metadata.name));
        self.session.step_name = Some(format!("unexpose {label}"));
        let mut done = false;
        // What else the edit says comes after what went, as on expose.
        let words = self.words_of(|app| {
            app.edit(|app| {
                if !app.change_hierarchy("unexpose", |h, _| {
                    for name in &names {
                        h.unexpose_name(&inside, name);
                    }
                    Ok(())
                }) {
                    return;
                }
                // The assignments onto the parameter that no surface of their
                // source's level reaches any more go with the exposure; one
                // through a surface below stays (rule 4).
                app.drop_stranded(&targets);
                done = app.commit();
            });
        });
        if done {
            let is = if names.len() > 1 { "are" } else { "is" };
            let text = match &surface {
                Some(surface) => format!("{label} {is} no longer exposed on {surface}"),
                None => format!("{label} removed from the panel"),
            };
            self.say_with(&text, words);
        }
    }

    /// Removes the assignments onto `targets` that no surface of their
    /// source's level reaches any more.
    pub(crate) fn drop_stranded(&mut self, targets: &[(ModuleId, usize)]) {
        for &(module, param) in targets {
            let graph = self.session.controller.graph();
            let hierarchy = &self.session.hierarchy;
            let name = graph
                .node(module)
                .and_then(|n| n.descriptor.params.get(param))
                .map(|spec| spec.name.to_string());
            let own_level = hierarchy.level_of(module);
            let stranded: Vec<kudelma_core::AssignmentId> = graph
                .assignments()
                .filter(|(_, a)| a.target == module && a.param == param)
                .filter(|(_, a)| {
                    let source_level = hierarchy.level_of(a.source.module);
                    source_level != own_level
                        && name
                            .as_ref()
                            .is_none_or(|name| hierarchy.surface_for(&source_level, &(module, name.clone())).is_none())
                })
                .map(|(id, _)| id)
                .collect();
            for id in stranded {
                let _ = self.session.controller.remove_assignment(id);
            }
        }
    }

    /// Renames the sub-patch of tile `tile`, from its inspector, as one undo
    /// step. The tile, the breadcrumb, and the file follow; the definition's
    /// key stays.
    pub(crate) fn rename_subpatch(&mut self, tile: u32, name: &str) {
        self.close_slider_gesture();
        if self.session.hierarchy.tile_name(ModuleId(tile)).as_deref() == Some(name.trim()) {
            return;
        }
        self.session.step_name = Some("rename sub-patch".to_string());
        self.edit(|app| {
            if app.change_hierarchy("rename", |h, _| h.rename(ModuleId(tile), name)) {
                app.commit();
            }
        });
    }

    /// Unlink, from the tile menu: the linked sub-patch tile `tile` becomes
    /// a plain copy, as one undo step (sub-patches.md, Linked library
    /// items).
    pub(crate) fn unlink(&mut self, tile: u32) {
        self.close_slider_gesture();
        let Some(name) = self.session.hierarchy.tile_name(ModuleId(tile)) else {
            return;
        };
        self.session.step_name = Some(format!("unlink {name}"));
        self.edit(|app| {
            if app.change_hierarchy("unlink", |h, _| h.unlink(ModuleId(tile)).map(|_| ())) && app.commit() {
                app.alerts.say(now_a_copy(&name));
            }
        });
    }

    /// Inserts a library item as a new sub-patch tile with the chosen placement, as a copy
    /// or linked, and selects it, as one undo step (sub-patches.md,
    /// Library). The file's own linked sub-patches are refreshed first. A
    /// Transport or Scale and Tuning module in the file is left out, its
    /// cables become ports, and the status bar says so (rule 8).
    pub(crate) fn insert_library_item(
        &mut self,
        item: &browser::LibraryItem,
        linked: bool,
        placement: BrowserPlacement,
    ) {
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return;
        }
        let level = self.session.level.clone();
        self.insert_item(item.clone(), linked, placement, level);
    }

    /// [`App::insert_library_item`] on `level`. One that names audio waits for a look
    /// at it first (module-data.md, The look).
    pub(crate) fn insert_item(
        &mut self,
        item: browser::LibraryItem,
        linked: bool,
        placement: BrowserPlacement,
        level: ModulePath,
    ) {
        let read = match ReadFile::of(&item.path, &self.rig.library()) {
            Ok(read) => read,
            Err(e) => {
                let name = name::shown(&item.name);
                self.alerts.warn(format!("Cannot insert {name}: {e}"));
                return;
            }
        };
        let request = Request::Insert {
            item,
            linked,
            placement,
            level,
        };
        self.add_read(request, read);
    }

    /// Inserts the library item `item` on `level`, as it was read.
    pub(crate) fn insert_added(
        &mut self,
        item: &browser::LibraryItem,
        linked: bool,
        placement: BrowserPlacement,
        level: ModulePath,
        added: Added,
    ) {
        if let Some(why) = self.item_past(added.amounts, &added.patch) {
            let name = name::shown(&item.name);
            self.alerts.warn(format!("Cannot insert {name}: {why}"));
            return;
        }
        self.session.audio.store.looks.add(&added.looks);
        let library = linked.then(|| item.library.clone());
        if level == self.session.level {
            self.insert_read(added.patch, library, &item.name, added.notes, placement);
            return;
        }
        // The player went to another level meanwhile, and stays there.
        let shown = std::mem::replace(&mut self.session.level, level);
        let selection = self.session.selection.clone();
        self.insert_read(added.patch, library, &item.name, added.notes, placement);
        self.session.level = shown;
        self.session.selection = selection;
        self.refresh();
    }

    /// Inserts a library file as it was read: a saved group goes in loose,
    /// and is never linked; any other file as a sub-patch tile
    /// (sub-patches.md, Library and Saved groups).
    fn insert_read(
        &mut self,
        file: kudelma_patch::Patch,
        library: Option<String>,
        shown: &str,
        notes: Vec<LoadWarning>,
        placement: BrowserPlacement,
    ) {
        if file.group {
            self.insert_group(file, shown, &notes, placement);
        } else {
            self.insert_patch(file, library, shown, notes, placement);
        }
    }

    /// Inserts a built-in abstraction as a copy with the chosen placement (sub-patches.md,
    /// Built-in abstractions). It never follows a link into the player's
    /// library folder: a built-in has no linked definition, which a test
    /// checks, and no link refresh runs on it.
    pub(crate) fn insert_builtin(&mut self, builtin: &crate::builtin::Builtin, placement: BrowserPlacement) {
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return;
        }
        self.insert_patch(builtin.patch(), None, builtin.name, Vec::new(), placement);
    }

    /// Why `file` cannot go in as a sub-patch that is linked to `library`, when its data
    /// or its links are the reason.
    pub(crate) fn insert_refusal(&self, file: &kudelma_patch::Patch, library: Option<&str>) -> Option<String> {
        // The open patch may be a library file itself: a link to it, or a
        // file whose links reach it, would make it contain itself
        // (sub-patches.md, Patch file).
        if let Some(own) = self.own_library_path() {
            let mut linked = file.subpatches.values().filter_map(|d| d.library.as_deref());
            if library == Some(own.as_str()) || linked.any(|linked| linked == own) {
                let error = kudelma_patch::PatchError::SubPatchLoop {
                    path: vec![self.session.document.name().to_string(), file.metadata.name.clone()],
                };
                return Some(name::visible(&error.to_string()));
            }
        }
        self.data_refusal(file.data_len()).map(str::to_string)
    }

    /// Inserts `file` as a sub-patch with the chosen placement, linked to `library` when
    /// given, as one undo step; `notes` are what loading it said, and
    /// `shown` is the name a refusal uses.
    fn insert_patch(
        &mut self,
        mut file: kudelma_patch::Patch,
        library: Option<String>,
        shown: &str,
        mut notes: Vec<LoadWarning>,
        placement: BrowserPlacement,
    ) {
        let level = self.session.level.clone();
        let name = file.metadata.name.clone();
        let shown = name::shown(shown);
        if let Some(why) = self.insert_refusal(&file, library.as_deref()) {
            self.alerts.warn(format!("Cannot insert {shown}: {why}"));
            return;
        }
        let issues = file.fit_data(self.session.controller.registry());
        notes.extend(kudelma_patch::LoadWarning::data(issues, false));
        let name = name::shown(&name);
        self.session.step_name = Some(format!("insert {name}"));
        self.edit(|app| {
            let mut candidate = app.session.hierarchy.clone();
            let inserted = match candidate.insert(&mut app.session.controller, &level, &file, library.as_deref()) {
                Ok(inserted) => inserted,
                Err(e) => {
                    // The insert took its modules back; only a commit hands
                    // their slots back.
                    app.commit();
                    app.alerts.warn(format!("Cannot insert {name}: {e}"));
                    return;
                }
            };
            let renamed = match candidate.sync(&mut app.session.controller) {
                Ok(renamed) => renamed,
                Err(e) => {
                    for id in &inserted.modules {
                        let _ = app.session.controller.remove_module(*id);
                    }
                    app.commit();
                    app.alerts.warn(format!("Cannot insert {name}: {e}"));
                    return;
                }
            };
            app.session.hierarchy = candidate;
            app.assignments_renumbered(&renamed);
            for (id, layout) in &inserted.layouts {
                if let Some(position) = layout.position {
                    app.session.positions.insert(id.0, position);
                }
                if let Some(size) = layout.size {
                    app.session.sizes.insert(id.0, size);
                }
            }
            notes.extend(inserted.left_out.iter().map(|dropped| dropped.warning(&inserted.name)));
            notes.extend(inserted.notes);
            if app.commit_added_tile(inserted.instance, placement) {
                let done = format!("Inserted {}", name::shown(&inserted.name));
                if notes.is_empty() {
                    app.alerts.say(done);
                } else {
                    app.alerts
                        .warn(format!("{done}. {}", crate::file_commands::join_notes(&notes)));
                }
            } else {
                app.say_notes(&notes);
            }
        });
        self.session.step_name = None;
    }

    /// The open patch's own path in the library, when its file is inside
    /// the library folder: a library item being edited on its own.
    pub(crate) fn own_library_path(&self) -> Option<String> {
        let file = self.session.document.file()?;
        match self.rig.library() {
            crate::settings::RigLibrary::Folder(folder) => folder.path_of(file),
            crate::settings::RigLibrary::None => None,
        }
    }

    /// What the tile menu offers for a tile: Help for a module; Open,
    /// Dissolve, Save to library, and Unlink (when linked) for a sub-patch;
    /// Make sub-patch for any selection of modules; `Make Filter slot` for
    /// each role a module or sub-patch declares; and, on a slot, Swap to
    /// each part that fills its role and Dissolve slot (sub-patches.md,
    /// Slots). A sub-patch tile whose surface has a control bound to a
    /// slot's role parameter offers that slot's swaps too.
    pub(crate) fn tile_menu_items(&self, module: u32) -> Vec<(String, Message)> {
        let session = &self.session;
        let tile = session.hierarchy.tile(session.controller.graph(), ModuleId(module));
        let own = |label: &str, message: Message| (label.to_string(), message);
        match tile {
            Some(Tile::Instance(_)) => {
                let mut items = vec![own("Open", Message::OpenTile(module))];
                items.push(own("Dissolve sub-patch", Message::DissolveSubPatch(module)));
                items.push(own("Save to library", Message::SaveToLibrary(module)));
                // One sub-patch tile has Save to library; in a selection
                // of several it goes as a group (sub-patches.md, Saved
                // groups).
                if session.selection.contains(&module) && session.selection.len() > 1 {
                    items.push(own(SAVE_SELECTION, Message::SaveSelectionToLibrary(module)));
                }
                if session.hierarchy.library_of(ModuleId(module)).is_some() {
                    items.push(own("Unlink", Message::Unlink(module)));
                }
                items.extend(self.make_slot_items(module));
                items.extend(self.bound_slot_swaps(module));
                items
            }
            Some(Tile::Port(..)) => vec![own("Help", Message::ShowModuleHelp(module))],
            Some(Tile::Slot(_)) => {
                let mut items = vec![
                    own("Help", Message::ShowModuleHelp(module)),
                    own("Make sub-patch", Message::MakeSubPatch(module)),
                    own(SAVE_SELECTION, Message::SaveSelectionToLibrary(module)),
                ];
                items.extend(
                    self.swap_choices(module)
                        .into_iter()
                        .filter(|choice| !choice.current)
                        .map(|choice| {
                            (
                                format!("Swap to {}", choice.label),
                                Message::SwapSlot {
                                    slot: module,
                                    to: choice.to,
                                },
                            )
                        }),
                );
                // An empty slot has no part to remove or put in its place
                // (sub-patches.md, Empty slots).
                if let Some(part) = session.hierarchy.part_of_slot(ModuleId(module)) {
                    items.extend(self.bound_slot_swaps(part.0));
                    items.push(own(
                        "Remove part",
                        Message::SwapSlot {
                            slot: module,
                            to: crate::slots::SwapTarget::Empty,
                        },
                    ));
                    items.push(own("Dissolve slot", Message::DissolveSlot(module)));
                }
                items
            }
            _ => {
                let mut items = vec![
                    own("Help", Message::ShowModuleHelp(module)),
                    own("Make sub-patch", Message::MakeSubPatch(module)),
                ];
                // Not where it could only refuse: the Transport or a port
                // tile, alone or with others like it (sub-patches.md, Saved
                // groups).
                if self.saves_any(&self.save_set(module)) {
                    items.push(own(SAVE_SELECTION, Message::SaveSelectionToLibrary(module)));
                }
                items.extend(self.make_slot_items(module));
                items
            }
        }
    }

    /// The swaps of every slot a surface control of the sub-patch tile
    /// `instance` is bound to, as `Swap Filter to Ladder`: a control's own
    /// menu items are only Expose and Unexpose, so the tile's items carry
    /// them.
    fn bound_slot_swaps(&self, instance: u32) -> Vec<(String, Message)> {
        let session = &self.session;
        if session.hierarchy.definition_of(ModuleId(instance)).is_none() {
            return Vec::new();
        }
        let mut slots: Vec<ModuleId> = Vec::new();
        let inside = session.hierarchy.path_of(ModuleId(instance));
        for (index, exposed) in session.hierarchy.exposed_items(ModuleId(instance)) {
            // A surface item on a slot's role parameter names the slot
            // itself, so its swaps stay while the slot is empty.
            let on_slot = session
                .hierarchy
                .id_at(&inside, exposed.module)
                .filter(|id| session.hierarchy.slot(*id).is_some());
            let slot = on_slot.or_else(|| {
                let target = session.hierarchy.exposed_target(ModuleId(instance), index)?;
                session.hierarchy.slot_of_part(target.module)
            });
            // Its part can itself expose an empty slot. Keep the swaps
            // for the part and also offer the slot the disabled control names.
            let empty = session.hierarchy.exposed_empty_slot(ModuleId(instance), index);
            for slot in [slot, empty].into_iter().flatten() {
                if !slots.contains(&slot) {
                    slots.push(slot);
                }
            }
        }
        let mut items = Vec::new();
        for slot in slots {
            let name = session.hierarchy.tile_name(slot).unwrap_or_default();
            for choice in self.swap_choices(slot.0) {
                if choice.current {
                    continue;
                }
                items.push((
                    format!("Swap {name} to {}", choice.label),
                    Message::SwapSlot {
                        slot: slot.0,
                        to: choice.to,
                    },
                ));
            }
        }
        items
    }
}

pub(crate) mod controls;
#[cfg(test)]
mod tests;
