//! The patch canvas as a custom element of the runtime's (ui-layer.md,
//! section 9).
//!
//! The canvas is a panel of its own, `canvas`, in a slot of the window's
//! root panel (`chrome.rs`): one custom element, whose UI ID is the
//! panel's, so its parts keep their `canvas/…` UI IDs. The runtime keeps
//! its state ([`CanvasElement`]) by that UI ID, the same at every level of
//! a nested patch, so the camera and the GPU data last through a level
//! change.
//!
//! Each call builds the canvas's model from the app ([`App::canvas_model`])
//! and hands the event to [`CanvasInput`], which knows nothing of the host.
//! The canvas needs four things a custom element does not hear on its own,
//! so the app gives them. All four run on the element's own deadline, so
//! they need no host event:
//!
//! - **A sync after every update.** The canvas follows the app: framing a
//!   new patch, a focus or centre request, the lights on screen, and the
//!   rest. The app counts its updates ([`App::updates`]); while the count
//!   moved since the element last synced, its deadline is due at once, and
//!   its tick runs the canvas's redraw. What that sends runs in the same
//!   turn and counts again, so it syncs once more, and stops when a sync
//!   sends nothing. A sync asks for a frame only when what the model shows
//!   moved ([`kudelma_canvas::DrawKey`]): the canvas's lights, meters, and
//!   traces change with no panel's, and a message that changes none of it,
//!   such as a device poll, draws nothing (ui-layer.md, section 2, rule 8).
//! - **The window losing the keys.** The runtime tells the app, not the
//!   element (`App::window_event`). The app counts each loss
//!   ([`App::unfocused`]), and the next sync tells the canvas first, so a
//!   held key or an open list lets go.
//! - **A press elsewhere in the window.** A press outside the canvas takes
//!   the keys from it, but the element hears only its own presses. So the
//!   app counts the others ([`App::pressed_outside`]), and the next sync
//!   replays one, with the pointer outside.
//! - **A shortcut the focused part left.** The element hears keys only
//!   while it or nothing has the focus, but a canvas shortcut the focused
//!   part does not use should still work. So the app queues a shortcut
//!   nothing took
//!   ([`App::canvas_keys`]), and the next sync replays it with the pointer
//!   where it is.
//!
//! All four are candidates for host events if a second app needs them
//! ("after update", "window unfocused", "pressed elsewhere", "keys left").

use crate::{App, Message};
use kudelma_canvas::{CanvasInput, CanvasModel, CanvasRenderer, FrameCache, Reaction};
use kudelma_ui::{
    AccessRequest, Custom, CustomEvent, CustomGpu, CustomKind, CustomNodes, Gpu, Layer, Moment, Out, Pass, Used,
};
use kudelma_ui_core::{Cursor, Event, IdKey, Point, PointerEvent, Rect, UiId};
use std::time::Instant;

/// The shortcut keys the canvas hears on its next sync, numbered so the
/// canvas replays each once. Only the last few are kept: the canvas syncs
/// in the turn of the key that queued one (section 9, rule 4), so more
/// never wait.
#[derive(Debug, Default)]
pub(crate) struct CanvasKeys {
    /// The number of the last key queued.
    last: u64,
    /// The latest keys, with their numbers, oldest first.
    recent: std::collections::VecDeque<(u64, kudelma_ui_core::KeyEvent)>,
}

impl CanvasKeys {
    /// The most keys kept.
    const KEPT: usize = 8;

    /// Queues `key`.
    pub(crate) fn push(&mut self, key: kudelma_ui_core::KeyEvent) {
        self.last += 1;
        if self.recent.len() == Self::KEPT {
            self.recent.pop_front();
        }
        self.recent.push_back((self.last, key));
    }

    /// The keys queued after number `seen`, in order.
    fn after(&self, seen: u64) -> impl Iterator<Item = &kudelma_ui_core::KeyEvent> {
        self.recent.iter().filter(move |(n, _)| *n > seen).map(|(_, key)| key)
    }
}

/// The canvas's kind of custom element.
pub(crate) const CANVAS: CustomKind = CustomKind::new("canvas");

/// The canvas's panel, and the UI ID of the element that fills it.
pub(crate) fn canvas_id() -> UiId {
    UiId::panel("canvas")
}

/// The focus stop `id` names, as the app keeps its copy of the focus: the
/// canvas, or the Panel pane, for any part inside it, whose focused part
/// the app follows by its own events (`a11y.focus`, the selection), else
/// `id`.
pub(crate) fn focus_stop(id: &UiId) -> UiId {
    View::of(id).map_or_else(|| id.clone(), View::id)
}

/// A canvas's state, which the runtime keeps by its view's UI ID
/// ([`View::id`]).
pub(crate) struct CanvasElement {
    /// Which view of the patch it is.
    view: View,
    /// Its input state: the camera, focus, gestures, and timing.
    input: CanvasInput,
    /// The drawing data built from the scene, rebuilt only when the scene
    /// changes (ADR-0010).
    cache: FrameCache,
    /// The canvas's renderer, made at its first prepare.
    renderer: Option<CanvasRenderer>,
    /// A second renderer for the cable dragged above the panels.
    drag: Option<CanvasRenderer>,
    /// The app's update count at its last sync, `None` before the first.
    synced: Option<u64>,
    /// What the model showed at the last sync that asked for a frame,
    /// `None` before the first.
    drawn: Option<kudelma_canvas::DrawKey>,
    /// The app's count of focus losses the canvas has been told of.
    unfocused: u64,
    /// The app's count of presses outside this view it has been told of.
    pressed_elsewhere: u64,
    /// The view had the keys at its last sync.
    had_keys: bool,
    /// The number of the last queued shortcut key it has heard.
    keys_seen: u64,
    /// The moment of the last call, from which a sync is due at once.
    last_now: Option<Instant>,
    /// The number of the canvas's last frame handed to the frame budget,
    /// so each frame's time is handed once.
    measured: Option<u64>,
    /// The modifier keys the canvas was last told of: the host gives the
    /// held keys with each moment, and the canvas hears a change as an
    /// event of its own.
    modifiers: kudelma_ui_core::Modifiers,
    /// The moment of its last tick: a deadline of its own at or before it
    /// was ticked for already. The edit group's deadline is the app's and
    /// moves only in the update after the tick (`EditGroupDue`).
    ticked: Option<Instant>,
    /// The focused part's path under the canvas's UI ID, with what it was
    /// worked out from ([`FocusKey`]). The runtime asks before every update
    /// ([`Custom::focused_inner`]), and the IDs come from the snapshot, so
    /// the answer is kept until what decides it changes.
    focused: std::cell::RefCell<Option<(FocusKey, Option<Vec<IdKey>>)>>,
}

