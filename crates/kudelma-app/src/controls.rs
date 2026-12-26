//! What controls on tiles and in the inspector do: turning a parameter,
//! ranges, buttons, modulation assignments and depth drags, and arming a
//! control for MIDI learn (`docs/design/midi-learn.md`,
//! `docs/design/modulation.md`).

use crate::{App, Message, learn, modulation};
use kudelma_core::{MidiMappingOptions, MidiMode, ModuleId, ModuleNames, OutputRef};
use kudelma_ui_core::UiId;
use std::time::Instant;

impl App {
    /// Rebuilds what learn mode shows, after mappings or the armed
    /// parameter changed. A removed module disarms its parameter.
    pub(crate) fn refresh_learn(&mut self) {
        self.session
            .learn
            .refresh(&self.session.controller, &self.session.hierarchy, &self.session.level);
    }

    /// Turns learn mode on or off, or arms a parameter.
    pub(crate) fn learn_message(&mut self, message: learn::Message) {
        match message {
            learn::Message::Toggle if self.session.learn.is_on() => self.stop_learning(),
            learn::Message::Toggle => {
                self.session.learn.start();
                self.alerts.say("MIDI learn: click a control to map it".to_string());
                self.refresh_learn();
            }
            learn::Message::Arm(param) => {
                if self.session.learn.is_on() {
                    self.arm(param);
                }
            }
            learn::Message::Unmap { module, index } => {
                self.close_slider_gesture();
                self.edit(|app| match app.session.controller.unmap_midi(ModuleId(module), index) {
                    Ok(Some(mapping)) => {
                        app.commit();
                        app.alerts.say(format!(
                            "Removed {} from {}",
                            mapping.control,
                            learn::param_name(&app.session.controller, &app.session.hierarchy, (module, index))
                        ));
                    }
                    Ok(None) => {}
                    Err(e) => app.alerts.warn(e.to_string()),
                });
            }
            learn::Message::MidiOptionsRows { module, index } => {
                // Closing the rows leaves the pair of range fields, which
                // commits their draft (Brylie, 2026-11-25).
                if let Some(param) = self.session.learn.range_draft_param() {
                    self.leave_midi_range(param);
                }
                self.session.learn.toggle_options((module, index));
            }
            learn::Message::MidiOptions { module, index, options } => self.set_midi_options(module, index, options),
            learn::Message::MidiRangeText {
                module,
                index,
                low,
                high,
            } => self.session.learn.set_range_draft(Some(learn::RangeDraft {
                param: (module, index),
                low,
                high,
                error: None,
            })),
            learn::Message::MidiRangeSubmit { module, index } => self.submit_midi_range(module, index),
        }
    }

    /// Arms a parameter in learn mode, or disarms it if it is armed.
    pub(crate) fn arm(&mut self, param: learn::Param) {
        let (module, index) = param;
        let transient = self
            .session
            .controller
            .graph()
            .node(ModuleId(module))
            .and_then(|node| node.descriptor.params.get(index))
            .is_some_and(|spec| !can_learn(spec));
        if transient {
            // A live gesture cannot be mapped (transient-params.md).
            self.alerts.warn(format!(
                "MIDI learn: {} cannot take MIDI mappings",
                learn::param_name(&self.session.controller, &self.session.hierarchy, param)
            ));
            return;
        }
        if self.session.learn.is_armed(param) {
            self.session.learn.disarm();
            self.alerts.say("MIDI learn: click a control to map it".to_string());
        } else {
            let serial = self.session.controller.last_control_change().map(|seen| seen.serial);
            self.session.learn.arm(param, serial);
            self.alerts.say(format!(
                "Move a MIDI control to map it to {}",
                learn::param_name(&self.session.controller, &self.session.hierarchy, param)
            ));
        }
        self.refresh_learn();
    }

    /// True when a MIDI mapping targets a parameter inside a linked
    /// sub-patch that no surface at or above that sub-patch exposes: a
    /// control change on it changes the stored copy, which unlinks the
    /// tile (Notes from building). A mapping at the top level, or on a
    /// value an instance holds, never does, so the common case costs
    /// nothing.
    pub(crate) fn midi_may_edit_a_linked_tile(&self) -> bool {
        let hierarchy = &self.session.hierarchy;
        if !hierarchy.has_links() {
            return false;
        }
        let graph = self.session.controller.graph();
        graph.midi_mappings().any(|(_, mapping)| {
            let path = hierarchy.path_of(mapping.target);
            // The outermost linked sub-patch the parameter's module is in.
            let Some(linked) = (1..path.0.len())
                .map(|n| path.prefix(n))
                .find(|prefix| hierarchy.definition_at(prefix).is_some_and(|d| d.library.is_some()))
            else {
                return false;
            };
            let Some(name) = graph
                .node(mapping.target)
                .and_then(|node| node.parameter_name(mapping.param))
            else {
                return false;
            };
            // Exposed on that sub-patch's surface or above: the value is
            // an instance's, outside the definition.
            match hierarchy.outermost_surface(mapping.target, name) {
                Some((instance, _)) => hierarchy
                    .surface_path(instance)
                    .is_none_or(|surface| !linked.starts_with(surface)),
                None => true,
            }
        })
    }

