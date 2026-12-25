//! A curve's points and segments for a screen reader, and the words the
//! status line shares with them (panel-widgets.md, Curve, Screen reader).

use super::{GRABBED, LET_GO_SAID, add, sentences};
use crate::a11y::tree::{Piece, piece_id};
use crate::snapshot::Rect as WorldRect;
use kudelma_canvas::{CurveData, CurvePart, FocusedCurve, WidgetViewKind};
use kudelma_ui::CustomNodes;
use kudelma_ui::access::{Access, Action, Role, Value};
use kudelma_ui_core::{Point, Rect, Size, UiId};

/// Adds a curve's sliders inside its group: for each point one of its
/// place across and one of its height, read in the curve's axis words
/// ("Point 2 time", "Point 2 level"), and for each segment one of its
/// bend. An end point's place across cannot change, nor a pinned end's
/// height, so those sliders are read-only. Each slider sits on its point,
/// or on its segment's middle, at the size of the point's target. The
/// grabbed part says so in its description.
pub(super) fn curve_nodes(
    (id, kind, view, mark): (&UiId, &WidgetViewKind, &kudelma_canvas::CurveView, &str),
    data: &CurveData,
    rect: WorldRect,
    grabbed: Option<CurvePart>,
    focusable: bool,
    window: &dyn Fn(WorldRect) -> Rect,
    nodes: &mut CustomNodes,
) {
    let style = crate::canvas::canvas_style();
    let layout = kudelma_canvas::CurveLayout::new(
        Rect::new(Point::new(rect.x, rect.y), Size::new(rect.width, rect.height)),
        style,
    );
    let side = style.canvas.controls.curve_point_target;
    let around = |at: [f32; 2]| {
        let centre = layout.to_world(at);
        window(WorldRect {
            x: centre.x - side * 0.5,
            y: centre.y - side * 0.5,
            width: side,
            height: side,
        })
    };
    let count = data.points.len();
    let number = |value: f32, min: f64| Value::Number {
        value: f64::from(value),
        min,
        max: 1.0,
        step: Some(f64::from(kudelma_canvas::CURVE_POINT_STEP)),
    };
    // A point's sliders say the markers it holds, then whether it is
    // grabbed, so a screen reader hears what a flag shows.
    let describe = |access: Access, part, holds: &str| {
        let grab = (grabbed == Some(part)).then_some(GRABBED);
        match (holds.is_empty(), grab) {
            (true, None) => access,
            (true, Some(grab)) => access.description(grab),
            (false, None) => access.description(holds.to_owned()),
            (false, Some(grab)) => access.description(format!("{holds} {grab}")),
        }
    };
    for (point, &[x, y]) in data.points.iter().enumerate() {
        let holds = point_said(data, point);
        let end = point == 0 || point + 1 == count;
        let part = CurvePart::Point(point);
        let time = Access::new(Role::Slider, format!("Point {} {}", point + 1, view.x_word)).value(number(x, 0.0));
        let time = if end {
            time.states(kudelma_ui::access::States {
                read_only: true,
                ..kudelma_ui::access::States::default()
            })
        } else {
            time.action(Action::Increment)
                .action(Action::Decrement)
                .action(Action::SetValue)
        };
        let level = Access::new(Role::Slider, format!("Point {} {}", point + 1, view.y_word)).value(number(y, 0.0));
        let level = if data.is_pinned(point) {
            level.states(kudelma_ui::access::States {
                read_only: true,
                ..kudelma_ui::access::States::default()
            })
        } else {
            level
                .action(Action::Increment)
                .action(Action::Decrement)
                .action(Action::SetValue)
        };
        // Each opens the point's menu, which moves a marker to it.
        for (level, access) in [(false, time), (true, level)] {
            let access = access.action(Action::ShowContextMenu);
            let piece = Piece::CurvePoint { point, level };
            let built = add(
                nodes,
                &piece_id(id, kind, piece),
                describe(access, part, &holds),
                around([x, y]),
            );
            if focusable {
                built.focusable();
            }
        }
    }
    for segment in 0..count.saturating_sub(1) {
        let (from, to) = (data.points[segment], data.points[segment + 1]);
        let middle = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5];
        let bend = data.bends.get(segment).copied().unwrap_or(0.0);
        let access = Access::new(Role::Slider, format!("Segment {} bend", segment + 1)).value(Value::Number {
            value: f64::from(bend),
            min: -1.0,
            max: 1.0,
            step: Some(f64::from(kudelma_canvas::CURVE_BEND_STEP)),
        });
        // A jump, a flat segment, and one with a smooth end show no bend, so
        // theirs is only read.
        let access = if data.bends_at(segment) {
            access
                .action(Action::Increment)
                .action(Action::Decrement)
                .action(Action::SetValue)
        } else {
            access.states(kudelma_ui::access::States {
                read_only: true,
                ..kudelma_ui::access::States::default()
            })
        };
        let shaped = if data.is_shaped(segment) { SHAPED_SAID } else { "" };
        let part = CurvePart::Segment(segment);
        let piece = Piece::CurveSegment(segment);
        let built = add(
            nodes,
            &piece_id(id, kind, piece),
            describe(access, part, shaped),
            around(middle),
        );
        if focusable {
            built.focusable();
        }
    }
    // The expand mark, a button that opens the larger view, after the
    // curve's points and segments.
    let target = layout.expand_target(style.canvas.controls.curve_expand_target);
    if let Some(target) = target.filter(|_| view.expands) {
        let access = Access::new(Role::Button, mark.to_owned()).action(Action::Click);
        let built = add(
            nodes,
            &piece_id(id, kind, Piece::Expand),
            access,
            window(WorldRect {
                x: target.x,
                y: target.y,
                width: target.width,
                height: target.height,
            }),
        );
        if focusable {
            built.focusable();
        }
    }
}