/// What decides which canvas node has the focus, and its UI ID: the scene
/// and the level shown, the selection, the focused control, the port the
/// Outline follows, the open value field, and whether a panel covers the
/// canvas.
#[derive(Debug, Clone, PartialEq)]
struct FocusKey {
    scene: u64,
    level: u64,
    selection: Vec<u32>,
    control: Option<(u32, usize)>,
    /// The handle picked inside a focused face: its slider is the part.
    handle: Option<usize>,
    /// The cell the keys are on inside a focused step grid.
    cell: Option<kudelma_canvas::FocusedCell>,
    /// The key the keys are on inside a focused Keys widget.
    piano: Option<u8>,
    /// True on a step grid's "+" cell.
    add_step: bool,
    /// The part selected inside a focused curve.
    curve: Option<kudelma_canvas::FocusedCurve>,
    port: Option<kudelma_canvas::PortRef>,
    /// The part of a panel in Edit.
    edited: Option<UiId>,
    typed: Option<(u32, usize)>,
    covered: bool,
    /// True while icons view shows, where a part's focus is its icon's.
    icons: bool,
}

impl CanvasElement {
    /// A new canvas for `view`, or one that starts as `still` describes,
    /// for a still image of the window.
    pub(crate) fn new(app: &App, view: View) -> Self {
        let input = match app.still {
            Some(still) => CanvasInput::still(&app.view_model(view), still, app.clock.now()),
            None => CanvasInput::default(),
        };
        // The larger view opens for one widget, whose focus request stands
        // as it opens.
        let input = if view == View::Larger {
            input.taking_the_standing_focus()
        } else {
            input
        };
        Self {
            view,
            input,
            cache: FrameCache::default(),
            renderer: None,
            drag: None,
            synced: None,
            drawn: None,
            unfocused: app.unfocused,
            pressed_elsewhere: app.pressed_outside(view),
            had_keys: app.view_has_keys(view),
            keys_seen: app.canvas_keys.last,
            last_now: None,
            measured: None,
            modifiers: kudelma_ui_core::Modifiers::NONE,
            ticked: None,
            focused: std::cell::RefCell::new(None),
        }
    }

    /// What decides the focused part now ([`FocusKey`]).
    fn focus_key(&self, app: &App) -> FocusKey {
        let typed = view::typed_in(app, self, Rect::default()).map(|typed| (typed.module, typed.widget));
        FocusKey {
            scene: app.view_scene_generation(self.view),
            level: app.session.level_key,
            selection: app.view_selection(self.view).iter().copied().collect(),
            control: app.view_focus(self.view),
            handle: app.a11y.handle,
            cell: app.a11y.cell,
            piano: app.a11y.piano,
            add_step: app.a11y.on_add_step,
            curve: app.a11y.curve,
            port: app.session.outline.focus_port,
            edited: self.edited_part(app),
            typed,
            covered: !app.pointer_reaches_window(),
            icons: app.session.icons.shown,
        }
    }

    /// The item or the grip that the keys are on, in the pane while its
    /// panel is in Edit.
    fn edited_part(&self, app: &App) -> Option<UiId> {
        (self.view == View::Pane && app.panel_edited())
            .then(|| app.session.pane.edit_focus_id())
            .flatten()
    }

    /// True while the keys of the view are Edit's: the pane has them, and no
    /// press of the pointer is held, which Escape ends.
    fn edits(&self, app: &App, key: &kudelma_ui_core::KeyEvent) -> bool {
        use kudelma_ui_core::{Key, KeyEvent};
        let escape = matches!(key, KeyEvent::Pressed { key: Key::Escape, .. });
        self.view == View::Pane
            && app.panel_edited()
            && app.view_has_focus(self.view)
            && !(escape && self.input.holds_edit())
    }

    /// The focused part's UI ID: the open value field, the control with the
    /// keys, the port the Outline follows, or else the one selected tile.
    /// `None` with none of them, or with a panel over the canvas: the
    /// canvas's own node has the focus then. The Panel pane has only the
    /// first two.
    fn focused_part(&self, app: &App) -> Option<UiId> {
        let snapshot = app.ui_snapshot();
        let ids = app.a11y_widget_ids(&snapshot);
        if ids.is_covered() {
            return None;
        }
        if self.view == View::Pane && app.panel_edited() {
            return self.edited_part(app);
        }
        let typed = view::typed_in(app, self, Rect::default());
        let part = crate::a11y::tree::canvas_focus(&snapshot, &ids, typed.as_ref())
            .filter(|id| View::of(id) == Some(self.view));
        if self.view == View::Pane {
            return part;
        }
        // In icons view only the icons have nodes: a focused port, control,
        // or field is held by its module's icon, and has the focus again
        // on the way in (zoom-to-icons.md, rule 18).
        let part = match part {
            Some(id) if app.session.icons.shown => {
                let canvas = crate::a11y::tree::canvas_id();
                let module = match id.keys().get(canvas.keys().len()) {
                    Some(IdKey::Number(module)) if id.keys().len() > canvas.keys().len() + 1 => {
                        u32::try_from(*module).ok()
                    }
                    _ => None,
                };
                Some(module.map_or(id, crate::a11y::tree::tile_id))
            }
            part => part,
        };
        part.or_else(|| {
            let mut selected = app.session.selection.iter();
            match (selected.next(), selected.next()) {
                (Some(&module), None) if snapshot.tiles.iter().any(|tile| tile.id == module) => {
                    Some(crate::a11y::tree::tile_id(module))
                }
                _ => None,
            }
        })
    }

