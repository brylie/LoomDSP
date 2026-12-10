//! Panels: the widgets on a module tile and the checks that keep them valid.

use super::{
    DbSpan, DisplayKind, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, MAX_DISPLAYS, ModuleDescriptor,
    ParamMapping, ParamSpec, ShownWhen,
};

mod curve;
mod grid;
pub use curve::{CURVE_MIN, CurveWidget};
pub use grid::{BAR_UNITS, CELL_UNITS, ChordField, GridLane, GridSpec, LABEL_UNITS, MAX_ACROSS};

/// Most values a select list can offer. A list this long still scrolls and
/// types ahead in reasonable time, and a larger range belongs on a number.
pub const MAX_SELECT_VALUES: usize = 128;

/// A module's panel: the controls and displays on its tile, laid out on the
/// canvas grid (ADR-0013). Spec: `docs/design/panels.md`, Module panels on
/// tiles.
#[derive(Debug, Clone, Copy)]
pub struct Panel {
    /// Width in grid units.
    pub width: u8,
    /// Height in grid units.
    pub height: u8,
    /// Widgets, in keyboard focus order.
    pub widgets: &'static [Widget],
    /// The tile's spoken line, for a module whose face is not built yet but
    /// whose spec writes the line. The tile's description carries it after
    /// its neighbours (canvas-accessibility.md, rule 19). Set with
    /// [`Panel::spoken`].
    pub spoken: Option<PanelText>,
}

impl Panel {
    /// A panel with nothing on it.
    pub const EMPTY: Self = Self::new(0, 0, &[]);

    /// A panel of `width` by `height` grid units.
    pub const fn new(width: u8, height: u8, widgets: &'static [Widget]) -> Self {
        Self {
            width,
            height,
            widgets,
            spoken: None,
        }
    }

    /// The same panel, with a spoken line for the tile's description.
    pub const fn spoken(mut self, line: PanelText) -> Self {
        self.spoken = Some(line);
        self
    }
}

impl PartialEq for Panel {
    /// Panels compare their visible form. A spoken line is compared by
    /// whether there is one: function addresses are not stable identities.
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.widgets == other.widgets
            && self.spoken.is_some() == other.spoken.is_some()
    }
}

impl Eq for Panel {}

/// One control or display on a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Widget {
    /// What it is.
    pub kind: WidgetKind,
    /// Column of its top-left corner, in grid units from the panel's left.
    pub x: u8,
    /// Row of its top-left corner, in grid units from the panel's top.
    pub y: u8,
    /// What it shows: a parameter name for controls, a display value name
    /// for lights, an output name for meters and scopes. Private, because a
    /// widget can bind a second parameter: a lookup by name asks
    /// [`Widget::binds`], so it cannot miss the second one.
    bind: &'static str,
    /// The tile's caption, when it differs from the bound item's label,
    /// such as "1" under each mixer strip's level (panels.md, Panel layout,
    /// principle 10). Hover text and the inspector keep the full label.
    /// `Some("")` shows no caption. Set with [`Widget::captioned`].
    pub caption: Option<&'static str>,
    /// When a display widget shows: only while this choice parameter holds
    /// one of these choices. `None` always shows. A control follows its
    /// parameter's `shown_when` instead. Set with [`Widget::shown_when`].
    pub shown_when: Option<ShownWhen>,
    /// How wide it is, in grid units, when it is not its kind's own width.
    /// Set with [`Widget::wide`].
    pub width: Option<u8>,
    /// Whether it is as tall as the knobs beside it, `KNOB_ROWS` rows,
    /// and not its kind's own height. Set with [`Widget::beside_knobs`].
    pub beside_knobs: bool,
}

/// How many rows a knob takes, and a toggle or a light beside knobs.
pub const KNOB_ROWS: u8 = 3;

impl Widget {
    /// This widget, `width` grid units wide: a number, a select list, or a
    /// vertical fader as wide as what it lines up with (panels.md, A given
    /// size).
    pub const fn wide(mut self, width: u8) -> Self {
        self.width = Some(width);
        self
    }

    /// This toggle or light, as tall as the knobs beside it, so its switch
    /// or lamp and its caption stand level with theirs (panels.md, A given
    /// size).
    pub const fn beside_knobs(mut self) -> Self {
        self.beside_knobs = true;
        self
    }

