//! What the pointer is over, and the hover text drawn for it.

use super::*;
use crate::data_view::LaneForm;
use crate::scene::PanelView;

/// What hover text says and where: its title, its other lines, the value
/// line, and its target's place on the canvas.
pub(crate) type HoverContent<'a> = (Cow<'a, str>, &'a HoverText, Option<Cow<'a, str>>, Rect);

impl PanelView {
    /// The settings handle `handle` of face `widget` moves, each twin once,
    /// with its name as its knob says it. A box in a strip draws no label,
    /// so its handle takes the parameter's own.
    fn handle_names(&self, widget: usize, handle: usize) -> Vec<(usize, &str)> {
        let face = self.widgets.get(widget).and_then(|w| w.face());
        let axes = face
            .and_then(|face| face.handles.get(handle))
            .map(|h| h.axes.as_slice());
        let mut names: Vec<(usize, &str)> = Vec::new();
        for axis in axes.unwrap_or_default() {
            let Some(twin) = self.widgets.get(axis.twin) else {
                continue;
            };
            if names.iter().all(|(named, _)| *named != axis.twin) {
                let title = twin.hover_title();
                names.push((axis.twin, if title.is_empty() { &axis.label } else { title }));
            }
        }
        names
    }

    /// The hover title of handle `handle` of face `widget`: its parameter's
    /// name, "Feedback", or both of them, "X and Y", so two handles that
    /// meet are told apart; the word "handle" is in its spoken role
    /// (module-faces.md, Handles that overlap).
    pub fn handle_title(&self, widget: usize, handle: usize) -> Option<String> {
        let names = self.handle_names(widget, handle);
        (!names.is_empty()).then(|| joined_title(&names))
    }
}

/// The names joined as a title: "X and Y".
fn joined_title(names: &[(usize, &str)]) -> String {
    let names: Vec<&str> = names.iter().map(|(_, name)| *name).collect();
    names.join(" and ")
}

