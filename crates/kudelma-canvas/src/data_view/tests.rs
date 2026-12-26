use super::*;
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};
use crate::stats::RenderCounts;
use crate::{CanvasInput, CanvasModel, FrameCache, PanelValues};
use kudelma_style::DARK;
use std::collections::BTreeSet;

mod blocks;
mod keys;

/// True when the two lists hold the same shapes, byte for byte.
fn same(a: &[Shape], b: &[Shape]) -> bool {
    bytemuck::cast_slice::<Shape, u8>(a) == bytemuck::cast_slice::<Shape, u8>(b)
}

/// A lane of `form` called `label`.
fn lane(label: &str, form: LaneForm) -> GridLaneView {
    GridLaneView {
        label: label.into(),
        form,
        kind: None,
    }
}

/// A grid of a gate lane and a value lane, 4 across.
fn grid() -> GridView {
    GridView {
        layout: Default::default(),
        lanes: vec![lane("Kick", LaneForm::Gates), lane("Level", LaneForm::Values)],
        across: 4,
        steps: 4,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    }
}

/// A tile `id` at `x` with a knob, then `grid` under it.
fn tile(id: u32, x: f32, grid: GridView) -> ModuleView {
    let widget = |kind, y| WidgetView {
        kind,
        x: 0,
        y,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: false,
        level: false,
        joined: None,
    };
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: "Steps".into(),
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(x, 0.0),
        inputs: vec![],
        outputs: vec![],
        panel: PanelView {
            width: 11,
            height: 8,
            widgets: vec![
                widget(WidgetViewKind::Knob { steps: 0 }, 0),
                widget(WidgetViewKind::Grid(Box::new(grid)), 3),
            ],
            ..PanelView::default()
        },
    }
}

/// A cell that is on, or at `value`.
fn on() -> GridCell {
    GridCell::new(true, 0.0)
}
fn at(value: f32) -> GridCell {
    GridCell::new(false, value)
}

/// Gates on the first and third step of two drawn, and two values.
fn data(first: bool) -> GridData {
    GridData {
        lanes: vec![vec![GridCell::new(first, 0.0), at(0.0), on()], vec![at(0.5), at(1.0)]],
        ..GridData::default()
    }
}

/// Two units a step and a lane, a marker row, a column of lane names only
/// with more than one lane, and a scrollbar row only when it scrolls.
#[test]
fn a_grid_is_two_units_a_step_and_a_lane() {
    assert_eq!(grid().size(), (8, 5), "no column of names");
    let scrolling = GridView {
        layout: Default::default(),
        scrolls: true,
        picker: false,
        under_face: false,
        adds: false,
        ..grid()
    };
    assert_eq!(scrolling.size(), (8, 5 + BAR_UNITS));
    let alone = GridView {
        layout: Default::default(),
        lanes: vec![lane("Kick", LaneForm::Gates)],
        ..grid()
    };
    assert_eq!(alone.size(), (8, 4), "one lane: no column, and a caption row");
    let module = tile(1, 0.0, grid());
    assert_eq!(module.panel.widgets[1].size(), (8, 5));
    assert!(!module.panel.widgets[1].is_control());
}

/// The same data again moves no generation; new data, or a grid forgotten,
/// does.
#[test]
fn the_generation_moves_only_with_the_data() {
    let mut views = DataViews::default();
    assert!(views.set(1, 1, data(true)));
    let generation = views.generation();
    assert!(!views.set(1, 1, data(true)));
    assert_eq!(views.generation(), generation);
    views.retain(|_, _| true);
    assert_eq!(views.generation(), generation);
    assert!(views.set(1, 1, data(false)));
    assert_ne!(views.generation(), generation);
    let generation = views.generation();
    views.retain(|_, _| false);
    assert_ne!(views.generation(), generation);
    assert!(views.grid(1, 1).is_none());
}

/// Two stores never share a generation, even with the same data, so a
/// store put in another's place is never taken for it.
#[test]
fn no_two_stores_share_a_generation() {
    let (mut first, mut second) = (DataViews::default(), DataViews::default());
    assert_ne!(first.generation(), second.generation(), "new");
    first.set(1, 1, data(true));
    assert_ne!(first.generation(), second.generation(), "one moved");
    second.set(1, 1, data(true));
    assert_ne!(first.generation(), second.generation(), "the same data");
    first.retain(|_, _| false);
    assert_ne!(first.generation(), second.generation(), "one forgot");
}

/// Each form draws its cell so that its state shows by shape, not by
/// colour alone: a filled box, an empty frame, a bar at least an edge line
/// high, a hollow bar at least two strips high for an off gate's value, and
/// a filled strip for an on gate with no value.
#[test]
fn each_form_draws_its_cell_by_shape() {
    let style = &DARK;
    let inner = Rect::new(Point::new(10.0, 20.0), Size::new(32.0, 32.0));
    let (value, none) = (style.roles.value, Color::TRANSPARENT);
    let (radius, width) = (style.canvas.controls.cell_radius, style.canvas.controls.body_edge);
    let on_cell = Shape::new(inner, radius, value, value, width);
    let empty = empty_cell(inner, style);
    let half = Rect::new(Point::new(10.0, 36.0), Size::new(32.0, 16.0));
    let bar = |fill, border| Shape::new(half, radius, fill, border, width);
    let half_on = GridCell::new(true, 0.5);
    let strip = style.canvas.controls.cell_strip;
    let base = Rect::new(Point::new(10.0, 52.0 - strip), Size::new(32.0, strip));
    let strip = |fill, border| Shape::new(base, radius, fill, border, width);
    let rise = |height: f32, fill| {
        let rect = Rect::new(Point::new(10.0, 52.0 - height), Size::new(32.0, height));
        Shape::new(rect, radius, fill, value, width)
    };
    let (line, hollow) = (width, 2.0 * style.canvas.controls.cell_strip);
    let cases = [
        (LaneForm::Gates, on(), vec![on_cell]),
        (LaneForm::Gates, at(0.5), vec![empty]),
        (LaneForm::Chords, on(), vec![on_cell]),
        (LaneForm::Chords, at(0.0), vec![empty]),
        (LaneForm::Values, at(0.5), vec![empty, bar(value, value)]),
        (LaneForm::Values, at(0.0), vec![empty]),
        (LaneForm::Values, at(0.01), vec![empty, rise(line, value)]),
        (LaneForm::Both, half_on, vec![empty, bar(value, value)]),
        (LaneForm::Both, at(0.5), vec![empty, bar(none, value)]),
        (LaneForm::Both, on(), vec![empty, strip(value, value)]),
        (
            LaneForm::Both,
            GridCell::new(true, 0.01),
            vec![empty, strip(value, value)],
        ),
        (LaneForm::Both, at(0.0), vec![empty]),
        (LaneForm::Both, at(0.15), vec![empty, rise(hollow, none)]),
    ];
    for (form, cell, shapes) in cases {
        assert!(
            same(&cell_shapes(form, GridAttribute::Value, cell, inner, style), &shapes),
            "{form:?} {cell:?}"
        );
    }
    // A value past 1 draws a full bar, no taller.
    let full = cell_shapes(LaneForm::Values, GridAttribute::Value, at(3.0), inner, style);
    assert!(same(&full[1..], &[Shape::new(inner, radius, value, value, width)]));
}

