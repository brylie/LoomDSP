//! Edits and undo: grouping changes into undo steps, committing them to
//! the engine, and the clipboard commands (`docs/design/undo.md`).

use crate::{App, Message, RightTab, alerts, browser, clipboard, undo};
use kudelma_core::{KudelmaError, ModuleId};
use kudelma_host_desktop::audio_file::Place;
use kudelma_ui_core::{Point, UiId};
use std::collections::BTreeSet;

/// Why an undo or redo step did not go through ([`App::apply_step`]).
enum StepRefusal {
    /// It would pass the module limit. It was taken back whole, and the
    /// history stays.
    NoRoom,
    /// It failed for another reason, which a record that does not match
    /// the patch causes. The history cannot be trusted.
    Failed(String),
}

/// What a step refused part-way puts back ([`App::take_back`]).
struct SavedPatch {
    /// The hierarchy before the step.
    hierarchy: kudelma_patch::Hierarchy,
    /// The modules the graph held before the step.
    modules: BTreeSet<ModuleId>,
    /// The assignments and mappings before the step.
    links: crate::slots::Links,
    /// Where every tile sat.
    positions: std::collections::BTreeMap<u32, (f32, f32)>,
    /// The tiles' saved sizes.
    sizes: std::collections::BTreeMap<u32, (u8, u8)>,
}

/// Why toolbar Undo or Redo is disabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HistoryBlock {
    /// The history has no step that way.
    Nothing,
    /// An edit is still in progress, such as a held arrow key.
    EditOpen,
}

impl HistoryBlock {
    /// The button's hover text while it is disabled.
    pub(crate) fn hover(self, redo: bool) -> &'static str {
        match (self, redo) {
            (Self::Nothing, false) => "Nothing to undo",
            (Self::Nothing, true) => "Nothing to redo",
            (Self::EditOpen, _) => "Waits until the edit in progress ends",
        }
    }

    /// Why `press` cannot press the button, for the control channel.
    pub(crate) fn press_error(self, redo: bool) -> &'static str {
        match (self, redo) {
            (Self::Nothing, false) => "Undo is disabled: nothing to undo",
            (Self::Nothing, true) => "Redo is disabled: nothing to redo",
            (Self::EditOpen, false) => "Undo is disabled: an edit is in progress",
            (Self::EditOpen, true) => "Redo is disabled: an edit is in progress",
        }
    }
}

/// The field Tab moves to from `current`, wrapping at the ends, or `None`
/// when `current` is not one of `fields`. Not the next element anywhere in
/// the window: Tab stays in its view, so it never goes behind an open
/// overlay (panels.md).
pub(crate) fn field_after(fields: &[UiId], current: &UiId, backwards: bool) -> Option<UiId> {
    let at = fields.iter().position(|field| field == current)?;
    let step = if backwards { fields.len() - 1 } else { 1 };
    Some(fields[(at + step) % fields.len()].clone())
}

impl App {
    /// The text fields Tab moves between in the view on top now. None when
    /// that view has fewer than two.
    pub(crate) fn tab_fields(&self) -> Vec<UiId> {
        if self.input_owner() == crate::input_owner::InputOwner::Patches {
            crate::patches::text_fields().to_vec()
        } else if self.no_overlay() && self.sidebar_open && self.right_tab == RightTab::Inspector {
            // The runtime's column walks its own stops (`inspector/panel.rs`).
            if self.inspector_ours() {
                Vec::new()
            } else if self.session.selection.is_empty() {
                crate::patch_info::text_fields().to_vec()
            } else {
                self.midi_range_fields().map_or_else(Vec::new, |fields| fields.to_vec())
            }
        } else {
            Vec::new()
        }
    }

    /// Whether Tab and Shift+Tab stay within the focused field's view, in
    /// that order. Any other field closes on Tab instead
    /// (panel-widgets.md, Typing a value).
    pub(crate) fn text_field_tabs(&self, focused: Option<&UiId>) -> [bool; 2] {
        let Some(focused) = focused else { return [false; 2] };
        if self.no_overlay() && !self.session.selection.is_empty() {
            // In the inspector, only a step within the pair stays in the field.
            return self
                .midi_range_fields()
                .map_or([false; 2], |[low, high]| [*focused == low, *focused == high]);
        }
        [self.tab_fields().contains(focused); 2]
    }

    /// True while the window's own Tab order has fields among the
    /// runtime's stops: patch info's, with no overlay open, and the runtime
    /// has a stop to hand Tab on to (ui-layer.md, section 6, rule 3).
    pub(crate) fn fields_among_ours(&self) -> bool {
        self.no_overlay()
            && self.session.selection.is_empty()
            && !self.tab_fields().is_empty()
            && !self.our_stops().is_empty()
    }

    /// Tab or Shift+Tab between the fields of the view on top: the next one
    /// takes focus. Past patch info's last field, focus goes on to the
    /// stats bar's first stop, or the top run's first when the bar has
    /// none; before its first, to the top run's last stop (Brylie's
    /// decision, 2026-11-18), or the bar's last when the top run has none.
    /// Patch info loops with no runtime stop, and overlay fields loop.
    /// At either end of the MIDI range pair or with no field focused, the
    /// canvas takes Tab (section 6, rule 3).
    pub(crate) fn tab_between_fields(&mut self, focused: Option<&UiId>, backwards: bool) {
        if !self.text_field_tabs(focused)[usize::from(backwards)] {
            return;
        }
        let fields = self.tab_fields();
        let at = focused.and_then(|focused| fields.iter().position(|field| field == focused));
        let next = match at {
            Some(at) if self.fields_among_ours() => {
                let step = if backwards { at.checked_sub(1) } else { Some(at + 1) };
                match step.and_then(|step| fields.get(step)) {
                    Some(field) => field.clone(),
                    // Past an end: on to the runtime's stops, in reading
                    // order: the bar after the fields, the top run before.
                    None => {
                        let (top, bar) = (self.top_stops(), self.bar_stops());
                        let stop = if backwards {
                            top.last().or(bar.last())
                        } else {
                            bar.first().or(top.first())
                        };
                        stop.cloned().expect("fields_among_ours checked there is a stop")
                    }
                }
            }
            Some(_) => {
                let Some(next) = focused.and_then(|focused| field_after(&fields, focused, backwards)) else {
                    return;
                };
                next
            }
            None => return,
        };
        self.effect(kudelma_ui::Effects::focus(next));
    }