    /// Builds the canvas's frame as the window's prepare does, and drops
    /// it: the `Ui` harness draws no GPU frame, and this keeps the canvas's
    /// render counts as the window keeps them.
    #[cfg(any(test, feature = "test-ui"))]
    pub(crate) fn build_frame(&self, app: &App, bounds: kudelma_ui_core::Rect) {
        let _ = self.input.drawing(&app.view_model(self.view), bounds, &self.cache);
    }

    /// The canvas's input state, for what reads its camera, pointer, and
    /// typed field: `locate`, the snapshot, the accessibility tree, and the
    /// `Ui` harness.
    #[cfg(any(test, feature = "test-ui"))]
    pub(crate) fn input(&self) -> &CanvasInput {
        &self.input
    }

    /// The canvas's frame cache, for a test that reads what a frame built.
    #[cfg(any(test, feature = "test-ui"))]
    pub(crate) fn cache(&self) -> &FrameCache {
        &self.cache
    }

    /// Syncs the canvas with the app: tells it the window lost the keys,
    /// if it did, then runs its redraw.
    fn sync(&mut self, app: &App, model: &CanvasModel<'_>, moment: kudelma_canvas::Moment) -> Reaction {
        // What the canvas draws comes from the app: its lights, meters,
        // traces, selection, and more. A sync asks for a frame when any of
        // it moved since the last frame it asked for; the runtime composes
        // one for a burst of them, and the frame re-uploads only the data
        // whose generation moved (ADR-0010). An update that moved none of
        // it draws nothing (ui-layer.md, section 2, rule 8).
        let key = model.draw_key();
        let mut reaction = Reaction {
            redraw: self.drawn.as_ref() != Some(&key),
            ..Reaction::default()
        };
        self.drawn = Some(key);
        self.synced = Some(app.updates);
        if self.unfocused != app.unfocused {
            self.unfocused = app.unfocused;
            merge(&mut reaction, self.input.handle(model, &Event::WindowUnfocused, moment));
        }
        // A key that comes up now goes where the focus went.
        let has_keys = app.view_has_keys(self.view);
        if std::mem::replace(&mut self.had_keys, has_keys) && !has_keys {
            merge(&mut reaction, self.input.keys_left(model));
        }
        if self.pressed_elsewhere != app.pressed_outside(self.view) {
            self.pressed_elsewhere = app.pressed_outside(self.view);
            let outside = kudelma_canvas::Moment {
                pointer: None,
                ..moment
            };
            let press = Event::Pointer(PointerEvent::Pressed(kudelma_ui_core::PointerButton::Left));
            merge(&mut reaction, self.input.handle(model, &press, outside));
        }
        // The focused part left these keys, so they are the canvas's now,
        // whatever has the focus: a field would have taken its own paste.
        if self.hears_left_keys() && self.keys_seen != app.canvas_keys.last {
            let left = app.canvas_model().focus_policy(kudelma_canvas::CanvasFocusPolicy {
                text_field_keys: false,
                ..app.canvas_focus_policy()
            });
            for key in app.canvas_keys.after(self.keys_seen) {
                merge(
                    &mut reaction,
                    self.input.handle(&left, &Event::Key(key.clone()), moment),
                );
            }
            self.keys_seen = app.canvas_keys.last;
        }
        merge(&mut reaction, self.input.handle(model, &Event::Redraw, moment));
        reaction
    }

    /// True while the app changed since the last sync.
    fn behind(&self, app: &App) -> bool {
        self.synced != Some(app.updates)
            || self.unfocused != app.unfocused
            || self.pressed_elsewhere != app.pressed_outside(self.view)
            || (self.hears_left_keys() && self.keys_seen != app.canvas_keys.last)
    }

    /// True for the view that hears the shortcuts the focused part left:
    /// they act on the patch, so the Panel pane hears none of them.
    fn hears_left_keys(&self) -> bool {
        self.view == View::Canvas
    }

    /// True for an Escape the Panel pane left, which goes from the pane to
    /// the canvas (panels.md, The Panel pane, Keys and focus in Play).
    /// While MIDI learn is on, Escape ends that first.
    fn leaves_pane(&self, app: &App, event: &CustomEvent, taken: bool) -> bool {
        let escape = matches!(
            event,
            CustomEvent::Key(kudelma_ui_core::KeyEvent::Pressed {
                key: kudelma_ui_core::Key::Escape,
                modifiers,
                ..
            }) if modifiers.none()
        );
        self.view == View::Pane && escape && !taken && !app.session.learn.is_on()
    }
}

/// Adds `more` to `reaction`.
fn merge(reaction: &mut Reaction, more: Reaction) {
    reaction.events.extend(more.events);
    reaction.taken |= more.taken;
    reaction.redraw |= more.redraw;
}

/// The canvas's moment for a host moment.
fn canvas_moment(moment: &Moment) -> kudelma_canvas::Moment {
    kudelma_canvas::Moment {
        pointer: moment.pointer,
        bounds: moment.bounds,
        now: moment.now,
    }
}