/// In an attribute view a step that plays draws its attribute filled, an
/// off gate outlined when it is not the default, and the plain empty cell
/// when it is. The tick marks an off gate that holds an attribute other
/// than its default that the view does not show. A repeat draws that many
/// segments side by side, and a chance of 0 a sliver on the baseline.
#[test]
fn an_off_gate_draws_its_attribute_outlined_and_ticks_what_is_hidden() {
    let style = &DARK;
    let controls = &style.canvas.controls;
    let inner = Rect::new(Point::new(10.0, 20.0), Size::new(32.0, 32.0));
    let (value, none) = (style.roles.value, Color::TRANSPARENT);
    let (radius, width) = (controls.cell_radius, controls.body_edge);
    let frame = empty_cell(inner, style);
    let filled = |rect| Shape::new(rect, radius, value, value, width);
    let outlined = |rect| Shape::new(rect, radius, none, value, width);
    let side = controls.cell_tick_side + 2.0 * controls.edge;
    let band = Rect::new(
        Point::new(42.0 - controls.body_edge - side, 20.0 + controls.body_edge),
        Size::new(side, side),
    );
    let tile = style.surfaces.tile;
    let tick = [
        Shape::new(band, 0.0, tile, tile, 0.0),
        Shape::new(
            band.expand(-controls.edge),
            0.0,
            controls.cell_tick,
            controls.cell_tick,
            0.0,
        ),
    ];
    let with_tick = |mut shapes: Vec<Shape>| {
        shapes.extend(tick);
        shapes
    };
    let marked = GridCell {
        chance: 0.5,
        repeat: 4,
        accent: true,
        ..GridCell::OFF
    };
    let half = Rect::new(Point::new(10.0, 36.0), Size::new(32.0, 16.0));
    let sliver = Rect::new(Point::new(10.0, 52.0 - width), Size::new(32.0, width));
    let high = 2.0 * controls.cell_strip;
    let least = Rect::new(Point::new(10.0, 52.0 - high), Size::new(32.0, high));
    let gap = controls.cell_segment_gap;
    let segments = |parts: u8, mark: &dyn Fn(Rect) -> Shape| {
        let wide = (32.0 - gap * f32::from(parts - 1)) / f32::from(parts);
        (0..parts)
            .map(|part| {
                mark(Rect::new(
                    Point::new(10.0 + f32::from(part) * (wide + gap), 20.0),
                    Size::new(wide, 32.0),
                ))
            })
            .collect::<Vec<_>>()
    };
    // An off gate's repeat: one outline, and a line between two parts, so
    // the holes are all as wide.
    let divided = |parts: u8| {
        let hole = (32.0 - f32::from(parts + 1) * width) / f32::from(parts);
        let mut shapes = vec![outlined(inner)];
        shapes.extend((1..parts).map(|part| {
            let x = 10.0 + f32::from(part) * (hole + width);
            let line = Rect::new(Point::new(x, 20.0), Size::new(width, 32.0));
            Shape::new(line, 0.0, value, value, 0.0)
        }));
        shapes
    };
    let with = |mut shapes: Vec<Shape>| {
        shapes.insert(0, frame);
        shapes
    };
    let cases = [
        // An off gate at every default is the plain empty cell.
        (GridAttribute::Chance, GridCell::OFF, vec![frame]),
        (GridAttribute::Repeat, GridCell::OFF, vec![frame]),
        (GridAttribute::Accent, GridCell::OFF, vec![frame]),
        // A step that plays draws its attribute filled, with no tick.
        (
            GridAttribute::Chance,
            GridCell { on: true, ..marked },
            vec![frame, filled(half)],
        ),
        (
            GridAttribute::Repeat,
            GridCell {
                on: true,
                repeat: 2,
                ..GridCell::OFF
            },
            with(segments(2, &filled)),
        ),
        (
            GridAttribute::Repeat,
            GridCell {
                on: true,
                ..GridCell::OFF
            },
            vec![frame, filled(inner)],
        ),
        // An off gate draws the attribute outlined, and ticks the others.
        (GridAttribute::Chance, marked, with_tick(vec![frame, outlined(half)])),
        (
            GridAttribute::Chance,
            GridCell {
                chance: 0.5,
                ..GridCell::OFF
            },
            vec![frame, outlined(half)],
        ),
        (
            GridAttribute::Chance,
            GridCell {
                repeat: 4,
                ..GridCell::OFF
            },
            with_tick(vec![frame]),
        ),
        (GridAttribute::Repeat, marked, with_tick(with(divided(4)))),
        (GridAttribute::Accent, marked, with_tick(vec![frame, outlined(inner)])),
        // A chance of 0 is a sliver on the baseline on an on gate, and on an
        // off one a hollow bar two strips high, so its inside shows: never
        // the empty cell.
        (
            GridAttribute::Chance,
            GridCell {
                on: true,
                chance: 0.0,
                ..GridCell::OFF
            },
            vec![frame, filled(sliver)],
        ),
        (
            GridAttribute::Chance,
            GridCell {
                chance: 0.0,
                ..GridCell::OFF
            },
            vec![frame, outlined(least)],
        ),
        // The Value view hides every attribute.
        (GridAttribute::Value, marked, with_tick(vec![frame])),
        (GridAttribute::Value, GridCell::OFF, vec![frame]),
    ];
    for (shows, cell, shapes) in cases {
        let drawn = cell_shapes(LaneForm::Gates, shows, cell, inner, style);
        assert!(same(&drawn, &shapes), "{shows:?} {cell:?}: {drawn:?}");
    }
    // A value lane has no gate, so every step plays.
    let values = cell_shapes(LaneForm::Values, GridAttribute::Chance, GridCell::OFF, inner, style);
    assert!(same(&values, &[frame, filled(inner)]));
    // A chord lane draws its chords in every view.
    let chord = cell_shapes(LaneForm::Chords, GridAttribute::Accent, on(), inner, style);
    assert!(same(
        &chord,
        &[Shape::new(inner, radius, value, value, controls.body_edge)]
    ));
}

/// An off gate at a low value and an on gate at 0 differ in shape, not by
/// fill alone: the hollow bar is twice the strip's height, so its inside
/// shows, and at the Reduced step the two still differ by 2 px or more.
#[test]
fn an_off_gate_at_a_low_value_is_not_an_on_gate_at_0() {
    let style = &DARK;
    let inner = Rect::new(Point::new(0.0, 0.0), Size::new(27.0, 27.0));
    let strip = style.canvas.controls.cell_strip;
    let (value, none, radius, width) = (
        style.roles.value,
        Color::TRANSPARENT,
        style.canvas.controls.cell_radius,
        style.canvas.controls.body_edge,
    );
    let rise = |height: f32, fill| {
        let rect = Rect::new(Point::new(0.0, 27.0 - height), Size::new(27.0, height));
        Shape::new(rect, radius, fill, value, width)
    };
    let on_at_0 = cell_shapes(LaneForm::Both, GridAttribute::Value, on(), inner, style);
    let off_low = cell_shapes(LaneForm::Both, GridAttribute::Value, at(0.15), inner, style);
    assert!(same(&on_at_0[1..], &[rise(strip, value)]));
    assert!(same(&off_low[1..], &[rise(2.0 * strip, none)]));
    let zoom = style.detail_zooms().reduced;
    assert!(strip * zoom >= 2.0, "the hollow bar is 2 px taller or more at {zoom}");
}

