use super::*;
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};
use crate::stats::RenderCounts;
use crate::{CanvasInput, CanvasModel, FrameCache, PanelValues};
use loom_style::DARK;
use std::collections::BTreeSet;

/// True when the two lists hold the same shapes, byte for byte.
fn same(a: &[Shape], b: &[Shape]) -> bool {
    bytemuck::cast_slice::<Shape, u8>(a) == bytemuck::cast_slice::<Shape, u8>(b)
}

/// A lane of `form` called `label`.
fn lane(label: &str, form: LaneForm) -> GridLaneView {
    GridLaneView {
        label: label.into(),
        form,
    }
}

/// A grid of a gate lane and a value lane, 4 across.
fn grid() -> GridView {
    GridView {
        lanes: vec![lane("Kick", LaneForm::Gates), lane("Level", LaneForm::Values)],
        across: 4,
        scrolls: false,
        picker: false,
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
        given_size: None,
        takes_modulation: false,
    };
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: "Steps".into(),
        hover: HoverText::default(),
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
    assert_eq!(grid().size(), (LABEL_UNITS + 8, 5));
    let scrolling = GridView {
        scrolls: true,
        picker: false,
        ..grid()
    };
    assert_eq!(scrolling.size(), (LABEL_UNITS + 8, 5 + BAR_UNITS));
    let alone = GridView {
        lanes: vec![lane("Kick", LaneForm::Gates)],
        ..grid()
    };
    assert_eq!(alone.size(), (8, 4), "one lane: no column, and a caption row");
    let module = tile(1, 0.0, grid());
    assert_eq!(module.panel.widgets[1].size(), (LABEL_UNITS + 8, 5));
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
    let inner = Rect::new(Point::new(10.0, 20.0), Size::new(20.0, 20.0));
    let (value, edge, none) = (style.roles.value, style.surfaces.control_edge, Color::TRANSPARENT);
    let (radius, width) = (style.canvas.controls.cell_radius, style.canvas.controls.edge);
    let frame = |fill, border| Shape::new(inner, radius, fill, border, width);
    let half = Rect::new(Point::new(10.0, 30.0), Size::new(20.0, 10.0));
    let bar = |fill, border| Shape::new(half, radius, fill, border, width);
    let half_on = GridCell::new(true, 0.5);
    let strip = style.canvas.controls.cell_strip;
    let base = Rect::new(Point::new(10.0, 40.0 - strip), Size::new(20.0, strip));
    let strip = |fill, border| Shape::new(base, radius, fill, border, width);
    let rise = |height: f32, fill| {
        let rect = Rect::new(Point::new(10.0, 40.0 - height), Size::new(20.0, height));
        Shape::new(rect, radius, fill, value, width)
    };
    let (line, hollow) = (width, 2.0 * style.canvas.controls.cell_strip);
    let cases = [
        (LaneForm::Gates, on(), vec![frame(value, value)]),
        (LaneForm::Gates, at(0.5), vec![frame(none, edge)]),
        (LaneForm::Chords, on(), vec![frame(value, value)]),
        (LaneForm::Chords, at(0.0), vec![frame(none, edge)]),
        (LaneForm::Values, at(0.5), vec![frame(none, edge), bar(value, value)]),
        (LaneForm::Values, at(0.0), vec![frame(none, edge)]),
        (LaneForm::Values, at(0.01), vec![frame(none, edge), rise(line, value)]),
        (LaneForm::Both, half_on, vec![frame(none, edge), bar(value, value)]),
        (LaneForm::Both, at(0.5), vec![frame(none, edge), bar(none, value)]),
        (LaneForm::Both, on(), vec![frame(none, edge), strip(value, value)]),
        (
            LaneForm::Both,
            GridCell::new(true, 0.01),
            vec![frame(none, edge), strip(value, value)],
        ),
        (LaneForm::Both, at(0.0), vec![frame(none, edge)]),
        (LaneForm::Both, at(0.15), vec![frame(none, edge), rise(hollow, none)]),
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
    let inner = Rect::new(Point::new(10.0, 20.0), Size::new(20.0, 20.0));
    let (value, edge, none) = (style.roles.value, style.surfaces.control_edge, Color::TRANSPARENT);
    let (radius, width) = (controls.cell_radius, controls.edge);
    let frame = Shape::new(inner, radius, none, edge, width);
    let filled = |rect| Shape::new(rect, radius, value, value, width);
    let outlined = |rect| Shape::new(rect, radius, none, value, width);
    let side = controls.cell_tick_side + 2.0 * width;
    let band = Rect::new(Point::new(30.0 - width - side, 20.0 + width), Size::new(side, side));
    let tile = style.surfaces.tile;
    let tick = [
        Shape::new(band, 0.0, tile, tile, 0.0),
        Shape::new(band.expand(-width), 0.0, controls.cell_tick, controls.cell_tick, 0.0),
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
    let half = Rect::new(Point::new(10.0, 30.0), Size::new(20.0, 10.0));
    let sliver = Rect::new(Point::new(10.0, 40.0 - width), Size::new(20.0, width));
    let gap = controls.cell_segment_gap;
    let segments = |parts: u8, mark: &dyn Fn(Rect) -> Shape| {
        let wide = (20.0 - gap * f32::from(parts - 1)) / f32::from(parts);
        (0..parts)
            .map(|part| {
                mark(Rect::new(
                    Point::new(10.0 + f32::from(part) * (wide + gap), 20.0),
                    Size::new(wide, 20.0),
                ))
            })
            .collect::<Vec<_>>()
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
        (GridAttribute::Repeat, marked, with_tick(with(segments(4, &outlined)))),
        (GridAttribute::Accent, marked, with_tick(vec![frame, outlined(inner)])),
        // A chance of 0 is a sliver on the baseline, an edge line high:
        // filled on an on gate, outlined on an off one, never the empty cell.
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
            vec![frame, outlined(sliver)],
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
    assert!(same(&chord, &[Shape::new(inner, radius, value, value, width)]));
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
        style.canvas.controls.edge,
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
        let full = Shape::new(inner, controls.cell_radius, fill, value, controls.edge);
        let shapes = cell_shapes(LaneForm::Both, GridAttribute::Value, cell, inner, &tall);
        assert!(same(&shapes[1..], &[full]), "{cell:?}");
    }
}

/// A lane draws only its drawn steps, and no more than fit across: the
/// first lane's 3 cells and the second's 2, each a frame, with a bar under
/// each value above 0 and nothing for the off gates.
#[test]
fn a_lane_draws_its_drawn_steps_only() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(11.0 * GRID, 5.0 * GRID));
    let shapes = grid_picture(&grid(), &data(true), GridPlace::new(rect.position(), 0), &DARK);
    assert_eq!(shapes.len(), 3 + 2 + 2);
    let narrow = GridView { across: 1, ..grid() };
    assert_eq!(
        grid_picture(&narrow, &data(true), GridPlace::new(rect.position(), 0), &DARK).len(),
        1 + 2
    );
    // The first cell sits under the marker row and right of the column of
    // lane names, inset on each side.
    let inset = DARK.canvas.controls.cell_inset;
    let side = f32::from(CELL_UNITS) * GRID;
    let names = f32::from(LABEL_UNITS) * GRID;
    let first = Rect::new(
        Point::new(names + inset, GRID + inset),
        Size::new(side - 2.0 * inset, side - 2.0 * inset),
    );
    let style = &DARK;
    let expected = Shape::new(
        first,
        style.canvas.controls.cell_radius,
        style.roles.value,
        style.roles.value,
        style.canvas.controls.edge,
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
    assert_eq!(frame.data.as_ref().map(|d| d.shapes.len()), Some(2 * 7));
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
    let picture = grid_picture(&grid(), &data(false), GridPlace::new(Point::new(0.0, 0.0), 0), &DARK).len();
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
    let in_row = |lane: f32| Point::new(origin.x + GRID, origin.y + GRID + (lane * 2.0 + 1.0) * GRID);
    assert_eq!(grid().name_at(origin, in_row(0.0)), Some(0));
    assert_eq!(grid().name_at(origin, in_row(1.0)), Some(1));
    let cells = Point::new(origin.x + f32::from(LABEL_UNITS) * GRID + 1.0, in_row(0.0).y);
    assert_eq!(grid().name_at(origin, cells), None, "the cells");
    assert_eq!(
        grid().name_at(origin, Point::new(in_row(0.0).x, origin.y + 1.0)),
        None,
        "the marker row"
    );
    let alone = GridView {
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
    assert_eq!(view.cell_at(place, &data, name), None, "the column of lane names");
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
    let x = |lane: usize, step: usize| view.cell_rect(place, lane, step).center().x;
    assert_eq!(view.step_along(place, &data, 0, x(0, 2)), Some(2));
    assert_eq!(view.step_along(place, &data, 0, -100.0), Some(0), "left of the lane");
    assert_eq!(
        view.step_along(place, &data, 0, 1000.0),
        Some(2),
        "past its last drawn step"
    );
    assert_eq!(view.step_along(place, &data, 1, 1000.0), Some(1));
    let empty = GridData {
        lanes: vec![vec![], vec![]],
        ..GridData::default()
    };
    assert_eq!(view.step_along(place, &empty, 0, x(0, 0)), None);
    let cell = view.cell_rect(place, 1, 0);
    let inset = DARK.canvas.controls.cell_inset;
    assert_eq!(view.value_at(place, 1, cell.y + inset, inset), 1.0);
    assert_eq!(view.value_at(place, 1, cell.y + cell.height - inset, inset), 0.0);
    assert!((view.value_at(place, 1, cell.center().y, inset) - 0.5).abs() < 1e-6);
    assert_eq!(view.value_at(place, 1, cell.y - 50.0, inset), 1.0, "above the lane");
    assert_eq!(view.value_at(place, 1, cell.y + 500.0, inset), 0.0, "below the lane");
}

/// A lane that draws fewer steps than its slot holds has a length mark in
/// the gap after its last drawn cell: an upright line in the edge colour,
/// with the gap, to the right edge of the cells, as its hover area. A lane
/// at its full length, or one that fills the steps drawn across, has none.
#[test]
fn a_short_lane_has_a_length_mark_in_its_gap() {
    let view = grid();
    let origin = Point::new(0.0, 0.0);
    let place = GridPlace::new(origin, 0);
    let short = GridData {
        steps: vec![4, 2],
        ..data(true)
    };
    let side = f32::from(CELL_UNITS) * GRID;
    let gap = view.mark_rect(place, &short, 0).expect("3 of 4 steps drawn");
    assert_eq!(gap.x, view.cell_rect(place, 0, 3).x);
    assert_eq!(gap.width, side);
    assert_eq!(gap.height, side);
    assert_eq!(view.mark_rect(place, &short, 1), None, "every step of the slot");
    let wide = GridData {
        steps: vec![16, 16],
        ..data(true)
    };
    let narrow = GridView { across: 3, ..grid() };
    assert_eq!(narrow.mark_rect(place, &wide, 0), None, "fills the steps across");
    assert_eq!(view.mark_at(place, &short, gap.center()), Some(0));
    assert_eq!(view.mark_at(place, &short, view.cell_rect(place, 0, 2).center()), None);
    // The picture gains the line, in the edge colour, just past the gap's
    // left edge.
    let rect = Rect::new(origin, Size::new(11.0 * GRID, 5.0 * GRID));
    let shapes = grid_picture(&view, &short, GridPlace::new(rect.position(), 0), &DARK);
    assert_eq!(shapes.len(), 3 + 1 + 2 + 2);
    let inset = DARK.canvas.controls.cell_inset;
    let edge = DARK.surfaces.control_edge;
    let line = Rect::new(
        Point::new(gap.x + inset, gap.y + inset),
        Size::new(DARK.canvas.controls.edge, side - 2.0 * inset),
    );
    assert!(same(&shapes[3..4], &[Shape::new(line, 0.0, edge, edge, 0.0)]));
}

/// A scrolled grid draws a lane's length mark where its gap is in view: a
/// lane that draws 20 of 64 steps, on a grid 16 across, has no mark while
/// its last cells fill the view, has it in the column of step 21 once that
/// step is in view, and none once the view starts past it.
#[test]
fn a_scrolled_grid_draws_the_length_mark_in_view() {
    let view = GridView { across: 16, ..grid() };
    let lane = vec![GridCell::new(false, 0.0); 20];
    let data = GridData {
        lanes: vec![lane.clone(), lane],
        steps: vec![64, 64],
        ..GridData::default()
    };
    let origin = Point::new(0.0, 0.0);
    let side = f32::from(CELL_UNITS) * GRID;
    let column = |first: usize| {
        let place = GridPlace::new(origin, first);
        view.mark_rect(place, &data, 0).map(|gap| {
            let start = view.cell_rect(place, 0, first).x;
            ((gap.x - start) / side).round() as usize
        })
    };
    assert_eq!(column(0), None, "steps 1 to 16 are all drawn");
    assert_eq!(column(4), None, "steps 5 to 20 are all drawn");
    assert_eq!(column(8), Some(12));
    assert_eq!(column(16), Some(4));
    assert_eq!(column(20), Some(0));
    assert_eq!(column(21), None, "the gap is out of view");
}

/// The mark's words give the length, the value playing while it differs,
/// the most, and the knob that sets it.
#[test]
fn the_length_words_name_the_knob() {
    assert_eq!(
        length_words(12, None, 16, Some("Length")),
        "Length: 12 steps. The most is 16. Set it with the Length knob."
    );
    assert_eq!(
        length_words(12, Some(10), 16, None),
        "Length: 12 steps, now 10. The most is 16."
    );
    assert_eq!(length_words(1, Some(1), 16, None), "Length: 1 step. The most is 16.");
}

/// A scroll builds the scrolled grid's picture alone: no other grid's, no
/// control, and no tile, and the scene keeps its generation, since the
/// first step in view is view state beside the grid's data, not part of
/// the scene (panel-widgets.md, Step grid, Scrolling).
#[test]
fn a_scroll_builds_only_its_grid_s_picture() {
    let scrolling = GridView {
        scrolls: true,
        picker: false,
        ..grid()
    };
    let scene = Scene::new(vec![tile(1, 0.0, scrolling.clone()), tile(2, 400.0, scrolling)], vec![]);
    let long = GridData {
        lanes: vec![vec![on(); 12], vec![at(0.5); 12]],
        steps: vec![12, 12],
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
    let first = grid_picture(&grid_with_bar(), &long, GridPlace::new(Point::ORIGIN, 0), &DARK);
    let scrolled = grid_picture(&grid_with_bar(), &long, GridPlace::new(Point::ORIGIN, 4), &DARK);
    assert_eq!(first.len(), scrolled.len());
    assert!(!same(&first, &scrolled));
    assert!(frame.data.is_some());
}

/// [`grid`] with a scrollbar.
fn grid_with_bar() -> GridView {
    GridView {
        scrolls: true,
        picker: false,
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
        steps: vec![12, 12],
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
        steps: vec![12, 12],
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
/// evenly to a tip, each no wider than the one behind it, inside the arrow's
/// part of the row.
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
    // Each strip is centred across, and the strips run back to tip.
    for pair in shapes.windows(2) {
        let [_, y, _, height] = pair[0].rect();
        assert!((y + height / 2.0 - centre.y).abs() < 1e-4);
        assert!(pair[1].rect()[0] > pair[0].rect()[0], "Right points right");
    }
    let left = crate::controls::triangle(centre, crate::controls::Pointing::Left, base, &DARK);
    assert!(left[1].rect()[0] < left[0].rect()[0], "Left points left");
}

/// What a step grid draws to be read meets the mark floor, 3:1, on the
/// tile, and the floors list each on the tile so CI keeps it there: the
/// cells' and the track's outline, the thumb, the end arrows, and a focused
/// cell's ring (`loom_style::uses`, NFR-UX-08).
#[test]
fn the_grid_s_marks_meet_the_mark_floor_on_the_tile() {
    use loom_style::measure::contrast_ratio;
    use loom_style::uses::colour_use;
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
        steps: vec![12, 12],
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
            steps: vec![4, 4],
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
        lanes: vec![lane("Chord", LaneForm::Chords)],
        across: 4,
        scrolls: false,
        picker: true,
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
