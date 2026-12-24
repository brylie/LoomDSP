//! What a press on a step grid does to the pattern (panel-widgets.md, Step
//! grid, Pointer; undo.md, Gestures). The canvas reports the cell and the
//! edit; this file applies it to the newest pattern, sends that pattern to
//! the engine, and keeps it while the engine's queue has no room.
//!
//! A pointer drag changes the pattern on every move, but sends it once per
//! frame, after the frame is drawn. Anything else is sent at once. The
//! press's undo step is the [`ClickGroup`]'s: it holds the step through the
//! double-click window and while a value waits.
//!
//! The newest pattern is sent through [`App::edit_unsettled`], the one edit
//! that does not settle the grid first: every other edit runs the settle
//! hub, which sends what waits, or ends a held step, before it begins.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use crate::App;
use crate::alerts::Cause;
use crate::edits::{ClickEvent, ClickGroup, GridCell};
use kudelma_canvas::{GridAttribute, GridEdit};
use kudelma_core::{DataKind, KudelmaError, LaneKind, ModuleId, Pattern, RawData, SlotData, Step, WidgetKind};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// What the status line and the larger view say of a keys grid with every
/// note off (panel-widgets.md, Step grid, Layouts, Keys).
pub(crate) const NO_NOTES: &str = "No notes in the scale.";

/// What the status line says while a value waits for room in the engine's
/// queue: a pattern, or a commit of the graph.
pub(crate) const ENGINE_BUSY: &str = "The audio engine is busy. Your change is waiting.";

/// What the status line says when a pattern that waited is given up.
pub(crate) const NOT_MADE: &str = "The last pattern change was not made. The audio engine was too busy.";

/// How long a refusal lasts during a drag before the status line says so,
/// so a refusal of one frame does not flash it.
pub(crate) const LIVE_BUSY_AFTER: Duration = Duration::from_millis(250);

/// The pattern or curve slot a press edits, and its newest value.
#[derive(Debug, Clone)]
pub(crate) struct Unsent {
    /// The module whose slot it is: the slot's part, for a grid drawn on a
    /// slot's tile.
    pub(crate) module: ModuleId,
    /// The slot's index.
    pub(crate) slot: usize,
    /// The newest pattern or curve, as its widget draws it: the slot's
    /// default when the value is the slot at its default.
    pub(crate) drawn: SlotData,
    /// What is sent: the pattern, or after Escape the slot as the press
    /// found it.
    pub(crate) value: SlotData,
    /// The slot's text from a newer build after the send: `None` removes
    /// it, as an edit does; Escape gives back what the press found.
    pub(crate) raw: Option<RawData>,
    /// When the engine's queue first had no room for it, and its drain
    /// count then. A retry waits until the count moves.
    pub(crate) refused: Option<(u64, Instant)>,
}

impl Unsent {
    /// The edited pattern `pattern` of `module`'s slot `slot`.
    pub(crate) fn edit(module: ModuleId, slot: usize, pattern: Arc<Pattern>) -> Self {
        Self::of(module, slot, SlotData::Pattern(pattern))
    }

    /// The edited pattern or curve `data` of `module`'s slot `slot`.
    pub(crate) fn of(module: ModuleId, slot: usize, data: SlotData) -> Self {
        Self {
            module,
            slot,
            value: data.clone(),
            drawn: data,
            raw: None,
            refused: None,
        }
    }
}

/// The slot as the press found it, which Escape brings back.
#[derive(Debug, Clone)]
pub(crate) struct Start {
    /// The module whose slot it is.
    module: ModuleId,
    /// The slot's index.
    slot: usize,
    /// What the slot held.
    data: SlotData,
    /// The slot's text from a newer build, if it had one.
    raw: Option<RawData>,
}

/// What the slot of a grid that shows one of several sets held, before an
/// undo or a redo.
#[derive(Debug, Clone)]
pub(crate) struct SetPattern {
    /// The module.
    module: ModuleId,
    /// The tile that draws the grid.
    tile: u32,
    /// The grid's index in its panel's widgets.
    widget: usize,
    /// The slot's pattern.
    pattern: Arc<Pattern>,
}

/// A step grid's edit in progress. It lives in the patch session, so New
/// and Open drop it with the patch.
#[derive(Debug, Clone, Default)]
pub(crate) struct GridSend {
    /// The newest pattern while it is not in the engine.
    pub(crate) unsent: Option<Unsent>,
    /// The slot as the press found it, while the pointer is down.
    start: Option<Start>,
    /// True once a send after the next frame is asked for.
    frame_asked: bool,
    /// What the status line says over the cell under the pointer, as the
    /// canvas last reported it (panel-widgets.md, Step grid, Status line).
    pub(crate) hint: Option<&'static str>,
}

