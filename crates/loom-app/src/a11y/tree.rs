//! The UI IDs of the canvas's parts, and what the app knows of them for a
//! screen reader: each tile's widgets and ports, keyed by what they show
//! (ui-layer.md, section 4), what each widget is, and where the canvas's
//! own focus is. The runtime builds and sends the tree (`loom-ui`'s
//! `access_tree.rs`); the canvas gives its nodes from these
//! (`canvas/access.rs`).
//!
//! No platform code: this builds and is tested on every OS.

use crate::snapshot::UiSnapshot;
use loom_canvas::{PortRef, Reading, WidgetViewKind};
use loom_core::ParamSpec;
use loom_ui_core::{IdKey, UiId};
use std::collections::BTreeMap;

/// The UI ID of the canvas. Every tile's ID is inside it.
pub(crate) fn canvas_id() -> UiId {
    UiId::panel("canvas")
}

/// The UI ID of a tile: the canvas, then the tile's flat module ID
/// (ui-layer.md, section 4).
pub(crate) fn tile_id(module: u32) -> UiId {
    canvas_id().with(module)
}

/// The module of the tile `id` names, if it names a tile and nothing
/// inside one.
pub(crate) fn tile_of(id: &UiId) -> Option<u32> {
    match id.keys() {
        [_, IdKey::Number(module)] if id.is_under(&canvas_id()) => u32::try_from(*module).ok(),
        _ => None,
    }
}

