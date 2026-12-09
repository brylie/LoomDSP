use super::*;
use crate::scene::{HoverText, ModuleView, PanelView, Scene, WidgetView, WidgetViewKind};
use crate::stats::RenderCounts;
use crate::{CanvasInput, CanvasModel, DataViews, FrameCache, PanelValues};
use loom_style::DARK;
use std::collections::BTreeSet;

/// A curve 9 by 6 grid units whose axes read as time and level.
fn view() -> CurveView {
    CurveView {
        size: (9, 6),
        x_word: "time".into(),
        y_word: "level".into(),
    }
}

/// A rise, a jump, and a fall: three segments over four points, the jump
/// drawn as an upright piece.
fn data(top: f32) -> CurveData {
    CurveData {
        points: vec![[0.0, 0.0], [0.5, 0.4], [0.5, top], [1.0, 0.0]],
        line: vec![[0.0, 0.0], [0.25, 0.3], [0.5, 0.4], [0.5, top], [1.0, 0.0]],
        words: String::new(),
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
                given_size: None,
                takes_modulation: false,
            }],
            ..PanelView::default()
        },
    }
}

/// The corners of the area map to the ends of both axes, `y` up, and a
/// world point maps back to the place it came from, held to 0 to 1 outside.
#[test]
fn a_layout_maps_the_curve_and_back() {
    let rect = Rect::new(Point::new(100.0, 40.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let layout = CurveLayout::new(rect, &DARK);
    let plot = layout.plot();
    assert!(plot.x > rect.x && plot.y > rect.y, "inside the widget");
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

/// The picture is a box and a dot on each point, and one piece of line
/// between each two places of the line, from the first point to the last.
#[test]
fn a_picture_is_its_box_its_points_and_its_line() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let layout = CurveLayout::new(rect, &DARK);
    let picture = curve_picture(&data(1.0), &layout, &DARK);
    assert_eq!(picture.shapes.len(), 1 + 4);
    assert_eq!(picture.lines.len(), 4);
    assert_eq!(picture.len(), 9);
    let (start, _) = picture.lines[0].ends();
    let (_, end) = picture.lines[3].ends();
    assert_eq!(start, layout.to_world([0.0, 0.0]));
    assert_eq!(end, layout.to_world([1.0, 0.0]));
    // The jump is upright.
    let (from, to) = picture.lines[2].ends();
    assert_eq!(from.x, to.x);
    assert!(to.y < from.y);
    // An empty curve draws its box alone.
    let empty = curve_picture(&CurveData::default(), &layout, &DARK);
    assert_eq!((empty.shapes.len(), empty.lines.len()), (1, 0));
}

/// Points closer across than `curve_point_room` on average draw no dots,
/// which would merge into a bar: 64 points on the smallest curve show
/// their line alone, and as many on a wide box keep their dots.
#[test]
fn close_points_draw_their_line_alone() {
    let many = CurveData {
        points: (0..64).map(|i| [i as f32 / 63.0, (i % 2) as f32]).collect(),
        line: (0..64).map(|i| [i as f32 / 63.0, (i % 2) as f32]).collect(),
        words: String::new(),
    };
    let small = Rect::new(Point::new(0.0, 0.0), Size::new(9.0 * GRID, 6.0 * GRID));
    let picture = curve_picture(&many, &CurveLayout::new(small, &DARK), &DARK);
    assert_eq!(
        (picture.shapes.len(), picture.lines.len()),
        (1, 63),
        "the box and the line"
    );
    let wide = Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 400.0));
    let picture = curve_picture(&many, &CurveLayout::new(wide, &DARK), &DARK);
    assert_eq!(picture.shapes.len(), 1 + 64, "the box and a dot on each point");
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
    assert_eq!((geometry.shapes.len(), geometry.lines.len()), (2 * 5, 2 * 4));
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
    assert_eq!(frame.data.as_ref().map(|d| d.lines.len()), Some(4));
}

/// A curve is no control and takes no modulation, the keyboard passes it
/// by while it has nothing to edit, and it is the size its panel gives it.
#[test]
fn a_curve_is_no_focus_stop_and_no_control() {
    let widget = &tile(1, 0.0).panel.widgets[0];
    assert!(!widget.is_control());
    assert!(!widget.is_focus_stop());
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