impl GridSend {
    /// True while a pattern waits for room in the engine's queue.
    pub(crate) fn waiting(&self) -> bool {
        self.unsent.as_ref().is_some_and(|unsent| unsent.refused.is_some())
    }

    /// The drain count a waiting pattern needs moved before it is tried
    /// again, for the wake that watches it.
    pub(crate) fn waits_since(&self) -> Option<u64> {
        self.unsent.as_ref()?.refused.map(|(before, _)| before)
    }

    /// The newest pattern or curve, of whichever slot, while the engine
    /// does not have it: what its widget draws.
    pub(crate) fn newest_any(&self) -> crate::data_widgets::Newest<'_> {
        self.unsent
            .as_ref()
            .map(|unsent| (unsent.module, unsent.slot, &unsent.drawn))
    }

    /// The newest pattern of `module`'s slot `slot`, if one is not in the
    /// engine yet: what the grid draws.
    pub(crate) fn newest(&self, module: ModuleId, slot: usize) -> Option<&Arc<Pattern>> {
        match &self
            .unsent
            .as_ref()
            .filter(|unsent| unsent.module == module && unsent.slot == slot)?
            .drawn
        {
            SlotData::Pattern(pattern) => Some(pattern),
            _ => None,
        }
    }

    /// The newest curve of `module`'s slot `slot`, if one is not in the
    /// engine yet: what the curve draws.
    pub(crate) fn newest_curve(&self, module: ModuleId, slot: usize) -> Option<&Arc<kudelma_core::Curve>> {
        match &self
            .unsent
            .as_ref()
            .filter(|unsent| unsent.module == module && unsent.slot == slot)?
            .drawn
        {
            SlotData::Curve(curve) => Some(curve),
            _ => None,
        }
    }
}

/// The pattern `edit`, made while the grid showed `shows`, makes of
/// `pattern`, or `None` when it changes nothing. `default` is the slot's
/// played default, which a reset brings the shown part of a step back to:
/// its gate and value in the Value view, or else the attribute alone
/// (panel-widgets.md, Step grid, Step attributes). On `bars`, a value in the
/// edit is a bar's height, and the pattern gets its plain gain.
pub(crate) fn edited(
    pattern: &Pattern,
    default: &Pattern,
    edit: &GridEdit,
    shows: GridAttribute,
    bars: bool,
) -> Option<Pattern> {
    let level = |value: f32| if bars { kudelma_canvas::bar_gain(value) } else { value };
    let reset = |lane: usize, step: usize| (step, reset(pattern.step(lane, step), default.step(lane, step), shows));
    let (lane, changes): (usize, Vec<(usize, Step)>) = match edit {
        GridEdit::Set { lane, steps, on } => (
            *lane,
            steps
                .clone()
                .map(|step| (step, set_on(pattern.step(*lane, step), shows, *on)))
                .collect(),
        ),
        GridEdit::Value { lane, step, value } => (
            *lane,
            vec![(*step, set_value(pattern.step(*lane, *step), shows, level(*value)))],
        ),
        GridEdit::Draw { lane, from, to } => (*lane, drawn(pattern, *lane, *from, *to, shows, level)),
        GridEdit::Reset { lane, step } => (*lane, vec![reset(*lane, *step)]),
        GridEdit::ResetAll { lane } => (*lane, (0..Pattern::MAX_STEPS).map(|step| reset(*lane, step)).collect()),
    };
    let changes: Vec<(usize, Step)> = changes
        .into_iter()
        .filter(|&(step, value)| pattern.step(lane, step) != value)
        .collect();
    if changes.is_empty() {
        return None;
    }
    pattern.with_steps(lane, &changes)
}

/// The step `now` with the part its view `shows` brought back to that of
/// `to`, its default.
fn reset(now: Step, to: Step, shows: GridAttribute) -> Step {
    match shows {
        GridAttribute::Value => Step {
            on: to.on,
            value: to.value,
            ..now
        },
        GridAttribute::Chance => Step {
            chance: to.chance,
            ..now
        },
        GridAttribute::Repeat => Step {
            repeat: to.repeat,
            ..now
        },
        GridAttribute::Accent => Step {
            accent: to.accent,
            ..now
        },
    }
}

