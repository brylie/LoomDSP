use super::*;
use crate::scene::{HoverText, ModuleView, PanelView, Scene, WidgetView, WidgetViewKind};
use crate::stats::RenderCounts;
use crate::{CanvasInput, CanvasModel, DataViews, FrameCache, PanelValues};
use kudelma_style::DARK;
use std::collections::BTreeSet;

/// A curve 9 by 6 grid units whose axes read as time and level.
fn view() -> CurveView {
    CurveView {
        size: (9, 6),
        x_word: "time".into(),
        y_word: "level".into(),
        snap: [0, 0],
        signal: None,
        expands: true,
        quarters: false,
    }
}

/// `view` playing `signal`, with no expand mark, so a test of the curve's
/// own picture counts only the curve.
fn bare(signal: Option<SignalRole>) -> CurveView {
    CurveView {
        signal,
        expands: false,
        ..view()
    }
}

/// A rise, a jump, and a fall: three segments over four points, the jump
/// drawn as an upright piece.
fn data(top: f32) -> CurveData {
    CurveData {
        points: vec![[0.0, 0.0], [0.5, 0.4], [0.5, top], [1.0, 0.0]],
        line: vec![[0.0, 0.0], [0.25, 0.3], [0.5, 0.4], [0.5, top], [1.0, 0.0]],
        bends: vec![0.0; 4],
        ..CurveData::default()
    }
}

/// A tile `id` at `x` holding one curve.
fn tile(id: u32, x: f32) -> ModuleView {
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: "Curve".into(),
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(x, 0.0),
        inputs: vec![],
        outputs: vec![],
        panel: PanelView {
            width: 9,
            height: 6,
            widgets: vec![WidgetView {
                kind: WidgetViewKind::Curve(Box::new(view())),
                x: 0,
                y: 0,
                label: "Shape".into(),
                hover: HoverText::default(),
                hidden: false,
                exposed: false,
                inert: false,
                unused: None,
                given_size: None,
                takes_modulation: false,
                level: false,
                joined: None,
            }],
            ..PanelView::default()
        },
    }
}

/// The larger view's curve: its quarters, and no expand mark.
fn larger(signal: Option<SignalRole>) -> CurveView {
    CurveView {
        quarters: true,
        ..bare(signal)
    }
}

