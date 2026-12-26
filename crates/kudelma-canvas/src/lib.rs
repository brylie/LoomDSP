//! The Kudelma patch canvas (ADR-0010).
//!
//! It draws modules, ports, and cables with its own wgpu pipelines.
//! Shapes are instanced quads and cables are triangle strips, so GPU cost
//! follows the number of things drawn, not the number of pixels. Zoomed
//! out, where text is too small to read, faint bars from the instanced
//! buffer stand in for it.
//!
//! The crate has two parts, with no UI toolkit in either:
//!
//! - **Input.** [`CanvasInput`] keeps the lasting state and handles one
//!   `kudelma-ui-core` event at a time, with the [`Moment`] it arrived in.
//!   [`CanvasModel`] is what the app shows this frame. The answer is a
//!   [`Reaction`]: the [`CanvasEvent`]s to report, whether the input was
//!   used, and whether to redraw. The canvas also says when it next needs
//!   to wake (`CanvasInput::next_deadline`).
//! - **Drawing.** [`CanvasInput::frame`] builds a [`CanvasFrame`], and a
//!   [`CanvasRenderer`] draws it into a `wgpu` render pass that the host
//!   gives it, at a [`Target`](kudelma_ui::paint::Target). The host owns the
//!   window, the pass, and its viewport. [`CanvasInput::paint`] hands the
//!   text, and the boxes of the floating parts, to a
//!   [`Painter`](kudelma_ui::paint::Painter), and sizes text with a
//!   [`TextMeasure`](kudelma_ui::paint::TextMeasure).
//!
//! Positions, sizes, colours, and input events are `kudelma-ui-core` values.
//! The app hosts the canvas as a `kudelma-ui` custom element (`kudelma-app`'s
//! `canvas.rs`, ui-layer.md, section 9).
//!
//! The application owns the data. It builds a [`Scene`], passes it in a
//! [`CanvasModel`], and applies the [`CanvasEvent`]s the canvas reports.

mod bands;
mod budget;
mod camera;
mod cases;
pub use cases::{CASES, case_flipped, case_gives, case_live, case_name, case_square, rule_at};
mod controls;
mod crossings;
mod current_cells;
mod curve_view;
mod data_view;
mod draft;
mod face;
mod free_place;
mod gpu;
mod grid_attribute;
mod hover;
mod input;
mod keys;
pub use keys::{KEYS, key_rect};
mod reaction;
mod record;
mod scene;
mod slot;
pub mod stats;
mod tile_text;
mod trace;