/// A bar stays in its cell, whatever strip a style asks for.
#[test]
fn a_bar_is_never_taller_than_its_cell() {
    let inner = Rect::new(Point::new(0.0, 10.0), Size::new(20.0, 20.0));
    let mut tall = DARK.clone();
    tall.canvas.controls.cell_strip = 100.0;
    let controls = &tall.canvas.controls;
    let value = tall.roles.value;
    for (cell, fill) in [(on(), value), (at(0.15), Color::TRANSPARENT)] {
        let full = Shape::new(inner, controls.cell_radius, fill, value, controls.body_edge);
        let shapes = cell_shapes(LaneForm::Both, GridAttribute::Value, cell, inner, &tall);
        assert!(same(&shapes[1..], &[full]), "{cell:?}");
    }
}

/// A lane draws only its drawn steps, and no more than fit across: the
/// first lane's 3 cells and the second's 2, each a frame, with a bar under
/// each value above 0 and a dot in each off gate.
#[test]
fn a_lane_draws_its_drawn_steps_only() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(11.0 * GRID, 5.0 * GRID));
    let shapes = grid_picture(&grid(), &data(true), GridPlace::new(rect.position(), 0), &DARK).shapes;
    // The off gate in the middle has its dot.
    assert_eq!(shapes.len(), 3 + 1 + 2 + 2);
    let narrow = GridView { across: 1, ..grid() };
    assert_eq!(
        grid_picture(&narrow, &data(true), GridPlace::new(rect.position(), 0), &DARK)
            .shapes
            .len(),
        1 + 2
    );
    // The first cell sits at the left edge, in the middle of its row, inset
    // on each side.
    let inset = DARK.canvas.controls.cell_inset;
    let side = f32::from(CELL_UNITS) * GRID;
    let pitch = grid().cell_rect(GridPlace::new(rect.position(), 0), 0, 0).width;
    let first = Rect::new(
        Point::new(inset, GRID + (side - pitch) / 2.0 + inset),
        Size::new(pitch - 2.0 * inset, pitch - 2.0 * inset),
    );
    let style = &DARK;
    let expected = Shape::new(
        first,
        style.canvas.controls.cell_radius,
        style.roles.value,
        style.roles.value,
        style.canvas.controls.body_edge,
    );
    assert!(same(&shapes[..1], &[expected]));
}

/// The pictures are built once and kept: a frame with nothing new, a pan,
/// a zoom, or a knob turn builds none. New data on one grid builds that
/// grid's picture alone, and no control. Zoomed out to the header-and-jacks
/// step, no grid draws.
#[test]
fn a_picture_is_built_only_when_its_grid_changes() {
    let scene = Scene::new(vec![tile(1, 0.0, grid()), tile(2, 400.0, grid())], vec![]);
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    views.set(1, 1, data(true));
    views.set(2, 1, data(true));
    let values = PanelValues::default();
    let builds = || RenderCounts::this_thread().data_builds;
    let controls = || RenderCounts::this_thread().control_builds;
    let mut state = CanvasInput::default();
    let cache = FrameCache::default();
    let size = Size::new(800.0, 600.0);
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let before = builds();
    let frame = state.frame(&model, size, &cache);
    assert_eq!(builds() - before, 2);
    assert_eq!(frame.data.as_ref().map(|d| d.shapes.len()), Some(2 * 8));
    let before = (builds(), controls());
    let _ = state.frame(&model, size, &cache);
    state.camera.origin = Point::new(30.0, 10.0);
    let _ = state.frame(&model, size, &cache);
    state.camera.zoom = 0.75;
    let _ = state.frame(&model, size, &cache);
    assert_eq!((builds(), controls()), before);
    // A knob turn rebuilds the controls only.
    let mut turned = PanelValues::default();
    turned.set(1, 0, crate::WidgetValue::default());
    drop(model);
    let model = CanvasModel::new(&scene, &none).values(&turned).data(&views);
    let _ = state.frame(&model, size, &cache);
    assert_eq!(builds(), before.0);
    assert_eq!(controls(), before.1 + 1);
    let _ = state.frame(&model, size, &cache);
    let still = cache.built();
    // New data on tile 2 builds its picture alone, and the frame budget
    // counts its shapes, not the kept picture's.
    drop(model);
    views.set(2, 1, data(false));
    let model = CanvasModel::new(&scene, &none).values(&turned).data(&views);
    let _ = state.frame(&model, size, &cache);
    assert_eq!(builds(), before.0 + 1);
    assert_eq!(controls(), before.1 + 1);
    let picture = grid_picture(&grid(), &data(false), GridPlace::new(Point::new(0.0, 0.0), 0), &DARK)
        .shapes
        .len()
        + crate::curve_view::expand_mark(Rect::new(Point::ORIGIN, Size::new(12.0, 12.0)), &DARK).len();
    assert_eq!(
        cache.built() - still,
        u32::try_from(picture).unwrap(),
        "one picture's shapes"
    );
    // Too far out to draw a widget.
    state.camera.zoom = 0.3;
    let frame = state.frame(&model, size, &cache);
    assert_eq!(frame.data.as_ref().map_or(0, |d| d.shapes.len()), 0);
}

/// A lane's name is found in its row of the column of lane names, and
/// nowhere else: not on the cells, not above the lanes, and not on a grid
/// of one lane, which has no column.
#[test]
fn a_lane_name_is_found_in_its_row_of_the_column() {
    let origin = Point::new(100.0, 50.0);
    let view = grid().enlarged();
    let in_row = |lane: f32| Point::new(origin.x + GRID, origin.y + 2.0 * GRID + (lane * 2.0 + 1.0) * GRID);
    assert_eq!(view.name_at(origin, in_row(0.0)), Some((0, 0)));
    assert_eq!(view.name_at(origin, in_row(1.0)), Some((1, 0)));
    let cells = Point::new(view.lane_origin(origin, 0, 0).x + 1.0, in_row(0.0).y);
    assert_eq!(view.name_at(origin, cells), None, "the cells");
    assert_eq!(
        view.name_at(origin, Point::new(in_row(0.0).x, origin.y + 1.0)),
        None,
        "the marker row"
    );
    assert_eq!(grid().name_at(origin, in_row(0.0)), None, "no names on a tile");
    let alone = GridView {
        layout: Default::default(),
        lanes: vec![lane("Kick", LaneForm::Gates)],
        ..grid()
    };
    assert_eq!(alone.name_at(origin, in_row(0.0)), None, "no column");
}