/// `step` with the gate of the Value view, or the accent of the Accent
/// view, set to `on`: the gate lane of each view.
fn set_on(step: Step, shows: GridAttribute, on: bool) -> Step {
    match shows {
        GridAttribute::Accent => Step { accent: on, ..step },
        _ => Step { on, ..step },
    }
}

/// `step` with the value its view shows set from `value`, from 0 to 1:
/// the value, the chance, or the repeat at its nearest stop.
fn set_value(step: Step, shows: GridAttribute, value: f32) -> Step {
    let value = value.clamp(0.0, 1.0);
    match shows {
        GridAttribute::Chance => Step { chance: value, ..step },
        GridAttribute::Repeat => Step {
            repeat: kudelma_canvas::repeat_of(value),
            ..step
        },
        GridAttribute::Accent => Step {
            accent: value >= 0.5,
            ..step
        },
        GridAttribute::Value => Step { value, ..step },
    }
}

/// The steps an Alt-draw from `from` to `to` passes, each step and value
/// on a straight line between the two, so a fast move leaves no gap. The
/// value is the one the view `shows`, and `level` turns it into what the
/// step holds, after the line, so a line on bars is straight to the eye.
fn drawn(
    pattern: &Pattern,
    lane: usize,
    from: (usize, f32),
    to: (usize, f32),
    shows: GridAttribute,
    level: impl Fn(f32) -> f32,
) -> Vec<(usize, Step)> {
    let (first, last) = (from.0.min(to.0), from.0.max(to.0));
    (first..=last)
        .map(|step| {
            let value = if from.0 == to.0 {
                to.1
            } else {
                let along = (step as f32 - from.0 as f32) / (to.0 as f32 - from.0 as f32);
                from.1 + (to.1 - from.1) * along
            };
            (step, set_value(pattern.step(lane, step), shows, level(value)))
        })
        .collect()
}

impl App {
    /// The module and pattern slot the step grid `widget` drawn on `tile`
    /// edits: a slot's part, for a grid on a slot's tile.
    fn grid_slot(&self, tile: u32, widget: usize) -> Option<(ModuleId, usize)> {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let node = self.session.controller.graph().node(module)?;
        let d = node.descriptor;
        let slot = d
            .panel
            .widgets
            .get(widget)?
            .data_slot()
            .and_then(|name| d.data_index(name))?;
        matches!(d.data[slot].kind, DataKind::Pattern(_)).then_some((module, slot))
    }

    /// True when the step grid `widget` on `tile` is in the bars layout.
    pub(crate) fn grid_is_bars(&self, tile: u32, widget: usize) -> bool {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let node = self.session.controller.graph().node(module);
        let kind = node.and_then(|node| Some(node.descriptor.panel.widgets.get(widget)?.kind));
        matches!(kind, Some(WidgetKind::Grid { spec }) if matches!(spec.layout, kudelma_core::GridLayout::Bars { .. }))
    }

    /// The step grid `widget` on `tile` as `view` draws it, with the levels
    /// its bars sound at, for a screen reader and the readout.
    pub(crate) fn grid_cells(
        &self,
        view: crate::canvas::View,
        tile: u32,
        widget: usize,
    ) -> crate::a11y::tree::GridCells {
        crate::a11y::tree::GridCells {
            sounding: self.session.values.grid_sounding(tile, widget).map(<[f32]>::to_vec),
            ..self.session.data_widgets.cells_in(view, tile, widget)
        }
    }

    /// Scrolls the step grid `widget` on `tile` to show step `first` first,
    /// as the canvas, the Panel pane, or a screen reader asks: all its
    /// lanes together, no farther than its last step. A cell menu on a
    /// cell the scroll takes out of view closes with no edit, as when its
    /// cell goes (panel-widgets.md, Step grid, Scrolling).
    pub(crate) fn scroll_grid(&mut self, tile: u32, widget: usize, first: usize) {
        if !self.session.data_widgets.scroll(tile, widget, first) {
            return;
        }
        let shown = self.session.data_widgets.in_view(tile, widget);
        let menu = self.overlays.tile_menu().map(|(at, _)| at) == Some(tile)
            && self.overlays.tile_menu_widget() == Some(widget);
        if let (true, Some((_, step))) = (menu, self.overlays.tile_menu_cell())
            && !shown.contains(&step)
        {
            self.overlays.close_tile_menu();
        }
    }