pub use budget::{Candidate, FrameBudget, Pace, SIMPLIFIED, SIMPLIFIED_WHY, SLICE, TICK};
pub use camera::{Camera, MAX_ZOOM, MIN_ZOOM};
pub use controls::{
    ArmedInFocus, Beyond, GridPlaying, KeysValue, ModulationMark, PanelValues, PartValue, Reading, SlotMeter,
    WidgetValue, armed_in_focus, fader_bar_point, focus_ring, knob_range_ring, modulation_dot_centre, preview_distance,
    xy_area, xy_edge_point,
};
pub use controls::{
    arrow_share, arrow_step, listed_options, part_bounds, range_bar_point, range_handle_target, range_piece_step,
};
pub use crossings::{
    CrossingCell, CrossingsValue, CrossingsView, Turn as CrossingTurn, cell_at as crossing_at,
    cell_rect as crossing_rect, feeds_now as crossing_feeds_now,
};
pub use current_cells::CurrentCells;
pub use curve_view::{
    AXIS_UNITS, BEND_REACH, CurveData, CurveFlag, CurveLayout, CurveView, FlagPlace, FlagShape, PointKind,
    QUARTER_WORDS, QUARTERS, flag_places,
};
pub use data_view::{
    BAR_ARROW, BAR_NOT_A_NUMBER, BAR_STEP, BAR_UNITS, BARS_DB, BLOCK_STEPS, BarPart, BarParts, CELL_UNITS,
    CHORD_LISTS_HINT, ChordMark, DataViews, GridCell, GridData, GridLaneView, GridLayout, GridNotes, GridPlace,
    GridUnit, GridView, LABEL_UNITS, LaneForm, NOTES_ACROSS, NoteSet, ROOT_WORD, bar_decibels, bar_field_text,
    bar_field_value, bar_gain, bar_height, bar_height_at, bar_says, bar_words, chord_prompt, chord_text_room,
    step_number,
};
pub use draft::{DraftSubmit, TypedDraft};
pub use face::bar::{self, BarLive, BarPicture};
pub use face::bells::{BellTone, BellsPicture, handle_place as bells_handle_place, rate_at as bells_rate_at};
pub use face::body::{BodyLive, BodyPicture, BodyShape, handle_place as body_handle_place};
pub use face::chain::{ChainArc, ChainDot, ChainPicture};
pub use face::chord_keys::{
    ChordKeysPicture, RootMark as ChordRootMark, c_names as chord_keys_c_names, key_count as chord_keys_count,
};
pub use face::contour::{CONTOUR_DOTS, ContourLive, ContourPicture};
pub use face::fan::{FanPicture, LEVEL as FAN_LEVEL};
pub use face::fork::{FORK_AT, ForkPicture};
pub use face::image::FaceImage;
pub use face::lamps::{KEY_NAMES, LampPicture, LampsLive, MAX_LAMPS, cell_width as lamp_cell_width, is_sharp};
pub use face::notes::{LEVELS, NoteMark, NotesPicture, StepMarks};
pub use face::number_line::{End, Levels, LineLive, LineMark, LinePicture, MarkKind, RulerView, Tick, ZoneEnds};
pub use face::parts::{MAX_PART_CELLS, PART_ROWS, PartsLive, PartsPicture, cells_in as part_cells};
pub use face::phase_ring::{RingLive, RingPicture, RingRoom};
pub use face::rows::RowsPicture;
pub use face::slice::{SliceLive, SliceStage, place as slice_place};
pub use face::slopes::SlopesPicture;
pub use face::split::SplitPicture;
pub use face::splits::SplitsPicture;
pub use face::state_space::{PathForm, ShapeLook, ShapeRun, StatePicture};
pub use face::stems::{StemTone, StemsLive, StemsPicture, ring_height};
pub use face::sweep::SweepPicture;
pub use face::taps::{
    BEFORE_AXIS, Decade, EchoKind, EchoNames, EchoPicture, EchoStem, EchoSweep, EchoTail, MAX_COPIES, TapsLive,
};
pub use face::transfer::{TransferLive, TransferPicture};
pub use face::voices::{MAX_VOICE_CELLS, VoiceMark, VoiceState, VoicesLive, VoicesPicture};
pub use face::wave::{WaveMark, WavePicture, stack, stack::StackPicture};
pub use face::{
    AXIS_HIGH_HZ, AXIS_LOW_HZ, Archetype, AxisView, FaceCurve, FaceLayout, FacePicture, FaceValue, FaceView,
    HandlePlace, HandleStop, HandleView, LEGEND_COLUMNS, LegendSlot, Lift, axis_hz, axis_position, log_position,
    number_line, octave_lines, phase_ring, rows_for, stand_apart, taps,
};
pub use free_place::{free_growth, free_move, free_size, group_bounds, is_free, nearest_free, next_free};
pub use gpu::{Cable, CanvasFrame, CanvasRenderer, jack_parts, scene_shapes};
pub use grid_attribute::{GridAttribute, MOST_REPEAT, REPEAT_STOP, repeat_of, repeat_value};
pub use hover::{ADD_STEP, HOVER_DELAY, HoverTarget, in_patch_file};
pub use input::case_input::CASE_HINT;
pub use input::{
    ARROW_WAIT, BARS_GRAB_HINT, BARS_HINT, BOTH_SCROLL_HINT, CHORD_SCROLL_HINT, GATE_SCROLL_HINT, REDUCED_SCROLL_STEP,
    SCROLL_STEP, SCROLLS_TAIL, VALUE_SCROLL_HINT, bar_step,
};
pub use input::{
    BACK_IN, ICONS_MOVE, IconLine, IconMap, IconStep, IconTile, Side, icons_edge, line_points, tiles_edge,
};
pub use input::{
    BOTH_HINT, BOTH_KEYS_HINT, BrowserPlacement, CHORD_HINT, CURVE_BEND_STEP, CURVE_POINT_STEP, CanvasEvent,
    CanvasFocusPolicy, CanvasInput, CanvasList, CanvasModel, CanvasPointer, CanvasTyped, CanvasView, ControlPart,
    CurveEdit, CurvePart, DEFAULT_ZOOM, Detail, DrawKey, EditEvent, EditGrab, EditGroupView, EditItem, EditKind,
    FocusedCell, FocusedCurve, FrameCache, GATE_HINT, GATE_KEYS_HINT, GRAB_HINT, GridEdit, GrownTile, HINT_DELAY,
    KEYS_LEARN_HINT, LearnView, ListRequest, MapGraph, MapLine, MapLineKind, MapView, Moment, Opening, POINT_GRAB_HINT,
    POINT_KEYS_HINT, POINT_PINNED_HINT, PanelEdit, PointerDrag, READABLE_ZOOM, REPEAT_GRAB_HINT, REPEAT_NOT_A_NUMBER,
    SEGMENT_FLAT_HINT, SEGMENT_GRAB_HINT, SEGMENT_KEYS_HINT, SEGMENT_SMOOTH_HINT, Steps, Still, StillDrag, TypedEdit,
    TypedRequest, VALUE_HINT, VALUE_KEYS_HINT, ZOOM_STEP, cell_field_text, cell_field_value, cell_value,
    cell_value_text, detail, grab_hint, grid_value_step, outline_dashes, panel_grip, panel_room,
};
pub use input::{CROSSING_GRAB_HINT, CROSSING_HINT, CROSSING_KEYS_HINT, CROSSING_LEARN_HINT};
pub use reaction::Reaction;
pub use record::{FrameRecord, RecordList};
pub use scene::{
    AppList, BESIDE_COLUMNS, BandsView, CableView, CableWidth, FrameView, GRID, HEADER, Hit, HoverText, LABEL_COLUMNS,
    LabelView, MIN_COLUMNS, ModulationView, ModuleView, NameSide, PORT_HIT_RADIUS, PanelView, PartText, PortRef,
    PortShape, PortSymbol, PortView, ROW, Scene, SymbolLines, TARGET, TILE_WIDTH, TransportSignal, WidgetView,
    WidgetViewKind, at_least_target, beside_columns, fit_label, grip_target, snap, text_width, tile_size, tile_size_of,
};
pub use slot::CanvasDrawing;
pub mod shortcuts;
pub use tile_text::{TextItem, TextKind, for_each as for_each_tile_text, short_value};
pub use trace::{LineNow, MAX_POINTS as MAX_TRACE_POINTS, PathLook, ScopeTraces, Trace, TracePath, trace_draw_area};
