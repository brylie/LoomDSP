//! The gestures the canvas reports to the application.

use super::*;

/// Which value of a control an event is about. Most controls have one
/// value. An XY pad and a range have two (panel-widgets.md, Two numbers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub enum ControlPart {
    /// The control's only value, the XY pad's `x`, or the range's `low`.
    #[default]
    Main,
    /// The XY pad's `y`, or the range's `high`.
    Second,
    /// Both values at once.
    Both,
    /// The level of a crossing grid's cell, counted row by row
    /// (panel-widgets.md, Crossing grid).
    Level(u16),
    /// The mute of a crossing grid's cell.
    Mute(u16),
}

/// The canvas location captured when the module browser opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BrowserPlacement {
    /// The player chose this world point.
    Pointer(Point),
    /// The toolbar asked for a free spot in this visible world rectangle.
    Toolbar(Rect),
}

impl From<Point> for BrowserPlacement {
    fn from(point: Point) -> Self {
        Self::Pointer(point)
    }
}

/// A gesture on the canvas. The application applies it to its model.
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasEvent {
    /// The pointer pressed on the canvas while matrix keys had focus.
    PointerDown,
    /// The canvas went to icons view (true) or back to tiles (false):
    /// the app says so once (zoom-to-icons.md, rule 19).
    IconsView(bool),
    /// Replace the selection.
    Select(Vec<u32>),
    /// Tab selected one tile in reading order.
    SelectByKey(u32),
    /// Tab went past the last tile in reading order, or Shift+Tab (`back`)
    /// past the first: the canvas lets the key go, and the app moves the
    /// focus on in the window's reading order (ui-layer.md, section 6,
    /// rule 1). The selection stays.
    TabOut {
        /// True for Shift+Tab.
        back: bool,
    },
    /// Move modules by a world offset (always whole grid steps).
    Move {
        /// Modules to move.
        ids: Vec<u32>,
        /// Offset in world units.
        delta: Vector,
    },
    /// Set a growable tile's dimensions in grid units.
    Resize {
        /// Module to resize.
        module: u32,
        /// Width and height in grid units.
        size: (u8, u8),
    },
    /// Connect an output to an input (replacing any cable into that input).
    Connect {
        /// The output.
        from: PortRef,
        /// The input.
        to: PortRef,
    },
    /// Remove the cable into this input.
    Disconnect(PortRef),
    /// The range arc of a knob was dragged: change the depth of one of its
    /// assignments by `delta`, as a share of the knob from -1 to 1
    /// (`docs/design/modulation.md`, Arc drag). The app picks the
    /// assignment, from `pinned` first. Sent between a
    /// [`CanvasEvent::GestureStart`] and [`CanvasEvent::GestureEnd`].
    DragDepth {
        /// Module ID of the knob.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The output whose lines are pinned, if any.
        pinned: Option<PortRef>,
        /// Change of depth since the last event.
        delta: f32,
        /// Which of the control's parameters the depth belongs to.
        part: ControlPart,
    },
    /// An output was dropped on a control that takes modulation: assign the
    /// output to the control's parameter (`docs/design/modulation.md`,
    /// Making an assignment). Not sent in MIDI learn mode.
    Assign {
        /// The output.
        from: PortRef,
        /// Module ID of the control.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// Which of the control's parameters takes the drop.
        part: ControlPart,
    },
    /// An output is being dragged at window coordinates. `None` means the
    /// pointer left the window, so a later release cannot make an assignment.
    AssignDrag {
        from: PortRef,
        start: Point,
        at: Option<Point>,
        zoom: f32,
    },
    /// An output was released away from a canvas target. The app may assign
    /// it to the inspector row under the pointer.
    AssignDrop { from: PortRef, at: Option<Point> },
    /// The output drag ended without an inspector drop.
    AssignCancel,
    /// A control or a display is dragged off its tile with Cmd held (Ctrl
    /// where Cmd is not the shortcut key), to expose it on the panel
    /// (panels.md, Expose by drag). Sent on each move once the drag has
    /// begun. `at` is the pointer in window coordinates, or `None` when it
    /// left the window. The value is never touched.
    ///
    /// The app may cancel a drag the canvas does not know has ended: a
    /// closed pane, another level, or another change to the patch. The
    /// canvas keeps sending this event and then a drop. So after it cancels
    /// a drag itself, the app ignores `ExposeDrag` and `ExposeDrop` until
    /// the next `ExposeDrop` or `ExposeCancel`. Once a drag has begun, the
    /// canvas always ends it with exactly one of those two.
    ExposeDrag {
        /// Module ID of the tile.
        module: u32,
        /// What is dragged, as indices in the module's panel widgets: the
        /// widget, or the one or two controls a face's handle moves.
        widgets: Vec<usize>,
        /// Where the pointer is, in window coordinates.
        at: Option<Point>,
    },
    /// The expose drag was let go. The app exposes the widget where `at`
    /// is on the panel, or says why it did not.
    ExposeDrop {
        /// Module ID of the tile.
        module: u32,
        /// What is dropped, as in [`CanvasEvent::ExposeDrag`].
        widgets: Vec<usize>,
        /// Where the pointer was let go, in window coordinates, or `None`
        /// outside the window.
        at: Option<Point>,
    },
    /// The expose drag ended with no drop: Escape, a lost pointer, a lost
    /// window focus, or a pop-up that took the keys.
    ExposeCancel {
        /// True when the player pressed Escape. Only then does the app say
        /// that the drag was cancelled (panels.md, Expose by drag).
        escape: bool,
    },
    /// What a drag with the shortcut key would take to the panel from
    /// under the pointer: module ID and widget indices, as in
    /// [`CanvasEvent::ExposeDrag`]. It is set once the key has been held
    /// for half a second while the Panel pane is open
    /// ([`CanvasModel::expose_tip`](crate::CanvasModel::expose_tip)), and
    /// `None` again when the key is let go, the pointer leaves the control,
    /// or a gesture starts. Sent only when it changes. The app shows the
    /// grab pointer and the status line from it (panels.md, Expose by drag,
    /// How a player finds it).
    ExposeHint(Option<(u32, Vec<usize>)>),
    /// What the status line says over the step grid cell under the
    /// pointer: what a press there does, by its lane, or `None` off a cell
    /// and during a gesture. Sent only when it changes (panel-widgets.md,
    /// Step grid, Status line).
    GridHint(Option<&'static str>),
    /// Delete modules.
    Delete(Vec<u32>),
    /// Set a control on a module's panel to a value, as a screen reader's
    /// SetValue does. A value goes in as it is, so it is not bent by a trip
    /// through the knob's position, which rounds.
    SetValue {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The new value, in the parameter's own units.
        value: f32,
        /// Which of the control's values this sets.
        part: ControlPart,
    },
    /// Hold the axis of the face whose handle moves this control where it is
    /// until the gesture ends, so the axis does not move under the pointer
    /// (module-faces.md, The voice fan). It comes before the drag's edit.
    HoldAxis {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets of the handle's knob.
        widget: usize,
        /// Which of the control's values the handle moves.
        part: ControlPart,
    },
    /// Set a control on a module's panel. `position` is the knob position
    /// from 0 to 1, 0 or 1 for a toggle, or the option index for a
    /// select. A button reports [`CanvasEvent::ButtonPressed`] instead.
    SetControl {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The new position.
        position: f32,
        /// Which of the control's values this sets.
        part: ControlPart,
    },
    /// A typed value was committed. The app parses the text, because it knows
    /// the parameter. One commit is one undo step (panel-widgets.md, Typing a
    /// value).
    TypedValue {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The text, as typed.
        text: String,
    },
    /// A typed value for one part of a control was committed: a crossing's
    /// level, from its cell's field. The app parses the text with that
    /// part's parameter, as for [`CanvasEvent::TypedValue`].
    TypedPart {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The part the value sets.
        part: ControlPart,
        /// The text, as typed.
        text: String,
    },
    /// A button was pressed, by the pointer or by Space or Enter.
    ///
    /// The app decides the parameter value from the button's mode. The
    /// canvas does not.
    ButtonPressed {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// A click on a meter's clip light: clear the light, and keep the peak
    /// hold (`docs/design/panels.md`, Meter widget).
    ClearClip {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// A double-click on a face away from its handles: the face's own
    /// action, where its archetype gives one, such as Divide's reset of its
    /// counts (module-faces.md, Divide near zero).
    FaceDoubleClicked {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// A double-click on a meter: clear its clip light and its peak hold.
    ResetMeter {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// A right press on a meter with a clip light, on a panel alone: open
    /// its menu (`docs/design/panels.md`, The Panel pane).
    MeterMenu {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// Menu position in window coordinates.
        at: Point,
    },
    /// A button hold ended.
    ///
    /// Pointer up sends this, including after the pointer has left the
    /// button. So does another mouse button, key up, and the window losing
    /// focus. The app ignores it for a toggle and clears a momentary gate.
    ButtonReleased {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// A key of a Keys widget went down, by the pointer or by Space
    /// (panel-widgets.md, Keys). `key` counts from C. The app holds its
    /// parameter until [`CanvasEvent::KeyUp`].
    KeyDown {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The key, from C.
        key: u8,
    },
    /// A key of a Keys widget came up. As for [`CanvasEvent::ButtonReleased`],
    /// pointer up, key up, and the window losing focus send it.
    KeyUp {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The key, from C.
        key: u8,
    },
    /// Shift-click or Enter on a key of a Keys widget: latch it, or release
    /// it if it is latched.
    KeyLatch {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// The key, from C.
        key: u8,
    },
    /// Backspace or Delete on a Keys widget: release every latched key.
    KeysUnlatch {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// Up or Down on a Keys widget: raise or lower its octave by one. One
    /// undo step.
    KeysOctave {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// Up. Down is false.
        up: bool,
    },
    /// An arrow key on a focused button. `high` is up or right.
    ButtonArrow {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// Up or right. Down or left is false.
        high: bool,
    },
    /// Ctrl+Enter (Cmd+Return on a Mac) on a focused curve or step grid,
    /// or a press on its corner mark: the app opens the widget's larger
    /// view (panel-widgets.md, Larger view). Sent once per press, never on
    /// repeat, and never from a larger view itself.
    OpenLarger {
        /// Module ID.
        module: u32,
        /// The widget's index in the module's panel widgets.
        widget: usize,
    },
    /// A click on a step grid's "+" cell, or Enter or Space on it: the app
    /// adds a step after the last one (panel-widgets.md, Step grid, The +
    /// cell). Sent once per press, never on repeat.
    AddStep {
        /// Module ID: the tile the grid is drawn on.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
    },
    /// S on a focused face: the app posts the face's whole line, with every
    /// live value as it is now, as a status message (module-faces.md,
    /// Reading a face's whole state). Sent once per press, never on repeat.
    ReadFace {
        /// Module ID.
        module: u32,
        /// The face's index in the module's panel widgets.
        widget: usize,
    },
    /// Reset a control to its parameter's default (double-click).
    ResetControl {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
        /// Which part to reset. [`ControlPart::Both`] resets both values, as one step.
        part: ControlPart,
    },
    /// Open the module browser (`docs/design/module-browser.md`): `A` was
    /// pressed with the pointer over the canvas, empty canvas was
    /// double-clicked, or the browser key changed.
    OpenBrowser {
        /// How to place the chosen tile, in world units.
        placement: BrowserPlacement,
        /// Where the browser opens, in window coordinates.
        at: Point,
        /// The canvas area, in window coordinates, so the browser can stay
        /// inside it.
        area: Rect,
    },
    /// An output or a cable was right-clicked without moving: open the menu
    /// with Add scope and Add meter (`docs/design/panels.md`, Add scope and
    /// Add meter).
    ProbeMenu {
        /// The output to probe. On a cable, its source.
        output: PortRef,
        /// Where the menu was opened, in world units: the output port, or
        /// the point clicked on the cable.
        world: Point,
        /// Where the menu opens, in window coordinates.
        at: Point,
        /// The canvas area, in window coordinates, so the menu can stay
        /// inside it.
        area: Rect,
    },
    /// A tile's header was double-clicked: open what the tile holds. The
    /// app opens a sub-patch tile and ignores it on a plain module. No
    /// move starts, so the second press leaves no drag open.
    OpenTile(u32),
    /// The view changed: at the end of a pan drag, after each wheel or key
    /// zoom step, and after the canvas framed the scene. Never sent per
    /// pointer move, so the app can keep one camera per level without a
    /// message for every frame of a drag.
    Camera(Camera),
    /// A tile was right-clicked without moving, or its menu was asked for
    /// with the menu key, Shift+F10, or Alt+Enter.
    TileMenu {
        /// The module whose menu opens.
        module: u32,
        /// The widget of its panel the menu is for: the control or display
        /// under the pointer, or the focused control when a key asked.
        /// `None` for the tile itself.
        widget: Option<usize>,
        /// Menu position in window coordinates.
        at: Point,
        /// Canvas area for positioning the menu.
        area: Rect,
        /// The step grid cell under the pointer, as (lane, step), when the
        /// widget is a step grid: the menu then has the cell's own items
        /// first. `None` elsewhere, and on a chord cell, which has none
        /// (panel-widgets.md, Step grid, Context menu).
        cell: Option<(usize, usize)>,
        /// The curve point under the pointer, or selected when a key asked,
        /// counted from 0, when the widget is a curve: the menu then has the
        /// point's own items first. `None` elsewhere (panel-widgets.md,
        /// Curve, Context menu).
        point: Option<usize>,
        /// True when a key asked for it: the menu then opens on its first
        /// item, as a menu opened from the keyboard does.
        by_key: bool,
    },
    /// Ctrl+V or Cmd+V: paste the clipboard (`docs/design/clipboard.md`).
    /// `world` is the pointer when it is over the canvas, and the centre of
    /// the view when it is not, in world units, not yet snapped.
    Paste {
        /// Where the top-left corner of the pasted modules goes.
        world: Point,
    },
    /// The modules whose lights or meters are on screen, at a zoom where
    /// they are drawn, changed. Only these need their values read.
    VisibleDisplays(Vec<u32>),
    /// The modules whose controls are on screen, at a zoom where they are
    /// drawn, changed. Only these need their live dots moved.
    VisibleControls(Vec<u32>),
    /// Scopes on screen now draw their full traces (true, close up) or a
    /// flat line for their level (false, further out). The app then reads
    /// only what is drawn (`docs/design/panels.md`, Drawing the scope trace).
    TraceDetail(bool),
    /// In MIDI learn mode, a control was clicked: arm it, or disarm it if it
    /// is armed. Its value does not change (`docs/design/midi-learn.md`).
    Learn {
        /// Module ID.
        module: u32,
        /// Index in the module's panel widgets.
        widget: usize,
    },
    /// The pointer did this on a panel that is edited (panels.md, Edit).
    Edit(super::EditEvent),
    /// Space was pressed without a control that uses it (including a focused
    /// knob). The app toggles transport Run. Enter does not send this.
    ToggleRun,
    /// A drag began: turning a knob, moving tiles, or pulling a cable. Every
    /// edit until [`CanvasEvent::GestureEnd`] is one undo step
    /// (`docs/design/undo.md`, Gestures). Arrow edits group differently: see
    /// [`CanvasEvent::ArrowStep`].
    GestureStart,
    /// Keyboard focus moved to this control (module ID and widget index),
    /// or left every control. Sent once per change, whatever caused it: a
    /// key, a click, a request, or the control going away. It is not an
    /// edit.
    FocusChanged(Option<(u32, usize)>),
    /// The handle picked inside the focused face changed, or none is
    /// picked; sent after `FocusChanged` when both change. The tree
    /// reports the handle's slider as the focused part (module-faces.md,
    /// Its accessibility nodes).
    HandleFocused(Option<usize>),
    /// The cell the keyboard is on inside the focused step grid changed,
    /// or a grab on it began or ended, or the keyboard left the grid's
    /// inside; sent after `FocusChanged` when both change. The tree reports
    /// the cell as the focused part, with the grab in its description
    /// (panel-widgets.md, Step grid, Screen reader).
    CellFocused(Option<FocusedCell>),
    /// The keyboard moved onto the focused step grid's "+" cell (true), or
    /// left it; sent after `FocusChanged` when both change. The tree reports
    /// the "+" as the focused part.
    AddStepFocused(bool),
    /// The key the keyboard is on inside the focused Keys widget changed,
    /// from C, or the keyboard left the keys; sent after `FocusChanged`
    /// when both change. The tree reports the key's button as the focused
    /// part, as the APG toolbar's roving focus does (panel-widgets.md,
    /// Keys, Screen reader).
    KeyFocused(Option<u8>),
    /// The point or segment selected inside the focused curve changed, or
    /// a grab on it began or ended, or the selection ended; sent after
    /// `FocusChanged` when both change. The tree reports the part's slider
    /// as the focused part (panel-widgets.md, Curve, Screen reader).
    CurveFocused(Option<FocusedCurve>),
    /// The frame budget stepped the first moving face down, or the last
    /// one back up: true while any face is simplified, so the app's status
    /// line says so (module-faces.md, rule 5).
    FacesSimplified(bool),
    /// The typed value field opened, closed, or changed without changing controls.
    TypedFieldChanged,
    /// The gesture ended. It is always sent after a start, also when the
    /// pointer is released outside the window or the window loses focus.
    GestureEnd,
    /// An arrow key is about to edit, at `at`. The app owns the undo group
    /// of arrow edits (`docs/design/undo.md`): this opens one, or joins the
    /// open one while it is held or within 500 ms of its release. Sent on
    /// every press, repeats too.
    ArrowStep {
        /// When the key was pressed.
        at: Instant,
    },
    /// An arrow key was pressed while the view showed a group open and
    /// waiting. The app decides what it means: it keeps an arrow group open
    /// if it came in time, even when the press edits nothing, and it ends a
    /// group that arrow keys did not open.
    ArrowPressed {
        /// When the key was pressed.
        at: Instant,
    },
    /// An arrow key came up. The group stays open for 500 ms from `at`.
    ArrowReleased {
        /// When the key came up.
        at: Instant,
    },
    /// The group ends now: another key or a pointer press came, the keys left
    /// the canvas, or the window lost focus.
    EditGroupEnd,
    /// A redraw at `at` passed the group's deadline, as the app gave it. The
    /// app ends the group only if that deadline is still the group's, so a
    /// redraw built from an older view cannot end a newer group.
    EditGroupDue {
        /// The redraw's time.
        at: Instant,
    },
    /// A press on a step grid's cell: the grid's gesture starts, in place of
    /// [`CanvasEvent::GestureStart`]. The app decides with it whether the
    /// press joins the step a click on the same cell left open
    /// (`docs/design/undo.md`, Gestures).
    GridPress {
        /// Module ID: the tile the grid is drawn on.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
        /// The pressed cell's lane, from the top.
        lane: usize,
        /// The pressed cell's step, from the first.
        step: usize,
        /// True when this is the second press of a double-click: the same
        /// cell, close to the first press, within the double-click time of
        /// its release. The canvas alone keeps that time and that slop.
        again: bool,
    },
    /// An edit of a step grid's cells (panel-widgets.md, Step grid).
    GridEdit {
        /// Module ID: the tile the grid is drawn on.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
        /// What changes.
        edit: GridEdit,
        /// True for a move of a drag after its press: the app sends those
        /// at most once a frame. A press, a release, a key, and a reset
        /// are sent at once.
        moving: bool,
        /// What the grid showed as the edit was made: the value, or the
        /// attribute the edit writes (panel-widgets.md, Step grid, Step
        /// attributes). The edit carries it, so a gesture never splits
        /// between two attributes.
        shows: crate::GridAttribute,
    },
    /// The press on a step grid let go: the grid's gesture ends, in place of
    /// [`CanvasEvent::GestureEnd`]. Also sent when the drag is cut off, as
    /// a drag that moved.
    GridRelease {
        /// Module ID: the tile the grid is drawn on.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
        /// True when the pointer went past the click slop: a drag. A
        /// click's step is held open for `hold_for`, so a second press on
        /// the same cell joins it.
        moved: bool,
        /// How long a click's step stays open for a double-click.
        hold_for: Duration,
    },
    /// Escape during a drag on a step grid: the cells go back to what they
    /// were at the press, and the gesture ends with no step.
    GridCancel {
        /// Module ID: the tile the grid is drawn on.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
    },
    /// A press on a curve's point or segment, or a click on its empty space:
    /// the curve's gesture starts, in place of
    /// [`CanvasEvent::GestureStart`], so its edits are one undo step that a
    /// busy engine can hold open, as a step grid's are.
    CurvePress {
        /// Module ID: the tile the curve is drawn on.
        module: u32,
        /// The curve's index in the module's panel widgets.
        widget: usize,
    },
    /// An edit of a curve (panel-widgets.md, Curve).
    CurveEdit {
        /// Module ID: the tile the curve is drawn on.
        module: u32,
        /// The curve's index in the module's panel widgets.
        widget: usize,
        /// What changes.
        edit: CurveEdit,
        /// True for a move of a drag after its press: the app sends those
        /// at most once a frame.
        moving: bool,
    },
    /// The press on a curve let go, or the click on its empty space ended:
    /// the curve's gesture ends.
    CurveRelease {
        /// Module ID: the tile the curve is drawn on.
        module: u32,
        /// The curve's index in the module's panel widgets.
        widget: usize,
    },
    /// Escape during a drag on a curve: the curve goes back to what it was
    /// at the press, and the gesture ends with no step.
    CurveCancel {
        /// Module ID: the tile the curve is drawn on.
        module: u32,
        /// The curve's index in the module's panel widgets.
        widget: usize,
    },
    /// A step grid scrolled: its first column now shows step `first`, from
    /// the first. It is view state, kept by the app, not saved and not
    /// undone (panel-widgets.md, Step grid, Scrolling).
    GridScrolled {
        /// Module ID: the tile the grid is drawn on.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
        /// The step its first column shows.
        first: usize,
    },
    /// A step grid's current cell moved: the cell the keys were on last, or
    /// a press was on, which Enter goes back inside to. Sent once per move,
    /// whatever made it: a key, a press, a screen reader's Focus, or a
    /// scroll that took the keys' cell along. It is view state, not an edit
    /// (panel-widgets.md, Step grid, The current cell).
    GridCurrent {
        /// Module ID: the tile the grid is drawn on.
        module: u32,
        /// The grid's index in the module's panel widgets.
        widget: usize,
        /// The cell's lane.
        lane: usize,
        /// The cell's step, from the first.
        step: usize,
    },
    /// A scroll the pointer made took a grabbed cell out of view: the
    /// keyboard moved to the nearest cell in view and the grab let go. The
    /// app says "Let go." (panel-widgets.md, Step grid, Scrolling).
    GridLetGo,
    /// A choice was picked on an app list: in its list, by an arrow on it
    /// closed, or by a double-click's reset. The app decides what it
    /// changes, view state or the module's data (panel-widgets.md, App
    /// list).
    AppListPicked {
        /// Module ID: the tile the list is drawn on.
        module: u32,
        /// The list's index in the module's panel widgets.
        widget: usize,
        /// The picked choice, counted from 0.
        choice: usize,
        /// The list's [`crate::AppList::generation`] when the pick was
        /// made: when its list opened, for a pick in it. The app drops a
        /// pick whose list has changed since.
        generation: u64,
    },
}

/// One edit of a curve's points (panel-widgets.md, Curve, Pointer). Points
/// and segments count from 0, left to right; segment `i` runs from point
/// `i` to point `i + 1`. Places are on the curve's axes, from 0 to 1. The
/// app keeps each edit inside the curve's limits: a point never passes its
/// neighbours, an end point moves only up and down, and wrap and odd
/// symmetry hold.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveEdit {
    /// Point `point` goes to `to`, `[x, y]`, as near as its limits allow.
    Move {
        /// The point.
        point: usize,
        /// Where it goes.
        to: [f32; 2],
    },
    /// Segment `segment` takes the bend `bend`, from -1 to 1.
    Bend {
        /// The segment.
        segment: usize,
        /// Its bend.
        bend: f32,
    },
    /// A new point on the curve at `x`, on the line as it is drawn there.
    Add {
        /// Where across.
        x: f32,
    },
    /// Point `point` goes. End points and a point that holds a marker stay.
    Remove {
        /// The point.
        point: usize,
    },
    /// Point `point` turns smooth, or into a corner (panel-widgets.md, Curve,
    /// Smooth points). A point that is always a corner stays one.
    Smooth {
        /// The point.
        point: usize,
        /// True for a smooth point, false for a corner.
        smooth: bool,
    },
    /// Both ends are pinned where the slot pins them, or unpinned where they
    /// are (panel-widgets.md, Curve, Pinned ends).
    Pin {
        /// True to pin them.
        pinned: bool,
    },
    /// The slot's marker `marker`, counted in the order the slot declares
    /// its markers, moves to point `point` (panel-widgets.md, Curve,
    /// Pointer).
    Mark {
        /// The marker.
        marker: usize,
        /// The point it goes to.
        point: usize,
    },
}

/// One edit of a step grid's cells. Steps and lanes count from 0, as the
/// grid draws them.
#[derive(Debug, Clone, PartialEq)]
pub enum GridEdit {
    /// The gate of each step in `steps` goes `on`: a click's flip, or the
    /// run of cells a paint passed.
    Set {
        /// The lane.
        lane: usize,
        /// The steps, a run along the lane.
        steps: std::ops::RangeInclusive<usize>,
        /// What each gate becomes.
        on: bool,
    },
    /// One step's value, from 0 to 1.
    Value {
        /// The lane.
        lane: usize,
        /// The step.
        step: usize,
        /// The value.
        value: f32,
    },
    /// A drawn run: the steps from `from`'s to `to`'s, either way along
    /// the lane, take values in a straight line between the two, so a fast
    /// move leaves no gap.
    Draw {
        /// The lane.
        lane: usize,
        /// Where the run starts: its step and value.
        from: (usize, f32),
        /// Where the run ends: its step and value.
        to: (usize, f32),
    },
    /// The step goes back to the slot's default step: its gate and value
    /// only.
    Reset {
        /// The lane.
        lane: usize,
        /// The step.
        step: usize,
    },
    /// Every step of the lane's slot goes back to the slot's default, those
    /// past its length too (panel-widgets.md, Step grid, The bars layout).
    ResetAll {
        /// The lane.
        lane: usize,
    },
}

impl GridEdit {
    /// The lane it edits.
    pub fn lane(&self) -> usize {
        match self {
            Self::Set { lane, .. }
            | Self::Value { lane, .. }
            | Self::Draw { lane, .. }
            | Self::Reset { lane, .. }
            | Self::ResetAll { lane } => *lane,
        }
    }

    /// The same edit of lane `to`: where the app keeps a drawn lane in
    /// another lane of its slot.
    #[must_use]
    pub fn in_lane(&self, to: usize) -> Self {
        let mut edit = self.clone();
        match &mut edit {
            Self::Set { lane, .. }
            | Self::Value { lane, .. }
            | Self::Draw { lane, .. }
            | Self::Reset { lane, .. }
            | Self::ResetAll { lane } => {
                *lane = to;
            }
        }
        edit
    }
}

/// The part selected inside a curve, as the app hears of it: a point or a
/// segment, and true while a grab lets the arrows change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FocusedCurve {
    /// The point or the segment.
    pub part: super::CurvePart,
    /// True while the part is grabbed.
    pub grab: bool,
}

impl From<super::focus::CurveFocus> for FocusedCurve {
    fn from(focus: super::focus::CurveFocus) -> Self {
        Self {
            part: focus.part,
            grab: focus.grab,
        }
    }
}

/// The cell the keyboard is on inside a step grid, as the app hears of it:
/// the lane and the step, counted from 0, and true while a grab lets the
/// arrows change its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FocusedCell {
    /// The lane, top first.
    pub lane: usize,
    /// The step, from the lane's first.
    pub step: usize,
    /// True while the cell's value is grabbed.
    pub grab: bool,
    /// What the grid shows, which says what keys change a grabbed cell.
    pub shows: crate::GridAttribute,
    /// True on a crossing grid, whose grabbed cell is a level's knob.
    pub crossing: bool,
}