impl CanvasModel<'_> {
    /// Updates hover text after an event (panels.md, Labels and hover
    /// text). It asks for a frame only when the text appears or hides, so
    /// it never draws while nothing changes. When waiting text is due is
    /// reported by [`CanvasInput::next_deadline`]. While the pointer keeps
    /// the text, its move leaves the hover where it was
    /// ([`CanvasModel::keeps_hover_text`]), so the target here stays the
    /// text's own.
    pub(super) fn sync_hover_text(&self, state: &mut CanvasInput, now: Instant, out: &mut Reaction) {
        let choice = self.hover_choice(state);
        let mut changed = state.hover_text.rest(choice.map(|(target, _)| target), now);
        if let Some((_, from_pointer)) = choice {
            state.hover_text.set_from_pointer(from_pointer);
        }
        // Text that comes due asks for a frame, whatever woke the canvas: a
        // redraw is the host's sync with the app, not a frame being drawn,
        // so an idle patch would never show it otherwise.
        changed |= state.hover_text.tick(now);
        if changed {
            out.redraw();
        }
    }

    /// True when a pointer move to `pointer`, in the host's logical pixels,
    /// keeps the shown hover text, by the runtime's rule for panels
    /// (ui-layer.md, section 5, rule 11; WCAG 2.2, SC 1.4.13): the canvas
    /// is idle, the text was shown for the pointer, and the pointer is in
    /// the canvas's view, on the text's box, on its target, or on the strip
    /// between them. Such a move leaves the hover, the ring, and the cursor
    /// on the text's target, as the runtime's `keeps_hint` does. A press
    /// or the wheel there still finds what is under the pointer.
    pub(super) fn keeps_hover_text(&self, state: &CanvasInput, pointer: Option<Point>, bounds: Rect) -> bool {
        let view = self.panel_view(bounds);
        let Some(at) = pointer.filter(|at| view.contains(*at)) else {
            return false;
        };
        self.is_idle(state)
            && state
                .hover_text
                .shown()
                .and_then(|shown| self.hover_anchor(state, shown, view))
                .is_some_and(|anchor| state.hover_text.keeps(at, anchor))
    }

    /// True when hover text may show: no overlay is open and no gesture
    /// runs.
    fn is_idle(&self, state: &CanvasInput) -> bool {
        !state.focus.has_overlay() && matches!(state.interaction, Interaction::Idle)
    }

    /// Where the hover text's target is now, in the host's logical pixels,
    /// on a canvas whose view is at `view`: the anchor painting places the
    /// box by. `None` when the target is gone.
    pub(super) fn hover_anchor(&self, state: &CanvasInput, target: HoverTarget, view: Rect) -> Option<Rect> {
        let (_, _, _, world) = self.hover_content(state, target)?;
        Some(anchor_on_screen(state, world, view))
    }

    /// What hover text would be about now: the port or control under the
    /// pointer, or else the control focused with Tab. Right after a Tab
    /// press, the focused control comes first, until the pointer moves.
    /// Nothing during a drag.
    #[cfg(test)]
    pub(super) fn hover_target(&self, state: &CanvasInput) -> Option<HoverTarget> {
        self.hover_choice(state).map(|(target, _)| target)
    }

    /// The hover target, as [`CanvasModel::hover_target`] chooses it, and
    /// true when the pointer chose it, false when keyboard focus did.
    pub(super) fn hover_choice(&self, state: &CanvasInput) -> Option<(HoverTarget, bool)> {
        if !self.is_idle(state) {
            return None;
        }
        let focused = state.focus.tab_control().and_then(|(module, widget)| {
            let selected = self.selection.len() == 1 && self.selection.contains(&module);
            if !selected {
                return None;
            }
            // Inside a step grid, the focused cell's text shows, with its
            // lane's whole name (panel-widgets.md, Step grid, Lane names).
            if let Some(cell) = state.focus.grid_cell() {
                return Some(HoverTarget::Cell(module, widget, cell.lane, cell.step));
            }
            if state.focus.on_add_step() {
                return Some(HoverTarget::AddStep(module, widget));
            }
            // On rule squares, the focused square's text shows.
            if self.is_cases(module, widget) {
                let place = usize::from(self.roving_key(state, module, widget));
                return Some(HoverTarget::Cell(module, widget, 0, place));
            }
            let grid = matches!(self.widget_kind(module, widget), Some(WidgetViewKind::Grid(_)));
            (self.is_control(module, widget) || grid && self.has_hover_text(state, module, widget))
                .then_some(HoverTarget::Control(module, widget))
        });
        let by_focus = focused.map(|target| (target, false));
        if state.focus_first && focused.is_some() {
            return by_focus;
        }
        self.pointer_target(state).map(|target| (target, true)).or(by_focus)
    }

    /// The port, control, or other part under the pointer that has hover
    /// text, if any.
    fn pointer_target(&self, state: &CanvasInput) -> Option<HoverTarget> {
        // The resize grip, where a press would take it: the same test as
        // the press and the cursor, so a control in the grip's corner keeps
        // its own hover text.
        if let Some(tile) = state.cursor.and_then(|world| self.resize_at(state, world)) {
            return Some(HoverTarget::Grip(tile.id));
        }
        match state.hover {
            // A port in hit range wins over a label under the pointer, even
            // another port's label. That port has the hover ring, and a
            // press starts a cable from it, so the hover text must name it
            // too.
            Some(Hit::Port(port)) => Some(HoverTarget::Port(port)),
            Some(Hit::Handle { module, widget, handle }) => Some(HoverTarget::Handle(module, widget, handle)),
            // A crossing grid's cell has its crossing's text; between cells
            // there is none.
            Some(Hit::Widget { module, widget }) if self.crossings_of(module, widget).is_some() => {
                let (view, _) = self.crossings_of(module, widget)?;
                let cell = self.crossing_under(module, widget, state.cursor?)?;
                let (row, column) = view.place(cell);
                Some(HoverTarget::Cell(module, widget, row, column))
            }
            Some(Hit::Widget { module, widget }) if self.is_cases(module, widget) => {
                let place = self.case_under(module, widget, state.cursor?)?;
                Some(HoverTarget::Cell(module, widget, 0, place))
            }
            Some(Hit::Widget { module, widget }) if self.is_control(module, widget) => {
                // Each edge of an XY pad has its parameter's hover text.
                let second = state
                    .cursor
                    .is_some_and(|world| self.drop_part(module, widget, world) == ControlPart::Second);
                Some(if second {
                    HoverTarget::Second(module, widget)
                } else {
                    HoverTarget::Control(module, widget)
                })
            }
            // A light or meter belongs to the tile for presses, so the hit
            // is the module. Its hover text still shows. A port's label, or
            // the bar standing in for it, hovers like the port (panels.md,
            // Hover text).
            Some(Hit::Module(id)) => state.cursor.and_then(|world| {
                // A light or meter is not drawn at the header-and-jacks
                // step, but on the focused tile, so it shows no hover
                // text there, as it takes no press (handle.rs).
                let under = self
                    .scene
                    .module(id)
                    .filter(|_| self.steps(state).of(id) != Detail::HeaderAndJacks)
                    .and_then(|m| m.display_at(world));
                let display = under
                    .filter(|&widget| self.has_hover_text(state, id, widget))
                    .map(|widget| HoverTarget::Control(id, widget));
                // The header names the module's family (ADR-0029).
                let title = self
                    .scene
                    .module(id)
                    .filter(|m| world.y < m.bounds().y + HEADER)
                    .map(|_| HoverTarget::Title(id));
                // Text is drawn above every tile, so a port label that
                // shows over this tile's header hovers before the title.
                tile_text::port_label_at(self.scene, self.style, world)
                    .map(HoverTarget::Port)
                    .or(display)
                    .or(title)
            }),
            // A curve takes the pointer ahead of its tile, and has its own
            // text, its summary in its axis words. A port label painted over
            // it hovers as the port.
            Some(Hit::Curve { module, widget, .. }) => state
                .cursor
                .and_then(|world| tile_text::port_label_at(self.scene, self.style, world).map(HoverTarget::Port))
                .or(Some(HoverTarget::Control(module, widget))),
            // A step grid takes the pointer ahead of its tile. A lane's name
            // in its column gives the whole name, which the column may cut;
            // a cell gives what it holds; the scroll bar's thumb gives its
            // own text; elsewhere the grid has its own text. A port label
            // painted over it hovers as the port.
            Some(Hit::Grid { module, widget, .. }) => state.cursor.and_then(|world| {
                let label = tile_text::port_label_at(self.scene, self.style, world).map(HoverTarget::Port);
                let tile = self.scene.module(module);
                let name = tile.and_then(|m| {
                    let WidgetViewKind::Grid(view) = &m.panel.widgets.get(widget)?.kind else {
                        return None;
                    };
                    view.name_at(m.widget_bounds(widget)?.position(), world)
                });
                let parts = self.grid_parts(module, widget);
                // The hit was found before the lane's length may have
                // moved, so the cell is found again in what the grid draws
                // now.
                let cell = parts.and_then(|(view, origin, data)| view.cell_at(origin, data, world));
                let thumb = || {
                    (self.bar_part_at(module, widget, world) == Some(crate::data_view::BarPart::Thumb))
                        .then_some(HoverTarget::Thumb(module, widget))
                };
                let part = match cell {
                    Some((lane, step)) => Some(HoverTarget::Cell(module, widget, lane, step)),
                    None if self.adds_at(module, widget, world) => Some(HoverTarget::AddStep(module, widget)),
                    None => name
                        .map(|(lane, block)| HoverTarget::Lane(module, widget, lane, block))
                        .or_else(thumb),
                };
                let own = self
                    .has_hover_text(state, module, widget)
                    .then_some(HoverTarget::Control(module, widget));
                label.or(part).or(own)
            }),
            _ => None,
        }
    }

    /// True for controls, and for lights and meters with a description
    /// (port-and-parameter-text.md, Display values).
    pub(super) fn has_hover_text(&self, state: &CanvasInput, module: u32, widget: usize) -> bool {
        self.scene
            .module(module)
            .and_then(|m| m.panel.widgets.get(widget))
            .is_some_and(|w| {
                w.is_control()
                    || matches!(w.kind, WidgetViewKind::Curve(_) | WidgetViewKind::PortMeter { .. })
                    || !w.hover.description.is_empty()
                    || (self.reduced_motion && w.is_snapshot())
                    || state.is_simplified(module, widget)
            })
    }

    /// The pinned output, while its badge shows. A pin on an output that
    /// lost its last assignment, or whose module is gone, counts as none:
    /// it draws nothing, so it must not take Escape or pick an arc drag.
    pub(super) fn pin(&self, state: &CanvasInput) -> Option<PortRef> {
        state
            .pinned
            .filter(|p| self.scene.badge_bounds(p.module, p.index).is_some())
    }

    /// The cursor for the pointer resting over the canvas with no gesture.
    /// The ring of a modulated knob reaches a little past the knob's cell,
    /// so it is checked first, as `press` does: there a press drags depth,
    /// and the cursor says so (modulation.md, Arc drag).
    pub(super) fn hover_interaction(&self, state: &CanvasInput) -> Cursor {
        if state.cursor.is_some_and(|point| self.resize_at(state, point).is_some()) {
            return Cursor::ResizeDiagonal;
        }
        let on_range = state
            .hover
            .zip(state.cursor)
            .and_then(|(hit, world)| self.depth_drag_at(state, &hit, world));
        if let Some((module, widget, part)) = on_range {
            if matches!(self.widget_kind(module, widget), Some(WidgetViewKind::XyPad { .. })) {
                return drag_cursor(&ValueDrag::xy_axis(
                    self.scene
                        .module(module)
                        .and_then(|m| m.widget_bounds(widget))
                        .map_or(Rect::default(), |rect| xy_area(rect, self.style)),
                    part,
                    state.camera.zoom,
                ));
            }
            return drag_cursor(&self.value_drag(module, widget, state.camera.zoom));
        }
        match state.hover {
            Some(Hit::Port(_) | Hit::Badge(_)) => Cursor::Pointer,
            Some(Hit::Handle { module, widget, handle }) => self.handle_cursor(module, widget, handle),
            // A curve's point moves every way, a segment bends up and down,
            // a marker's flag moves across, and empty space in it moves the
            // tile.
            Some(Hit::Curve {
                module, widget, part, ..
            }) => match part {
                // A click selects a pinned end, and a drag does nothing.
                crate::input::CurvePart::Point(point) => {
                    let pinned = self
                        .curve_parts(module, widget)
                        .is_some_and(|(_, _, data)| data.is_pinned(point));
                    [Cursor::Crosshair, Cursor::Pointer][usize::from(pinned)]
                }
                crate::input::CurvePart::Flag(_) => Cursor::ResizeHorizontal,
                // A click selects a jump or a flat section, and a drag does
                // nothing.
                crate::input::CurvePart::Segment(section) => {
                    let bends = self
                        .curve_parts(module, widget)
                        .is_some_and(|(_, _, data)| data.bends_at(section));
                    [Cursor::Pointer, Cursor::ResizeVertical][usize::from(bends)]
                }
                crate::input::CurvePart::Space if !self.is_panel() => Cursor::Grab,
                crate::input::CurvePart::Space => Cursor::default(),
                crate::input::CurvePart::Expand => Cursor::Pointer,
            },
            Some(Hit::Widget { module, widget }) => match self.widget_kind(module, widget) {
                Some(WidgetViewKind::XyPad { .. }) => Cursor::Crosshair,
                Some(WidgetViewKind::Range { .. }) => drag_cursor(&self.value_drag(module, widget, state.camera.zoom)),
                Some(kind) if kind.is_one_number() => drag_cursor(&self.value_drag(module, widget, state.camera.zoom)),
                _ => Cursor::Pointer,
            },
            // A grid's expand mark is a button, and so is its "+" cell.
            Some(Hit::Grid {
                module,
                widget,
                cell: None,
            }) if (state.cursor)
                .is_some_and(|world| self.expands_at(module, widget, world) || self.adds_at(module, widget, world)) =>
            {
                Cursor::Pointer
            }
            Some(Hit::Module(_)) if !self.is_panel() => Cursor::Grab,
            _ => Cursor::default(),
        }
    }

    /// The module tile under the cursor, if any (not counting its ports).
    pub(super) fn hovered_module(state: &CanvasInput) -> Option<u32> {
        match state.hover? {
            Hit::Module(id) => Some(id),
            _ => None,
        }
    }

    /// The port under the cursor, if any.
    pub(super) fn hovered_port(state: &CanvasInput) -> Option<PortRef> {
        match state.hover? {
            Hit::Port(port) => Some(port),
            _ => None,
        }
    }

    /// The cable under the cursor, if any.
    pub(super) fn hovered_cable(state: &CanvasInput) -> Option<usize> {
        match state.hover? {
            Hit::Cable(index) => Some(index),
            _ => None,
        }
    }

    /// The mapping of one value of a widget that binds two, in learn mode.
    pub(super) fn part_label(&self, module: u32, widget: usize, part: ControlPart) -> Option<&str> {
        self.learn?.part_labels.get(&(module, widget, part)).map(String::as_str)
    }

    /// The hover text of a face's handle: the names and the values of the
    /// settings it moves (module-faces.md, A handle is a hit target).
    fn handle_hover_content(&self, id: u32, widget: usize, handle: usize) -> Option<HoverContent<'_>> {
        let module = self.scene.module(id)?;
        let mut names = module.panel.handle_names(widget, handle);
        // A setting that shows on no control now is not one the
        // handle moves.
        if names.iter().any(|(twin, _)| self.twin_shown(id, *twin)) {
            names.retain(|(twin, _)| self.twin_shown(id, *twin));
        }
        let (_, layout, face_value) = self.face_parts(id, widget)?;
        let place = *face_value.handles.get(handle)?;
        // The face's readout for the handle where it has one, so a
        // held time says where it is held, as the readout does
        // (module-faces.md, The taps face, The handles); else the
        // twin's own text. A label two readouts share names
        // neither, so the twin's text it is.
        let value = |twin: usize| {
            let label = &module.panel.widgets.get(twin)?.label;
            let mut named = face_value.readouts.iter().filter(|(name, _)| name == label);
            let readout = match (named.next(), named.next()) {
                (Some((_, words)), None) => Some(words.clone()),
                _ => None,
            };
            readout
                .or_else(|| self.values.and_then(|v| v.get(id, twin)).map(|v| v.text.clone()))
                .filter(|text| !text.is_empty())
        };
        let (hover, words) = match names.as_slice() {
            [] => return None,
            [(twin, _)] => (&module.panel.widgets.get(*twin)?.hover, value(*twin)),
            // Two settings: both values by name. Each knob's own
            // hover text describes it.
            names => {
                let said: Vec<String> = names
                    .iter()
                    .filter_map(|(twin, name)| Some(format!("{name} {}", value(*twin)?)))
                    .collect();
                (&crate::hover::GRIP_HOVER, (!said.is_empty()).then(|| said.join(", ")))
            }
        };
        Some((
            joined_title(&names).into(),
            hover,
            words.map(Cow::from),
            layout.handle_rect(place),
        ))
    }

    /// The label, hover text, value line, and anchor of a hover target. A
    /// widget that draws no label has its title in the label's place.
    /// Lights and meters have a value line: their current value, which the
    /// app writes as the widget's text (port-and-parameter-text.md, Display
    /// values). A control's value shows on the control itself, and its line
    /// says only that the value is past its range (panels.md, Values on the
    /// front panel).
    pub(crate) fn hover_content(&self, state: &CanvasInput, target: HoverTarget) -> Option<HoverContent<'_>> {
        match target {
            HoverTarget::Port(port) => {
                let view = self.scene.port(port)?;
                let at = self.scene.port_position(port)?;
                // The jack's size is layout, from the one definition.
                let (width, height) = kudelma_style::DARK.jack_size(view.shape);
                let marker = Rect::new(
                    Point::new(at.x - width * 0.5, at.y - height * 0.5),
                    Size::new(width, height),
                );
                // An output's hover text goes above its badge too, so it
                // does not cover the count (#249).
                let anchor = match port
                    .output
                    .then(|| self.scene.badge_bounds(port.module, port.index))
                    .flatten()
                {
                    Some(badge) => marker.union(badge),
                    None => marker,
                };
                Some((view.label.as_str().into(), &view.hover, None, anchor))
            }
            HoverTarget::Second(id, widget) => {
                let module = self.scene.module(id)?;
                let view = module.panel.widgets.get(widget)?;
                let part = &view.kind.parts()?[1];
                let value = self.part_label(id, widget, ControlPart::Second).map(Cow::from);
                Some((
                    part.label.as_str().into(),
                    &part.hover,
                    value,
                    module.widget_bounds(widget)?,
                ))
            }
            HoverTarget::Control(id, widget) => {
                let module = self.scene.module(id)?;
                let view = module.panel.widgets.get(widget)?;
                if let Some(parts) = view.kind.parts() {
                    let value = self.part_label(id, widget, ControlPart::Main).map(Cow::from);
                    return Some((
                        parts[0].label.as_str().into(),
                        &parts[0].hover,
                        value,
                        module.widget_bounds(widget)?,
                    ));
                }
                if self
                    .traces
                    .and_then(|traces| traces.get(id, widget))
                    .is_some_and(|trace| trace.invalid)
                {
                    return Some((
                        view.hover_title().into(),
                        &view.hover,
                        Some(crate::Trace::INVALID_LABEL.into()),
                        module.widget_bounds(widget)?,
                    ));
                }
                // A still snapshot says why it is still (module-faces.md,
                // Reduced motion, The age label says why).
                if self.reduced_motion && view.is_snapshot() {
                    return Some((
                        view.hover_title().into(),
                        &view.hover,
                        Some(crate::Trace::REDUCED_MOTION.into()),
                        module.widget_bounds(widget)?,
                    ));
                }
                // A face the frame budget stepped down says so (rule 5).
                if state.is_simplified(id, widget) {
                    return Some((
                        view.hover_title().into(),
                        &view.hover,
                        Some(crate::SIMPLIFIED_WHY.into()),
                        module.widget_bounds(widget)?,
                    ));
                }
                // A read-only app list says why it is not used, as its value
                // line (panel-widgets.md, App list).
                if let Some(why) = view.app_list().and_then(|list| list.inert) {
                    return Some((
                        view.hover_title().into(),
                        &view.hover,
                        Some(why.into()),
                        module.widget_bounds(widget)?,
                    ));
                }
                // A toggle a cable decides over says which cable, as its
                // value line (panel-widgets.md, A toggle a cable drives).
                let shown = self.values.and_then(|values| values.get(id, widget));
                if let Some(why) = shown.and_then(|shown| shown.driven.as_deref()) {
                    return Some((
                        view.hover_title().into(),
                        &view.hover,
                        Some(why.into()),
                        module.widget_bounds(widget)?,
                    ));
                }
                // A curve says what its node says: its summary, then its
                // points when there are few (panel-widgets.md, Curve).
                if matches!(view.kind, WidgetViewKind::Curve(_)) {
                    let words = self.data.and_then(|data| data.curve(id, widget));
                    // On a section's line or handle it says what a drag does,
                    // on a flag which marker it is, since its word may not
                    // show, and on a pinned end how to unpin it.
                    let words = self
                        .bend_words(state, id, widget)
                        .or_else(|| self.marker_words(state, id, widget))
                        .or_else(|| self.pinned_words(state, id, widget))
                        .map(Cow::from)
                        .or(words.map(|data| Cow::from(data.words.as_str())));
                    return Some((
                        view.hover_title().into(),
                        &view.hover,
                        words,
                        module.widget_bounds(widget)?,
                    ));
                }
                let shown = self.values.and_then(|values| values.get(id, widget));
                // A two-way box says what a click does, as its value line:
                // "Seconds. Click for Notes." (panel-widgets.md, Two-way box).
                if let Some((now, other)) = view.kind.two_way_names(shown.map_or(0.0, |shown| shown.position)) {
                    let words = Cow::from(format!("{now}. Click for {other}."));
                    return Some((
                        view.hover_title().into(),
                        &view.hover,
                        Some(words),
                        module.widget_bounds(widget)?,
                    ));
                }
                let value = shown.filter(|shown| !shown.text.is_empty()).and_then(|shown| {
                    let text = shown.text.as_str();
                    match shown.beyond {
                        Some(beyond) => Some(Cow::from(beyond.sentence(text))),
                        // A control shows its value on itself, so its hover
                        // text says it only when its words add to it.
                        None if view.is_control() => shown.words.as_deref().map(Cow::from),
                        None => Some(Cow::from(text)),
                    }
                });
                Some((
                    view.hover_title().into(),
                    &view.hover,
                    value,
                    module.widget_bounds(widget)?,
                ))
            }
            HoverTarget::Handle(id, widget, handle) => self.handle_hover_content(id, widget, handle),
            HoverTarget::Title(id) => {
                let module = self.scene.module(id)?;
                let tile = module.bounds();
                let header = Rect::new(tile.position(), Size::new(tile.width, HEADER));
                Some((module.title.as_str().into(), &module.hover, None, header))
            }
            HoverTarget::Lane(id, widget, lane, block) => {
                let module = self.scene.module(id)?;
                let view = module.panel.widgets.get(widget)?;
                let WidgetViewKind::Grid(grid) = &view.kind else {
                    return None;
                };
                let origin = module.widget_bounds(widget)?.position();
                Some((
                    grid.lanes.get(lane)?.label.as_str().into(),
                    &view.hover,
                    None,
                    grid.name_rect(origin, lane, block),
                ))
            }
            HoverTarget::Cell(id, widget, row, column) if self.crossings_of(id, widget).is_some() => {
                let (title, hover, value, place) = self.crossing_hover(id, widget, row, column)?;
                Some((title.into(), hover, value, place))
            }
            HoverTarget::Cell(id, widget, _, place) if self.is_cases(id, widget) => self.case_hover(id, widget, place),
            HoverTarget::Cell(id, widget, lane, step) => self.cell_hover(id, widget, lane, step),
            HoverTarget::Grip(id) => {
                let grip = crate::scene::grip_target(self.scene.module(id)?)?;
                Some((crate::hover::GRIP_TEXT.into(), &crate::hover::GRIP_HOVER, None, grip))
            }
            HoverTarget::Thumb(id, widget) => {
                let (view, place, data) = self.grid_parts(id, widget)?;
                let scroll = &self.style.chrome.scroll;
                let parts = view.bar_parts(place, data, scroll.width, scroll.min_thumb)?;
                // Its one line; the grip's empty lines serve it too.
                Some((
                    data.unit.thumb_hover().into(),
                    &crate::hover::GRIP_HOVER,
                    None,
                    parts.thumb,
                ))
            }
            HoverTarget::AddStep(id, widget) => {
                let place = self.add_step_at(id, widget)?;
                Some((crate::hover::ADD_STEP.into(), &crate::hover::GRIP_HOVER, None, place))
            }
        }
    }

    /// True for a bar that stands under the wave it makes. Its hover text
    /// goes below it, so the player sees the wave change (panel-widgets.md,
    /// The bars layout, Words).
    pub(super) fn shows_wave_above(&self, target: HoverTarget) -> bool {
        let HoverTarget::Cell(id, widget, _, _) = target else {
            return false;
        };
        self.grid_parts(id, widget).is_some_and(|(view, _, _)| view.under_face)
    }

    /// A step grid cell's hover text: its lane's whole name, and what the
    /// cell holds, as its step and the lane's length, or as its note.
    fn cell_hover(&self, id: u32, widget: usize, lane: usize, step: usize) -> Option<HoverContent<'_>> {
        let (view, origin, data) = self.grid_parts(id, widget)?;
        let hover = &self.scene.module(id)?.panel.widgets.get(widget)?.hover;
        let lane_view = view.lanes.get(lane)?;
        let cells = data.lanes.get(lane)?;
        let cell = cells.get(step)?;
        let value = if data.is_bars() {
            let sounding = self.values.and_then(|values| values.grid_sounding(id, widget));
            crate::bar_says(data, sounding, step)
        } else {
            super::cell_value_text(cell.value)
        };
        let gate = if cell.on { "on" } else { "off" };
        // An attribute view says the attribute; the Value view says
        // what the cell holds.
        let holds = match (data.shows.words(lane_view.form, *cell), lane_view.form) {
            (Some(words), _) => words,
            (None, LaneForm::Gates) => gate.to_owned(),
            (None, LaneForm::Values) => value,
            (None, LaneForm::Both) => format!("{gate}, {value}"),
            (None, LaneForm::Chords) => data
                .chords
                .get(lane)
                .and_then(|chords| chords.get(step)?.clone())
                .unwrap_or_else(|| "no chord".to_owned()),
        };
        // A note says its name, and that it is the root.
        let words = if let Some(notes) = &data.notes {
            let name = notes.names.get(step).map_or("", String::as_str);
            if notes.root == Some(step) {
                format!("{name}, {holds}, {}", crate::ROOT_WORD)
            } else {
                format!("{name}, {holds}")
            }
        } else {
            format!(
                "{} {} of {}, {holds}",
                data.unit.one_first(),
                data.number(step),
                data.drawn(lane)
            )
        };
        Some((
            data.lane_name(&lane_view.label).into(),
            hover,
            Some(Cow::from(words)),
            view.cell_rect(origin, lane, step),
        ))
    }
}

/// The place of `world`, a hover target's rectangle on the canvas, in the
/// host's logical pixels on a canvas whose view is at `view`: what the
/// hover text's box is placed by and what the pointer keeps it by.
pub(super) fn anchor_on_screen(state: &CanvasInput, world: Rect, view: Rect) -> Rect {
    let corner = state.camera.to_screen(world.position());
    Rect::new(
        Point::new(view.x + corner.x, view.y + corner.y),
        world.size() * state.camera.zoom,
    )
}
