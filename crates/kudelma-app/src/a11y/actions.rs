//! Turns a screen reader's requests into the app's messages.
//!
//! No platform code. Every request becomes ordinary messages, the same ones
//! the pointer and the keyboard send, so undo, autosave, MIDI feedback, and
//! the unsaved mark need nothing extra (ui-layer.md, section 7, rule 6).

use super::tree::{Piece, WidgetIds, tile_of};
use crate::Message;
use crate::canvas::View;
use crate::snapshot::UiSnapshot;
use accesskit::Action;
use kudelma_canvas::{CanvasEvent, ControlPart, GridEdit, LaneForm, WidgetViewKind, arrow_step};
use kudelma_ui_core::UiId;

/// A screen reader's request on a part of the canvas or of the Panel pane,
/// as its element hands it on: the part's UI ID, the action, and the number a SetValue sends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CanvasRequest<'a> {
    /// The part's UI ID.
    pub id: &'a UiId,
    /// What the screen reader asks.
    pub action: Action,
    /// The number a SetValue sends, if any.
    pub number: Option<f64>,
}

/// The canvas events for a screen reader's request, in order. Empty when
/// the request names nothing on screen, or asks for something the target
/// cannot do.
///
/// Click on a tile selects its module, as a pointer click on the tile does.
/// Focus gives no events here: the app asks the canvas for it, and the
/// canvas selects the control's tile (ui-layer.md, section 7, rule 20).
pub(super) fn canvas_events(snapshot: &UiSnapshot, ids: &WidgetIds, request: CanvasRequest<'_>) -> Vec<CanvasEvent> {
    // The tree may be a step behind the patch: check the widget is still
    // shown before acting on it.
    let id = request.id;
    if let Some(module) = tile_of(id) {
        let shown = snapshot.tiles.iter().any(|t| t.id == module);
        return match request.action {
            Action::Click if shown => vec![CanvasEvent::Select(vec![module])],
            _ => Vec::new(),
        };
    }
    let Some((module, index, piece)) = ids.find_piece(id) else {
        return Vec::new();
    };
    let Some(widget) = snapshot
        .tile(module)
        .and_then(|t| t.widgets.get(index))
        .filter(|w| !w.hidden)
    else {
        return Vec::new();
    };
    let Some(detail) = ids.detail(module, index) else {
        return Vec::new();
    };
    match piece {
        Piece::Cell { lane, step } => return cell_events(module, index, detail, lane, step, request),
        Piece::Lane(_) => return Vec::new(), // A lane's group only holds its cells.
        Piece::Bar => return bar_events(module, index, detail, request),
        Piece::Crossing { cell, mute } => return crossing_events(module, index, detail, (cell, mute), request),
        Piece::CurvePoint { .. } | Piece::CurveSegment(_) => {
            return curve_events(module, index, detail, piece, request);
        }
        // The "+" cell adds a step, as a click on it does.
        Piece::AddStep => {
            return match request.action {
                Action::Click => vec![CanvasEvent::AddStep { module, widget: index }],
                _ => Vec::new(),
            };
        }
        // The expand mark opens the widget's larger view.
        Piece::Expand => {
            return match request.action {
                Action::Click => vec![CanvasEvent::OpenLarger { module, widget: index }],
                _ => Vec::new(),
            };
        }
        _ => {}
    }
    let main = widget.position;
    let second = widget.second.as_ref().map_or(0.0, |second| second.position);
    // An app list's choice is the app's to apply, as the canvas reports a
    // pick on it, and an inert one takes none (panel-widgets.md, App list).
    let app_list = match detail.kind {
        WidgetViewKind::Select { app, .. } => app,
        _ => None,
    };
    let set = |part: ControlPart, position: f32| {
        vec![if let Some(list) = app_list {
            if list.inert.is_some() {
                return Vec::new();
            }
            CanvasEvent::AppListPicked {
                module,
                widget: index,
                choice: position.round().max(0.0) as usize,
                generation: list.generation,
            }
        } else {
            CanvasEvent::SetControl {
                module,
                widget: index,
                position,
                part,
            }
        }]
    };
    // One arrow key press on `part`, as the keyboard takes it.
    let step = |part: ControlPart, up: bool| match arrow_step(&detail.kind, part, main, second, up, false) {
        Some((next, _)) if part == ControlPart::Main && next != main => set(part, next),
        Some((_, next)) if part == ControlPart::Second && next != second => set(part, next),
        _ => Vec::new(),
    };
    let one_number = matches!(
        detail.kind,
        WidgetViewKind::Knob { .. } | WidgetViewKind::Fader { .. } | WidgetViewKind::Number { .. }
    );
    let two_numbers = matches!(detail.kind, WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. });
    let range = matches!(detail.kind, WidgetViewKind::Range { .. });
    // Where each handle of a range stops: at the other, from the side it is on
    // now. `None` for an XY pad, whose two values are free of each other.
    let stops = |high: bool| {
        let other = detail.values[usize::from(!high)]?;
        let (own, others) = if high { (second, main) } else { (main, second) };
        range.then(|| Stop::at(other, own, others, high))
    };
    if let Piece::Axis(n) = piece {
        return axis_events(snapshot, ids, (module, detail), n, request);
    }
    match (request.action, piece) {
        (Action::Increment | Action::Decrement, Piece::Whole)
            if one_number || matches!(detail.kind, WidgetViewKind::Select { .. }) =>
        {
            step(ControlPart::Main, request.action == Action::Increment)
        }
        (Action::SetValue, Piece::Whole) if one_number => {
            sent_events(module, index, ControlPart::Main, detail.main.as_ref(), None, request)
        }
        (Action::Increment | Action::Decrement, Piece::Main | Piece::Second) if two_numbers => {
            let part = if piece == Piece::Main {
                ControlPart::Main
            } else {
                ControlPart::Second
            };
            step(part, request.action == Action::Increment)
        }
        // A range's handles do not pass each other: each stops at the
        // other, from the side it is on now. A typed value can leave low
        // above high, and then low stays above.
        (Action::SetValue, Piece::Main) if two_numbers => sent_events(
            module,
            index,
            ControlPart::Main,
            detail.main.as_ref(),
            stops(false),
            request,
        ),
        (Action::SetValue, Piece::Second) if two_numbers => sent_events(
            module,
            index,
            ControlPart::Second,
            detail.second.as_ref(),
            stops(true),
            request,
        ),
        // One a cable decides over takes no press (panel-widgets.md, A
        // toggle a cable drives).
        (Action::Click, Piece::Whole)
            if matches!(detail.kind, WidgetViewKind::Toggle { .. }) && widget.driven.is_none() =>
        {
            set(ControlPart::Main, if main >= 0.5 { 0.0 } else { 1.0 })
        }
        (Action::Click, Piece::Key(key)) if matches!(detail.kind, WidgetViewKind::Keys) => {
            vec![CanvasEvent::KeyLatch {
                module,
                widget: index,
                key: key as u8,
            }]
        }
        (Action::Click, Piece::Key(place)) if matches!(detail.kind, WidgetViewKind::Cases) => {
            let rule = kudelma_canvas::rule_at(main);
            set(ControlPart::Main, kudelma_canvas::case_flipped(rule, place))
        }
        (Action::Click, Piece::Whole) if matches!(detail.kind, WidgetViewKind::TwoWay { .. }) => {
            set(ControlPart::Main, if main >= 0.5 { 0.0 } else { 1.0 })
        }
        (Action::Click, Piece::Whole) if matches!(detail.kind, WidgetViewKind::Button) => {
            vec![CanvasEvent::ButtonPressed { module, widget: index }]
        }
        // A choice's position is the index of its option.
        (Action::Click, Piece::Option(option)) => match &detail.kind {
            WidgetViewKind::Select { options, .. } if option < options.len() && option != main.round() as usize => {
                set(ControlPart::Main, option as f32)
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The events that set a part to the number a screen reader sent. NaN has
/// no place on a control, and clamping would pass it on. A number in the
/// parameter's units goes in as it is, since its place on the control rounds.
/// `stop` is where a range handle stops, and takes the other handle's exact
/// value: two values can share a place, so a place cannot say which is meant.
fn sent_events(
    module: u32,
    widget: usize,
    part: ControlPart,
    spec: Option<&kudelma_core::ParamSpec>,
    stop: Option<Stop>,
    request: CanvasRequest<'_>,
) -> Vec<CanvasEvent> {
    let Some(number) = request.number.filter(|v| !v.is_nan()).map(|v| v as f32) else {
        return Vec::new();
    };
    vec![match spec {
        Some(spec) => CanvasEvent::SetValue {
            module,
            widget,
            value: spec.clamp(stop.map_or(number, |stop| stop.limit(number))),
            part,
        },
        None => CanvasEvent::SetControl {
            module,
            widget,
            position: number.clamp(0.0, 1.0),
            part,
        },
    }]
}

/// The events for a request on axis `n` of a face's handle. The axis is its
/// knob twin's: an arrow there, a value in the twin's units
/// (module-faces.md, A face as a panel widget; ADR-0055).
fn axis_events(
    snapshot: &UiSnapshot,
    ids: &WidgetIds,
    (module, detail): (u32, &super::tree::Detail),
    n: usize,
    request: CanvasRequest<'_>,
) -> Vec<CanvasEvent> {
    let Some((twin, second)) = super::tree::face_axes(&detail.kind)
        .get(n)
        .map(|axis| (axis.twin, axis.second))
    else {
        return Vec::new();
    };
    let (Some(twin_widget), Some(twin_detail)) = (
        snapshot
            .tile(module)
            .and_then(|t| t.widgets.get(twin))
            .filter(|w| !w.hidden),
        ids.detail(module, twin),
    ) else {
        return Vec::new();
    };
    // The piece of the twin the axis moves: a range's high is its
    // second value.
    let part = if second { ControlPart::Second } else { ControlPart::Main };
    let (low, high) = (
        twin_widget.position,
        twin_widget.second.as_ref().map_or(0.0, |second| second.position),
    );
    let position = if second { high } else { low };
    let set_twin = |position: f32| {
        vec![CanvasEvent::SetControl {
            module,
            widget: twin,
            position,
            part,
        }]
    };
    let up = request.action == Action::Increment;
    match request.action {
        Action::Increment | Action::Decrement => {
            let next = match &twin_detail.kind {
                WidgetViewKind::Range { .. } => {
                    let (low, high) = kudelma_canvas::range_piece_step(part, low, high, up, false);
                    Some(if second { high } else { low })
                }
                kind => arrow_step(kind, ControlPart::Main, position, 0.0, up, false).map(|(next, _)| next),
            };
            match next {
                Some(next) if next != position => set_twin(next),
                _ => Vec::new(),
            }
        }
        Action::SetValue => {
            let spec = if second {
                twin_detail.second.as_ref()
            } else {
                twin_detail.main.as_ref()
            };
            sent_events(module, twin, part, spec, None, request)
        }
        _ => Vec::new(),
    }
}

/// The events for a screen reader's request on a crossing of a crossing
/// grid: Click flips a mute; Increment and Decrement step a level as an
/// arrow on its grabbed cell does, and SetValue sets it in its units. A
/// level at its end sends nothing.
fn crossing_events(
    module: u32,
    widget: usize,
    detail: &super::tree::Detail,
    (cell, mute): (usize, bool),
    request: CanvasRequest<'_>,
) -> Vec<CanvasEvent> {
    let (Some(crossings), Ok(part)) = (&detail.crossings, u16::try_from(cell)) else {
        return Vec::new();
    };
    let Some(state) = crossings.cells.cells.get(cell) else {
        return Vec::new();
    };
    let set = |part, position| {
        vec![CanvasEvent::SetControl {
            module,
            widget,
            position,
            part,
        }]
    };
    match (request.action, mute) {
        (Action::Click, true) => set(ControlPart::Mute(part), if state.muted { 0.0 } else { 1.0 }),
        (Action::Increment | Action::Decrement, false) => {
            let up = request.action == Action::Increment;
            match arrow_step(&detail.kind, ControlPart::Level(part), state.position, 0.0, up, false) {
                Some((next, _)) if next != state.position => set(ControlPart::Level(part), next),
                _ => Vec::new(),
            }
        }
        (Action::SetValue, false) => {
            let Some(number) = request.number.filter(|v| !v.is_nan()).map(|v| v as f32) else {
                return Vec::new();
            };
            vec![match &crossings.level {
                Some(spec) => CanvasEvent::SetValue {
                    module,
                    widget,
                    value: spec.clamp(number),
                    part: ControlPart::Level(part),
                },
                None => CanvasEvent::SetControl {
                    module,
                    widget,
                    position: number.clamp(0.0, 1.0),
                    part: ControlPart::Level(part),
                },
            }]
        }
        _ => Vec::new(),
    }
}

/// The events for a screen reader's request on the cell `(lane, step)` of
/// the step grid at `widget`: the same [`GridEdit`]s the keys send, each
/// sent at once (panel-widgets.md, Step grid, Screen reader). A Click flips
/// a gate cell's gate and a both cell's gate; Increment and Decrement step a
/// value 1%, as an arrow on a grabbed cell does, and SetValue sets it, kept
/// from 0 to 1. A chord cell takes none, and a value at its end sends
/// nothing.
fn cell_events(
    module: u32,
    widget: usize,
    detail: &super::tree::Detail,
    lane: usize,
    step: usize,
    request: CanvasRequest<'_>,
) -> Vec<CanvasEvent> {
    let (WidgetViewKind::Grid(view), Some(cells)) = (&detail.kind, &detail.grid) else {
        return Vec::new();
    };
    let (Some(lane_view), Some(cell)) = (
        view.lanes.get(lane),
        cells.data.lanes.get(lane).and_then(|cells| cells.get(step)),
    ) else {
        return Vec::new();
    };
    // The grid's view decides what the cell is: in an attribute view, a
    // value lane for Chance and Repeat and a gate lane for Accent.
    let shows = cells.data.shows;
    let (form, cell) = (shows.form(lane_view.form), shows.cell(lane_view.form, *cell));
    let values = matches!(form, LaneForm::Values | LaneForm::Both);
    let gate = matches!(form, LaneForm::Gates | LaneForm::Both);
    // A bar's number is its decibels, and a step one of them.
    let bars = cells.data.is_bars();
    let edit = match request.action {
        Action::Click if gate => GridEdit::Set {
            lane,
            steps: step..=step,
            on: !cell.on,
        },
        Action::Increment | Action::Decrement if values => {
            let up = request.action == Action::Increment;
            let value = if bars {
                kudelma_canvas::bar_step(cell.value, up)
            } else {
                shows.stepped(cell.value, up)
            };
            if value == cell.value {
                return Vec::new();
            }
            GridEdit::Value { lane, step, value }
        }
        // NaN has no place in a cell, and clamping would pass it on.
        Action::SetValue if values => match request.number.filter(|number| !number.is_nan()) {
            Some(number) => GridEdit::Value {
                lane,
                step,
                value: if bars {
                    kudelma_canvas::bar_height_at(number as f32)
                } else {
                    shows.from_number(number)
                },
            },
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    vec![CanvasEvent::GridEdit {
        module,
        widget,
        edit,
        moving: false,
        shows,
    }]
}

/// The events for a screen reader's request on a curve's slider: the same
/// [`CurveEdit`](kudelma_canvas::CurveEdit)s the keys send on a grabbed part,
/// each sent at once (panel-widgets.md, Curve, Screen reader). Increment
/// and Decrement step a point's value 1% and a bend 0.05, and SetValue sets
/// it; the curve keeps a point between its neighbours. An end point's place
/// across takes none, nor does a pinned end, and a step at a value's end
/// sends nothing.
fn curve_events(
    module: u32,
    widget: usize,
    detail: &super::tree::Detail,
    piece: Piece,
    request: CanvasRequest<'_>,
) -> Vec<CanvasEvent> {
    let Some(data) = &detail.curve else {
        return Vec::new();
    };
    let up = request.action == Action::Increment;
    let asked = |now: f32, step: f32, min: f32| match request.action {
        Action::Increment | Action::Decrement => Some((now + if up { step } else { -step }).clamp(min, 1.0)),
        Action::SetValue => request
            .number
            .filter(|number| !number.is_nan())
            .map(|number| (number as f32).clamp(min, 1.0)),
        _ => None,
    };
    let edit = match piece {
        Piece::CurvePoint { point, level } => {
            let Some(&[x, y]) = data.points.get(point) else {
                return Vec::new();
            };
            let end = point == 0 || point + 1 == data.points.len();
            if end && (!level || data.pinned) {
                return Vec::new();
            }
            let now = if level { y } else { x };
            let Some(to) = asked(now, kudelma_canvas::CURVE_POINT_STEP, 0.0).filter(|&to| to != now) else {
                return Vec::new();
            };
            kudelma_canvas::CurveEdit::Move {
                point,
                to: if level { [x, to] } else { [to, y] },
            }
        }
        Piece::CurveSegment(segment) if data.bends_at(segment) => {
            let now = data.bends.get(segment).copied().unwrap_or(0.0);
            let Some(bend) = asked(now, kudelma_canvas::CURVE_BEND_STEP, -1.0).filter(|&bend| bend != now) else {
                return Vec::new();
            };
            kudelma_canvas::CurveEdit::Bend { segment, bend }
        }
        _ => return Vec::new(),
    };
    vec![CanvasEvent::CurveEdit {
        module,
        widget,
        edit,
        moving: false,
    }]
}

/// The scroll a screen reader asks of a step grid's scrollbar: Increment
/// and Decrement move one step, ScrollRight and ScrollLeft a page of the
/// steps the grid draws across, and SetValue shows the step it names, by
/// the grid's own numbers, first. Each stops at the grid's ends, and a scroll that moves nothing
/// sends nothing (panel-widgets.md, Step grid, Screen reader).
fn bar_events(
    module: u32,
    widget: usize,
    detail: &super::tree::Detail,
    request: CanvasRequest<'_>,
) -> Vec<CanvasEvent> {
    let (WidgetViewKind::Grid(view), Some(cells)) = (&detail.kind, &detail.grid) else {
        return Vec::new();
    };
    let (first, most, page) = (cells.first, cells.last_first(view.across), usize::from(view.across));
    let to = match request.action {
        Action::Increment => first.saturating_add(1),
        Action::Decrement => first.saturating_sub(1),
        Action::ScrollRight => first.saturating_add(page),
        Action::ScrollLeft => first.saturating_sub(page),
        // NaN names no step; a number below the first step's shows the first.
        Action::SetValue => match request.number.filter(|number| !number.is_nan()) {
            Some(number) => (number.round() - cells.data.number(0) as f64).clamp(0.0, most as f64) as usize,
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    }
    .min(most);
    if to == first {
        return Vec::new();
    }
    vec![CanvasEvent::GridScrolled {
        module,
        widget,
        first: to,
    }]
}

/// True when `id` names a step grid's scrollbar, whose actions scroll the
/// view and edit nothing, or an app list or one of its options, whose pick
/// the app applies as its own step: they join no undo group.
pub(crate) fn joins_no_group(ids: &WidgetIds, id: &UiId) -> bool {
    match ids.find_piece(id) {
        // The "+" cell's step is one of its own.
        Some((_, _, Piece::Bar | Piece::AddStep)) => true,
        Some((module, widget, _)) => ids
            .detail(module, widget)
            .is_some_and(|detail| matches!(detail.kind, WidgetViewKind::Select { app: Some(_), .. })),
        None => false,
    }
}

/// What a context menu opens for: the module, its widget, the cell (a
/// lane and step, or a row and column), and the curve point.
pub(crate) type MenuTarget = (u32, Option<usize>, Option<(usize, usize)>, Option<usize>);

/// What a screen reader's ShowContextMenu on `id` opens the menu for: the
/// module, its widget, the cell, and the curve point. On a tile it is the
/// tile's menu. On a step grid's cell, the menu has the cell's items first,
/// as a right-click on it gives (panel-widgets.md, Step grid, Context
/// menu), and so on a crossing's level or mute, as its row and column; a
/// chord cell offers one only where its step can be taken out. On a curve point's slider, it has the
/// point's items first. `None` for a node with no menu.
pub(crate) fn menu_target(ids: &WidgetIds, id: &UiId) -> Option<MenuTarget> {
    if let Some(module) = super::tree::tile_of(id) {
        return Some((module, None, None, None));
    }
    match ids.find_piece(id)? {
        (module, widget, Piece::Whole) => Some((module, Some(widget), None, None)),
        (module, widget, Piece::Cell { lane, step }) => Some((module, Some(widget), Some((lane, step)), None)),
        (module, widget, Piece::Crossing { .. }) => Some((module, Some(widget), focus_cell(ids, id), None)),
        (module, widget, Piece::CurvePoint { point, .. }) => Some((module, Some(widget), None, Some(point))),
        _ => None,
    }
}

/// The control a screen reader's Focus request names: its module and panel
/// index. `None` for a tile, for a widget that only shows a value, for one
/// that is hidden, and for a node that is gone. Focus on one value of an XY
/// pad or a range, or on one option, focuses the control that holds it.
pub(crate) fn focus_target(snapshot: &UiSnapshot, ids: &WidgetIds, id: &UiId) -> Option<(u32, usize)> {
    let (module, index, _) = ids.find_piece(id)?;
    let shown = snapshot
        .tile(module)
        .and_then(|t| t.widgets.get(index))
        .is_some_and(|w| !w.hidden);
    let control = ids.get(module, index).is_some_and(|own| !ids.is_live(own));
    (shown && control).then_some((module, index))
}

/// True when the widget is a select.
pub(crate) fn is_select(ids: &WidgetIds, module: u32, widget: usize) -> bool {
    ids.detail(module, widget)
        .is_some_and(|detail| matches!(detail.kind, WidgetViewKind::Select { .. }))
}

/// The select a screen reader's Expand or Collapse names: its module and
/// panel index. `None` for any other node, and for an inert one.
pub(crate) fn select_target(snapshot: &UiSnapshot, ids: &WidgetIds, id: &UiId) -> Option<(u32, usize)> {
    let (module, widget, piece) = ids.find_piece(id)?;
    let shown = snapshot
        .tile(module)
        .and_then(|tile| tile.widgets.get(widget))
        .is_some_and(|shown| !shown.hidden && shown.inert.is_none());
    (shown && piece == Piece::Whole && is_select(ids, module, widget)).then_some((module, widget))
}

/// The cell of a step grid a screen reader's Focus on `id` puts the keys
/// on, as lane and step, or `None` for any other node.
pub(crate) fn focus_cell(ids: &WidgetIds, id: &UiId) -> Option<(usize, usize)> {
    match ids.find_piece(id)? {
        (_, _, Piece::Cell { lane, step }) => Some((lane, step)),
        // A crossing's row and column.
        (module, widget, Piece::Crossing { cell, .. }) => match &ids.detail(module, widget)?.kind {
            WidgetViewKind::Crossings(view) => Some(view.place(cell)),
            _ => None,
        },
        _ => None,
    }
}

/// The key of a Keys widget a screen reader's Focus on `id` puts the
/// keyboard on, from C, or `None` for any other node.
pub(crate) fn focus_piano(ids: &WidgetIds, id: &UiId) -> Option<u8> {
    match ids.find_piece(id)? {
        (_, _, Piece::Key(key)) => u8::try_from(key).ok(),
        _ => None,
    }
}

/// The point or segment of a curve a screen reader's Focus on `id`
/// selects, with true for a point's height slider, or `None` for any other
/// node.
pub(crate) fn focus_curve(ids: &WidgetIds, id: &UiId) -> Option<(kudelma_canvas::CurvePart, bool)> {
    match ids.find_piece(id)? {
        (_, _, Piece::CurvePoint { point, level }) => Some((kudelma_canvas::CurvePart::Point(point), level)),
        (_, _, Piece::CurveSegment(segment)) => Some((kudelma_canvas::CurvePart::Segment(segment), false)),
        _ => None,
    }
}

/// The handle of a face a screen reader's Focus on `id` picks: the handle
/// of the axis slider it names, or `None` for any other node.
pub(crate) fn focus_handle(ids: &WidgetIds, id: &UiId) -> Option<usize> {
    let (module, index, piece) = ids.find_piece(id)?;
    let Piece::Axis(n) = piece else {
        return None;
    };
    super::tree::face_handle_of_axis(&ids.detail(module, index)?.kind, n)
}

/// Where a range handle stops: the other handle's value, met from below or from
/// above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stop {
    other: f32,
    below: bool,
}

impl Stop {
    /// The stop of a handle drawn at `own`, at the other handle, whose value is
    /// `other` and which is drawn at `others`. The handle stays on the side it is
    /// on now. Where the two are drawn together, low is the one below and high
    /// the one above, as the canvas takes them, so each can still move away.
    pub(super) fn at(other: f32, own: f32, others: f32, high: bool) -> Self {
        let below = if high { own < others } else { own <= others };
        Self { other, below }
    }

    /// `sent`, stopped at the other handle.
    pub(super) fn limit(self, sent: f32) -> f32 {
        if self.below {
            sent.min(self.other)
        } else {
            sent.max(self.other)
        }
    }
}

/// True when `id` names a tile, a widget, or a piece of one that the
/// window shows now.
pub(crate) fn names_a_part(ids: &WidgetIds, id: &UiId) -> bool {
    tile_of(id).is_some() || ids.find_piece(id).is_some()
}

/// True for an action that steps or sets a number: SetValue, Increment,
/// or Decrement. These join the screen reader's undo group
/// (ui-layer.md, section 7, rule 6). A Click does not: it is one step of
/// its own.
pub(crate) fn joins_group(action: Action) -> bool {
    matches!(action, Action::SetValue | Action::Increment | Action::Decrement)
}

/// The messages for a screen reader's request, in order.
///
/// An action that joins the undo group gives only its change: the app
/// opens and ends the group around it. Any other change is followed by a
/// release, so it is one undo step, as the control channel's `set` is.
pub(crate) fn messages(snapshot: &UiSnapshot, ids: &WidgetIds, request: CanvasRequest<'_>) -> Vec<Message> {
    let events = canvas_events(snapshot, ids, request);
    let turned = !joins_group(request.action) && events.iter().any(|e| matches!(e, CanvasEvent::SetControl { .. }));
    // A screen reader's action counts as the keyboard: a tile it selects
    // shows the focus ring.
    let selects = events.iter().any(|e| matches!(e, CanvasEvent::Select(_)));
    let view = View::of(request.id).unwrap_or(View::Canvas);
    selects
        .then_some(Message::InputKind { key: true })
        .into_iter()
        .chain(events.into_iter().map(|event| view.message(event)))
        .chain(turned.then_some(Message::SliderReleased))
        .collect()
}