impl Custom<App> for CanvasElement {
    /// Escape hides the canvas's hover text whatever has the focus, as the
    /// runtime hides a panel's (ui-layer.md, section 5, rule 11).
    fn dismiss_hint(&mut self, _app: &App) -> bool {
        self.input.dismiss_hover_text()
    }

    /// An open choice list closes on the first Escape, as an open select of
    /// the runtime's does, even while hover text shows elsewhere.
    fn closes_on_escape(&self, _app: &App) -> bool {
        self.input.list_open()
    }

    fn event(&mut self, app: &App, event: &CustomEvent, moment: &Moment, out: &mut Out<'_, Message>) -> Used {
        let model = app.view_model(self.view);
        let at = canvas_moment(moment);
        self.last_now = Some(moment.now);
        // The shell timed the canvas's last frame: with the units that
        // frame built, the frame budget learns what a unit costs
        // (ui-layer.md, section 3, rule 9).
        if let Some(frame) = moment.frame.filter(|frame| Some(frame.number) != self.measured) {
            self.measured = Some(frame.number);
            self.input.frame_measured(frame.took, self.cache.built());
        }
        // The held modifiers first, so a Shift drag is fine from its first
        // move.
        let mut reaction = Reaction::default();
        if moment.modifiers != self.modifiers {
            self.modifiers = moment.modifiers;
            let changed = Event::Key(kudelma_ui_core::KeyEvent::ModifiersChanged(moment.modifiers));
            reaction = self.input.handle(&model, &changed, at);
        }
        // Edit's keys are the app's: what one does depends on what is
        // selected and focused (panels.md, Keys in Edit).
        if let CustomEvent::Key(key) = event
            && self.edits(app, key)
            && let Some(message) = app.edit_key_message(key)
        {
            for event in reaction.events {
                out.send(self.view.message(event));
            }
            let pressed = matches!(key, kudelma_ui_core::KeyEvent::Pressed { modifiers, .. } if !modifiers.shortcut());
            out.send(Message::PanelEdit(message));
            if pressed {
                out.send(Message::InputKind { key: true });
            }
            return Used::Yes;
        }
        let mut press = false;
        let heard = match event {
            CustomEvent::Pointer(pointer) => {
                press = matches!(pointer, PointerEvent::Pressed(_));
                self.input.handle(&model, &Event::Pointer(*pointer), at)
            }
            // The pointer left the canvas: a move with the pointer where it
            // went, so the canvas clears its hover.
            CustomEvent::PointerLeft => self.input.handle(&model, &Event::Pointer(PointerEvent::Moved), at),
            CustomEvent::CaptureLost => self.input.handle(&model, &Event::Pointer(PointerEvent::Lost), at),
            CustomEvent::Key(key) => {
                let model = app.view_model(self.view).focus_policy(app.view_key_policy(self.view));
                self.input.handle(&model, &Event::Key(key.clone()), at)
            }
            CustomEvent::Placed => {
                self.ticked = Some(moment.now);
                // The sync that framed a new patch or level ran before the
                // layout that gave the canvas its size, as when opening a
                // sub-patch shows the breadcrumb, so the framing is redone
                // at the size shown.
                let mut reaction = self.input.refit(&model, at);
                merge(&mut reaction, self.sync(app, &model, at));
                reaction
            }
            CustomEvent::Deadline => {
                self.ticked = Some(moment.now);
                self.sync(app, &model, at)
            }
            // The measuring animation moves the camera, and a tile that
            // grew slides its outline. Neither sends anything.
            CustomEvent::Frame => self.input.animation_frame(&model, at),
            _ => self.input.pass(&model, at),
        };
        merge(&mut reaction, heard);
        for event in reaction.events {
            out.send(self.view.message(event));
        }
        // A key the canvas takes moves its focus or its selection by the
        // keyboard: a selected tile shows the focus ring (`:focus-visible`).
        // A command shortcut it takes, such as paste, moves no focus, so the
        // latest press still decides (visual-system.md, When each shows). A
        // pointer press clears it wherever it lands (`press_messages`).
        if reaction.taken
            && let CustomEvent::Key(kudelma_ui_core::KeyEvent::Pressed { modifiers, .. }) = event
            && !modifiers.shortcut()
        {
            out.send(Message::InputKind { key: true });
        }
        if reaction.redraw {
            out.redraw();
        }
        if self.leaves_pane(app, event, reaction.taken) {
            out.send(Message::LeavePane);
            return Used::Yes;
        }
        match (reaction.taken, press) {
            (false, _) => Used::No,
            (true, true) => Used::Capture,
            (true, false) => Used::Yes,
        }
    }

    fn cursor(&self, app: &App, moment: &Moment) -> Cursor {
        // An expose drag holds the canvas's capture wherever the pointer
        // goes, so the canvas gives the pointer over the pane too.
        // The grab hand while the held key's hint shows (panels.md,
        // Expose by drag, How a player finds it).
        let expose = app.expose_cursor().or_else(|| app.hint_cursor());
        if let Some(cursor) = expose.filter(|_| self.view == View::Canvas) {
            return cursor;
        }
        let over = moment.pointer.is_some_and(|at| moment.bounds.contains(at));
        self.input.cursor(&app.view_model(self.view), over)
    }

    /// Focuses the part at `rest`, for a focus effect that named it, as a
    /// screen reader's Focus on its node does: the app sets which control
    /// has the keys and which port is followed, so the canvas sends that,
    /// and answers whether the part is one it can focus (ui-layer.md,
    /// section 9, rule 6).
    fn focus_inner(&mut self, app: &App, rest: &[IdKey], out: &mut Out<'_, Message>) -> bool {
        let id = rest.iter().cloned().fold(self.view.id(), UiId::with);
        if !app.canvas_part_takes_focus(&id) {
            return false;
        }
        out.send(Message::FocusCanvasPart(id));
        true
    }