    /// Imports the values played by mapped controls. Returns whether any
    /// parameter changed so callers can refresh the controls.
    pub(crate) fn sync_midi_values(&mut self) -> bool {
        // A control moving a value inside a linked sub-patch that is not
        // exposed changes its stored copy: an edit inside, which unlinks
        // it like any other, so what plays is what saves. The check costs
        // an unflatten, so it runs only while a mapping can do that.
        let linked = self.midi_may_edit_a_linked_tile().then(|| self.linked_fingerprints());
        let moved = !self.session.controller.sync_midi().is_empty();
        if moved && let Some(before) = linked {
            self.unlink_changed(&before);
        }
        moved
    }

    /// Follows control changes: mapped parameters on screen, and the armed
    /// parameter in learn mode.
    pub(crate) fn midi_arrived(&mut self) {
        let moved = self.sync_midi_values();
        if self.refresh_ghosts() || moved {
            self.refresh_values();
        }
        if self.panic_midi_arrived() {
            return;
        }
        let Some(armed) = self.session.learn.armed() else {
            return;
        };
        let Some(seen) = self.session.controller.last_control_change() else {
            return;
        };
        if Some(seen.serial) == armed.serial {
            return;
        }
        let (module, index) = armed.param;
        self.begin_edit();
        self.session.edits.touch(module, index);
        let learned = self.session.controller.learn_midi(seen, ModuleId(module), index);
        match learned {
            Ok((id, removed)) => {
                let mapping = self
                    .session
                    .controller
                    .graph()
                    .midi_mappings()
                    .find(|(i, _)| *i == id)
                    .map(|(_, m)| *m);
                self.session.learn.disarm();
                self.commit();
                if let Some(mapping) = mapping {
                    self.alerts.say(learn::mapped_status(
                        &self.session.controller,
                        &self.session.hierarchy,
                        mapping,
                        &removed,
                    ));
                }
            }
            Err(e) => {
                self.session.learn.disarm();
                self.alerts.warn(e.to_string());
                self.refresh_learn();
            }
        }
        if !self.session.edits.gesture_open() {
            self.record();
        }
    }

    /// `value` clamped to the range a sub-patch surface gives parameter
    /// `index` of `module`, when a surface exposes it with a narrower range
    /// (sub-patches.md, Exposing); the value itself otherwise.
    pub(crate) fn exposure_clamp(&self, module: u32, index: usize, value: f32) -> f32 {
        let hierarchy = &self.session.hierarchy;
        let graph = self.session.controller.graph();
        let Some(spec) = graph
            .node(ModuleId(module))
            .and_then(|n| n.descriptor.params.get(index))
        else {
            return value;
        };
        let Some((tile, item)) = hierarchy.outermost_surface(ModuleId(module), spec.name) else {
            return value;
        };
        match hierarchy.exposed_target(tile, item).and_then(|t| t.range) {
            Some((min, max)) => value.clamp(min, max),
            None => value,
        }
    }

    /// Brings the ghost marks in line with the engine. Returns true when what
    /// shows changed.
    pub(crate) fn refresh_ghosts(&mut self) -> bool {
        let waiting = self.session.controller.midi_waiting();
        self.session.learn.update_ghosts(&waiting, Instant::now())
    }

    /// Changes the options of a parameter's mapping. One undo step.
    pub(crate) fn set_midi_options(&mut self, module: u32, index: usize, options: MidiMappingOptions) {
        self.close_slider_gesture();
        self.edit(|app| {
            match app
                .session
                .controller
                .set_midi_options(ModuleId(module), index, options)
            {
                Ok(Some(_)) => {
                    if app.session.learn.range_draft((module, index)).is_some() {
                        app.session.learn.set_range_draft(None);
                    }
                    app.commit();
                }
                Ok(None) => {}
                Err(e) => app.alerts.warn(e.to_string()),
            }
        });
    }

    /// Enter in a mapping's range fields: a range that passes becomes the
    /// mapping's. Otherwise the text stays with the reason, as for a typed
    /// value (panel-widgets.md, Typing a value).
    pub(crate) fn submit_midi_range(&mut self, module: u32, index: usize) {
        let param = (module, index);
        let Some(draft) = self.session.learn.range_draft(param).cloned() else {
            return;
        };
        let current = self
            .session
            .controller
            .graph()
            .midi_mapping_of(ModuleId(module), index)
            .map(|(_, mapping)| mapping.options);
        let Some(current) = current else {
            self.session.learn.set_range_draft(None);
            return;
        };
        let number = |text: &str| text.trim().replace(',', ".").parse::<f32>().ok();
        let options = number(&draft.low)
            .zip(number(&draft.high))
            .map(|(low, high)| MidiMappingOptions { low, high, ..current });
        let error = match options.map(|options| (options, options.check())) {
            Some((options, Ok(()))) => {
                self.session.learn.set_range_draft(None);
                self.set_midi_options(module, index, options);
                return;
            }
            Some((options, Err(reason))) => midi_range_reason(&options, reason),
            None => "Not a number".to_string(),
        };
        self.session.learn.set_range_draft(Some(learn::RangeDraft {
            error: Some(error),
            ..draft
        }));
    }

    pub(crate) fn stop_learning(&mut self) {
        self.session.learn.stop();
        self.alerts.say("MIDI learn off".to_string());
        self.refresh_learn();
    }

    /// Sets a parameter as a knob turn does. A slider sends no start, so its
    /// first change opens the gesture and letting go closes it.
    pub(crate) fn turn_param(&mut self, module: u32, index: usize, value: f32) {
        self.start_slider_edit();
        self.set_param(module, index, value);
    }