/// What fills a slot: the key of a slot's part in a UI ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotPart<'a> {
    /// A module, by its module type ID.
    Module(&'a str),
    /// A sub-patch, by its definition's key in the patch.
    SubPatch(&'a str),
}

/// The ID the controls of a slot tile sit in: the slot's flat ID, then its
/// part (ui-layer.md, section 4). When the slot swaps its part, the new
/// part's controls are new elements, even where a name repeats, so a screen
/// reader does not read the new filter's cutoff as the old one's.
pub(crate) fn part_id(slot: u32, part: SlotPart<'_>) -> UiId {
    match part {
        SlotPart::Module(kind) => tile_id(slot).with(kind),
        // Two keys, so a sub-patch named like a module type is not it.
        SlotPart::SubPatch(key) => tile_id(slot).with("subpatch").with(key),
    }
}

/// What kind of item a panel widget is, which is the kind word in its UI
/// ID (ui-layer.md, section 4, rule 2). The app decides it from the panel's
/// description, as `targets.rs` does, never from how the widget is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WidgetKey {
    /// A module's own control, bound to a parameter.
    Param,
    /// A control on a sub-patch's surface.
    Exposed,
    /// A widget that only shows a value: a light, a meter, a scope. It
    /// carries its kind's word (`targets::display_word`), so a meter and
    /// the level history beside it, which show the same output, have IDs
    /// of their own.
    Display(&'static str),
    /// A module face: one per panel, keyed `face` (module-faces.md, Its
    /// accessibility nodes).
    Face,
    /// A step grid, keyed by its slot: a group whose lanes and cells are
    /// its pieces (panel-widgets.md, Step grid, Screen reader). It holds no
    /// live value, so it can hold the focus.
    Grid,
    /// A curve, keyed by its slot (panel-widgets.md, Curve). It holds no
    /// live value, but it is no focus stop either: it has nothing to do
    /// with the keys yet.
    Curve,
    /// A step grid's attribute picker, keyed `show` and its grid's slot: an
    /// app list, not a parameter or a display (panel-widgets.md, Step
    /// attributes).
    Show,
    /// A chord list, keyed `chord`, its field's word, and its grid's slot:
    /// an app list that edits the grid's current cell (p2-modules.md, The
    /// chord picker).
    Chord(&'static str),
}

impl WidgetKey {
    /// The kind word, as the control channel's prefixes name it.
    fn word(self) -> &'static str {
        match self {
            Self::Param => "param",
            Self::Exposed => "exposed",
            Self::Display(_) => "display",
            Self::Face => "face",
            Self::Grid => "grid",
            Self::Curve => "curve",
            Self::Show => "show",
            Self::Chord(_) => "chord",
        }
    }
}

/// The UI IDs of the panel widgets on each tile, in panel order.
///
/// A widget's key is its kind and the name it is bound to, not its place in
/// the panel. A widget with no name has no ID and no node.
#[derive(Debug, Clone, Default)]
pub(crate) struct WidgetIds {
    /// Each tile's widget IDs, in panel order.
    ids: BTreeMap<u32, Vec<Option<UiId>>>,
    /// What each widget is, by tile and panel index.
    details: BTreeMap<(u32, usize), Detail>,
    /// The ports, by their stable identity.
    pub(crate) ports: BTreeMap<(u32, bool, usize), PortNode>,
    /// The ID each tile's widgets sit in.
    under: BTreeMap<u32, UiId>,
    /// The neighbours of each tile in the level.
    pub(crate) neighbours: BTreeMap<u32, String>,
    /// Bounds of the map image, when it is visible.
    pub(crate) map: Option<loom_ui_core::Rect>,
    /// The canvas port receiving follow commands.
    pub(crate) focused_port: Option<PortRef>,
    /// The widgets that only show a value, which can move on its own.
    live: std::collections::BTreeSet<UiId>,
    /// The control with keyboard focus on the canvas, if one has it.
    focus: Option<(u32, usize)>,
    /// The handle picked inside the focused face, whose axis slider is the
    /// focused part (module-faces.md, Its accessibility nodes).
    pub(crate) focus_handle: Option<usize>,
    /// The cell the keys are on inside the focused step grid, and whether
    /// it is grabbed: that cell's node is the focused part.
    pub(crate) focus_cell: Option<loom_canvas::FocusedCell>,
    /// True while a panel or a menu lies over the window, so a pointer
    /// press reaches nothing below it.
    covered: bool,
}

/// The graph description and bounds of an input or output port.
#[derive(Debug, Clone)]
pub(crate) struct PortNode {
    pub(crate) id: UiId,
    pub(crate) label: String,
    pub(crate) description: String,
    /// The port's row, its pointer target (`ModuleView::port_row`), in
    /// world units: the node's bounds.
    pub(crate) row: loom_ui_core::Rect,
    pub(crate) controls: Vec<PortRef>,
}

/// What a panel widget is, beyond what the snapshot says of it: enough to
/// give it a role, a name, and a value in its parameter's own range. It
/// comes from the scene the canvas draws and from the parameter the control
/// moves, so the tree and the screen have one source (ui-layer.md, section
/// 7, rule 1).
#[derive(Debug, Clone)]
pub(crate) struct Detail {
    /// The widget as the canvas draws it, with its options and steps.
    pub kind: WidgetViewKind,
    /// Its name: the caption, or the name it is bound to when the panel
    /// gives it no caption, as for most meters and scopes.
    pub name: String,
    /// The parameter it moves, as the control maps it. `None` for a widget
    /// that only shows a value.
    pub main: Option<ParamSpec>,
    /// The second parameter of an XY pad or a range.
    pub second: Option<ParamSpec>,
    /// The exact values of `main` and `second` now. A place on the control
    /// rounds, so two values can share one.
    pub values: [Option<f32>; 2],
    /// A meter's number, from the code that wrote its text. `None` when
    /// the text names no single number, and for other widgets.
    pub reading: Option<Reading>,
    /// The range the front panel keeps its parameter in, where that cuts
    /// the control's own range (`surface::front_limit`).
    pub limit: Option<String>,
    /// A Click resets its clip light and its peak: a meter of the Panel pane
    /// that has one. A tile's is reset from the inspector.
    pub resets_clip: bool,
    /// A step grid's cells as the canvas draws them, with its chords in
    /// spoken words. `None` for every other widget.
    pub grid: Option<GridCells>,
    /// What a select's choice plays, said after its value: the Scale and
    /// Tuning module's Imported says which tuning, or that none is imported
    /// yet. `None` for every other widget.
    pub about: Option<String>,
}

/// What a step grid shows, for its nodes: the cells the canvas draws, so a
/// step past a lane's length has no node, and each chord as a screen reader
/// says it.
#[derive(Debug, Clone, Default)]
pub(crate) struct GridCells {
    /// Each lane's drawn cells, from the data the canvas draws.
    pub data: loom_canvas::GridData,
    /// Each chord lane's cells in spoken words ("B flat major, module
    /// setting", "continues A minor"), one for each drawn step; empty for a
    /// lane of another kind.
    pub spoken: Vec<Vec<Option<String>>>,
    /// The first step in view, on a grid scrolled past its first steps.
    pub first: usize,
}

impl GridCells {
    /// How many cells lane `lane` draws: its length, with the steps
    /// scrolled out of view, as the keys move (`loom-canvas`'s
    /// `grid_drawn`). Cell names and set sizes count them all.
    pub(crate) fn drawn(&self, lane: usize) -> usize {
        self.data.lanes.get(lane).map_or(0, Vec::len)
    }

    /// The steps of lane `lane` in view, which alone have nodes: from the
    /// first column to the last, no farther than the lane draws
    /// (panel-widgets.md, Step grid, Screen reader).
    pub(crate) fn in_view(&self, across: u8, lane: usize) -> std::ops::Range<usize> {
        let drawn = self.drawn(lane);
        let end = drawn.min(self.first + usize::from(across));
        self.first.min(end)..end
    }

    /// The last step the first column can show: the longest lane less the
    /// steps the grid draws across, or 0 when every lane fits.
    pub(crate) fn last_first(&self, across: u8) -> usize {
        loom_canvas::GridView::extent(&self.data).saturating_sub(usize::from(across))
    }
}

/// Which node of a widget an ID names. Most widgets are one node. An XY
/// pad and a range hold one slider per value, a radio or segmented control
/// holds one radio button per option, and a select's open list holds one
/// list box option per choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Piece {
    /// The widget's own node.
    Whole,
    /// The slider of the first value: `x`, or `low`.
    Main,
    /// The slider of the second value: `y`, or `high`.
    Second,
    /// The radio button, or the list box option, with this index.
    Option(usize),
    /// One axis of a face's handle, counted across the face's handles in
    /// order: a slider that moves the axis's knob twin (module-faces.md, A
    /// face as a panel widget).
    Axis(usize),
    /// A lane of a step grid of more than one lane: a group of its cells.
    Lane(usize),
    /// One cell of a step grid: its lane and its step, from 0.
    Cell {
        /// The lane, top first.
        lane: usize,
        /// The step, from the lane's first.
        step: usize,
    },
    /// A step grid's scrollbar: a slider of the first step in view, there
    /// only while the grid has steps out of view (panel-widgets.md, Step
    /// grid, Screen reader).
    Bar,
}