    /// The focused tile, control, port, or value field, as a path under the
    /// canvas's UI ID, so the tree reports the focus on that node and the
    /// app hears it (ui-layer.md, section 9, rule 6).
    fn focused_inner(&self, app: &App) -> Option<Vec<IdKey>> {
        let key = self.focus_key(app);
        if let Some((kept, path)) = self.focused.borrow().as_ref()
            && *kept == key
        {
            return path.clone();
        }
        let canvas = self.view.id();
        let path = self
            .focused_part(app)
            .map(|id| id.keys()[canvas.keys().len()..].to_vec());
        *self.focused.borrow_mut() = Some((key, path.clone()));
        path
    }

    /// The canvas marks its focused control, port, or selected tiles
    /// itself, several tiles included, so the runtime draws no ring around
    /// the whole canvas. With no part, the canvas lets the focus go
    /// (`App::canvas_takes_focus`), and a ring would show if it kept it
    /// (WCAG 2.2, SC 2.4.7).
    ///
    /// The Panel pane marks its focused control, and the runtime draws the
    /// ring around the pane when no control has the keys.
    fn draws_own_focus(&self, app: &App) -> bool {
        match self.view {
            View::Canvas => app.canvas_has_a_part(),
            View::Pane => app.view_focus(self.view).is_some() || self.edited_part(app).is_some(),
            View::Larger => app.view_focus(self.view).is_some(),
        }
    }

    fn next_deadline(&self, app: &App) -> Option<Instant> {
        let own = self
            .input
            .next_deadline(&app.view_model(self.view))
            .filter(|at| self.ticked.is_none_or(|ticked| *at > ticked));
        let sync = self.last_now.filter(|_| self.behind(app));
        [own, sync].into_iter().flatten().min()
    }

    fn animating(&self, app: &App) -> bool {
        self.input.animating(&app.view_model(self.view))
    }

    /// The tiles, their widgets and ports, the typed value field, the open
    /// choice list, and the patch map, as a screen reader is given them
    /// (`access.rs`). Built only while nodes are wanted: a screen reader listens, or a test
    /// reads the tree, so the canvas costs nothing otherwise.
    fn access(&self, app: &App, bounds: Rect, nodes: &mut CustomNodes) {
        if !app.a11y.nodes_wanted() {
            return;
        }
        let view = self.input.view(bounds);
        let typed = view::typed_in(app, self, bounds);
        let list = view::list_in(app, self, bounds);
        if self.view == View::Pane && app.panel_edited() {
            if app.pointer_reaches_window() {
                crate::pane::edit::access::edit_nodes(app, &view, nodes);
            }
            return;
        }
        let snapshot = app.ui_snapshot();
        let ids = app.a11y_canvas_ids(&snapshot, Some(view));
        let icons = app.session.icons.map.as_ref();
        access::canvas_nodes(
            self.view,
            &snapshot,
            &view,
            icons,
            typed.as_ref(),
            list.as_ref(),
            &ids,
            nodes,
        );
    }

    /// What the canvas's nodes read beyond live values, as one number:
    /// whether nodes are wanted, the generations of the scene, the patch
    /// map, and the step grids' cells, the focused cell, where the canvas
    /// looks, its open value field or choice list, and
    /// whether a panel covers it. A change builds the nodes at once. A debug build
    /// checks that nodes built with the same numbers are the same
    /// (`kudelma-ui`'s `build_custom_nodes`).
    fn access_version(&self, app: &App) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        let wanted = app.a11y.nodes_wanted();
        wanted.hash(&mut hash);
        if wanted {
            app.view_scene_generation(self.view).hash(&mut hash);
            // An app list's choices, as a chord list's that follow its cell.
            app.view_lists_generation(self.view).hash(&mut hash);
            // Controls' values and text: a knob a screen reader turns is
            // sent at once.
            app.session.values.steady_generation().hash(&mut hash);
            app.session.patch_map.generation.hash(&mut hash);
            // A step grid's cells, and the cell the keys are on with its
            // grab, which its node says.
            app.session
                .data_widgets
                .views_in(self.view)
                .generation()
                .hash(&mut hash);
            // The imported tuning a Tuning select says it plays.
            app.imported_names().hash(&mut hash);
            app.a11y
                .cell
                .map(|cell| (cell.lane, cell.step, cell.grab))
                .hash(&mut hash);
            // The part selected inside a curve, with its grab and the
            // slider a screen reader focused.
            (app.a11y.curve, app.a11y.curve_level).hash(&mut hash);
            app.map_view().is_some().hash(&mut hash);
            app.pointer_reaches_window().hash(&mut hash);
            // Whether a panel covers the widgets' nodes, and which tile the
            // larger view takes from the canvas (a11y.rs, `a11y_widget_ids`).
            matches!(
                app.input_owner(),
                crate::input_owner::InputOwner::Canvas | crate::input_owner::InputOwner::Larger
            )
            .hash(&mut hash);
            app.session
                .larger
                .shown
                .as_ref()
                .map(|shown| (shown.module, shown.widget))
                .hash(&mut hash);
            app.session.pane.edit.version().hash(&mut hash);
            // Icons view, its camera, and the map its nodes are placed by.
            let view = self.input.view(Rect::default());
            view.icons
                .map(|icons| (icons.origin.x.to_bits(), icons.origin.y.to_bits(), icons.zoom.to_bits()))
                .hash(&mut hash);
            let map = app.session.icons.map.as_ref();
            map.map(|map| (map.key, map.swaps, map.said)).hash(&mut hash);
            let camera = view.camera;
            (
                camera.origin.x.to_bits(),
                camera.origin.y.to_bits(),
                camera.zoom.to_bits(),
            )
                .hash(&mut hash);
            if let Some(typed) = view::typed_in(app, self, Rect::default()) {
                (typed.module, typed.widget, &typed.text, typed.caret, typed.anchor).hash(&mut hash);
            }
            if let Some(list) = view::list_in(app, self, Rect::default()) {
                (list.control, list.highlight, list.scroll).hash(&mut hash);
            }
        }
        hash.finish()
    }

    /// The live values the canvas's nodes show, as one number: the live
    /// generation of the panel values (a meter's reading, a light, a
    /// readout) and the scope traces' generation. These move many times a
    /// second while audio plays, so the runtime builds the nodes for them
    /// at most every 250 ms (section 7, rule 7).
    fn live_version(&self, app: &App) -> u64 {
        if !app.a11y.nodes_wanted() {
            return 0;
        }
        app.session.values.live_generation() ^ app.session.traces.generation().rotate_left(32)
    }

    /// A screen reader's request on one of the canvas's nodes: the app
    /// carries it out as the same messages a pointer or a key sends
    /// (section 7, rule 6), so it goes to the app whole, with the part's
    /// UI ID. Focus never comes here; it reaches the app as before.
    fn access_action(
        &mut self,
        _app: &App,
        rest: &[IdKey],
        request: &AccessRequest,
        out: &mut Out<'_, Message>,
    ) -> bool {
        let id = rest.iter().cloned().fold(self.view.id(), UiId::with);
        out.send(Message::A11y(crate::a11y::Event::Canvas {
            id,
            request: request.clone(),
        }));
        true
    }

    fn gpu(&self) -> Option<&dyn CustomGpu<App>> {
        Some(self)
    }

    fn gpu_mut(&mut self) -> Option<&mut dyn CustomGpu<App>> {
        Some(self)
    }
}