/// The corners of the area map to the ends of both axes, `y` up, and a
/// world point maps back to the place it came from, held to 0 to 1 outside.
#[test]
fn a_layout_maps_the_curve_and_back() {
    let rect = Rect::new(Point::new(100.0, 40.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let layout = CurveLayout::new(rect, &DARK);
    let plot = layout.plot();
    assert!(plot.x >= rect.x && plot.y >= rect.y, "inside the widget");
    assert!(
        plot.y + plot.height <= rect.y + rect.height - GRID,
        "above the caption row"
    );
    let (low, high) = (layout.to_world([0.0, 0.0]), layout.to_world([1.0, 1.0]));
    assert!(low.x < high.x && low.y > high.y, "x right, y up");
    // A point at an edge is drawn whole inside the box.
    let half = DARK.canvas.controls.curve_point * 0.5;
    assert!(low.x - half >= plot.x && low.y + half <= plot.y + plot.height);
    assert!(high.x + half <= plot.x + plot.width && high.y - half >= plot.y);
    for at in [[0.0, 0.0], [0.25, 0.8], [1.0, 1.0]] {
        let back = layout.to_curve(layout.to_world(at));
        assert!(
            (back[0] - at[0]).abs() < 1e-5 && (back[1] - at[1]).abs() < 1e-5,
            "{at:?}"
        );
    }
    assert_eq!(layout.to_curve(Point::new(0.0, 0.0)), [0.0, 1.0]);
    assert_eq!(layout.to_curve(Point::new(1e4, 1e4)), [1.0, 0.0]);
}

/// The picture is a box under the line, one piece of line between each two
/// places of the line, from the first point to the last, and no point: the
/// line shows alone until a player is in the picture. The larger view, which
/// is open to edit, has a point on each place that can move.
#[test]
fn a_picture_is_its_box_and_its_line() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let layout = CurveLayout::new(rect, &DARK);
    let picture = curve_picture(&data(1.0), &bare(None), &layout, &DARK);
    assert_eq!(picture.shapes.len(), 1);
    assert_eq!(picture.lines.len(), 4);
    assert!(picture.over.is_empty(), "no point at rest");
    assert_eq!(picture.len(), 5);
    let larger = curve_picture(&data(1.0), &larger(None), &layout, &DARK);
    assert_eq!(larger.over.len(), 2 * 4, "a gap and a point on each place");
    let (start, _) = picture.lines[0].ends();
    let (_, end) = picture.lines[3].ends();
    assert_eq!(start, layout.to_world([0.0, 0.0]));
    assert_eq!(end, layout.to_world([1.0, 0.0]));
    // The jump is upright.
    let (from, to) = picture.lines[2].ends();
    assert_eq!(from.x, to.x);
    assert!(to.y < from.y);
    // An empty curve draws its box alone.
    let empty = curve_picture(&CurveData::default(), &bare(None), &layout, &DARK);
    assert_eq!((empty.shapes.len(), empty.lines.len(), empty.over.len()), (1, 0, 0));
}

/// Points closer across than `curve_point_room` on average draw no dots,
/// which would merge into a bar: 64 points on the smallest curve show
/// their line alone, and as many on a wide box keep their dots.
#[test]
fn close_points_draw_their_line_alone() {
    let many = CurveData {
        points: (0..64).map(|i| [i as f32 / 63.0, (i % 2) as f32]).collect(),
        line: (0..64).map(|i| [i as f32 / 63.0, (i % 2) as f32]).collect(),
        bends: vec![0.0; 64],
        ..CurveData::default()
    };
    let small = Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let picture = curve_picture(&many, &larger(None), &CurveLayout::new(small, &DARK), &DARK);
    assert_eq!(
        (picture.shapes.len(), picture.lines.len(), picture.over.len()),
        (1, 6 + 63, 0),
        "the box, its quarters and the line"
    );
    let wide = Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 400.0));
    let picture = curve_picture(&many, &larger(None), &CurveLayout::new(wide, &DARK), &DARK);
    assert_eq!(picture.over.len(), 2 * 64, "a dot on each point");
}

/// Rule 7: a curve's picture is built when its data changes, never per
/// frame. A pan, a zoom, or another frame builds none, new data on one
/// curve builds that curve alone, and the lines reach the frame's data.
#[test]
fn a_curve_builds_only_when_its_data_changes() {
    let scene = Scene::new(vec![tile(1, 0.0), tile(2, 400.0)], vec![]);
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    assert!(views.set_curve(1, 0, data(1.0)));
    assert!(views.set_curve(2, 0, data(1.0)));
    let generation = views.generation();
    assert!(!views.set_curve(2, 0, data(1.0)), "the same data is no change");
    assert_eq!(views.generation(), generation);
    let values = PanelValues::default();
    let builds = || RenderCounts::this_thread().data_builds;
    let mut state = CanvasInput::default();
    let cache = FrameCache::default();
    let size = Size::new(800.0, 600.0);
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let before = builds();
    let frame = state.frame(&model, size, &cache);
    assert_eq!(builds() - before, 2);
    let geometry = frame.data.as_ref().expect("data geometry");
    assert_eq!(
        (geometry.shapes.len(), geometry.lines.len(), geometry.over.len()),
        // Each curve's four pieces and its expand mark's six strokes.
        (2, 2 * (4 + 6), 0)
    );
    let before = builds();
    let _ = state.frame(&model, size, &cache);
    state.camera.origin = Point::new(30.0, 10.0);
    let _ = state.frame(&model, size, &cache);
    state.camera.zoom = 0.75;
    let _ = state.frame(&model, size, &cache);
    assert_eq!(builds(), before);
    drop(model);
    assert!(views.set_curve(2, 0, data(0.8)));
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let _ = state.frame(&model, size, &cache);
    assert_eq!(builds(), before + 1, "the changed curve alone");
    // Gone from the store, gone from the frame.
    drop(model);
    views.retain(|module, _| module == 1);
    assert!(views.curve(2, 0).is_none());
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let frame = state.frame(&model, size, &cache);
    assert_eq!(frame.data.as_ref().map(|d| d.lines.len()), Some(4 + 6));
}

