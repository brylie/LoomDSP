//! The app's accessibility tree, for screen readers, through AccessKit
//! (ADR-0041, `docs/design/ui-layer.md`, section 7).
//!
//! The runtime builds and sends the tree (`kudelma-ui`'s `access_tree.rs`):
//! each panel's elements give their own nodes, and the canvas gives its
//! tiles, controls, ports, and value field as a custom element's nodes
//! (`canvas/access.rs`). What the canvas says comes from the same
//! plain-data models the window draws from (`App::ui_snapshot`, ADR-0021),
//! so it cannot drift from the screen. A screen reader's actions go through
//! the same messages as the pointer.
//!
//! The app's parts:
//!
//! - [`tree`] holds the UI IDs of the canvas's parts and what the app knows
//!   of them for a screen reader. No platform code.
//! - [`actions`] turns an AccessKit `ActionRequest` that reaches the app
//!   into messages. No platform code.
//! - The platform's adapter is `kudelma_ui`'s window shell's, on every
//!   platform: the runtime hands it the tree, and the app hears the screen
//!   reader through `App::accessibility_event` (`runtime_app.rs`).
//! - This file holds what joins them to the app: the [`Event`]s and the
//!   state kept between events ([`Access`]).
//!
//! The runtime builds the tree only while a screen reader listens, after
//! something it reports may have changed, and sends only the nodes that
//! changed. Nodes that show a live value are sent at most every 250 ms.
//! Nothing runs on a timer at rest (ui-layer.md, section 7, rule 7).

use crate::canvas::View;
use crate::places::Places;
use accesskit::ActionRequest;
use kudelma_core::ModuleId;

/// The name of a crossing grid's group (panel-widgets.md, Crossing grid,
/// Screen reader).
pub(crate) const CROSSINGS: &str = "Crossings";

pub(crate) mod actions;
pub(crate) mod tree;

/// The key a widget's ID is made under: its kind, from the panel's
/// description, not from how the widget is drawn, so the kind agrees with
/// the names `locate` takes. `node` is the module that draws `tile`.
fn widget_key(
    graph: &kudelma_core::Graph,
    hierarchy: &kudelma_patch::Hierarchy,
    node: Option<&kudelma_core::Node>,
    tile: u32,
    index: usize,
) -> tree::WidgetKey {
    let control =
        crate::surface::is_control(graph, hierarchy, tile, index) || crate::surface::is_inert(hierarchy, tile, index);
    let described = node.and_then(|node| node.descriptor.panel.widgets.get(index));
    let face = described.is_some_and(|w| w.face_spec().is_some());
    let grid = described.is_some_and(|w| matches!(w.kind, kudelma_core::WidgetKind::Grid { .. }));
    let curve = described.is_some_and(|w| matches!(w.kind, kudelma_core::WidgetKind::Curve { .. }));
    let keys = described.is_some_and(|w| matches!(w.kind, kudelma_core::WidgetKind::Keys { .. }));
    let cases = described.is_some_and(|w| w.kind == kudelma_core::WidgetKind::Cases);
    let show = described.is_some_and(|w| w.shows_grid().is_some());
    let chord = described.and_then(|w| w.picks_chord());
    if let Some((_, field)) = chord {
        tree::WidgetKey::Chord(field.word())
    } else if face {
        tree::WidgetKey::Face
    } else if grid {
        tree::WidgetKey::Grid
    } else if curve {
        tree::WidgetKey::Curve
    } else if keys {
        tree::WidgetKey::Keys
    } else if cases {
        tree::WidgetKey::Cases
    } else if show {
        tree::WidgetKey::Show
    } else if !control {
        tree::WidgetKey::Display(crate::surface::display_word(graph, hierarchy, tile, index))
    } else if node.is_some() {
        tree::WidgetKey::Param
    } else {
        tree::WidgetKey::Exposed
    }
}

#[cfg(test)]
mod tests;

/// What the accessibility layer tells the app.
#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// A screen reader started listening: the canvas builds its nodes from
    /// now on, and the runtime sends the tree.
    Activated,
    /// The screen reader left. Windows and Linux say so; macOS does not
    /// (`accesskit_winit` 0.34.2 drops the event there), so on macOS the
    /// canvas keeps its nodes until the app quits.
    Deactivated,
    /// The messages an action sent have run: the step's release, after
    /// them in the queue (`App::post`).
    Applied,
    /// A screen reader asked for an action on a node of the tree that the
    /// runtime did not carry out itself: the request, and the node's UI ID.
    Action {
        /// The request as the screen reader made it.
        request: ActionRequest,
        /// The UI ID of the node it names.
        target: kudelma_ui_core::UiId,
    },
    /// A screen reader's request on one of the canvas's nodes, which the
    /// canvas hands on whole (section 9, rule 3): the part's UI ID and the
    /// request.
    Canvas {
        /// The part's UI ID.
        id: kudelma_ui_core::UiId,
        /// What the screen reader asks.
        request: kudelma_ui::AccessRequest,
    },
}

/// What the app keeps for a screen reader between events. The runtime
/// builds and sends the tree (`kudelma-ui`'s `access_tree.rs`); the app keeps
/// what only it knows: the canvas's focus and its typed field, and whether
/// the canvas builds its nodes. It outlives the open patch: the window
/// stays when a patch is replaced.
#[derive(Debug, Default)]
pub(crate) struct Access {
    /// True once a screen reader started listening.
    active: bool,
    /// True while the canvas builds its nodes: a screen reader listens, or
    /// a test reads the tree. Otherwise the canvas gives none, and costs
    /// nothing.
    nodes_wanted: bool,
    /// The control with keyboard focus, as its view last reported it: the
    /// view, then the module ID and panel index.
    focus: Option<(View, (u32, usize))>,
    /// A request to focus a control: a key that changes with each request,
    /// the view, and the control. The views act when the key changes: the
    /// one named takes the control, and any other lets go.
    focus_request: (u64, View, Option<(u32, usize)>),
    /// The handle a focus request picks inside a face: a screen reader's
    /// Focus on a handle's slider.
    pub(crate) focus_handle: Option<usize>,
    /// The cell of a step grid the last focus request puts the keys on, as
    /// lane and step.
    pub(crate) focus_cell: Option<(usize, usize)>,
    /// The key of a Keys widget the last focus request puts the keyboard
    /// on, from C.
    pub(crate) focus_piano: Option<u8>,
    /// True when the last focus request puts the keys on a step grid's "+"
    /// cell.
    pub(crate) focus_add_step: bool,
    /// True while the keys are on the focused step grid's "+" cell.
    pub(crate) on_add_step: bool,
    /// The point or segment of a curve the last focus request selects.
    pub(crate) focus_curve: Option<kudelma_canvas::CurvePart>,
    /// True when the last focus request opens the typed field on its cell:
    /// the cell menu's "Set value…".
    pub(crate) focus_typing: bool,
    /// The handle picked inside the focused face, as the canvas last said.
    pub(crate) handle: Option<usize>,
    /// The cell the keyboard is on inside the focused step grid, as the
    /// canvas last said.
    pub(crate) cell: Option<kudelma_canvas::FocusedCell>,
    /// The key the keyboard is on inside the focused Keys widget, from C,
    /// as the canvas last said.
    pub(crate) piano: Option<u8>,
    /// The part selected inside the focused curve, as the canvas last said.
    pub(crate) curve: Option<kudelma_canvas::FocusedCurve>,
    /// The point whose height slider a screen reader focused: the tree
    /// reports that slider, not its place across, while that point is the
    /// one selected.
    pub(crate) curve_level: Option<kudelma_canvas::CurvePart>,
    /// Where the canvas is, with its camera, as of the last update: where a
    /// tile's menu opens when a screen reader asks for it.
    pub(crate) canvas: Option<kudelma_canvas::CanvasView>,
    /// Where the larger view's body is, likewise, while it is open.
    pub(crate) larger: Option<kudelma_canvas::CanvasView>,
    /// The open value field of the canvas or of the Panel pane, as of the
    /// last update.
    pub(crate) typed: Option<kudelma_canvas::CanvasTyped>,
    /// An edit requested for the canvas's open value field.
    typed_request: (u64, Option<kudelma_canvas::TypedRequest>),
    /// The control whose choice list is open, on the canvas or in the Panel
    /// pane, as of the last update.
    pub(crate) list: Option<(u32, usize)>,
    /// A request to open or close a choice list. The view that shows its
    /// control answers it.
    list_request: (u64, Option<kudelma_canvas::ListRequest>),
}

