//! What to draw on top of the GPU scene: the overlay of outlines, drag feedback, and modulation lines, as plain shapes.

use super::*;

pub(super) mod marks;
pub(super) mod playing;
mod pointed;
mod position;
mod selected;
mod sounding;

/// The resize grip's mark, the box its two strokes fill, in the corner of
/// a tile with `bounds`.
pub(super) fn grip_mark(bounds: Rect) -> Rect {
    Rect::new(
        Point::new(
            bounds.x + bounds.width - GRID * 0.65,
            bounds.y + bounds.height - GRID * 0.65,
        ),
        Size::new(GRID * 0.4, GRID * 0.4),
    )
}

impl CanvasModel<'_> {
    /// An XY pad's corner tick drawn bold while its output's port row has
    /// the pointer or the focus, so the jack and its corner go together
    /// (panel-widgets.md, XY pad).
    fn corner_marks(&self, state: &CanvasInput, overlay: &mut Overlay) {
        let ports = [Self::hovered_port(state), self.focused_port];
        for port in ports.into_iter().flatten().filter(|port| port.output) {
            let Some(module) = self.scene.module(port.module) else {
                continue;
            };
            if self.steps(state).of(module.id) == Detail::HeaderAndJacks {
                continue;
            }
            for (widget, view) in module.panel.widgets.iter().enumerate() {
                let WidgetViewKind::XyPad {
                    corners: Some(corners), ..
                } = &view.kind
                else {
                    continue;
                };
                let (Some(corner), Some(rect)) = (
                    corners.iter().position(|&index| index == port.index),
                    module.widget_bounds(widget),
                ) else {
                    continue;
                };
                let area = crate::controls::xy_area(rect, self.style);
                let line = self.style.canvas.controls.corner_tick_bold;
                for arm in crate::controls::corner_tick(area, corner, line, self.style) {
                    overlay.shapes.push(Shape::new(
                        arm,
                        0.0,
                        self.style.surfaces.text_dim,
                        Color::TRANSPARENT,
                        0.0,
                    ));
                }
            }
        }
    }

    /// A body face's live marks: its shell and tones as they move, held at
    /// the middle while a drag holds the shell, or a bell's tones at rest
    /// before it has run (module-faces.md, The body form).
    fn body_marks(
        &self,
        state: &CanvasInput,
        values: &PanelValues,
        (module, widget): (u32, usize),
        (layout, value): (&crate::face::FaceLayout, &crate::face::FaceValue),
        picture: &crate::face::body::BodyPicture,
        full: bool,
    ) -> Vec<Shape> {
        let mut shapes = Vec::new();
        if let Some(live) = state
            .faces
            .body((module, widget))
            .or_else(|| values.body_live(module, widget))
        {
            // A dragged shell holds at the middle, so its edge stays
            // under the pointer (module-faces.md, The body form).
            let dragged = matches!(
                state.interaction,
                Interaction::Handle { module: m, widget: w, .. } if (m, w) == (module, widget)
            );
            let held;
            let live = if dragged && live.moves.is_some() {
                held = crate::BodyLive {
                    moves: None,
                    ..live.clone()
                };
                &held
            } else {
                live
            };
            shapes.extend(crate::face::body::marks(layout, value, live, full, self.style));
        } else if let Some(bells) = &picture.bells {
            // A bell's tones show before it has run, at rest.
            shapes.extend(crate::face::bells::stems(layout, bells, 0.0, self.style));
        }
        shapes
    }

    /// The live fills of voice cells or part cells: what the frame budget
    /// let them draw, or the newest.
    fn cell_marks(
        &self,
        state: &CanvasInput,
        key: (u32, usize),
        layout: &crate::face::FaceLayout,
        picture: &crate::face::FacePicture,
        values: &crate::controls::PanelValues,
    ) -> Vec<Shape> {
        match picture {
            crate::face::FacePicture::Voices(picture) => state
                .faces
                .voices(key)
                .or_else(|| values.voices_live(key.0, key.1))
                .map(|live| crate::face::voices::marks(layout, picture, live, self.style)),
            crate::face::FacePicture::Parts(_) => state
                .faces
                .parts(key)
                .or_else(|| values.parts_live(key.0, key.1))
                .map(|live| crate::face::parts::marks(layout, live, self.style)),
            _ => None,
        }
        .unwrap_or_default()
    }

    /// A face's live marks for this frame: what the frame budget let it
    /// draw, or with nothing held, as at the Reduced step or with reduced
    /// motion, the newest. None for a face that draws none (module-faces.md,
    /// Drawing).
    fn live_marks(
        &self,
        state: &CanvasInput,
        (module, widget): (u32, usize),
        layout: &crate::face::FaceLayout,
        value: &crate::face::FaceValue,
        full: bool,
    ) -> Vec<Shape> {
        let mut shapes = Vec::new();
        // A number line's dots and arrows: at the Reduced step,
        // only the output's dot (rule 7).
        match (&value.picture, self.values) {
            (crate::face::FacePicture::NumberLine(picture), Some(values)) => {
                let held = state.faces.line((module, widget));
                let marks = held
                    .or_else(|| values.line_live(module, widget))
                    .map_or(&[][..], |live| &live.marks);
                shapes.extend(crate::face::number_line::marks(
                    layout,
                    picture,
                    marks,
                    full,
                    self.style,
                ));
            }
            (crate::face::FacePicture::PhaseRing(picture), Some(values)) => {
                if let Some(live) = Self::ring_shown(state, values, (module, widget)) {
                    shapes.extend(crate::face::phase_ring::marks(layout, picture, live, full, self.style));
                }
                // A handle on the ring stands over the marks; Phase Shift's
                // is part of its live arc.
                if full && picture.discs() {
                    shapes.extend(crate::face::handle_discs(layout, value, self.style));
                }
            }
            (crate::face::FacePicture::Body(picture), Some(values)) => {
                shapes.extend(self.body_marks(state, values, (module, widget), (layout, value), picture, full));
            }
            (crate::face::FacePicture::Bar(picture), Some(values)) => {
                if let Some(live) = state
                    .faces
                    .bar((module, widget))
                    .or_else(|| values.bar_live(module, widget))
                {
                    shapes.extend(crate::face::bar::marks(layout, picture, live, self.style));
                }
                if full {
                    shapes.extend(crate::face::handle_discs(layout, value, self.style));
                }
            }
            (crate::face::FacePicture::Rows(picture), Some(values)) => {
                let live = state.faces.bar((module, widget));
                if let Some(live) = live.or_else(|| values.bar_live(module, widget)) {
                    shapes.extend(crate::face::rows::mark(layout, picture, live.step, self.style));
                }
            }
            // A fork lights its ways from the lamps' live store.
            (crate::face::FacePicture::Lamps(_) | crate::face::FacePicture::Fork(_), Some(values)) => {
                if let Some(live) = state
                    .faces
                    .lamps((module, widget))
                    .or_else(|| values.lamps_live(module, widget))
                {
                    shapes.extend(crate::face::fork::lit_marks(layout, &value.picture, live, self.style));
                }
            }
            (crate::face::FacePicture::Voices(_) | crate::face::FacePicture::Parts(_), Some(values)) => {
                shapes.extend(self.cell_marks(state, (module, widget), layout, &value.picture, values));
            }
            // A waveform's dot, and a sweep's, is a contour's one dot, drawn the same way.
            (
                crate::face::FacePicture::Contour(_)
                | crate::face::FacePicture::Wave(_)
                | crate::face::FacePicture::Sweep(_),
                Some(values),
            ) => {
                if let Some(live) = state
                    .faces
                    .contour((module, widget))
                    .or_else(|| values.contour_live(module, widget))
                {
                    shapes.extend(crate::face::contour::marks(layout, live, self.style));
                }
            }
            // The live path is drawn over the still picture, so the handles
            // are drawn again over the path. The Reduced step has neither.
            (crate::face::FacePicture::StateSpace(_), _) if full => {
                shapes.extend(crate::face::handle_marks(layout, value, self.style));
            }
            (crate::face::FacePicture::StateSpace(_), _) => {}
            (crate::face::FacePicture::Taps(picture), Some(values)) => {
                if let Some(live) = state
                    .faces
                    .taps((module, widget))
                    .or_else(|| values.taps_live(module, widget))
                {
                    shapes.extend(crate::face::taps::marks(layout, picture, live, self.style));
                    // A sweep's copies pass over the Depth handle, so the
                    // handles are drawn again over the copies.
                    if full && picture.sweep.is_some() {
                        shapes.extend(crate::face::handle_discs(layout, value, self.style));
                    }
                }
            }
            (crate::face::FacePicture::Transfer(_), Some(values)) => {
                shapes.extend(self.transfer_marks(state, (module, widget), (layout, value), values, full));
            }
            (crate::face::FacePicture::Slice | crate::face::FacePicture::Stems(_), Some(values)) => {
                shapes.extend(self.read_out_marks(state, (module, widget), (layout, value), values, full));
            }
            (
                crate::face::FacePicture::Response
                | crate::face::FacePicture::Phase
                | crate::face::FacePicture::TimeTrace
                | crate::face::FacePicture::Split(_)
                | crate::face::FacePicture::Slopes(_)
                | crate::face::FacePicture::Notes(_)
                | crate::face::FacePicture::Fan(_)
                | crate::face::FacePicture::Splits(_)
                | crate::face::FacePicture::Chain(_)
                | crate::face::FacePicture::ChordKeys(_),
                _,
            )
            | (
                crate::face::FacePicture::NumberLine(_)
                | crate::face::FacePicture::PhaseRing(_)
                | crate::face::FacePicture::Body(_)
                | crate::face::FacePicture::Contour(_)
                | crate::face::FacePicture::Bar(_)
                | crate::face::FacePicture::Rows(_)
                | crate::face::FacePicture::Lamps(_)
                | crate::face::FacePicture::Fork(_)
                | crate::face::FacePicture::Voices(_)
                | crate::face::FacePicture::Parts(_)
                | crate::face::FacePicture::Taps(_)
                | crate::face::FacePicture::Transfer(_)
                | crate::face::FacePicture::Wave(_)
                | crate::face::FacePicture::Slice
                | crate::face::FacePicture::Stems(_)
                | crate::face::FacePicture::Sweep(_),
                None,
            ) => {}
        }
        shapes
    }

    /// A transfer face's dot, and at the full step the reach its gain moves
    /// over (module-faces.md, The transfer curve).
    fn transfer_marks(
        &self,
        state: &CanvasInput,
        face: (u32, usize),
        (layout, value): (&crate::face::FaceLayout, &crate::face::FaceValue),
        values: &PanelValues,
        full: bool,
    ) -> Vec<Shape> {
        let Some(live) = state
            .faces
            .transfer(face)
            .or_else(|| values.transfer_live(face.0, face.1))
        else {
            return Vec::new();
        };
        let mut shapes = Vec::new();
        shapes.extend(crate::face::transfer::marks(layout, live, self.style));
        if let Some(ends) = live.reach {
            shapes.extend(crate::face::transfer::reach_marks(
                layout,
                value,
                ends,
                full,
                self.style,
            ));
        }
        shapes
    }

    /// The moving part of a slice or a stems face, from its module's
    /// read-out (module-faces.md, The slice form, The response curve's stems
    /// form).
    fn read_out_marks(
        &self,
        state: &CanvasInput,
        face: (u32, usize),
        (layout, value): (&crate::face::FaceLayout, &crate::face::FaceValue),
        values: &PanelValues,
        full: bool,
    ) -> Vec<Shape> {
        let mut shapes = Vec::new();
        if let Some(live) = state.faces.slice(face).or_else(|| values.slice_live(face.0, face.1)) {
            shapes.extend(crate::face::slice::marks(layout, value, live, full, self.style));
        }
        if let Some(live) = state.faces.stems(face).or_else(|| values.stems_live(face.0, face.1)) {
            shapes.extend(crate::face::stems::marks(layout, live, self.style));
        }
        shapes
    }

    /// A face's marks over the scene (module-faces.md): the thicker curve
    /// of the response the handles sit on while the face has the focus, and
    /// of a response whose output's row has the focus or the pointer; and,
    /// for keyboard focus, the face's ring or its picked handle's. Every
    /// ring lies inside the face's area with its outer edge 2 px in, its
    /// width the token's on screen, so it never covers a port row or a
    /// control.
    fn face_marks(&self, state: &CanvasInput, overlay: &mut Overlay) {
        let p = &self.style;
        let px = 1.0 / state.camera.zoom;
        let focused = state.focus.control();
        let ports = [Self::hovered_port(state), self.focused_port];
        for module in self.scene.modules() {
            let step = self.steps(state).of(module.id);
            if step == Detail::HeaderAndJacks {
                continue;
            }
            let full = step == Detail::Full;
            for widget in 0..module.panel.widgets.len() {
                let Some((_, layout, value)) = self.face_parts(module.id, widget).filter(|(_, layout, _)| layout.fits)
                else {
                    continue;
                };
                if !layout.fits {
                    continue;
                }
                let live = self.live_marks(state, (module.id, widget), &layout, value, full);
                if !full {
                    overlay.shapes.extend(live);
                    continue;
                }
                let has_focus = focused == Some((module.id, widget));
                let mut thicker = false;
                // As in the picture, the first output's curve on top.
                for (index, curve) in value.curves.iter().enumerate().rev() {
                    let on_row = ports
                        .iter()
                        .flatten()
                        .any(|port| port.module == module.id && port.output && port.index == curve.output);
                    let handles_sit_here = index == 0 && !value.handles.is_empty();
                    if on_row || (has_focus && handles_sit_here) {
                        overlay
                            .shapes
                            .extend(crate::face::emphasis(&layout, value, curve, self.style));
                        thicker = true;
                    }
                }
                // The handle stays over every curve (H3).
                if thicker {
                    overlay
                        .shapes
                        .extend(crate::face::handle_marks(&layout, value, self.style));
                }
                // What happens now goes over the thicker curve too, as it
                // does over the picture at rest.
                overlay.shapes.extend(live);
                // The handle under the pointer, or else the one with the
                // keys, is drawn again on top of the others (module-faces.md,
                // Handles that overlap).
                let hovered = pointed::handle(state, (module.id, widget));
                let keyed = state.focus.face_handle().filter(|_| has_focus).map(|face| face.handle);
                if let Some(handle) = hovered.or(keyed) {
                    overlay
                        .shapes
                        .extend(crate::face::top_handle(&layout, value, handle, self.style));
                }
                // The glow: the pointer can take this one, or holds it.
                if let Some(handle) = hovered {
                    overlay
                        .shapes
                        .extend(self.handle_glow(state, (module.id, widget), &layout, value, handle));
                }
                // A state space's point now, over its handle in every state.
                if matches!(value.picture, crate::face::FacePicture::StateSpace(_)) {
                    let trace = self.traces.and_then(|traces| {
                        crate::trace::drawn_trace(module.id, widget, traces, &state.faces, self.newest)
                    });
                    overlay
                        .shapes
                        .extend(crate::face::state_space::point_over(&layout, value, trace, self.style));
                }
                if !(has_focus && state.focus.tab_control().is_some() && self.selection.contains(&module.id)) {
                    continue;
                }
                let inner = layout.area.expand(-crate::face::FOCUS_INSET * px);
                let width = p.chrome.focus.width * px;
                let picked = state.focus.face_handle().and_then(|face| {
                    value
                        .handles
                        .get(face.handle)
                        .filter(|place| place.shown)
                        .map(|place| (face, *place))
                });
                match picked {
                    Some((face, place)) => {
                        let reach = (p.chrome.focus.gap + p.chrome.focus.width) * px;
                        let round = crate::face::handle::outline(&layout, value, face.handle, place, self.style);
                        let round = round.ring(reach);
                        let ring = keep_inside(round.rect, inner);
                        let width = if face.grab { width * 2.0 } else { width };
                        overlay
                            .shapes
                            .push(marks::ring(ring, round.radius, width, p.roles.focus));
                    }
                    None => overlay
                        .shapes
                        .push(marks::ring(inner, p.faces.well.radius, width, p.roles.focus)),
                }
            }
        }
    }
}