    /// The name this widget shows first: its parameter, or `x` on an XY pad
    /// and `low` on a range; a display value; or an output.
    pub const fn bind(&self) -> &'static str {
        self.bind
    }

    /// The second parameter of a widget that binds two: `y` on an XY pad and
    /// `high` on a range (panel-widgets.md, Two numbers).
    pub const fn second(&self) -> Option<&'static str> {
        match self.kind {
            WidgetKind::XyPad { y } => Some(y),
            WidgetKind::Range { high, .. } => Some(high),
            _ => None,
        }
    }

    /// True if this widget shows the item named `name`, as either of its
    /// parameters. A button's `mode` and `hold` do not count, because the
    /// button does not show them. A face binds nothing, the empty name
    /// included. A step grid binds a data slot, not a parameter: ask
    /// [`Widget::data_slot`] for it.
    pub fn binds(&self, name: &str) -> bool {
        if self.face_spec().is_some() || self.data_slot().is_some() || self.serves_grid().is_some() {
            return false;
        }
        self.bind == name || self.second() == Some(name)
    }

    /// The parameter names of a control: one, or two on an XY pad and a range.
    /// A button's `mode` and `hold` are left out, as in [`Widget::binds`].
    pub fn params(&self) -> impl Iterator<Item = &'static str> + use<> {
        let first = self.is_control().then_some(self.bind);
        first.into_iter().chain(self.second())
    }

    /// The same widget with its own tile caption (principle 10).
    pub const fn captioned(mut self, caption: &'static str) -> Self {
        self.caption = Some(caption);
        self
    }

    /// The same display widget, shown only while the choice parameter `param`
    /// holds one of `choices`, counted from 0. Its columns close up when it
    /// hides, so the panel gets narrower (panel-widgets.md, Level history).
    /// The registry refuses it on a control, which follows its parameter's
    /// `shown_when`.
    pub const fn shown_when(mut self, param: &'static str, choices: &'static [u32]) -> Self {
        self.shown_when = Some(ShownWhen { param, choices });
        self
    }

    /// An XY scope: output `x_output` across and output `y_output` up, from
    /// one paired probe (panel-widgets.md, XY scope).
    pub const fn xy_scope(x: u8, y: u8, x_output: &'static str, y_output: &'static str) -> Self {
        Self {
            kind: WidgetKind::XyScope { y: y_output },
            x,
            y,
            bind: x_output,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A spectrum on output `output`: its frequency content, from a scope
    /// probe (panel-widgets.md, Spectrum).
    pub const fn spectrum(x: u8, y: u8, output: &'static str) -> Self {
        Self {
            kind: WidgetKind::Spectrum,
            x,
            y,
            bind: output,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A level history on output `output`: its RMS and peak over the last
    /// seconds, from the same probe as a meter (panel-widgets.md, Level
    /// history).
    pub const fn level_history(x: u8, y: u8, output: &'static str) -> Self {
        Self {
            kind: WidgetKind::LevelHistory,
            x,
            y,
            bind: output,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// An XY pad: `horizontal` follows the point left and right, and `vertical`
    /// up and down. Neither parameter's label names the pair, so it takes its
    /// own caption (panel-widgets.md, XY pad).
    pub const fn xy_pad(x: u8, y: u8, horizontal: &'static str, vertical: &'static str, caption: &'static str) -> Self {
        Self {
            kind: WidgetKind::XyPad { y: vertical },
            x,
            y,
            bind: horizontal,
            caption: Some(caption),
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A range: a horizontal track with two handles, for `low` and `high` on
    /// one scale. Neither parameter's label names the pair, so it takes its own
    /// caption (panel-widgets.md, Range).
    pub const fn range(x: u8, y: u8, low: &'static str, high: &'static str, caption: &'static str) -> Self {
        Self {
            kind: WidgetKind::Range { high, vertical: false },
            x,
            y,
            bind: low,
            caption: Some(caption),
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A range on a vertical track.
    pub const fn range_vertical(x: u8, y: u8, low: &'static str, high: &'static str, caption: &'static str) -> Self {
        Self {
            kind: WidgetKind::Range { high, vertical: true },
            x,
            y,
            bind: low,
            caption: Some(caption),
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A knob for parameter `param`.
    pub const fn knob(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Knob,
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A vertical fader for any parameter: a track with a handle, 2 × 6 grid
    /// units (panel-widgets.md, Fader).
    pub const fn fader(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Fader { vertical: true },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A horizontal fader for any parameter, 6 × 2 grid units.
    pub const fn fader_horizontal(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Fader { vertical: false },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A number shown as text, dragged like a knob, for any parameter
    /// (panel-widgets.md, Number).
    pub const fn number(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Number,
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A toggle for a whole-number parameter from 0 to 1.
    pub const fn toggle(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Toggle,
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// Radio buttons for a whole-number parameter with choice names
    /// ([`ParamSpec::choices`]), one button per name. The first is the
    /// minimum value. The names come from the parameter, so a panel cannot
    /// show other words than the inspector.
    pub const fn radio(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Radio,
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A segmented control: one joined button per choice name, `width`
    /// grid units wide, for a parameter with 2 to 5 named values.
    pub const fn segmented(x: u8, y: u8, width: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Segmented { width },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A compact choice list for a whole-number parameter with named values.
    pub const fn select(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Select,
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A light for display value `display`.
    pub const fn light(x: u8, y: u8, display: &'static str) -> Self {
        Self {
            kind: WidgetKind::Light,
            x,
            y,
            bind: display,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A display value as text, `width` grid units wide: 3, or 6 for longer
    /// text (panel-widgets.md, Readout). The display value's range says how
    /// it is written.
    pub const fn readout(x: u8, y: u8, width: u8, display: &'static str) -> Self {
        Self {
            kind: WidgetKind::Readout { width, text: None },
            x,
            y,
            bind: display,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A readout whose text the module forms itself, from its display values
    /// and its parameters, such as the Delay's "1/8 dotted, 375 ms"
    /// (panel-widgets.md, Readout). It is bound to `display`, whose changes
    /// refresh it. `text` runs on the UI thread, never in audio processing.
    pub const fn readout_text(x: u8, y: u8, width: u8, display: &'static str, text: PanelText) -> Self {
        Self {
            kind: WidgetKind::Readout {
                width,
                text: Some(text),
            },
            x,
            y,
            bind: display,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A level meter on output `output`, fed by a port probe.
    pub const fn meter(x: u8, y: u8, output: &'static str) -> Self {
        Self {
            kind: WidgetKind::Meter,
            x,
            y,
            bind: output,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A scope on output `output`: the signal over time, from a port probe
    /// (`docs/design/panels.md`, Drawing the scope trace).
    pub const fn scope(x: u8, y: u8, output: &'static str) -> Self {
        Self {
            kind: WidgetKind::Scope,
            x,
            y,
            bind: output,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A read-only result shape above its controls. `sample` maps the module's
    /// parameter values, a horizontal position in 0..1, and the sample rate to a
    /// vertical position in 0..1. A digital filter's response depends on the
    /// sample rate, so a preview of one needs it. It runs on the UI thread,
    /// never in audio processing.
    pub const fn shape(
        x: u8,
        y: u8,
        width: u8,
        output: &'static str,
        label: &'static str,
        sample: fn(&[f32], f32, f32) -> f32,
    ) -> Self {
        Self {
            kind: WidgetKind::Shape {
                width,
                label,
                sample,
                decorative: false,
            },
            x,
            y,
            bind: output,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// The same shape preview, as decoration only: the accessibility tree
    /// leaves it out (delay-effect.md, Panel). Any other widget is returned
    /// as it is.
    pub const fn decoration(mut self) -> Self {
        if let WidgetKind::Shape { ref mut decorative, .. } = self.kind {
            *decorative = true;
        }
        self
    }

    /// A large button for whole-number parameters from 0 to 1.
    ///
    /// `mode` names a whole-number parameter, from 0 to 1, that chooses the
    /// gesture: 0 flips `param` (the saved latch) on press, and 1 holds
    /// `hold` high while the button is held. `hold` is usually
    /// [transient](ParamSpec::transient), so a hold is never saved. The
    /// three are different parameters. The canvas does not read `mode`. The
    /// editor does, through [`ButtonMode`]. It does not have to be a widget.
    /// Spec: `docs/design/clock.md`, Button details.
    pub const fn button(x: u8, y: u8, param: &'static str, hold: &'static str, mode: &'static str) -> Self {
        Self {
            kind: WidgetKind::Button { mode, hold },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A button that is always momentary: `param` is high while it is held.
    /// It has no mode parameter (its `mode` is empty) and writes `param`
    /// only, which should be transient. The Transport's Reset uses it.
    pub const fn momentary(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Button { mode: "", hold: param },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// A face: a picture of what the module does, filling `width` by
    /// `height` grid units (module-faces.md, A face as a panel widget). It
    /// binds no name: its parameters are reached through
    /// [`Widget::handles`], so a lookup of the control for a parameter finds
    /// the handle's knob twin, never the face.
    pub const fn face(x: u8, y: u8, width: u8, height: u8, face: &'static FaceSpec) -> Self {
        Self {
            kind: WidgetKind::Face { face, width, height },
            x,
            y,
            bind: "",
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// The handles of a face, each with its parameter names; none for any
    /// other widget.
    pub const fn handles(&self) -> &'static [Handle] {
        match self.kind {
            WidgetKind::Face { face, .. } => face.handles,
            _ => &[],
        }
    }

    /// The face's description, if this widget is one.
    pub const fn face_spec(&self) -> Option<&'static FaceSpec> {
        match self.kind {
            WidgetKind::Face { face, .. } => Some(face),
            _ => None,
        }
    }

    /// The output whose probe this widget reads: a meter's, scope's, level
    /// history's, spectrum's, or XY scope's `bind`, or the output a measured
    /// face draws. The code that places probes reads this, never `bind`,
    /// since a face binds nothing (module-faces.md, A face as a panel
    /// widget). A meter on a display value names no output, but this cannot
    /// tell; [`ModuleDescriptor::meter_display`] can.
    pub const fn probed_output(&self) -> Option<&'static str> {
        match self.kind {
            WidgetKind::Face { face, .. } => face.measured_output(),
            _ if self.shows_output() => Some(self.bind),
            _ => None,
        }
    }

    /// True for widgets bound to a parameter. A face is not one: its handles
    /// edit parameters whose control is the knob twin. A step grid is not
    /// one either, nor is a curve: each edits a data slot, which nothing
    /// learns or modulates.
    pub const fn is_control(&self) -> bool {
        !matches!(
            self.kind,
            WidgetKind::Face { .. }
                | WidgetKind::Grid { .. }
                | WidgetKind::Curve { .. }
                | WidgetKind::GridShow
                | WidgetKind::ChordField { .. }
                | WidgetKind::Light
                | WidgetKind::Readout { .. }
                | WidgetKind::Meter
                | WidgetKind::Scope
                | WidgetKind::LevelHistory
                | WidgetKind::Spectrum
                | WidgetKind::XyScope { .. }
                | WidgetKind::Shape { .. }
        )
    }

    /// True for widgets that can be bound to one of the module's outputs, fed
    /// by a port probe: meters, scopes, level histories, and spectra. A meter can show
    /// a display value instead: see [`ModuleDescriptor::meter_display`].
    pub const fn shows_output(&self) -> bool {
        matches!(
            self.kind,
            WidgetKind::Meter
                | WidgetKind::Scope
                | WidgetKind::LevelHistory
                | WidgetKind::Spectrum
                | WidgetKind::XyScope { .. }
        )
    }
}

/// Text a module forms itself for its panel: a readout's own text, or the
/// tile's spoken line while its face is not built yet. It runs on the UI
/// thread, never in audio processing.
pub type PanelText = fn(&PanelRead<'_>) -> String;

/// What a [`PanelText`] reads.
#[derive(Debug, Clone, Copy)]
pub struct PanelRead<'a> {
    /// The module's display values, in the order the descriptor lists them.
    /// A trigger reads 0, because reading one takes it.
    pub displays: &'a [f32],
    /// The module's parameter values, in the descriptor's order.
    pub params: &'a [f32],
    /// The tempo now, in quarter notes per minute.
    pub tempo: f64,
    /// Quarter notes in a bar of the time signature now.
    pub quarters_per_bar: f64,
    /// Which inputs have a cable: bit `i` for input `i` (a module has at
    /// most 64). A line that speaks of a cable reads it, such as the Ring
    /// Modulator's "Modulated by a cable." (shapers.md, rule 34).
    pub inputs_cabled: u64,
}

impl PanelRead<'_> {
    /// True when input `index` has a cable.
    pub fn is_cabled(&self, index: usize) -> bool {
        index < 64 && self.inputs_cabled & (1 << index) != 0
    }
}

/// The kinds of widget a panel can hold. More come with later phases.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum WidgetKind {
    /// A dial for any parameter.
    Knob,
    /// A straight track with a handle, for any parameter.
    Fader {
        /// True for a vertical track, false for a horizontal one.
        vertical: bool,
    },
    /// A value shown as text, dragged like a knob, for any parameter.
    Number,
    /// Off or on, for a whole-number parameter from 0 to 1.
    Toggle,
    /// One button per choice name, for a whole-number parameter that names
    /// its values. The names come from the parameter.
    Radio,
    /// A compact box that opens a list of named choices.
    Select,
    /// A row of joined buttons, one per choice name, for 2 to 5 named
    /// choices (panel-widgets.md, Segmented control).
    Segmented {
        /// Width in panel grid units. The segments share it equally.
        width: u8,
    },
    /// A display value as brightness, clamped to 0 to 1.
    Light,
    /// A display value as text.
    Readout {
        /// Width in panel grid units: 3, or 6 for longer text.
        width: u8,
        /// The module's own text, from its display values and parameters,
        /// or `None` for the display value's range to write it.
        text: Option<PanelText>,
    },
    /// The level of one of the module's outputs, from a port probe: an RMS
    /// bar and a peak line, -60 dB to 0 dB.
    Meter,
    /// One of the module's outputs over time, from a port probe: a
    /// triggered trace in a frame.
    Scope,
    /// One of the module's outputs over the last seconds, from a port probe:
    /// RMS as a filled shape and the peak as a line (panel-widgets.md, Level
    /// history).
    LevelHistory,
    /// The frequency content of one of the module's outputs, from a port probe
    /// (panel-widgets.md, Spectrum).
    Spectrum,
    /// Two of the module's outputs against each other, from one paired probe
    /// (panel-widgets.md, XY scope). The widget's `bind` is the output drawn
    /// across.
    XyScope {
        /// The output drawn up.
        y: &'static str,
    },
    /// Read-only shape sampled from the module's parameters on the UI thread.
    Shape {
        /// Width in panel grid units.
        width: u8,
        /// Caption shown beneath the read-only result.
        label: &'static str,
        /// Pure sampler: parameter values, horizontal position, and sample rate
        /// to a vertical position.
        sample: fn(&[f32], f32, f32) -> f32,
        /// True when the shape is decoration only: the accessibility tree
        /// leaves it out, because the controls and the tile's spoken line
        /// already say what it draws. Set with [`Widget::decoration`].
        decorative: bool,
    },
    /// A square with a point, for two parameters at once (panel-widgets.md,
    /// XY pad). The widget's `bind` is the horizontal parameter.
    XyPad {
        /// The vertical parameter.
        y: &'static str,
    },
    /// A track with two handles, for a low and a high value on one scale
    /// (panel-widgets.md, Range). The widget's `bind` is the low parameter.
    Range {
        /// The high parameter.
        high: &'static str,
        /// True for a vertical track, false for a horizontal one.
        vertical: bool,
    },
    /// A module face (module-faces.md). Not a control: [`Widget::binds`] is
    /// false for every name and [`Widget::params`] gives nothing.
    Face {
        /// What it draws, its handles, and what it reads.
        face: &'static FaceSpec,
        /// Width in panel grid units.
        width: u8,
        /// Height in panel grid units.
        height: u8,
    },
    /// A large button for whole-number parameters from 0 to 1.
    ///
    /// The widget's `bind` is the toggle latch. `mode` names the parameter
    /// that chooses the gesture, and `hold` the parameter a momentary press
    /// holds high.
    Button {
        /// Whole-number parameter from 0 to 1: 0 flips the latch on press,
        /// 1 holds `hold` while pressed.
        mode: &'static str,
        /// Whole-number parameter from 0 to 1 that is high while a
        /// momentary press lasts. Usually transient.
        hold: &'static str,
    },
    /// Lanes of steps on a pattern data slot (panel-widgets.md, Step grid).
    /// Not a control: the widget's `bind` is the slot, which
    /// [`Widget::data_slot`] gives, and [`Widget::binds`] is false for every
    /// name.
    Grid {
        /// The lanes it shows and how many steps it draws across.
        spec: &'static GridSpec,
    },
    /// The points of a curve data slot (panel-widgets.md, Curve). Not a
    /// control: the widget's `bind` is the slot, which
    /// [`Widget::data_slot`] gives, and [`Widget::binds`] is false for every
    /// name.
    Curve {
        /// Its size and what it shows besides its points.
        spec: &'static CurveWidget,
    },
    /// The attribute picker of a step grid (panel-widgets.md, Step grid,
    /// Step attributes): a select list of Value, Chance, Repeat, and Accent
    /// that says which part of each step its grid shows and edits. Not a
    /// control: the widget's `bind` is its grid's slot, the choice is view
    /// state the app keeps, and [`Widget::binds`] is false for every name.
    GridShow,
    /// A chord list of a step grid on a chord slot (p2-modules.md, The
    /// chord picker): a select list that edits one field of the chord in
    /// the grid's current cell. Not a control: the widget's `bind` is its
    /// grid's slot, its choices come from the app, and [`Widget::binds`]
    /// is false for every name.
    ChordField {
        /// The part of the chord it edits.
        field: ChordField,
    },
}

impl WidgetKind {
    /// True for a widget that shows one number on a position, and sets it
    /// through the parameter's mapping (panel-widgets.md, One number). It
    /// takes typed values.
    ///
    /// `WidgetKind` is `non_exhaustive`, so a new kind compiles at every
    /// `_` arm. Code that treats number controls alike asks this, not a list.
    pub const fn is_one_number(&self) -> bool {
        matches!(self, Self::Knob | Self::Fader { .. } | Self::Number)
    }

    /// True for a widget that draws a modulation assignment's reach as a
    /// range, and a live value on it: an arc or a bar (rule 3). Other controls
    /// show a dot.
    pub const fn has_range(&self) -> bool {
        matches!(self, Self::Knob | Self::Fader { .. }) || self.is_two_numbers()
    }

    /// True for a widget that sets two numbers through their parameters'
    /// mappings (panel-widgets.md, Two numbers). It takes no typed value.
    pub const fn is_two_numbers(&self) -> bool {
        matches!(self, Self::XyPad { .. } | Self::Range { .. })
    }

    /// True for a widget whose position is a parameter's place along its
    /// mapping, from 0 to 1, not an index of choices.
    pub const fn is_mapped(&self) -> bool {
        self.is_one_number() || self.is_two_numbers()
    }

    /// True for a control that takes a dropped output as a modulation
    /// assignment (modulation.md, Making an assignment).
    pub const fn takes_modulation(&self) -> bool {
        self.is_mapped() || matches!(self, Self::Toggle | Self::Radio | Self::Select | Self::Segmented { .. })
    }

    /// Width and height in grid units, for a parameter with `choices` choice
    /// names. Radio buttons are two rows per choice name, so each option is
    /// at least a 24 px pointer target at 100% zoom (30 px)
    /// (visual-system.md, Module anatomy), plus one for the label, and wide
    /// enough that the built-in choice names are not cut (#394).
    pub fn size(&self, choices: usize) -> (u8, u8) {
        match *self {
            Self::Knob => (3, 3),
            Self::Fader { vertical: true } | Self::Range { vertical: true, .. } => (2, 6),
            Self::Fader { vertical: false } | Self::Range { vertical: false, .. } => (6, 2),
            Self::XyPad { .. } => (6, 6),
            Self::Number => (5, 2),
            Self::Readout { width, .. } => (width, 2),
            Self::Meter => (3, 6),
            Self::Scope => (9, 5),
            Self::LevelHistory => (9, 6),
            Self::Spectrum => (9, 5),
            Self::XyScope { .. } => (6, 6),
            Self::Shape { width, .. } => (width, 5),
            Self::Face { width, height, .. } => (width, height),
            Self::Grid { spec } => spec.size(),
            Self::Curve { spec } => spec.size(),
            Self::Toggle | Self::Light => (3, 2),
            Self::Select | Self::GridShow | Self::ChordField { .. } => (6, 2),
            Self::Segmented { width } => (width, 2),
            Self::Button { .. } => (6, 3),
            Self::Radio => (6, u8::try_from(2 * choices + 1).unwrap_or(u8::MAX)),
        }
    }

    /// The widget a kind of value gets when nothing else says (panels.md,
    /// Exposed controls in a sub-patch, A parameter with no control of its
    /// own inside): a toggle for a whole number from 0 to 1 with no choice
    /// names or with exactly Off and On, a select list for any other choice
    /// names, up to [`MAX_SELECT_VALUES`], and a knob for anything else.
    pub fn derived(spec: &ParamSpec) -> Self {
        if !spec.options.integer {
            return Self::Knob;
        }
        match spec.options.choices {
            _ if spec.is_off_on() => Self::Toggle,
            [] if spec.min == 0.0 && spec.max == 1.0 => Self::Toggle,
            choices if (1..=MAX_SELECT_VALUES).contains(&choices.len()) => Self::Select,
            _ => Self::Knob,
        }
    }

    /// A segmented control wide enough for `choices` short names.
    pub fn segmented(choices: usize) -> Self {
        Self::Segmented {
            width: u8::try_from(choices * 3).unwrap_or(u8::MAX),
        }
    }
}

/// Written by hand, not derived: a Shape holds its sampler, a function
/// whose address is no stable identity, and a Readout compares only its
/// width, so each kind compares what it shows.
impl PartialEq for WidgetKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Fader { vertical: a }, Self::Fader { vertical: b }) => a == b,
            (Self::XyPad { y: a }, Self::XyPad { y: b }) => a == b,
            (Self::Range { high: a, vertical: av }, Self::Range { high: b, vertical: bv }) => a == b && av == bv,
            (Self::Readout { width: a, .. }, Self::Readout { width: b, .. }) => a == b,
            (Self::Knob, Self::Knob)
            | (Self::Number, Self::Number)
            | (Self::Toggle, Self::Toggle)
            | (Self::Radio, Self::Radio)
            | (Self::Select, Self::Select)
            | (Self::Light, Self::Light)
            | (Self::Meter, Self::Meter)
            | (Self::Scope, Self::Scope)
            | (Self::LevelHistory, Self::LevelHistory)
            | (Self::Spectrum, Self::Spectrum) => true,
            (Self::XyScope { y: a }, Self::XyScope { y: b }) => a == b,
            (Self::Segmented { width: a }, Self::Segmented { width: b }) => a == b,
            // Kinds compare their visible form. Function addresses are not
            // stable identities for a shape sampler across codegen units.
            (
                Self::Shape {
                    width: a,
                    label: al,
                    decorative: ad,
                    ..
                },
                Self::Shape {
                    width: b,
                    label: bl,
                    decorative: bd,
                    ..
                },
            ) => a == b && al == bl && ad == bd,
            (Self::Button { mode: am, hold: ah }, Self::Button { mode: bm, hold: bh }) => am == bm && ah == bh,
            (
                Self::Face {
                    face: a,
                    width: aw,
                    height: ah,
                },
                Self::Face {
                    face: b,
                    width: bw,
                    height: bh,
                },
            ) => a == b && aw == bw && ah == bh,
            (Self::Grid { spec: a }, Self::Grid { spec: b }) => a == b,
            (Self::Curve { spec: a }, Self::Curve { spec: b }) => a == b,
            (Self::GridShow, Self::GridShow) => true,
            (Self::ChordField { field: a }, Self::ChordField { field: b }) => a == b,
            // Every kind is named here, not matched by `_`, so a new kind
            // does not build until it has an arm above.
            (
                Self::Knob
                | Self::Fader { .. }
                | Self::Number
                | Self::Toggle
                | Self::Radio
                | Self::Select
                | Self::Segmented { .. }
                | Self::Light
                | Self::Readout { .. }
                | Self::Meter
                | Self::Scope
                | Self::LevelHistory
                | Self::Spectrum
                | Self::XyScope { .. }
                | Self::Shape { .. }
                | Self::XyPad { .. }
                | Self::Range { .. }
                | Self::Face { .. }
                | Self::Button { .. }
                | Self::Grid { .. }
                | Self::Curve { .. }
                | Self::GridShow
                | Self::ChordField { .. },
                _,
            ) => false,
        }
    }
}

impl Eq for WidgetKind {}

/// How a [`WidgetKind::Button`] answers a gesture.
///
/// The canvas reports a press, a release, or an arrow. The editor uses this
/// to choose the parameter value, so the canvas stays a reporter of input
/// (ADR-0010). Spec: `docs/design/clock.md`, Button details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonMode {
    /// A press flips the gate. A release leaves it.
    Toggle,
    /// The gate is high only while the button is held.
    Momentary,
}

impl ButtonMode {
    /// `1` is momentary. Any lower value is toggle.
    ///
    /// A mode parameter is a whole number from 0 to 1, so these are the only
    /// values the editor stores.
    #[must_use]
    pub fn from_value(value: f32) -> Self {
        if value >= 1.0 { Self::Momentary } else { Self::Toggle }
    }

    /// The value to write when the button is pressed.
    ///
    /// Toggle flips `current`. Momentary goes high.
    #[must_use]
    pub fn press(self, current: f32) -> Option<f32> {
        Some(match self {
            Self::Toggle => {
                if current >= 0.5 {
                    0.0
                } else {
                    1.0
                }
            }
            Self::Momentary => 1.0,
        })
    }

    /// The value to write when the hold ends.
    ///
    /// Toggle keeps its gate, so this is `None`. Momentary goes low.
    #[must_use]
    pub fn release(self) -> Option<f32> {
        match self {
            Self::Toggle => None,
            Self::Momentary => Some(0.0),
        }
    }

    /// The value to write for an arrow key, if the key changes anything.
    ///
    /// `high` is up or right. Toggle sets 0 or 1. Momentary ignores arrows.
    /// A toggle that is already there returns `None`.
    #[must_use]
    pub fn arrow(self, current: f32, high: bool) -> Option<f32> {
        match self {
            Self::Momentary => None,
            Self::Toggle => {
                let next = if high { 1.0 } else { 0.0 };
                ((current >= 0.5) != high).then_some(next)
            }
        }
    }
}

/// The one rule for a modulation drop: true when a control of `kind` bound to
/// `spec` takes a dropped output as an assignment. The kind must take one
/// ([`WidgetKind::takes_modulation`]) and the parameter must be one modulation
/// can target ([`ParamSpec::takes_modulation`]). A tile's control, a designed
/// surface's control, the inspector's rows, the matrix's Add list, and the
/// module sheet all build on it (modulation.md, Making an assignment, Which
/// rows accept a drop).
pub const fn control_takes_modulation(kind: &WidgetKind, spec: &ParamSpec) -> bool {
    kind.takes_modulation() && spec.takes_modulation()
}

impl ModuleDescriptor {
    /// True when dropping an output on `widget` on the tile makes a modulation
    /// assignment: every parameter it binds takes one with its kind
    /// ([`control_takes_modulation`]). An XY pad or a range takes one only when
    /// both of its parameters do, so the order of the descriptor's parameters
    /// never decides. The canvas asks this through the app.
    pub fn widget_takes_modulation(&self, widget: &Widget) -> bool {
        let mut bound = self.params.iter().filter(|spec| widget.binds(spec.name)).peekable();
        bound.peek().is_some() && bound.all(|spec| control_takes_modulation(&widget.kind, spec))
    }

    /// True when a drop on `spec`'s inspector row, or a pick in the matrix's
    /// Add list, makes a modulation assignment: a parameter modulation can
    /// target, and either no widget on the tile binds it, or at least one
    /// that binds it takes a drop with it ([`control_takes_modulation`]). So a
    /// parameter shown only as a button takes none, and one not on the tile
    /// takes one.
    pub fn param_takes_modulation(&self, spec: &ParamSpec) -> bool {
        let mut bound = self.panel.widgets.iter().filter(|w| w.binds(spec.name)).peekable();
        spec.takes_modulation() && (bound.peek().is_none() || bound.any(|w| control_takes_modulation(&w.kind, spec)))
    }

    /// Width and height of `widget` in grid units ([`WidgetKind::size`]).
    pub fn widget_size(&self, widget: &Widget) -> (u8, u8) {
        let choices = self
            .param_index(widget.bind)
            .map_or(0, |index| self.params[index].options.choices.len());
        let (width, height) = widget.kind.size(choices);
        let height = if widget.beside_knobs { KNOB_ROWS } else { height };
        // A step grid that scrolls has a row under its lanes for the
        // scrollbar, as tall as a lane, so its arrows are a 24 px target.
        let bar = if self.grid_scrolls(widget) { BAR_UNITS } else { 0 };
        let height = height.saturating_add(bar);
        (widget.width.unwrap_or(width), height)
    }

    /// True when `widget` shows for these parameter values: a control while
    /// its parameter does, and a display under its own condition. Parameter
    /// values that are missing count as the defaults.
    pub fn is_widget_shown(&self, widget: &Widget, values: &[f32]) -> bool {
        if widget.is_control() {
            return self.param_index(widget.bind).is_none_or(|i| self.is_shown(i, values));
        }
        let Some(when) = widget.shown_when else {
            return true;
        };
        let Some(mode) = self.param_index(when.param) else {
            return true;
        };
        let value = self.effective_value(mode, values);
        let choice = (value - self.params[mode].min).round();
        when.choices.iter().any(|&c| c as f32 == choice)
    }

    /// The condition under which `widget` shows: its parameter's
    /// `shown_when` for a control, and its own for a display. `None` shows
    /// always.
    pub fn widget_condition(&self, widget: &Widget) -> Option<ShownWhen> {
        if widget.is_control() {
            self.param_index(widget.bind)
                .and_then(|index| self.params[index].options.shown_when)
        } else {
            widget.shown_when
        }
    }

    /// True when `a` and `b` never show together, so they may share a place
    /// on the panel (panels.md, A shared place): both show only under
    /// choices of one parameter, and no choice shows both.
    pub fn never_shown_together(&self, a: &Widget, b: &Widget) -> bool {
        match (self.widget_condition(a), self.widget_condition(b)) {
            (Some(a), Some(b)) => a.param == b.param && !a.choices.iter().any(|c| b.choices.contains(c)),
            _ => false,
        }
    }

    /// The face on this module's panel, with its widget index, if it has one
    /// (module-faces.md, A face as a panel widget: the descriptor names its
    /// face in its panel, so there is no second field to keep in step).
    pub fn face(&self) -> Option<(usize, &'static FaceSpec)> {
        self.panel
            .widgets
            .iter()
            .enumerate()
            .find_map(|(index, widget)| widget.face_spec().map(|face| (index, face)))
    }

    /// The display value a meter shows, or `None` for any other widget and for
    /// a meter on an output.
    pub fn meter_display(&self, widget: &Widget) -> Option<&DisplaySpec> {
        if widget.kind != WidgetKind::Meter || self.outputs.iter().any(|port| port.name == widget.bind) {
            return None;
        }
        self.displays.iter().find(|display| display.name == widget.bind)
    }

    /// The parameter a control widget writes and shows, given the module's
    /// parameter values. A button in momentary mode uses its `hold`; every
    /// other control uses its `bind`. `None` if a name is missing or the
    /// widget is not a control. Spec: `docs/design/clock.md`, Button details.
    pub fn control_param(&self, widget: &Widget, params: &[f32]) -> Option<usize> {
        if !widget.is_control() {
            return None;
        }
        if let WidgetKind::Button { hold, .. } = widget.kind
            && self.button_mode(widget, params)? == ButtonMode::Momentary
        {
            return self.param_index(hold);
        }
        self.param_index(widget.bind)
    }

    /// How a button widget answers a gesture, from its mode parameter. A
    /// button with no mode parameter ([`Widget::momentary`]) is always
    /// momentary. `None` for another widget or a missing name.
    pub fn button_mode(&self, widget: &Widget, params: &[f32]) -> Option<ButtonMode> {
        let WidgetKind::Button { mode, .. } = widget.kind else {
            return None;
        };
        self.button_mode_for(mode, params)
    }

    /// Reads the mode of a resolved button, including a fixed momentary button.
    pub fn button_mode_for(&self, mode: &str, params: &[f32]) -> Option<ButtonMode> {
        if mode.is_empty() {
            return Some(ButtonMode::Momentary);
        }
        let value = params.get(self.param_index(mode)?).copied()?;
        Some(ButtonMode::from_value(value))
    }

    /// Checks the display values, the choice names, the ranges, and the panel: every widget binds to
    /// something this module has, fits its binding, lies inside the panel,
    /// and overlaps no widget it can show with. The registry runs this check.
    pub fn check_panel(&self) -> Result<(), String> {
        if self.displays.len() > MAX_DISPLAYS {
            return Err(format!("more than {MAX_DISPLAYS} display values"));
        }
        for param in self.params {
            param.check_choices()?;
            if let Some(DbSpan::PerChoice { param: by, spans }) = param.options.db_span {
                let choice = self.param_index(by).map(|i| &self.params[i]);
                let Some(choice) = choice.filter(|choice| !choice.options.choices.is_empty()) else {
                    return Err(format!(
                        "parameter `{}`: reads in dB by `{by}`, which is not a choice of this module",
                        param.name
                    ));
                };
                if spans.len() != choice.options.choices.len() {
                    return Err(format!(
                        "parameter `{}`: reads in dB by `{by}`, with {} spans for {} choices",
                        param.name,
                        spans.len(),
                        choice.options.choices.len()
                    ));
                }
            }
            if let Some(filter) = param.options.count_choices {
                if filter.split == 0 || filter.split >= param.options.choices.len() {
                    return Err(format!(
                        "parameter `{}`: count choice split must leave both lists nonempty",
                        param.name
                    ));
                }
                let count = self.param_index(filter.param).map(|i| &self.params[i]);
                if !count.is_some_and(|count| count.options.integer && count.min >= 1.0 && count.max > 1.0) {
                    return Err(format!(
                        "parameter `{}`: count choices need an integer count starting at 1 or above",
                        param.name
                    ));
                }
            }
            param.check_ranges()?;
            if let Some(when) = param.options.shown_when {
                let problem = |text: &str| {
                    Err(format!(
                        "parameter `{}`: shown when `{}`: {text}",
                        param.name, when.param
                    ))
                };
                let Some(mode) = self.param_index(when.param).map(|i| &self.params[i]) else {
                    return problem("no such parameter");
                };
                // Choice names, or an on and off switch (0 or 1).
                let count = if mode.options.choices.is_empty() {
                    if mode.options.integer && mode.min == 0.0 && mode.max == 1.0 {
                        2
                    } else {
                        0
                    }
                } else {
                    mode.options.choices.len()
                };
                if count == 0 {
                    return problem("needs a parameter with choice names, or a whole number from 0 to 1");
                }
                if when.choices.is_empty() || when.choices.iter().any(|&c| c as usize >= count) {
                    return problem("names a choice the parameter does not have");
                }
            }
            if let Some(unplugged) = param.options.unplugged {
                let problem = |text: &str| {
                    Err(format!(
                        "parameter `{}`: unplugged `{}`: {text}",
                        param.name, unplugged.input
                    ))
                };
                if self.input_index(unplugged.input).is_none() {
                    return problem("no such input");
                }
                // A mode gives one entry per choice (ADR-0066); a
                // parameter with no choices sets the source, and says it
                // in one entry (ADR-0078).
                if param.options.choices.is_empty() {
                    if unplugged.plays.len() != 1 || unplugged.plays[0].trim().is_empty() {
                        return problem("a parameter with no choice names needs one entry, not empty");
                    }
                } else if param.options.choices.len() != unplugged.plays.len() {
                    return problem("needs one entry for each choice name");
                }
                if unplugged.cabled.trim().is_empty() {
                    return problem("needs words for what a cable does");
                }
                if let Some(name) = unplugged
                    .unused
                    .iter()
                    .find(|&&name| self.input_index(name).is_none() && self.param_index(name).is_none())
                {
                    return Err(format!(
                        "parameter `{}`: unplugged `{}`: no input or parameter `{name}`",
                        param.name, unplugged.input
                    ));
                }
                // A name the module uses for both an input and a parameter
                // (Transport's `run`) would mark both "Not used", so it is
                // refused rather than guessed.
                if let Some(name) = unplugged
                    .unused
                    .iter()
                    .find(|&&name| self.input_index(name).is_some() && self.param_index(name).is_some())
                {
                    return Err(format!(
                        "parameter `{}`: unplugged `{}`: `{name}` is both an input and a parameter",
                        param.name, unplugged.input
                    ));
                }
                if self
                    .params
                    .iter()
                    .filter(|p| p.options.unplugged.is_some_and(|u| u.input == unplugged.input))
                    .count()
                    > 1
                {
                    return problem("another parameter already says what this input plays");
                }
            }
        }
        for param in self.params {
            if let Some(step) = param.options.key_step
                && (step <= 0.0
                    || param.options.integer
                    || param.options.mapping != ParamMapping::Linear
                    || !param.options.ranges.is_empty())
            {
                return Err(format!(
                    "parameter `{}`: a key step needs a linear parameter that is not a whole number and offers no control ranges, and a size above 0",
                    param.name
                ));
            }
        }
        let panel = &self.panel;
        for (i, widget) in panel.widgets.iter().enumerate() {
            let name = |problem: &str| match widget.kind {
                // A face binds no name, and its kind's debug text holds the
                // whole spec, so it is named by what it is.
                WidgetKind::Face { face, .. } => format!("panel widget `face` ({}): {problem}", face.kind.words()),
                WidgetKind::Grid { .. } => format!("panel widget `{}` (step grid): {problem}", widget.bind),
                WidgetKind::Curve { .. } => format!("panel widget `{}` (curve): {problem}", widget.bind),
                WidgetKind::GridShow => format!("panel widget `{}` (attribute picker): {problem}", widget.bind),
                WidgetKind::ChordField { field } => {
                    format!("panel widget `{}` ({} list): {problem}", widget.bind, field.word())
                }
                _ => format!("panel widget `{}` ({:?}): {problem}", widget.bind, widget.kind),
            };
            if let Some(when) = widget.shown_when {
                if widget.is_control() {
                    return Err(name("a control follows its parameter's condition, not its own"));
                }
                let Some(mode) = self.param_index(when.param).map(|i| &self.params[i]) else {
                    return Err(name("shown when a parameter this module does not have"));
                };
                let count = mode.options.choices.len();
                if count == 0 || when.choices.is_empty() || when.choices.iter().any(|&c| c as usize >= count) {
                    return Err(name("shown when a choice the parameter does not have"));
                }
            }
            if widget.is_control() {
                let Some(index) = self.param_index(widget.bind) else {
                    return Err(name("no such parameter"));
                };
                // Copied before `param` is borrowed: a button names a second
                // parameter, and the two borrows cannot overlap.
                let gate = |p: &ParamSpec| p.options.integer && p.min == 0.0 && p.max == 1.0;
                if let WidgetKind::Button { mode, hold } = widget.kind
                    && mode.is_empty()
                {
                    // Always momentary: one parameter, the hold.
                    if hold != widget.bind {
                        return Err(name("a button without a mode must hold its own parameter"));
                    }
                } else if let WidgetKind::Button { mode, hold } = widget.kind {
                    if mode == widget.bind || mode == hold {
                        return Err(name("mode must be a different parameter"));
                    }
                    if hold == widget.bind {
                        return Err(name("hold must be a different parameter"));
                    }
                    let Some(mode_index) = self.param_index(mode) else {
                        return Err(name("no such mode parameter"));
                    };
                    if !gate(&self.params[mode_index]) {
                        return Err(name("mode must be a whole-number parameter from 0 to 1"));
                    }
                    let Some(hold_index) = self.param_index(hold) else {
                        return Err(name("no such hold parameter"));
                    };
                    if !gate(&self.params[hold_index]) {
                        return Err(name("hold must be a whole-number parameter from 0 to 1"));
                    }
                }
                let param = &self.params[index];
                let integer = param.options.integer;
                if let Some(second) = widget.second() {
                    let Some(other) = self.params.iter().find(|p| p.name == second) else {
                        return Err(name("no such second parameter"));
                    };
                    if second == widget.bind {
                        return Err(name("a widget with two values needs two different parameters"));
                    }
                    if widget.caption.is_none_or(|caption| caption.trim().is_empty()) {
                        return Err(name("a widget with two values needs its own caption"));
                    }
                    if param.options.shown_when != other.options.shown_when {
                        return Err(name("its two parameters must be shown for the same choices"));
                    }
                    // Its arrows move by a share of the track, which would skip
                    // whole numbers or never reach the next one.
                    if param.options.integer || other.options.integer {
                        return Err(name("a widget with two values cannot bind a whole-number parameter"));
                    }
                    // Both handles sit on one track, so one position must mean
                    // one value for both (panel-widgets.md, Range).
                    if matches!(widget.kind, WidgetKind::Range { .. })
                        && (param.min != other.min
                            || param.max != other.max
                            || param.options.mapping != other.options.mapping
                            || param.options.ranges != other.options.ranges
                            || param.options.default_range != other.options.default_range)
                    {
                        return Err(name(
                            "its two parameters must have the same range, mapping, and control ranges",
                        ));
                    }
                }
                match widget.kind {
                    WidgetKind::Toggle if !(integer && param.min == 0.0 && param.max == 1.0) => {
                        return Err(name("a toggle needs a whole-number parameter from 0 to 1"));
                    }
                    WidgetKind::Radio if !integer || param.options.choices.is_empty() => {
                        return Err(name("radio buttons need a whole-number parameter with choice names"));
                    }
                    WidgetKind::Segmented { width }
                        if !integer || !(2..=5).contains(&param.options.choices.len()) || width == 0 =>
                    {
                        return Err(name(
                            "a segmented control needs a width and 2 to 5 named whole-number choices",
                        ));
                    }
                    WidgetKind::Select if !integer || !(1..=MAX_SELECT_VALUES).contains(&param.value_count()) => {
                        return Err(name(
                            "a select list needs a whole-number parameter with 1 to 128 values",
                        ));
                    }
                    WidgetKind::Button { .. } if !(integer && param.min == 0.0 && param.max == 1.0) => {
                        return Err(name("a button needs a whole-number parameter from 0 to 1"));
                    }
                    _ => {}
                }
            } else if let WidgetKind::Face { face, width, height } = widget.kind {
                if width == 0 || height == 0 {
                    return Err(name("a face needs a width and a height"));
                }
                self.check_face(i, face).map_err(|problem| name(&problem))?;
            } else if let WidgetKind::Grid { spec } = widget.kind {
                self.check_grid(i, spec).map_err(name)?;
            } else if let WidgetKind::Curve { spec } = widget.kind {
                self.check_curve(i, spec).map_err(name)?;
            } else if let WidgetKind::GridShow = widget.kind {
                self.check_grid_show(i).map_err(name)?;
            } else if let WidgetKind::ChordField { field } = widget.kind {
                self.check_chord_field(i, field).map_err(name)?;
            } else if let WidgetKind::Readout { width, text } = widget.kind {
                let Some(display) = self.displays.iter().find(|display| display.name == widget.bind) else {
                    return Err(name("a readout needs a display value"));
                };
                // Reading a trigger takes it, so only the watcher may.
                if display.kind == DisplayKind::Trigger {
                    return Err(name("a readout cannot show a trigger, because reading one takes it"));
                }
                // Text a module forms itself may join several values, so it
                // may take a wider box (panel-widgets.md, Readout).
                let wide = text.is_some() && width == 12;
                if width != 3 && width != 6 && !wide {
                    return Err(name("a readout is 3 or 6 grid units wide, or 12 with its own text"));
                }
            } else if self.meter_display(widget).is_some() {
                // A meter on a display value (panel-widgets.md).
            } else if widget.shows_output() || matches!(widget.kind, WidgetKind::Shape { .. }) {
                if !self.outputs.iter().any(|port| port.name == widget.bind) {
                    return Err(name("no such output"));
                }
                if let WidgetKind::XyScope { y } = widget.kind
                    && (y == widget.bind || !self.outputs.iter().any(|port| port.name == y))
                {
                    return Err(name("an XY scope binds two different outputs of its own module"));
                }
                if let WidgetKind::Shape { width, label, .. } = widget.kind
                    && (width == 0 || label.trim().is_empty())
                {
                    return Err(name("a shape needs a width and a caption"));
                }
            } else if self.display_index(widget.bind).is_none() {
                return Err(name("no such display value"));
            }
            if let Some(width) = widget.width {
                if !matches!(
                    widget.kind,
                    WidgetKind::Number
                        | WidgetKind::Select
                        | WidgetKind::ChordField { .. }
                        | WidgetKind::Fader { vertical: true }
                ) {
                    return Err(name(
                        "only a number, a select list, or a vertical fader can be given a width",
                    ));
                }
                if width < widget.kind.size(0).0 {
                    return Err(name("a given width is at least its kind's own width"));
                }
            }
            if widget.beside_knobs && !matches!(widget.kind, WidgetKind::Toggle | WidgetKind::Light) {
                return Err(name("only a toggle or a light can stand beside knobs"));
            }
            let (w, h) = self.widget_size(widget);
            if u16::from(widget.x) + u16::from(w) > u16::from(panel.width)
                || u16::from(widget.y) + u16::from(h) > u16::from(panel.height)
            {
                return Err(name("outside the panel"));
            }
            for other in &panel.widgets[..i] {
                let (ow, oh) = self.widget_size(other);
                let (x, y, w, h) = (u16::from(widget.x), u16::from(widget.y), u16::from(w), u16::from(h));
                let (ox, oy, ow, oh) = (u16::from(other.x), u16::from(other.y), u16::from(ow), u16::from(oh));
                let apart = x >= ox + ow || ox >= x + w || y >= oy + oh || oy >= y + h;
                if !apart && !self.never_shown_together(widget, other) {
                    let other = if other.face_spec().is_some() {
                        "face"
                    } else {
                        other.bind
                    };
                    return Err(name(&format!("overlaps `{other}`")));
                }
            }
        }
        Ok(())
    }

    /// Checks the face at widget `index` (module-faces.md, A face as a panel
    /// widget, The registry checks it): one face per panel, handles on the
    /// module's own mapped one-number parameters, each with a twin, reads
    /// among the module's display values, the archetype's own rules, and no
    /// control above it.
    fn check_face(&self, index: usize, face: &FaceSpec) -> Result<(), String> {
        let widgets = self.panel.widgets;
        if widgets[..index].iter().any(|w| w.face_spec().is_some()) {
            return Err("a panel holds at most one face".to_string());
        }
        // A face that places each choice may have a handle on a choice
        // (module-faces.md, A choice as a handle's twin).
        let places_choices = matches!(
            face.draws,
            FaceDraw::Taps {
                choice_place: Some(_),
                ..
            }
        );
        let mut seen: Vec<&str> = Vec::new();
        for param in face.handle_params() {
            let Some(spec) = self.param_index(param).map(|i| &self.params[i]) else {
                return Err(format!("handle on `{param}`: no such parameter"));
            };
            let choice = !spec.options.choices.is_empty();
            if choice && !places_choices {
                return Err(format!(
                    "handle on `{param}`: a choice needs a face that gives each choice a place"
                ));
            }
            if spec.options.integer && !choice {
                return Err(format!(
                    "handle on `{param}`: a handle needs a mapped number, not a whole number"
                ));
            }
            if seen.contains(&param) {
                return Err(format!("handle on `{param}`: a parameter is on two axes"));
            }
            seen.push(param);
            // A choice's twin is its select, so the keys step through the
            // same names the face places (module-faces.md, A choice as a
            // handle's twin).
            if choice {
                if !widgets
                    .iter()
                    .any(|w| matches!(w.kind, WidgetKind::Select) && w.bind == param)
                {
                    return Err(format!(
                        "handle on `{param}`: a choice's twin is a select bound to it on the same panel"
                    ));
                }
                // Its twin is the first widget that twins it, so a knob,
                // fader, or number on it too would take the select's place.
                if widgets
                    .iter()
                    .any(|w| !matches!(w.kind, WidgetKind::Select) && w.is_twin_of(param))
                {
                    return Err(format!(
                        "handle on `{param}`: a choice's twin is its select alone; no knob, fader, or number may be bound to it"
                    ));
                }
            } else if !widgets.iter().any(|w| w.is_twin_of(param)) {
                return Err(format!(
                    "handle on `{param}`: needs a knob twin, a knob, fader, number, or range piece bound to it on the same panel"
                ));
            }
        }
        if let Some(handle) = face.handles.iter().find(|h| h.level && h.across.is_some()) {
            return Err(format!(
                "handle on `{}`: a level handle moves up and down only, so it has no second axis",
                handle.along
            ));
        }
        // A choice snaps along the axis to its place, so it is never a
        // level handle, which moves up and down only.
        if let Some(handle) = face.handles.iter().find(|h| {
            h.level
                && self
                    .param_index(h.along)
                    .is_some_and(|i| !self.params[i].options.choices.is_empty())
        }) {
            return Err(format!(
                "handle on `{}`: a choice moves along the axis to its place, so it is never a level handle",
                handle.along
            ));
        }
        if let Some(mode) = face.mode
            && !self
                .param_index(mode)
                .is_some_and(|i| self.params[i].options.integer && !self.params[i].options.choices.is_empty())
        {
            return Err(format!("mode `{mode}`: needs a parameter with choice names"));
        }
        for read in face.reads {
            if self.display_index(read).is_none() {
                return Err(format!("reads `{read}`: no such display value"));
            }
        }
        match face.draws {
            FaceDraw::ResponseCurve { responses, .. } => {
                if responses.is_empty() {
                    return Err("a response curve names at least one response".to_string());
                }
                if let Some(missing) = responses.iter().find(|r| !self.outputs.iter().any(|p| p.name == **r)) {
                    return Err(format!("response `{missing}`: no such output"));
                }
            }
            FaceDraw::Measured { output } => {
                if !self.outputs.iter().any(|p| p.name == output) {
                    return Err(format!("measures `{output}`: no such output"));
                }
            }
            FaceDraw::NumberLine { form } => {
                if let Some(missing) = form
                    .inputs()
                    .into_iter()
                    .find(|i| !self.inputs.iter().any(|p| p.name == *i))
                {
                    return Err(format!("draws input `{missing}`: no such input"));
                }
                if !self.outputs.iter().any(|p| p.name == form.output()) {
                    return Err(format!("draws output `{}`: no such output", form.output()));
                }
                if let Some(handle) = face.handles.iter().find(|h| h.across.is_some()) {
                    return Err(format!(
                        "handle on `{}`: a number line's handles have one axis",
                        handle.along
                    ));
                }
            }
            FaceDraw::Taps { axis, choice_place, .. } => {
                if !(axis[0].is_finite() && axis[1].is_finite() && 0.0 < axis[0] && axis[0] < axis[1]) {
                    return Err(format!("time axis {axis:?}: needs two positive ends, low then high"));
                }
                if !face.reads.contains(&"time_now") {
                    return Err("a taps face reads `time_now`, the time its band runs to".to_string());
                }
                for handle in face.handles {
                    let spec = self.param_index(handle.along).map(|i| &self.params[i]);
                    let in_seconds = spec.is_some_and(|s| s.unit == "s");
                    let choice = spec.is_some_and(|s| !s.options.choices.is_empty());
                    if handle.across.is_some() {
                        return Err(format!(
                            "handle on `{}`: a taps face's handles have one axis",
                            handle.along
                        ));
                    }
                    if !(handle.level || in_seconds || choice) {
                        return Err(format!(
                            "handle on `{}`: a taps face's handle runs along a time in seconds, a placed choice, or a level",
                            handle.along
                        ));
                    }
                }
                if choice_place.is_some()
                    && !face.handles.iter().any(|h| {
                        self.param_index(h.along)
                            .is_some_and(|i| !self.params[i].options.choices.is_empty())
                    })
                {
                    return Err("places choices, but no handle is on a choice".to_string());
                }
            }
            FaceDraw::PhaseRing { form } => {
                if let Some(input) = form.input().filter(|i| !self.inputs.iter().any(|p| p.name == *i)) {
                    return Err(format!("ring on input `{input}`: no such input"));
                }
                if let Some(output) = form.output().filter(|o| !self.outputs.iter().any(|p| p.name == *o)) {
                    return Err(format!("ring on output `{output}`: no such output"));
                }
                if let Some(gate) = form.running().filter(|g| !self.outputs.iter().any(|p| p.name == *g)) {
                    return Err(format!("ring that runs with `{gate}`: no such output"));
                }
                if let Some(handle) = face.handles.iter().find(|h| h.across.is_some()) {
                    return Err(format!(
                        "handle on `{}`: a phase ring's handles have one axis",
                        handle.along
                    ));
                }
            }
        }
        if face.kind == FaceKind::ResponseCurve {
            for handle in face.handles {
                let hz = self
                    .param_index(handle.along)
                    .is_some_and(|i| self.params[i].unit == "Hz");
                if !hz {
                    return Err(format!(
                        "handle on `{}`: a response curve's handle runs along a frequency in Hz",
                        handle.along
                    ));
                }
            }
        }
        let face_widget = &widgets[index];
        let bottom = u16::from(face_widget.y) + u16::from(self.widget_size(face_widget).1);
        if let Some(above) = widgets.iter().find(|w| w.is_control() && u16::from(w.y) < bottom) {
            return Err(format!(
                "control `{}` sits above or beside the face; a tile reads header, ports, face, controls",
                above.bind
            ));
        }
        Ok(())
    }

    /// The parameter that shares its selected control range with parameter
    /// `index`: the other one on a range widget (control-ranges.md, Ranges on
    /// a range widget).
    pub fn range_partner(&self, index: usize) -> Option<usize> {
        let name = self.params.get(index)?.name;
        self.panel.widgets.iter().find_map(|w| match w.kind {
            WidgetKind::Range { high, .. } if w.bind == name => self.param_index(high),
            WidgetKind::Range { high, .. } if high == name => self.param_index(w.bind),
            _ => None,
        })
    }
}

impl Widget {
    /// True for a widget that is a knob twin of `param`: a knob, fader,
    /// number, or select bound to it, or one piece of a range
    /// (module-faces.md, rule 1).
    pub fn is_twin_of(&self, param: &str) -> bool {
        match self.kind {
            // A select twins a handle on a choice, which only a face that
            // places each choice may have (module-faces.md, A choice as a
            // handle's twin).
            WidgetKind::Knob | WidgetKind::Fader { .. } | WidgetKind::Number | WidgetKind::Select => self.bind == param,
            WidgetKind::Range { .. } => self.binds(param),
            _ => false,
        }
    }

    /// True when `param` is a range's second piece, its high value, which
    /// a handle on it moves as that piece.
    pub fn is_second_piece(&self, param: &str) -> bool {
        matches!(self.kind, WidgetKind::Range { high, .. } if high == param)
    }
}

#[cfg(test)]
mod tests;