/// Above the header-and-jacks step a focus move or reduced motion keeps
/// the grids' geometry, so nothing builds or uploads. At that step the
/// focused tile alone draws its grids, so a focus move there counts.
#[test]
fn a_focus_move_keeps_the_grids_above_the_header_step() {
    let scene = Scene::new(vec![tile(1, 0.0, grid()), tile(2, 400.0, grid())], vec![]);
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    views.set(1, 1, data(true));
    views.set(2, 1, data(true));
    let mut state = CanvasInput::default();
    let cache = FrameCache::default();
    let size = Size::new(800.0, 600.0);
    let geometry = |state: &mut CanvasInput, focus: Option<u32>, reduced: bool| {
        let model = CanvasModel::new(&scene, &none)
            .data(&views)
            .focused_tile(focus)
            .reduced_motion(reduced);
        state.frame(&model, size, &cache).data.expect("grids drawn")
    };
    state.camera.zoom = 0.75;
    let first = geometry(&mut state, Some(1), false);
    assert!(
        Arc::ptr_eq(&first, &geometry(&mut state, Some(2), false)),
        "a focus move"
    );
    assert!(
        Arc::ptr_eq(&first, &geometry(&mut state, Some(2), true)),
        "reduced motion"
    );
    state.camera.zoom = 0.5;
    let one = geometry(&mut state, Some(1), false);
    assert!(
        !Arc::ptr_eq(&one, &geometry(&mut state, Some(2), false)),
        "the focused tile draws"
    );
}

/// With full motion on, a new playing step changes the draw key, so the
/// window wakes for it, and the same step leaves the key as it was
/// (panel-widgets.md, Step grid, Playing step): no tick asks for a grid's
/// frame.
#[test]
fn a_new_playing_step_changes_the_draw_key_at_full_motion() {
    let scene = Scene::new(vec![tile(1, 0.0, grid())], vec![]);
    let none = BTreeSet::new();
    let playing = |step| crate::GridPlaying {
        steps: vec![Some(step), None],
        column: false,
    };
    let mut values = PanelValues::default();
    values.set_grid_playing(1, 1, Some(playing(0)));
    let key = |values: &PanelValues| {
        CanvasModel::new(&scene, &none)
            .values(values)
            .reduced_motion(false)
            .draw_key()
    };
    let first = key(&values);
    values.set_grid_playing(1, 1, Some(playing(0)));
    assert_eq!(key(&values), first, "the same step");
    values.set_grid_playing(1, 1, Some(playing(1)));
    assert_ne!(key(&values), first, "a new step");
}

/// A frame's record holds its step grids' cells, so the gallery compares
/// them (visual-system.md, How CI compares the gallery).
#[test]
fn a_frame_records_its_grids_cells() {
    let scene = Scene::new(vec![tile(1, 0.0, grid())], vec![]);
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    views.set(1, 1, data(true));
    let state = CanvasInput::default();
    let model = CanvasModel::new(&scene, &none).data(&views);
    let frame = state.frame(&model, Size::new(800.0, 600.0), &FrameCache::default());
    let cells = frame.data.as_ref().expect("grids drawn").shapes.len();
    let record = frame.record();
    let list = record
        .lists
        .iter()
        .find(|l| l.name == "data.shapes")
        .expect("the cells' list");
    assert!(cells > 0, "a grid draws cells");
    assert_eq!(list.items.len(), cells);
}

/// A press finds the drawn cell under it by its square, and none on the
/// column of lane names, the marker row, past a lane's drawn steps, or
/// past the steps drawn across.
#[test]
fn a_cell_is_found_by_its_square_and_only_where_drawn() {
    let view = grid();
    let origin = Point::new(10.0, 20.0);
    let place = GridPlace::new(origin, 0);
    let side = f32::from(CELL_UNITS) * GRID;
    let centre = |lane: usize, step: usize| view.cell_rect(place, lane, step).center();
    let data = data(true);
    assert_eq!(view.cell_at(place, &data, centre(0, 0)), Some((0, 0)));
    assert_eq!(view.cell_at(place, &data, centre(0, 2)), Some((0, 2)));
    assert_eq!(view.cell_at(place, &data, centre(1, 1)), Some((1, 1)));
    assert_eq!(
        view.cell_at(place, &data, centre(1, 2)),
        None,
        "past the lane's drawn steps"
    );
    let name = Point::new(origin.x + 1.0, centre(0, 0).y);
    assert_eq!(
        view.cell_at(place, &data, name),
        Some((0, 0)),
        "no column of names on a tile"
    );
    let marker = Point::new(centre(0, 0).x, origin.y + GRID * 0.5);
    assert_eq!(view.cell_at(place, &data, marker), None, "the marker row");
    let below = Point::new(centre(1, 0).x, centre(1, 0).y + side);
    assert_eq!(view.cell_at(place, &data, below), None, "under the lanes");
    let long = GridData {
        lanes: vec![vec![on(); 8], vec![at(0.5); 8]],
        ..GridData::default()
    };
    assert_eq!(view.cell_at(place, &long, centre(0, 3)), Some((0, 3)));
    assert_eq!(
        view.cell_at(place, &long, centre(0, 4)),
        None,
        "past the steps drawn across"
    );
    // The square's edge belongs to the cell whose square starts there.
    let square = view.cell_rect(place, 0, 1);
    let edge = Point::new(square.x, square.y);
    assert_eq!(view.cell_at(place, &long, edge), Some((0, 1)));
}

/// A drag along a lane finds its step by the pointer's x alone, clamped to
/// the lane's drawn steps, and a height stands for a value from the top of
/// a cell's inside to its bottom.
#[test]
fn a_drag_along_a_lane_stays_in_its_steps() {
    let view = grid();
    let origin = Point::new(0.0, 0.0);
    let place = GridPlace::new(origin, 0);
    let data = data(true);
    let x = |lane: usize, step: usize| Point::new(view.cell_rect(place, lane, step).center().x, 0.0);
    let at = |x: f32| Point::new(x, 0.0);
    assert_eq!(view.step_along(place, &data, (0, 0), x(0, 2)), Some(2));
    assert_eq!(
        view.step_along(place, &data, (0, 0), at(-100.0)),
        Some(0),
        "left of the lane"
    );
    assert_eq!(
        view.step_along(place, &data, (0, 0), at(1000.0)),
        Some(2),
        "past its last drawn step"
    );
    assert_eq!(view.step_along(place, &data, (1, 0), at(1000.0)), Some(1));
    let empty = GridData {
        lanes: vec![vec![], vec![]],
        ..GridData::default()
    };
    assert_eq!(view.step_along(place, &empty, (0, 0), x(0, 0)), None);
    let cell = view.cell_rect(place, 1, 0);
    let inset = DARK.canvas.controls.cell_inset;
    assert_eq!(view.value_at(place, (1, 0), cell.y + inset, inset), 1.0);
    assert_eq!(view.value_at(place, (1, 0), cell.y + cell.height - inset, inset), 0.0);
    assert!((view.value_at(place, (1, 0), cell.center().y, inset) - 0.5).abs() < 1e-6);
    assert_eq!(
        view.value_at(place, (1, 0), cell.y - 50.0, inset),
        1.0,
        "above the lane"
    );
    assert_eq!(
        view.value_at(place, (1, 0), cell.y + 500.0, inset),
        0.0,
        "below the lane"
    );
}

