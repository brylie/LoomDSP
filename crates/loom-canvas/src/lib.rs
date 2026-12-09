//! The LoomDSP patch canvas (ADR-0010).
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
//!   `loom-ui-core` event at a time, with the [`Moment`] it arrived in.
//!   [`CanvasModel`] is what the app shows this frame. The answer is a
//!   [`Reaction`]: the [`CanvasEvent`]s to report, whether the input was
//!   used, and whether to redraw. The canvas also says when it next needs
//!   to wake (`CanvasInput::next_deadline`).
//! - **Drawing.** [`CanvasInput::frame`] builds a [`CanvasFrame`], and a
//!   [`CanvasRenderer`] draws it into a `wgpu` render pass that the host
//!   gives it, at a [`Target`](loom_ui::paint::Target). The host owns the
//!   window, the pass, and its viewport. [`CanvasInput::paint`] hands the
//!   text, and the boxes of the floating parts, to a
//!   [`Painter`](loom_ui::paint::Painter), and sizes text with a
//!   [`TextMeasure`](loom_ui::paint::TextMeasure).
//!
//! Positions, sizes, colours, and input events are `loom-ui-core` values.
//! The app hosts the canvas as a `loom-ui` custom element (`loom-app`'s
//! `canvas.rs`, ui-layer.md, section 9).
//!
//! The application owns the data. It builds a [`Scene`], passes it in a
//! [`CanvasModel`], and applies the [`CanvasEvent`]s the canvas reports.

mod budget;
mod camera;
mod controls;
mod current_cells;
mod curve_view;
mod data_view;
mod draft;
mod face;
mod gpu;
mod grid_attribute;
mod hover;
mod input;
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
    Beyond, GridPlaying, ModulationMark, PanelValues, PartValue, Reading, WidgetValue, fader_bar_point, focus_ring,
    knob_range_ring, modulation_dot_centre, preview_distance, segment_centre, xy_area, xy_edge_point,
};
pub use controls::{
    arrow_share, arrow_step, option_bounds, part_bounds, range_bar_point, range_handle_target, range_piece_step,
    segment_target,
};
pub use current_cells::CurrentCells;
pub use curve_view::{CurveData, CurveLayout, CurveView};
pub use data_view::{
    BAR_ARROW, BAR_UNITS, BarPart, BarParts, CELL_UNITS, CHORD_LISTS_HINT, ChordMark, DataViews, GridCell, GridData,
    GridLaneView, GridPlace, GridView, LABEL_UNITS, LaneForm, LengthMark, chord_prompt, chord_text_room, length_words,
};
pub use draft::{DraftSubmit, TypedDraft};
pub use face::number_line::{End, LineLive, LineMark, LinePicture, MarkKind, RulerView, Tick};
pub use face::phase_ring::{RingLive, RingPicture};
pub use face::taps::{Decade, EchoPicture, EchoStem};
pub use face::{
    AXIS_HIGH_HZ, AXIS_LOW_HZ, Archetype, AxisView, FaceCurve, FaceLayout, FacePicture, FaceValue, FaceView,
    HandlePlace, HandleView, LEGEND_COLUMNS, LegendSlot, axis_hz, axis_position, log_position, number_line,
    octave_lines, phase_ring, rows_for, taps,
};
pub use gpu::{Cable, CanvasFrame, CanvasRenderer, jack_parts, scene_shapes};
pub use grid_attribute::{GridAttribute, MOST_REPEAT, REPEAT_STOP, repeat_of, repeat_value};
pub use hover::{HOVER_DELAY, HoverTarget};
pub use input::{
    ARROW_WAIT, BOTH_SCROLL_HINT, CHORD_SCROLL_HINT, GATE_SCROLL_HINT, REDUCED_SCROLL_STEP, SCROLL_HINT, SCROLL_STEP,
    SCROLLS_TAIL, THUMB_HOVER, VALUE_SCROLL_HINT,
};
pub use input::{
    BOTH_HINT, BOTH_KEYS_HINT, BrowserPlacement, CHORD_HINT, CanvasEvent, CanvasFocusPolicy, CanvasInput, CanvasList,
    CanvasModel, CanvasPointer, CanvasTyped, CanvasView, ControlPart, DEFAULT_ZOOM, Detail, DrawKey, EditEvent,
    EditGrab, EditGroupView, EditItem, EditKind, FocusedCell, FrameCache, GATE_HINT, GATE_KEYS_HINT, GRAB_HINT,
    GridEdit, HINT_DELAY, LearnView, ListRequest, MapGraph, MapLine, MapLineKind, MapView, Moment, Opening, PanelEdit,
    PointerDrag, READABLE_ZOOM, REPEAT_GRAB_HINT, REPEAT_NOT_A_NUMBER, Steps, Still, StillDrag, TypedEdit,
    TypedRequest, VALUE_HINT, VALUE_KEYS_HINT, ZOOM_STEP, cell_field_text, cell_field_value, cell_value,
    cell_value_text, detail, grab_hint, grid_value_step, outline_dashes, panel_grip, panel_room,
};
pub use reaction::Reaction;
pub use record::{FrameRecord, RecordList};
pub use scene::{
    AppList, CableView, CableWidth, FrameView, GRID, HEADER, Hit, HoverText, LABEL_COLUMNS, LabelView, MIN_COLUMNS,
    ModulationView, ModuleView, PORT_HIT_RADIUS, PanelView, PartText, PortRef, PortShape, PortView, ROW, Scene, TARGET,
    TILE_WIDTH, TransportSignal, WidgetView, WidgetViewKind, at_least_target, fit_label, grip_target, snap, text_width,
    tile_size,
};
pub use slot::CanvasDrawing;
pub mod shortcuts;
pub use tile_text::{TextItem, TextKind, for_each as for_each_tile_text};
pub use trace::{MAX_POINTS as MAX_TRACE_POINTS, ScopeTraces, Trace, trace_draw_area};
