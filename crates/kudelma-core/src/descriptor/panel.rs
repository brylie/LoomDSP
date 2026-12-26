//! Panels: the widgets on a module tile and the checks that keep them valid.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: checks and reads a descriptor's own panel and face data (ADR-0080)"
)]

use super::{
    DbSpan, DisplayKind, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, MAX_DISPLAYS, ModuleDescriptor,
    ParamMapping, ParamSpec, ShownWhen,
};

mod cases;
mod closing;
mod crossings;
mod curve;
mod driven;
mod face_draws;
mod gates;
mod grid;
mod half;
mod input_labels;
mod text;
mod twins;
use cases::check_cases;
pub use closing::{PanelSpan, closed_lines};
pub use crossings::{Crossing, CrossingSpec, Turns};
pub use curve::{CURVE_MIN, CURVE_SNAP, CurveSnap, CurveWidget};
pub use driven::DrivenBy;
pub use grid::{
    BAR_UNITS, CELL_UNITS, ChordField, GridLane, GridLayout, GridSpec, GridUnit, MAX_ACROSS, MAX_BARS, MAX_RING_LANES,
    MAX_RING_STEPS, SoundingLevel,
};
pub use text::{PanelRead, PanelStatus, PanelText, StatusLine};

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
    /// Static text on the panel, such as the row and column headings of a
    /// grid of controls (panel-widgets.md, Label). Set with
    /// [`Panel::labels`].
    pub labels: &'static [LabelSpec],
    /// True when the panel starts under the input rows, in the room left
    /// of the output column, rather than under every port row: for a
    /// module whose outputs outnumber its inputs, so its tile has no empty
    /// block beside the outputs. Ports never move (panels.md, Beside the
    /// ports). Set with [`Panel::beside_ports`].
    pub beside_ports: bool,
    /// The outputs in bands, one for each row of the panel, or `None` for a
    /// plain column. Set with [`Panel::banded`].
    pub bands: Option<OutputBands>,
    /// The rows whose widgets stand half a grid unit right of their column,
    /// so a row can centre. Set with [`Panel::half_right`].
    pub half_right: &'static [u8],
}

/// What an output in a band is, as a symbol in place of its name
/// (panel-widgets.md, Output bands).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortSymbol {
    /// A step that goes up and down again.
    Gate,
    /// Three bars of different heights.
    Value,
    /// A wedge, as a written accent.
    Accent,
}

/// Repeated outputs as bands: each row of the panel has one sunk band of
/// outputs, and a dotted thread leads from the row to it, so the outputs
/// need no number (panels.md, Beside the ports).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputBands {
    /// What each output of a band is, from the top: the same in each band.
    pub symbols: &'static [PortSymbol],
    /// The middle of each row, in grid units from the top of the panel.
    /// The bands stand centred on the middle of them all.
    pub rows: &'static [u8],
    /// The column the threads start at, the right end of the rows.
    pub from: u8,
}

/// Static text on a module's panel: one line, in the caption's size, that
/// names what is beside it. It binds nothing, takes no focus, and is read
/// as plain text (panel-widgets.md, Label).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LabelSpec {
    /// Column of its left end.
    pub x: u8,
    /// Its row.
    pub y: u8,
    /// Its room, in grid units. Text that does not fit is cut with "…".
    pub width: u8,
    /// What it says.
    pub text: &'static str,
}

/// A picture of what a value changes, as two lines in a box from 0 to 1
/// across and up: `rest` in the text colour, and `lit`, the part the value
/// shapes, in the value colour (panel-widgets.md, Symbol over a value).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Symbol {
    /// The points of the whole shape.
    pub rest: &'static [[f32; 2]],
    /// The points of the part the value changes.
    pub lit: &'static [[f32; 2]],
}

impl LabelSpec {
    /// A label of `text` at column `x`, row `y`, `width` units wide.
    pub const fn new(x: u8, y: u8, width: u8, text: &'static str) -> Self {
        Self { x, y, width, text }
    }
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
            labels: &[],
            beside_ports: false,
            bands: None,
            half_right: &[],
        }
    }

    /// The same panel, with static text on it.
    pub const fn labels(mut self, labels: &'static [LabelSpec]) -> Self {
        self.labels = labels;
        self
    }

    /// The same panel, started under the input rows beside the output
    /// column (panels.md, Beside the ports). The registry refuses it on a
    /// module whose outputs do not outnumber its inputs.
    pub const fn beside_ports(mut self) -> Self {
        self.beside_ports = true;
        self
    }

    /// The same panel beside the ports, with the outputs in bands.
    pub const fn banded(mut self, bands: OutputBands) -> Self {
        self.beside_ports = true;
        self.bands = Some(bands);
        self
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
            && self.labels == other.labels
            && self.spoken.is_some() == other.spoken.is_some()
            && self.beside_ports == other.beside_ports
            && self.bands == other.bands
            && self.half_right == other.half_right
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
    /// How tall it is, in grid units, when it is not its kind's own height.
    /// Set with [`Widget::high`].
    pub height: Option<u8>,
    /// The letter on a toggle drawn as a button, such as "M" for mute. Set
    /// with [`Widget::lettered`].
    pub letter: Option<&'static str>,
    /// Whether it stands level with a step grid's row of cells: its box
    /// alone, as tall as the row, with no caption (panels.md, Level with a
    /// grid's rows). Set with [`Widget::level_with_cells`].
    pub level: bool,
    /// The mark drawn between this box and the box just to its right, whose
    /// caption this one's spans: "Time" over a beats number and a beat unit
    /// list, with "/" between them, read as a musician says "4 / 4"
    /// (panel-widgets.md, Joined boxes). The box to its right shows no
    /// caption of its own. Set with [`Widget::joined`].
    pub joined: Option<&'static str>,
    /// The port whose row this widget stands on, in place of its own grid
    /// place: a number (panels.md, Beside an input), a lamp, or a meter
    /// (module-faces.md). Set with [`Widget::beside`] or [`Widget::port_meter`].
    pub beside: Option<&'static str>,
    /// The input that decides over this toggle while a cable is in it, and
    /// the display value of the state it sets. Set with
    /// [`Widget::driven_by`].
    pub driven: Option<DrivenBy>,
}

/// The shortest window an XY scope's trail shows, in seconds: the default
/// window, so a fast rate never shows less than a scope with no trail.
pub const XY_SHORTEST_TRAIL: f32 = 0.02;

/// The longest window an XY scope's trail shows, in seconds, so a very slow
/// rate cannot ask for minutes (panel-widgets.md, XY scope).
pub const XY_LONGEST_TRAIL: f32 = 60.0;

/// An XY scope's window as a count of cycles of a rate parameter
/// ([`Widget::trail_cycles`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XyTrail {
    /// The parameter that holds the rate, in Hz.
    pub rate: &'static str,
    /// How many cycles of it the window holds.
    pub cycles: u16,
}