    /// What lane `lane` of the step grid `widget` on `tile` holds.
    pub(crate) fn grid_lane_kind(&self, tile: u32, widget: usize, lane: usize) -> Option<LaneKind> {
        let (module, slot) = self.grid_slot(tile, widget)?;
        let lane = self.session.data_widgets.slot_lane(tile, widget, lane);
        let node = self.session.controller.graph().node(module)?;
        match node.descriptor.data[slot].kind {
            DataKind::Pattern(pattern) => pattern.lanes.get(lane).copied(),
            _ => None,
        }
    }

    /// The pattern of `module`'s slot `slot` as the grid shows it: the
    /// newest one, or the slot's own, or the default it plays when it holds
    /// none. Also the default, which a reset reads.
    fn grid_pattern(&self, module: ModuleId, slot: usize) -> Option<(Arc<Pattern>, Arc<Pattern>)> {
        let node = self.session.controller.graph().node(module)?;
        let pattern_of = |data: SlotData| match data {
            SlotData::Pattern(pattern) => Some(pattern),
            _ => None,
        };
        // A slot whose default is empty plays an empty pattern.
        let default = pattern_of(SlotData::played_default(&node.descriptor.data[slot]))
            .unwrap_or_else(|| Arc::new(Pattern::empty()));
        let pattern = match self.session.grid.newest(module, slot) {
            Some(newest) => newest.clone(),
            None => node
                .data(slot)
                .cloned()
                .and_then(pattern_of)
                .unwrap_or_else(|| default.clone()),
        };
        Some((pattern, default))
    }

    /// What `module`'s slot `slot` plays at its default: what Escape puts
    /// back when the press found the slot holding nothing.
    fn slot_default(&self, module: ModuleId, slot: usize) -> Option<SlotData> {
        let node = self.session.controller.graph().node(module)?;
        Some(match SlotData::played_default(&node.descriptor.data[slot]) {
            SlotData::Empty => match node.descriptor.data[slot].kind {
                DataKind::Curve(_) => SlotData::Curve(Arc::new(kudelma_core::Curve::straight())),
                _ => SlotData::Pattern(Arc::new(Pattern::empty())),
            },
            data => data,
        })
    }

    /// Applies an event to the step grid's click group: ends or opens the
    /// gesture as the group says, then keeps the group's new state. A step
    /// ends only after its last value is sent, so the step records it.
    pub(crate) fn click_event(&mut self, event: ClickEvent) {
        let (next, effect) = self.session.edits.click_group().on(event);
        if effect.starts() {
            // The hub ends a step still held, and anything else open, so the
            // new step holds this press alone.
            self.close_slider_gesture();
            self.session.edits.start_gesture();
            self.begin_edit();
        }
        if effect.ends() {
            self.end_gesture();
        }
        self.session.edits.set_click_group(next);
    }

    /// A press on a step grid's cell: its step starts, or joins the
    /// click before it.
    pub(crate) fn grid_press(&mut self, cell: GridCell, again: bool) {
        let slot = self.grid_slot(cell.tile, cell.widget);
        self.press_slot(cell, again, slot);
        // The press keeps the lane it began on, whatever becomes active.
        if self.session.data_widgets.hold_lane(cell.tile, cell.widget, again) {
            self.refresh_grids();
        }
    }

    /// A press on the data widget at `cell`, which edits `found`, the
    /// module and the slot: its step starts, or joins the click before it,
    /// and the slot as the press finds it is kept, for Escape.
    pub(crate) fn press_slot(&mut self, cell: GridCell, again: bool, found: Option<(ModuleId, usize)>) {
        // An arrow key still held in another view has a step of its own.
        self.arrow_event(crate::edits::ArrowEvent::End);
        self.click_event(ClickEvent::Press { cell, again });
        let Some((module, slot)) = found else {
            return;
        };
        let node = self.session.controller.graph().node(module);
        let data = node.and_then(|node| node.data(slot)).cloned();
        let name = node.map(|node| node.descriptor.data[slot].name);
        let raw = node.zip(name).and_then(|(node, name)| node.raw_data.get(name).cloned());
        // A press that joins a click whose pattern still waits finds that
        // pattern, which the cells show, so Escape brings back the click:
        // the slot differs from it, so it is sent again.
        let waiting = self
            .session
            .grid
            .unsent
            .as_ref()
            .filter(|unsent| (unsent.module, unsent.slot) == (module, slot));
        self.session.grid.start = match waiting {
            Some(unsent) => Some(Start {
                module,
                slot,
                data: unsent.value.clone(),
                raw: unsent.raw.clone(),
            }),
            None => data.map(|data| Start {
                module,
                slot,
                data,
                raw,
            }),
        };
    }