/// A control's accessible name: its parameter's `label` when that has the
/// tile's short `caption` in it, as "Note length" has "Length", and the caption
/// otherwise (ui-layer.md, section 7, rule 18). A player who speaks a control's
/// visible text to voice control still finds it.
fn whole_name(caption: String, label: &str) -> String {
    let short = caption.to_lowercase();
    if !short.is_empty() && label.to_lowercase().contains(&short) {
        label.to_string()
    } else {
        caption
    }
}

impl Access {
    /// The open patch was replaced. Its tiles are new elements, even where a
    /// module ID repeats, so they must get new node IDs: a screen reader
    /// resting on the old module 4 must not read the new one in its place
    /// (ui-layer.md, section 4, rule 4).
    pub(crate) fn patch_replaced(&mut self) {
        // The old patch's module IDs mean nothing in the new one.
        self.focus = None;
        self.focus_request.2 = None;
        self.focus_handle = None;
        self.focus_cell = None;
        self.focus_piano = None;
        self.focus_add_step = false;
        self.on_add_step = false;
        self.focus_curve = None;
        self.curve_level = None;
        self.focus_typing = false;
        self.handle = None;
        self.piano = None;
        self.curve = None;
        self.typed = None;
        self.typed_request.1 = None;
        self.list = None;
        self.list_request.1 = None;
    }

    /// Notes which control of `view` has keyboard focus. `false`, and
    /// nothing changes, when it says that none has while the other view's
    /// control does: one view lets go as the other takes the keys, and
    /// what it says can come after.
    pub(crate) fn set_focus(&mut self, view: View, control: Option<(u32, usize)>) -> bool {
        if control.is_none() && self.focus.is_some_and(|(holder, _)| holder != view) {
            return false;
        }
        self.focus = control.map(|control| (view, control));
        true
    }

    /// Asks every view to let go of the keyboard, with a focus request for
    /// no control, and notes it as let go.
    pub(crate) fn release_canvas_focus(&mut self) {
        self.request_control(None);
    }

    /// The request to open or close a choice list, and its key.
    pub(crate) fn list_request(&self) -> (u64, Option<kudelma_canvas::ListRequest>) {
        self.list_request
    }

    /// Asks the view that shows `control` to open or close its choice list.
    fn request_list(&mut self, control: (u32, usize), open: bool) {
        self.list_request = (
            self.list_request.0 + 1,
            Some(kudelma_canvas::ListRequest { control, open }),
        );
    }

    /// Requests focus on a control of the canvas, or clears the control
    /// focus.
    pub(crate) fn request_control(&mut self, control: Option<(u32, usize)>) {
        self.request_in(View::Canvas, control);
    }

    /// Requests focus on a control of `view`, or clears the control focus.
    pub(crate) fn request_in(&mut self, view: View, control: Option<(u32, usize)>) {
        self.focus_request = (self.focus_request.0 + 1, view, control);
        self.focus = control.map(|control| (view, control));
    }

    /// The control with keyboard focus, as its view last said.
    pub(crate) fn focus(&self) -> Option<(u32, usize)> {
        self.focus.map(|(_, control)| control)
    }

    /// The control of `view` with keyboard focus, as it last said.
    pub(crate) fn focus_in(&self, view: View) -> Option<(u32, usize)> {
        self.focus
            .filter(|(holder, _)| *holder == view)
            .map(|(_, control)| control)
    }

    /// The focus request `view` is shown: its key, and its control when the
    /// request is for that view. A request for the other view is one to let
    /// go.
    pub(crate) fn focus_request(&self, view: View) -> (u64, Option<(u32, usize)>) {
        let (key, asked, control) = self.focus_request;
        (key, control.filter(|_| asked == view))
    }

    /// Forgets what `view` held, when it goes away: its control's focus, and
    /// a request it would take up when it comes back.
    pub(crate) fn view_gone(&mut self, view: View) {
        if self.focus_in(view).is_some() {
            self.focus = None;
        }
        if self.focus_request.1 == view {
            self.focus_request.2 = None;
        }
    }

    /// Latest text action on the open value editor.
    pub(crate) fn typed_request(&self) -> (u64, Option<&kudelma_canvas::TypedRequest>) {
        (self.typed_request.0, self.typed_request.1.as_ref())
    }

    /// True while a screen reader listens.
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    /// True while the canvas builds its nodes.
    pub(crate) fn nodes_wanted(&self) -> bool {
        self.nodes_wanted || self.active
    }

    /// Asks the canvas for its nodes with no screen reader listening, as
    /// a test that reads the tree does.
    #[cfg(any(test, feature = "test-ui"))]
    pub(crate) fn want_nodes(&mut self) {
        self.nodes_wanted = true;
    }
}

impl crate::App {
    /// Where the accessibility tree says the element named `id` is, in the
    /// window, in logical pixels. `None` when the canvas gives no such
    /// node. The control channel's `locate` reads it, so a script and a
    /// screen reader find one element in one place. It builds the canvas's
    /// nodes as the canvas does (`canvas/access.rs`, and in Edit the pane's
    /// `pane/edit/access.rs`), with no screen reader needed and nothing sent.
    pub(crate) fn a11y_bounds(&self, id: &kudelma_ui_core::UiId, places: &Places) -> Option<kudelma_ui_core::Rect> {
        let shown = View::of(id)?;
        let view = places.of(shown)?;
        let mut nodes = kudelma_ui::CustomNodes::default();
        if shown == View::Pane && self.panel_edited() {
            // In Edit the pane gives its items and its grip instead.
            crate::pane::edit::access::edit_nodes(self, &view, &mut nodes);
            return nodes.bounds_of(&id.keys()[shown.id().keys().len()..]);
        }
        let snapshot = self.ui_snapshot();
        let ids = self.a11y_canvas_ids(&snapshot, Some(view));
        // An open list's rows are not located: a script picks by `set`.
        let icons = self.session.icons.map.as_ref();
        crate::canvas::canvas_nodes(
            shown,
            &snapshot,
            &view,
            icons,
            places.typed.as_ref(),
            None,
            &ids,
            &mut nodes,
        );
        nodes.bounds_of(&id.keys()[shown.id().keys().len()..])
    }