/// A scroll builds the scrolled grid's picture alone: no other grid's, no
/// control, and no tile, and the scene keeps its generation, since the
/// first step in view is view state beside the grid's data, not part of
/// the scene (panel-widgets.md, Step grid, Scrolling).
#[test]
fn a_scroll_builds_only_its_grid_s_picture() {
    let scrolling = GridView {
        layout: Default::default(),
        scrolls: true,
        picker: false,
        under_face: false,
        adds: false,
        ..grid()
    };
    let scene = Scene::new(vec![tile(1, 0.0, scrolling.clone()), tile(2, 400.0, scrolling)], vec![]);
    let long = GridData {
        lanes: vec![vec![on(); 12], vec![at(0.5); 12]],
        ..GridData::default()
    };
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    views.set(1, 1, long.clone());
    views.set(2, 1, long.clone());
    let values = PanelValues::default();
    let counts = || {
        let counts = RenderCounts::this_thread();
        (counts.data_builds, counts.control_builds, counts.scene_builds)
    };
    let state = CanvasInput::default();
    let cache = FrameCache::default();
    let size = Size::new(800.0, 600.0);
    let generation = scene.generation();
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let _ = state.frame(&model, size, &cache);
    let before = counts();
    drop(model);
    assert!(views.set_first(2, 1, 4));
    assert!(!views.set_first(2, 1, 4), "the same place moves nothing");
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let frame = state.frame(&model, size, &cache);
    let (data, controls, tiles) = counts();
    assert_eq!(data, before.0 + 1, "the scrolled grid's picture alone");
    assert_eq!((controls, tiles), (before.1, before.2), "no control and no tile");
    assert_eq!(scene.generation(), generation);
    // The scrolled picture draws steps 5 to 8, as the first grid draws 1
    // to 4: the same count of shapes, and the bar's thumb moved.
    let first = grid_picture(&grid_with_bar(), &long, GridPlace::new(Point::ORIGIN, 0), &DARK).shapes;
    let scrolled = grid_picture(&grid_with_bar(), &long, GridPlace::new(Point::ORIGIN, 4), &DARK).shapes;
    assert_eq!(first.len(), scrolled.len());
    assert!(!same(&first, &scrolled));
    assert!(frame.data.is_some());
}

/// [`grid`] with a scrollbar.
fn grid_with_bar() -> GridView {
    GridView {
        layout: Default::default(),
        scrolls: true,
        picker: false,
        under_face: false,
        adds: false,
        ..grid()
    }
}

/// A grid that scrolls draws only the steps in view, and its bar: the
/// thumb's share of the track is the share of steps in view, it sits at the
/// first step in view, and a grid with nowhere to scroll draws an empty
/// row.
#[test]
fn the_bar_shows_where_the_view_is() {
    let view = grid_with_bar();
    let long = GridData {
        lanes: vec![vec![on(); 12], vec![at(0.5); 12]],
        ..GridData::default()
    };
    let scroll = &DARK.chrome.scroll;
    let at = |first| {
        view.bar_parts(
            GridPlace::new(Point::ORIGIN, first),
            &long,
            scroll.width,
            scroll.min_thumb,
        )
        .expect("somewhere to scroll")
    };
    let start = at(0);
    assert!(
        (start.thumb.width - start.track.width / 3.0).abs() < 0.5,
        "4 of 12 in view"
    );
    assert_eq!(start.thumb.x, start.track.x);
    let end = at(8);
    assert!((end.thumb.x + end.thumb.width - (end.track.x + end.track.width)).abs() < 0.01);
    assert!(start.back.width >= BAR_ARROW.min(start.row.width / 3.0) - 0.01);
    assert_eq!(view.in_view(GridPlace::new(Point::ORIGIN, 8), &long, 0), 8..12);
    assert_eq!(view.last_first(&long), 8);
    // Every step fits: no thumb and no arrows.
    assert!(
        view.bar_parts(
            GridPlace::new(Point::ORIGIN, 0),
            &data(true),
            scroll.width,
            scroll.min_thumb
        )
        .is_none()
    );
    // A cell out of view is found by no point, and a cell in view by its
    // square.
    let place = GridPlace::new(Point::ORIGIN, 8);
    assert_eq!(
        view.cell_at(place, &long, view.cell_rect(place, 0, 9).center()),
        Some((0, 9))
    );
    assert_eq!(view.cell_at(place, &long, view.cell_rect(place, 0, 7).center()), None);
}

/// The scrollbar's whole row takes the pointer, top edge to bottom edge,
/// though its track and thumb are thinner: the arrows, the track on each
/// side of the thumb, and the thumb (WCAG 2.2, SC 2.5.8).
#[test]
fn the_whole_bar_row_takes_the_pointer() {
    let view = grid_with_bar();
    let long = GridData {
        lanes: vec![vec![on(); 12], vec![at(0.5); 12]],
        ..GridData::default()
    };
    let scroll = &DARK.chrome.scroll;
    let place = GridPlace::new(Point::ORIGIN, 4);
    let parts = view.bar_parts(place, &long, scroll.width, scroll.min_thumb).unwrap();
    assert!(
        parts.track.height < parts.row.height,
        "the track is thinner than the row"
    );
    let (top, bottom) = (parts.row.y + 0.1, parts.row.y + parts.row.height - 0.1);
    for (x, part) in [
        (parts.back.center().x, BarPart::Back),
        (parts.track.x + 0.5, BarPart::PageBack),
        (parts.thumb.center().x, BarPart::Thumb),
        (parts.track.x + parts.track.width - 0.5, BarPart::PageForward),
        (parts.forward.center().x, BarPart::Forward),
    ] {
        for y in [top, bottom] {
            let found = view.bar_at(place, &long, (scroll.width, scroll.min_thumb), Point::new(x, y));
            assert_eq!(found, Some(part), "at ({x}, {y})");
        }
    }
    let below = Point::new(parts.thumb.center().x, parts.row.y + parts.row.height + 0.1);
    assert_eq!(view.bar_at(place, &long, (scroll.width, scroll.min_thumb), below), None);
}

/// The scrollbar's end arrows are plain triangles: strips that narrow
/// evenly to a tip, each from the base and narrower than the last, inside
/// the arrow's part of the row.
#[test]
fn the_bar_s_arrows_are_plain_triangles() {
    let base = DARK.canvas.controls.arrow[0];
    let centre = Point::new(50.0, 20.0);
    let shapes = crate::controls::triangle(centre, crate::controls::Pointing::Right, base, &DARK);
    assert!(shapes.len() >= 4, "enough strips to read as a slope: {}", shapes.len());
    let widths: Vec<f32> = shapes.iter().map(|s| s.rect()[3]).collect();
    assert_eq!(widths[0], base, "the back is the full base");
    assert!(
        widths.windows(2).all(|w| w[1] < w[0]),
        "each strip narrower: {widths:?}"
    );
    let steps: Vec<f32> = widths.windows(2).map(|w| w[0] - w[1]).collect();
    assert!(
        steps.iter().all(|step| (step - steps[0]).abs() < 1e-4),
        "an even slope: {steps:?}"
    );
    // Each strip is centred across, and each reaches nearer the tip.
    for pair in shapes.windows(2) {
        let [_, y, _, height] = pair[0].rect();
        assert!((y + height / 2.0 - centre.y).abs() < 1e-4);
        let end = |r: [f32; 4]| r[0] + r[2];
        assert!(end(pair[1].rect()) > end(pair[0].rect()), "Right points right");
    }
    let left = crate::controls::triangle(centre, crate::controls::Pointing::Left, base, &DARK);
    assert!(left[1].rect()[0] < left[0].rect()[0], "Left points left");
    assert_eq!(
        left[1].rect()[0] + left[1].rect()[2],
        left[0].rect()[0] + left[0].rect()[2],
        "from one base"
    );
}