    /// The values that a place on a control of parameter `index` of `module`,
    /// mapped by `spec`, can return to exactly. The first wins where two share a
    /// place: a range's other handle's, where a handle stops, then its own, then
    /// its default (ui-layer.md, section 7, rule 5). A canvas control's reset does
    /// not come here: it sets the default.
    pub(crate) fn known_values(&self, module: ModuleId, index: usize, spec: &kudelma_core::ParamSpec) -> Vec<f32> {
        let mut known = Vec::with_capacity(3);
        if let Some(node) = self.session.controller.graph().node(module) {
            let partner = node.descriptor.range_partner(index);
            known.extend(partner.and_then(|i| node.params.get(i)));
            known.extend(node.params.get(index));
        }
        known.push(spec.default);
        known
    }

    /// Selects a parameter's control range, as one undo step. A smaller
    /// range clamps the value into it, a wider one keeps it (control-ranges.md,
    /// rule 6). The commit puts the bounds into the schedule for modulation
    /// and MIDI (rule 8).
    pub(crate) fn set_range(&mut self, module: u32, index: usize, range: usize) {
        let Some(range) = self
            .session
            .controller
            .graph()
            .node(ModuleId(module))
            .and_then(|n| n.descriptor.params.get(index))
            .and_then(|spec| spec.options.ranges.get(range))
            .copied()
        else {
            return;
        };
        self.select_range(module, index, range);
    }

    /// Sets parameter `index` of `module` to its whole range, **Full** in
    /// the Range select (control-ranges.md, rule 4: a range must be one
    /// listed, or the full one). One undo step, as a range is.
    pub(crate) fn set_full_range(&mut self, module: u32, index: usize) {
        let Some(range) = self
            .session
            .controller
            .graph()
            .node(ModuleId(module))
            .and_then(|n| n.descriptor.params.get(index))
            .map(|spec| kudelma_core::ParamRange {
                min: spec.min,
                max: spec.max,
            })
        else {
            return;
        };
        self.select_range(module, index, range);
    }

    /// Selects `range` for parameter `index` of `module`, and its range
    /// partner's, as one undo step.
    fn select_range(&mut self, module: u32, index: usize, range: kudelma_core::ParamRange) {
        self.close_slider_gesture();
        self.edit(|app| {
            if let Err(e) = app.session.controller.set_range(ModuleId(module), index, range) {
                app.alerts.warn(e.to_string());
                return;
            }
            app.session.edits.touch(module, index);
            let partner = app
                .session
                .controller
                .graph()
                .node(ModuleId(module))
                .and_then(|n| n.descriptor.range_partner(index));
            if let Some(partner) = partner {
                app.session.edits.touch(module, partner);
            }
            app.commit();
        });
        self.refresh_values();
    }

    /// Sets a parameter from typed text, and returns why not if the text is
    /// not a value. It parses with `typed`, the spec [`typing_spec`] gives:
    /// the parameter's whole range, unless the control is in percent. A value outside
    /// the selected control range selects the smallest range that holds it, as
    /// when a patch loads, or the full range if none does (panel-widgets.md,
    /// Typing a value). Call it inside one undo step.
    pub(crate) fn apply_typed_value(
        &mut self,
        module: u32,
        index: usize,
        typed: &kudelma_core::ParamSpec,
        text: &str,
    ) -> Result<(), String> {
        let id = ModuleId(module);
        let node = self.session.controller.graph().node(id).ok_or("no such module")?;
        let spec = node.descriptor.params.get(index).ok_or("no such parameter")?;
        let value = typed.parse_value_text(text).map_err(|why| why.to_string())?;
        // Clamped to an exposed range first, so the range selector is not
        // widened for a value the parameter cannot take.
        let value = self.exposure_clamp(module, index, value);
        let node = self.session.controller.graph().node(id).ok_or("no such module")?;
        let outside = node
            .spec(index)
            .is_some_and(|selected| !(selected.min..=selected.max).contains(&value));
        // A range widget's two parameters share a range, so it must hold both
        // (control-ranges.md, Ranges on a range widget).
        let partner = node.descriptor.range_partner(index).map(|p| node.params[p]);
        let wider = (outside && !spec.options.ranges.is_empty()).then(|| {
            let holds =
                |range: &kudelma_core::ParamRange| range.contains(value) && partner.is_none_or(|v| range.contains(v));
            let listed = spec.options.ranges.iter().copied().find(holds);
            listed.unwrap_or(kudelma_core::ParamRange::new(spec.min, spec.max))
        });
        if let Some(range) = wider {
            if let Err(e) = self.session.controller.set_range(id, index, range) {
                self.alerts.warn(e.to_string());
            }
            self.set_param(module, index, value);
            // The commit puts the bounds into the schedule (control-ranges.md,
            // rule 8).
            self.commit();
        } else {
            self.set_param(module, index, value);
        }
        Ok(())
    }

    /// Why text typed on a canvas control is not a value, if it is not.
    /// A crossing grid's field is checked with its first level: every level
    /// of a grid is on the decibel mapping, and the commit reads the text
    /// with its own level again.
    pub(crate) fn typed_check(&self, module: u32, widget: usize, text: &str) -> Result<(), String> {
        let (_, typed) = self
            .typed_target(module, widget)
            .or_else(|| self.typed_part_target(module, widget, kudelma_canvas::ControlPart::Level(0)))
            .ok_or("no such control")?;
        typed.parse_value_text(text).map(|_| ()).map_err(|why| why.to_string())
    }

    /// What a value typed on a canvas control sets, and the spec its text is
    /// read with.
    pub(crate) fn typed_target(
        &self,
        module: u32,
        widget: usize,
    ) -> Option<(crate::surface::ControlTarget, kudelma_core::ParamSpec)> {
        self.typed_part_target(module, widget, kudelma_canvas::ControlPart::Main)
    }