    /// The UI IDs of the canvas's widgets and ports, as
    /// [`Self::a11y_widget_ids`] gives them, with the patch map's place
    /// when `view` shows it.
    pub(crate) fn a11y_canvas_ids(
        &self,
        snapshot: &crate::snapshot::UiSnapshot,
        view: Option<kudelma_canvas::CanvasView>,
    ) -> tree::WidgetIds {
        let mut ids = self.a11y_widget_ids(snapshot);
        ids.map = self
            .map_view()
            .zip(view)
            .and_then(|(map, view)| map.bounds(&self.session.scene, view.camera, view.bounds));
        ids
    }

    /// The UI IDs of every tile's panel widgets, from the names that find
    /// them again (`targets.rs`).
    pub(crate) fn a11y_widget_ids(&self, snapshot: &crate::snapshot::UiSnapshot) -> tree::WidgetIds {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let mut ids = tree::WidgetIds::default();
        // The larger view is a modal over the canvas but is no cover for
        // its own widget, whose nodes say what has the keys.
        let owner = self.input_owner();
        if !matches!(
            owner,
            crate::input_owner::InputOwner::Canvas | crate::input_owner::InputOwner::Larger
        ) {
            ids.set_covered();
        }
        ids.focused_port = self.session.outline.focus_port;
        let structure = &self.session.patch_map.structure;
        for tile in &snapshot.tiles {
            ids.neighbours
                .insert(tile.id, crate::outline::neighbours(structure, tile.id));
            if let Some(view) = self.session.scene.module(tile.id) {
                for (output, ports) in [(false, &view.inputs), (true, &view.outputs)] {
                    for (index, port) in ports.iter().enumerate() {
                        let reference = kudelma_canvas::PortRef {
                            module: tile.id,
                            output,
                            index,
                        };
                        let Some(name) = crate::targets::port_name(graph, hierarchy, reference) else {
                            continue;
                        };
                        let row = view.port_row(output, index);
                        let id = tree::tile_id(tile.id)
                            .with(if output { "output" } else { "input" })
                            .with(name);
                        let mut description = crate::outline::port_neighbours(structure, reference, true);
                        if !output
                            && let Some(node) = graph
                                .node(ModuleId(tile.id))
                                .filter(|n| index < n.descriptor.inputs.len())
                        {
                            let plugged = description != "Not connected";
                            if !plugged {
                                // What plays now (ADR-0066).
                                description
                                    .push_str(&format!(", {}", node.descriptor.unplugged_text(index, &node.params)));
                            }
                            let port = (ModuleId(tile.id), index);
                            crate::scene::add_cable_words(
                                &mut description,
                                node.descriptor,
                                graph,
                                port,
                                plugged,
                                false,
                            );
                        }
                        let owner = ModuleId(tile.id);
                        if let Some(port_use) = crate::faces::lamps::port_use(graph, owner, output, index) {
                            description.push_str(&format!(". {}", port_use.words));
                        }
                        let controls = structure
                            .cables
                            .iter()
                            .filter(|wire| wire.from == reference)
                            .map(|wire| wire.to)
                            .collect();
                        ids.ports.insert(
                            (tile.id, output, index),
                            tree::PortNode {
                                id,
                                // The name is the label and what the port
                                // is: "Out, audio output" (canvas
                                // accessibility, rule 20).
                                label: format!(
                                    "{}, {}",
                                    port.label,
                                    crate::scene::port_kind((!view.unknown).then_some(port.signal), output)
                                ),
                                description,
                                row,
                                controls,
                            },
                        );
                    }
                }
            }
            let part = crate::surface::part_tile(hierarchy, tile.id);
            let node = graph.node(ModuleId(part));
            // A slot's controls are its part's: keyed under the part, so a
            // swap makes new elements.
            let under = if part == tile.id {
                tree::tile_id(tile.id)
            } else if let Some(node) = node {
                tree::part_id(tile.id, tree::SlotPart::Module(node.descriptor.id))
            } else if let Some(key) = hierarchy.key_at(&hierarchy.path_of(ModuleId(part))) {
                tree::part_id(tile.id, tree::SlotPart::SubPatch(key))
            } else {
                // A part with no key cannot be told from another: its
                // controls get no IDs, so no nodes, rather than shared ones.
                continue;
            };
            self.add_widget_ids(&mut ids, tile, &under, self.session.scene.module(tile.id));
        }
        // The Panel pane's tile has no node of its own: its widgets sit
        // under the pane's element, keyed by the surface they are on, so
        // going to another level makes new elements.
        if let Some(pane) = &snapshot.pane {
            let under = crate::pane::controls_id().with(pane.tile.id);
            self.add_widget_ids(
                &mut ids,
                &pane.tile,
                &under,
                self.session.pane.scene.module(pane.tile.id),
            );
        }
        // The larger view's widget is its tile's while it is open: the
        // dialog is modal, and the tile it covers gives no nodes.
        if let Some(larger) = &snapshot.larger {
            let under = crate::larger::body_id().with(larger.tile.id);
            self.add_widget_ids(
                &mut ids,
                &larger.tile,
                &under,
                self.session.larger.scene.module(larger.tile.id),
            );
        }
        ids
    }