    /// Focuses patch info's last field, or its first when not `backwards`:
    /// Tab arriving from one of the runtime's stops (section 6, rule 3).
    /// Nothing when the view on top has no field.
    pub(crate) fn enter_fields(&mut self, backwards: bool) {
        let fields = self.tab_fields();
        let field = if backwards { fields.last() } else { fields.first() };
        if let Some(field) = field.cloned() {
            self.effect(kudelma_ui::Effects::focus(field));
        }
    }

    /// Starts recording an edit: keeps the patch as it is now. Does nothing
    /// if one is already open, so a gesture's first call is the one that
    /// counts. What a step grid's press left is settled first, so it is not
    /// part of this edit (`grid_edits.rs`).
    pub(crate) fn begin_edit(&mut self) {
        self.settle_grid();
        self.begin_edit_unsettled();
    }

    /// [`App::begin_edit`] without settling a step grid's press: for the
    /// grid's own sends, which are part of its step.
    pub(crate) fn begin_edit_unsettled(&mut self) {
        self.close_part_authors_edit();
        if self.session.linked_before.is_none() {
            self.session.linked_before = Some(self.linked_fingerprints());
        }
        self.watch_growth();
        let (controller, hierarchy, level, positions, sizes) = (
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.level,
            &self.session.positions,
            &self.session.sizes,
        );
        self.session.edits.begin(controller.has_uncommitted_changes(), || {
            undo::Snapshot::take_full(controller, hierarchy, level, positions, sizes)
        });
    }

    /// What each linked sub-patch would save as now, by definition key.
    pub(crate) fn linked_fingerprints(&self) -> std::collections::BTreeMap<String, String> {
        self.session
            .hierarchy
            .linked_fingerprints(self.session.controller.graph(), self.layout_fn())
    }

    /// Makes every linked sub-patch the edit in progress changed inside a
    /// plain copy, so the next load does not replace the edit, and says so
    /// (sub-patches.md, Copies and editing). Called as the edit's step is
    /// recorded, so the unlink is part of the same step. An exposed value
    /// belongs to the instance, not the definition, so changing one keeps
    /// the link.
    pub(crate) fn unlink_edited(&mut self) {
        if let Some(before) = self.session.linked_before.take() {
            self.unlink_changed(&before);
        }
    }

    /// Unlinks every linked sub-patch whose saved text differs from
    /// `before`, and says so. Also for a MIDI control that moved a value
    /// inside a linked tile, which is an edit inside that goes through no
    /// undo step (Notes from building).
    pub(crate) fn unlink_changed(&mut self, before: &std::collections::BTreeMap<String, String>) {
        if before.is_empty() {
            return;
        }
        let after = self.linked_fingerprints();
        let changed: Vec<String> = before
            .iter()
            .filter(|(key, text)| after.get(*key).is_some_and(|now| now != *text))
            .map(|(key, _)| key.clone())
            .collect();
        for key in changed {
            if let Some(name) = self.session.hierarchy.unlink_key(&key) {
                self.alerts.say(crate::levels::now_a_copy(&name));
                // An unlink changes the patch, whatever message ends the
                // edit: an audio reconnect that finishes it keeps the
                // patch by its class, so autosave must hear it here.
                self.session.document.may_have_changed();
            }
        }
        self.session.hierarchy.refresh_surfaces(self.session.controller.graph());
    }

    /// Ends the recording and adds a step if the patch changed.
    pub(crate) fn record(&mut self) {
        // A command's name is for this step only, also when no step is made.
        let step_name = self.session.step_name.take();
        self.make_room();
        self.unlink_edited();
        let (controller, hierarchy, level, positions, sizes) = (
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.level,
            &self.session.positions,
            &self.session.sizes,
        );
        self.session.edits.record(step_name, || {
            undo::Snapshot::take_full(controller, hierarchy, level, positions, sizes)
        });
    }

    /// Says `notes`, if there are any, of an edit whose commit failed: what
    /// it left is in the patch all the same.
    pub(crate) fn say_notes(&mut self, notes: &[kudelma_patch::LoadWarning]) {
        if !notes.is_empty() {
            self.alerts.warn(crate::file_commands::join_notes(notes));
        }
    }

    /// Closes the open gesture and records it. A step grid's value that
    /// waits for room is tried once first, so the step records it, and
    /// given up if it still finds none.
    pub(crate) fn end_gesture(&mut self) {
        self.settle_grid_value();
        self.session.patch_map.reorder(&self.session.scene);
        let step_name = if self.session.patch_info.end_part_authors_edit() {
            Some(crate::patch_info::EDIT_PART_AUTHORS.to_string())
        } else {
            self.session.step_name.take()
        };
        self.make_room();
        self.unlink_edited();
        let (controller, hierarchy, level, positions, sizes) = (
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.level,
            &self.session.positions,
            &self.session.sizes,
        );
        self.session
            .edits
            .end_gesture(controller.has_uncommitted_changes(), step_name, || {
                undo::Snapshot::take_full(controller, hierarchy, level, positions, sizes)
            });
    }