/// A curve is no control and takes no modulation, but the keyboard stops
/// on it, since its keys edit it, and it is the size its panel gives it.
#[test]
fn a_curve_is_a_focus_stop_and_no_control() {
    let widget = &tile(1, 0.0).panel.widgets[0];
    assert!(!widget.is_control());
    assert!(widget.is_focus_stop());
    assert_eq!(widget.size(), (9, 6));
}

/// A curve's hover text has its label as the title and its words, the
/// ones its node says, as the value line; with no data yet it has none.
#[test]
fn a_curve_s_hover_text_says_its_words() {
    let scene = Scene::new(vec![tile(1, 0.0)], vec![]);
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    views.set_curve(
        1,
        0,
        CurveData {
            words: "4 points, time 0.00 to 1.00".into(),
            flags: Vec::new(),
            ..data(1.0)
        },
    );
    let model = CanvasModel::new(&scene, &none).data(&views);
    let (title, _, value, _) = model
        .hover_content(&CanvasInput::default(), crate::hover::HoverTarget::Control(1, 0))
        .expect("a curve has hover text");
    assert_eq!(title, "Shape");
    assert_eq!(value.as_deref(), Some("4 points, time 0.00 to 1.00"));
    let empty = DataViews::default();
    let model = CanvasModel::new(&scene, &none).data(&empty);
    let (_, _, value, _) = model
        .hover_content(&CanvasInput::default(), crate::hover::HoverTarget::Control(1, 0))
        .expect("a curve has hover text");
    assert_eq!(value, None);
}

/// `data(1.0)` with these flags, each `(point, shape)`, counted as markers
/// in order.
pub(super) fn flagged(flags: &[(usize, FlagShape)]) -> CurveData {
    CurveData {
        flags: (flags.iter().enumerate())
            .map(|(marker, &(point, shape))| CurveFlag {
                marker,
                label: format!("Marker {marker}"),
                point,
                shape,
            })
            .collect(),
        ..data(1.0)
    }
}

/// The layout every flag test uses.
pub(super) fn flag_layout() -> CurveLayout {
    CurveLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID)),
        &DARK,
    )
}

/// A flag's foot stands `curve_flag_stem` above its point on a stem; a span's
/// start is right of the stem and its end left of it, so the two share one
/// stem back to back, and a square is right of it.
#[test]
fn flags_stand_on_stems_back_to_back() {
    let layout = flag_layout();
    let controls = &DARK.canvas.controls;
    let data = flagged(&[(1, FlagShape::Starts), (1, FlagShape::Ends), (0, FlagShape::Point)]);
    let places = flag_places(&data, &layout, &DARK);
    let at = layout.to_world([0.5, 0.4]);
    let foot = places[0].flag.y + places[0].flag.height;
    assert!(
        (foot - (at.y - controls.curve_flag_stem)).abs() < 1e-4,
        "its foot a stem above"
    );
    assert!((places[0].stem.center_x() - at.x).abs() < 1e-4);
    assert_eq!(
        (places[0].flag.x, places[0].left),
        (at.x, false),
        "a start right of its stem"
    );
    assert_eq!(places[1].flag.x + places[1].flag.width, at.x, "an end left of it");
    assert!(places[1].left);
    assert_eq!(places[0].stem, places[1].stem, "one stem");
    let first = layout.to_world([0.0, 0.0]);
    assert_eq!(
        (places[2].flag.x, places[2].left),
        (first.x, false),
        "a square right of its stem"
    );
}