    /// Adds a tile's panel widgets to `ids`: the ID of each, inside
    /// `under`, and what it is, from `view`, the tile as it is drawn.
    fn add_widget_ids(
        &self,
        ids: &mut tree::WidgetIds,
        tile: &crate::snapshot::Tile,
        under: &kudelma_ui_core::UiId,
        view: Option<&kudelma_canvas::ModuleView>,
    ) {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let node = graph.node(ModuleId(crate::surface::part_tile(hierarchy, tile.id)));
        let widgets = (0..tile.widgets.len()).map(|index| {
            let kind = widget_key(graph, hierarchy, node, tile.id, index);
            (kind, crate::surface::widget_name(graph, hierarchy, tile.id, index))
        });
        ids.add_tile(tile.id, under, widgets);
        if let Some((module, widget)) = self.a11y.focus().filter(|(module, _)| *module == tile.id) {
            ids.set_focus(module, widget);
            ids.focus_handle = self.a11y.handle;
            ids.focus_cell = self.a11y.cell;
            ids.focus_piano = self.a11y.piano;
            ids.focus_add_step = self.a11y.on_add_step;
            ids.focus_curve = self.a11y.curve;
            ids.focus_curve_level =
                self.a11y.curve_level.is_some() && self.a11y.curve_level == self.a11y.curve.map(|curve| curve.part);
        }
        // What each widget is: its kind from the scene its view draws, and
        // its range from the parameter the control moves.
        let views = view.map(|view| view.panel.widgets.as_slice());
        for (index, view) in views.unwrap_or_default().iter().enumerate() {
            // A control with no caption, such as the Mixer's mutes, has only
            // its parameter's ID here, which is no name to say.
            let mut uncaptioned = false;
            let name = if let Some(name) = self.session.chord_lists.name(tile.id, index) {
                // A chord list names the step it edits (p2-modules.md, The
                // chord picker).
                name
            } else if !view.label.is_empty() && !view.level {
                // A caption names its control, except on a box level with a
                // grid's cells, whose caption heads a column: that box is
                // named by its parameter, below (panels.md, Level with a
                // grid's rows).
                view.label.clone()
            } else if let Some(keys) = self
                .session
                .values
                .get(tile.id, index)
                .and_then(|value| value.keys.as_ref())
            {
                // The toolbar is named by its module and the notes it plays:
                // "Keyboard, C4 to B4" (panel-widgets.md, Keys).
                let module = node.map_or("Keys", |node| node.descriptor.name);
                format!("{module}, {}", keys.range_words())
            } else if let kudelma_canvas::WidgetViewKind::Light { beside: Some(port), .. } = view.kind {
                // A lamp beside a jack is named for its port (module-faces.md,
                // A lamp beside one jack).
                node.and_then(|node| node.descriptor.outputs.get(port))
                    .map_or_else(String::new, |port| port.label.to_string())
            } else if matches!(
                view.kind,
                kudelma_canvas::WidgetViewKind::Grid(_)
                    | kudelma_canvas::WidgetViewKind::Ring { .. }
                    | kudelma_canvas::WidgetViewKind::PortMeter { .. }
            ) {
                // A step grid draws no caption: its slot's label names it,
                // as its hover text's title does, never the slot's ID. So
                // does what a meter in a port row measures.
                view.hover.title.clone()
            } else {
                uncaptioned = true;
                crate::surface::widget_name(graph, hierarchy, tile.id, index).unwrap_or_default()
            };
            let of = |part| {
                let target = crate::surface::control_target(
                    graph,
                    hierarchy,
                    tile.id,
                    crate::surface::WidgetIndex(index),
                    part,
                )?;
                let value = graph.node(target.module).map(|node| node.params[target.index]);
                Some((target.spec, value))
            };
            let main = of(kudelma_canvas::ControlPart::Main);
            let about = crate::surface::control_target(
                graph,
                hierarchy,
                tile.id,
                crate::surface::WidgetIndex(index),
                kudelma_canvas::ControlPart::Main,
            )
            .filter(|_| matches!(view.kind, kudelma_canvas::WidgetViewKind::Select { .. }))
            .and_then(|target| self.imported_words(target.module, target.index));
            let second = of(kudelma_canvas::ControlPart::Second);
            // A surface's control keeps the name its user gave it. A module's
            // control with no caption is named by its parameter's label.
            let name = match main {
                // On a surface the grid is named for its surface name, as
                // its hover text's title is (panel-widgets.md, Crossing grid,
                // Exposed on a surface).
                _ if matches!(view.kind, kudelma_canvas::WidgetViewKind::Crossings(_)) && node.is_none() => {
                    view.hover.title.clone()
                }
                _ if matches!(view.kind, kudelma_canvas::WidgetViewKind::Crossings(_)) => CROSSINGS.to_string(),
                Some((spec, _)) if node.is_some() && uncaptioned => spec.label.to_string(),
                Some((spec, _)) if node.is_some() => whole_name(name, spec.label),
                // A scope of the module's state is bound to nothing that
                // could name it, so it has its hover text's title
                // (panel-widgets.md, XY scope, A module's state).
                None if name.is_empty() => view.hover.title.clone(),
                _ => name,
            };
            let value = self.session.values.get(tile.id, index);
            ids.set_detail(
                tile.id,
                index,
                tree::Detail {
                    kind: view.kind.clone(),
                    name,
                    values: [main, second].map(|part| part.and_then(|(_, value)| value)),
                    main: main.map(|(spec, _)| spec),
                    second: second.map(|(spec, _)| spec),
                    reading: value.and_then(|value| value.reading),
                    limit: crate::surface::front_limit(
                        graph,
                        hierarchy,
                        kudelma_core::ModuleId(tile.id),
                        crate::surface::WidgetIndex(index),
                    ),
                    resets_clip: self.meter_takes_click(tile.id, view),
                    // A curve's points, as the canvas draws them.
                    curve: matches!(view.kind, kudelma_canvas::WidgetViewKind::Curve(_))
                        .then(|| self.session.data_widgets.views().curve(tile.id, index).cloned())
                        .flatten(),
                    // A step grid's cells, as the canvas draws them.
                    grid: matches!(view.kind, kudelma_canvas::WidgetViewKind::Grid(_)).then(|| {
                        let shown = self.view_of_tile(tile.id);
                        self.grid_cells(shown, tile.id, index)
                    }),
                    about,
                    keys: value.and_then(|value| value.keys.clone()),
                    crossings: value.and_then(|value| value.crossings.clone()).map(|cells| {
                        let level = of(kudelma_canvas::ControlPart::Level(0)).map(|(spec, _)| spec);
                        tree::CrossingsDetail { cells, level }
                    }),
                },
            );
        }
    }

    /// Where the keys act while the runtime's focus is elsewhere, as the
    /// tree says focus is: the jump list's highlighted option, which the
    /// keys move while the focus stays where the list opened, or an
    /// inspector action, which has no stop of its own (section 7, rules 20
    /// and 27). The Outline's rows are the runtime's stops, and the
    /// canvas's parts its focused parts (`Custom::focused_inner`), so the
    /// runtime reports both.
    pub(crate) fn a11y_focus(&self) -> Option<kudelma_ui_core::UiId> {
        self.jump_focus()
            .or_else(|| self.session.outline.inspector_action.clone())
    }

    /// The runtime's overlay that a screen reader is given, with its role,
    /// its name, and its UI ID: the one that owns the input, by the one
    /// answer the pointer reads too (`Overlays::owner`; section 7, rule
    /// 27). The question is over everything, help over the dialogs it opens
    /// from, and Preferences and the menus below them. `None` while the
    /// owner is not the runtime's.
    pub(crate) fn ours_overlay(&self) -> Option<(accesskit::Role, String, kudelma_ui_core::UiId)> {
        use crate::input_owner::InputOwner;
        match self.input_owner() {
            InputOwner::Question => self.overlays.question.as_ref().map(|question| {
                (
                    accesskit::Role::AlertDialog,
                    question.model().title,
                    crate::overlays::access::question_id(),
                )
            }),
            InputOwner::Help => self.overlays.help.as_ref().map(|help| {
                (
                    accesskit::Role::Dialog,
                    help.model.name.to_string(),
                    crate::overlays::access::help_id(),
                )
            }),
            // The licence chooser, a dialog named by its title with no
            // description (row 3c), over Preferences, which opens it.
            InputOwner::Chooser => self.overlays.chooser.as_ref().map(|chooser| {
                (
                    accesskit::Role::Dialog,
                    chooser.model().title.to_string(),
                    crate::licence_chooser::panel::licence_id(),
                )
            }),
            InputOwner::Preferences => Some((
                accesskit::Role::Dialog,
                "Preferences".to_string(),
                crate::settings::preferences_id(),
            )),
            // The module browser (row 5) and Your patches (row 5b): dialogs
            // around their panels' nodes.
            InputOwner::Browser => (!self.browser_stops().is_empty()).then(|| {
                (
                    accesskit::Role::Dialog,
                    "Add module".to_string(),
                    crate::browser::browser_id(),
                )
            }),
            InputOwner::Patches => (!self.patches_stops().is_empty()).then(|| {
                (
                    accesskit::Role::Dialog,
                    "Your patches".to_string(),
                    crate::patches::patches_id(),
                )
            }),
            InputOwner::TileMenu | InputOwner::ProbeMenu => self
                .runtime_menu()
                .map(|menu| (accesskit::Role::Menu, menu.label, menu.id)),
            _ => None,
        }
    }