/// The markers point `point` of `data` holds, as a screen reader says
/// them, one short sentence each in its label: "Hold marker here.", or
/// "Loop start marker here. Loop end marker here.", or nothing when it
/// holds none (panel-widgets.md, Curve, Screen reader).
fn marker_words(data: &CurveData, point: usize) -> String {
    let said: Vec<String> = (data.flags.iter())
        .filter(|flag| flag.point == point)
        .map(|flag| marker_here(&flag.label))
        .collect();
    said.join(" ")
}

/// What a screen reader and the larger view say of a segment with a smooth
/// end, whose bend waits.
pub(crate) const SHAPED_SAID: &str = "Shaped by a smooth point.";

/// What a screen reader says of point `point` of `data` besides its place:
/// its markers, then that it is pinned, then that it is smooth, or why it is
/// always a corner. A corner that can be smooth says nothing of its kind.
fn point_said(data: &CurveData, point: usize) -> String {
    let kind = data.kinds.get(point).copied().unwrap_or_default();
    let kind = match kind {
        kudelma_canvas::PointKind::Smooth => Some(crate::curve_edits::SMOOTH_SAID),
        kind => kind.always_corner(),
    };
    let said = [
        Some(marker_words(data, point)),
        data.pinned_words(point),
        kind.map(str::to_owned),
    ];
    let said: Vec<String> = said.into_iter().flatten().filter(|words| !words.is_empty()).collect();
    said.join(" ")
}

/// "Hold marker here.": what a screen reader and the status line say of a
/// marker on a point, in its label as the module declares it.
pub(crate) fn marker_here(label: &str) -> String {
    format!("{label} marker here.")
}

/// What the status line announces as a curve's selected part moves from
/// `before` to `after`: a grab, with what its keys do, or a let-go on the
/// same part. Nothing when the selection moves or ends, since the reader
/// then says where the focus went.
pub(crate) fn curve_grab_said(before: Option<FocusedCurve>, after: Option<FocusedCurve>) -> Option<String> {
    let (before, after) = (before?, after?);
    let [let_go, point, segment] = curve_said();
    match (before.grab, after.grab) {
        (false, true) => Some(match after.part {
            CurvePart::Segment(_) => segment,
            _ => point,
        }),
        (true, false) if before.part == after.part => Some(let_go),
        _ => None,
    }
}

/// Every line a curve's grab or let-go announces: the let-go, a point's
/// grab, and a segment's grab, so the keys can take each back.
pub(crate) fn curve_said() -> [String; 3] {
    [
        LET_GO_SAID.to_owned(),
        sentences(&[GRABBED.to_owned(), kudelma_canvas::POINT_GRAB_HINT.to_owned()]),
        sentences(&[GRABBED.to_owned(), kudelma_canvas::SEGMENT_GRAB_HINT.to_owned()]),
    ]
}