/// The keys a piece adds to its widget's ID. They are names, so they never
/// collide with the number that counts a second widget on the same value.
fn piece_keys(kind: &WidgetViewKind, piece: Piece) -> Option<(&'static str, Option<u64>)> {
    let range = matches!(kind, WidgetViewKind::Range { .. });
    match piece {
        Piece::Whole => None,
        Piece::Main => Some((if range { "low" } else { "x" }, None)),
        Piece::Second => Some((if range { "high" } else { "y" }, None)),
        Piece::Option(index) => Some(("option", Some(index as u64))),
        // Named by its parameter, which `piece_id` reads from the face.
        Piece::Axis(_) => None,
        // Keyed by the lane and the step, which `piece_id` adds.
        Piece::Lane(_) | Piece::Cell { .. } => None,
        Piece::Bar => Some(("bar", None)),
    }
}

/// The handle the face's axis `axis` belongs to, counting axes across the
/// handles in order.
pub(crate) fn face_handle_of_axis(kind: &WidgetViewKind, axis: usize) -> Option<usize> {
    let WidgetViewKind::Face(face) = kind else {
        return None;
    };
    let mut seen = 0;
    face.handles.iter().position(|handle| {
        seen += handle.axes.len();
        axis < seen
    })
}

/// The axes of a face's handles, in order, each with its knob twin.
pub(crate) fn face_axes(kind: &WidgetViewKind) -> Vec<&loom_canvas::AxisView> {
    match kind {
        WidgetViewKind::Face(face) => face.handles.iter().flat_map(|handle| &handle.axes).collect(),
        _ => Vec::new(),
    }
}