/// What a step grid draws to be read meets the mark floor, 3:1, on the
/// tile, and the floors list each on the tile so CI keeps it there: the
/// cells' and the track's outline, the thumb, the end arrows, and a focused
/// cell's ring (`kudelma_style::uses`, NFR-UX-08).
#[test]
fn the_grid_s_marks_meet_the_mark_floor_on_the_tile() {
    use kudelma_style::measure::contrast_ratio;
    use kudelma_style::uses::colour_use;
    let tile = DARK.surfaces.tile;
    for (path, colour) in [
        ("surfaces.control_edge", DARK.surfaces.control_edge),
        ("chrome.quiet", DARK.chrome.quiet),
        ("surfaces.text_dim", DARK.surfaces.text_dim),
        ("canvas.part_focus_ring", DARK.canvas.part_focus_ring),
    ] {
        let ratio = contrast_ratio(colour, tile);
        assert!(ratio >= 3.0, "{path} on the tile: {ratio:.2}");
        let listed = colour_use(path).expect("a listed colour");
        assert!(
            listed.on.iter().any(|(surface, _)| *surface == "surfaces.tile"),
            "{path} is checked on the tile"
        );
    }
    // The bar draws with those colours and no other.
    let view = grid_with_bar();
    let long = GridData {
        lanes: vec![vec![on(); 12], vec![at(0.5); 12]],
        ..GridData::default()
    };
    let drawn = bar_shapes(&view, &long, GridPlace::new(Point::ORIGIN, 4), &DARK);
    // A colour as a shape uploads it.
    let up = |c: Color| Shape::new(Rect::default(), 0.0, c, c, 0.0).fill();
    let allowed = [
        DARK.surfaces.control_edge,
        DARK.chrome.quiet,
        DARK.surfaces.text_dim,
        Color::TRANSPARENT,
    ]
    .map(up);
    for shape in &drawn {
        assert!(
            allowed.contains(&shape.fill()) && allowed.contains(&shape.border()),
            "{shape:?}"
        );
    }
}

/// A new playing step moves the marks generation alone: the values'
/// generations, and with them the screen reader's nodes, stay, and the
/// next frame builds no picture, control, or tile.
#[test]
fn a_new_playing_step_moves_only_the_marks() {
    let scene = Scene::new(vec![tile(1, 0.0, grid())], vec![]);
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    views.set(
        1,
        1,
        GridData {
            lanes: vec![vec![on(); 4], vec![at(0.5); 4]],
            ..GridData::default()
        },
    );
    let mut values = PanelValues::default();
    let playing = |step| crate::GridPlaying {
        steps: vec![Some(step), None],
        column: false,
    };
    values.set_grid_playing(1, 1, Some(playing(0)));
    let counts = || {
        let counts = RenderCounts::this_thread();
        (counts.data_builds, counts.control_builds, counts.scene_builds)
    };
    let (state, cache, size) = (CanvasInput::default(), FrameCache::default(), Size::new(800.0, 600.0));
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let _ = state.frame(&model, size, &cache);
    drop(model);
    let before = counts();
    let generations = |values: &PanelValues| {
        (
            values.generation(),
            values.steady_generation(),
            values.live_generation(),
        )
    };
    let (kept, marks) = (generations(&values), values.marks_generation());
    values.set_grid_playing(1, 1, Some(playing(1)));
    values.set_grid_playing(1, 1, Some(playing(2)));
    assert_eq!(generations(&values), kept);
    assert_eq!(values.marks_generation(), marks + 2, "each new step moves the marks");
    values.set_grid_playing(1, 1, Some(playing(2)));
    assert_eq!(values.marks_generation(), marks + 2, "the same step moves nothing");
    let model = CanvasModel::new(&scene, &none).values(&values).data(&views);
    let _ = state.frame(&model, size, &cache);
    assert_eq!(counts(), before, "no picture, control, or tile");
}

/// A chord grid's selected-cell mark follows the current cell, step 1
/// until one moves, and moving it builds no grid picture: the mark is
/// drawn over the picture, not in it (panel-widgets.md, The selected
/// cell).
#[test]
fn the_selected_mark_follows_the_current_cell_and_builds_no_picture() {
    let chords = GridView {
        steps: 8,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        layout: Default::default(),
        lanes: vec![lane("Chord", LaneForm::Chords)],
        across: 4,
        scrolls: false,
        picker: true,
        under_face: false,
        adds: false,
    };
    let scene = Scene::new(vec![tile(1, 0.0, chords)], vec![]);
    let none = BTreeSet::new();
    let mut views = DataViews::default();
    views.set(
        1,
        1,
        GridData {
            lanes: vec![vec![at(0.0); 4]],
            chord_marks: vec![vec![ChordMark::Empty; 4]],
            ..GridData::default()
        },
    );
    let values = PanelValues::default();
    let state = CanvasInput::default();
    let cache = FrameCache::default();
    let size = Size::new(800.0, 600.0);
    let ring = Shape::new(Rect::default(), 0.0, DARK.roles.selection, DARK.roles.selection, 1.0).border();
    // The x of the mark's ring: the overlay shape bordered in the
    // selection colour.
    let mark_x = |frame: &crate::CanvasFrame| -> Vec<f32> {
        (frame.overlay.shapes.iter())
            .filter(|shape| shape.border() == ring)
            .map(|shape| shape.rect()[0])
            .collect()
    };
    let mut cells = crate::CurrentCells::default();
    let model = CanvasModel::new(&scene, &none)
        .values(&values)
        .data(&views)
        .current_cells(&cells);
    let first = mark_x(&state.frame(&model, size, &cache));
    assert_eq!(first.len(), 1, "one mark, on step 1");
    let builds = RenderCounts::this_thread().data_builds;
    drop(model);
    cells.set(1, 1, 0, 2);
    let model = CanvasModel::new(&scene, &none)
        .values(&values)
        .data(&views)
        .current_cells(&cells);
    let third = mark_x(&state.frame(&model, size, &cache));
    assert_eq!(third.len(), 1);
    let step = f32::from(CELL_UNITS) * GRID;
    assert!(
        (third[0] - first[0] - 2.0 * step).abs() < 1e-3,
        "{first:?} then {third:?}"
    );
    assert_eq!(RenderCounts::this_thread().data_builds, builds, "no picture built");
}