/// At the box's edges a flag moves to stay inside it: one on a point at
/// the top hangs below it, clear of the dot, one with no room on its side
/// goes to the other side, and a second flag on a side stands further out.
#[test]
fn flags_stay_inside_the_box() {
    let layout = flag_layout();
    let plot = layout.plot();
    let controls = &DARK.canvas.controls;
    let data = flagged(&[
        (2, FlagShape::Point),
        (3, FlagShape::Starts),
        (3, FlagShape::Point),
        (0, FlagShape::Ends),
    ]);
    let places = flag_places(&data, &layout, &DARK);
    let top = layout.to_world([0.5, 1.0]);
    assert!(places[0].flag.y > top.y, "below a point at the top");
    assert!(
        places[0].flag.y + places[0].flag.height - top.y >= controls.curve_flag_stem - 1e-4,
        "a stem's length away from the dot"
    );
    let last = layout.to_world([1.0, 0.0]);
    assert!(places[1].left, "a start on the last point goes left");
    assert_eq!(places[1].flag.x + places[1].flag.width, last.x);
    assert!(places[2].left, "so does a square");
    assert!(
        (places[2].flag.y - (places[1].flag.y - controls.curve_flag[1])).abs() < 1e-4,
        "one flag higher than the first on its side"
    );
    let first = layout.to_world([0.0, 0.0]);
    assert!(!places[3].left, "an end on the first point goes right");
    assert_eq!(places[3].flag.x, first.x);
    for place in &places {
        let flag = place.flag;
        assert!(flag.x >= plot.x && flag.y >= plot.y, "{flag:?}");
        assert!(
            flag.x + flag.width <= plot.x + plot.width && flag.y + flag.height <= plot.y + plot.height,
            "{flag:?}"
        );
    }
}

/// A flag whose point the curve lacks has no place, and the others keep
/// their own flag's index.
#[test]
fn a_flag_off_the_curve_has_no_place() {
    let places = flag_places(
        &flagged(&[(9, FlagShape::Point), (1, FlagShape::Point)]),
        &flag_layout(),
        &DARK,
    );
    assert_eq!(places.iter().map(|place| place.index).collect::<Vec<_>>(), vec![1]);
}

/// Each flag adds its stem and its flag to the picture: a square is one
/// shape, a pennant a few strips.
#[test]
fn a_picture_draws_each_flag() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let layout = CurveLayout::new(rect, &DARK);
    let plain = curve_picture(&data(1.0), &bare(None), &layout, &DARK).over.len();
    let data = flagged(&[(0, FlagShape::Point), (1, FlagShape::Starts), (1, FlagShape::Ends)]);
    let flagged = curve_picture(&data, &bare(None), &layout, &DARK).over.len();
    assert!(flagged >= plain + 3 * 2, "{plain} then {flagged}");
}

/// A curve that names the signal its module plays draws its line in that
/// signal's colour, and one that names none in the text colour. Its points
/// take the line's colour, each over its gap with no edge, and the one a
/// player is on is orange.
#[test]
fn a_curve_takes_its_colour_from_its_signal() {
    use kudelma_ui::paint::packed;
    let layout = flag_layout();
    let (side, gap) = (DARK.canvas.controls.curve_point, DARK.faces.handle.gap);
    for (signal, colour) in [
        (Some(SignalRole::Modulation), DARK.roles.modulation),
        (None, DARK.surfaces.text),
    ] {
        let view = larger(signal);
        let picture = curve_picture(&data(1.0), &view, &layout, &DARK);
        assert!(picture.lines[6..].iter().all(|line| line.colour() == packed(colour)));
        assert_eq!(picture.over.len(), 2 * 4);
        let lit = view.point_mark(&data(1.0), 1, Point::ORIGIN, true, &DARK);
        let plain = picture.over.chunks(2).map(|point| (point, colour));
        for (point, colour) in plain.chain([(&lit[..], DARK.roles.value)]) {
            assert_eq!(point[0].fill(), packed(DARK.surfaces.well));
            assert_eq!(point[0].rect()[2], side + 2.0 * gap);
            assert_eq!(point[1].fill(), packed(colour));
            assert_eq!(point[1].rect()[2], side);
            assert!(point.iter().all(|s| s.radius() == 0.0 && s.border_width() == 0.0));
        }
    }
}