/// `rect` moved, as little as it can, to lie inside `bounds`; a rect larger
/// than `bounds` is centred on it.
fn keep_inside(rect: Rect, bounds: Rect) -> Rect {
    let fit = |start: f32, size: f32, low: f32, room: f32| {
        if size >= room {
            low + (room - size) * 0.5
        } else {
            start.clamp(low, low + room - size)
        }
    };
    Rect::new(
        Point::new(
            fit(rect.x, rect.width, bounds.x, bounds.width),
            fit(rect.y, rect.height, bounds.y, bounds.height),
        ),
        rect.size(),
    )
}

/// The mapping label that replaces a caption in MIDI learn mode, if this text
/// is the caption of a mapped control (midi-learn.md, Making a mapping).
pub(crate) fn learned_label(learn: Option<&LearnView>, module: u32, kind: TextKind) -> Option<&str> {
    match kind {
        TextKind::Caption(widget) => learn
            .and_then(|learn| learn.labels.get(&(module, widget)))
            .map(String::as_str),
        _ => None,
    }
}

impl CanvasModel<'_> {
    /// The overlay for a view whose visible world area is `visible`. Learn
    /// mode outlines only the controls there, so its cost follows what is on
    /// screen, not the size of the patch.
    pub(crate) fn overlay_in(&self, state: &CanvasInput, lines: &LinesCache, visible: Rect) -> Overlay {
        let mut overlay = self.overlay(state, lines);
        let p = &self.style;
        let px = 1.0 / state.camera.zoom;
        // MIDI learn mode outlines every control on screen, and the armed
        // one more strongly, so the user sees what a click will do.
        if let Some(learn) = self.learn {
            let focus = self.ringed_control(state);
            let visible_modules = self
                .scene
                .modules()
                .iter()
                .filter(|module| module.bounds().intersects(visible));
            for module in visible_modules {
                for (index, view) in module.panel.widgets.iter().enumerate() {
                    // A widget with two values, or a crossing grid, is armed
                    // in the inspector (midi-learn.md, Making a mapping).
                    if !view.is_control()
                        || view.kind.is_two_numbers()
                        || matches!(view.kind, WidgetViewKind::Crossings(_))
                    {
                        continue;
                    }
                    let Some(rect) = module.widget_bounds(index) else {
                        continue;
                    };
                    // The armed control has a whole ring in the value
                    // orange, and the others a dashed one, so the one solid
                    // blue ring is the focus (visual-system.md, Marks on
                    // controls). Every width is its token's on screen.
                    let (ring, radius) = focus_ring(&view.kind, rect, self.style);
                    let focused = focus == Some((module.id, index));
                    if learn.armed.contains(&(module.id, index)) {
                        let (width, colour) = (p.canvas.learn_armed_width * px, p.canvas.learn_armed);
                        let mark = if focused {
                            armed_in_focus(&view.kind, rect, self.style, px)
                        } else {
                            ArmedInFocus::Ring(ring, radius)
                        };
                        match mark {
                            ArmedInFocus::Ring(ring, radius) => {
                                overlay.shapes.push(marks::ring(ring, radius, width, colour));
                            }
                            ArmedInFocus::Ends(bars) => overlay
                                .shapes
                                .extend(bars.map(|bar| Shape::new(bar, 0.0, colour, Color::TRANSPARENT, 0.0))),
                        }
                    } else if !focused {
                        let [on, off] = p.canvas.learn_ready_dash;
                        overlay.shapes.extend(marks::dashed(
                            ring,
                            p.canvas.learn_ready_width * px,
                            on * px,
                            off * px,
                            p.roles.focus,
                        ));
                    }
                }
            }
        }
        self.panel_edit_marks(state, visible, &mut overlay);
        overlay
    }

    /// The widget that draws the focus ring, by its module and its place in
    /// the panel: the one question both the ring and MIDI learn's marks ask,
    /// so a control always has one of them.
    ///
    /// The ring shows for keyboard focus only. After a click or a drag the
    /// pointer already shows where the user is, and the ring would only crowd
    /// the value text (#92). In a larger view the widget keeps its place while
    /// the dialog's list or button has the keys, so it draws no ring then: one
    /// ring at a time. A control that went inert under the focus, such as one
    /// bound to a slot whose part was just removed, gets no ring. A face draws
    /// its own (`face_marks`). A step grid is no control but takes the ring
    /// round it, as a control does.
    fn ringed_control(&self, state: &CanvasInput) -> Option<(u32, usize)> {
        let keys_beside = self.larger && self.focus_policy.text_field_keys;
        let (module, widget) = state.focus.tab_control().filter(|_| !keys_beside)?;
        let view = self.scene.module(module)?.panel.widgets.get(widget)?;
        let takes_ring = view.is_control()
            || matches!(
                view.kind,
                WidgetViewKind::Grid(_) | WidgetViewKind::Keys | WidgetViewKind::Curve(_)
            );
        (self.selection.contains(&module) && takes_ring).then_some((module, widget))
    }

    /// The overlay with nothing left out for being off screen. `lines`
    /// keeps the modulation lines between frames.
    pub(super) fn overlay(&self, state: &CanvasInput, lines: &LinesCache) -> Overlay {
        let mut overlay = Overlay::default();
        let p = &self.style;
        // A world length that is one pixel on screen: the overlay's rings
        // and edges keep their token's width on screen at every zoom.
        let px = 1.0 / state.camera.zoom;

        // The resize grip: two short diagonal strokes in the tile's corner.
        for tile in self.scene.modules().iter().filter(|tile| tile.is_growable()) {
            let grip = grip_mark(tile.bounds());
            let (left, top) = (grip.x, grip.y);
            let (right, bottom) = (grip.x + grip.width, grip.y + grip.height);
            let (mid_x, mid_y) = (grip.center().x, grip.center().y);
            let width = p.canvas.grip_width * px;
            overlay.shapes.push(marks::stroke(
                Point::new(left, bottom),
                Point::new(right, top),
                width,
                p.canvas.grip,
            ));
            overlay.shapes.push(marks::stroke(
                Point::new(mid_x, bottom),
                Point::new(right, mid_y),
                width,
                p.canvas.grip,
            ));
        }
        // A step grid's cell of both lanes, or a crossing grid's cell,
        // pressed, while the press may be a click.
        let crossing = self.crossing_pressed_fill(state);
        overlay
            .shapes
            .extend(self.pressed_fill(state, px).into_iter().flatten().chain(crossing));
        // Each step grid's playing step.
        self.playing_marks(state, px, &mut overlay);
        // The level each bar of a bars grid sounds at.
        self.sounding_marks(state, &mut overlay);
        self.snap_marks(state, &mut overlay);
        // The cell a grid's chord lists edit.
        self.selected_marks(state, px, &mut overlay);
        // The grip under the pointer, where a press would take it, takes
        // the hover outline other operable parts take: `control_edge`, its
        // width in screen pixels, round the mark (visual-system.md, Module
        // anatomy, the resize grip).
        if matches!(state.interaction, Interaction::Idle)
            && let Some(tile) = state.cursor.and_then(|world| self.resize_at(state, world))
        {
            let around = grip_mark(tile.bounds()).expand(GRID * 0.15);
            overlay.shapes.push(marks::ring(
                around,
                p.canvas.row_hover.radius,
                p.canvas.row_hover.width * px,
                p.surfaces.control_edge,
            ));
        }

        // Live port markers use the overlay buffer. A state change uploads
        // only these shapes and never rebuilds tiles or cables (#63). The
        // activity ring is the first mark a jack drops: not drawn at the
        // header-and-jacks step, but on the focused tile (visual-system.md,
        // Jacks).
        let steps = Steps::new(state.camera.zoom, state.full_tile(self));
        {
            let mut drawn = std::collections::HashSet::new();
            for cable in self.scene.cables() {
                if !self.activity.contains(&cable.from) {
                    continue;
                }
                for port in [
                    PortRef {
                        module: cable.from.0,
                        output: true,
                        index: cable.from.1,
                    },
                    PortRef {
                        module: cable.to.0,
                        output: false,
                        index: cable.to.1,
                    },
                ] {
                    if steps.of(port.module) == Detail::HeaderAndJacks || !drawn.insert(port) {
                        continue;
                    }
                    // The activity ring: a circle in light on, its gap from
                    // the jack where smallest (visual-system.md, How a jack
                    // is drawn). It grows with the jack, in world units.
                    if let (Some(centre), Some(view)) = (self.scene.port_position(port), self.scene.port(port)) {
                        // Its size follows the jack's, which is layout.
                        let r = kudelma_style::DARK.activity_ring(view.shape) * 0.5;
                        let rect = Rect::new(Point::new(centre.x - r, centre.y - r), Size::new(2.0 * r, 2.0 * r));
                        overlay
                            .shapes
                            .push(marks::ring(rect, r, p.canvas.ring.width, p.roles.light_on));
                    }
                }
            }
        }

        // Cables in focus come to the front at full opacity: the cable under
        // the cursor, the cables on the port under the cursor, and the cables
        // of the module under the cursor and of selected modules. Everything
        // else stays at the same dim level, so the patch never flickers.
        let hovered = Self::hovered_module(state);
        let hovered_port = Self::hovered_port(state);
        let hovered_cable = Self::hovered_cable(state);
        let module_in_focus = |id: u32| self.selection.contains(&id) || hovered == Some(id);
        let on_port = |cable: &crate::scene::CableView| {
            hovered_port.is_some_and(|p| {
                if p.output {
                    cable.from == (p.module, p.index)
                } else {
                    cable.to == (p.module, p.index)
                }
            })
        };
        if !self.selection.is_empty() || hovered.is_some() || hovered_port.is_some() || hovered_cable.is_some() {
            for (index, cable) in self.scene.cables().iter().enumerate() {
                let focused = hovered_cable == Some(index)
                    || on_port(cable)
                    || module_in_focus(cable.from.0)
                    || module_in_focus(cable.to.0);
                if !focused {
                    continue;
                }
                let from = PortRef {
                    module: cable.from.0,
                    output: true,
                    index: cable.from.1,
                };
                let to = PortRef {
                    module: cable.to.0,
                    output: false,
                    index: cable.to.1,
                };
                if let (Some(a), Some(b)) = (self.scene.port_position(from), self.scene.port_position(to)) {
                    overlay.cables.push(Cable::installed(a, b, cable, p));
                }
            }
        }

        // A selected cable: under it, the white edge on each side, then a
        // strip in the canvas's colour for the gap the focus ring would sit
        // outside, each wider than the one it lies on by its own width on
        // each side, in screen pixels (visual-system.md, Selection and
        // focus). No gesture selects a cable in M2.5: the app names none.
        for &index in self.selected_cables {
            let Some(cable) = self.scene.cables().get(index) else {
                continue;
            };
            let ends = (
                self.scene.port_position(PortRef {
                    module: cable.from.0,
                    output: true,
                    index: cable.from.1,
                }),
                self.scene.port_position(PortRef {
                    module: cable.to.0,
                    output: false,
                    index: cable.to.1,
                }),
            );
            if let (Some(a), Some(b)) = ends {
                let line = Cable::installed(a, b, cable, p);
                let (zoom, scale) = (state.camera.zoom, self.display_scale);
                let edge = p.canvas.selection.edge;
                let gap = p.chrome.focus.gap;
                let strip = |extra: f32, colour: Color| line.widened(extra, zoom, scale).solid(colour);
                overlay.cables.push(strip(2.0 * (edge + gap), p.surfaces.canvas));
                overlay.cables.push(strip(2.0 * edge, p.roles.selection));
                overlay.cables.push(line);
            }
        }

        self.modulation_lines(state, lines, &mut overlay);

        // A selected tile's edge turns white, its token's width on screen,
        // over the tile's own edge; the tile is not rebuilt. Close up, the
        // tile's edge is wider on screen than the token, so the white takes
        // its width and no grey shows inside it.
        let selected_edge = (p.canvas.selection.edge * px).max(p.canvas.tile.edge);
        for id in self.selection.iter().filter(|_| !self.is_panel()) {
            if let Some(module) = self.scene.module(*id) {
                overlay.shapes.push(marks::ring(
                    module.bounds(),
                    p.canvas.tile.radius,
                    selected_edge,
                    p.roles.selection,
                ));
            }
        }
        // The tile the keyboard reached: the focus ring outside its white
        // edge, with the gap between, unless a part of it has the focus
        // (one ring at a time).
        if let Some(id) = self.focused_tile
            && self.selection.contains(&id)
            && state.focus.control().is_none_or(|(module, _)| module != id)
            && let Some(module) = self.scene.module(id)
        {
            let reach = (p.chrome.focus.gap + p.chrome.focus.width) * px;
            overlay.shapes.push(marks::ring(
                module.bounds().expand(reach),
                p.canvas.tile.radius + reach,
                p.chrome.focus.width * px,
                p.roles.focus,
            ));
        }
        self.row_marks(state, &mut overlay);
        self.face_marks(state, &mut overlay);
        self.corner_marks(state, &mut overlay);
        if let Some((module, widget)) = self.ringed_control(state)
            && let Some(m) = self.scene.module(module)
            && let (Some(rect), Some(view)) = (m.widget_bounds(widget), m.panel.widgets.get(widget))
        {
            let (ring, radius) = match view.kind {
                // A step grid's lane names and cells reach its edges, so its
                // ring stands wholly outside it, with the focus gap between,
                // in screen pixels as a tile's ring does.
                WidgetViewKind::Grid(_) | WidgetViewKind::Curve(_) => {
                    let reach = (p.chrome.focus.gap + p.chrome.focus.width) * px;
                    (rect.expand(reach), p.canvas.controls.focus_plain.radius + reach)
                }
                // An XY pad's ring clears its bars at every zoom: its
                // stroke is in screen pixels. The pad draws no caption, so
                // nothing else needs the room under its square.
                WidgetViewKind::XyPad { .. } => (
                    crate::controls::xy_focus_ring(rect, px, self.style),
                    p.canvas.controls.focus_plain.radius,
                ),
                _ => focus_ring(&view.kind, rect, self.style),
            };
            overlay
                .shapes
                .push(marks::ring(ring, radius, p.chrome.focus.width * px, p.roles.focus));
            // Inside a range, the picked part is filled in the focus blue
            // and ringed in the text colour, the ring twice as wide while it
            // is grabbed (visual-system.md, Marks on controls, the picked
            // part's row).
            if let (WidgetViewKind::Range { .. }, Some(inside)) = (&view.kind, state.focus.range_part()) {
                let at = |part| self.part_position(m.id, widget, part);
                let ends = [at(ControlPart::Main), at(ControlPart::Second)];
                let part = range_part(&view.kind, rect, inside.part, ends, self.style);
                let width = p.canvas.part_focus_ring_width * px * if inside.grab.is_some() { 2.0 } else { 1.0 };
                let radius = part.width.min(part.height) * 0.5;
                overlay
                    .shapes
                    .push(Shape::new(part, radius, p.canvas.part_focus, Color::TRANSPARENT, 0.0));
                overlay.shapes.push(marks::ring(
                    part.expand(width),
                    radius + width,
                    width,
                    p.canvas.part_focus_ring,
                ));
            }
            overlay.shapes.extend(self.case_ring(state, (module, widget), rect, px));
            // The focused key: a ring inset inside it, against its fill,
            // and a bar in the focus colour on the tile under it. At the
            // middle zoom step only the widget's ring shows
            // (panel-widgets.md, Keys).
            if matches!(view.kind, WidgetViewKind::Keys) && self.steps(state).of(module) == Detail::Full {
                let key = usize::from(self.roving_key(state, module, widget));
                let controls = &p.canvas.controls;
                // A white key's ring keeps to its free part, below the
                // black keys, so it never crosses them.
                let body = crate::keys::key_rect(rect, key, self.style);
                let body = if crate::keys::is_black(key) {
                    body
                } else {
                    let top = controls.key_black[1] + controls.key_gap;
                    Rect::new(
                        Point::new(body.x, body.y + top),
                        kudelma_ui_core::Size::new(body.width, (body.height - top).max(0.0)),
                    )
                };
                let held = self
                    .values
                    .and_then(|v| v.get(module, widget))
                    .and_then(|v| v.keys.as_ref())
                    .is_some_and(|k| k.is_held(key));
                // Light on a dark fill, dark on a light one.
                let dark_fill = crate::keys::is_black(key) != held;
                let colour = if dark_fill {
                    p.surfaces.key_white
                } else {
                    p.surfaces.key_black
                };
                let inset = controls.key_ring_inset + controls.key_ring * 0.5;
                overlay.shapes.push(marks::ring(
                    body.expand(-inset),
                    (controls.key_radius - inset).max(0.0),
                    controls.key_ring,
                    colour,
                ));
                let bar = crate::keys::bar_rect(rect, key, self.style);
                overlay
                    .shapes
                    .push(Shape::new(bar, 0.0, p.roles.focus, p.roles.focus, 0.0));
            }
            if let Some(cell) = state.focus.grid_cell() {
                overlay.add(self.cell_focus(module, widget, cell, px).unwrap_or_default());
            }
        }
        overlay.shapes.extend(self.curve_point_glow(state));
        // The selected part of a curve shows after a click too: it is what
        // Delete and the plus key act on (panel-widgets.md, Curve).
        if let (Some((module, widget)), Some(part)) = (state.focus.control(), state.focus.curve_part())
            && self.selection.contains(&module)
        {
            overlay.shapes.extend(self.curve_part_mark(module, widget, part, px));
        }
        self.bend_marks(state, &mut overlay);
        // Each curve's live position, over the handle and the selected section,
        // so its ring stays whole.
        self.position_marks(state, &mut overlay);
        match &state.interaction {
            Interaction::Wiring { from, pulled } => {
                // A control that would take this output as an assignment is
                // highlighted, like an input port for a cable.
                if let Some(Hit::Widget { module, widget }) = state.hover
                    && !pulled
                    && self.takes_assignment(*from, module, widget)
                    && !state
                        .cursor
                        .is_some_and(|world| self.drop_misses(module, widget, world))
                    && let Some(m) = self.scene.module(module)
                    && let (Some(rect), Some(view)) = (m.widget_bounds(widget), m.panel.widgets.get(widget))
                {
                    // A dashed ring in the value orange, where the focus
                    // ring would sit, its gap outside the part it takes
                    // (visual-system.md, Marks on controls).
                    let part = state.cursor.map(|world| self.drop_part(module, widget, world));
                    let gap = p.canvas.drop_target_gap * px;
                    let ring = match (&view.kind, part) {
                        (WidgetViewKind::XyPad { .. }, Some(part)) => {
                            xy_edge_ring(xy_area(rect, p), part, p).expand(gap)
                        }
                        (WidgetViewKind::Range { vertical, .. }, Some(part)) => {
                            let at = self.part_position(module, widget, part);
                            range_handle(range_cell(&view.kind, rect, self.style), *vertical, at, self.style)
                                .expand(gap)
                        }
                        // On a crossing grid, the one cell it lands on.
                        (WidgetViewKind::Crossings(grid), Some(ControlPart::Level(cell))) => {
                            let rotation = self.crossing_rotation(module, widget);
                            crate::crossings::cell_rect(rect, grid, usize::from(cell), rotation, self.style).expand(gap)
                        }
                        _ => focus_ring(&view.kind, rect, self.style).0,
                    };
                    let [on, off] = p.canvas.drop_target_dash;
                    overlay.shapes.extend(marks::dashed(
                        ring,
                        p.canvas.drop_target_width * px,
                        on * px,
                        off * px,
                        p.canvas.drop_target,
                    ));
                }
                if !(self.window_drag_line && from.output && !pulled)
                    && let (Some(start), Some(port), Some(cursor)) =
                        (self.scene.port_position(*from), self.scene.port(*from), state.cursor)
                {
                    // Snap the loose end onto a port under the cursor.
                    let end = match state.hover {
                        Some(Hit::Port(target)) if target.output != from.output => {
                            self.scene.port_position(target).unwrap_or(cursor)
                        }
                        _ => cursor,
                    };
                    let colour = p.signal(port.signal);
                    let cable = if from.output {
                        Cable::new(start, end, colour, false, p)
                    } else {
                        Cable::new(end, start, colour, false, p)
                    };
                    overlay.cables.push(cable);
                }
            }
            Interaction::Selecting { start, current, .. } => {
                let rect = Rect::new(
                    Point::new(start.x.min(current.x), start.y.min(current.y)),
                    Size::new((start.x - current.x).abs(), (start.y - current.y).abs()),
                );
                // Selection white at 8%, with a dashed white edge.
                overlay
                    .shapes
                    .push(Shape::new(rect, 0.0, p.canvas.marquee, Color::TRANSPARENT, 0.0));
                let [on, off] = p.canvas.marquee_dash;
                overlay.shapes.extend(marks::dashed(
                    rect,
                    p.canvas.marquee_edge_width * px,
                    on * px,
                    off * px,
                    p.canvas.marquee_edge,
                ));
            }
            Interaction::Resizing { module, current, .. } => {
                if let Some(tile) = self.scene.module(*module) {
                    overlay.shapes.push(marks::ring(
                        Rect::new(tile.position, *current),
                        p.canvas.tile.radius,
                        p.canvas.selection.edge * px,
                        p.roles.selection,
                    ));
                }
            }
            _ => {}
        }
        overlay
    }

    /// Modulation lines in focus (modulation.md, Lines): thin dashed lines
    /// from a source port to its targets, for the pinned output, the output
    /// or badge under the pointer, the control under the pointer, and the
    /// modules in focus as for cables. Pointed and pinned sources get a
    /// double outline; their targets get a single one. A pinned badge gets a ring.
    pub(super) fn modulation_lines(&self, state: &CanvasInput, cache: &LinesCache, overlay: &mut Overlay) {
        let key = LinesKey {
            scene: self.scene.generation(),
            overlay: self.scene.overlay_generation(),
            pinned: self.pin(state),
            hover: state.hover,
            selection: self.selection.iter().copied().collect(),
            matrix_line: self.matrix_line.clone(),
            style: self.style_key,
        };
        let mut cache = cache.0.borrow_mut();
        if cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let mut lines = Overlay::default();
            self.build_modulation_lines(state, &mut lines);
            *cache = Some((key, lines));
        }
        if let Some((_, lines)) = cache.as_ref() {
            overlay.cables.extend_from_slice(&lines.cables);
            overlay.shapes.extend_from_slice(&lines.shapes);
        }
    }

    pub(super) fn build_modulation_lines(&self, state: &CanvasInput, overlay: &mut Overlay) {
        let p = &self.style;
        if let Some(port) = self.pin(state)
            && let Some(badge) = self.scene.badge_bounds(port.module, port.index)
        {
            let width = p.canvas.modulation.pin_ring;
            let ring = badge.expand(width);
            overlay.shapes.push(Shape::new(
                ring,
                ring.height * 0.5,
                Color::TRANSPARENT,
                p.surfaces.text,
                width,
            ));
        }
        let pointed = match state.hover {
            Some(Hit::Port(port) | Hit::Badge(port)) if port.output => Some(port),
            _ => None,
        };
        let sources: Vec<(u32, usize)> = [self.pin(state), pointed]
            .into_iter()
            .flatten()
            .map(|port| (port.module, port.index))
            .collect();
        let control = match state.hover {
            Some(Hit::Widget { module, widget }) => Some((module, widget)),
            _ => None,
        };
        let hovered = Self::hovered_module(state);
        let module_in_focus = |id: u32| self.selection.contains(&id) || hovered == Some(id);
        let mut targets: Vec<u32> = Vec::new();
        let mut sources_outlined: Vec<u32> = Vec::new();
        for m in self.scene.modulations() {
            let by_source = sources.contains(&m.from);
            let by_control = control.is_some_and(|(module, widget)| m.to == module && m.widget == Some(widget));
            if !(self.matrix_line.as_ref() == Some(m)
                || by_source
                || by_control
                || module_in_focus(m.from.0)
                || module_in_focus(m.to))
            {
                continue;
            }
            let from = PortRef {
                module: m.from.0,
                output: true,
                index: m.from.1,
            };
            let (Some(start), Some(end)) = (
                self.scene.port_position(from),
                self.scene.modulation_end(m, self.values, self.style),
            ) else {
                continue;
            };
            let colour = if m.enabled {
                p.roles.assignment
            } else {
                p.assignment_off()
            };
            let mut line = Cable::new(start, end, colour, true, p).thin();
            if !m.enabled {
                line = line.half_width();
            }
            overlay.cables.push(line);
            if by_source || by_control {
                if !targets.contains(&m.to) {
                    targets.push(m.to);
                }
                if !sources_outlined.contains(&m.from.0) {
                    sources_outlined.push(m.from.0);
                }
            }
        }
        for id in targets.into_iter().filter(|id| !sources_outlined.contains(id)) {
            if let Some(module) = self.scene.module(id) {
                let away = p.chrome.space.tight + p.canvas.modulation.end_outline;
                overlay.shapes.push(Shape::new(
                    module.bounds().expand(away),
                    p.canvas.tile.radius + away,
                    Color::TRANSPARENT,
                    p.roles.assignment,
                    p.canvas.modulation.end_outline,
                ));
            }
        }
        for id in sources_outlined {
            if let Some(module) = self.scene.module(id) {
                let away = p.chrome.space.tight + p.canvas.modulation.end_outline;
                for distance in [away, 2.0 * away] {
                    overlay.shapes.push(Shape::new(
                        module.bounds().expand(distance),
                        p.canvas.tile.radius + distance,
                        Color::TRANSPARENT,
                        p.roles.assignment,
                        p.canvas.modulation.end_outline,
                    ));
                }
            }
        }
    }
}

