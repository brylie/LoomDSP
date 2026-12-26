//! Sub-patch modes in the app (`docs/design/sub-patches.md`, The editor for
//! modes; ADR-0040): the Mode, members, Copies, spread, and stereo spread
//! gestures from the sub-patch inspector, each one undo step, and the fan
//! out that makes a parameter write or an assignment edit on copy 0 of a
//! stack reach every copy at once.
//!
//! The overlay does the work (`kudelma_patch::Hierarchy`'s mode edits); this
//! file turns a gesture into a candidate change, a sync, and a commit, and
//! keeps the stack's copies in step between syncs.

use crate::App;
use kudelma_core::{AssignmentId, ModuleId};
use kudelma_patch::Mode;
use kudelma_patch::flatten::{SEED_PARAM, seeded};

/// How far apart members sit in their row, in canvas units.
const MEMBER_SPACING: f32 = 240.0;

/// A gesture on a sub-patch tile's mode rows.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Change the tile's mode.
    SetMode {
        /// The sub-patch tile.
        tile: u32,
        /// The new mode.
        mode: Mode,
    },
    /// Add a copy of the last member, named as a duplicate is.
    AddMember(u32),
    /// Remove this member tile from its layer or select.
    RemoveMember(u32),
    /// Move this member tile one place earlier (`up`) or later.
    MoveMember {
        /// The member tile.
        member: u32,
        /// True for earlier.
        up: bool,
    },
    /// Set a stack's copy count.
    SetCopies {
        /// The stack tile.
        tile: u32,
        /// 1 to 16.
        copies: u32,
    },
    /// Turn a stack's stereo spread on or off.
    SetStereoSpread {
        /// The stack tile.
        tile: u32,
        /// On or off.
        on: bool,
    },
    /// Set the spread of an exposed item, 0 to 1, as one undo step per
    /// slider drag.
    SetSpread {
        /// The stack tile.
        tile: u32,
        /// The exposed name.
        name: String,
        /// 0 to 1.
        amount: f32,
    },
}

impl App {
    /// Handles a mode gesture. A slot swap still fading finishes first, on
    /// the live session and outside the undo step, so copies that come or
    /// go never meet a half-done fade (ADR-0044).
    pub(crate) fn mode_message(&mut self, message: Message) {
        self.finish_all_fades();
        match message {
            Message::SetMode { tile, mode } => self.set_mode(tile, mode),
            Message::AddMember(tile) => self.add_member(tile),
            Message::RemoveMember(member) => self.remove_member(member),
            Message::MoveMember { member, up } => self.move_member(member, up),
            Message::SetCopies { tile, copies } => {
                self.mode_edit("set Copies", |h, _| h.set_copies(ModuleId(tile), copies));
            }
            Message::SetStereoSpread { tile, on } => {
                self.mode_edit("set stereo spread", |h, _| {
                    h.set_stereo_spread(ModuleId(tile), on);
                    Ok(())
                });
            }
            Message::SetSpread { tile, name, amount } => self.set_spread(tile, &name, amount),
        }
    }