    /// A screen reader's SetValue on a slider of the inspector or the
    /// matrix: the messages its item says it sends. `None` for any other
    /// node or action: the runtime carries out the panels' other actions
    /// itself, and every overlay is the runtime's.
    ///
    /// SetValue joins the screen reader's undo group, as on the canvas
    /// (section 7, rule 6).
    fn a11y_panel_action(
        &mut self,
        request: &ActionRequest,
        target: &kudelma_ui_core::UiId,
        at: std::time::Instant,
    ) -> Option<Vec<crate::Message>> {
        // Nothing below a panel that owns the input acts (section 7, rules
        // 24 and 27).
        if request.action != accesskit::Action::SetValue || !self.pointer_reaches_window() {
            return None;
        }
        // A depth box of the runtime's matrix, in percent, as the box
        // reports it.
        if target.is_under(&crate::matrix::panel::matrix_id()) {
            if !self.matrix_owns() {
                return None;
            }
            let item = self.matrix_depth_item(target)?;
            return Some(self.a11y_item_action(&item, request, target, at));
        }
        // A slider of the runtime's inspector, with the number its item
        // reads (section 7, rule 30).
        if target.is_under(&kudelma_ui_core::UiId::panel("inspector")) && self.inspector_ours() {
            let parts = crate::inspector::access::items(&self.inspector_model());
            let item = crate::panel_actions::find(&parts, target)?.clone();
            return Some(self.a11y_item_action(&item, request, target, at));
        }
        None
    }

    /// The messages `item` sends for `request`, after the screen reader's
    /// undo group: SetValue, Increment, and Decrement on a slider join it,
    /// and any other action ends it first, also when it changes nothing
    /// (section 7, rule 6).
    fn a11y_item_action(
        &mut self,
        item: &crate::panel_actions::Item,
        request: &ActionRequest,
        target: &kudelma_ui_core::UiId,
        at: std::time::Instant,
    ) -> Vec<crate::Message> {
        use crate::edits::ReaderEvent;
        let messages = crate::panel_actions::messages(item, request.action, request.data.as_ref());
        // A value set as text is one undo step of its own, as a typed value
        // committed with Enter is, even on a value box whose steps group.
        let typed = matches!(request.data, Some(accesskit::ActionData::Value(_)));
        let joins = item.groups && actions::joins_group(request.action) && !typed;
        if messages.is_empty() {
            if !joins {
                self.reader_event(ReaderEvent::Close);
            }
            return Vec::new();
        }
        self.reader_event(if joins {
            ReaderEvent::Action {
                node: reader_node(target),
                at,
            }
        } else {
            ReaderEvent::Close
        });
        messages
    }

    /// The message for a Click on a part of the window outside the canvas:
    /// a toolbar button that is enabled, one of the right panel's tabs, a
    /// × in the status line, or a developer switch. `None` for any other
    /// node or action, and for a button that is disabled now.
    pub(crate) fn a11y_frame_message(
        &self,
        request: &ActionRequest,
        id: &kudelma_ui_core::UiId,
    ) -> Option<crate::Message> {
        // What a pointer press could not reach, a screen reader's Click
        // does not reach either.
        if request.action != accesskit::Action::Click || !self.pointer_reaches_window() {
            return None;
        }
        // The toolbar, the breadcrumb, and the bar are `kudelma-ui`'s: their
        // Click is the same click a pointer or a key gives (section 3,
        // rule 4).
        if id.is_under(&crate::toolbar::toolbar_id()) {
            return self.toolbar_click(id);
        }
        if id.is_under(&crate::breadcrumb::breadcrumb_id()) {
            return self.breadcrumb_click(id);
        }
        if id.is_under(&crate::stats_bar::stats_id()) {
            return self.bar_click(id);
        }
        if id.is_under(&crate::pane::surface_id()) {
            return self.header_click(id, true);
        }
        self.tabs_click(id)
    }