    /// What a value typed for one part of a canvas control sets, and the
    /// spec its text is read with: a crossing's level, or `Main` for a
    /// one-number control.
    pub(crate) fn typed_part_target(
        &self,
        module: u32,
        widget: usize,
        part: kudelma_canvas::ControlPart,
    ) -> Option<(crate::surface::ControlTarget, kudelma_core::ParamSpec)> {
        let target = self.control_target(module, crate::surface::WidgetIndex(widget), part)?;
        let node = self.session.controller.graph().node(target.module)?;
        let full = node.descriptor.spec_at(target.index, &node.params)?;
        let typed = *typing_spec(&target.spec, &full);
        Some((target, typed))
    }

    /// Drops the inspector value field's draft: Escape, Tab, or focus moved.
    pub(crate) fn clear_value_draft(&mut self) {
        self.session.value_draft = None;
    }

    /// Focus moved to `focus`, as the runtime reports it. A
    /// draft ends when its own field loses focus, even to another field. A
    /// value field that has just got focus selects its text, so a typed
    /// number replaces the value, as Enter on a canvas control does
    /// (panel-widgets.md, Typing a value).
    pub(crate) fn focus_moved(&mut self, focus: Option<UiId>) {
        self.part_authors_focus_moved(focus.as_ref());
        self.authors_focus_moved(focus.as_ref());
        self.credit_focus_moved(focus.as_ref());
        // Leaving a value field commits its draft, as Enter does: by Tab,
        // a press elsewhere, another field, or a selection change (Brylie's
        // decision, 2026-11-25). Escape drops the draft before the focus
        // leaves, so nothing is left to commit.
        if let Some(draft) = &self.session.value_draft
            && (focus.is_none() || focus != self.draft_part(draft.of))
            && !self.focus_went_into_an_overlay()
        {
            match draft.of {
                Drafted::Value { module, index } => self.leave_value_field(module, index),
                Drafted::Depth(id) => self.leave_depth_box(id),
            }
        }
        // Leaving the MIDI range pair commits it (Brylie, 2026-11-25).
        if let Some(param) = self.session.learn.range_draft_param()
            && !self.focus_went_into_an_overlay()
            && !focus
                .as_ref()
                .is_some_and(|part| self.midi_range_fields().is_some_and(|fields| fields.contains(part)))
        {
            self.leave_midi_range(param);
        }
        self.item_field_focus_moved(focus.as_ref());
        // Only a row typing a draft shows a field; a value box has no text
        // to select.
        let gained = focus.clone().filter(|part| {
            self.focus.as_ref() != Some(part)
                && self
                    .session
                    .value_draft
                    .as_ref()
                    .is_some_and(|draft| self.draft_part(draft.of).as_ref() == Some(part))
        });
        if self.right_tab == crate::matrix::Tab::Inspector
            && let Some(part) = focus.as_ref()
            && part.is_under(&UiId::panel("inspector"))
        {
            self.session.outline.last_inspector = Some(part.clone());
            self.session.outline.inspector_action = None;
            // The row the chooser opens on: a press on a row's control
            // edits it, and a key's focus marks it (visual-system.md, The
            // inspector, the assignment chooser).
            let by_key = self.window_now.by_key;
            self.note_row_part(&part.clone(), by_key);
        }
        // The question's highlight is the runtime's focus on an answer
        // (row 3b), so a Tab the runtime moved takes it along.
        if let (Some(part), Some(question)) = (focus.as_ref(), self.overlays.question.as_mut()) {
            question.follow_focus(part);
        }
        // A runtime menu's highlight is the runtime's focus on its item.
        if let Some(part) = focus.as_ref()
            && let Some(at) = self.menu_stops().iter().position(|stop| stop == part)
        {
            self.overlays.set_menu_highlight(Some(at));
        }
        if let Some(part) = focus
            .as_ref()
            .filter(|part| part.is_under(&crate::toolbar::toolbar_id()))
        {
            self.session.outline.last_toolbar = Some(part.clone());
        }
        // The tree has the keys while one of its rows has the runtime's
        // focus, and lets them go when the focus leaves its rows: for
        // another part, even one the app never heard the rows give way to
        // (a focus that landed on a row and moved on in one turn), or for
        // nothing from a row. A focus that goes to nothing from elsewhere,
        // as while a row's focus waits for its layout, keeps them.
        let rows = crate::outline::panel::rows_id();
        if focus.as_ref().is_some_and(|part| part.is_under(&rows)) {
            self.session.outline.active = true;
        } else if focus.is_some() || self.focus.as_ref().is_some_and(|part| part.is_under(&rows)) {
            self.session.outline.active = false;
        }
        self.matrix_focus_moved(focus.as_ref());
        self.focus = focus;
        if let Some(part) = gained {
            self.effect(kudelma_ui::Effects::focus_and_select_all(part));
        }
    }

    /// The two fields of the visible, open MIDI mapping, if it has a range.
    pub(crate) fn midi_range_fields(&self) -> Option<[UiId; 2]> {
        let (module, index) = self.session.learn.open_options()?;
        let graph = self.session.controller.graph();
        let (_, mapping) = graph.midi_mapping_of(ModuleId(module), index)?;
        if matches!(mapping.options.mode, MidiMode::Relative(_)) {
            return None;
        }
        let row = self.inspected_param_id(ModuleId(module), index)?;
        Some(["midi/settings/low", "midi/settings/high"].map(|part| crate::inspector::ids::part(&row, part)))
    }