    /// Runs one edit as one undo step, unless a gesture is open: then the
    /// gesture's end makes the step (undo.md, rule 1 and 2).
    pub(crate) fn edit(&mut self, change: impl FnOnce(&mut Self)) {
        self.settle_grid();
        self.edit_unsettled(change);
    }

    /// [`App::edit`] without settling a step grid's press first: the one
    /// edit a step grid's own send makes, inside its step.
    pub(crate) fn edit_unsettled(&mut self, change: impl FnOnce(&mut Self)) {
        self.begin_edit_unsettled();
        // What came before, such as an undo, says nothing here.
        let _ = self.session.hierarchy.take_panel_notes();
        let before = self.alerts.status().to_string();
        change(self);
        let mut said = self.session.hierarchy.take_panel_notes();
        // Before the notes are said, because it can say something too.
        if !self.session.edits.gesture_open() {
            self.record();
        }
        if !said.is_empty() {
            let status = self.alerts.status();
            if status != before && !status.is_empty() && status != self.loops_text() {
                let stop = if status.ends_with('.') { "" } else { "." };
                said.insert(0, format!("{status}{stop}"));
            }
            self.alerts.warn(said.join(" "));
        }
    }

    /// Records the Authors box's edit before another action begins.
    pub(crate) fn close_part_authors_edit(&mut self) {
        if self.session.patch_info.part_authors_edit_open() {
            self.end_gesture();
        }
    }

    /// Opens and starts recording a slider gesture on its first change.
    pub(crate) fn start_slider_edit(&mut self) {
        self.settle_grid();
        self.close_part_authors_edit();
        self.close_pending_arrow_group();
        self.session.edits.start_slider_gesture();
        self.begin_edit();
    }

    /// Closes groups that another action can finish before it runs: the
    /// hub that every action outside an open gesture passes. A step grid's
    /// press is settled first.
    pub(crate) fn close_slider_gesture(&mut self) {
        self.settle_grid();
        self.end_panel_change();
        self.close_part_authors_edit();
        if self.session.edits.slider_gesture_open() {
            self.end_gesture();
        }
        self.close_pending_arrow_group();
        self.reader_event(crate::edits::ReaderEvent::Close);
    }

    /// Applies an event to the screen reader's undo group: ends or opens
    /// the gesture as the group says, then keeps the group's new state
    /// (ui-layer.md, section 7, rule 6).
    pub(crate) fn reader_event(&mut self, event: crate::edits::ReaderEvent) {
        let (next, effect) = self.session.edits.reader_group().on(event);
        if effect.ends() {
            self.end_gesture();
        }
        if effect.starts() {
            // Closed first, so closing what else is open does not end this
            // group a second time.
            self.session.edits.set_reader_group(crate::edits::ReaderGroup::Closed);
            self.close_slider_gesture();
            self.session.edits.start_gesture();
            self.begin_edit();
        }
        self.session.edits.set_reader_group(next);
    }

    /// Records a released arrow edit before an action outside the canvas.
    pub(crate) fn close_pending_arrow_group(&mut self) {
        self.arrow_event(crate::edits::ArrowEvent::Close);
    }

    /// Applies an arrow-group event: ends or opens the gesture as the group
    /// says, then keeps the group's new state (`docs/design/undo.md`).
    pub(crate) fn arrow_event(&mut self, event: crate::edits::ArrowEvent) {
        let (next, effect) = self.session.edits.arrow_group().on(event);
        if effect.ends() {
            self.end_gesture();
        }
        if effect.starts() {
            self.close_slider_gesture();
            self.session.edits.start_gesture();
            self.begin_edit();
        }
        self.session.edits.set_arrow_group(next);
    }

    /// What toolbar Undo would do, or why it is disabled. The button and
    /// the control channel both ask this, so a script presses what a click
    /// could. An edit that Undo closes first, a released arrow group or an
    /// inspector slider gesture or an authors edit, is not a step until it closes, so Undo
    /// works then too and takes that edit. While an arrow key is held, Undo
    /// would do nothing, so it is disabled (undo.md).
    pub(crate) fn undo_hint(&self) -> Result<String, HistoryBlock> {
        if self.history_waits() {
            return Err(HistoryBlock::EditOpen);
        }
        if let Some(edit) = self.edit_undo_closes() {
            return Ok(format!("Undo: {edit}"));
        }
        let step = self.session.edits.history.undo_step().ok_or(HistoryBlock::Nothing)?;
        let lost = step.lost_text(false).map(|lost| format!(". {lost}"));
        Ok(format!("Undo: {}{}", step.name(), lost.unwrap_or_default()))
    }

    /// What toolbar Redo would do, or why it is disabled. An edit that Redo
    /// closes first is a new edit, and a new edit drops the redo steps, so
    /// there is nothing to redo then (undo.md).
    pub(crate) fn redo_hint(&self) -> Result<String, HistoryBlock> {
        if self.history_waits() {
            return Err(HistoryBlock::EditOpen);
        }
        if self.edit_undo_closes().is_some() {
            return Err(HistoryBlock::Nothing);
        }
        let step = self.session.edits.history.redo_step().ok_or(HistoryBlock::Nothing)?;
        let lost = step.lost_text(true).map(|lost| format!(". {lost}"));
        Ok(format!("Redo: {}{}", step.name(), lost.unwrap_or_default()))
    }