/// The expand mark is six strokes in a square at
/// the right end of the caption row, under the box and lined up with its
/// right edge; a larger view's layout has none (panel-widgets.md, Larger
/// view).
#[test]
fn the_expand_mark_sits_under_the_box_at_its_right_end() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let layout = CurveLayout::new(rect, &DARK);
    let mark = layout.expand().expect("a tile's curve has a caption row");
    let plot = layout.plot();
    assert!(mark.y >= plot.y + plot.height, "the mark is under the box");
    assert!((mark.x + mark.width - (plot.x + plot.width)).abs() < 1e-3);
    assert!(mark.y + mark.height <= rect.y + rect.height);
    let target = layout.expand_target(24.0).unwrap();
    assert!((target.width - 24.0).abs() < 1e-3 && target.center().distance(mark.center()) < 1e-3);
    let plain = curve_picture(&data(1.0), &bare(None), &layout, &DARK);
    let marked = curve_picture(&data(1.0), &view(), &layout, &DARK);
    assert_eq!(marked.lines.len(), plain.lines.len() + 6);
    // Every stroke ends inside the mark's square.
    assert!(marked.lines[plain.lines.len()..].iter().all(|line| {
        let (from, to) = line.ends();
        [from, to].iter().all(|end| {
            end.x >= mark.x - 1e-3
                && end.x <= mark.x + mark.width + 1e-3
                && end.y >= mark.y - 1e-3
                && end.y <= mark.y + mark.height + 1e-3
        })
    }));
    assert!(CurveLayout::in_plot(plot, &DARK).expand().is_none());
}

/// A curve with its quarters draws six grid lines under its own line, at
/// a quarter, a half, and three quarters each way, inside its box.
#[test]
fn a_curve_s_quarters_are_six_lines_under_it() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let layout = CurveLayout::new(rect, &DARK);
    let plain = curve_picture(&data(1.0), &bare(None), &layout, &DARK);
    let quarters = CurveView {
        quarters: true,
        ..bare(None)
    };
    let gridded = curve_picture(&data(1.0), &quarters, &layout, &DARK);
    assert_eq!(gridded.lines.len(), plain.lines.len() + 6);
    // The grid first, so the curve's line is drawn over it.
    assert_eq!(gridded.lines[6..], plain.lines[..]);
    let (from, to) = gridded.lines[0].ends();
    let middle = layout.to_world([0.25, 0.5]);
    assert!(
        (from.x - middle.x).abs() < 1e-3 && (to.x - middle.x).abs() < 1e-3,
        "an upright line at a quarter"
    );
}

/// A corner is a square and a smooth point a circle, on a curve with a
/// signal and on one without, and a segment with a smooth end has no bend
/// handle.
#[test]
fn a_corner_is_square_and_a_smooth_point_round() {
    let data = CurveData {
        points: vec![[0.0, 0.0], [0.3, 0.6], [0.7, 1.0], [1.0, 0.0]],
        bends: vec![0.0; 4],
        line: vec![[0.0, 0.0], [0.3, 0.6], [0.7, 1.0], [1.0, 0.0]],
        kinds: vec![PointKind::End, PointKind::Corner, PointKind::Smooth, PointKind::End],
        ..CurveData::default()
    };
    for signal in [None, Some(SignalRole::Modulation)] {
        let picture = curve_picture(&data, &larger(signal), &flag_layout(), &DARK);
        // A point is two shapes, its gap and its mark.
        let each = 2;
        assert_eq!(picture.over.len(), each * data.points.len());
        for (point, marks) in picture.over.chunks(each).enumerate() {
            for mark in marks {
                let round = if point == 2 { mark.rect()[2] * 0.5 } else { 0.0 };
                assert_eq!(mark.radius(), round, "point {point}");
            }
        }
    }
    assert_eq!([0, 1, 2].map(|segment| data.bends_at(segment)), [true, false, false]);
}

/// A pinned end is a dim square with no gap, since it is no handle, and it
/// says where it is held. The points between stay handles.
#[test]
fn a_pinned_end_is_dim_and_says_so() {
    use kudelma_ui::paint::packed;
    let data = CurveData {
        points: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
        bends: vec![0.0; 3],
        line: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
        pinned: true,
        ..CurveData::default()
    };
    let picture = curve_picture(&data, &larger(Some(SignalRole::Modulation)), &flag_layout(), &DARK);
    let fills: Vec<_> = picture.over.iter().map(Shape::fill).collect();
    let [dim, well, line] = [DARK.surfaces.text_dim, DARK.surfaces.well, DARK.roles.modulation].map(packed);
    assert_eq!(fills, [dim, well, line, dim]);
    let words = [0, 1, 2].map(|point| data.pinned_words(point));
    let pinned = || Some("Pinned at 0. Unpin from the menu.".to_owned());
    assert_eq!(words, [pinned(), None, pinned()]);
}