    /// Every parameter row of the inspector, with the
    /// module whose parameter it edits: a module's own parameters, a
    /// sub-patch tile's exposed rows, and a slot's parameters, each under
    /// the inner module that owns the parameter, as its draft is.
    fn parameter_rows(&self) -> Vec<(u32, crate::inspector::ParamRow)> {
        use crate::inspector::Inspector;
        match self.inspector_model() {
            Inspector::Module(rows) => {
                let id = rows.id;
                rows.params.into_iter().map(|p| (id, p)).collect()
            }
            Inspector::SubPatch(s) => s.params.into_iter().map(|e| (e.module, e.row)).collect(),
            Inspector::Slot(s) => s
                .role_params
                .into_iter()
                .chain(s.other_params)
                .map(|(_, module, p)| (module, p))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Every value field the inspector shows now, as (module, parameter
    /// index, the field's part), from [`Self::parameter_rows`].
    fn value_fields(&self) -> Vec<(u32, usize, UiId)> {
        self.parameter_rows()
            .into_iter()
            .filter(|(_, row)| row.field.is_some())
            .map(|(module, row)| (module, row.index, crate::inspector::ids::part(&row.ui, "value")))
            .collect()
    }

    /// The text the value field of `module`'s parameter `index` stands
    /// for: the shown row's value, so a sub-patch surface row gives the
    /// text on its exposed range. With no such row shown, the value on the
    /// module's selected range. It is not looked up from the module and
    /// parameter alone, because a surface row and the inner module's row
    /// share them (control-ranges.md, Showing the value).
    fn shown_value_text(&self, module: u32, index: usize) -> Option<String> {
        if let Some((_, row)) = self
            .parameter_rows()
            .into_iter()
            .filter(|(_, row)| row.field.is_some())
            .find(|(m, row)| (*m, row.index) == (module, index))
        {
            return Some(row.value);
        }
        let node = self.session.controller.graph().node(ModuleId(module))?;
        Some(crate::param::format_exact(&node.spec(index)?, *node.params.get(index)?))
    }

    /// The spec a value typed in the inspector's field for `module`'s
    /// parameter `index` is read with: the shown row's, so a surface row in
    /// percent takes a percent.
    fn field_spec(&self, module: u32, index: usize) -> Option<kudelma_core::ParamSpec> {
        let node = self.session.controller.graph().node(ModuleId(module))?;
        let spec = node.descriptor.spec_at(index, &node.params)?;
        let rows = self.parameter_rows();
        let row = rows
            .iter()
            .find(|(m, row)| (*m, row.index) == (module, index) && row.field.is_some());
        Some(row.map_or(spec, |(_, row)| *typing_spec(&row.spec, &spec)))
    }

    /// The part of this parameter's value field, as the inspector shows it,
    /// or `None` when the inspector does not show it.
    pub(crate) fn value_field_part(&self, module: u32, index: usize) -> Option<UiId> {
        self.value_fields()
            .into_iter()
            .find(|(m, i, _)| (*m, *i) == (module, index))
            .map(|(_, _, part)| part)
    }

    /// The part of the box a draft types in, as the inspector shows it, or
    /// `None` when it does not show it.
    pub(crate) fn draft_part(&self, of: Drafted) -> Option<UiId> {
        match of {
            Drafted::Value { module, index } => self.value_field_part(module, index),
            Drafted::Depth(id) => self.depth_part(id),
        }
    }

    /// The part of assignment `id`'s depth box on its card, under the row
    /// of the parameter it moves, or `None` when the inspector does not
    /// show it.
    pub(crate) fn depth_part(&self, id: kudelma_core::AssignmentId) -> Option<UiId> {
        use crate::inspector::{ParamMode, ids};
        self.parameter_rows().into_iter().find_map(|(_, row)| match &row.mode {
            ParamMode::Edit { assignments, .. } if assignments.iter().any(|a| a.id == id) => {
                Some(ids::part(&ids::assignment(&row.ui, id.0), "depth"))
            }
            _ => None,
        })
    }

    /// The depth of assignment `id` as its box shows it: a signed percent.
    fn shown_depth_text(&self, id: kudelma_core::AssignmentId) -> Option<String> {
        let graph = self.session.controller.graph();
        graph.assignment(id).map(|a| crate::modulation::depth_text(a.depth))
    }

    /// A card's depth box asked to be typed in, as a value box does
    /// ([`Self::open_value`]): a typed character starts or adds to its
    /// draft, and Enter or a still click opens it holding the depth, all of
    /// it selected.
    pub(crate) fn open_depth(&mut self, id: kudelma_core::AssignmentId, start: Option<String>) {
        let Some(part) = self.depth_part(id) else {
            return;
        };
        match start {
            Some(typed) => {
                let text = match &self.session.value_draft {
                    Some(draft) if draft.depth() == Some(id) => format!("{}{typed}", draft.draft.text),
                    _ => typed,
                };
                self.type_depth_draft(id, text);
            }
            None => {
                let text = self.shown_depth_text(id).unwrap_or_default();
                self.type_depth_draft(id, text);
                self.effect(kudelma_ui::Effects::focus_and_select_all(part));
            }
        }
    }

    /// Typing in a card's depth box keeps the text as a draft, with the
    /// reason when it is not a depth yet.
    pub(crate) fn type_depth_draft(&mut self, id: kudelma_core::AssignmentId, text: String) {
        let draft = kudelma_canvas::TypedDraft::new(text, |text| {
            crate::matrix::parse_depth(text)
                .map(|_| ())
                .ok_or_else(|| DEPTH_RANGE.to_string())
        });
        self.session.value_draft = Some(ValueDraft {
            of: Drafted::Depth(id),
            draft,
        });
    }

    /// Enter in a card's depth box: commits a draft that is a depth, as one
    /// undo step. The text the box already showed changes nothing, since
    /// it is rounded. Bad text stays, to be corrected.
    pub(crate) fn submit_depth_draft(&mut self, id: kudelma_core::AssignmentId) {
        let Some(draft) = self.session.value_draft.clone().filter(|d| d.depth() == Some(id)) else {
            return;
        };
        let shown = self.shown_depth_text(id);
        match draft.draft.submit(shown.as_deref()) {
            kudelma_canvas::DraftSubmit::Unchanged => self.session.value_draft = None,
            kudelma_canvas::DraftSubmit::Blocked => {}
            kudelma_canvas::DraftSubmit::Commit => {
                if let Some(depth) = crate::matrix::parse_depth(&draft.draft.text) {
                    self.close_slider_gesture();
                    self.modulation_message(crate::modulation::Message::Depth { id, depth });
                    self.post(Message::SliderReleased);
                }
                self.session.value_draft = None;
            }
        }
    }

    /// Commits a card's depth draft as the focus leaves its box, as
    /// [`Self::leave_value_field`] does for a value: bad text leaves the
    /// depth as it was, and the status line says why.
    pub(crate) fn leave_depth_box(&mut self, id: kudelma_core::AssignmentId) {
        self.submit_depth_draft(id);
        if self
            .session
            .value_draft
            .take_if(|draft| draft.depth() == Some(id))
            .is_some()
        {
            self.alerts.warn(format!("The depth was not changed: {DEPTH_RANGE}"));
        }
    }

    /// Enter in an inspector value field. After a commit the value box is
    /// back in the field's place, under the same UI ID, so the focus stays
    /// on it and the next number typed replaces the value. Bad text stays
    /// as it is, to be corrected.
    pub(crate) fn value_submit(&mut self, module: u32, index: usize) {
        self.submit_value_draft(module, index);
    }

    /// A value box asked to be typed in (panel-widgets.md, Typing a value):
    /// a character a key typed starts a draft holding it, or adds to the
    /// row's open draft, since keys can come before the field shows; Enter
    /// or a still click opens a draft holding the value as the field shows
    /// it, all of it selected. A true minus sign is read as a hyphen.
    pub(crate) fn open_value(&mut self, module: u32, index: usize, start: Option<String>) {
        let rows = self.parameter_rows();
        let Some((_, row)) = rows
            .iter()
            .find(|(m, row)| (*m, row.index) == (module, index) && row.field.is_some())
        else {
            return;
        };
        let part = crate::inspector::ids::part(&row.ui, "value");
        match start {
            Some(typed) => {
                let typed = typed.replace('\u{2212}', "-");
                let text = match &self.session.value_draft {
                    Some(draft) if draft.value() == Some((module, index)) => {
                        format!("{}{typed}", draft.draft.text)
                    }
                    _ => typed,
                };
                self.type_value_draft(module, index, text);
            }
            None => {
                let text = row.field.as_ref().map(|field| field.text.clone()).unwrap_or_default();
                self.type_value_draft(module, index, text);
                self.effect(kudelma_ui::Effects::focus_and_select_all(part));
            }
        }
    }

    /// True when the focus moved because an overlay or a question opened
    /// over the window and took it: that is not leaving a field. The
    /// overlay gives the focus back as it closes (ui-layer.md, section 6,
    /// rule 4), and the field keeps its draft until then, so nothing
    /// changes the patch under the overlay.
    pub(crate) fn focus_went_into_an_overlay(&self) -> bool {
        self.input_owner() != crate::input_owner::InputOwner::Canvas
    }

    /// Commits the draft of the value field for `module`'s parameter
    /// `index` as the focus leaves it (Brylie's decision, 2026-11-25): as
    /// Enter does, when the text is a value; otherwise the parameter keeps
    /// its last good value, the draft goes, and the status line says why.
    /// It leaves the focus where it went.
    pub(crate) fn leave_value_field(&mut self, module: u32, index: usize) {
        self.submit_value_draft(module, index);
        let left = self
            .session
            .value_draft
            .take_if(|draft| draft.value() == Some((module, index)));
        if let Some(draft) = left {
            let reason = draft.draft.error().unwrap_or("not a value").to_string();
            self.alerts.warn(format!("The value was not changed: {reason}"));
        }
    }

    /// Commits the MIDI range draft for `param` as the pair of fields is
    /// left, by Tab past either end, a press elsewhere, or a selection
    /// change (Brylie's decision, 2026-11-25): as Enter does, when the text
    /// is a range; otherwise the mapping keeps its last good range, the
    /// draft goes, and the status line says why.
    pub(crate) fn leave_midi_range(&mut self, param: learn::Param) {
        let (module, index) = param;
        self.submit_midi_range(module, index);
        if let Some(draft) = self.session.learn.range_draft(param).cloned() {
            self.session.learn.set_range_draft(None);
            let reason = draft.error.unwrap_or_else(|| "Not a range".to_string());
            let reason = reason.trim_end_matches('.');
            let graph = self.session.controller.graph();
            let stays = graph.midi_mapping_of(ModuleId(module), index).map(|(_, mapping)| {
                let options = mapping.options;
                format!(" The range stays {} to {}.", options.low, options.high)
            });
            let stays = stays.unwrap_or_default();
            self.alerts.warn(format!("{reason}.{stays}"));
        }
    }

    /// Typing in an inspector value field keeps the text as a draft, with the
    /// reason if it is not a value yet.
    pub(crate) fn type_value_draft(&mut self, module: u32, index: usize, text: String) {
        let spec = self.field_spec(module, index);
        let draft = kudelma_canvas::TypedDraft::new(text, |text| match spec {
            Some(spec) => spec.parse_value_text(text).map(|_| ()).map_err(|why| why.to_string()),
            None => Ok(()),
        });
        self.session.value_draft = Some(ValueDraft {
            of: Drafted::Value { module, index },
            draft,
        });
    }

    /// Enter in an inspector value field: commits a draft that is a value, as
    /// one undo step. With no draft, or the text the field already showed,
    /// nothing changes, because that text is rounded. Bad text stays.
    pub(crate) fn submit_value_draft(&mut self, module: u32, index: usize) {
        let Some(draft) = self
            .session
            .value_draft
            .clone()
            .filter(|d| d.value() == Some((module, index)))
        else {
            return;
        };
        // The inspector's baseline is the value as it shows now, which MIDI
        // may have moved since the typing began, on the row's own range.
        let shown = self.shown_value_text(module, index);
        match draft.draft.submit(shown.as_deref()) {
            kudelma_canvas::DraftSubmit::Unchanged => {
                self.session.value_draft = None;
            }
            kudelma_canvas::DraftSubmit::Blocked => {}
            kudelma_canvas::DraftSubmit::Commit => {
                self.close_slider_gesture();
                if let Some(spec) = self.field_spec(module, index) {
                    self.edit(|app| {
                        let _ = app.apply_typed_value(module, index, &spec, &draft.draft.text);
                    });
                }
                self.session.value_draft = None;
            }
        }
    }

    /// Sets a parameter from a control on a tile or in the inspector.
    pub(crate) fn set_param(&mut self, module: u32, index: usize, value: f32) {
        if self.session.controller.follows_midi_clock()
            && self
                .session
                .controller
                .graph()
                .node(ModuleId(module))
                .is_some_and(|node| {
                    node.descriptor.role.is_transport()
                        && node
                            .descriptor
                            .params
                            .get(index)
                            .is_some_and(|param| matches!(param.name, "tempo" | "run" | "reset"))
                })
        {
            return;
        }
        // A parameter a sub-patch surface exposes with a narrower range
        // stays in it, whichever control, field, or row wrote it
        // (sub-patches.md, Exposing).
        let value = self.exposure_clamp(module, index, value);
        // Key track finds its note first, and stays off with none
        // (filters.md, Key track).
        let mut follows = None;
        if let Some(at) = self.turns_key_track_on(ModuleId(module), index, value) {
            match self.patch_the_note(ModuleId(module), at) {
                Ok(said) => follows = said,
                Err(()) => {
                    self.refresh_values();
                    return;
                }
            }
        }
        if let Err(e) = self.fan_out_param(module, index, value) {
            self.alerts.warn(e.to_string());
            return;
        }
        self.session.edits.touch(module, index);
        // Imported with nothing imported plays 12 equal, and says so.
        if self.plays_no_import(ModuleId(module), index) {
            self.alerts.announce(crate::tuning_import::NONE_YET);
        }
        // An edited row is the one the chooser opens on.
        self.note_param_edit(module, index);
        self.sync_audio_input();
        self.refresh_values();
        if let Some(said) = follows {
            self.alerts.say(said);
        }
    }

    /// Applies a button gesture. The canvas names the gesture. [`kudelma_core::ButtonMode`]
    /// names the value, from the mode parameter stored on the module. Toggle
    /// writes the latch and Momentary the transient hold.
    pub(crate) fn apply_button(
        &mut self,
        module: u32,
        widget: usize,
        change: impl Fn(kudelma_core::ButtonMode, f32) -> Option<f32>,
    ) {
        let Some(target) = self.control_target(
            module,
            crate::surface::WidgetIndex(widget),
            kudelma_canvas::ControlPart::Main,
        ) else {
            return;
        };
        let kudelma_core::WidgetKind::Button { mode, .. } = target.kind else {
            return;
        };
        let Some(node) = self.session.controller.graph().node(target.module) else {
            return;
        };
        let Some(mode) = node.descriptor.button_mode_for(mode, &node.params) else {
            return;
        };
        if let Some(value) = change(mode, node.params[target.index]) {
            self.set_param(target.module.0, target.index, value);
        }
    }

    /// Assigns an output to a parameter with the default depth, after the
    /// others on that parameter. A drop on a tile control and **Add
    /// modulation** both come here. An output that already drives the
    /// parameter adds nothing (`docs/design/modulation.md`, Making an
    /// assignment).
    pub(crate) fn assign(&mut self, source: OutputRef, target: ModuleId, index: usize) {
        // Nothing crosses a level except through exposed items (rule 4).
        if self.refuses_assignment(source, target, index) {
            return;
        }
        let graph = self.session.controller.graph();
        let Some(spec) = graph.node(target).and_then(|n| n.spec(index)) else {
            return;
        };
        let names = modulation::Names::new(graph, &self.session.hierarchy);
        let (from, to) = (names.source(source), names.target(target, index));
        if modulation::exists(graph, source, target, index) {
            self.alerts.warn(format!("{from} already modulates {to}"));
            return;
        }
        let depth = modulation::default_depth(&spec);
        match self.session.controller.add_assignment(source, target, index, depth) {
            Ok(id) => {
                // In a nested patch the new assignment takes its place in the
                // file's order (sub-patches.md, Editor model).
                if !self.sync_hierarchy("assign") {
                    let _ = self.session.controller.remove_assignment(id);
                    return;
                }
                if self.commit() {
                    self.alerts
                        .say(format!("{from} modulates {to}, {}", modulation::depth_text(depth)));
                }
            }
            Err(e) => self.alerts.warn(e.to_string()),
        }
    }

    /// One step of an arc drag. The first picks the assignment, by the
    /// spec's order; the rest of the drag keeps it.
    pub(crate) fn drag_depth(
        &mut self,
        module: u32,
        widget: usize,
        part: kudelma_canvas::ControlPart,
        pinned: Option<kudelma_canvas::PortRef>,
        delta: f32,
    ) {
        let Some(target) = self.control_target(module, crate::surface::WidgetIndex(widget), part) else {
            return;
        };
        let (module, param) = (target.module, target.index);
        let graph = self.session.controller.graph();
        let picked = self.session.gestures.pick_depth(|| {
            let pinned = pinned.map(|p| OutputRef {
                module: ModuleId(p.module),
                port: p.index,
            });
            let selected = (self.session.selection.len() == 1)
                .then(|| self.session.selection.iter().next().map(|&id| ModuleId(id)))
                .flatten();
            match modulation::drag_target(graph, module, param, pinned, selected) {
                Ok(id) => Some(id),
                Err(why) => {
                    self.alerts.warn(why.to_string());
                    None
                }
            }
        });
        let Some(id) = picked else { return };
        let Some(a) = self.session.controller.graph().assignment(id).copied() else {
            return;
        };
        match self.change_assignment_depth(id, a.depth + delta) {
            Ok(depth) => {
                let graph = self.session.controller.graph();
                let name = self.session.scene.module(a.source.module.0).map_or_else(
                    || modulation::Names::new(graph, &self.session.hierarchy).source(a.source),
                    |tile| {
                        let label = graph
                            .node(a.source.module)
                            .and_then(|node| node.output_label(a.source.port));
                        format!("{}: {}", tile.title, label.unwrap_or("?"))
                    },
                );
                self.alerts
                    .say(format!("{name}: depth {}", modulation::depth_text(depth)));
            }
            Err(e) => self.alerts.warn(e.to_string()),
        }
        self.refresh_values();
    }
}

/// Why the range of `options` is refused, in the words of a panel's Low and
/// High where it has them, else `reason`.
fn midi_range_reason(options: &MidiMappingOptions, reason: &str) -> String {
    let inside = |end: f32| (0.0..=1.0).contains(&end);
    if !inside(options.low) || !inside(options.high) {
        "Low and High must be from 0 to 1.".to_string()
    } else if options.low >= options.high {
        "Low must be below High.".to_string()
    } else {
        reason.to_string()
    }
}

/// True when MIDI can be learned to the parameter `spec`. It cannot to a live
/// gesture (transient-params.md), or to one that changes the graph.
pub(crate) fn can_learn(spec: &kudelma_core::ParamSpec) -> bool {
    !spec.is_transient() && !spec.options.shapes_graph
}

/// The spec typed text is read with: the whole range of the parameter,
/// `full`, so a player can type past the control's own range
/// (panel-widgets.md, Typing a value). A control that reads in percent is
/// typed on in percent of its own range (panels.md, Values on the front
/// panel).
fn typing_spec<'a>(
    control: &'a kudelma_core::ParamSpec,
    full: &'a kudelma_core::ParamSpec,
) -> &'a kudelma_core::ParamSpec {
    if control.reads_as_percent() { control } else { full }
}

/// Why typed text is not a depth: the one range a depth takes.
pub(crate) const DEPTH_RANGE: &str = "a depth is from -100% to 100%";

/// What an inspector value box's typed text sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drafted {
    /// A parameter's value: `module`'s parameter `index`.
    Value {
        /// The module.
        module: u32,
        /// The parameter's index on it.
        index: usize,
    },
    /// A modulation card's depth, in percent.
    Depth(kudelma_core::AssignmentId),
}