    /// An edit of a step grid's pattern. One made while the pointer moves
    /// is sent after the next frame; any other is sent at once.
    pub(crate) fn grid_edit(&mut self, tile: u32, widget: usize, edit: &GridEdit, moving: bool, shows: GridAttribute) {
        let Some((module, slot)) = self.grid_slot(tile, widget) else {
            return;
        };
        // Delete on a chord cell that chord lists edit clears it, so it
        // continues the chord before it (p2-modules.md, The chord picker).
        if let GridEdit::Reset { lane, step } = *edit
            && self.chord_grid_slot(module, widget).is_some()
        {
            self.clear_chord_cell(tile, widget, lane, step);
            return;
        }
        // An edit outside any step, as a menu item makes, is a step of its
        // own: a press and a release with no window. One inside another
        // group's step, a held key's, is part of that step, and a value
        // that waits there is tried again as that step ends.
        let bare = !self.session.edits.gesture_open();
        if bare {
            let (lane, step) = match edit {
                GridEdit::Set { lane, steps, .. } => (*lane, *steps.start()),
                GridEdit::Value { lane, step, .. } | GridEdit::Reset { lane, step } => (*lane, *step),
                GridEdit::Draw { lane, from, .. } => (*lane, from.0),
                GridEdit::ResetAll { lane } => (*lane, 0),
            };
            let cell = GridCell {
                tile,
                widget,
                lane,
                step,
            };
            self.click_event(ClickEvent::Press { cell, again: false });
        }
        // The canvas counts the lanes it draws; the slot may hold more.
        let lane = self.session.data_widgets.slot_lane(tile, widget, edit.lane());
        let bars = self.grid_is_bars(tile, widget);
        if let Some((pattern, default)) = self.grid_pattern(module, slot)
            && let Some(next) = edited(&pattern, &default, &edit.in_lane(lane), shows, bars)
        {
            let had_notes = !self.session.data_widgets.no_notes(tile, widget);
            self.put_unsent(module, slot, SlotData::Pattern(Arc::new(next)), moving);
            if had_notes && self.session.data_widgets.no_notes(tile, widget) {
                self.say_no_notes(module, widget);
            }
        }
        if bare {
            let waiting = self.session.grid.waiting();
            self.click_event(ClickEvent::Release { hold: None, waiting });
            self.refresh_engine_busy();
        }
    }

    /// Makes `data` the newest value of `module`'s slot `slot`, which its
    /// widget draws at once, and sends it: after the next frame for a move
    /// of a drag, at once for anything else. A refusal the value before it
    /// met stays, so the wait is timed from the first.
    pub(crate) fn put_unsent(&mut self, module: ModuleId, slot: usize, data: SlotData, moving: bool) {
        let refused = self.session.grid.unsent.as_ref().and_then(|unsent| unsent.refused);
        self.set_unsent(Some(Unsent {
            refused,
            ..Unsent::of(module, slot, data)
        }));
        if moving {
            if !self.session.grid.frame_asked {
                self.session.grid.frame_asked = true;
                self.effect(kudelma_ui::Effects::after_draw(crate::Message::SendGrid));
            }
        } else {
            self.send_grid();
        }
    }

    /// The press on a step grid let go: the newest pattern is sent, and
    /// the step stays open for the double-click window after a click.
    pub(crate) fn grid_release(&mut self, moved: bool, hold_for: Duration) {
        self.session.grid.start = None;
        self.send_grid();
        self.let_lane_go();
        let hold = (!moved).then(|| self.clock.now() + hold_for);
        let waiting = self.session.grid.waiting();
        self.click_event(ClickEvent::Release { hold, waiting });
        // A value that waits says so at once once the pointer is up.
        self.refresh_engine_busy();
    }

    /// Sets the pattern that waits to be sent, or clears it, and gives the
    /// step grids and the chord lists what they show now, so a pattern
    /// given up or put back is never left drawn or offered. Returns the one
    /// it replaced. Every change of `unsent` goes through here.
    pub(crate) fn set_unsent(&mut self, unsent: Option<Unsent>) -> Option<Unsent> {
        let old = std::mem::replace(&mut self.session.grid.unsent, unsent);
        self.refresh_grids();
        self.fill_chord_lists();
        old
    }

    /// Gives the step grids the patterns they show now: the newest one at
    /// once, before the engine has it.
    pub(crate) fn refresh_grids(&mut self) {
        let session = &mut self.session;
        session.data_widgets.refresh(
            &session.controller,
            &session.hierarchy,
            session.grid.newest_any(),
            &session.lights,
        );
        self.refresh_sounding();
        self.refresh_drawn_waves();
    }