    /// The edit in progress that Undo and Redo close before they act, as
    /// hover text names it (`close_slider_gesture`).
    fn edit_undo_closes(&self) -> Option<std::borrow::Cow<'static, str>> {
        let edits = &self.session.edits;
        if self.session.patch_info.part_authors_dirty() {
            Some(crate::patch_info::EDIT_PART_AUTHORS.into())
        } else if self.panel_change_made() {
            Some("the panel edit".into())
        } else if let Some(step) = self.item_draft_step() {
            Some(step.into())
        } else if edits.slider_gesture_open() {
            Some("the slider edit".into())
        } else if matches!(edits.arrow_group(), crate::edits::ArrowGroup::Released { .. }) {
            Some("the arrow key edit".into())
        } else if edits.reader_group() != crate::edits::ReaderGroup::Closed {
            // No key is held, so Undo never waits for this group.
            Some("the screen reader edit".into())
        } else if matches!(edits.click_group(), crate::edits::ClickGroup::Held { .. }) {
            // The pointer is up: Undo sends what waits, ends the step, and
            // takes it back. While the pointer is down it waits, as for a
            // knob's drag.
            Some("the step grid edit".into())
        } else {
            None
        }
    }

    /// True while a gesture is open that Undo and Redo do not close first,
    /// such as a held arrow key or a drag, so they would do nothing.
    fn history_waits(&self) -> bool {
        self.session.edits.gesture_open()
            && !self.session.patch_info.part_authors_edit_open()
            && !self.panel_change_open()
            && self.edit_undo_closes().is_none()
    }

    /// Undoes a step. A text that is still typed in the field of a panel's
    /// item becomes a step first, so it is what Undo takes back; one that is
    /// refused is all that goes (panels.md, The inspector in Edit).
    pub(crate) fn undo(&mut self) {
        self.close_slider_gesture();
        if !self.session.edits.gesture_open() && self.end_field() {
            self.keeping_edit_focus(true, |app| app.keeping_row_focus(|app| app.step(false)));
        }
    }

    /// Redoes a step, after what is typed is taken as in [`App::undo`].
    pub(crate) fn redo(&mut self) {
        self.close_slider_gesture();
        if !self.session.edits.gesture_open() && self.end_field() {
            self.keeping_edit_focus(true, |app| app.keeping_row_focus(|app| app.step(true)));
        }
    }

    /// Undoes (`forward` false) or redoes the next step.
    pub(crate) fn step(&mut self, forward: bool) {
        if self.session.retry_commit.is_some() {
            self.alerts
                .warn("Undo and redo wait for the staged edit to reach the audio engine");
            return;
        }
        self.session.gestures.clear_label();
        self.session.gestures.clear_text();
        let step = if forward {
            self.session.edits.history.redo_step()
        } else {
            self.session.edits.history.undo_step()
        };
        let Some(mut step) = step.cloned() else { return };
        self.forget_growth();
        let verb = if forward { "Redo" } else { "Undo" };
        // A fade in progress is finished and committed first, so its
        // modules are free when the step is measured; the step's own swap,
        // if any, fades again (sub-patches.md, Slots and The module limit).
        self.finish_all_fades();
        let left_out = match self.leave_out_audio(&mut step, forward) {
            Ok(left_out) => left_out,
            Err(why) => {
                self.alerts
                    .warn(format!("Cannot {} {}: {why}", verb.to_lowercase(), step.name()));
                return;
            }
        };
        step.keep_held(forward, &self.session.hierarchy);
        let sets = self.set_patterns();
        let room = match undo::check(&step, forward, &self.session.controller, &self.session.hierarchy) {
            Ok(room) => room,
            Err(why) => {
                self.alerts
                    .warn(format!("Cannot {} {}: {why}", verb.to_lowercase(), step.name()));
                return;
            }
        };
        // An armed parameter is a mode, not an edit: undo disarms it first.
        self.session.learn.disarm();
        self.session.learn.set_range_draft(None);
        let applied = self.apply_step(&step, forward, room);
        if let Err(StepRefusal::NoRoom) = applied {
            // Taken back whole, before anything reached the engine: the
            // history stays (undo.md, rule 10).
            let why = undo::no_room_text(&step, forward, &self.session.controller, &self.session.hierarchy);
            self.alerts
                .warn(format!("Cannot {} {}: {why}", verb.to_lowercase(), step.name()));
            return;
        }
        let applied = applied.map_err(|refusal| match refusal {
            StepRefusal::Failed(e) => e,
            StepRefusal::NoRoom => unreachable!("handled above"),
        });
        match applied {
            Ok(()) => {
                if forward {
                    self.session.edits.history.redone();
                } else {
                    self.session.edits.history.undone();
                }
                let done = format!("{verb}: {}", step.name());
                let short = left_out.is_some();
                let left_out = left_out.map(|left_out| format!("{done}, {}", left_out.text()));
                let lost = match (left_out, step.lost_text(forward)) {
                    (Some(left_out), Some(lost)) => Some(format!("{left_out}. {lost}")),
                    (left_out, lost) => left_out.or(lost),
                };
                if short || lost.is_some() {
                    self.session.edits.history.applied_short();
                }
                if lost.is_some() {
                    self.session.edits.history.forget_saved();
                }
                // Before anything is read again by its name.
                for (level, from, to) in step.renames(forward) {
                    self.follow_rename(level, from, to);
                }
                // The level the edit was made on is shown first, so the
                // player sees what was undone (sub-patches.md, Undo across
                // levels). The graph's cables follow the restored hierarchy.
                self.show_level(&self.session.hierarchy.nearest_level(step.level()));
                match self.session.hierarchy.sync(&mut self.session.controller) {
                    Ok(renamed) => self.assignments_renumbered(&renamed),
                    Err(e) => {
                        // Both sides of the step were recorded together, so
                        // they cannot disagree: a failure here is a bug in a
                        // record.
                        debug_assert!(false, "a restored hierarchy must sync: {e}");
                        self.alerts
                            .warn(format!("Cannot {} {}: {e}", verb.to_lowercase(), step.name()));
                    }
                }
                // What the step touched, if it is still on this level, is
                // selected.
                let touched: BTreeSet<u32> = step
                    .touched_modules()
                    .filter(|&id| on_shown_level(&self.session, id))
                    .collect();
                if !touched.is_empty() {
                    self.session.selection = touched;
                }
                let kept: BTreeSet<u32> = self
                    .session
                    .selection
                    .iter()
                    .copied()
                    .filter(|&id| on_shown_level(&self.session, id))
                    .collect();
                self.session.selection = kept;
                let committed = self.commit();
                match lost {
                    // Said also when the commit waits: nothing says it later.
                    Some(lost) => self.alerts.warn(lost),
                    // Spoken: what a player's command changed is a status
                    // message they wait for (WCAG 2.2, SC 4.1.3).
                    None if committed => {
                        let hidden = self.hidden_set_changed(&sets).map(|set| {
                            let did = if forward { "Redid" } else { "Undid" };
                            format!("{did} a change to {set}.")
                        });
                        self.alerts.announce(hidden.unwrap_or(done));
                    }
                    None => {}
                }
            }
            Err(e) => {
                self.session.edits.history.clear();
                self.commit();
                self.alerts.error(
                    alerts::Cause::Other,
                    format!("{verb} failed ({e}); undo history cleared"),
                );
            }
        }
    }

    /// Applies one side of `step` and syncs it, measuring the module limit
    /// between its parts (sub-patches.md, The module limit). `room` is what
    /// `undo::check` counted for the modules the rest of the step puts
    /// back. The order keeps a refusal exact:
    ///
    /// 1. The swaps that fill a slot run first, and are synced and
    ///    measured with `room` kept free, before any removal runs or syncs.
    ///    So a refusal here has changed nothing a removal would retire.
    /// 2. The swaps that empty a slot run next. When their fades do not fit
    ///    with `room` kept free, the fades are dropped and the parts go at
    ///    once: a removal yields its room to the rest and ramps over 5 ms.
    /// 3. The rest of the step runs, is synced, and is measured once more,
    ///    since a recorded width can be stale (a kept module that a cable
    ///    the step puts back makes stereo).
    ///
    /// A measure that fails takes everything back, and the step is refused
    /// with the history kept. Nothing reaches the engine until the caller
    /// commits, and no module leaves the graph until every measure passes.
    fn apply_step(&mut self, step: &undo::Step, forward: bool, room: usize) -> Result<(), StepRefusal> {
        let layout = self.layout_fn_owned();
        let saved = SavedPatch {
            hierarchy: self.session.hierarchy.clone(),
            modules: self.session.controller.graph().nodes().map(|(id, _)| id).collect(),
            links: crate::slots::Links::of(self.session.controller.graph()),
            positions: self.session.positions.clone(),
            sizes: self.session.sizes.clone(),
        };
        let mut renamed = Vec::new();
        let mut gone: Vec<ModuleId> = Vec::new();
        // The slots the step empties, whose fades yield when room is short.
        let mut emptied_slots: Vec<ModuleId> = Vec::new();
        // A step that swaps no slot has only its rest.
        if undo::swaps_a_slot(step, forward) {
            // 1. Fills.
            let filled = undo::apply_fills(
                step,
                forward,
                &mut self.session.controller,
                &mut self.session.hierarchy,
                &layout,
            )
            .and_then(|()| self.sync_step(&gone, &mut renamed));
            if let Some(refusal) = self.refusal(filled, room) {
                self.take_back(saved, None, renamed);
                return Err(refusal);
            }

            // 2. Removals.
            let removals = match undo::apply_removals(
                step,
                forward,
                &mut self.session.controller,
                &mut self.session.hierarchy,
                &layout,
            ) {
                Ok(removals) => removals,
                Err(e) => {
                    self.take_back(saved, None, renamed);
                    return Err(StepRefusal::Failed(e));
                }
            };
            gone.extend(removals.gone.iter().copied());
            emptied_slots.clone_from(&removals.slots);
            let mut emptied = self.sync_step(&gone, &mut renamed);
            if emptied.is_ok() && !self.fits(room) {
                for slot in &removals.slots {
                    gone.extend(
                        self.session
                            .hierarchy
                            .drop_removal_fades(&mut self.session.controller, *slot),
                    );
                }
                emptied = self.sync_step(&gone, &mut renamed);
            }
            if let Some(refusal) = self.refusal(emptied, room) {
                self.take_back(saved, None, renamed);
                return Err(refusal);
            }
        }

        // 3. The rest.
        let before_rest = self.snapshot();
        let swapped = undo::swapped_ids(step, forward);
        let mut rest = undo::apply_rest(
            step,
            forward,
            &mut self.session.controller,
            &mut self.session.hierarchy,
            &mut self.session.positions,
            &mut self.session.sizes,
            &swapped,
            Some(&mut gone),
        )
        .map_err(kudelma_patch::PatchError::from)
        .and_then(|()| self.sync_step(&gone, &mut renamed));
        if rest.is_ok() && !self.fits(0) && !emptied_slots.is_empty() {
            // A recorded width was stale, so `room` was short: a removal
            // still yields its fades before the step is refused.
            for slot in &emptied_slots {
                gone.extend(
                    self.session
                        .hierarchy
                        .drop_removal_fades(&mut self.session.controller, *slot),
                );
            }
            rest = self.sync_step(&gone, &mut renamed);
        }
        if let Some(refusal) = self.refusal(rest, 0) {
            self.take_back(saved, Some(before_rest), renamed);
            return Err(refusal);
        }
        for id in gone {
            let _ = self.session.controller.remove_module(id);
        }
        self.assignments_renumbered(&renamed);
        Ok(())
    }

    /// Syncs the hierarchy for a step, leaving out `gone`, and keeps the
    /// assignments the sync renumbered, after those of the syncs before.
    fn sync_step(
        &mut self,
        gone: &[ModuleId],
        renamed: &mut Vec<(kudelma_core::AssignmentId, kudelma_core::AssignmentId)>,
    ) -> Result<(), kudelma_patch::PatchError> {
        let synced = self
            .session
            .hierarchy
            .sync_without(&mut self.session.controller, gone)?;
        renamed.extend(synced);
        Ok(())
    }

    /// Whether a part of a step went wrong: a failure, a lack of room on
    /// the way, or a measure with `room` kept free that does not fit.
    fn refusal(&self, part: Result<(), kudelma_patch::PatchError>, room: usize) -> Option<StepRefusal> {
        match part {
            Ok(()) if self.fits(room) => None,
            Ok(()) => Some(StepRefusal::NoRoom),
            Err(why) if crate::slots::is_room_error(&why) => Some(StepRefusal::NoRoom),
            Err(why) => Some(StepRefusal::Failed(crate::slots::sync_why(&why))),
        }
    }

    /// The patch as undo sees it now.
    fn snapshot(&self) -> undo::Snapshot {
        undo::Snapshot::take_full(
            &self.session.controller,
            &self.session.hierarchy,
            &self.session.level,
            &self.session.positions,
            &self.session.sizes,
        )
    }

    /// Takes back a step refused part-way, as a refused swap is: the rest
    /// of the step first, when it ran, back to `before_rest`, then the
    /// hierarchy from before, every module added since removed (none of
    /// them reached the engine), and the links put back. A sync then makes
    /// the graph's cables the hierarchy's again.
    fn take_back(
        &mut self,
        saved: SavedPatch,
        before_rest: Option<undo::Snapshot>,
        mut renamed: Vec<(kudelma_core::AssignmentId, kudelma_core::AssignmentId)>,
    ) {
        if let Some(before_rest) = before_rest
            && let Some(back) = undo::back_to(&self.snapshot(), &before_rest)
        {
            let _ = undo::apply_rest(
                &back,
                true,
                &mut self.session.controller,
                &mut self.session.hierarchy,
                &mut self.session.positions,
                &mut self.session.sizes,
                &BTreeSet::new(),
                None,
            );
        }
        self.session.hierarchy = saved.hierarchy;
        self.remove_added_since(&saved.modules);
        self.restore_links(&saved.links);
        self.session.positions = saved.positions;
        self.session.sizes = saved.sizes;
        if let Ok(synced) = self.session.hierarchy.sync(&mut self.session.controller) {
            renamed.extend(synced);
        }
        self.assignments_renumbered(&renamed);
    }

    /// Sends the graph to the engine. Returns false if that failed; the
    /// status bar then holds the error.
    pub(crate) fn commit(&mut self) -> bool {
        // Stack copies and the modules a mode adds follow an edit made
        // straight on the graph (ADR-0040).
        self.sync_modes();
        let session = &mut self.session;
        session.hierarchy.refresh_surfaces(session.controller.graph());
        session.hierarchy.set_link_scopes(&mut session.controller);
        self.keep_run_state();
        // Probes follow the graph: a removed module loses its probes.
        self.sync_live();
        let before = self.command_drains();
        let sent = match self.session.controller.commit() {
            Ok(_) => {
                self.session.retry_commit = None;
                self.alerts.clear(alerts::Cause::Commit);
                self.refresh_engine_busy();
                self.report();
                self.session.edits.committed(true);
                true
            }
            Err(e) => {
                self.commit_failed(&e, before);
                false
            }
        };
        self.sync_audio_input();
        self.refresh();
        sent
    }

    /// Reads the callback's completed command batches.
    pub(crate) fn command_drains(&self) -> u64 {
        self.session
            .controller
            .stats()
            .command_drains
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Publishes probe or fade bookkeeping without changing edit history.
    pub(crate) fn commit_maintenance(&mut self) {
        let before = self.command_drains();
        let edit = self.session.retry_commit.is_some_and(|retry| retry.edit);
        let result = self.session.controller.commit().map(|_| ());
        match result {
            Err(KudelmaError::QueueFull) => self.stage_commit(before, edit),
            result => {
                // Leave any pending player edit for the edit commit path to settle.
                if !edit && self.session.retry_commit.take().is_some() {
                    self.refresh_engine_busy();
                }
                if let Err(error) = result {
                    self.alerts.warn(error.to_string());
                }
            }
        }
    }

    /// Retries only after the engine has made room since the failed send.
    pub(crate) fn retry_staged_commit(&mut self) {
        if let Some(retry) = self
            .session
            .retry_commit
            .filter(|retry| self.command_drains() != retry.before)
        {
            if retry.edit {
                self.commit();
            } else {
                self.commit_maintenance();
            }
        }
    }

    /// Waits for a callback and keeps the one warning that the engine is
    /// busy, which a step grid's waiting pattern shares.
    fn stage_commit(&mut self, before: u64, edit: bool) {
        self.session.retry_commit = Some(crate::session::CommitRetry { before, edit });
        self.refresh_engine_busy();
    }

    /// A staged edit stays in the history. A failure that cannot retry
    /// clears it and keeps that loss visible as its own error.
    pub(crate) fn commit_failed(&mut self, error: &KudelmaError, before: u64) {
        if matches!(error, KudelmaError::QueueFull) {
            self.stage_commit(before, true);
            return;
        }
        self.session.retry_commit = None;
        self.refresh_engine_busy();
        self.alerts.error(alerts::Cause::Commit, error.to_string());
        let history = &self.session.edits.history;
        if history.undo_step().is_some() || history.redo_step().is_some() {
            self.alerts
                .error(alerts::Cause::Other, "Undo history cleared after a failed graph commit");
        }
        self.session.edits.committed(false);
    }

    /// Removes modules and commits. Returns false if the commit failed; the
    /// status bar then holds the error.
    pub(crate) fn delete_modules(&mut self, ids: &[u32]) -> bool {
        // Through the hierarchy: a sub-patch tile takes its inside with it,
        // and a port its cables.
        let mut done = false;
        self.keeping_row_focus(|app| done = app.delete_tiles(ids));
        done
    }

    /// The clipboard command a message asks for: `'c'`, `'x'`, or `'d'`
    /// with Ctrl or Cmd. Paste comes from the canvas instead, which knows
    /// where the pointer is. They act on the patch, so they work only while the
    /// canvas has the input.
    pub(crate) fn clipboard_key(&self, message: &Message) -> Option<char> {
        let Message::Key(kudelma_ui_core::KeyEvent::Pressed {
            key: kudelma_ui_core::Key::Character(c),
            modifiers,
            ..
        }) = message
        else {
            return None;
        };
        if !modifiers.shortcut() || self.input_owner() != crate::input_owner::InputOwner::Canvas {
            return None;
        }
        ['c', 'x', 'd'].into_iter().find(|k| c.eq_ignore_ascii_case(k))
    }

    /// Runs a shortcut on the patch, once the check found no text field
    /// with focus (`shortcut.rs`).
    pub(crate) fn run_shortcut(&mut self, shortcut: crate::shortcut::Shortcut) {
        use crate::shortcut::Shortcut;
        let text = match shortcut {
            Shortcut::Undo => {
                self.undo();
                None
            }
            Shortcut::Redo => {
                self.redo();
                None
            }
            Shortcut::OpenSelected => {
                self.open_selected();
                None
            }
            Shortcut::MakeSubpatch => {
                self.make_subpatch();
                None
            }
            Shortcut::DissolveSubpatch => {
                self.dissolve_subpatch();
                None
            }
            Shortcut::Duplicate => {
                self.duplicate();
                None
            }
            Shortcut::Copy => self.copy().map(|text| (text, self.write_reply())),
            Shortcut::Cut => self.cut().map(|text| (text, self.write_reply())),
        };
        // The copy or cut waits for the clipboard's answer
        // (`clipboard_write.rs`).
        if let Some((text, reply)) = text {
            self.effect(kudelma_ui::Effects::clipboard_write(text, reply));
        }
    }

    /// The selected tiles, or `None` and a status bar note when nothing is
    /// selected. A port tile and the Transport are left out, so a selection
    /// of only those is nothing.
    pub(crate) fn selected_group(&mut self, verb: &str, incoming: bool) -> Option<clipboard::Group> {
        let group = clipboard::Group::from_selection(
            self.session.controller.graph(),
            self.session.controller.registry(),
            &self.session.hierarchy,
            &self.session.level,
            &self.session.positions,
            &self.session.selection,
            incoming,
        )
        .with_sizes(&self.session.sizes);
        if group.is_empty() {
            self.alerts.warn(format!("Nothing selected to {verb}"));
            return None;
        }
        Some(group)
    }

    /// Copy: returns the patch text for the clipboard. Not an edit. It
    /// says what it copied once the clipboard took the text
    /// (`clipboard_write.rs`).
    pub(crate) fn copy(&mut self) -> Option<String> {
        let mut group = self.selected_group("copy", false)?;
        let audio = group.take_audio(
            self.copied.most,
            self.session.audio.store.encoded(),
            self.session.controller.registry(),
        );
        let text = group.to_text(audio.as_ref());
        self.begin_write(crate::clipboard_write::Then::Say(group.done("Copied")), audio);
        Some(text)
    }

    /// Cut: returns the patch text for the clipboard. Its tiles go, as one
    /// step named "cut ...", once the clipboard took the text
    /// (`clipboard_write.rs`), so a write that fails deletes nothing.
    pub(crate) fn cut(&mut self) -> Option<String> {
        // Like undo, these commands wait for a drag to finish.
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return None;
        }
        let mut group = self.selected_group("cut", false)?;
        let audio = group.take_audio(
            self.copied.most,
            self.session.audio.store.encoded(),
            self.session.controller.registry(),
        );
        let text = group.to_text(audio.as_ref());
        // Only what the clipboard holds goes: a patch-wide module or a port
        // tile in the selection stays, since it was not copied.
        let then = crate::clipboard_write::Then::Cut {
            ids: group.ids().collect(),
            revision: self.session.controller.revision(),
            level: self.session.level.clone(),
            step: format!("cut {}", group.describe()),
            said: group.done("Cut"),
        };
        self.begin_write(then, audio);
        Some(text)
    }

    /// Pastes clipboard text with its top-left corner at a world point.
    pub(crate) fn paste(&mut self, world: Point, text: kudelma_ui::ClipboardText) {
        // A read that could not complete is said so, never shown as an
        // empty clipboard (ui-layer.md, section 8, rule 2), even during a
        // drag: it changes nothing. The status line is what a screen reader
        // announces.
        if text == kudelma_ui::ClipboardText::Refused {
            self.alerts.warn(clipboard::COULD_NOT_READ.to_string());
            return;
        }
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return;
        }
        let text = match text {
            kudelma_ui::ClipboardText::Text(text) => text,
            kudelma_ui::ClipboardText::Empty => {
                self.alerts.warn(clipboard::NOTHING_TO_PASTE.to_string());
                return;
            }
            kudelma_ui::ClipboardText::Refused => return,
        };
        // No patch file is larger, and parsing more would hold up the window.
        let most = kudelma_host_desktop::patch_file::MAX_PATCH_BYTES;
        if text.len() as u64 > most {
            self.alerts
                .warn(format!("Cannot paste: the text is larger than {} MB.", most >> 20));
            return;
        }
        let registry = self.session.controller.registry();
        match clipboard::Group::from_text(&text, registry, self.copied.audio.as_ref()) {
            Ok(group) => {
                let at = browser::snap(world);
                self.add_group(&group, (at.x, at.y), "paste", "Pasted");
            }
            Err(why) => self.alerts.warn(why),
        }
    }

    /// Duplicates the selection next to it, keeping incoming cables and
    /// assignments, also those that come in through a port or from a
    /// sub-patch tile (sub-patches.md, Editor model).
    pub(crate) fn duplicate(&mut self) {
        self.close_slider_gesture();
        if self.session.edits.gesture_open() {
            return;
        }
        let Some(group) = self.selected_group("duplicate", true) else {
            return;
        };
        let at = group.top_left().unwrap_or((0.0, 0.0));
        let offset = clipboard::DUPLICATE_OFFSET;
        self.add_group(&group, (at.0 + offset, at.1 + offset), "duplicate", "Duplicated");
    }

    /// Why the patch has no room for `adds` more bytes of module data, if it has
    /// none: what is past the limit would be lost when the patch is opened again
    /// (module-data.md, In the patch file).
    pub(crate) fn data_refusal(&self, adds: usize) -> Option<&'static str> {
        (adds > 0 && self.current_patch().data_len() + adds > kudelma_patch::MAX_ALL_RAW_DATA)
            .then_some("the patch would hold more than 4 MB of data that this version does not know")
    }

    /// Why the patch has no room for `adds` more bytes of module data that this version
    /// does not know, and for this audio, if it has none.
    pub(crate) fn added_refusal(&self, adds: usize, audio: &[Place]) -> Option<String> {
        let data = self.data_refusal(adds).map(str::to_string);
        data.or_else(|| self.places_past(audio))
    }

    /// Adds a group as one step and selects it, or changes nothing and says
    /// why. A sub-patch tile in it gets a definition of its own. Patch-wide
    /// modules the text held are left out, and the status bar says so
    /// (sub-patches.md, rule 8).
    pub(crate) fn add_group(&mut self, group: &clipboard::Group, origin: (f32, f32), verb: &str, done: &str) {
        self.add_group_in(group, origin, verb, done, None);
    }

    /// [`App::add_group`]. The group goes, whole, to the free place nearest
    /// to `origin`, or with `free_in`, to the one nearest to the middle of
    /// that view, as an item added from the toolbar does
    /// (`browser/placement.rs`), in the same undo step.
    pub(crate) fn add_group_in(
        &mut self,
        group: &clipboard::Group,
        origin: (f32, f32),
        verb: &str,
        done: &str,
        free_in: Option<kudelma_ui_core::Rect>,
    ) {
        if let Err(why) = group.check(&self.session.controller) {
            self.alerts.warn(format!("Cannot {verb}: {why}"));
            return;
        }
        let controller = &self.session.controller;
        let rate = controller.config().sample_rate;
        let audio = group.audio(controller.registry(), &self.session.audio.store, rate);
        if let Some(why) = self.added_refusal(group.data_len(), &audio) {
            self.alerts.warn(format!("Cannot {verb}: {why}"));
            return;
        }
        // A layer or select level holds only its members.
        if group.has_modules()
            && let Some(why) = self.session.hierarchy.level_refusal(&self.session.level)
        {
            self.alerts.warn(why);
            return;
        }
        self.session.step_name = Some(format!("{verb} {}", group.describe()));
        self.edit(|app| {
            // On a candidate, so a refusal leaves the hierarchy as it was
            // (ADR-0039, invariant 3).
            let mut candidate = app.session.hierarchy.clone();
            let added = group.add(
                &mut app.session.controller,
                &mut candidate,
                &app.session.level,
                &mut app.session.positions,
                &mut app.session.sizes,
                origin,
            );
            match added {
                Ok(added) => {
                    app.session.hierarchy = candidate;
                    // A pasted or duplicated seeded module gets a seed no
                    // other module of its kind uses (p2-modules.md, rule 1).
                    // A slot's current part is hidden behind its tile, so it
                    // is reached through the tile.
                    let ids: Vec<ModuleId> = added
                        .ids
                        .iter()
                        .map(|&id| crate::surface::part_tile(&app.session.hierarchy, id))
                        .map(ModuleId)
                        .collect();
                    crate::seeds::fresh_seeds(&mut app.session.controller, &ids);
                    app.assignments_renumbered(&added.renamed);
                    app.session.selection = added.ids.iter().copied().collect();
                    let committed = app.commit();
                    app.move_to_free_place(&added.ids, free_in);
                    let mut status = group.done(done);
                    let panels = (!added.notes.is_empty()).then(|| crate::file_commands::join_notes(&added.notes));
                    for note in group.notes().into_iter().chain(panels) {
                        status.text = format!("{}. {note}", status.text.trim_end_matches('.'));
                        status.warning = true;
                    }
                    // What was left out is said also when the commit waits:
                    // the tiles are in the patch, and nothing says it later.
                    if committed || status.warning {
                        status.say(&mut app.alerts);
                    }
                }
                Err(why) => {
                    // The rollback freed the new modules' slots. Only a commit
                    // hands them back, so the next paste has room.
                    app.commit();
                    app.alerts.warn(format!("Cannot {verb}: {why}"));
                }
            }
        });
        // `record` clears it, but an edit inside a gesture does not record.
        self.session.step_name = None;
    }
}

/// True when `id` is a tile on the level the canvas shows.
fn on_shown_level(session: &crate::session::PatchSession, id: u32) -> bool {
    let id = ModuleId(id);
    session.hierarchy.tile(session.controller.graph(), id).is_some() && session.hierarchy.level_of(id) == session.level
}