/// A chord grid in a larger view whose Close has the keys draws neither the
/// ring round it nor the one on its cell, and keeps the mark on the
/// selected step: the lists edit that step whatever has the keys.
#[test]
fn the_selected_step_keeps_its_mark_while_the_keys_are_beside_it() {
    let chords = GridView {
        steps: 4,
        larger: true,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        layout: Default::default(),
        lanes: vec![lane("Chord", LaneForm::Chords)],
        across: 4,
        scrolls: false,
        picker: true,
        under_face: false,
        adds: false,
    };
    let scene = Scene::new(vec![tile(1, 0.0, chords)], vec![]);
    let selected = BTreeSet::from([1]);
    let mut views = DataViews::default();
    views.set(
        1,
        1,
        GridData {
            lanes: vec![vec![at(0.0); 4]],
            chord_marks: vec![vec![ChordMark::Empty; 4]],
            ..GridData::default()
        },
    );
    let drawn = |beside: bool| {
        let model = CanvasModel::new(&scene, &selected)
            .data(&views)
            .in_larger_view()
            .focus_policy(crate::CanvasFocusPolicy {
                text_field_keys: beside,
                ..crate::CanvasFocusPolicy::default()
            });
        let state = CanvasInput::still(
            &model,
            crate::Still {
                focus: Some((1, 1)),
                cell: Some((0, 2)),
                ..crate::Still::default()
            },
            std::time::Instant::now(),
        );
        let frame = state.frame(&model, Size::new(800.0, 600.0), &FrameCache::default());
        let count = |colour| {
            let like = Shape::new(Rect::default(), 0.0, colour, colour, 1.0).border();
            (frame.overlay.shapes.iter())
                .filter(|shape| shape.border() == like)
                .count()
        };
        let cell = count(DARK.canvas.part_focus_ring);
        // A selected tile's own edge is in the selection colour too.
        (count(DARK.roles.focus), cell > 0, count(DARK.roles.selection))
    };
    let (rings, cell, marks) = drawn(false);
    assert_eq!((rings, cell), (1, true));
    assert!(marks >= 1);
    let without = {
        let unmarked = CanvasModel::new(&scene, &selected).in_larger_view();
        let frame = CanvasInput::default().frame(&unmarked, Size::new(800.0, 600.0), &FrameCache::default());
        let like = Shape::new(Rect::default(), 0.0, DARK.roles.selection, DARK.roles.selection, 1.0).border();
        (frame.overlay.shapes.iter())
            .filter(|shape| shape.border() == like)
            .count()
    };
    assert_eq!(marks, without + 1, "the step's mark");
    assert_eq!(drawn(true), (0, false, marks), "the rings go, the mark stays");
}

/// Two gate lanes of 8 steps as rings.
fn rings() -> GridView {
    GridView {
        layout: GridLayout::Ring,
        lanes: vec![lane("Kick", LaneForm::Gates), lane("Hat", LaneForm::Gates)],
        across: 8,
        steps: 8,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    }
}

/// Every cell of `view`'s lanes, off, 8 to a lane.
fn ring_data(view: &GridView) -> GridData {
    GridData {
        lanes: vec![vec![GridCell::new(false, 0.0); usize::from(view.across)]; view.lanes.len()],
        ..GridData::default()
    }
}

/// A ring grid's cells go clockwise from the top, the first lane outermost,
/// each inside its ring's square and clear of its neighbours.
#[test]
fn a_ring_s_cells_go_clockwise_from_the_top() {
    let view = rings();
    let (width, height) = view.size();
    assert_eq!(width, height, "two lanes, so no caption row");
    assert_eq!(view.label_units(), 0);
    let centre = view.ring_centre(Point::ORIGIN);
    let half = f32::from(width) * GRID / 2.0;
    assert_eq!(centre, Point::new(half, half));
    assert!(view.ring_inner(0) > view.ring_inner(1), "the first lane outermost");
    let place = GridPlace::new(Point::ORIGIN, 0);
    let inset = DARK.canvas.controls.cell_inset;
    let eighth = std::f32::consts::TAU / 8.0;
    for lane in 0..2 {
        for step in 0..8 {
            let cell = view.sector(Point::ORIGIN, lane, step, inset);
            let middle = cell.start + cell.sweep / 2.0;
            assert!((middle - step as f32 * eighth).abs() < 1e-5, "{lane} {step}");
            let next = view.sector(Point::ORIGIN, lane, step + 1, inset);
            let gap = (next.start - cell.start - cell.sweep) * cell.middle();
            assert!((gap - 2.0 * inset).abs() < 1e-3, "{lane} {step}: {gap}");
            let (ring, bounds) = (view.ring_rect(Point::ORIGIN, lane), view.cell_rect(place, lane, step));
            let inside = bounds.x >= ring.x - 1e-3
                && bounds.y >= ring.y - 1e-3
                && bounds.x + bounds.width <= ring.x + ring.width + 1e-3
                && bounds.y + bounds.height <= ring.y + ring.height + 1e-3;
            assert!(inside, "lane {lane} step {step} inside its ring's square");
        }
    }
    let (outer, inner) = (
        view.sector(Point::ORIGIN, 0, 0, inset),
        view.sector(Point::ORIGIN, 1, 0, inset),
    );
    let strip = DARK.canvas.controls.cell_strip;
    assert!(
        outer.inner - inner.outer > strip,
        "a playing strip clears the next ring"
    );
    assert!(outer.outer + strip <= half, "and stays inside the grid");
    let one = GridView {
        lanes: vec![lane("Kick", LaneForm::Gates)],
        ..rings()
    };
    assert_eq!(one.size().1, one.size().0 + 1, "one lane has its caption's row");
}

/// A press anywhere in a step's share of its ring finds its cell, the gaps
/// included, and a drag along a lane finds the step by its angle round the
/// centre, wherever the pointer is.
#[test]
fn a_ring_finds_its_cells_by_place_and_by_angle() {
    let view = rings();
    let data = ring_data(&view);
    let place = GridPlace::new(Point::new(30.0, 45.0), 0);
    let centre = view.ring_centre(place.origin);
    let at = |radius: f32, angle: f32| Point::new(centre.x + radius * angle.sin(), centre.y - radius * angle.cos());
    for lane in 0..2 {
        for step in 0..8 {
            let slot = view.sector(place.origin, lane, step, 0.0);
            for radius in [slot.inner - 2.9, slot.middle(), slot.outer + 2.9] {
                for along in [0.01, 0.5, 0.99] {
                    let point = at(radius, slot.start + along * slot.sweep);
                    assert_eq!(
                        view.cell_at(place, &data, point),
                        Some((lane, step)),
                        "{radius} {along}"
                    );
                    assert_eq!(view.step_along(place, &data, (1 - lane, 0), point), Some(step));
                }
            }
        }
    }
    assert_eq!(view.cell_at(place, &data, centre), None, "the middle holds no cell");
    let far_left = Point::new(centre.x - 1000.0, centre.y);
    assert_eq!(
        view.step_along(place, &data, (0, 0), far_left),
        Some(6),
        "a quarter back"
    );
    assert_eq!(view.beside(place, -1000.0), 0, "a ring never scrolls");
}

/// The lanes' names are stacked in the middle of the rings, the first lane's
/// at the top, clear of the pointer at step 1, and the pointer finds them. A
/// ring of one lane has its name in its caption instead.
#[test]
fn a_ring_s_names_stand_in_its_middle() {
    let view = GridView {
        lanes: ["Kick", "Snare", "Hat", "Clap"]
            .map(|name| lane(name, LaneForm::Gates))
            .into(),
        ..rings()
    };
    let origin = Point::new(15.0, 30.0);
    let centre = view.ring_centre(origin);
    let hole = view.ring_inner(3) as f32;
    let pointer = ring::first_step(&view, origin, &DARK);
    let base = pointer
        .iter()
        .map(|s| s.rect()[1] + s.rect()[3])
        .fold(f32::MIN, f32::max);
    for lane in 0..4 {
        let name = view.name_rect(origin, lane, 0);
        assert_eq!(view.name_at(origin, name.center()), Some((lane, 0)));
        assert!((name.center_x() - centre.x).abs() < 1e-3);
        let (x, y) = (
            name.width / 2.0,
            (name.y - centre.y).abs().max((name.y + name.height - centre.y).abs()),
        );
        assert!(x.hypot(y) < hole, "lane {lane} inside the hole");
        assert!(name.y >= base, "lane {lane} under the pointer");
    }
    let one = GridView {
        lanes: vec![lane("Kick", LaneForm::Gates)],
        ..rings()
    };
    assert_eq!(one.name_width(), 0.0);
    assert_eq!(one.name_at(origin, one.ring_centre(origin)), None);
}