/// The ID of a select's open list, which its options sit in.
pub(crate) fn list_id(widget: &UiId) -> UiId {
    widget.clone().with("list")
}

/// The UI ID of the canvas's open value field: `field` under the control
/// it is over, or under the step grid's cell it sets, since a cell's field
/// takes only that cell's place (panel-widgets.md, Step grid). None when
/// the control has no node.
pub(crate) fn typed_field_id(ids: &WidgetIds, typed: &loom_canvas::CanvasTyped) -> Option<UiId> {
    let control = ids.get(typed.module, typed.widget)?;
    let at = match (typed.cell, ids.detail(typed.module, typed.widget)) {
        (Some((lane, step)), Some(detail)) => piece_id(control, &detail.kind, Piece::Cell { lane, step }),
        _ => control.clone(),
    };
    Some(at.with("field"))
}

/// The ID of one piece of a widget.
pub(crate) fn piece_id(widget: &UiId, kind: &WidgetViewKind, piece: Piece) -> UiId {
    // A handle's axis is keyed by its parameter's name:
    // `canvas/<module>/face/<parameter>`.
    if let Piece::Axis(n) = piece
        && let Some(axis) = face_axes(kind).get(n)
    {
        return widget.clone().with(axis.param.clone());
    }
    // An app list's options are keyed by its generation too, which moves
    // only when its rows change and close it: a screen reader's Click from
    // a tree before the change names no option, and is dropped
    // (panel-widgets.md, App list).
    if let (WidgetViewKind::Select { app, .. }, Piece::Option(index)) = (kind, piece) {
        let list = match app {
            Some(app) => list_id(widget).with(app.generation),
            None => list_id(widget),
        };
        return list.with(index as u64);
    }
    // A step grid's lane is `grid/<slot>/lane/<lane>`, and its cell that
    // and then its step. A grid of one lane has no lane node: its cells sit
    // in the grid's group (`canvas/access.rs`).
    match piece {
        Piece::Lane(lane) => return widget.clone().with("lane").with(lane as u64),
        Piece::Cell { lane, step } => return widget.clone().with("lane").with(lane as u64).with(step as u64),
        _ => {}
    }
    match piece_keys(kind, piece) {
        None => widget.clone(),
        Some((word, None)) => widget.clone().with(word),
        Some((word, Some(index))) => widget.clone().with(word).with(index),
    }
}

/// The pieces a widget of this kind has inside its own node, in order.
pub(crate) fn pieces(kind: &WidgetViewKind) -> Vec<Piece> {
    match kind {
        WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. } => vec![Piece::Main, Piece::Second],
        WidgetViewKind::Radio { options }
        | WidgetViewKind::Segmented { options, .. }
        | WidgetViewKind::Select { options, .. } => (0..options.len()).map(Piece::Option).collect(),
        WidgetViewKind::Face(_) => (0..face_axes(kind).len()).map(Piece::Axis).collect(),
        _ => Vec::new(),
    }
}

impl WidgetIds {
    /// Adds a tile's widgets. `under` is the ID they sit in: the tile's, or
    /// for a slot the tile's and then its part ([`part_id`]). `widgets`
    /// gives, for each widget in panel order, its kind and the name that
    /// finds it again.
    pub(crate) fn add_tile(
        &mut self,
        module: u32,
        under: &UiId,
        widgets: impl IntoIterator<Item = (WidgetKey, Option<String>)>,
    ) {
        let mut ids: Vec<Option<UiId>> = Vec::new();
        for (kind, name) in widgets {
            if kind == WidgetKey::Face {
                ids.push(Some(under.clone().with(kind.word())));
                continue;
            }
            let id = name.map(|name| {
                let id = under.clone().with(kind.word());
                let id = match kind {
                    WidgetKey::Display(word) | WidgetKey::Chord(word) => id.with(word),
                    WidgetKey::Param
                    | WidgetKey::Exposed
                    | WidgetKey::Face
                    | WidgetKey::Grid
                    | WidgetKey::Curve
                    | WidgetKey::Show => id,
                }
                .with(name);
                // Two widgets of one kind can show the same value, as two
                // meters on one output would. The later ones are counted,
                // from 2.
                let earlier = ids.iter().flatten().filter(|other| other.is_under(&id)).count();
                let id = if earlier == 0 { id } else { id.with(earlier as u64 + 1) };
                if matches!(kind, WidgetKey::Display(_)) {
                    self.live.insert(id.clone());
                }
                id
            });
            ids.push(id);
        }
        self.ids.insert(module, ids);
        self.under.insert(module, under.clone());
    }