    /// The pattern a stroke draws now and the engine does not have yet.
    pub(crate) fn newest_pattern(&self) -> Option<(ModuleId, usize, Arc<Pattern>)> {
        match self.session.grid.newest_any()? {
            (module, slot, SlotData::Pattern(pattern)) => Some((module, slot, Arc::clone(pattern))),
            _ => None,
        }
    }

    /// Draws again each wave made from a pattern, so it moves with the bars
    /// during a stroke (module-faces.md, The Additive's picture).
    fn refresh_drawn_waves(&mut self) {
        let (reduced, now) = (self.motion_reduced(), self.clock.now());
        let readings = self.face_readings();
        let session = &mut self.session;
        let mut source = session
            .held_positions
            .source(&session.controller, reduced, self.generation, now);
        crate::scene::update_drawn_waves(
            &mut session.values,
            &session.controller,
            &session.hierarchy,
            &readings,
            &mut source,
        );
    }

    /// Works out the level each bar of every bars grid sounds at now, after
    /// its levels or a parameter changed. An assignment's moves come with
    /// the live dots ([`App::update_live_values`]).
    pub(crate) fn refresh_sounding(&mut self) {
        let (reduced, now) = (self.motion_reduced(), self.clock.now());
        let session = &mut self.session;
        let mut source = session
            .held_positions
            .source(&session.controller, reduced, self.generation, now);
        crate::scene::update_sounding(
            &mut session.values,
            &session.controller,
            &session.hierarchy,
            crate::scene::LiveScope::All,
            session.data_widgets.views(),
            &mut source,
        );
    }

    /// Escape during a press on a step grid: the slot goes back to what the
    /// press found, and the step records nothing.
    pub(crate) fn grid_cancel(&mut self) {
        if let Some(start) = self.session.grid.start.take() {
            let refused = self.set_unsent(None).and_then(|unsent| unsent.refused);
            let node = self.session.controller.graph().node(start.module);
            let name = node.map(|node| node.descriptor.data[start.slot].name);
            let unchanged = node.zip(name).is_some_and(|(node, name)| {
                node.data(start.slot) == Some(&start.data) && node.raw_data.get(name) == start.raw.as_ref()
            });
            // Nothing reached the patch, so nothing goes back.
            if !unchanged && let Some(default) = self.slot_default(start.module, start.slot) {
                let drawn = match &start.data {
                    data @ (SlotData::Pattern(_) | SlotData::Curve(_)) => data.clone(),
                    _ => default,
                };
                self.set_unsent(Some(Unsent {
                    module: start.module,
                    slot: start.slot,
                    drawn,
                    value: start.data,
                    raw: start.raw,
                    refused,
                }));
                self.send_grid();
            }
            self.refresh_engine_busy();
        }
        self.let_lane_go();
        let waiting = self.session.grid.waiting();
        self.click_event(ClickEvent::Release { hold: None, waiting });
    }

    /// Lets go of the lane a press kept, and draws the active one.
    fn let_lane_go(&mut self) {
        if self.session.data_widgets.let_lane_go() {
            self.refresh_grids();
        }
    }