impl CanvasModel<'_> {
    /// The port row's marks (visual-system.md, Jacks): the focus ring on
    /// the row the keys follow, and the hover outline on the row under the
    /// pointer, on one box from `Style::row_box`, at their tokens' widths on
    /// screen. At the header-and-jacks step, where the row is not drawn,
    /// hover rings the jack instead: a mark only, since the row stays the
    /// port's target.
    fn row_marks(&self, state: &CanvasInput, overlay: &mut Overlay) {
        let p = &self.style;
        let px = 1.0 / state.camera.zoom;
        let steps = Steps::new(state.camera.zoom, state.full_tile(self));
        let row_box = |port: PortRef| {
            let module = self.scene.module(port.module)?;
            let view = self.scene.port(port)?;
            let jack = self.scene.port_position(port)?;
            // The box ends at the tile's middle, or at the fork's edge, so
            // it never runs over the path (module-faces.md, The fork form).
            let far = module
                .fork_edge(port.output, port.index)
                .unwrap_or_else(|| module.bounds().center_x());
            // The box is layout, from the one definition, as the label it
            // rings is: the two cannot drift apart under another style.
            let row_box = kudelma_style::DARK.row_box(view.shape, jack, far, crate::scene::ROW, px);
            Some((row_box, view.shape, jack))
        };
        let focused = self.focused_port;
        if let Some(port) = focused
            && let Some((rect, _, _)) = row_box(port)
        {
            overlay.shapes.push(marks::ring(
                rect,
                p.canvas.row_focus_radius,
                (p.chrome.focus.width * px).min(rect.height * 0.5),
                p.roles.focus,
            ));
        }
        let Some(Hit::Port(port)) = state.hover else {
            return;
        };
        let Some((rect, shape, jack)) = row_box(port) else {
            return;
        };
        let width = p.canvas.row_hover.width * px;
        if steps.of(port.module) == Detail::HeaderAndJacks {
            // Its gap and width are screen pixels, so the gap stays 2 px
            // when zoomed out.
            let r = kudelma_style::DARK.hover_ring(shape, px) * 0.5;
            let ring = Rect::new(Point::new(jack.x - r, jack.y - r), Size::new(2.0 * r, 2.0 * r));
            overlay.shapes.push(marks::ring(
                ring,
                r,
                p.canvas.hover_ring.width * px,
                p.surfaces.control_edge,
            ));
            return;
        }
        // With focus too, the outline sits inside the ring, by the ring's
        // width and its own, as far as the row on screen has room.
        let inset = if focused == Some(port) {
            ((p.chrome.focus.width + p.canvas.row_hover.width) * px).min((rect.height * 0.5 - width).max(0.0))
        } else {
            0.0
        };
        let outline = rect.expand(-inset);
        overlay.shapes.push(marks::ring(
            outline,
            p.canvas.row_hover.radius,
            width.min(outline.height * 0.5),
            p.surfaces.control_edge,
        ));
    }
}

#[cfg(test)]
mod tests;