    /// The ID the widgets of a tile sit in: its own, or its part's.
    pub(crate) fn under(&self, module: u32) -> UiId {
        self.under.get(&module).cloned().unwrap_or_else(|| tile_id(module))
    }

    /// The ID of one widget, if it has one.
    pub(crate) fn get(&self, module: u32, widget: usize) -> Option<&UiId> {
        self.ids.get(&module)?.get(widget)?.as_ref()
    }

    /// True for a widget that shows a live value: a meter, a light, a
    /// readout, a scope. Its node is sent at most every 250 ms
    /// (ui-layer.md, section 7, rule 7).
    pub(crate) fn is_live(&self, id: &UiId) -> bool {
        self.live.contains(id)
    }

    /// Says that a panel over the canvas owns the input. The tiles are
    /// then hidden from a screen reader, as they are from the pointer and
    /// the keys (ui-layer.md, section 5, rule 3).
    pub(crate) fn set_covered(&mut self) {
        self.covered = true;
    }

    /// True while a panel over the canvas owns the input.
    pub(crate) fn is_covered(&self) -> bool {
        self.covered
    }

    /// Says which control has keyboard focus on the canvas.
    pub(crate) fn set_focus(&mut self, module: u32, widget: usize) {
        self.focus = Some((module, widget));
    }

    /// The control with keyboard focus on the canvas, if one has it.
    pub(crate) fn focus_of(&self) -> Option<(u32, usize)> {
        self.focus
    }

    /// Says what one widget is. Without this the widget is a plain label.
    pub(crate) fn set_detail(&mut self, module: u32, widget: usize, detail: Detail) {
        self.details.insert((module, widget), detail);
    }

    /// What one widget is, if the app said.
    pub(crate) fn detail(&self, module: u32, widget: usize) -> Option<&Detail> {
        self.details.get(&(module, widget))
    }

    /// The module and panel index of the widget with this ID.
    pub(crate) fn find(&self, id: &UiId) -> Option<(u32, usize)> {
        self.ids.iter().find_map(|(module, ids)| {
            let widget = ids.iter().position(|other| other.as_ref() == Some(id))?;
            Some((*module, widget))
        })
    }

    /// The lane, the cell, or the scrollbar of a step grid an ID names, if
    /// the grid draws it now: a cell past its lane's length or out of view
    /// has no node, nor has the scrollbar of a grid with nowhere to
    /// scroll.
    fn find_grid_piece(&self, id: &UiId) -> Option<(u32, usize, Piece)> {
        let keys = id.keys();
        let numbers = |at: usize| match keys.get(at) {
            Some(IdKey::Number(n)) => usize::try_from(*n).ok(),
            _ => None,
        };
        self.details.iter().find_map(|(&(module, widget), detail)| {
            let (WidgetViewKind::Grid(view), Some(cells)) = (&detail.kind, &detail.grid) else {
                return None;
            };
            let own = self.get(module, widget)?;
            let base = own.keys().len();
            if !id.is_under(own) {
                return None;
            }
            // The scrollbar has a node only while there is somewhere to
            // scroll.
            if keys.len() == base + 1 && keys.get(base) == Some(&IdKey::from("bar")) {
                let scrolls = view.scrolls && cells.last_first(view.across) > 0;
                return scrolls.then_some((module, widget, Piece::Bar));
            }
            if keys.get(base) != Some(&IdKey::from("lane")) {
                return None;
            }
            let lane = numbers(base + 1).filter(|&lane| lane < view.lanes.len())?;
            let piece = match keys.len() - base {
                2 if view.lanes.len() > 1 => Piece::Lane(lane),
                3 => {
                    let step = numbers(base + 2).filter(|&step| cells.in_view(view.across, lane).contains(&step))?;
                    Piece::Cell { lane, step }
                }
                _ => return None,
            };
            Some((module, widget, piece))
        })
    }