impl XyTrail {
    /// The window in seconds at `hz`, held from [`XY_SHORTEST_TRAIL`] to
    /// [`XY_LONGEST_TRAIL`]. A rate that is not a positive number gives the
    /// longest window.
    pub fn seconds(self, hz: f32) -> f32 {
        let seconds = f32::from(self.cycles) / hz;
        if seconds.is_nan() || hz <= 0.0 {
            return XY_LONGEST_TRAIL;
        }
        seconds.clamp(XY_SHORTEST_TRAIL, XY_LONGEST_TRAIL)
    }
}

/// How many keys a Keys widget has: one octave, C to B (panel-widgets.md,
/// Keys).
pub const KEYS_IN_WIDGET: usize = 12;

impl Widget {
    /// This widget, `width` grid units wide: a number, a select list, or a
    /// vertical fader as wide as what it lines up with, or an XY pad as wide
    /// as its tile, which then stays square (panels.md, A given size).
    pub const fn wide(mut self, width: u8) -> Self {
        self.width = Some(width);
        self
    }

    /// This widget, `height` grid units tall: a display larger than its
    /// kind's own size, or a readout without a name (panels.md, A given
    /// size).
    pub const fn high(mut self, height: u8) -> Self {
        self.height = Some(height);
        self
    }

    /// This toggle, as a button with `letter` on it, such as a mixer's M,
    /// for what a player presses while the music plays: raised when off,
    /// pressed in and lit when on. Its name stays in its hover text and for
    /// a screen reader (panel-widgets.md, Two-state button). The registry
    /// refuses it on another kind.
    pub const fn lettered(mut self, letter: &'static str) -> Self {
        self.letter = Some(letter);
        self
    }

    /// This light, beside output `port`'s jack: one lamp cell there, in
    /// place of its own grid place, so it takes no room on the panel. It
    /// keeps a light's rules and can still be exposed. The registry
    /// refuses it on another kind, beside a port that is not an output, or
    /// beside one a lamp column covers (module-faces.md, The lamp column).
    ///
    /// Or this number, in the port row of input `port`, on the outputs'
    /// side, with its name to its left. The registry refuses it in a row
    /// that has an output (panels.md, Beside an input).
    pub const fn beside(mut self, port: &'static str) -> Self {
        self.beside = Some(port);
        self
    }