/// A sector's upright box reaches to where it crosses the right of the
/// centre, not only to its corners, and trimming it never turns it over.
#[test]
fn a_sector_s_box_holds_its_curve() {
    let quarter = std::f32::consts::FRAC_PI_2;
    let sector = ring::Sector {
        centre: Point::ORIGIN,
        inner: 10.0,
        outer: 20.0,
        start: quarter / 2.0,
        sweep: quarter,
    };
    let bounds = sector.bounds();
    assert!((bounds.x + bounds.width - 20.0).abs() < 1e-4);
    assert!((bounds.x - 10.0 * (quarter / 2.0).sin()).abs() < 1e-4);
    let gone = sector.trim(100.0);
    assert!(gone.sweep >= 0.0 && gone.outer >= gone.inner);
}

/// An off gate's repeat on a ring is one outline with a line between two
/// parts, and every hole is as wide.
#[test]
fn an_off_repeat_on_a_ring_is_one_frame_with_dividers() {
    let controls = &DARK.canvas.controls;
    let view = rings();
    let held = GridCell {
        repeat: 4,
        ..GridCell::OFF
    };
    let whole = view.sector(Point::ORIGIN, 1, 3, controls.cell_inset);
    {
        let body = whole;
        let mut arcs = Vec::new();
        ring::cell(held, GridAttribute::Repeat, body, &DARK, &mut arcs);
        let line = controls.body_edge / body.middle();
        let hole = (body.sweep - 5.0 * line) / 4.0;
        let mut expected = vec![body.fill(DARK.surfaces.slot)];
        expected.extend(body.frame(controls.body_edge, DARK.roles.value));
        assert_eq!(arcs.len(), expected.len() + 3, "three dividers");
        let bytes = |arcs: &[ArcShape]| bytemuck::cast_slice::<_, u8>(arcs).to_vec();
        assert_eq!(bytes(&arcs[..5]), bytes(&expected));
        for (part, arc) in (1u8..).zip(&arcs[5..]) {
            let start = body.start + f32::from(part) * (hole + line);
            assert!((arc.start() - start).abs() < 1e-5, "divider {part}");
        }
        assert!(
            hole * body.middle() > 2.0 * controls.body_edge,
            "the holes are wider than the lines"
        );
    }
}

/// A tile's step cell takes a press across its whole pitch and its lane's
/// row: 36 × 40 px at 100%, over the 24 px of WCAG 2.2, SC 2.5.8, and at
/// least a control's 32 px grip across (panel-widgets.md, Step grid).
#[test]
fn a_step_cell_is_a_large_enough_target() {
    const ROW: f32 = CELL_UNITS as f32 * crate::GRID;
    const { assert!(GROUPED_PITCH >= 32.0 && ROW >= 32.0) };
}

/// An empty step draws a round dot at its centre, `cell_dot` across in
/// `control_edge` with no outline: an off gate at its default, a value at 0,
/// and an empty chord step. A step that holds something, or a value lane in
/// an attribute view, has none (panel-widgets.md, Step grid, Cells;
/// ADR-0096).
#[test]
fn an_empty_step_has_a_dot() {
    let style = &DARK;
    let side = style.canvas.controls.cell_dot;
    let dot = empty_dot(Point::new(26.0, 36.0), style);
    let rect = Rect::new(Point::new(26.0 - side / 2.0, 36.0 - side / 2.0), Size::new(side, side));
    let colour = style.surfaces.control_edge;
    assert!(same(&[dot], &[Shape::new(rect, side / 2.0, colour, colour, 0.0)]));
    let (value, chance) = (GridAttribute::Value, GridAttribute::Chance);
    let half = GridCell { chance: 0.5, ..at(0.0) };
    for (form, shows, cell, empty) in [
        (LaneForm::Gates, value, at(0.0), true),
        (LaneForm::Gates, value, on(), false),
        (LaneForm::Chords, value, at(0.0), true),
        (LaneForm::Values, value, at(0.0), true),
        (LaneForm::Values, value, at(0.5), false),
        (LaneForm::Both, value, at(0.0), true),
        (LaneForm::Both, value, at(0.5), false),
        (LaneForm::Both, value, on(), false),
        (LaneForm::Gates, chance, at(0.0), true),
        (LaneForm::Gates, chance, half, false),
        (LaneForm::Gates, chance, on(), false),
        (LaneForm::Values, chance, at(0.0), false),
    ] {
        assert_eq!(is_empty(form, shows, cell), empty, "{form:?} {shows:?} {cell:?}");
    }
}

/// On a ring, each empty cell has its dot at the middle of its sector, and
/// an on gate has none (ADR-0096).
#[test]
fn an_empty_ring_cell_has_a_dot() {
    let view = rings();
    let mut data = ring_data(&view);
    data.lanes[0][3] = on();
    let place = GridPlace::new(Point::ORIGIN, 0);
    let arcs = ring::cells(&view, &data, place, &DARK);
    let inset = DARK.canvas.controls.cell_inset;
    let bytes = |arc: &crate::gpu::Arc| bytemuck::bytes_of(arc).to_vec();
    let has = |lane, step| {
        let dot = bytes(&ring::empty_dot(view.sector(Point::ORIGIN, lane, step, inset), &DARK));
        arcs.iter().any(|arc| bytes(arc) == dot)
    };
    assert!(!has(0, 3), "an on gate has no dot");
    for (lane, step) in [(0, 0), (0, 4), (1, 3), (1, 7)] {
        assert!(has(lane, step), "lane {lane} step {step}");
    }
}

/// A ring lane shorter than its ring draws its own steps in their places
/// and nothing in the rest of its ring: no slot and no dot past its length,
/// and every step it draws stays where it was (panel-widgets.md, Step grid,
/// Cells).
#[test]
fn a_short_ring_lane_leaves_the_rest_of_its_ring_empty() {
    let view = rings();
    let mut data = ring_data(&view);
    data.lanes[0].truncate(5);
    let place = GridPlace::new(Point::ORIGIN, 0);
    let arcs = ring::cells(&view, &data, place, &DARK);
    let inset = DARK.canvas.controls.cell_inset;
    let bytes = |arc: &crate::gpu::Arc| bytemuck::bytes_of(arc).to_vec();
    let drawn = |lane, step| {
        let slot = bytes(&view.sector(Point::ORIGIN, lane, step, inset).fill(DARK.surfaces.slot));
        arcs.iter().any(|arc| bytes(arc) == slot)
    };
    for step in 0..5 {
        assert!(drawn(0, step), "step {step} plays");
    }
    for step in 5..8 {
        assert!(!drawn(0, step), "step {step} is past the length");
        assert!(drawn(1, step), "the other lane keeps step {step}");
    }
}