impl CustomGpu<App> for CanvasElement {
    fn prepare(&mut self, app: &App, gpu: &Gpu<'_>) {
        let model = app.view_model(self.view);
        let drawing = self.input.drawing(&model, gpu.bounds, &self.cache);
        let renderer = self
            .renderer
            .get_or_insert_with(|| CanvasRenderer::new(gpu.device, gpu.format));
        let target = kudelma_ui::paint::Target {
            size: gpu.bounds.size(),
            scale: gpu.target.scale,
            origin: Point::new(gpu.bounds.x, gpu.bounds.y),
            physical: gpu.target.physical,
        };
        renderer.prepare(gpu.device, gpu.queue, &drawing.frame, target);
    }

    fn draw(&self, pass: &mut Pass<'_>) {
        if let Some(renderer) = &self.renderer {
            renderer.draw(pass);
        }
    }

    /// The cable dragged from a port to the inspector or the matrix shows
    /// over the panels it is dragged to (section 9, rule 8).
    fn above(&self, app: &App) -> Option<Layer> {
        app.drag_line()
            .filter(|_| self.view == View::Canvas)
            .map(|_| Layer::Panels)
    }

    fn prepare_above(&mut self, app: &App, gpu: &Gpu<'_>) {
        let Some(line) = app.drag_line() else { return };
        let renderer = self
            .drag
            .get_or_insert_with(|| CanvasRenderer::new(gpu.device, gpu.format));
        let relative = |point: Point| Point::new(point.x / line.zoom, point.y / line.zoom);
        let style = app.canvas_model().drawn_style();
        let colour = style.signal(line.signal);
        let cable = kudelma_canvas::Cable::new(relative(line.start), relative(line.at), colour, false, style);
        renderer.prepare_cable(gpu.device, gpu.queue, cable, line.zoom, gpu.target);
    }

    fn draw_above(&self, pass: &mut Pass<'_>) {
        if let Some(drag) = &self.drag {
            drag.draw_cable(pass);
        }
    }

    fn gpu_lost(&mut self) {
        self.renderer = None;
        self.drag = None;
    }
}

/// The style the canvas draws with, which the app's own reads of the
/// canvas's geometry (where a part of a control is, for a screen reader or
/// a script) take too, so they land where the canvas draws. While there is
/// one theme it is the compiled dark one, the canvas model's default.
pub(crate) fn canvas_style() -> &'static kudelma_style::Style {
    kudelma_style::dark()
}

/// The cable an output drag shows across the window: from its port to the
/// pointer, in window logical pixels, with the canvas's zoom.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DragLine {
    pub(crate) start: Point,
    pub(crate) at: Point,
    /// The signal the dragged output carries, drawn in its colour from
    /// the style the canvas draws with.
    pub(crate) signal: kudelma_style::SignalRole,
    pub(crate) zoom: f32,
}

/// Where `view` is in the window and how it looks at its scene, read from
/// its element in this turn, or `None` before its first layout.
pub(crate) fn live_view<M>(view: View, cx: &kudelma_ui::Context<'_, M>) -> Option<kudelma_canvas::CanvasView> {
    let bounds = cx.bounds(&view.id())?;
    Some(cx.custom::<CanvasElement>(&view.id())?.input.view(bounds))
}

/// Where `view` is in the window and how it looks at its scene, read from
/// its element between turns, as a driver holds the panels.
pub(crate) fn panel_view(view: View, panels: &kudelma_ui::Panels<'_, App>) -> Option<kudelma_canvas::CanvasView> {
    let bounds = panels.bounds(&view.id())?;
    Some(panels.custom::<CanvasElement>(&view.id())?.input.view(bounds))
}

