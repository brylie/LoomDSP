//! What to draw on top of the GPU scene: the overlay of outlines, drag feedback, and modulation lines, as plain shapes.

use super::*;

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
        // MIDI learn mode outlines every control on screen, and the armed
        // one more strongly, so the user sees what a click will do.
        if let Some(learn) = self.learn {
            let visible_modules = self
                .scene
                .modules()
                .iter()
                .filter(|module| module.bounds().intersects(visible));
            for module in visible_modules {
                for (index, view) in module.panel.widgets.iter().enumerate() {
                    // A widget with two values is armed in the inspector
                    // (midi-learn.md, Making a mapping).
                    if !view.is_control() || view.kind.is_two_numbers() {
                        continue;
                    }
                    let Some(rect) = module.widget_bounds(index) else {
                        continue;
                    };
                    let (ring, radius) = focus_ring(&view.kind, rect);
                    let (colour, width) = if learn.armed == Some((module.id, index)) {
                        (p.canvas.learn_armed, 2.5)
                    } else {
                        (p.roles.focus, 1.0)
                    };
                    overlay
                        .shapes
                        .push(Shape::new(ring, radius, Color::TRANSPARENT, colour, width));
                }
            }
        }
        overlay
    }

    /// The overlay with nothing left out for being off screen. `lines`
    /// keeps the modulation lines between frames.
    pub(super) fn overlay(&self, state: &CanvasInput, lines: &LinesCache) -> Overlay {
        let mut overlay = Overlay::default();
        let p = &self.style;

        for tile in self.scene.modules().iter().filter(|tile| tile.is_growable()) {
            let bounds = tile.bounds();
            let grip = Rect::new(
                Point::new(
                    bounds.x + bounds.width - GRID * 0.65,
                    bounds.y + bounds.height - GRID * 0.65,
                ),
                Size::new(GRID * 0.4, GRID * 0.4),
            );
            overlay
                .shapes
                .push(Shape::new(grip, 1.0, p.canvas.grip, Color::TRANSPARENT, 0.0));
        }

        // Live port markers use the overlay buffer. A state change uploads
        // only these shapes and never rebuilds tiles or cables (#63).
        if detail(state.camera.zoom) == Detail::Close {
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
                    if !drawn.insert(port) {
                        continue;
                    }
                    if let (Some(centre), Some(view)) = (self.scene.port_position(port), self.scene.port(port)) {
                        let r = PORT_RADIUS - 1.0;
                        let rect = Rect::new(Point::new(centre.x - r, centre.y - r), Size::new(2.0 * r, 2.0 * r));
                        let corner = if view.shape == crate::scene::PortShape::Round {
                            r
                        } else {
                            r * 0.3
                        };
                        overlay
                            .shapes
                            .push(Shape::new(rect, corner, p.signal(view.signal), Color::TRANSPARENT, 0.0));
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
                    overlay.cables.push(Cable::installed(a, b, cable, p).focused());
                }
            }
        }

        self.modulation_lines(state, lines, &mut overlay);

        for id in self.selection {
            if let Some(module) = self.scene.module(*id) {
                let b = module.bounds().expand(3.0);
                overlay
                    .shapes
                    .push(Shape::new(b, 7.0, Color::TRANSPARENT, p.roles.selection, 1.5));
            }
        }
        if let Some(Hit::Port(port)) = state.hover
            && let Some(centre) = self.scene.port_position(port)
        {
            let r = PORT_RADIUS + 3.0;
            let rect = Rect::new(Point::new(centre.x - r, centre.y - r), Size::new(2.0 * r, 2.0 * r));
            overlay
                .shapes
                .push(Shape::new(rect, r, Color::TRANSPARENT, p.canvas.port_hover, 1.2));
        }
        // The focus ring shows for keyboard focus only. After a click or a
        // drag the pointer already shows where the user is, and the ring
        // would only crowd the value text (#92).
        if let Some((module, widget)) = state.focus.tab_control()
            && self.selection.contains(&module)
            && let Some(m) = self.scene.module(module)
            && let (Some(rect), Some(view)) = (m.widget_bounds(widget), m.panel.widgets.get(widget))
            // A control that went inert under the focus, such as one bound
            // to a slot whose part was just removed, gets no ring.
            && view.is_control()
        {
            let (ring, radius) = focus_ring(&view.kind, rect);
            overlay
                .shapes
                .push(Shape::new(ring, radius, Color::TRANSPARENT, p.roles.focus, 1.5));
            // Inside a range, the picked part has its own outline: thicker
            // while it is grabbed (panel-widgets.md, rule 4).
            if let (WidgetViewKind::Range { vertical, .. }, Some(inside)) = (&view.kind, state.focus.range_part()) {
                let at = |part| self.part_position(m.id, widget, part);
                let ring = match inside.part {
                    0 => range_handle(rect, *vertical, at(ControlPart::Main)).expand(2.0),
                    2 => range_handle(rect, *vertical, at(ControlPart::Second)).expand(2.0),
                    _ => range_track(rect, *vertical).expand(3.0),
                };
                let width = if inside.grab.is_some() { 2.5 } else { 1.5 };
                overlay
                    .shapes
                    .push(Shape::new(ring, 2.0, Color::TRANSPARENT, p.canvas.part_focus, width));
            }
        }
        match &state.interaction {
            Interaction::Wiring { from, pulled } => {
                // A control that would take this output as an assignment is
                // highlighted, like an input port for a cable.
                if let Some(Hit::Widget { module, widget }) = state.hover
                    && !pulled
                    && self.takes_assignment(*from, module, widget)
                    && let Some(m) = self.scene.module(module)
                    && let (Some(rect), Some(view)) = (m.widget_bounds(widget), m.panel.widgets.get(widget))
                {
                    let part = state.cursor.map(|world| self.drop_part(module, widget, world));
                    let (ring, radius) = match (&view.kind, part) {
                        (WidgetViewKind::XyPad { .. }, Some(part)) => (xy_edge_ring(xy_area(rect), part), 2.0),
                        (WidgetViewKind::Range { vertical, .. }, Some(part)) => {
                            let at = self.part_position(module, widget, part);
                            (range_handle(rect, *vertical, at).expand(2.0), 2.0)
                        }
                        _ => focus_ring(&view.kind, rect),
                    };
                    overlay
                        .shapes
                        .push(Shape::new(ring, radius, Color::TRANSPARENT, p.canvas.drop_target, 1.5));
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
                        Cable::new(start, end, colour, colour, false)
                    } else {
                        Cable::new(end, start, colour, colour, false)
                    }
                    .focused();
                    overlay.cables.push(cable);
                }
            }
            Interaction::Selecting { start, current, .. } => {
                let rect = Rect::new(
                    Point::new(start.x.min(current.x), start.y.min(current.y)),
                    Size::new((start.x - current.x).abs(), (start.y - current.y).abs()),
                );
                overlay.shapes.push(Shape::new(
                    rect,
                    2.0,
                    p.canvas.marquee,
                    p.roles.selection,
                    1.0 / state.camera.zoom,
                ));
            }
            Interaction::Resizing { module, current, .. } => {
                if let Some(tile) = self.scene.module(*module) {
                    overlay.shapes.push(Shape::new(
                        Rect::new(tile.position, *current),
                        2.0,
                        Color::TRANSPARENT,
                        p.roles.selection,
                        1.0 / state.camera.zoom,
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
            let ring = badge.expand(1.5);
            overlay.shapes.push(Shape::new(
                ring,
                ring.height * 0.5,
                Color::TRANSPARENT,
                p.surfaces.text,
                1.0,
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
            let (Some(start), Some(end)) = (self.scene.port_position(from), self.scene.modulation_end(m)) else {
                continue;
            };
            let colour = if m.enabled {
                p.roles.assignment
            } else {
                p.assignment_off()
            };
            let mut line = Cable::new(start, end, colour, colour, true).thin().focused();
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
                overlay.shapes.push(Shape::new(
                    module.bounds().expand(3.0),
                    7.0,
                    Color::TRANSPARENT,
                    p.roles.assignment,
                    1.2,
                ));
            }
        }
        for id in sources_outlined {
            if let Some(module) = self.scene.module(id) {
                for distance in [3.0, 6.0] {
                    overlay.shapes.push(Shape::new(
                        module.bounds().expand(distance),
                        7.0 + distance - 3.0,
                        Color::TRANSPARENT,
                        p.roles.assignment,
                        1.2,
                    ));
                }
            }
        }
    }
}