/// Text typed into an inspector value box that is not committed yet
/// (panel-widgets.md, Typing a value). One box is open at a time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValueDraft {
    /// What it sets.
    pub of: Drafted,
    /// The text and why it is not a value yet, as the canvas field keeps it.
    pub draft: kudelma_canvas::TypedDraft,
}

impl ValueDraft {
    /// The parameter it sets, when it is a parameter's value.
    pub(crate) fn value(&self) -> Option<(u32, usize)> {
        match self.of {
            Drafted::Value { module, index } => Some((module, index)),
            Drafted::Depth(_) => None,
        }
    }

    /// The assignment whose depth it sets, when it is a depth.
    pub(crate) fn depth(&self) -> Option<kudelma_core::AssignmentId> {
        match self.of {
            Drafted::Depth(id) => Some(id),
            Drafted::Value { .. } => None,
        }
    }
}

/// The inspector value field's Escape, heard whichever widget used it. It
/// drops a draft.
pub(crate) fn value_draft_event(event: &kudelma_ui_core::Event, _used: bool) -> Option<Message> {
    use kudelma_ui_core::{Event, Key, KeyEvent};
    match event {
        Event::Key(KeyEvent::Pressed { key: Key::Escape, .. }) => {
            Some(Message::Inspector(crate::inspector::Message::ValueDraftClear))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