    /// The patterns of every grid that shows one of several sets, for
    /// [`Self::hidden_set_changed`] to compare with after an undo or a redo.
    pub(crate) fn set_patterns(&self) -> Vec<SetPattern> {
        let mut patterns = Vec::new();
        for (id, node) in self.session.controller.graph().nodes() {
            let tile = crate::surface::drawn_tile(&self.session.hierarchy, id.0);
            for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
                let WidgetKind::Grid { spec } = w.kind else { continue };
                if spec.one_of.is_some()
                    && let Some((_, slot)) = self.grid_slot(tile, widget)
                    && let Some((pattern, _)) = self.grid_pattern(id, slot)
                {
                    patterns.push(SetPattern {
                        module: id,
                        tile,
                        widget,
                        pattern,
                    });
                }
            }
        }
        patterns
    }

    /// The name of the one set that differs from `before` while its grid
    /// shows another, "Scale 2". Nothing on the screen moves then, so the
    /// status line has to say which one an undo changed. `None` when the
    /// shown set changed, or more than one did.
    pub(crate) fn hidden_set_changed(&self, before: &[SetPattern]) -> Option<String> {
        let mut changed = self.set_patterns().into_iter().flat_map(|now| {
            let old = (before.iter())
                .find(|old| (old.module, old.widget) == (now.module, now.widget))
                .map(|old| old.pattern.clone());
            (0..Pattern::MAX_LANES)
                .filter(|&lane| {
                    (old.as_ref()).is_some_and(|old| {
                        (0..Pattern::MAX_STEPS).any(|step| old.step(lane, step) != now.pattern.step(lane, step))
                    })
                })
                .map(|lane| (now.module, now.tile, now.widget, lane))
                .collect::<Vec<_>>()
        });
        let (module, tile, widget, lane) = changed.next()?;
        if changed.next().is_some() || self.session.data_widgets.slot_lane(tile, widget, 0) == lane {
            return None;
        }
        let d = self.session.controller.graph().node(module)?.descriptor;
        let WidgetKind::Grid { spec } = d.panel.widgets.get(widget)?.kind else {
            return None;
        };
        Some(format!("{} {}", spec.lanes.get(lane)?.label, lane + 1))
    }

    /// Says what `module` does now that the last note of the set its grid
    /// `widget` shows went off, once, as it goes: nothing turns a note on
    /// again but the player (panel-widgets.md, Step grid, Layouts, Keys).
    fn say_no_notes(&mut self, module: ModuleId, widget: usize) {
        let node = self.session.controller.graph().node(module);
        let Some(WidgetKind::Grid { spec }) = node.map(|node| node.descriptor.panel.widgets[widget].kind) else {
            return;
        };
        if !spec.empty.is_empty() {
            self.alerts.announce(format!("{NO_NOTES} {}", spec.empty));
        }
    }

    /// Each change that gives `module`'s slot `slot` the value `data`: the
    /// module's and each stack copy's, which read one allocation.
    pub(crate) fn data_changes(
        &self,
        module: ModuleId,
        slot: usize,
        data: &SlotData,
    ) -> Vec<(ModuleId, usize, SlotData)> {
        let copies = self.session.hierarchy.copies_of(module);
        std::iter::once(module)
            .chain(copies.iter().map(|&(id, _)| id))
            .map(|id| (id, slot, data.clone()))
            .collect()
    }

    /// Sets or removes the text from a newer build that `module`'s slot
    /// `slot` keeps, in each stack copy too.
    fn set_raw_entry(&mut self, module: ModuleId, slot: usize, raw: Option<RawData>) {
        let Some(name) = self
            .session
            .controller
            .graph()
            .node(module)
            .map(|node| node.descriptor.data[slot].name)
        else {
            return;
        };
        let copies = self.session.hierarchy.copies_of(module);
        for id in std::iter::once(module).chain(copies.iter().map(|&(id, _)| id)) {
            let Some(node) = self.session.controller.graph().node(id) else {
                continue;
            };
            let mut entries = node.raw_data.clone();
            let changed = match &raw {
                Some(raw) => entries.insert(name.to_string(), raw.clone()).as_ref() != Some(raw),
                None => entries.remove(name).is_some(),
            };
            if changed {
                let _ = self.session.controller.set_raw_data(id, entries);
            }
        }
    }

    /// Sends the newest pattern to the engine, inside the step that is
    /// open. Its slot's text from a newer build goes with the send, only
    /// when the send works. When the queue has no room it waits; any other
    /// error gives it up.
    pub(crate) fn send_grid(&mut self) {
        self.session.grid.frame_asked = false;
        let Some(unsent) = self.session.grid.unsent.clone() else {
            return;
        };
        let before = self.command_drains();
        let changes = self.data_changes(unsent.module, unsent.slot, &unsent.value);
        let mut result = Ok(());
        self.edit_unsettled(|app| {
            result = app.session.controller.set_data_all(changes);
            if result.is_ok() {
                app.set_raw_entry(unsent.module, unsent.slot, unsent.raw.clone());
            }
        });
        match result {
            Ok(()) => {
                self.set_unsent(None);
                // A step held only by this value can end now.
                if unsent.refused.is_some() {
                    self.click_event(ClickEvent::Sent);
                }
            }
            Err(KudelmaError::QueueFull) => {
                if let Some(waiting) = &mut self.session.grid.unsent {
                    let since = waiting.refused.map_or(self.clock.now(), |(_, since)| since);
                    waiting.refused = Some((before, since));
                }
            }
            Err(error) => {
                self.set_unsent(None);
                self.alerts.warn(error.to_string());
                // Nothing is left to wait for, so a step held only by this
                // value ends too.
                if unsent.refused.is_some() {
                    self.click_event(ClickEvent::Sent);
                }
            }
        }
        self.refresh_engine_busy();
    }

    /// Sends what a step grid's press left before another action runs, the
    /// settle the hub starts with. While the pointer is down, the newest
    /// pattern is sent if the queue has room, and the step stays open, so
    /// the rest of the drag is part of it. A held step is tried once more,
    /// and then ends: a pattern that still finds no room is given up.
    pub(crate) fn settle_grid(&mut self) {
        match self.session.edits.click_group() {
            ClickGroup::Closed => {}
            ClickGroup::Pressed { .. } => self.send_grid(),
            ClickGroup::Held { .. } => {
                self.settle_grid_value();
                self.click_event(ClickEvent::Close);
            }
        }
    }

    /// Tries again what waits for room in the engine's queue: the graph's
    /// commit and a step grid's pattern, each only once the engine has
    /// drained commands since it was refused.
    pub(crate) fn retry_waiting_sends(&mut self) {
        self.retry_staged_commit();
        if let Some(before) = self.session.grid.waits_since()
            && self.command_drains() != before
        {
            self.send_grid();
        }
    }

    /// When a step grid's press next needs a wake: the end of a click's
    /// double-click window, or, during a drag whose pattern waits, the
    /// moment the status line says so.
    pub(crate) fn grid_group_due(&self) -> Option<Instant> {
        match self.session.edits.click_group() {
            held @ ClickGroup::Held { .. } => held.due(),
            ClickGroup::Pressed { .. } => {
                let (_, since) = self.session.grid.unsent.as_ref()?.refused?;
                let shown = self.alerts.kept().iter().any(|kept| kept.cause == Cause::EngineBusy);
                (!shown).then_some(since + LIVE_BUSY_AFTER)
            }
            ClickGroup::Closed => None,
        }
    }

    /// A new engine took the old one's place: a step grid's pattern that
    /// waited is tried on it at once, and the busy line says what waits
    /// now. The graph went with the new engine, so a commit waits no more.
    pub(crate) fn grid_after_swap(&mut self) {
        if self.session.grid.unsent.is_some() {
            self.send_grid();
        }
        self.refresh_engine_busy();
    }

    /// The drain count a wait for room is waiting to see move, if anything
    /// waits: the graph's commit or a step grid's pattern. One wake serves
    /// both, and [`App::retry_waiting_sends`] tries each.
    pub(crate) fn waits_for_room(&self) -> Option<u64> {
        self.session
            .retry_commit
            .map(|retry| retry.before)
            .or(self.session.grid.waits_since())
    }

    /// True when something waits for room and the engine has drained
    /// commands since it was refused, so a retry may find room.
    pub(crate) fn room_may_be_free(&self) -> bool {
        let drains = self.command_drains();
        let commit = self.session.retry_commit.is_some_and(|retry| retry.before != drains);
        let grid = self.session.grid.waits_since().is_some_and(|before| before != drains);
        commit || grid
    }

    /// Sends a step grid's value that waits, once, before the step it is
    /// part of ends, so the step records it; a value that still finds no
    /// room is given up and said. Called as any step ends.
    pub(crate) fn settle_grid_value(&mut self) {
        if self.session.grid.unsent.is_none() {
            return;
        }
        self.send_grid();
        if self.set_unsent(None).is_some() {
            self.alerts.announce(NOT_MADE);
            self.refresh_engine_busy();
        }
    }

    /// Shows or clears the one line that says the engine is busy: shown
    /// while the graph's commit or a step grid's pattern waits for room,
    /// cleared when neither does. During a drag it shows once the wait has
    /// lasted [`LIVE_BUSY_AFTER`].
    pub(crate) fn refresh_engine_busy(&mut self) {
        let grid_waits = self
            .session
            .grid
            .unsent
            .as_ref()
            .and_then(|unsent| unsent.refused)
            .is_some_and(|(_, since)| {
                let pressed = matches!(self.session.edits.click_group(), ClickGroup::Pressed { .. });
                !pressed || self.clock.now().saturating_duration_since(since) >= LIVE_BUSY_AFTER
            });
        if self.session.retry_commit.is_some() || grid_waits {
            let shown = self.alerts.kept().iter().any(|kept| kept.cause == Cause::EngineBusy);
            if !shown {
                self.alerts.warn_kept(Cause::EngineBusy, ENGINE_BUSY);
            }
        } else {
            self.alerts.clear(Cause::EngineBusy);
        }
    }
}