/// What the view under the pointer says it is on, and the open typed field,
/// read from the elements between turns, for the control channel's
/// snapshot. Away from the Panel pane, the view is the canvas.
pub(crate) fn panel_pointer(
    app: &App,
    panels: &kudelma_ui::Panels<'_, App>,
) -> (
    Option<kudelma_canvas::CanvasPointer>,
    Option<kudelma_canvas::CanvasTyped>,
) {
    let read = |view: View| {
        let bounds = panels.bounds(&view.id())?;
        let element = panels.custom::<CanvasElement>(&view.id())?;
        let model = app.view_model(view);
        Some((
            bounds,
            element.input.pointer(&model),
            element.input.typed_field(&model, bounds),
        ))
    };
    let canvas = read(View::Canvas);
    let pane = read(View::Pane);
    let in_pane = |at: Point| pane.as_ref().is_some_and(|(bounds, ..)| bounds.contains(at));
    let under = if panels.pointer().is_some_and(in_pane) {
        &pane
    } else {
        &canvas
    };
    let pointer = under.as_ref().map(|(_, pointer, _)| pointer.clone());
    let typed = [canvas, pane].into_iter().flatten().find_map(|(.., typed)| typed);
    (pointer, typed)
}

/// The open typed field, of the canvas or of the Panel pane, read from
/// their elements in this turn.
pub(crate) fn live_typed<M>(app: &App, cx: &kudelma_ui::Context<'_, M>) -> Option<kudelma_canvas::CanvasTyped> {
    [View::Canvas, View::Pane].into_iter().find_map(|view| {
        let bounds = cx.bounds(&view.id())?;
        cx.custom::<CanvasElement>(&view.id())?
            .input
            .typed_field(&app.view_model(view), bounds)
    })
}

/// The open choice list of the canvas or of the Panel pane, read from its
/// element in this turn. One control has the keys, so one list is open.
pub(crate) fn live_list<M>(app: &App, cx: &kudelma_ui::Context<'_, M>) -> Option<kudelma_canvas::CanvasList> {
    [View::Canvas, View::Pane].into_iter().find_map(|view| {
        let bounds = cx.bounds(&view.id())?;
        view::list_in(app, cx.custom::<CanvasElement>(&view.id())?, bounds)
    })
}

impl App {
    /// Adds the canvas's panel: one custom element, with no key of its own,
    /// so it takes the panel's UI ID, which is the same at every level.
    ///
    /// Its node is the "Patch canvas" group (`access.rs`), which names the
    /// level shown inside a sub-patch.
    pub(crate) fn canvas_panel(&self, view: &mut kudelma_ui::View) {
        let level = self
            .crumbs()
            .into_iter()
            .find(|crumb| crumb.current)
            .map(|crumb| crumb.text);
        let empty = self.level_is_new();
        view.panel_with(canvas_id(), Layer::Panels, (level, empty), |(level, empty)| {
            // A focus stop that Tab passes over: Tab reaches the canvas as
            // the window's home, and a press, a screen reader's Focus, or a
            // focus effect focuses it (ui-layer.md, section 6, rule 2).
            kudelma_ui::Element::custom(CANVAS)
                .width(kudelma_ui::Length::FILL)
                .height(kudelma_ui::Length::FILL)
                .focus_target()
                .access(canvas_access(level.as_deref(), *empty))
        });
    }

    /// The cable an output drag shows across the window, while one does.
    pub(crate) fn drag_line(&self) -> Option<DragLine> {
        let drag = self.session.gestures.assign_drag()?;
        let at = drag.at?;
        let port = self.session.scene.port(drag.from)?;
        Some(DragLine {
            start: drag.start,
            at,
            signal: port.signal,
            zoom: drag.zoom,
        })
    }

    /// The tile the keyboard focus is on: the one selected tile, while the
    /// last input that moved the focus or the selection was a key or a
    /// screen reader, the canvas holds the runtime's focus, and no port of
    /// it is followed. A control on it that has the focus takes the ring
    /// itself (one ring at a time), which the canvas sees.
    pub(crate) fn focused_tile(&self) -> Option<u32> {
        let mut selected = self.session.selection.iter();
        let (Some(&tile), None) = (selected.next(), selected.next()) else {
            return None;
        };
        let shows = self.focus_by_key && self.canvas_has_focus() && self.session.outline.focus_port.is_none();
        shows.then_some(tile)
    }

    /// The port the keys follow, whose row draws the focus ring: on the
    /// same terms as [`App::focused_tile`], the last move was by key and
    /// the canvas holds the runtime's focus (visual-system.md, Jacks).
    pub(crate) fn focused_port(&self) -> Option<kudelma_canvas::PortRef> {
        let port = self.session.outline.focus_port?;
        (self.focus_by_key && self.canvas_has_focus()).then_some(port)
    }

    /// The tile the canvas draws at Full at every zoom: the one the keyboard
    /// focus is on, or the one whose port the keys follow
    /// (`CanvasInput::full_tile`). The canvas counts one thing more, a
    /// control the pointer gave the focus, which only it knows; what asks
    /// here is a trace's size, and a size a little off changes only how many
    /// points the trace has.
    pub(crate) fn full_tile(&self) -> Option<u32> {
        self.focused_tile().or(self.focused_port().map(|port| port.module))
    }