    /// The widget an ID names, and which of its nodes: the widget itself,
    /// or a piece inside it.
    pub(crate) fn find_piece(&self, id: &UiId) -> Option<(u32, usize, Piece)> {
        if let Some((module, widget)) = self.find(id) {
            return Some((module, widget, Piece::Whole));
        }
        if let Some(found) = self.find_grid_piece(id) {
            return Some(found);
        }
        self.details.iter().find_map(|(&(module, widget), detail)| {
            let own = self.get(module, widget)?;
            let piece = pieces(&detail.kind)
                .into_iter()
                .find(|piece| &piece_id(own, &detail.kind, *piece) == id)?;
            Some((module, widget, piece))
        })
    }
}

/// The part of the canvas or of the Panel pane the tree reports focus on,
/// if one has it: the open value field, else the control with the keyboard
/// focus (its
/// tile when the control is turned off, since a turned-off node cannot
/// hold it), else the port the outline follows. None while a panel covers
/// the canvas.
pub(crate) fn canvas_focus(
    snapshot: &UiSnapshot,
    ids: &WidgetIds,
    typed: Option<&loom_canvas::CanvasTyped>,
) -> Option<UiId> {
    if ids.covered {
        return None;
    }
    let widget_of = |module: u32, widget: usize| {
        snapshot
            .tile(module)
            .and_then(|tile| tile.widgets.get(widget))
            // A hidden widget and a note have no node to hold it.
            .filter(|shown| !shown.hidden && shown.kind != "note")
    };
    if let Some(typed) = typed
        && let Some(field) = typed_field_id(ids, typed)
    {
        return Some(field);
    }
    // A face with a handle picked: that handle's first axis's slider.
    if let Some((module, widget)) = ids.focus
        && let Some(handle) = ids.focus_handle
        && let Some(id) = ids.get(module, widget)
        && let Some(WidgetViewKind::Face(face)) = ids.detail(module, widget).map(|d| &d.kind)
        && handle < face.handles.len()
    {
        let axis = face.handles[..handle].iter().map(|h| h.axes.len()).sum();
        let kind = &ids.detail(module, widget).expect("its detail").kind;
        return Some(piece_id(id, kind, Piece::Axis(axis)));
    }
    // Inside a step grid: the cell the keys are on, if the grid draws it.
    if let Some((module, widget)) = ids.focus
        && let Some(loom_canvas::FocusedCell { lane, step, .. }) = ids.focus_cell
        && let Some(id) = ids.get(module, widget)
        && let Some(detail) = ids.detail(module, widget)
        && let (WidgetViewKind::Grid(view), Some(cells)) = (&detail.kind, &detail.grid)
        && lane < view.lanes.len()
        && cells.in_view(view.across, lane).contains(&step)
        && widget_of(module, widget).is_some()
    {
        return Some(piece_id(id, &detail.kind, Piece::Cell { lane, step }));
    }
    if let Some((module, widget)) = ids.focus
        && let Some(id) = ids.get(module, widget)
        && let Some(shown) = widget_of(module, widget)
    {
        // The Panel pane's tile has no node: the pane itself holds the
        // focus then.
        return match shown.inert {
            Some(_) if snapshot.pane.as_ref().is_some_and(|pane| pane.tile.id == module) => None,
            Some(_) => Some(tile_id(module)),
            None => Some(id.clone()),
        };
    }
    let port = ids.focused_port?;
    ids.ports
        .get(&(port.module, port.output, port.index))
        .map(|port| port.id.clone())
}
