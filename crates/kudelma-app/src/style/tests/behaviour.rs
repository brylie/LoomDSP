//! The behaviour list (visual-system.md, The literal rule): the number
//! constants in `kudelma-app`, `kudelma-canvas`, and `kudelma-ui` that are not
//! style, each by its file and its name, with the reason a restyle cannot
//! change it. Gestures, hit slop, the camera, measuring and signal
//! thresholds, patch geometry in grid units, rendering details, and number
//! tolerances are behaviour.
//!
//! A new behaviour constant joins in the change that adds it, with its
//! reason, in its issue's block. An entry whose file no longer holds a
//! constant of that name fails the literal test, so no name can linger
//! after it moved or went.

/// One behaviour constant: its file from the repository's root, its name,
/// and why it is not style.
pub(super) struct Behaviour {
    /// The file that holds it.
    pub(super) file: &'static str,
    /// The constant's name.
    pub(super) name: &'static str,
    /// Why a restyle cannot change it.
    pub(super) reason: &'static str,
}

/// An entry of the list.
const fn behaviour(file: &'static str, name: &'static str, reason: &'static str) -> Behaviour {
    Behaviour { file, name, reason }
}

/// Every behaviour constant, in blocks by the issue that listed it.
pub(super) const BEHAVIOUR: &[Behaviour] = &[
    // #942: the list as the literal rule found the code.
    behaviour(
        "crates/kudelma-app/src/bench.rs",
        "MAX_SECONDS",
        "the longest benchmark run, a guard against a typo",
    ),
    behaviour(
        "crates/kudelma-app/src/clip.rs",
        "CLIP",
        "the level that would clip at the output: measuring",
    ),
    behaviour(
        "crates/kudelma-app/src/clip.rs",
        "STEP_RATIO",
        "how far a peak rises before the UI hears of it: measuring",
    ),
    behaviour(
        "crates/kudelma-app/src/clipboard.rs",
        "DUPLICATE_OFFSET",
        "where a duplicate lands, in grid units: patch geometry",
    ),
    behaviour(
        "crates/kudelma-canvas/src/free_place.rs",
        "HAIR",
        "how far past a grid line a sum of floats may be and still be on it: patch geometry",
    ),
    behaviour(
        "crates/kudelma-app/src/module_sheet.rs",
        "SAMPLE_RATE",
        "the rate a module sheet's test run plays at: a signal",
    ),
    behaviour(
        "crates/kudelma-app/src/module_sheet.rs",
        "HEADER_SHARE",
        "how far below the Reduced step a module sheet looks: the camera",
    ),
    behaviour(
        "crates/kudelma-app/src/module_sheet/cases.rs",
        "E5",
        "the note a filter's sheet holds, to show Key track: a signal",
    ),
    behaviour(
        "crates/kudelma-app/src/module_view.rs",
        "CLOSEST",
        "the closest zoom the module view opens at: the camera",
    ),
    behaviour(
        "crates/kudelma-app/src/module_view/sources.rs",
        "FAR",
        "where the test signals stand, in grid units: patch geometry",
    ),
    behaviour(
        "crates/kudelma-app/src/module_view/sources.rs",
        "APART",
        "the room between the test signals, in grid units: patch geometry",
    ),
    behaviour(
        "crates/kudelma-app/src/module_view/sources.rs",
        "PITCH_REACH",
        "the test signals: how far a pitch source goes",
    ),
    behaviour(
        "crates/kudelma-app/src/module_view/sources.rs",
        "RATE_OFFSET",
        "the test signals: the first slow source's rate",
    ),
    behaviour(
        "crates/kudelma-app/src/module_view/sources.rs",
        "FIRST_OCTAVE",
        "the test signals: the first wave a Scope shows",
    ),
    behaviour(
        "crates/kudelma-app/src/module_view/sources.rs",
        "MACRO_VALUE",
        "the test signals: the value of a driven Macro",
    ),
    behaviour(
        "crates/kudelma-app/src/live.rs",
        "FLOOR_DB",
        "the meters' floor: meter ballistics",
    ),
    behaviour(
        "crates/kudelma-app/src/live.rs",
        "RELEASE_PER_SECOND",
        "how fast a meter falls: meter ballistics",
    ),
    behaviour(
        "crates/kudelma-app/src/modes.rs",
        "MEMBER_SPACING",
        "where a row's members are placed in a patch: patch geometry",
    ),
    behaviour(
        "crates/kudelma-app/src/modulation.rs",
        "DEFAULT_DEPTH",
        "a new assignment's depth: what the patch does",
    ),
    behaviour(
        "crates/kudelma-app/src/monitor.rs",
        "ACTIVITY_THRESHOLD",
        "the level a port counts as carrying signal: measuring",
    ),
    behaviour(
        "crates/kudelma-app/src/monitor.rs",
        "SCOPE_TOLERANCE",
        "when a scope trace counts as unchanged: a number tolerance",
    ),
    behaviour(
        "crates/kudelma-app/src/param.rs",
        "FINE_SPAN",
        "how fine a fine edit steps: a gesture",
    ),
    behaviour(
        "crates/kudelma-app/src/param.rs",
        "DB_SPAN",
        "the narrowest span one decimal shows each step of: a text format",
    ),
    behaviour(
        "crates/kudelma-app/src/spectrum.rs",
        "LOW_HZ",
        "the spectrum's analysis range",
    ),
    behaviour(
        "crates/kudelma-app/src/spectrum.rs",
        "HIGH_HZ",
        "the spectrum's analysis range",
    ),
    behaviour(
        "crates/kudelma-app/src/spectrum.rs",
        "FLOOR_DB",
        "the spectrum's analysis floor",
    ),
    behaviour(
        "crates/kudelma-app/src/spectrum.rs",
        "FALL_DB_PER_SECOND",
        "how fast the spectrum falls: its ballistics",
    ),
    behaviour(
        "crates/kudelma-app/src/spectrum.rs",
        "HOLD_SECONDS",
        "how long a spectrum's peak holds: its ballistics",
    ),
    behaviour(
        "crates/kudelma-app/src/spectrum.rs",
        "TILT_DB_PER_OCTAVE",
        "the spectrum's analysis tilt",
    ),
    behaviour(
        "crates/kudelma-app/src/spectrum.rs",
        "TILT_PIVOT_HZ",
        "the spectrum's analysis tilt",
    ),
    behaviour(
        "crates/kudelma-app/src/xy.rs",
        "LONGEST",
        "the longest history an XY scope keeps: measuring",
    ),
    behaviour(
        "crates/kudelma-app/src/xy.rs",
        "STEPS",
        "how finely an XY point is rounded, so a still signal draws the same trace: a number tolerance",
    ),
    behaviour(
        "crates/kudelma-app/src/xy.rs",
        "LARGEST",
        "a finite value off every range: a number limit",
    ),
    behaviour(
        "crates/kudelma-app/src/xy.rs",
        "PATH_JUMP",
        "how far a flow moves in one frame before it is a jump: a signal threshold",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/state_space.rs",
        "FOLLOWS",
        "how near a map's next point must be to follow from its last value: a number tolerance",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/state_space.rs",
        "OVERLAP",
        "how far a lit cell's strips reach under each other so no seam shows: a drawing method, seen in no size",
    ),
    behaviour(
        "crates/kudelma-canvas/src/camera.rs",
        "MIN_ZOOM",
        "the camera's zoom range",
    ),
    behaviour(
        "crates/kudelma-canvas/src/camera.rs",
        "MAX_ZOOM",
        "the camera's zoom range",
    ),
    behaviour(
        "crates/kudelma-canvas/src/camera.rs",
        "FRAME_MARGIN",
        "the room the camera keeps round a framed patch",
    ),
    behaviour(
        "crates/kudelma-canvas/src/camera.rs",
        "REVEAL_MARGIN",
        "the room the camera keeps round a part it reveals",
    ),
    behaviour(
        "crates/kudelma-canvas/src/canvas.wgsl",
        "TAU",
        "a number of geometry, not of style",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "MIN_THROW",
        "a knob's drag throw for its whole range: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "MIN_PIXELS_PER_STEP",
        "the least drag for one whole value on a number: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "BAR_REACH_ALONG",
        "how far past a track's ends a press takes its modulation bar: hit slop",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "BAR_REACH_ACROSS",
        "how far either side of a modulation bar a press takes it: hit slop",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "RANGE_BAR_NEAR",
        "how far either side of a range handle's bar a press takes it: hit slop",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "AIM_INSET",
        "where a script aims inside an XY pad: a test aim, not drawn",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "ARROW_SHARE",
        "an arrow key's step: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/controls.rs",
        "ARROW_SHARE_FINE",
        "a fine arrow key's step: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input.rs",
        "DOUBLE_CLICK_SLOP",
        "how far a double click may wander: hit slop",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input.rs",
        "CLICK_SLOP",
        "how far a click may wander before it is a drag: hit slop",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/paint/badges.rs",
        "BADGE_REACH",
        "how far past its tile a badge can reach, so an off-screen tile is skipped: a rendering detail",
    ),
    behaviour(
        "crates/kudelma-canvas/src/tile_text.rs",
        "TOUCH",
        "how far a shape may reach into text before it counts as overlapping: a number tolerance",
    ),
    behaviour(
        "crates/kudelma-canvas/src/trace.rs",
        "SEAM",
        "how far a history's column overlaps the next, so no seam shows: a rendering detail",
    ),
    behaviour(
        "crates/kudelma-ui/src/drag_source.rs",
        "DRAG_SLOP",
        "how far a press on a drag source may wander before it is a drag: hit slop",
    ),
    behaviour(
        "crates/kudelma-ui/src/paint/atlas.rs",
        "BINS",
        "the glyph atlas's subpixel positions: a rendering detail",
    ),
    behaviour(
        "crates/kudelma-ui/src/pointer.rs",
        "WHEEL_LINES",
        "how far one wheel step scrolls: a gesture",
    ),
    behaviour(
        "crates/kudelma-ui/src/slider/sliding.rs",
        "DOUBLE_CLICK_SLOP",
        "how far a double click may wander: hit slop",
    ),
    behaviour(
        "crates/kudelma-ui/src/slider/sliding.rs",
        "FINE_DRAG",
        "how much finer a fine drag is: a gesture",
    ),
    behaviour(
        "crates/kudelma-ui/src/slider/sliding.rs",
        "STILL_SLOP",
        "how far a still click may wander before it is a drag: hit slop",
    ),
    behaviour(
        "crates/kudelma-ui/src/number_box.rs",
        "WHOLE_PAGE",
        "how many values a whole-number box's page key steps: a gesture",
    ),
    behaviour(
        "crates/kudelma-ui/src/slider/sliding.rs",
        "SAME_POSITION",
        "when two pointer positions count as one: a number tolerance",
    ),
    // #945: the zoom keys' step and the port's least reach on screen.
    behaviour(
        "crates/kudelma-canvas/src/input.rs",
        "ZOOM_STEP",
        "how far one wheel step or zoom key zooms: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/panel_host.rs",
        "WHEEL_STEP",
        "how far one wheel step scrolls a panel shown alone: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/panel_bars.rs",
        "ARROW_STEP",
        "how far one arrow key scrolls a panel shown alone: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/panel_bars.rs",
        "ARROW_LEAP",
        "how many times farther an arrow key scrolls with Shift: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input.rs",
        "PORT_MIN_PX",
        "how far a press reaches a port on screen at any zoom: hit slop",
    ),
    // #946: the faces' frequency axis says what the picture means.
    behaviour(
        "crates/kudelma-canvas/src/data_view/bars.rs",
        "BARS_DB",
        "a level bar's scale runs 60 dB from silence to full: what the picture means",
    ),
    behaviour(
        "crates/kudelma-canvas/src/data_view/bars.rs",
        "BAR_STEP",
        "an arrow key moves a level bar by 1 dB: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face.rs",
        "AXIS_LOW_HZ",
        "the response curve's axis starts at 20 Hz: what the picture means",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face.rs",
        "AXIS_HIGH_HZ",
        "the response curve's axis ends at 20 kHz: what the picture means",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face.rs",
        "LINE_HEIGHT",
        "a face's text rows as a share of the text size, which fitting the spoken line counts: measuring",
    ),
    // #947: the faces' readings.
    behaviour(
        "crates/kudelma-app/src/monitor.rs",
        "LAST_STEPS",
        "how finely a probe's last sample counts as a change worth sending: measuring",
    ),
    // #282: the live shape of a modulated preview.
    behaviour(
        "crates/kudelma-canvas/src/controls/dashes.rs",
        "MOST",
        "the most dashes a line is cut into, a limit on work: a rendering detail",
    ),
    behaviour(
        "crates/kudelma-app/src/scene/live_shape.rs",
        "SEEN",
        "how far a live shape must be from the knobs' shape to be drawn: a number tolerance",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/phase_axis.rs",
        "ASCENT",
        "how far a label's letters reach over their row's middle, for their text size: a measure of the font",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/phase_axis.rs",
        "DESCENT",
        "how far a label's letters reach under their row's middle, for their text size: a measure of the font",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/live_curve.rs",
        "MOVED_DB",
        "how far in dB a live curve must be from the solid one to be drawn: a level, not a size",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/live_curve.rs",
        "MOVED_CYCLES",
        "how far in cycles a live phase must be from the solid one to be drawn: a phase, not a size",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/live_curve.rs",
        "MARK_APART",
        "how far a live mark must be from the knob's place to be drawn: when it shows, not a size",
    ),
    // #76: arranging a panel.
    behaviour(
        "crates/kudelma-canvas/src/input/panel_edit/marks.rs",
        "MOST_DASHES",
        "the most dashes on one side of an outline, a limit on work: a rendering detail",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/panel_edit/marks.rs",
        "MEETING",
        "how far into a text's room a line must reach to meet it: a number tolerance",
    ),
    // #307: a spin button's keys.
    behaviour(
        "crates/kudelma-canvas/src/input/spin_keys.rs",
        "PAGE_STEPS",
        "how many whole steps Page Up and Page Down move a spin button: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/curve_view.rs",
        "BEND_REACH",
        "how far a bend of 1 moves a curve's line at its middle, a share of the section: the bend's mathematics",
    ),
    // #287: a step grid's keys.
    behaviour(
        "crates/kudelma-canvas/src/input/curve_keys.rs",
        "CURVE_POINT_STEP",
        "what an arrow moves a grabbed curve point: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/curve_keys.rs",
        "POINT_PAGE",
        "what Page Up and Page Down move a grabbed curve point: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/curve_keys.rs",
        "CURVE_BEND_STEP",
        "what an arrow bends a grabbed curve segment: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/curve_keys.rs",
        "FINE",
        "how much finer Shift makes a curve key's step: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/grid_keys.rs",
        "VALUE_STEP",
        "what an arrow adds to a grabbed cell's value: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/grid_keys.rs",
        "FINE_STEP",
        "what a fine arrow adds to a grabbed cell's value: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/grid_keys.rs",
        "PAGE_STEP",
        "what Page Up and Page Down add to a grabbed cell's value: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/grid_attribute.rs",
        "REPEAT_STOP",
        "one stop of a step's repeat as a cell's value: the data's range",
    ),
    // Zoom to icons: the gap between the two edges.
    behaviour(
        "crates/kudelma-canvas/src/input/icons.rs",
        "BACK_IN",
        "how much farther in than the way out the zoom must go to leave icons view: a gesture",
    ),
    // #1352: the voice fan.
    behaviour(
        "crates/kudelma-app/src/faces/fan.rs",
        "FULLEST",
        "how much of Voice Spread's axis the amount may take before the next step: measuring",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/fan.rs",
        "LEAST",
        "the shortest of Voice Spread's axes, as a share of the control's range: measuring",
    ),
    // #1352: the pitch line.
    behaviour(
        "crates/kudelma-app/src/faces/pitch_line.rs",
        "REACH",
        "how many octaves a pitch line shows each side of its middle C: what the picture means",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/pitch_line.rs",
        "FURTHEST",
        "the furthest C an axis is centred on: past every note name",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/pitch_line.rs",
        "SAME_PLACE",
        "how close a tick is to a C to take its place: a rounding allowance",
    ),
    // #1352: the note picture.
    behaviour(
        "crates/kudelma-app/src/faces/notes.rs",
        "OCTAVE",
        "an octave in the units of a pitch: the signal's own scale",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/notes.rs",
        "ON_C",
        "how far a pitch may lie from a C and still be on it: a rounding allowance",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/notes.rs",
        "LEVELS",
        "the share of a note picture that its velocity columns take: a layout share",
    ),
    // #951: the taps face.
    // #1350: the faces of the frequency axis group.
    behaviour(
        "crates/kudelma-app/src/faces/split.rs",
        "TREMOLO_HZ",
        "the frequency under which two tones are heard as tremolo: a signal threshold",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/sweep.rs",
        "APART",
        "how far apart a sweep's ends must be to say where it is: a number tolerance",
    ),
    behaviour(
        "crates/kudelma-app/src/faces/taps.rs",
        "THIN",
        "the least step between two stems a taps face keeps, a share of its axis: rendering",
    ),
    behaviour(
        "crates/kudelma-app/src/faces.rs",
        "LOWEST_USUAL_RATE",
        "the lowest sample rate a face keeps room for a held time at: a signal threshold",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/taps.rs",
        "BEFORE_AXIS",
        "the place that stands for the direct sound's column, before 0 on the axis: a marker, not a size",
    ),
    // #951: the Reverb's tail, with reduced motion.
    behaviour(
        "crates/kudelma-canvas/src/face/taps.rs",
        "GLOW_SHARE",
        "the share of the Reverb's tail that glows in place of the running edge with reduced motion, a share of its drawn length: behaviour (reverb.md, The running edge)",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/taps.rs",
        "FADE_SPAN",
        "the share of the Reverb's drawn tail over which its colour turns dim past the bright share, so the damped part reads dim: behaviour (reverb.md, The taps face)",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/taps.rs",
        "GLOW_STEP",
        "how far apart the glow's dots stand, a share of their width, so they join into one segment: rendering",
    ),
    // #951: Chance's fork.
    behaviour(
        "crates/kudelma-canvas/src/face/fork.rs",
        "FORK_AT",
        "where the fork stands, a share of the space between its ports' labels, so the curve never runs under the label of the row it crosses: layout (module-faces.md, The fork form, The path)",
    ),
    // #281: a curve's line.
    behaviour(
        "crates/kudelma-app/src/data_widgets/curves.rs",
        "TOLERANCE",
        "how far a drawn piece's middle may lie from the curve, a share of the unit square: the data's accuracy",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body.rs",
        "CORD",
        "where a free bar's first mode stands still: physics",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/skin.rs",
        "WIRES_REACH",
        "how far a drum's wires reach towards its rim, as a share of the chord: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/skin.rs",
        "RADIUS",
        "a drum's skin's radius, as a share of the plot's shorter side: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/plates.rs",
        "HALF",
        "half a hi-hat plate's width, as a share of the plot's: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/plates.rs",
        "RIM",
        "where a hi-hat plate's right rim stands, as a share of the plot's width: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/plates.rs",
        "LOW",
        "how far down a hi-hat's bottom plate stands, as a share of the plot's height: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/plates.rs",
        "OPEN",
        "a hi-hat's widest gap, as a share of the plot's height: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/plates.rs",
        "REACH",
        "how far a hi-hat plate's swing reaches, as a share of the plot's height: how the picture moves, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/section.rs",
        "NAMES",
        "a string section's names' column, as a share of the plot's width: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/section.rs",
        "SHORTEST",
        "a string section's shortest string, as a share of its longest: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body/section.rs",
        "REACH",
        "how far a string section's chosen string swings, as a share of its row's height: how the picture moves, not a size in px",
    ),
    behaviour(
        "crates/kudelma-app/src/scene/face_fill.rs",
        "HELD_BEND",
        "how deep a plucked string's bend holds with motion reduced, as a share of its deepest: how the picture moves, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/body.rs",
        "WAY",
        "where the hand's way lies under a shell, as a share of the plot: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/bells.rs",
        "BODY",
        "the share of a bell's plot its body takes: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/bells.rs",
        "SECONDS",
        "how many seconds the beat line shows: time, which sets where the Beats dot stands",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/bells.rs",
        "GAP_PER_HZ",
        "how far apart a pair's stems stand per hertz of its beat, as a share of the plot: the picture's own scale, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/bells.rs",
        "GAP_MOST",
        "the most of the room to the next tone a pair's gap takes: a share, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/bells.rs",
        "REST",
        "how tall a stem is at rest, as a share of its height when struck: how the picture moves, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/bells.rs",
        "SLOWEST",
        "the slowest beat whose first beat fits on the line, in hertz: time",
    ),
    // #951: the Matrix crossing grid.
    behaviour(
        "crates/kudelma-canvas/src/input/crossing_input.rs",
        "TRAVEL",
        "a crossing level's drag throw for its whole range: a gesture",
    ),
    behaviour(
        "crates/kudelma-canvas/src/input/face_input.rs",
        "SAME",
        "how far apart two places on a control's range are the same whole number: a rounding, not a look",
    ),
    // #1350: the split picture.
    behaviour(
        "crates/kudelma-app/src/faces/splits.rs",
        "SAME",
        "how near the live line stands to the set one before it is the same: a rounding, not a look",
    ),
    // #951: gate lamps.
    behaviour(
        "crates/kudelma-app/src/lights.rs",
        "GATE_LOW_TOP",
        "one brightness level under full, so a gate light's value says whether the gate is high: a reading, not a look",
    ),
    // #1350: the reach on Drive's and Wave Shaper's curve.
    behaviour(
        "crates/kudelma-app/src/faces/transfer.rs",
        "LEAST_REACH",
        "the input peak under which no reach is drawn, as silence: measuring",
    ),
    // #1350: the slice and the stems forms.
    behaviour(
        "crates/kudelma-app/src/faces/slice.rs",
        "SCROLLS",
        "the shortest axis whose sound scrolls, in seconds: behaviour (module-faces.md, The slice form)",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/slice.rs",
        "START",
        "where a slice starts, as a share of the plot: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/stems.rs",
        "START",
        "where the frequency axis starts, as a share of the plot: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/stems.rs",
        "FOOT",
        "how high the stems stand, as a share of the plot: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/stems.rs",
        "FLOOR",
        "where the floor lies, as a share of the plot: the picture's own shape, not a size in px",
    ),
    behaviour(
        "crates/kudelma-canvas/src/face/stems.rs",
        "HANG",
        "how high the bars hang from, as a share of the plot: the picture's own shape, not a size in px",
    ),
];