    /// What every view's model shows: `scene`, drawn with what moves in it,
    /// and what the keys and a screen reader do there.
    pub(crate) fn base_model<'a>(
        &'a self,
        view: View,
        scene: &'a kudelma_canvas::Scene,
        policy: kudelma_canvas::CanvasFocusPolicy,
    ) -> CanvasModel<'a> {
        let (focus_key, focus) = self.a11y.focus_request(view);
        let (typed_key, typed) = self.a11y.typed_request();
        let (list_key, list) = self.a11y.list_request();
        CanvasModel::new(scene, self.view_selection(view))
            .style(self.drawn_style())
            .display_scale(self.window_scale)
            .reduced_motion(self.motion_reduced())
            .values(&self.session.values)
            .data(self.session.data_widgets.views_in(view))
            .current_cells(self.session.grid_cells.current())
            .traces(&self.session.traces)
            .newest(&self.session.face_traces)
            .frame_key(self.frame_key)
            .focus_policy(policy)
            .focus_request(focus_key, focus)
            .focus_handle(self.a11y.focus_handle)
            .focus_cell(self.a11y.focus_cell)
            .focus_piano(self.a11y.focus_piano)
            .focus_add_step(self.a11y.focus_add_step)
            .focus_curve(self.a11y.focus_curve)
            .focus_typing(self.a11y.focus_typing)
            .edit_group(self.edit_group_in(view))
            .typed_check(|module, widget, text| self.typed_check(module, widget, text))
            .report_typed(self.a11y.is_active())
            .typed_request(typed_key, typed)
            .list_request(list_key, list)
            .learn(self.session.learn.shown())
            .empty_hint(self.level_is_new().then_some(access::EMPTY_HINT))
    }

    /// True while the level shown holds nothing the player added: no
    /// modules, or only the patch's Transport, which every patch has, and
    /// an audio output. Its hint goes with the first module
    /// (visual-system.md, The empty patch). A patch that shows one module on
    /// purpose, the module view's or a module sheet's, is never new, even
    /// when its module is the Transport or an audio output.
    pub(crate) fn level_is_new(&self) -> bool {
        if self.session.one_module {
            return false;
        }
        let graph = self.session.controller.graph();
        let given = [
            kudelma_modules::transport::TRANSPORT.id,
            kudelma_modules::io::AUDIO_OUT.id,
        ];
        self.session.scene.modules().iter().all(|module| {
            graph
                .node(kudelma_core::ModuleId(module.id))
                .is_some_and(|node| given.contains(&node.descriptor.id))
        })
    }

    /// The open edit group as `view` is shown it: the one view that has the
    /// keys hears the key that ends it, and wakes at its deadline. That is
    /// the Panel pane while it has the focus, and the canvas otherwise.
    fn edit_group_in(&self, view: View) -> kudelma_canvas::EditGroupView {
        use crate::edits::ArrowGroup;
        use kudelma_canvas::EditGroupView;
        // Under an open larger view the other views hear of no group. They
        // have no keys, so each would end the group on its next turn, and a
        // screen reader's repeated Increment would be many undo steps.
        if self.session.larger.shown.is_some() && view != View::Larger {
            return EditGroupView::Closed;
        }
        // A step grid's click waits for a second press, and a drag's wait
        // for room for the moment the status line says so. The pointer, not
        // the keys, made it, so the view that drew the grid wakes for it
        // whichever view has the keys; waking both does no harm.
        if let Some(due) = self.grid_group_due() {
            return EditGroupView::Open { due };
        }
        // Only the view with the keys hears the key that ends the group:
        // the Panel pane or the larger view while it has the focus, else
        // the canvas.
        let holder = [View::Pane, View::Larger]
            .into_iter()
            .find(|view| self.view_has_focus(*view))
            .unwrap_or(View::Canvas);
        if view != holder {
            return EditGroupView::Closed;
        }
        // Quick presses of an arrow on a panel that is arranged wait as
        // those on the canvas do.
        if view == View::Pane
            && let Some(due) = self.arrow_presses_due()
        {
            return EditGroupView::Open { due };
        }
        match self.session.edits.arrow_group() {
            // A screen reader's group waits as a released arrow group
            // does, so the canvas is shown both as an open group: it
            // wakes once at the deadline, and reports the key or
            // pointer press that ends the group sooner. Nothing wakes
            // while no group is open.
            ArrowGroup::Closed => match self.session.edits.reader_group().due() {
                Some(due) => EditGroupView::Open { due },
                None => EditGroupView::Closed,
            },
            ArrowGroup::Held => EditGroupView::Held,
            ArrowGroup::Released { due } => EditGroupView::Open { due },
        }
    }

    /// The Panel pane's model: the panel of the level shown, alone.
    pub(crate) fn pane_model(&self) -> CanvasModel<'_> {
        self.base_model(View::Pane, &self.session.pane.scene, self.pane_focus_policy())
            .level(self.session.level_key, None)
            .panel_zoom(self.pane_zoom())
            .panel_edit(self.session.pane.edit.marks())
    }

    /// The canvas's model: what it shows now, built from the app's state.
    pub(crate) fn canvas_model(&self) -> CanvasModel<'_> {
        let mut model = self
            .base_model(View::Canvas, &self.session.scene, self.canvas_focus_policy())
            .focused_tile(self.focused_tile())
            .focused_port(self.focused_port())
            .window_drag_line(self.session.gestures.assign_drag().is_some())
            .activity(
                self.session
                    .carrying
                    .iter()
                    .map(|output| (output.module.0, output.port)),
            )
            .level(
                self.session.level_key,
                self.session.cameras.get(&self.session.level).copied(),
            )
            .browser_key(self.browser_key)
            .matrix_line(self.matrix_line())
            .overview(self.map_view())
            .centre_request(self.session.outline.centre.0, self.session.outline.centre.1)
            .grown_request(self.session.growth.shown.0, self.session.growth.shown.1)
            .expose_tip(self.pane_open.then_some(crate::pane::edit::expose::EXPOSE_TIP))
            .expose_check(|module, widgets| self.shows_expose_tip(module, widgets))
            .animate(self.animating)
            .icons(self.session.icons.map.as_ref());
        if let Some(still) = self.still {
            model = model.still(still);
        }
        if let Some(opening) = crate::module_view::opening_at(self.opening, &self.session.level) {
            model = model.opening(opening);
        }
        model
    }
}

pub(crate) mod access;
pub(crate) mod icons;
mod view;

pub(crate) use access::{canvas_access, canvas_nodes};
pub(crate) use view::{PressedOutside, View};

#[cfg(test)]
mod tests;