    /// Runs an overlay edit on the modes as one undo step: a candidate,
    /// a sync, and a commit; a refusal goes to the status bar with its
    /// named text and changes nothing. Returns true when it was made.
    fn mode_edit(
        &mut self,
        verb: &str,
        change: impl FnOnce(&mut kudelma_patch::Hierarchy, &kudelma_core::Graph) -> Result<(), String>,
    ) -> bool {
        let mut made = false;
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return made;
        }
        self.session.step_name = Some(verb.to_string());
        self.edit(|app| {
            let playing = app.session.hierarchy.playing_members(app.session.controller.graph());
            let mut candidate = app.session.hierarchy.clone();
            if let Err(why) = change(&mut candidate, app.session.controller.graph()) {
                app.alerts.warn(why);
                return;
            }
            match candidate.sync_edit(&mut app.session.controller, &[], &playing) {
                Ok(renamed) => {
                    app.session.hierarchy = candidate;
                    app.assignments_renumbered(&renamed);
                    made = app.commit();
                }
                Err(e) => app.alerts.warn(format!("Cannot {verb}: {e}")),
            }
        });
        made
    }

    /// Changes the mode of sub-patch tile `tile` (sub-patches.md, The editor
    /// for modes). Existing members keep their state.
    pub(crate) fn set_mode(&mut self, tile: u32, mode: Mode) {
        let registry = self.session.controller.registry().clone();
        let role_name = move |kind: &str| {
            registry
                .resolve_role(kind)
                .map_or_else(|_| kind.to_string(), |role| role.name.to_string())
        };
        let mut taken_off = None;
        let made = self.mode_edit(&format!("make {}", mode.word()), |h, graph| {
            taken_off = h.set_mode(graph, ModuleId(tile), mode, &role_name)?;
            Ok(())
        });
        if let Some(taken_off) = taken_off.filter(|_| made) {
            self.alerts
                .say(kudelma_patch::hierarchy::member_taken_off_text(&taken_off));
        }
    }

    /// Adds a copy of the last member of the layer or select tile `tile`,
    /// named as a duplicate is ("Saw 2"), as one undo step. A seventeenth
    /// is refused.
    pub(crate) fn add_member(&mut self, tile: u32) {
        let Some(&last) = self.session.hierarchy.members_of(ModuleId(tile)).last() else {
            return;
        };
        let layout = self.layout_fn();
        let Some(file) = self
            .session
            .hierarchy
            .whole_definition(self.session.controller.graph(), layout, last)
        else {
            return;
        };
        let mut adds = kudelma_patch::Patch::new("");
        adds.subpatches = file.1.clone();
        // Its modules are those of the copy, and it keeps no other part of it.
        adds.modules = file.0.modules.clone();
        let controller = &self.session.controller;
        let rate = controller.config().sample_rate;
        let store = &self.session.audio.store;
        let data_len = adds.data_len();
        let audio = store.places_added(adds, controller.registry(), rate);
        if let Some(why) = self.added_refusal(data_len, &audio) {
            self.alerts.warn(format!("Cannot add member: {why}"));
            return;
        }
        let level = self.session.hierarchy.path_of(ModuleId(tile));
        self.close_slider_gesture();
        self.session.step_name = Some("add member".to_string());
        self.edit(|app| {
            let mut candidate = app.session.hierarchy.clone();
            let (definition, nested) = file;
            let name = definition.metadata.name.clone();
            let inserted = match candidate.insert_definition(
                &mut app.session.controller,
                &level,
                definition,
                nested,
                None,
                None,
                Vec::new(),
            ) {
                Ok(inserted) => inserted,
                Err(e) => {
                    app.alerts.warn(e.to_string());
                    return;
                }
            };
            let taken: Vec<String> = candidate
                .members_of(ModuleId(tile))
                .into_iter()
                .filter(|m| *m != inserted.instance)
                .filter_map(|m| candidate.tile_name(m))
                .collect();
            let unique = kudelma_patch::unique_name(&name, |n| taken.iter().any(|t| t == n));
            let _ = candidate.rename(inserted.instance, &unique);
            match candidate.sync(&mut app.session.controller) {
                Ok(renamed) => {
                    app.session.hierarchy = candidate;
                    app.assignments_renumbered(&renamed);
                    app.place_beside(tile, inserted.instance.0);
                    app.commit();
                    let inside = app.session.hierarchy.path_of(ModuleId(tile));
                    app.move_to_free_place_in(&inside, inserted.instance.0);
                }
                Err(e) => {
                    for id in &inserted.modules {
                        let _ = app.session.controller.remove_module(*id);
                    }
                    app.alerts.warn(e.to_string());
                }
            }
        });
    }

    /// Places the new member tile `new` of tile `tile` to the right of the
    /// others, so members sit in a row inside (sub-patches.md, The editor
    /// for modes).
    fn place_beside(&mut self, tile: u32, new: u32) {
        let right = self
            .session
            .hierarchy
            .members_of(ModuleId(tile))
            .into_iter()
            .filter(|m| m.0 != new)
            .filter_map(|m| self.session.positions.get(&m.0).copied())
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let at = right.map_or((0.0, 0.0), |(x, y)| (x + MEMBER_SPACING, y));
        self.session.positions.insert(new, at);
    }

    /// Removes member tile `member` from its layer or select, as one undo
    /// step; the last member stays.
    pub(crate) fn remove_member(&mut self, member: u32) {
        if let Some(why) = self.session.hierarchy.remove_refusal(ModuleId(member)) {
            self.alerts.warn(why);
            return;
        }
        self.close_slider_gesture();
        self.session.step_name = Some("remove member".to_string());
        self.edit(|app| {
            app.delete_tiles(&[member]);
        });
    }

    /// Moves member tile `member` one place, as one undo step.
    pub(crate) fn move_member(&mut self, member: u32, up: bool) {
        self.mode_edit("reorder members", |h, _| {
            if h.move_member(ModuleId(member), up) {
                Ok(())
            } else {
                Err(String::new())
            }
        });
    }

    /// Sets the spread of exposed item `name` of stack tile `tile`, one
    /// undo step per slider drag.
    fn set_spread(&mut self, tile: u32, name: &str, amount: f32) {
        self.start_slider_edit();
        let mut candidate = self.session.hierarchy.clone();
        candidate.set_spread(ModuleId(tile), name, amount);
        match candidate.sync(&mut self.session.controller) {
            Ok(renamed) => {
                self.session.hierarchy = candidate;
                self.assignments_renumbered(&renamed);
                self.commit();
            }
            Err(e) => self.alerts.warn(format!("Cannot set the spread: {e}")),
        }
    }

    /// Writes copy 0 and every stack copy together (ADR-0040, invariant 9).
    /// Structural edits compile once and fail for the whole group. Ordinary
    /// edits use next-buffer commands. Seeds take each copy's offset.
    pub(crate) fn fan_out_param(
        &mut self,
        module: u32,
        index: usize,
        value: f32,
    ) -> Result<(), kudelma_core::KudelmaError> {
        let spec = self
            .session
            .controller
            .graph()
            .node(ModuleId(module))
            .and_then(|node| node.descriptor.params.get(index));
        let mut changes = vec![(ModuleId(module), index, value)];
        for &(copy, offset) in self.session.hierarchy.copies_of(ModuleId(module)) {
            let value = if let Some(spec) = spec.filter(|spec| spec.name == SEED_PARAM) {
                seeded(spec.min, spec.max, value, offset)
            } else {
                value
            };
            changes.push((copy, index, value));
        }
        // A count crossing changes the offered mode in the same edit and schedule swap.
        let modes: Vec<_> = changes
            .iter()
            .flat_map(|&(module, index, value)| {
                let Some(node) = self.session.controller.graph().node(module) else {
                    return Vec::new();
                };
                let Some(count) = node.descriptor.params.get(index) else {
                    return Vec::new();
                };
                let value = count.clamp(value);
                if (node.params[index] <= 1.0) == (value <= 1.0) {
                    return Vec::new();
                }
                let mut values = node.params.clone();
                values[index] = value;
                node.descriptor
                    .params
                    .iter()
                    .enumerate()
                    .filter_map(|(choice, spec)| {
                        if spec.options.count_choices?.param != count.name {
                            return None;
                        }
                        Some((module, choice, node.descriptor.control_spec(choice, &values)?.min))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        changes.extend(modes);
        self.session.controller.set_params_across(&changes)
    }

    /// Applies `edit` to the copies of assignment `id` onto the other copies
    /// of a stack: a depth, polarity, or on change reaches them at once.
    pub(crate) fn fan_out_assignment(
        &mut self,
        id: AssignmentId,
        edit: impl Fn(&mut kudelma_core::Controller, AssignmentId) -> Result<(), kudelma_core::KudelmaError>,
    ) {
        let copies = self
            .session
            .hierarchy
            .assignment_copies(self.session.controller.graph(), id);
        for copy in copies {
            let _ = edit(&mut self.session.controller, copy);
        }
    }

    /// Before a commit in a patch with modes: makes the copies and the added
    /// modules follow an edit made straight on the graph, such as a cable
    /// inside a stack, so the commit sends them together (ADR-0040,
    /// invariant 7). A patch with no mode pays nothing.
    pub(crate) fn sync_modes(&mut self) {
        // Nothing to do with no mode, or when the last sync saw this very
        // graph: a gesture that synced already pays only once.
        if !self.session.hierarchy.has_modes() || self.session.hierarchy.synced_with(&self.session.controller) {
            return;
        }
        let mut candidate = self.session.hierarchy.clone();
        match candidate.sync(&mut self.session.controller) {
            Ok(renamed) => {
                self.session.hierarchy = candidate;
                self.assignments_renumbered(&renamed);
            }
            Err(e) => self.alerts.warn(format!("The copies could not follow: {e}")),
        }
    }
}

#[cfg(test)]
mod tests;