    /// The messages a screen reader's request that arrived at `at` sends,
    /// for `a11y_act` to post: each is its own update, on the next turn, and
    /// a step's release follows them ([`Event::Applied`]), so its edit joins
    /// the open group. It applies none of them itself.
    ///
    /// A SetValue, Increment, or Decrement joins the screen reader's undo
    /// group, or opens one. Any other action that changes something ends
    /// the group first and is a step of its own.
    pub(crate) fn a11y_action(
        &mut self,
        request: &ActionRequest,
        target: &kudelma_ui_core::UiId,
        at: std::time::Instant,
    ) -> Vec<crate::Message> {
        use crate::edits::ReaderEvent;
        // A held arrow key owns the edit in progress, and may step again.
        // A second owner would share its undo step, so the action waits:
        // it does nothing, as Undo does nothing while a key is held.
        if self.session.edits.arrow_group() == crate::edits::ArrowGroup::Held {
            return Vec::new();
        }
        // A part of the open panel, or of the overlay that owns the input,
        // acts as its item says.
        if let Some(messages) = self.a11y_panel_action(request, target, at) {
            return messages;
        }
        // The runtime's question owns the input over everything (row 3b):
        // a Click on an answer gives it, and Focus moves the runtime's
        // focus there, as Tab would.
        if let Some(id) = Some(target)
            .filter(|id| {
                id.is_under(&crate::overlays::access::question_id())
                    || id.is_under(&crate::overlays::access::help_id())
                    || (self.session.larger.shown.is_some()
                        && id.is_under(&crate::larger::larger_id())
                        && !id.is_under(&crate::larger::body_id()))
                    || id.is_under(&crate::licence_chooser::panel::licence_id())
                    || id.is_under(&crate::settings::preferences_id())
                    || self.runtime_menu().is_some_and(|menu| id.is_under(&menu.id))
                    || (!self.browser_stops().is_empty() && id.is_under(&crate::browser::browser_id()))
                    || (!self.patches_stops().is_empty() && id.is_under(&crate::patches::patches_id()))
                    || (self.inspector_owns() && id.is_under(&crate::inspector::panel::inspector_id()))
                    || (self.matrix_owns() && id.is_under(&crate::matrix::panel::matrix_id()))
            })
            .cloned()
        {
            // A step the runtime carried out on its own slider or select
            // joins the screen reader's group there; only a Click or a
            // Focus ends it (section 7, rule 6).
            if matches!(request.action, accesskit::Action::Click | accesskit::Action::Focus) {
                self.reader_event(ReaderEvent::Close);
            }
            return match request.action {
                accesskit::Action::Click => self
                    .question_click(&id)
                    .or_else(|| self.help_click(&id))
                    .or_else(|| self.larger_click(&id))
                    .or_else(|| self.chooser_click(&id))
                    .or_else(|| self.preferences_click(&id))
                    .or_else(|| self.menu_click(&id))
                    .or_else(|| self.browser_click(&id))
                    .or_else(|| self.patches_click(&id))
                    .or_else(|| self.inspector_click(&id))
                    .or_else(|| self.matrix_click(&id))
                    .into_iter()
                    .collect(),
                accesskit::Action::Focus
                    if self.our_stops().contains(&id)
                        || (self.inspector_owns() && id.is_under(&crate::inspector::panel::inspector_id()))
                        || (self.matrix_owns() && id.is_under(&crate::matrix::panel::matrix_id())) =>
                {
                    // The inspector sits beside the canvas, not over it: a
                    // knob that had the keys lets go, as on the canvas's
                    // own Focus path, so only the field has them.
                    if id.is_under(&crate::inspector::panel::inspector_id()) {
                        self.a11y.release_canvas_focus();
                    }
                    self.effect(kudelma_ui::Effects::focus(id));
                    Vec::new()
                }
                _ => Vec::new(),
            };
        }
        // An open panel owns input, as it does for the pointer: the
        // canvas behind it does not change. The larger view's own widget
        // acts, as it does on its tile.
        if !self.reader_reaches(target) {
            return Vec::new();
        }
        // In Edit, the items of the pane's panel and its grip are what can
        // have the focus, and no control (section 7, rule 33).
        if self.is_edited_part(target) {
            if request.action == accesskit::Action::Focus {
                self.reader_event(ReaderEvent::Close);
                self.edit_access_focus(target);
            }
            return Vec::new();
        }
        let snapshot = self.ui_snapshot();
        let ids = self.a11y_widget_ids(&snapshot);
        if let Some(id) = Some(target.clone()) {
            if matches!(request.action, accesskit::Action::Focus | accesskit::Action::Click)
                && self.right_tab == crate::matrix::Tab::Outline
                && snapshot.outline.iter().any(|row| row.id == id)
            {
                return vec![crate::Message::OutlineRow(id)];
            }
            if request.action == accesskit::Action::Focus
                && let Some((&(module, output, index), _)) = ids.ports.iter().find(|(_, port)| port.id == id)
            {
                self.focus_canvas_port(kudelma_canvas::PortRef { module, output, index });
                return Vec::new();
            }
            if request.action == accesskit::Action::Click
                && let Some(message) = self.jump_action(&id)
            {
                return vec![message];
            }
        }
        // Focus on one of the runtime's stops (a toolbar button, a
        // breadcrumb entry, a ×, a developer switch) moves the runtime's
        // focus there, as Tab would, through a focus effect (ui-layer.md,
        // section 7, rule 6). Only a stop that shows now.
        if request.action == accesskit::Action::Focus
            && let Some(id) = Some(target)
            && self.our_stops().contains(id)
        {
            let id = id.clone();
            // A focus move ends the screen reader's undo group, as it does
            // on the canvas, so a later step starts its own.
            self.reader_event(crate::edits::ReaderEvent::Close);
            // The canvas lets go of the keyboard, selecting nothing, so the
            // bar's keys are the bar's (section 6, rule 1). Always, even
            // when the canvas has reported no focus: a request still on its
            // way would otherwise land on the next frame and take the keys
            // back. With no focus, a request for no control does nothing.
            // The canvas's answer, `FocusChanged(None)`, clears the app's
            // copy on its frame; it is cleared here too, so the next key
            // already sees it.
            self.a11y.release_canvas_focus();
            // The right column's own keyboard parts let go too: the tree
            // reports their focus before the runtime's, so an outline row
            // or an inspector action would keep the screen reader's.
            self.session.outline.active = false;
            self.session.outline.inspector_action = None;
            self.session.outline.close_jump();
            self.effect(kudelma_ui::Effects::focus(id));
            return Vec::new();
        }
        // Focus on the Panel pane itself focuses it with no control, as
        // Escape on a control does.
        if request.action == accesskit::Action::Focus && *target == View::Pane.id() {
            self.reader_event(crate::edits::ReaderEvent::Close);
            self.pane_event(kudelma_canvas::CanvasEvent::PointerDown);
            if self.panel_edited() {
                self.focus_edit(None);
            } else {
                self.a11y.request_in(View::Pane, None);
            }
            return Vec::new();
        }
        // Focus on the canvas itself enters it as Tab from nothing does:
        // with no part to hold the keys, its first tile in reading order is
        // selected, and the canvas takes the focus (section 6, rule 1).
        if request.action == accesskit::Action::Focus && *target == crate::canvas::canvas_id() {
            self.reader_event(crate::edits::ReaderEvent::Close);
            let first = (!self.canvas_has_a_part())
                .then(|| self.session.scene.reading_order().first().map(|tile| tile.id))
                .flatten();
            if !self.canvas_has_focus() && (first.is_some() || self.canvas_has_a_part()) {
                self.effect(kudelma_ui::Effects::focus(crate::canvas::canvas_id()));
            }
            // A screen reader's Focus counts as the keyboard: the tile it
            // selects, or the one already selected, shows the focus ring.
            self.focus_by_key = true;
            return first
                .map(|module| crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![module])))
                .into_iter()
                .collect();
        }
        if request.action == accesskit::Action::Focus {
            // Focus on a control moves the canvas's keyboard focus there.
            // The canvas selects the control's tile as a press on it does.
            // It changes nothing in the patch, and Focus on a tile does
            // nothing (ui-layer.md, section 7, rules 9 and 20).
            if let Some(control) = actions::focus_target(&snapshot, &ids, target) {
                let inside = Inside {
                    handle: actions::focus_handle(&ids, target),
                    cell: actions::focus_cell(&ids, target),
                    curve: actions::focus_curve(&ids, target),
                };
                self.focus_canvas_control(control, inside);
                self.a11y.focus_piano = actions::focus_piano(&ids, target);
                self.a11y.focus_add_step = matches!(ids.find_piece(target), Some((.., tree::Piece::AddStep)));
            }
            return Vec::new();
        }
        // A button, a tab, or a switch outside the canvas sends the message
        // its press sends. A part of the canvas never comes here: the
        // canvas hands its requests on as `Event::Canvas`.
        let Some(message) = self.a11y_frame_message(request, target) else {
            return Vec::new();
        };
        let _ = at;
        self.reader_event(ReaderEvent::Close);
        vec![message]
    }

    /// Moves the keyboard focus to `control` in the view that shows it, and
    /// inside it to a face's handle or a step grid's cell, as lane and
    /// step, for a screen reader.
    fn focus_canvas_control(&mut self, control: (u32, usize), inside: Inside) {
        let Inside { handle, cell, curve } = inside;
        let view = self.view_of_tile(control.0);
        self.a11y.focus_request = (self.a11y.focus_request.0 + 1, view, Some(control));
        self.a11y.focus_handle = handle;
        self.a11y.focus_cell = cell;
        self.a11y.focus_piano = None;
        self.a11y.focus_add_step = false;
        self.a11y.focus_curve = curve.map(|(part, _)| part);
        // A Focus on a point's height reports that slider, not its place
        // across, until the keys move the selection.
        self.a11y.curve_level = curve.filter(|&(_, level)| level).map(|(part, _)| part);
        self.a11y.focus_typing = false;
        self.effect(kudelma_ui::Effects::redraw());
        // The keys go with the focus, by the path a press on the canvas
        // takes: the matrix lets go of them, and a text field that has them
        // closes, leaving its draft as a press leaves it (dropped,
        // unsubmitted). A press closes the field itself; with no press, the
        // app closes it, then reads focus back as after a press.
        match view {
            View::Canvas => self.canvas_event(kudelma_canvas::CanvasEvent::PointerDown),
            View::Pane => self.pane_event(kudelma_canvas::CanvasEvent::PointerDown),
            View::Larger => self.larger_event(kudelma_canvas::CanvasEvent::PointerDown),
        }
        // The runtime's focus goes to the view, which then reports the
        // control as the focused part.
        if !self.view_has_focus(view) {
            self.effect(kudelma_ui::Effects::focus(view.id()));
        }
    }

    /// Opens the typed field on cell `cell`, as lane and step, of the step
    /// grid `control`, with the keys inside the grid on that cell: the
    /// cell menu's "Set value…" (panel-widgets.md, Step grid, Context
    /// menu). The focus goes to the canvas as a screen reader's Focus on
    /// the cell takes it.
    pub(crate) fn type_on_cell(&mut self, control: (u32, usize), cell: (usize, usize)) {
        self.focus_canvas_control(
            control,
            Inside {
                cell: Some(cell),
                ..Inside::default()
            },
        );
        self.a11y.focus_typing = true;
    }

    /// Opens or closes a control's choice list for a screen reader's Expand or
    /// Collapse on the select `id` (section 7, rule 15). Expand takes the
    /// focus to the select, as Focus does, since the list is open only while
    /// its select has the keys.
    fn expand_canvas_list(
        &mut self,
        snapshot: &crate::snapshot::UiSnapshot,
        ids: &tree::WidgetIds,
        id: &kudelma_ui_core::UiId,
        open: bool,
    ) {
        let Some(control) = actions::select_target(snapshot, ids, id) else {
            return;
        };
        self.reader_event(crate::edits::ReaderEvent::Close);
        if open {
            self.focus_canvas_control(control, Inside::default());
        }
        self.a11y.request_list(control, open);
        self.effect(kudelma_ui::Effects::redraw());
    }

    /// The messages for a screen reader's `request` on the canvas's part
    /// `id`, which arrived at `at`, as the canvas hands it on (section 9,
    /// rule 3). The same messages a pointer or a key sends (section 7,
    /// rule 6): a SetValue, Increment, or Decrement joins the screen
    /// reader's undo group, and any other action that changes something
    /// ends the group first and is a step of its own.
    fn a11y_canvas_action(
        &mut self,
        id: &kudelma_ui_core::UiId,
        request: &kudelma_ui::AccessRequest,
        at: std::time::Instant,
    ) -> Vec<crate::Message> {
        use crate::edits::ReaderEvent;
        use kudelma_ui::access::Action as Asked;
        // A held arrow key owns the edit in progress (`a11y_action`).
        if self.session.edits.arrow_group() == crate::edits::ArrowGroup::Held {
            return Vec::new();
        }
        if !self.reader_reaches(id) {
            return Vec::new();
        }
        if self.is_edited_part(id) {
            self.reader_event(ReaderEvent::Close);
            return self.edit_access_message(id, request).into_iter().collect();
        }
        let snapshot = self.ui_snapshot();
        let ids = self.a11y_widget_ids(&snapshot);
        if self.typed_field_action(&ids, id, request) {
            return Vec::new();
        }
        let action = match request.action {
            Asked::Click => accesskit::Action::Click,
            Asked::Increment => accesskit::Action::Increment,
            Asked::Decrement => accesskit::Action::Decrement,
            Asked::SetValue => accesskit::Action::SetValue,
            Asked::ShowContextMenu => accesskit::Action::ShowContextMenu,
            // A step grid's scrollbar pages with these.
            Asked::ScrollLeft => accesskit::Action::ScrollLeft,
            Asked::ScrollRight => accesskit::Action::ScrollRight,
            Asked::Expand | Asked::Collapse => {
                self.expand_canvas_list(&snapshot, &ids, id, request.action == Asked::Expand);
                return Vec::new();
            }
            // The canvas's parts offer none of the rest.
            _ => return Vec::new(),
        };
        // ShowContextMenu on a tile opens its menu at the tile's top-left
        // corner, as the menu key does (section 6, rule 8). On a control or
        // a display it opens the same menu for that widget (panels.md,
        // Canvas context menu).
        if action == accesskit::Action::ShowContextMenu {
            let Some((module, widget, cell, point)) = actions::menu_target(&ids, id) else {
                return Vec::new();
            };
            // In the larger view it opens at the cell, or else at the corner
            // of the widget, whose tile has no frame there.
            let shown = match self.view_of_tile(module) {
                View::Larger => widget
                    .and_then(|widget| {
                        let tile = self.session.larger.scene.module(module)?;
                        let corner = tile.widget_bounds(widget)?.position();
                        Some(match (&tile.panel.widgets.get(widget)?.kind, cell) {
                            (kudelma_canvas::WidgetViewKind::Grid(view), Some((lane, step))) => {
                                let place = kudelma_canvas::GridPlace::new(corner, 0);
                                view.cell_rect(place, lane, step).position()
                            }
                            _ => corner,
                        })
                    })
                    .zip(self.a11y.larger),
                _ => (snapshot.tiles.iter().find(|tile| tile.id == module))
                    .map(|tile| kudelma_ui_core::Point::new(tile.bounds.x, tile.bounds.y))
                    .zip(self.a11y.canvas),
            };
            let Some((corner, view)) = shown else {
                return Vec::new();
            };
            let corner = view.camera.to_screen(corner);
            let event = kudelma_canvas::CanvasEvent::TileMenu {
                module,
                widget,
                at: kudelma_ui_core::Point::new(view.bounds.x + corner.x, view.bounds.y + corner.y),
                area: view.bounds,
                cell,
                point,
                by_key: true,
            };
            self.reader_event(ReaderEvent::Close);
            return vec![crate::Message::Canvas(event)];
        }
        // A Click on a meter of the pane resets its clip light and its peak,
        // as a double-click does, and says so.
        if action == accesskit::Action::Click
            && let Some((tile, widget, tree::Piece::Whole)) = ids.find_piece(id)
            && let Some(message) = self.meter_click(tile, widget)
        {
            self.reader_event(ReaderEvent::Close);
            return vec![message];
        }
        // A Click on an option of the open list picks it and closes the
        // list, as a press on its row does. With the list closed the node
        // is gone, and the request does nothing.
        if action == accesskit::Action::Click
            && let Some((module, widget, tree::Piece::Option(_))) = ids.find_piece(id)
            && actions::is_select(&ids, module, widget)
        {
            if self.a11y.list != Some((module, widget)) {
                return Vec::new();
            }
            self.a11y.request_list((module, widget), false);
            self.effect(kudelma_ui::Effects::redraw());
        }
        let number = match &request.value {
            Some(kudelma_ui::AccessValue::Number(number)) => Some(*number),
            _ => None,
        };
        let asked = actions::CanvasRequest { id, action, number };
        let messages = actions::messages(&snapshot, &ids, asked);
        if messages.is_empty() {
            // A Click that changes nothing, such as one on the option
            // already chosen, still ends an open group, as a pointer
            // press does. A node that is gone ends nothing.
            if !actions::joins_group(action) && actions::names_a_part(&ids, id) {
                self.reader_event(ReaderEvent::Close);
            }
            return Vec::new();
        }
        // The group is kept by the node's ID, as before. A scroll is no
        // edit, and an app list's pick is the app's own step, so each ends
        // a group as any other action does.
        let node = reader_node(id);
        self.reader_event(if actions::joins_group(action) && !actions::joins_no_group(&ids, id) {
            ReaderEvent::Action { node, at }
        } else {
            ReaderEvent::Close
        });
        messages
    }

    /// Applies a screen reader's text action to the canvas's open value
    /// field, when `id` names it. True when it named the field, whether or
    /// not the action could be used.
    fn typed_field_action(
        &mut self,
        ids: &tree::WidgetIds,
        id: &kudelma_ui_core::UiId,
        request: &kudelma_ui::AccessRequest,
    ) -> bool {
        use kudelma_ui::AccessValue;
        use kudelma_ui::access::Action;
        let Some(typed) = &self.a11y.typed else { return false };
        if tree::typed_field_id(ids, typed).as_ref() != Some(id) {
            return false;
        }
        // A place in characters, as the screen reader gives it, as a byte
        // offset in the text, as the canvas's editor keeps it.
        let byte = |at: usize| {
            typed
                .text
                .char_indices()
                .map(|(index, _)| index)
                .chain(std::iter::once(typed.text.len()))
                .nth(at)
        };
        let edit = match (request.action, &request.value) {
            (Action::SetTextSelection, Some(AccessValue::Selection { anchor, caret })) => {
                let (Some(anchor), Some(caret)) = (byte(*anchor), byte(*caret)) else {
                    return true;
                };
                kudelma_canvas::TypedEdit::Select { anchor, caret }
            }
            (Action::ReplaceSelectedText, Some(AccessValue::Text(text))) => {
                kudelma_canvas::TypedEdit::Replace(text.clone())
            }
            _ => return true,
        };
        self.a11y.typed_request.0 += 1;
        self.a11y.typed_request.1 = Some(kudelma_canvas::TypedRequest {
            control: (typed.module, typed.widget),
            text: typed.text.clone(),
            edit,
        });
        self.effect(kudelma_ui::Effects::redraw());
        true
    }

    /// Carries out a screen reader's action that arrived at `at`: its
    /// messages are posted, each its own update on the next turn, and the
    /// step's release follows them ([`Event::Applied`]), so its edit joins
    /// the open group. With no message, the tree shows what changed at once.
    /// True when the action sent a message.
    pub(crate) fn a11y_act(
        &mut self,
        request: &ActionRequest,
        target: &kudelma_ui_core::UiId,
        at: std::time::Instant,
    ) -> bool {
        let messages = self.a11y_action(request, target, at);
        if messages.is_empty() {
            return false;
        }
        for message in messages {
            self.post(message);
        }
        self.post(crate::Message::A11y(Event::Applied));
        true
    }

    /// Focuses the canvas's part `id`, for a focus effect that named it, by
    /// the path a screen reader's Focus on its node takes: a control's tile
    /// is selected and the control takes the keys, and a port is followed
    /// (section 7, rule 20). Its messages run on the next turn.
    pub(crate) fn focus_canvas_part(&mut self, id: &kudelma_ui_core::UiId) {
        let request = ActionRequest {
            action: accesskit::Action::Focus,
            target_tree: accesskit::TreeId::ROOT,
            // The target is the UI ID; the node ID is not read.
            target_node: accesskit::NodeId(0),
            data: None,
        };
        let now = self.clock.now();
        for message in self.a11y_action(&request, id, now) {
            self.post(message);
        }
    }

    /// True when `id` names a part of the canvas a focus effect can focus:
    /// a control, a piece of one, or a port, shown now and not under a
    /// panel that owns the input. A tile is not one: Focus on a tile does
    /// nothing (section 7, rule 9), so a focus effect on a tile is dropped.
    /// To put the focus on a tile, select it with
    /// `Message::Canvas(CanvasEvent::Select(..))`: with nothing else
    /// focused, the canvas takes the focus (`App::canvas_takes_focus`); with
    /// a panel's part focused, send `Effects::unfocus` too (ui-layer.md,
    /// section 9, rule 6).
    pub(crate) fn canvas_part_takes_focus(&self, id: &kudelma_ui_core::UiId) -> bool {
        if !self.reader_reaches(id) {
            return false;
        }
        if self.is_edited_part(id) {
            return self.session.pane.edit_stop_of(id).is_some();
        }
        let snapshot = self.ui_snapshot();
        let ids = self.a11y_widget_ids(&snapshot);
        actions::focus_target(&snapshot, &ids, id).is_some() || ids.ports.values().any(|port| port.id == *id)
    }

    /// Carries out a screen reader's request on the canvas's part `id`,
    /// which the canvas handed on at `at`, as [`Self::a11y_act`] does for
    /// the rest.
    fn a11y_canvas_act(
        &mut self,
        id: &kudelma_ui_core::UiId,
        request: &kudelma_ui::AccessRequest,
        at: std::time::Instant,
    ) {
        let messages = self.a11y_canvas_action(id, request, at);
        if messages.is_empty() {
            return;
        }
        for message in messages {
            self.post(message);
        }
        self.post(crate::Message::A11y(Event::Applied));
    }

    /// Handles the accessibility layer's events. Actions go through the same
    /// messages as the pointer, so undo, MIDI feedback, and autosave see
    /// them as ordinary edits.
    pub(crate) fn a11y_event(&mut self, event: Event) {
        match event {
            Event::Activated => self.a11y.active = true,
            Event::Deactivated => self.a11y.active = false,
            Event::Action { request, target } => {
                let now = self.clock.now();
                self.a11y_act(&request, &target, now);
            }
            Event::Canvas { id, request } => {
                let now = self.clock.now();
                self.a11y_canvas_act(&id, &request, now);
            }
            Event::Applied => {
                // The step's release, at once: the group now waits for the
                // next.
                self.reader_event(crate::edits::ReaderEvent::Applied);
            }
        }
    }
}

/// The key a screen reader's undo group keeps a control by: the same for
/// one element while it exists, from its UI ID (ui-layer.md, section 7,
/// rule 6).
fn reader_node(id: &kudelma_ui_core::UiId) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hash);
    hash.finish()
}

/// Where a screen reader's Focus puts the keys inside a canvas control: a
/// face's handle, a step grid's cell as lane and step, or a curve's point
/// or segment, with true for a point's height slider.
#[derive(Debug, Clone, Copy, Default)]
struct Inside {
    /// The handle picked inside a face.
    handle: Option<usize>,
    /// The cell of a step grid, as lane and step.
    cell: Option<(usize, usize)>,
    /// The part of a curve, and true for a point's height.
    curve: Option<(kudelma_canvas::CurvePart, bool)>,
}