    /// This number or select list, level with a step grid's row of cells:
    /// it is its box alone, as tall as the row, with no caption row. A
    /// label heads the column of such boxes, and its accessible name stays
    /// its parameter's label (panels.md, Level with a grid's rows). The registry refuses it on another kind.
    pub const fn level_with_cells(mut self) -> Self {
        self.level = true;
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
            WidgetKind::XyPad { y, .. } => Some(y),
            WidgetKind::Range { high, .. } => Some(high),
            _ => None,
        }
    }

    /// True if this widget shows the item named `name`, as either of its
    /// parameters. A button's `mode` and `hold` do not count, because the
    /// button does not show them. A face binds nothing, the empty name
    /// included. Nor do rule squares: they flip the bits of a parameter whose
    /// control is the number beside them. A step grid binds a data slot, not a parameter: ask
    /// [`Widget::data_slot`] for it.
    pub fn binds(&self, name: &str) -> bool {
        if self.face_spec().is_some()
            || self.data_slot().is_some()
            || self.serves_grid().is_some()
            || matches!(self.kind, WidgetKind::Keys { .. } | WidgetKind::Cases)
        {
            return false;
        }
        if let Some(spec) = self.crossing_spec() {
            return spec.params().any(|param| param == name);
        }
        self.bind == name || self.second() == Some(name)
    }

    /// The parameter names of a control: one, two on an XY pad and a range,
    /// or every level and mute of a crossing grid.
    /// A button's `mode` and `hold` are left out, as in [`Widget::binds`].
    pub fn params(&self) -> impl Iterator<Item = &'static str> + use<> {
        let crossings = self.crossing_spec().into_iter().flat_map(CrossingSpec::params);
        let first = (self.is_control() && self.crossing_spec().is_none()).then_some(self.bind);
        first.into_iter().chain(self.second()).chain(crossings)
    }

    /// The same widget with its own tile caption (principle 10).
    pub const fn captioned(mut self, caption: &'static str) -> Self {
        self.caption = Some(caption);
        self
    }

    /// The same box joined to the box just to its right by `mark`: its
    /// caption spans both, and `mark` stands between them
    /// (panel-widgets.md, Joined boxes).
    pub const fn joined(mut self, mark: &'static str) -> Self {
        self.joined = Some(mark);
        self
    }

    /// The same display widget, shown only while the choice parameter `param`
    /// holds one of `choices`, counted from 0. Its columns close up when it
    /// hides, so the panel gets narrower (panel-widgets.md, Level history).
    /// The registry refuses it on a control, which follows its parameter's
    /// `shown_when`.
    pub const fn shown_when(mut self, param: &'static str, choices: &'static [u32]) -> Self {
        self.shown_when = Some(ShownWhen::new(param, choices));
        self
    }

    /// An XY scope: output `x_output` across and output `y_output` up, from
    /// one paired probe (panel-widgets.md, XY scope).
    pub const fn xy_scope(x: u8, y: u8, x_output: &'static str, y_output: &'static str) -> Self {
        Self {
            kind: WidgetKind::XyScope {
                y: y_output,
                trail: None,
                unipolar: false,
                dots: false,
                state: false,
            },
            x,
            y,
            bind: x_output,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// An XY scope of the module's own state, not of its outputs: the points
    /// its [`Module::state_points`](crate::Module::state_points) gives, from
    /// a state probe. It binds no output, so it draws the system before
    /// anything that shapes the sound, such as band limiting or a DC
    /// blocker. Its window is the last 2048 points, at most 60 s old
    /// (panel-widgets.md, XY scope, A module's state).
    pub const fn xy_state(x: u8, y: u8) -> Self {
        Self {
            kind: WidgetKind::XyScope {
                y: "",
                trail: None,
                unipolar: false,
                dots: false,
                state: true,
            },
            x,
            y,
            bind: "",
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// This XY scope, showing the last `cycles` cycles at the rate in
    /// parameter `rate` (in Hz) in place of the default 20 ms, held from
    /// [`XY_SHORTEST_TRAIL`] to [`XY_LONGEST_TRAIL`] seconds. For a module
    /// whose picture builds up over many cycles, such as a strange attractor
    /// (panel-widgets.md, XY scope, A module's own window).
    ///
    /// # Panics
    ///
    /// At compile time, on a widget that is not an XY scope.
    pub const fn trail_cycles(mut self, rate: &'static str, cycles: u16) -> Self {
        let WidgetKind::XyScope {
            y,
            unipolar,
            dots,
            state,
            ..
        } = self.kind
        else {
            panic!("only an XY scope has a trail");
        };
        self.kind = WidgetKind::XyScope {
            y,
            trail: Some(XyTrail { rate, cycles }),
            unipolar,
            dots,
            state,
        };
        self
    }

    /// This XY scope, framing 0 to 1 on both axes in place of -1 to 1, for
    /// two outputs that never go below 0, such as a map's value before and
    /// after a step (panel-widgets.md, XY scope, A module's own window).
    ///
    /// # Panics
    ///
    /// At compile time, on a widget that is not an XY scope.
    pub const fn unipolar(mut self) -> Self {
        let WidgetKind::XyScope {
            y, trail, dots, state, ..
        } = self.kind
        else {
            panic!("only an XY scope frames 0 to 1");
        };
        self.kind = WidgetKind::XyScope {
            y,
            trail,
            unipolar: true,
            dots,
            state,
        };
        self
    }

    /// This XY scope, drawing each point as a dot and not joining them with
    /// a line: for a map, whose points are a set and not a path, so a line
    /// between them would show a shape that is not in the system
    /// (panel-widgets.md, XY scope, Dots).
    ///
    /// # Panics
    ///
    /// At compile time, on a widget that is not an XY scope.
    pub const fn dots(mut self) -> Self {
        let WidgetKind::XyScope {
            y,
            trail,
            unipolar,
            state,
            ..
        } = self.kind
        else {
            panic!("only an XY scope draws dots");
        };
        self.kind = WidgetKind::XyScope {
            y,
            trail,
            unipolar,
            dots: true,
            state,
        };
        self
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// An XY pad: `horizontal` follows the point left and right, and `vertical`
    /// up and down. Neither parameter's label names the pair, so it takes its
    /// own caption (panel-widgets.md, XY pad).
    pub const fn xy_pad(x: u8, y: u8, horizontal: &'static str, vertical: &'static str, caption: &'static str) -> Self {
        Self {
            kind: WidgetKind::XyPad {
                y: vertical,
                corners: None,
            },
            x,
            y,
            bind: horizontal,
            caption: Some(caption),
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// The XY pad with a tick in each corner for the output that corner
    /// names, top left, top right, bottom left, then bottom right, as the
    /// XY Pad's four blend outputs (panel-widgets.md, XY pad). Any other
    /// widget is left as it is.
    pub const fn corners(mut self, outputs: [&'static str; 4]) -> Self {
        if let WidgetKind::XyPad { ref mut corners, .. } = self.kind {
            *corners = Some(outputs);
        }
        self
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A vertical fader for any parameter: a track with a handle, 2 × 6 grid
    /// units (panel-widgets.md, Fader).
    pub const fn fader(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Fader {
                vertical: true,
                meters: None,
            },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// This fader with the level of input `input`, after the fader's gain,
    /// drawn inside its slot, as on a mixer strip (module-faces.md, Levels).
    /// Other widgets are returned unchanged.
    pub const fn metering(mut self, input: &'static str) -> Self {
        if let WidgetKind::Fader { vertical, .. } = self.kind {
            self.kind = WidgetKind::Fader {
                vertical,
                meters: Some(input),
            };
        }
        self
    }

    /// A horizontal fader for any parameter, 6 × 2 grid units.
    pub const fn fader_horizontal(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Fader {
                vertical: false,
                meters: None,
            },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A number shown as text, dragged like a knob, for any parameter
    /// (panel-widgets.md, Number).
    pub const fn number(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::Number { symbol: None },
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A value under a picture of what it changes, dragged as a number is
    /// (panel-widgets.md, Symbol over a value).
    pub const fn symbol(x: u8, y: u8, param: &'static str, symbol: &'static Symbol) -> Self {
        let mut widget = Self::number(x, y, param);
        widget.kind = WidgetKind::Number { symbol: Some(symbol) };
        widget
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A two-way box for a whole-number parameter with exactly two named
    /// values: a click changes to the other (panel-widgets.md, Two-way box).
    pub const fn two_way(x: u8, y: u8, param: &'static str) -> Self {
        Self {
            kind: WidgetKind::TwoWay,
            x,
            y,
            bind: param,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A ring of the cycle that display value `display` counts, from 1,
    /// out of the length that whole-number parameter `steps` sets
    /// (panel-widgets.md, Ring).
    pub const fn ring(x: u8, y: u8, display: &'static str, steps: &'static str) -> Self {
        Self {
            kind: WidgetKind::Ring { steps },
            x,
            y,
            bind: display,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A display value as text, `width` grid units wide: 3, or 6 for longer
    /// text (panel-widgets.md, Readout). The display value's range says how
    /// it is written.
    pub const fn readout(x: u8, y: u8, width: u8, display: &'static str) -> Self {
        Self {
            kind: WidgetKind::Readout {
                width,
                height: 3,
                text: None,
                empty: None,
                status: None,
                strip: false,
                lines: 0,
            },
            x,
            y,
            bind: display,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
                height: 3,
                text: Some(text),
                empty: None,
                status: None,
                strip: false,
                lines: 0,
            },
            x,
            y,
            bind: display,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// The readout with `words` in place of a value before any has arrived
    /// (a value that is not a number), drawn dim, such as Note Monitor's "No
    /// notes yet". "" leaves the box blank. A screen reader says the words
    /// too, where "--" would be read as "dash dash" (panel-widgets.md,
    /// Readout). Any other widget is left as it is.
    pub const fn empty(mut self, words: &'static str) -> Self {
        if let WidgetKind::Readout { ref mut empty, .. } = self.kind {
            *empty = Some(words);
        }
        self
    }

    /// The same readout, `rows` grid rows tall, with its text centred in
    /// the box, such as one that fills the well of a preview
    /// (panel-widgets.md, Readout). The registry refuses fewer than 2 rows.
    /// Any other widget is returned as it is.
    pub const fn tall(mut self, rows: u8) -> Self {
        if let WidgetKind::Readout { ref mut height, .. } = self.kind {
            *height = rows;
        }
        self
    }

    /// The readout with a status line under its box: a problem in the
    /// warning text style, such as a Receive's "No Send with this name", or
    /// a confirmation in muted text, such as a Send's "2 Receives"
    /// (panel-widgets.md, Readout). An empty line draws nothing. Its row is
    /// kept either way, so the tile never changes size. Another kind of
    /// widget is returned as it is.
    pub const fn with_status(self, status: PanelStatus) -> Self {
        match self.kind {
            WidgetKind::Readout {
                width,
                height,
                text,
                empty,
                strip,
                lines,
                ..
            } => Self {
                kind: WidgetKind::Readout {
                    width,
                    height,
                    text,
                    empty,
                    status: Some(status),
                    strip,
                    lines,
                },
                ..self
            },
            _ => self,
        }
    }

    /// A readout that also draws its display value, 0 to 1, as a strip
    /// along the bottom of its box: where a cycle is now (panel-widgets.md,
    /// Readout, Strip). Any other widget is returned as it is.
    #[must_use]
    pub const fn strip(mut self) -> Self {
        if let WidgetKind::Readout { ref mut strip, .. } = self.kind {
            *strip = true;
        }
        self
    }

    /// A readout whose own text is `lines` lines, split at each line break,
    /// from the left in a sunk well: words that a module shows, such as Voice
    /// Split's two (panel-widgets.md, Readout, Lines in a well). Any other
    /// widget is returned as it is.
    #[must_use]
    pub const fn in_well(mut self, count: u8) -> Self {
        if let WidgetKind::Readout { ref mut lines, .. } = self.kind {
            *lines = count;
        }
        self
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A small stereo meter in the empty half of port `port`'s row, so it
    /// takes no room on the panel (module-faces.md, The meter in a port
    /// row). On an output it shows that output's level, and on the input of
    /// an audio output module the level the module plays. The registry
    /// refuses it where the other half holds a port, and on any other input.
    pub const fn port_meter(port: &'static str) -> Self {
        let mut meter = Self::meter(0, 0, port);
        meter.beside = Some(port);
        meter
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
        }
    }

    /// A piano keyboard of one octave (panel-widgets.md, Keys). `first_key`
    /// is the hold of its C, and the next [`KEYS_IN_WIDGET`] - 1 parameters
    /// hold the other keys in pitch order; `octave` names the whole-number
    /// parameter that says which octave they play. Not a control: it binds
    /// no parameter a player learns, modulates, or exposes.
    pub const fn keys(x: u8, y: u8, first_key: &'static str, octave: &'static str) -> Self {
        Self {
            kind: WidgetKind::Keys { octave },
            x,
            y,
            bind: first_key,
            caption: None,
            shown_when: None,
            width: None,
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
                | WidgetKind::Keys { .. }
                | WidgetKind::Grid { .. }
                | WidgetKind::Curve { .. }
                | WidgetKind::GridShow
                | WidgetKind::ChordField { .. }
                | WidgetKind::Light
                | WidgetKind::Ring { .. }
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
        /// The input whose level, after this fader's gain, shows inside
        /// the fader's slot, as on a mixer strip (module-faces.md, Levels).
        /// `None` for a plain fader. Set with [`Widget::metering`].
        meters: Option<&'static str>,
    },
    /// A value shown as text, dragged like a knob, for any parameter.
    Number {
        /// A picture of what the value changes, over it, in place of its
        /// name and its box (panel-widgets.md, Symbol over a value). Set
        /// with [`Widget::symbol`].
        symbol: Option<&'static Symbol>,
    },
    /// Off or on, for a whole-number parameter from 0 to 1.
    Toggle,
    /// A compact box that opens a list of named choices.
    Select,
    /// A box like a select list's for a parameter with exactly two named
    /// choices: it shows the current one, and a click changes to the other,
    /// with no list (panel-widgets.md, Two-way box).
    TwoWay,
    /// A display value as brightness, clamped to 0 to 1.
    Light,
    /// A small ring of a cycle: a display value that counts the step
    /// playing from 1, drawn as a part of the circle out of the length
    /// that parameter `steps` sets (panel-widgets.md, Ring).
    Ring {
        /// The whole-number parameter that sets the cycle's length.
        steps: &'static str,
    },
    /// A display value as text.
    Readout {
        /// Width in panel grid units: 3, or 6 for longer text; 12 or more
        /// with its own text.
        width: u8,
        /// Height in panel grid units: 2, or more for a readout that fills a
        /// well, set with [`Widget::tall`]. The text is centred in the box.
        height: u8,
        /// The module's own text, from its display values and parameters,
        /// or `None` for the display value's range to write it.
        text: Option<PanelText>,
        /// The words it shows in place of a value before any has arrived,
        /// such as "No notes yet", drawn dim; `None` writes "--"
        /// (panel-widgets.md, Readout). Set with [`Widget::empty`].
        empty: Option<&'static str>,
        /// A status line under the box, or `None` for no such row
        /// ([`Widget::with_status`]).
        status: Option<PanelStatus>,
        /// True to draw the display value, 0 to 1, as a strip along the
        /// box's bottom edge.
        strip: bool,
        /// How many lines its own text has, one under the other in a well,
        /// or 0 for one line in no well ([`Widget::in_well`]).
        lines: u8,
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
        /// How long a history it shows, when not the default 20 ms. Set
        /// with [`Widget::trail_cycles`].
        trail: Option<XyTrail>,
        /// Whether it frames 0 to 1 on both axes, not -1 to 1. Set with
        /// [`Widget::unipolar`].
        unipolar: bool,
        /// Whether it draws each point as a dot, not a line through them.
        /// Set with [`Widget::dots`].
        dots: bool,
        /// Whether it draws the module's own state, not two outputs. Set by
        /// [`Widget::xy_state`]; then it binds no output.
        state: bool,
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
        /// The outputs named by the pad's corners, top left, top right,
        /// bottom left, and bottom right, each marked by a tick in its
        /// corner, or `None` for a pad with no corner outputs
        /// (panel-widgets.md, XY pad). Set with [`Widget::corners`].
        corners: Option<[&'static str; 4]>,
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
    /// A piano keyboard of one octave (panel-widgets.md, Keys). The widget's
    /// `bind` is the hold of its C; the holds of the other keys follow it.
    /// Not a control: [`Widget::binds`] is false for every name.
    Keys {
        /// The whole-number parameter that says which octave the keys play.
        octave: &'static str,
    },
    /// Eight squares for the eight cases of a rule, one for each bit of a
    /// whole number from 0 to 255 (panel-widgets.md, Rule squares).
    Cases,
    /// Lanes of steps on a pattern data slot (panel-widgets.md, Step grid).
    /// Not a control: the widget's `bind` is the slot, which
    /// [`Widget::data_slot`] gives, and [`Widget::binds`] is false for every
    /// name.
    Grid {
        /// The lanes it shows and how many steps it draws across.
        spec: &'static GridSpec,
    },
    /// A grid of crossings, each a level and a mute (panel-widgets.md,
    /// Crossing grid). A control: its `bind` is the first crossing's level,
    /// and [`Widget::params`] gives every level and mute.
    Crossings {
        /// Its rows, its columns, and their crossings.
        spec: &'static CrossingSpec,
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
        matches!(self, Self::Knob | Self::Fader { .. } | Self::Number { .. })
    }

    /// True for a widget that draws a modulation assignment's reach as a
    /// range, and a live value on it: an arc or a bar (rule 3). Other controls
    /// show a dot.
    pub const fn has_range(&self) -> bool {
        matches!(self, Self::Knob | Self::Fader { .. }) || self.is_two_numbers()
    }

    /// True for a widget that shows an assignment's reach and the live
    /// value: one with a range, or a number or symbol, which draws a bar
    /// and an upright line that only show and are never dragged
    /// (panel-widgets.md, Number, Modulation).
    pub const fn shows_reach(&self) -> bool {
        self.has_range() || matches!(self, Self::Number { .. })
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
        self.is_mapped()
            || matches!(
                self,
                Self::Toggle | Self::Select | Self::TwoWay | Self::Crossings { .. }
            )
    }

    /// True for a display that takes a resized tile's extra size
    /// (`docs/design/panels.md`, Resizable tiles).
    pub const fn is_growable(&self) -> bool {
        matches!(
            self,
            Self::Scope | Self::LevelHistory | Self::Spectrum | Self::XyScope { .. } | Self::Meter
        )
    }

    /// Width and height in grid units.
    pub fn size(&self) -> (u8, u8) {
        match *self {
            Self::Knob => (3, 3),
            Self::Fader { vertical: true, .. } | Self::Range { vertical: true, .. } => (3, 8),
            Self::Fader { vertical: false, .. } | Self::Range { vertical: false, .. } => (6, 3),
            Self::XyPad { .. } => (6, 6),
            Self::Number { symbol: Some(_) } => (3, 3),
            Self::Number { symbol: None } => (5, 3),
            Self::Readout {
                width, height, status, ..
            } => (width, height + if status.is_some() { 1 } else { 0 }),
            Self::Meter => (3, 6),
            Self::Scope => (9, 5),
            Self::LevelHistory => (9, 6),
            Self::Spectrum => (9, 5),
            Self::XyScope { .. } => (6, 6),
            Self::Shape { width, .. } => (width, 6),
            Self::Face { width, height, .. } => (width, height),
            Self::Grid { spec } => spec.size(),
            Self::Crossings { spec } => spec.size(),
            Self::Curve { spec } => spec.size(),
            Self::Toggle | Self::Light => (3, 3),
            Self::Ring { .. } => (2, 2),
            Self::Select | Self::TwoWay | Self::GridShow | Self::ChordField { .. } => (6, 3),
            Self::Button { .. } => (6, 3),
            Self::Keys { .. } => (14, 5),
            Self::Cases => (16, 3),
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
}

/// Written by hand, not derived: a Shape holds its sampler, a function
/// whose address is no stable identity, and a Readout compares only its
/// width, so each kind compares what it shows.
impl PartialEq for WidgetKind {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Fader {
                    vertical: a,
                    meters: am,
                },
                Self::Fader {
                    vertical: b,
                    meters: bm,
                },
            ) => a == b && am == bm,
            (Self::XyPad { y: a, corners: ac }, Self::XyPad { y: b, corners: bc }) => a == b && ac == bc,
            (Self::Range { high: a, vertical: av }, Self::Range { high: b, vertical: bv }) => a == b && av == bv,
            (
                Self::Readout {
                    width: a,
                    height: ah,
                    status: sa,
                    strip: xa,
                    lines: la,
                    ..
                },
                Self::Readout {
                    width: b,
                    height: bh,
                    status: sb,
                    strip: xb,
                    lines: lb,
                    ..
                },
            ) => a == b && ah == bh && sa.is_some() == sb.is_some() && xa == xb && la == lb,
            (Self::Number { symbol: a }, Self::Number { symbol: b }) => a == b,
            (Self::Ring { steps: a }, Self::Ring { steps: b }) => a == b,
            (Self::Knob, Self::Knob)
            | (Self::Toggle, Self::Toggle)
            | (Self::Select, Self::Select)
            | (Self::Cases, Self::Cases)
            | (Self::TwoWay, Self::TwoWay)
            | (Self::Light, Self::Light)
            | (Self::Meter, Self::Meter)
            | (Self::Scope, Self::Scope)
            | (Self::LevelHistory, Self::LevelHistory)
            | (Self::Spectrum, Self::Spectrum) => true,
            (
                Self::XyScope {
                    y: a,
                    trail: ta,
                    unipolar: ua,
                    dots: da,
                    state: sa,
                },
                Self::XyScope {
                    y: b,
                    trail: tb,
                    unipolar: ub,
                    dots: db,
                    state: sb,
                },
            ) => a == b && ta == tb && ua == ub && da == db && sa == sb,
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
            (Self::Crossings { spec: a }, Self::Crossings { spec: b }) => a == b,
            (Self::Curve { spec: a }, Self::Curve { spec: b }) => a == b,
            (Self::GridShow, Self::GridShow) => true,
            (Self::Keys { octave: a }, Self::Keys { octave: b }) => a == b,
            (Self::ChordField { field: a }, Self::ChordField { field: b }) => a == b,
            // Every kind is named here, not matched by `_`, so a new kind
            // does not build until it has an arm above.
            (
                Self::Knob
                | Self::Fader { .. }
                | Self::Number { .. }
                | Self::Toggle
                | Self::Select
                | Self::TwoWay
                | Self::Light
                | Self::Ring { .. }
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
                | Self::Keys { .. }
                | Self::Cases
                | Self::Grid { .. }
                | Self::Crossings { .. }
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

    /// Whether `widget` is a readout with its own text bound to a data slot,
    /// such as a link's name (panel-widgets.md, Readout). Its text is formed
    /// again at each refresh, so it needs no display value to follow.
    pub fn reads_data(&self, widget: &Widget) -> bool {
        matches!(widget.kind, WidgetKind::Readout { text: Some(_), .. }) && self.data_index(widget.bind).is_some()
    }

    /// Width and height of `widget` in grid units ([`WidgetKind::size`]).
    pub fn widget_size(&self, widget: &Widget) -> (u8, u8) {
        // A lamp beside a jack takes no grid place (panel-widgets.md, Light),
        // and neither does a number (panels.md) or a meter in a port row.
        if widget.beside.is_some() {
            return (0, 0);
        }
        let (width, height) = widget.kind.size();
        let height = match widget {
            Widget {
                height: Some(given), ..
            } => *given,
            Widget { level: true, .. } | Widget { letter: Some(_), .. } => CELL_UNITS,
            _ => height,
        };
        // A step grid that scrolls has a row under its lanes for the
        // scrollbar, as tall as a lane, so its arrows are a 24 px target.
        let bar = if self.grid_scrolls(widget) { BAR_UNITS } else { 0 };
        let height = height.saturating_add(bar);
        // An XY pad given a width stays square: it is as tall as it is wide.
        match (widget.kind, widget.width) {
            (WidgetKind::XyPad { .. }, Some(given)) => (given, given),
            _ => (widget.width.unwrap_or(width), height),
        }
    }

    /// True when `widget`, not itself a face, stands wholly inside a
    /// face's title band, on the face's well. It draws on one
    /// line there: a select list raised with no caption, a switch with its
    /// name to its left (module-faces.md, The contour form, The title band).
    pub fn in_title_band(&self, widget: &Widget) -> bool {
        if widget.face_spec().is_some() {
            return false;
        }
        let (w, h) = self.widget_size(widget);
        let (x, y, w, h) = (u16::from(widget.x), u16::from(widget.y), u16::from(w), u16::from(h));
        self.panel.widgets.iter().any(|face| {
            let Some(band) = face.face_spec().map(|spec| spec.draws.band()).filter(|&band| band > 0) else {
                return false;
            };
            let (size_w, _) = self.widget_size(face);
            let (fx, fy) = (u16::from(face.x), u16::from(face.y));
            x >= fx && x + w <= fx + u16::from(size_w) && y >= fy && y + h <= fy + u16::from(band)
        })
    }

    /// What a button with no caption of its own says: the choice its mode
    /// parameter has in `values`, such as "Toggle" (panel-widgets.md,
    /// Button). `None` for any other widget, and for a mode with no names.
    pub fn mode_caption(&self, widget: &Widget, values: &[f32]) -> Option<&'static str> {
        let WidgetKind::Button { mode, .. } = widget.kind else {
            return None;
        };
        self.choice_name(mode, values)
    }

    /// The name of the choice the parameter `param` has in `values`, at its
    /// default where they are short. `None` for one with no names.
    pub fn choice_name(&self, param: &str, values: &[f32]) -> Option<&'static str> {
        let index = self.param_index(param)?;
        let spec = &self.params[index];
        let value = values.get(index).copied().unwrap_or(spec.default);
        let choice = (value - spec.min).round().max(0.0) as usize;
        spec.options.choices.get(choice).copied()
    }

    /// True when `widget` shows its name below it: when it shares its row
    /// with a knob or a vertical fader that shows for these parameter
    /// values, whose names are below them, so the names of a row make one
    /// line (panels.md, Two kinds of row). A row whose dials a mode hides
    /// names its other controls above, as a row with no dial does.
    pub fn names_below(&self, widget: &Widget, values: &[f32]) -> bool {
        let dial = |w: &Widget| {
            matches!(
                w.kind,
                WidgetKind::Knob | WidgetKind::Fader { vertical: true, .. } | WidgetKind::Range { vertical: true, .. }
            )
        };
        self.panel
            .widgets
            .iter()
            .any(|w| dial(w) && w.y == widget.y && self.is_widget_shown(w, values))
    }

    /// True when `widget` shows for these parameter values: a control while
    /// its parameter does, and a display under its own condition. Parameter
    /// values that are missing count as the defaults.
    pub fn is_widget_shown(&self, widget: &Widget, values: &[f32]) -> bool {
        if widget.is_control() {
            return self.param_index(widget.bind).is_none_or(|i| self.is_shown(i, values));
        }
        self.holds(widget.shown_when, values)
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
    /// choices of one parameter, and no choice shows both. A widget with a
    /// second condition ([`ParamSpec::or_when`]) shares no place.
    pub fn never_shown_together(&self, a: &Widget, b: &Widget) -> bool {
        match (self.widget_condition(a), self.widget_condition(b)) {
            (Some(a), Some(b)) => {
                a.or.is_none()
                    && b.or.is_none()
                    && a.param == b.param
                    && !a.choices.iter().any(|c| b.choices.contains(c))
            }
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

    /// The parameter indexes of a Keys widget's holds, from C up, and of its
    /// octave, or `None` for another widget or a missing name. The registry
    /// checks that the holds are [`KEYS_IN_WIDGET`] in a run.
    pub fn keys_params(&self, widget: &Widget) -> Option<(core::ops::Range<usize>, usize)> {
        let WidgetKind::Keys { octave } = widget.kind else {
            return None;
        };
        let first = self.param_index(widget.bind)?;
        Some((first..first + KEYS_IN_WIDGET, self.param_index(octave)?))
    }

    /// Checks a Keys widget: [`KEYS_IN_WIDGET`] transient whole-number
    /// parameters from 0 to 1 in a run from `first_key`, and a whole-number
    /// `octave` (panel-widgets.md, Keys).
    fn check_keys(&self, first_key: &str, octave: &str) -> Result<(), &'static str> {
        let first = self.param_index(first_key).ok_or("no such first key")?;
        let holds = self
            .params
            .get(first..first + KEYS_IN_WIDGET)
            .ok_or("needs 12 key parameters")?;
        if !holds
            .iter()
            .all(|p| p.is_transient() && p.options.integer && p.min == 0.0 && p.max == 1.0)
        {
            return Err("its 12 keys must be transient whole numbers from 0 to 1, in a run");
        }
        let octave = self.param_index(octave).ok_or("no such octave parameter")?;
        let octave = &self.params[octave];
        if !octave.options.integer || octave.is_transient() {
            return Err("its octave must be a saved whole number");
        }
        Ok(())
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
        // One value a voice is enough for a dot, and keeps the voice table
        // small (telemetry.md, Voice values, rule 1).
        if self.displays.iter().filter(|d| d.kind == DisplayKind::Voices).count() > 1 {
            return Err("more than one display value for each voice".to_string());
        }
        self.check_gate_displays()?;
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
            for (when, choices) in param.options.shown_when.into_iter().flat_map(ShownWhen::conditions) {
                let problem = |text: &str| Err(format!("parameter `{}`: shown when `{when}`: {text}", param.name));
                let Some(mode) = self.param_index(when).map(|i| &self.params[i]) else {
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
                if choices.is_empty() || choices.iter().any(|&c| c as usize >= count) {
                    return problem("names a choice the parameter does not have");
                }
            }
            self.check_input_labels(param)?;
            if let Some(now) = param.options.now {
                let problem = |text: &str| Err(format!("parameter `{}`: set to now `{now}`: {text}", param.name));
                let Some(display) = self.displays.iter().find(|d| d.name == now) else {
                    return problem("no such display value");
                };
                // Reading a trigger or gate takes its latch, so only the watcher may.
                if display.kind.latches() {
                    return problem("cannot be a trigger or gate, because reading one takes it");
                }
                if param.options.integer {
                    return problem("needs a smooth value, not a whole number");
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
        // Beside the ports, the panel starts under the inputs, so it gains
        // room only while the outputs outnumber them (panels.md, Beside
        // the ports).
        if panel.beside_ports && self.outputs.len() <= self.inputs.len() {
            return Err("a panel beside the ports needs more outputs than inputs".to_string());
        }
        if let Some(bands) = &panel.bands {
            if bands.symbols.is_empty() || bands.rows.is_empty() {
                return Err("output bands need a symbol and a row".to_string());
            }
            if self.outputs.len() != bands.symbols.len() * bands.rows.len() {
                return Err("output bands need one output for each symbol of each row".to_string());
            }
            if bands.from > panel.width || bands.rows.iter().any(|&row| row > panel.height) {
                return Err("output bands lead from a place off the panel".to_string());
            }
        }
        for (i, widget) in panel.widgets.iter().enumerate() {
            let name = |problem: &str| match widget.kind {
                // A face binds no name, and its kind's debug text holds the
                // whole spec, so it is named by what it is.
                WidgetKind::Face { face, .. } => format!("panel widget `face` ({}): {problem}", face.kind.words()),
                WidgetKind::Grid { .. } => format!("panel widget `{}` (step grid): {problem}", widget.bind),
                WidgetKind::Crossings { .. } => format!("panel widget `{}` (crossing grid): {problem}", widget.bind),
                WidgetKind::Keys { .. } => format!("panel widget `{}` (keys): {problem}", widget.bind),
                WidgetKind::Curve { .. } => format!("panel widget `{}` (curve): {problem}", widget.bind),
                WidgetKind::GridShow => format!("panel widget `{}` (attribute picker): {problem}", widget.bind),
                WidgetKind::ChordField { field } => {
                    format!("panel widget `{}` ({} list): {problem}", widget.bind, field.word())
                }
                _ => format!("panel widget `{}` ({:?}): {problem}", widget.bind, widget.kind),
            };
            if let Some(port) = widget.beside {
                self.check_beside(widget, port).map_err(|problem| name(&problem))?;
            }
            if let Some(driven) = widget.driven {
                self.check_driven(widget, driven).map_err(|problem| name(&problem))?;
            }
            if widget.level
                && !matches!(
                    widget.kind,
                    WidgetKind::Number { .. } | WidgetKind::Select | WidgetKind::TwoWay
                )
            {
                return Err(name(
                    "only a number, a select list, or a two-way box stands level with a grid's cells",
                ));
            }
            if let Some(when) = widget.shown_when {
                if widget.is_control() {
                    return Err(name("a control follows its parameter's condition, not its own"));
                }
                for (param, choices) in when.conditions() {
                    let Some(mode) = self.param_index(param).map(|i| &self.params[i]) else {
                        return Err(name("shown when a parameter this module does not have"));
                    };
                    let count = mode.options.choices.len();
                    if count == 0 || choices.is_empty() || choices.iter().any(|&c| c as usize >= count) {
                        return Err(name("shown when a choice the parameter does not have"));
                    }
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
                if let WidgetKind::Crossings { spec } = widget.kind {
                    self.check_crossings(spec).map_err(name)?;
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
                    WidgetKind::Select if !integer || !(1..=MAX_SELECT_VALUES).contains(&param.value_count()) => {
                        return Err(name(
                            "a select list needs a whole-number parameter with 1 to 128 values",
                        ));
                    }
                    WidgetKind::Cases => check_cases(panel, widget, param).map_err(name)?,
                    WidgetKind::Button { .. } if !(integer && param.min == 0.0 && param.max == 1.0) => {
                        return Err(name("a button needs a whole-number parameter from 0 to 1"));
                    }
                    // Two names, both always offered: a click goes to the
                    // other one, so neither may be held back.
                    WidgetKind::TwoWay
                        if !integer
                            || param.value_count() != 2
                            || param.options.choices.is_empty()
                            || !param.left_out_choices().is_empty() =>
                    {
                        return Err(name(
                            "a two-way box needs a whole-number parameter with exactly two names, none held back",
                        ));
                    }
                    _ => {}
                }
            } else if let WidgetKind::Face { face, width, height } = widget.kind {
                if (width == 0 || height == 0) != matches!(face.draws, FaceDraw::Lamps(_)) {
                    return Err(name(
                        "a face needs a width and a height; a lamp column, on its ports' rows, has neither",
                    ));
                }
                self.check_face(i, face).map_err(|problem| name(&problem))?;
            } else if let WidgetKind::Keys { octave } = widget.kind {
                self.check_keys(widget.bind, octave).map_err(name)?;
            } else if let WidgetKind::Grid { spec } = widget.kind {
                self.check_grid(i, spec).map_err(name)?;
            } else if let WidgetKind::Curve { spec } = widget.kind {
                self.check_curve(i, spec).map_err(name)?;
            } else if let WidgetKind::GridShow = widget.kind {
                self.check_grid_show(i).map_err(name)?;
            } else if let WidgetKind::ChordField { field } = widget.kind {
                self.check_chord_field(i, field).map_err(name)?;
            } else if let WidgetKind::Readout {
                width,
                height,
                text,
                status,
                strip,
                lines,
                ..
            } = widget.kind
            {
                if lines > 0 && (text.is_none() || status.is_some() || strip) {
                    return Err(name(
                        "a readout's lines need its own text, with no status line and no strip",
                    ));
                }
                // The well has room for its lines and a row for its edges.
                if lines > 0 && self.widget_size(widget).1 <= lines {
                    return Err(name("a readout's well is a row taller than its lines"));
                }
                if height < 2 {
                    return Err(name("a readout is at least 2 grid rows tall"));
                }
                // A status line is the module's own words about its text.
                if status.is_some() && text.is_none() {
                    return Err(name("a readout's status line needs the readout's own text"));
                }
                let display = self.displays.iter().find(|display| display.name == widget.bind);
                if display.is_none() && !self.reads_data(widget) {
                    return Err(name("a readout needs a display value, or its own text and a data slot"));
                }
                // Reading a trigger or gate takes its latch, so only the watcher may.
                if display.is_some_and(|display| display.kind.latches()) {
                    return Err(name(
                        "a readout cannot show a trigger or gate, because reading one takes it",
                    ));
                }
                // Text a module forms itself may join several values, so it
                // may take a wider box (panel-widgets.md, Readout).
                let wide = text.is_some() && width > 6;
                if width != 3 && width != 6 && !wide {
                    return Err(name("a readout is 3 or 6 grid units wide, or more with its own text"));
                }
                // A strip draws a place from 0 to 1.
                if strip && !display.is_some_and(|display| display.range == crate::DisplayRange::UNIT) {
                    return Err(name("a readout's strip needs a display value from 0 to 1"));
                }
            } else if self.meter_display(widget).is_some() {
                // A meter on a display value (panel-widgets.md).
            } else if widget.kind == WidgetKind::Meter && widget.beside.is_some() {
                // `check_port_meter` has checked its port.
            } else if let WidgetKind::XyScope {
                state: true, y, trail, ..
            } = widget.kind
            {
                // A scope of the module's state binds no output, so it never
                // reads ports and state both (panel-widgets.md, XY scope).
                if !widget.bind.is_empty() || !y.is_empty() || trail.is_some() {
                    return Err(name(
                        "an XY scope of a module's state binds no output and keeps its own window",
                    ));
                }
            } else if widget.shows_output() || matches!(widget.kind, WidgetKind::Shape { .. }) {
                if !self.outputs.iter().any(|port| port.name == widget.bind) {
                    return Err(name("no such output"));
                }
                if let WidgetKind::XyScope { y, .. } = widget.kind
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
                // As narrow as a knob, a number still holds a count, and a
                // list four units wide a short name.
                let least = match widget.kind {
                    WidgetKind::Number { .. } => 3,
                    WidgetKind::Select | WidgetKind::Button { .. } => 4,
                    // Its two pips take more room than a list's arrow, so a
                    // short name needs one more unit (panel-widgets.md,
                    // Two-way box).
                    WidgetKind::TwoWay => 5,
                    WidgetKind::Toggle if widget.letter.is_some() => 2,
                    // A pan bar on a mixer strip: a short track, as narrow
                    // as the strip (module-faces.md, Levels).
                    WidgetKind::Fader { vertical: false, .. } => 3,
                    WidgetKind::Shape { .. } | WidgetKind::Face { .. } | WidgetKind::Readout { .. } => {
                        return Err(name("its own description gives its width"));
                    }
                    kind => kind.size().0,
                };
                if width < least {
                    return Err(name("a given width leaves room for what it draws"));
                }
            }
            if widget.height.is_some_and(|height| height < 2) {
                return Err(name("a given height leaves room for what it draws"));
            }
            if let WidgetKind::XyPad {
                corners: Some(corners), ..
            } = widget.kind
                && corners
                    .iter()
                    .any(|output| !self.outputs.iter().any(|port| port.name == *output))
            {
                return Err(name("each corner of an XY pad names one of the module's outputs"));
            }
            // A ring counts steps from 1 out of a whole-number length, and a
            // trigger or gate counts nothing (panel-widgets.md, Ring).
            if let WidgetKind::Ring { steps } = widget.kind {
                let counts = self
                    .display_index(widget.bind)
                    .is_some_and(|index| !self.displays[index].kind.latches());
                let whole = self
                    .param_index(steps)
                    .is_some_and(|index| self.params[index].options.integer);
                if !counts || !whole {
                    return Err(name(
                        "a ring needs a display value that is not a trigger and a whole-number length parameter",
                    ));
                }
            }
            if widget.letter.is_some() && widget.kind != WidgetKind::Toggle {
                return Err(name("only a toggle can be a button with a letter"));
            }
            // A joined box's caption spans the box listed after it, so that
            // box stands just to its right, as tall, and shows no caption of
            // its own (panel-widgets.md, Joined boxes).
            if widget.joined.is_some() {
                let boxed = |w: &Widget| {
                    matches!(
                        w.kind,
                        WidgetKind::Number { .. } | WidgetKind::Select | WidgetKind::TwoWay
                    )
                };
                let size = self.widget_size(widget);
                let next = panel.widgets.get(i + 1).filter(|next| {
                    boxed(next)
                        && next.y == widget.y
                        && next.x == widget.x + size.0
                        && self.widget_size(next).1 == size.1
                        && next.caption == Some("")
                });
                if !boxed(widget) || next.is_none() {
                    return Err(name(
                        "a joined box is a number or a select list, followed by one just to its right, as tall, with no caption",
                    ));
                }
            }
            // Columns in half units, so a row half a unit right is placed
            // exactly (panels.md, Half a unit).
            let (x, y, w, h) = panel.half_span(widget, self.widget_size(widget));
            if x + w > 2 * u16::from(panel.width) || y + h > u16::from(panel.height) {
                return Err(name("outside the panel"));
            }
            // A widget beside a port takes no room on the panel, so it
            // overlaps nothing (module-faces.md, A lamp beside one jack, The
            // meter in a port row).
            for other in panel.widgets[..i]
                .iter()
                .filter(|other| widget.beside.is_none() && other.beside.is_none())
            {
                let (ox, oy, ow, oh) = panel.half_span(other, self.widget_size(other));
                let apart = x >= ox + ow || ox >= x + w || y >= oy + oh || oy >= y + h;
                // A control may stand in a face's title band, and
                // nowhere else on a face (module-faces.md, The contour form).
                let banded = |face: &Widget, (x, y, w, h): (u16, u16, u16, u16)| {
                    let Some(band) = face.face_spec().map(|spec| spec.draws.band()).filter(|&band| band > 0) else {
                        return false;
                    };
                    let (size_w, _) = self.widget_size(face);
                    let (fx, fy) = (panel.half_column(face), u16::from(face.y));
                    x >= fx && x + w <= fx + 2 * u16::from(size_w) && y >= fy && y + h <= fy + u16::from(band)
                };
                let in_band = banded(other, (x, y, w, h)) && widget.face_spec().is_none()
                    || banded(widget, (ox, oy, ow, oh)) && other.face_spec().is_none();
                if !apart && !in_band && !self.never_shown_together(widget, other) {
                    let other = if other.face_spec().is_some() {
                        "face"
                    } else {
                        other.bind
                    };
                    return Err(name(&format!("overlaps `{other}`")));
                }
            }
        }
        for label in panel.labels {
            let name = |problem: &str| format!("panel label \"{}\": {problem}", label.text);
            if label.text.trim().is_empty() || label.width == 0 {
                return Err(name("a label needs text and room"));
            }
            let (x, y, w) = (u16::from(label.x), u16::from(label.y), u16::from(label.width));
            if x + w > u16::from(panel.width) || y >= u16::from(panel.height) {
                return Err(name("outside the panel"));
            }
            for widget in panel.widgets.iter().filter(|widget| widget.beside.is_none()) {
                let (wx, wy, ww, wh) = panel.half_span(widget, self.widget_size(widget));
                let (x, w) = (2 * x, 2 * w);
                let apart = x >= wx + ww || wx >= x + w || y >= wy + wh || wy > y;
                if !apart {
                    return Err(name(&format!("overlaps `{}`", widget.bind)));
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
        let places_choices = face.choice_place().is_some();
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
            // A whole number steps from value to value (module-faces.md, A
            // whole number's handle); a button's press has no place to hold.
            if spec.is_transient() {
                return Err(format!("handle on `{param}`: a handle needs a value that stays"));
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
                    .any(|w| matches!(w.kind, WidgetKind::Select | WidgetKind::TwoWay) && w.bind == param)
                {
                    return Err(format!(
                        "handle on `{param}`: a choice's twin is a select bound to it on the same panel"
                    ));
                }
                // Its twin is the first widget that twins it, so a knob,
                // fader, or number on it too would take the select's place.
                if widgets
                    .iter()
                    .any(|w| !matches!(w.kind, WidgetKind::Select | WidgetKind::TwoWay) && w.is_twin_of(param))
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
        // Two parameters share a handle's second axis only where no choice
        // shows both, so the axis never means two things.
        for handle in face.handles {
            let Some(instead) = handle.instead else { continue };
            let apart = handle.across.is_some_and(|across| {
                let twin = |param| widgets.iter().find(|w| w.is_twin_of(param));
                twin(across)
                    .zip(twin(instead))
                    .is_some_and(|(a, b)| self.never_shown_together(a, b))
            });
            if !apart {
                return Err(format!(
                    "handle on `{}`: `{instead}` takes its second axis only in modes that hide the first",
                    handle.along
                ));
            }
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
        if let Some(read) = face.reads.iter().find(|read| self.display_index(read).is_none()) {
            return Err(format!("reads `{read}`: no such display value"));
        }
        self.check_face_draws(face)?;
        self.check_band_reads(face)?;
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
        // A face's title band holds its own controls (module-faces.md,
        // The contour form); the overlap check keeps them inside it.
        let band = u16::from(face_widget.y) + u16::from(face.draws.band());
        let in_band = |w: &Widget| u16::from(w.y) >= u16::from(face_widget.y) && u16::from(w.y) < band;
        if let Some(above) = widgets
            .iter()
            .find(|w| w.is_control() && w.beside.is_none() && u16::from(w.y) < bottom && !in_band(w))
        {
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

#[cfg(test)]
mod tests;
