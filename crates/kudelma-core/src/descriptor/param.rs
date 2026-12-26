//! Parameter descriptions: range, mapping, options, and text.

use super::format::{
    decibel_text, list_text, note_text, number_text, parse_decibels, read_note_name, whole_decibel_text,
};
use kudelma_dsp::decibels::{db_to_gain, gain_to_db};

/// One parameter.
///
/// Write it as a struct literal, so every field is named and a missing one
/// is a compile error. Optional settings live in [`ParamOptions`]; start
/// from [`ParamOptions::DEFAULT`] and use the builder methods:
///
/// ```
/// use kudelma_core::{ParamOptions, ParamSpec};
///
/// const N: ParamSpec = ParamSpec {
///     name: "n",
///     label: "Division",
///     description: "Fires on every Nth trigger.",
///     min: 1.0,
///     max: 64.0,
///     default: 2.0,
///     unit: "",
///     options: ParamOptions::DEFAULT,
/// }
/// .integer();
/// ```
///
/// The name is a stable ID: patch files store it, so never rename a
/// released parameter. The label and description are text for people. They
/// can be reworded at any time, because patch files never store them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpec {
    /// Stable name used in patch files. Never rename a released parameter.
    pub name: &'static str,
    /// Short display name, for example "Cutoff". Not stored in patches.
    pub label: &'static str,
    /// What the parameter does, in one short sentence that fits a tooltip.
    /// Not stored in patches. Longer theory goes in `docs/learn/`.
    pub description: &'static str,
    /// Minimum value.
    pub min: f32,
    /// Maximum value.
    pub max: f32,
    /// Default value.
    pub default: f32,
    /// Display unit, for example "Hz", "s", or "".
    pub unit: &'static str,
    /// Optional settings. Write [`ParamOptions::DEFAULT`] and change them
    /// with the builder methods, such as [`ParamSpec::integer`].
    pub options: ParamOptions,
}

/// A choice list split at `split`: earlier choices for many voices, later for one.
/// Values keep their original indices in saved patches and MIDI mappings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CountChoices {
    /// Integer parameter whose value selects one or many.
    pub param: &'static str,
    /// First choice offered at one voice.
    pub split: usize,
}

/// Optional settings of a [`ParamSpec`].
///
/// It is a separate struct with a [`ParamOptions::DEFAULT`] constant, so a
/// new option later breaks no module. `ParamSpec` as a whole has no default,
/// because its label and description must always be written. A constant,
/// not `Default::default()`, because descriptors are `static`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ParamOptions {
    /// True for whole-number parameters, such as a MIDI channel or a seed.
    /// Values are rounded, and editors step by 1.
    pub integer: bool,
    /// Changes schedule structure. Only integer parameters qualify; modulation
    /// and MIDI mappings cannot target them. Edits compile on the control thread.
    pub shapes_graph: bool,
    /// How the value maps to its control's position.
    pub mapping: ParamMapping,
    /// Seconds the engine spends smoothing this parameter's base while it
    /// is modulated. Zero means the base steps immediately. The glide is in
    /// the control's 0 to 1 position, and the modulation added on top is not
    /// smoothed. Spec: `docs/design/modulation.md`, rule 7.
    pub smooth_seconds: f32,
    /// True for a live gesture that is not part of the patch, such as a
    /// button's hold. It is sent to the engine like any parameter, but it is
    /// not saved, not an undo step, and not a target for modulation or MIDI
    /// learn. Only whole numbers with a default of 0 can be transient. Spec:
    /// `docs/design/transient-params.md`.
    pub transient: bool,
    /// True for a choice that changes how a module works, such as its
    /// Quality, and takes no modulation: it is not a modulation target, and
    /// not a schedule edit, so a change reaches the running module as a
    /// plain parameter change. A MIDI mapping can still drive it, so a
    /// player can put it on a button. Only a parameter with choice names can
    /// be unmodulated. Set with [`ParamSpec::unmodulated`]. Spec:
    /// `docs/design/modulation.md`, Making an assignment.
    pub unmodulated: bool,
    /// Names of the values of a whole-number parameter, from `min` up in
    /// steps of 1, or empty. Set with [`ParamSpec::choices`].
    /// Spec: `docs/design/panels.md`, Choice names.
    pub choices: &'static [&'static str],
    /// The choices held back, as places in `choices` counted from 0, or
    /// empty. A held choice is a valid value with its own name and place,
    /// so a patch that holds it plays, but no list offers it. Set with
    /// [`ParamSpec::held_back`]. Spec: `docs/design/panels.md`, Choices
    /// held back.
    pub held_back: &'static [u32],
    /// Narrow choice filtering by an integer count of one or more than one.
    pub count_choices: Option<CountChoices>,
    /// The ranges a player can pick for this parameter's control, from the
    /// smallest up, or empty. Set with [`ParamSpec::ranges`].
    /// Spec: `docs/design/control-ranges.md`.
    pub ranges: &'static [ParamRange],
    /// The range a new module starts with. One of `ranges`.
    pub default_range: Option<ParamRange>,
    /// When the parameter's widget shows on the tile: only while another
    /// choice parameter holds one of the listed choices, or always when
    /// `None`. Set with [`ParamSpec::shown_when`]. ADR-0030.
    pub shown_when: Option<ShownWhen>,
    /// What an input of the same module plays while nothing reaches it,
    /// for each choice of this parameter, when a choice makes the module
    /// play something other than the input's default. Set with
    /// [`ParamSpec::unplugged`] (ADR-0066).
    pub unplugged: Option<Unplugged>,
    /// The display value of the same module that reads where the thing this
    /// parameter sets is now, in the parameter's own unit. The inspector's
    /// row then has a "Set to now" button, which copies it. Set with
    /// [`ParamSpec::set_to_now`]. Spec: `docs/design/p1-modules.md`, LFO.
    pub now: Option<&'static str>,
    /// What one arrow key press adds on a number widget, in the parameter's
    /// unit, for a value whose useful step is a whole unit, not 1% of its
    /// range. Shift is 10 times finer. Set with [`ParamSpec::key_step`]
    /// (panel-widgets.md, Number).
    pub key_step: Option<f32>,
    /// True when values read and are typed as a percent: the value times
    /// 100, so 0.55 reads "55%". A descriptor sets it with
    /// [`ParamSpec::percent`] for a share of a whole, saved 0 to 1 or -1 to 1
    /// (port-and-parameter-text.md, Levels and saved values).
    pub percent: bool,
    /// The way a percent is a share of, said after it on hover and to a
    /// screen reader, such as Chance's "A" in "70% A", or `None`. The
    /// field shows the percent alone. Set with [`ParamSpec::share_of`]
    /// (module-faces.md, The fork form).
    pub way: Option<&'static str>,
    /// True when values read and are typed as a percent of `min` to `max`:
    /// the place in the range, not the value. The app sets it, with
    /// [`ParamSpec::as_share`], on a surface control with a narrower range
    /// (panels.md, Values on the front panel). A descriptor never sets it.
    pub share_of_range: bool,
    /// Words for a value with a centre at 0, such as Tone's "Dark", "Flat",
    /// and "Thin", or `None`. Set with [`ParamSpec::centred`].
    pub centred: Option<&'static Centred>,
    /// Words for a mix from one signal to another with a named point in
    /// the middle, such as the Ring Modulator's "Dry", "AM", "70% ring",
    /// and "Ring", or `None`. Set with [`ParamSpec::mix_words`].
    pub mix_words: Option<&'static MixWords>,
    /// The gain in dB that the parameter's top stands for, when a value
    /// from 0 to 1 reads as a gain in whole dB, such as the Wave Shaper's Drive,
    /// "+9 dB" at 0.25 of +36 dB, or `None`. Set with
    /// [`ParamSpec::reads_in_db`] and [`ParamSpec::reads_in_db_per`].
    pub db_span: Option<DbSpan>,
    /// The bounds for each choice of another parameter, when the value's
    /// span follows a choice, such as Macro's Value, 0 to 1 or -1 to 1
    /// (ADR-0095), or `None`. Set with [`ParamSpec::bounds_per`].
    pub bounds: Option<BoundsPerChoice>,
    /// True for an absolute value whose span holds 0, such as a note or a
    /// trigger level: its knob's arc runs from its minimum, not from 0,
    /// because 0 does not mean "no change" (visual-system.md, Knobs). Set
    /// with [`ParamSpec::arc_from_minimum`].
    pub arc_from_minimum: bool,
    /// The unit's word for one, when a value that moves smoothly reads in
    /// whole units, such as the Bit Reducer's Bits, "8 bits" and "1 bit",
    /// or `None`. Set with [`ParamSpec::reads_whole`].
    pub whole_one: Option<&'static str>,
    /// True when a number of semitones from middle C reads and is
    /// typed as a note name: 0 is "C4", 4 is "E4". Set with
    /// [`ParamSpec::reads_as_note`].
    pub note_name: bool,
    /// The word a value of 0 reads as, when 0 means something other than a
    /// number, such as a MIDI channel's "All", or `None`. Typing the word
    /// sets 0. Set with [`ParamSpec::reads_zero_as`].
    pub zero_word: Option<&'static str>,
    /// The word a saved value of exactly 1 reads as, on a percent whose top
    /// means something of its own, such as the Delay's Ping-pong "Full", or
    /// `None`. Typing the word sets 1. Set with [`ParamSpec::reads_one_as`].
    pub one_word: Option<&'static str>,
    /// The decimals a value typed from a book or a design tool keeps, on
    /// the tile and in the field alike, such as a filter coefficient's 4,
    /// so the tile shows what was typed. Set with [`ParamSpec::typed`].
    pub typed_digits: Option<u8>,
    /// True for a module's TR-08 `scale` setting: 0 Patch follows the patch's
    /// active scale, 1 Own uses the module's own. While it is Patch, the
    /// compiler runs the module after the Scale and Tuning module (the
    /// follow edge). Set with [`ParamSpec::patch_scale`].
    pub patch_scale: bool,
    /// True for a bipolar value, one whose range runs below 0: the screen
    /// shows its sign at 0 and above as well as below, "+0.50", "+0.00",
    /// "−0.50", so a crossing of zero never hides (module-faces.md, rule 8;
    /// panel-widgets.md, Number). A value that cannot be negative never
    /// shows a plus. Set with [`ParamSpec::signed`].
    pub signed: bool,
}

/// The words for a parameter whose range runs from a negative end through
/// 0 to a positive end, each side meaning something of its own. A value
/// reads as the word for its side and the share of the way to that end,
/// "Dark 40%", and 0 reads as the centre's word, "Flat"
/// (delay-effect.md, rule 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Centred {
    /// The word below 0, such as "Dark".
    pub below: &'static str,
    /// The word at 0, such as "Flat".
    pub centre: &'static str,
    /// The word above 0, such as "Thin".
    pub above: &'static str,
    /// A longer word a player may also type for the side below 0, where
    /// `below` is short, such as "Left" for "L". Empty for none.
    pub below_typed: &'static str,
    /// A longer word a player may also type for the side above 0, such as
    /// "Right" for "R". Empty for none.
    pub above_typed: &'static str,
}

/// The words for a mix from one signal to another, with a point in the
/// middle that has a name of its own, such as the Ring Modulator's Mix
/// (shapers.md, Ring Modulator): "Dry" at the bottom, "AM" around the
/// middle, "Ring" at the top, and the share of the way to the top
/// between, "70% ring".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixWords {
    /// The word at the bottom of the range, such as "Dry".
    pub dry: &'static str,
    /// The word at the middle, such as "AM".
    pub middle: &'static str,
    /// The word at the top, such as "Ring". Between the ends a value reads
    /// as its share of the range and this word in lower case, "70% ring".
    pub wet: &'static str,
    /// How far either side of the middle `middle` reads, as a share of
    /// the range: 0.02 reads "AM" from 0.48 to 0.52.
    pub middle_width: f32,
}

/// The gain in dB that the top of a value from 0 to 1 stands for
/// ([`ParamSpec::reads_in_db`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DbSpan {
    /// The same span always, such as the Wave Shaper's Drive, +36 dB.
    Fixed(f32),
    /// One span for each choice of another parameter of the same module,
    /// such as Drive's, +30 dB in Overdrive and +48 dB in Fuzz
    /// (shapers.md, Drive). [`ModuleDescriptor::spec_at`] turns it into the
    /// [`DbSpan::Fixed`] span of the choice the module holds, so only a
    /// resolved spec reads in dB.
    ///
    /// [`ModuleDescriptor::spec_at`]: crate::ModuleDescriptor::spec_at
    PerChoice {
        /// The choice parameter's name.
        param: &'static str,
        /// The span for each choice, by index from 0.
        spans: &'static [f32],
    },
}

/// The bounds of a value for each choice of another parameter of the same
/// module (ADR-0095). [`ModuleDescriptor::spec_at`] resolves it to the
/// bounds of the choice the module holds. The registry checks that `param`
/// is a graph-shaping choice with one span for each choice, each inside the
/// value's `min` and `max` and holding its default.
///
/// [`ModuleDescriptor::spec_at`]: crate::ModuleDescriptor::spec_at
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundsPerChoice {
    /// The choice parameter's name.
    pub param: &'static str,
    /// The bounds for each choice, by index from 0.
    pub spans: &'static [(f32, f32)],
}

/// What a cable in an input does when a mode picks the input's unplugged
/// source (ADR-0066).
const MODE_CABLED: &str = "drives the module in every mode";

/// What an input plays with no cable: by the choice of a mode parameter
/// (ADR-0066), such as an LFO that runs at its rate in Hertz, or set
/// by a parameter with no choices (ADR-0078), such as the Ring
/// Modulator's own sine at its Frequency. Build it with
/// [`ParamSpec::unplugged`] or [`ParamSpec::sets_unplugged`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unplugged {
    /// The input's name.
    pub input: &'static str,
    /// For each choice, from the first: what the module plays with no
    /// cable, in words that follow "Not connected, ", such as "runs at the
    /// rate". Empty where the input reads its default. One entry on a
    /// parameter with no choice names ([`ParamSpec::sets_unplugged`]).
    pub plays: &'static [&'static str],
    /// What a cable in `input` does, in words that follow "Connected, ":
    /// "drives the module in every mode" for a mode
    /// ([`ParamSpec::unplugged`], ADR-0066), or the parameter's own words,
    /// such as "replaces the own sine" (ADR-0078).
    pub cabled: &'static str,
    /// The other inputs and parameters, by name, that a cable in `input`
    /// leaves unused, such as an LFO's rate. The mode parameter itself is
    /// always one.
    pub unused: &'static [&'static str],
}

/// A span a control can cover: the values at the knob's minimum and maximum
/// (`docs/design/control-ranges.md`). It limits the control, never the
/// signal on a cable. Its name is its bounds, such as "-0.1 to 0.1".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamRange {
    /// Value at the knob's minimum.
    pub min: f32,
    /// Value at the knob's maximum.
    pub max: f32,
}

impl ParamRange {
    /// The range from `min` to `max`.
    pub const fn new(min: f32, max: f32) -> Self {
        Self { min, max }
    }

    /// True when `value` lies inside the range, bounds included.
    pub fn contains(&self, value: f32) -> bool {
        value >= self.min && value <= self.max
    }
}

impl std::fmt::Display for ParamRange {
    /// "-0.1 to 0.1": plain numbers, which need no translation (rule 10).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // -0 reads as 0 to people.
        let number = |v: f32| if v == 0.0 { 0.0 } else { v };
        write!(f, "{} to {}", number(self.min), number(self.max))
    }
}

impl ParamOptions {
    /// No options: a linear parameter with any value in range.
    pub const DEFAULT: Self = Self {
        integer: false,
        shapes_graph: false,
        patch_scale: false,
        mapping: ParamMapping::Linear,
        smooth_seconds: 0.0,
        choices: &[],
        held_back: &[],
        count_choices: None,
        ranges: &[],
        default_range: None,
        shown_when: None,
        unplugged: None,
        now: None,
        key_step: None,
        percent: false,
        way: None,
        share_of_range: false,
        centred: None,
        mix_words: None,
        db_span: None,
        bounds: None,
        arc_from_minimum: false,
        whole_one: None,
        note_name: false,
        zero_word: None,
        one_word: None,
        typed_digits: None,
        transient: false,
        unmodulated: false,
        signed: false,
    };
}

impl Default for ParamOptions {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// How a parameter's value maps to its control's position, from 0 to 1.
///
/// The inspector, panel controls, and the engine's modulation all map
/// through [`ParamSpec::normalize`] and [`ParamSpec::denormalize`], so a
/// modulation arc on a knob shows exactly what the engine does.
/// Spec: `docs/design/modulation.md`, Parameter mapping.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum ParamMapping {
    /// Equal steps of the control give equal steps of the value.
    #[default]
    Linear,
    /// Equal steps of the control give equal ratios of the value, as suits
    /// frequencies and times. Needs a minimum above 0, and not a whole
    /// number; the registry refuses others.
    Logarithmic,
    /// The control turns and reads in decibels, but the value stays a linear
    /// gain: 0 at the bottom, then a straight line in dB from `floor` to the
    /// maximum. Needs a minimum of 0, a maximum above 0, not a whole number,
    /// and no control ranges; the registry refuses others.
    Decibels {
        /// The dB value just above the bottom of the control's travel.
        floor: f32,
    },
    /// A time that reaches 0: 0 at the bottom of the travel, then
    /// logarithmic from `floor` seconds to the maximum. A value between 0
    /// and the floor is 0: [`ParamSpec::clamp`] snaps it there, so the knob,
    /// the engine, and a saved patch all hold 0. Needs a minimum of 0, a
    /// floor above 0 and below the maximum, not a whole number, and no
    /// control ranges; the registry refuses others.
    Time {
        /// The shortest time above 0, in seconds: the first stop of the
        /// travel above its bottom.
        floor: f32,
    },
    /// A mixing fader's travel: reads in decibels, as [`Decibels`] does,
    /// with the usual taper of a mixing fader (`FADER_TAPER`): unity at
    /// three quarters of the travel, the range from −20 dB up given most of
    /// it, and the range below packed into the bottom. The value stays a
    /// linear gain. Needs a minimum of 0, a maximum above 1, not a whole
    /// number, and no control ranges; the registry refuses others.
    ///
    /// [`Decibels`]: ParamMapping::Decibels
    Fader,
}

impl ParamMapping {
    /// True when the control turns and reads in decibels: the decibel
    /// mapping and the fader's.
    pub const fn reads_in_decibels(&self) -> bool {
        matches!(self, Self::Decibels { .. } | Self::Fader)
    }
}

/// A mixing fader's taper: (position, dB) points, read as straight lines in
/// dB between them (module-faces.md, The Levels face). The top point is the
/// parameter's maximum, whatever its dB; below the lowest point the gain
/// falls in a straight line to silence at the bottom. *Why these points:*
/// they are the usual layout of a mixing fader, so unity and the useful
/// range get most of the travel (module designer, 2026-12-19).
pub const FADER_TAPER: [(f32, f32); 6] = [
    (0.05, -60.0),
    (0.20, -40.0),
    (0.45, -20.0),
    (0.60, -10.0),
    (0.75, 0.0),
    (1.0, 6.0),
];

/// The position on a fader's travel of `gain`, by [`FADER_TAPER`], with
/// `max` the gain at the top.
fn fader_position(gain: f32, max: f32) -> f32 {
    let (bottom, floor) = FADER_TAPER[0];
    let floor_gain = db_to_gain(floor);
    if gain <= floor_gain {
        return bottom * (gain / floor_gain).max(0.0);
    }
    let db = gain_to_db(gain);
    let top = gain_to_db(max);
    for pair in FADER_TAPER.windows(2) {
        let (p0, d0) = pair[0];
        let (p1, mut d1) = pair[1];
        if p1 >= 1.0 {
            d1 = top;
        }
        if db <= d1 || p1 >= 1.0 {
            return p0 + (p1 - p0) * (db - d0) / (d1 - d0);
        }
    }
    1.0
}

/// How many octaves `top` lies above `bottom`, both above 0: `log2(top /
/// bottom)` from the exact logarithm, so a mapped value is the same bits on every
/// machine (modulation.md, Parameter mapping).
#[inline]
fn octaves(top: f32, bottom: f32) -> f64 {
    kudelma_dsp::exact::log2(f64::from(top) / f64::from(bottom))
}

/// The gain at `position` on a fader's travel, by [`FADER_TAPER`], with
/// `max` the gain at the top.
fn fader_gain(position: f32, max: f32) -> f32 {
    let (bottom, floor) = FADER_TAPER[0];
    if position <= bottom {
        return db_to_gain(floor) * position / bottom;
    }
    let top = gain_to_db(max);
    for pair in FADER_TAPER.windows(2) {
        let (p0, d0) = pair[0];
        let (p1, mut d1) = pair[1];
        if p1 >= 1.0 {
            d1 = top;
        }
        if position <= p1 {
            return db_to_gain(d0 + (d1 - d0) * (position - p0) / (p1 - p0));
        }
    }
    max
}

/// The floor of a decibel mapping unless a parameter sets another.
pub const DEFAULT_DECIBEL_FLOOR: f32 = -60.0;

/// The floor of a time mapping, 1 ms: the first stop above 0
/// (modulation.md, Parameter mapping).
pub const TIME_FLOOR: f32 = 0.001;

/// Why typed text is not a value of a parameter. Its text is what the field
/// shows: "Type a number". It names no unit, since a descriptor holds only
/// the unit's short form ("st", "Hz"), which many players do not read as a
/// word, and the field shows the unit beside the value anyway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotANumber;

impl std::fmt::Display for NotANumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Type a number")
    }
}

impl ParamSpec {
    /// Makes this the module's Patch or Own `scale` setting (TR-08,
    /// scale-and-tuning.md). It must be a graph-shaping whole number with the
    /// two choices Patch and Own, and a module has at most one.
    pub const fn patch_scale(mut self) -> Self {
        self.options.patch_scale = true;
        self
    }

    /// True when this setting follows the patch scale at `value`: Patch.
    pub fn follows_patch_scale(&self, value: f32) -> bool {
        self.options.patch_scale && value.round() == 0.0
    }

    /// Makes this integer parameter a schedule edit, never a modulation or MIDI target.
    pub const fn shapes_graph(mut self) -> Self {
        self.options.shapes_graph = true;
        self
    }

    /// True for a parameter a modulation assignment can target: every one
    /// but a schedule edit ([`ParamSpec::shapes_graph`]), which only a
    /// recompile changes (modulation.md, Making an assignment), and a
    /// transient one ([`ParamSpec::transient`]), a live gesture the patch
    /// does not save (transient-params.md), and an unmodulated choice
    /// ([`ParamSpec::unmodulated`]).
    pub const fn takes_modulation(&self) -> bool {
        !self.options.shapes_graph && !self.options.transient && !self.options.unmodulated
    }
    /// How many values a whole-number parameter can take: its names, or the
    /// numbers in its range.
    pub fn value_count(&self) -> usize {
        if self.options.choices.is_empty() {
            (self.max - self.min).max(0.0) as usize + 1
        } else {
            self.options.choices.len()
        }
    }

    /// What a select list shows for each value of a whole-number parameter:
    /// its names, or its numbers with the unit, such as "4 voices"
    /// (panel-widgets.md, Select list).
    pub fn value_names(&self) -> Vec<String> {
        if self.options.choices.is_empty() {
            (0..self.value_count())
                .map(|i| self.value_text(self.min + i as f32))
                .collect()
        } else {
            self.options.choices.iter().map(ToString::to_string).collect()
        }
    }

    /// A typed value: a number in this parameter's unit, optionally followed
    /// by that unit, in any case and with or without a space. A `k` after the
    /// number multiplies by 1000, and on a time in seconds `ms` after it
    /// multiplies by 0.001, so a player can type the milliseconds a knob
    /// shows, and so do minutes, hours, and days, "3 h 20 min"; a bare
    /// number stays in seconds. A comma is read as a decimal
    /// point. The
    /// result is rounded for a whole-number parameter and clamped to this
    /// spec's range, so parse with the descriptor's spec to reach the whole
    /// range. Spec: `docs/design/panel-widgets.md`, Typing a value.
    pub fn parse_value_text(&self, text: &str) -> Result<f32, NotANumber> {
        // Adding zero turns -0.0, from "-0.4" on a whole number, into 0.0,
        // so the control never shows "-0".
        Ok(self.clamp(self.read_value_text(text)?) + 0.0)
    }

    /// A typed value as [`ParamSpec::parse_value_text`] reads it, but not
    /// rounded, and not clamped: for a caller that says what it moved.
    pub fn read_value_text(&self, text: &str) -> Result<f32, NotANumber> {
        // The same order as `value_text`, so each kind reads what it writes.
        let bad = NotANumber;
        let lower = text.trim().replace(',', ".").to_lowercase();
        if let Some(word) = self.options.zero_word
            && lower == word.to_lowercase()
        {
            return Ok(0.0);
        }
        if let Some(word) = self.options.one_word
            && lower == word.to_lowercase()
        {
            return Ok(1.0);
        }
        if self.options.note_name
            && let Some(semitones) = read_note_name(&lower)
        {
            return Ok(semitones);
        }
        if let Some(centred) = self.options.centred {
            return self.read_centred(centred, &lower).ok_or(bad);
        }
        if let Some(words) = self.options.mix_words {
            return self.read_mix(words, &lower).ok_or(bad);
        }
        if let Some(span) = self.db_span() {
            let number = lower.replace('−', "-");
            let number = number.strip_suffix("db").unwrap_or(&number).trim_end();
            let db = number.parse::<f32>().map_err(|_| bad)?;
            return if db.is_finite() { Ok(db / span) } else { Err(bad) };
        }
        if let Some(one) = self.options.whole_one {
            let (number, unit) = (&lower, self.unit.to_lowercase());
            let number = number
                .strip_suffix(unit.as_str())
                .or_else(|| number.strip_suffix(one.to_lowercase().as_str()))
                .unwrap_or(number)
                .trim_end();
            let value = number.replace('\u{2212}', "-").parse::<f32>().map_err(|_| bad)?;
            return if value.is_finite() { Ok(value) } else { Err(bad) };
        }
        if self.options.mapping.reads_in_decibels() {
            return parse_decibels(text).ok_or(bad);
        }
        let text = lower;
        let unit = self.unit.to_lowercase();
        if unit == "s"
            && let Some(seconds) = super::read_long_time(&text)
        {
            return Ok(seconds as f32);
        }
        // "ms" ends in "s", so it is looked for first.
        let (number, unit_scale) = match text.strip_suffix("ms") {
            Some(rest) if unit == "s" => (rest.trim_end(), 0.001_f64),
            _ => match text.strip_suffix(unit.as_str()) {
                Some(rest) if !unit.is_empty() => (rest.trim_end(), 1.0),
                _ => (text.as_str(), 1.0),
            },
        };
        let number = match number.strip_suffix('%') {
            Some(rest) if self.reads_as_percent() => rest.trim_end(),
            _ => number,
        };
        let (digits, scale) = match number.strip_suffix('k') {
            Some(rest) => (rest.trim_end(), 1000.0_f64),
            None => (number, 1.0),
        };
        // In double precision, rounded once, so "375.1 ms" is the nearest
        // value to 0.3751 s. Either minus sign reads as one.
        let value = digits.replace('\u{2212}', "-").parse::<f64>().map_err(|_| bad)? * scale * unit_scale;
        let value = if self.options.share_of_range {
            (f64::from(self.min) + value / 100.0 * f64::from(self.max - self.min)) as f32
        } else if self.options.percent {
            // Divided in double precision, so "55%" is the nearest value
            // to 0.55, which reads "55%" again (percent_text).
            (value / 100.0) as f32
        } else {
            value as f32
        };
        // Rust reads "NaN" and "inf" as numbers. A player never means them.
        if value.is_finite() { Ok(value) } else { Err(bad) }
    }

    /// A typed value of a centred parameter: a plain number, the centre's
    /// word, or a side's word with a share of the way to its end, such as
    /// "dark 40%" or "thin 40". A side's longer typed word reads as its
    /// word, so "left 40" and "l 40" are the same. `text` is trimmed and in
    /// lower case.
    fn read_centred(&self, centred: &Centred, text: &str) -> Option<f32> {
        if text == centred.centre.to_lowercase() {
            return Some(0.0);
        }
        let share = |rest: &str| -> Option<f32> {
            let rest = rest.trim().replace('\u{2212}', "-");
            let digits = rest.strip_suffix('%').unwrap_or(&rest).trim_end();
            digits
                .parse::<f32>()
                .ok()
                .filter(|share| share.is_finite())
                .map(|share| share / 100.0)
        };
        // The longer word first: "left" starts with "l".
        let side = |typed: &str, word: &str| {
            [typed, word]
                .into_iter()
                .filter(|word| !word.is_empty())
                .find_map(|word| text.strip_prefix(word.to_lowercase().as_str()))
        };
        let value = if let Some(rest) = side(centred.below_typed, centred.below) {
            -share(rest)? * self.min.abs()
        } else if let Some(rest) = side(centred.above_typed, centred.above) {
            share(rest)? * self.max.abs()
        } else {
            text.replace('\u{2212}', "-").parse::<f32>().ok()?
        };
        value.is_finite().then_some(value)
    }

    /// A typed value of a parameter with mix words: a plain number, a word
    /// for an end or the middle, or a share of the way to the top, with or
    /// without the top's word, such as "70% ring", "70 ring", or "70%".
    /// `text` is trimmed and in lower case.
    fn read_mix(&self, words: &MixWords, text: &str) -> Option<f32> {
        let span = self.max - self.min;
        if text == words.dry.to_lowercase() {
            return Some(self.min);
        }
        if text == words.wet.to_lowercase() {
            return Some(self.max);
        }
        if text == words.middle.to_lowercase() {
            return Some(self.min + 0.5 * span);
        }
        let wet = words.wet.to_lowercase();
        let rest = text.strip_suffix(wet.as_str()).unwrap_or(text).trim_end();
        let shown = rest.replace('\u{2212}', "-");
        let value = match shown.strip_suffix('%') {
            Some(digits) => self.min + digits.trim_end().parse::<f32>().ok()? / 100.0 * span,
            // A bare number with the word is a share too: "70 ring".
            None if rest.len() < text.len() => self.min + shown.parse::<f32>().ok()? / 100.0 * span,
            None => shown.parse::<f32>().ok()?,
        };
        value.is_finite().then_some(value)
    }

    /// A value with mix words in words: the bottom's word at the bottom,
    /// the top's at the top, the middle's within `middle_width` of the
    /// middle, and between them the share of the way to the top, in whole
    /// percents from 1 to 99, with the top's word: "70% ring". Only the
    /// ends themselves read as the ends, as a centred value's centre does.
    fn mix_text(&self, words: &MixWords, value: f32) -> String {
        if value <= self.min {
            return words.dry.to_string();
        }
        if value >= self.max {
            return words.wet.to_string();
        }
        let share = f64::from(value - self.min) / f64::from(self.max - self.min);
        // A small allowance, so 0.48 and 0.52 typed in `f32` read as the
        // middle, as the spec's bounds say.
        if (share - 0.5).abs() <= f64::from(words.middle_width) + 1e-6 {
            return words.middle.to_string();
        }
        let percent = (share * 100.0).round().clamp(1.0, 99.0);
        format!("{percent}% {}", words.wet.to_lowercase())
    }

    /// A centred parameter's value in words: "Dark 40%", "Flat", or
    /// "Thin 40%", the share of the way from 0 to that side's end, in
    /// whole percents. Only exactly 0 reads as the centre: any other value
    /// reads at least 1%, because it is not the centre, and the module
    /// treats it as a turn (delay-effect.md, rule 18).
    fn centred_text(&self, centred: &Centred, value: f32) -> String {
        let (word, end) = if value < 0.0 {
            (centred.below, self.min)
        } else {
            (centred.above, self.max)
        };
        if value == 0.0 || end == 0.0 {
            return centred.centre.to_string();
        }
        let share = (f64::from(value) / f64::from(end) * 100.0).round().max(1.0);
        format!("{word} {share}%")
    }

    /// `number` with the unit's word: `one` for exactly 1, as "1 bit", and
    /// the unit otherwise, as "8 bits" ([`ParamSpec::reads_whole`]). The
    /// value field writes tenths with it, "7.6 bits", so it is shared.
    pub fn whole_text(&self, one: &str, number: f32) -> String {
        // Adding zero turns -0.0 into 0.0, so it never reads "-0 bits".
        let number = number + 0.0;
        let word = if number == 1.0 { one } else { self.unit };
        format!("{} {word}", number_text(number))
    }

    /// A value of this parameter with its unit, such as "1000 Hz", for help
    /// text. The in-app help and the generated pages share it.
    pub fn value_text(&self, value: f32) -> String {
        if let Some(word) = self.options.zero_word
            && value == 0.0
        {
            word.to_string()
        } else if let Some(word) = self.options.one_word
            && value == 1.0
        {
            // The saved 1 itself, not the top of a narrowed range, so a
            // surface control from 0 to 50% never reads the word at 50%.
            word.to_string()
        } else if self.options.note_name {
            note_text(value / 120.0)
        } else if let Some(centred) = self.options.centred {
            self.centred_text(centred, value)
        } else if let Some(words) = self.options.mix_words {
            self.mix_text(words, value)
        } else if let Some(span) = self.db_span() {
            whole_decibel_text(span * value)
        } else if let Some(one) = self.options.whole_one {
            self.whole_text(one, value.round())
        } else if self.options.share_of_range {
            let share = f64::from(value - self.min) / f64::from(self.max - self.min) * 100.0;
            // Adding zero turns -0.0 into 0.0, so it never reads "-0%".
            format!("{}%", share.round() + 0.0)
        } else if self.options.percent {
            super::percent_text(value)
        } else if self.options.mapping.reads_in_decibels() {
            decibel_text(value)
        } else if self.unit.is_empty() {
            number_text(value)
        } else {
            format!("{} {}", number_text(value), self.unit)
        }
    }

    /// The parameter's range in words, with its unit and options, such as
    /// "0.0005 to 10 s, logarithmic", for help text. A choice parameter's
    /// range is the choices it offers, such as "ADSR or AD"
    /// (port-and-parameter-text.md, Module names and summaries).
    pub fn range_text(&self) -> String {
        let mut text = if self.options.choices.is_empty() {
            let lowest = if self.options.mapping.reads_in_decibels() && self.options.zero_word.is_none() {
                "−∞".to_string()
            } else if self.options.centred.is_some()
                || self.options.mix_words.is_some()
                || self.db_span().is_some()
                || self.options.whole_one.is_some()
                || self.options.note_name
                || self.options.zero_word.is_some()
                || self.reads_as_percent()
            {
                self.value_text(self.min)
            } else {
                number_text(self.min)
            };
            let mut text = format!("{lowest} to {}", self.value_text(self.max));
            // A value that reads in another form than it is saved in gives
            // the saved range first, so a value written by hand means what
            // it says (port-and-parameter-text.md, Levels and saved values,
            // rule 6).
            if self.reads_other_than_saved() {
                text = format!(
                    "{} to {} (shown as {text})",
                    number_text(self.min),
                    number_text(self.max)
                );
            }
            if self.options.integer {
                text.push_str(", whole numbers");
            }
            if self.options.mapping == ParamMapping::Logarithmic {
                text.push_str(", logarithmic");
            }
            if self.options.mapping == ParamMapping::Fader {
                text.push_str(", fader taper");
            }
            // A time that reaches 0 says both parts of its travel: "0, or
            // 1 ms to 1 s, logarithmic".
            if let ParamMapping::Time { floor } = self.options.mapping {
                let floor = if floor < 1.0 {
                    format!("{} ms", number_text(floor * 1000.0))
                } else {
                    format!("{} s", number_text(floor))
                };
                text = format!("0, or {floor} to {}, logarithmic", self.value_text(self.max));
            }
            text
        } else {
            list_text(&self.offered_choices())
        };
        if let Some(default) = self.default_range() {
            let names: Vec<String> = self.options.ranges.iter().map(ToString::to_string).collect();
            text.push_str(&format!(". Control ranges {} (default {default})", names.join(", ")));
        }
        if self.is_transient() {
            text.push_str(", not saved");
        }
        text
    }

    /// The default value in words: the default choice's name for a choice
    /// parameter, otherwise the value with its unit.
    pub fn default_text(&self) -> String {
        let index = (self.default - self.min).round();
        match self.options.choices.get(index as usize).filter(|_| index >= 0.0) {
            Some(name) => (*name).to_string(),
            None => self.value_text(self.default),
        }
    }

    /// Reads the parameter in words around a centre at 0, such as "Dark 40%",
    /// "Flat", and "Thin 40%" ([`Centred`]). The registry refuses it on a
    /// parameter whose range does not run from below 0 to above it.
    pub const fn centred(mut self, words: &'static Centred) -> Self {
        self.options.centred = Some(words);
        self
    }

    /// Reads the parameter as a mix from one signal to another, with a
    /// named middle, such as "Dry", "AM", "70% ring", and "Ring"
    /// ([`MixWords`]). The registry refuses it beside choice names or any
    /// other kind of value text, with a word empty, or with a middle width
    /// not between 0 and 0.5.
    pub const fn mix_words(mut self, words: &'static MixWords) -> Self {
        self.options.mix_words = Some(words);
        self
    }

    /// Reads a value from 0 to 1 as a gain in whole dB, `span` dB at 1:
    /// "0 dB", "+9 dB", "+36 dB". A typed number is in dB too. The value
    /// itself stays 0 to 1, as a role's `drive` is.
    pub const fn reads_in_db(mut self, span: f32) -> Self {
        self.options.db_span = Some(DbSpan::Fixed(span));
        self
    }

    /// Reads a value from 0 to 1 as a gain in whole dB, as
    /// [`ParamSpec::reads_in_db`] does, with the span of the choice that
    /// parameter `param` holds: `spans[i]` dB at 1 for choice `i`. The
    /// registry checks that `param` is a choice of the same module with one
    /// span for each choice.
    pub const fn reads_in_db_per(mut self, param: &'static str, spans: &'static [f32]) -> Self {
        self.options.db_span = Some(DbSpan::PerChoice { param, spans });
        self
    }

    /// Gives the value the bounds `spans[i]` while parameter `param` holds
    /// choice `i` (ADR-0095). `min` and `max` stay the outer bounds.
    pub const fn bounds_per(mut self, param: &'static str, spans: &'static [(f32, f32)]) -> Self {
        self.options.bounds = Some(BoundsPerChoice { param, spans });
        self
    }

    /// Marks an absolute value, such as a note or a trigger level, whose
    /// knob arcs from its minimum even though its span holds 0
    /// (visual-system.md, Knobs).
    pub const fn arc_from_minimum(mut self) -> Self {
        self.options.arc_from_minimum = true;
        self
    }

    /// The same parameter, reading in dB with `span` dB at 1: a
    /// [`DbSpan::PerChoice`] spec resolved to one choice's span.
    pub const fn with_db_span(mut self, span: f32) -> Self {
        self.options.db_span = Some(DbSpan::Fixed(span));
        self
    }

    /// This parameter as each choice's span reads it, for a measure that
    /// takes no module's values, such as the widest text a control can
    /// show: one spec for each span of a [`DbSpan::PerChoice`], or this spec
    /// alone.
    pub fn each_db_span(&self) -> impl Iterator<Item = ParamSpec> + '_ {
        let spans = match self.options.db_span {
            Some(DbSpan::PerChoice { spans, .. }) => spans,
            _ => &[],
        };
        let own = spans.is_empty().then_some(*self);
        own.into_iter().chain(spans.iter().map(|&span| self.with_db_span(span)))
    }

    /// The span in dB a value of 1 reads as, when the parameter reads in
    /// dB, or `None`. A [`DbSpan::PerChoice`] that was not resolved through
    /// [`ModuleDescriptor::spec_at`] has no span: a debug build stops there,
    /// so a path that skips the module's values is found in a test, and a
    /// release build reads the value as a plain number.
    ///
    /// [`ModuleDescriptor::spec_at`]: crate::ModuleDescriptor::spec_at
    pub fn db_span(&self) -> Option<f32> {
        match self.options.db_span? {
            DbSpan::Fixed(span) => Some(span),
            DbSpan::PerChoice { param, .. } => {
                debug_assert!(
                    false,
                    "parameter `{}` reads in dB by `{param}`: resolve it with ModuleDescriptor::spec_at",
                    self.name
                );
                None
            }
        }
    }

    /// Reads a value that moves smoothly in whole units of its `unit`:
    /// "8 bits" at 7.6, and `one`, the unit's word for one, at 1: "1 bit".
    /// The value itself is not rounded, so a turn of the knob still moves
    /// it smoothly. A typed number is in the unit, with either word.
    pub const fn reads_whole(mut self, one: &'static str) -> Self {
        self.options.whole_one = Some(one);
        self
    }

    /// Reads and is typed as a note name: semitones from middle C, so 0
    /// reads "C4", 4 reads "E4", and 4.3 reads "E4 +30¢". A plain number typed in
    /// is still semitones. The value is saved as the number.
    pub const fn reads_as_note(mut self) -> Self {
        self.options.note_name = true;
        self
    }

    /// Reads a value of 0 as `word`, such as "All" for a MIDI channel where
    /// 0 listens to every channel. Typing the word sets 0. On a parameter in
    /// decibels the word takes the place of "−∞ dB", such as "Off" for a
    /// noise that 0 turns off, and a typed "-inf" still sets 0.
    pub const fn reads_zero_as(mut self, word: &'static str) -> Self {
        self.options.zero_word = Some(word);
        self
    }

    /// Reads a saved value of exactly 1 as `word`, on a percent from 0 to 1
    /// whose top is a setting of its own, such as "Full" for the Delay's
    /// Ping-pong. Typing the word sets 1, and every other value reads as its
    /// percent: 0.996 reads "100%" (port-and-parameter-text.md, rule 8).
    pub const fn reads_one_as(mut self, word: &'static str) -> Self {
        self.options.one_word = Some(word);
        self
    }

    /// Shows the value with `digits` decimals on the tile and in the field,
    /// for a value typed from a book or a design tool rather than swept
    /// (control-ranges.md, Showing the value).
    pub const fn typed(mut self, digits: u8) -> Self {
        self.options.typed_digits = Some(digits);
        self
    }

    /// Marks the parameter as a whole number.
    pub const fn integer(mut self) -> Self {
        self.options.integer = true;
        self
    }

    /// Gives the parameter's row in the inspector a "Set to now" button that
    /// copies the module's display value `display` into it, such as the place
    /// of an LFO's wave into its Start. The registry refuses a name the
    /// module does not display, and a whole-number parameter.
    pub const fn set_to_now(mut self, display: &'static str) -> Self {
        self.options.now = Some(display);
        self
    }

    /// Reads and is typed as a percent, the value times 100, for a value
    /// that is a share of a whole, saved 0 to 1 or -1 to 1, such as where a
    /// loop starts in a recording: 0.25 reads "25%", and -0.95 reads "-95%"
    /// (port-and-parameter-text.md, Levels and saved values).
    pub const fn percent(mut self) -> Self {
        self.options.percent = true;
        self
    }

    /// Reads as a percent, as [`ParamSpec::percent`] does, of the way
    /// `way` names: the field shows "70%", and its hover text and spoken
    /// value "70% A", since a percent alone does not say which way. The
    /// ends read the same, "0% A" and "100% A" (module-faces.md, The fork
    /// form).
    pub const fn share_of(mut self, way: &'static str) -> Self {
        self.options.percent = true;
        self.options.way = Some(way);
        self
    }

    /// The value in the words a hover text and a screen reader say: the
    /// shown `text` and, for a share of a way, that way: "70% A".
    pub fn value_words(&self, text: &str) -> String {
        match self.options.way {
            Some(way) => format!("{text} {way}"),
            None => text.to_string(),
        }
    }

    /// Shows the value's sign at 0 and above too, "+0.50", for a bipolar
    /// value whose range runs below 0, such as an LFO's offset
    /// ([`ParamOptions::signed`]). The registry refuses it on a range that
    /// does not run below 0, and beside names, words, or a note name.
    pub const fn signed(mut self) -> Self {
        self.options.signed = true;
        self
    }

    /// Maps the parameter logarithmically, for frequencies and times.
    pub const fn logarithmic(mut self) -> Self {
        self.options.mapping = ParamMapping::Logarithmic;
        self
    }

    /// Maps the parameter in decibels, for gains and levels, with the floor
    /// at −60 dB. The value stays a linear gain.
    pub const fn decibels(mut self) -> Self {
        self.options.mapping = ParamMapping::Decibels {
            floor: DEFAULT_DECIBEL_FLOOR,
        };
        self
    }

    /// Maps the parameter in decibels, as [`decibels`](Self::decibels) does,
    /// with the floor at `floor` dB.
    pub const fn decibels_from(mut self, floor: f32) -> Self {
        self.options.mapping = ParamMapping::Decibels { floor };
        self
    }

    /// Maps a gain on a mixing fader's taper ([`ParamMapping::Fader`]).
    pub const fn fader(mut self) -> Self {
        self.options.mapping = ParamMapping::Fader;
        self
    }

    /// Maps a time in seconds that must reach 0: 0 at the bottom of the
    /// travel, then logarithmic from 1 ms ([`TIME_FLOOR`]) to the maximum.
    pub const fn time(mut self) -> Self {
        self.options.mapping = ParamMapping::Time { floor: TIME_FLOOR };
        self
    }

    /// Smooths the base value over about `seconds` while the parameter is
    /// modulated. The time is the same one-pole glide modules already use
    /// for an unmodulated knob.
    pub const fn smooth(mut self, seconds: f32) -> Self {
        self.options.smooth_seconds = seconds;
        self
    }

    /// Marks the parameter as transient: a live gesture that the patch does
    /// not save (`docs/design/transient-params.md`).
    pub const fn transient(mut self) -> Self {
        self.options.transient = true;
        self
    }

    /// Marks a choice as taking no modulation, though a MIDI mapping can
    /// still drive it ([`ParamOptions::unmodulated`]).
    pub const fn unmodulated(mut self) -> Self {
        self.options.unmodulated = true;
        self
    }

    /// True if the parameter is [transient](Self::transient).
    pub const fn is_transient(&self) -> bool {
        self.options.transient
    }

    /// Names each value of a whole-number parameter, from `min` up: one name
    /// per value, so `max - min + 1` names. The registry refuses names on a
    /// parameter that is not whole-number, a count that does not match, and
    /// an empty name. Spec: `docs/design/panels.md`, Choice names.
    pub const fn choices(mut self, names: &'static [&'static str]) -> Self {
        self.options.choices = names;
        self
    }

    /// Holds back the choices at `places`, counted from 0: every list skips
    /// them, and a value that is already there still plays and shows its
    /// name. The registry refuses a place the parameter does not have, a
    /// place given twice, a parameter without choice names, one filtered by
    /// a count, and a default that is held back while another choice is
    /// offered. Spec: `docs/design/panels.md`, Choices held back.
    pub const fn held_back(mut self, places: &'static [u32]) -> Self {
        self.options.held_back = places;
        self
    }

    /// True when every choice is held back, which holds back the whole
    /// module ([`ModuleDescriptor::is_held_back`](super::ModuleDescriptor::is_held_back)).
    pub fn holds_every_choice(&self) -> bool {
        let choices = self.options.choices.len();
        choices > 0 && (0..choices).all(|place| self.options.held_back.contains(&(place as u32)))
    }

    /// The places in the choices that a list leaves out while the value is
    /// at another place. Empty when every choice is held back: a player who
    /// has such a module picks from all of them, since a list of one would
    /// be of no use.
    pub fn left_out_choices(&self) -> &'static [u32] {
        if self.holds_every_choice() {
            &[]
        } else {
            self.options.held_back
        }
    }

    /// The names a list offers, whatever the value is now.
    pub fn offered_choices(&self) -> Vec<&'static str> {
        let left_out = self.left_out_choices();
        let choices = self.options.choices.iter().enumerate();
        choices
            .filter(|(place, _)| !left_out.contains(&(*place as u32)))
            .map(|(_, name)| *name)
            .collect()
    }

    /// True for a whole number from 0 to 1 whose names are exactly Off and
    /// On: a switch in the inspector, and a toggle where a panel is derived.
    /// Spec: `docs/design/panels.md`, Choice names.
    pub fn is_off_on(&self) -> bool {
        self.options.integer && self.min == 0.0 && self.max == 1.0 && self.options.choices == ["Off", "On"]
    }

    /// Shows the parameter's widget only while the choice parameter `param`
    /// holds one of `choices`, counted from 0 (ADR-0030). The inspector
    /// still lists it. The registry refuses a `param` that is missing or
    /// has no choice names, and a choice it does not have.
    pub const fn shown_when(mut self, param: &'static str, choices: &'static [u32]) -> Self {
        self.options.shown_when = Some(ShownWhen::new(param, choices));
        self
    }

    /// Shows the parameter's widget under a second condition too: while the
    /// choice parameter `param` holds one of `choices`, whatever the
    /// condition of [`ParamSpec::shown_when`] says. It comes after that
    /// call, and the registry checks it the same way.
    ///
    /// # Panics
    ///
    /// At compile time, with no [`ParamSpec::shown_when`] before it: a
    /// widget with no condition always shows.
    pub const fn or_when(mut self, param: &'static str, choices: &'static [u32]) -> Self {
        let Some(when) = &mut self.options.shown_when else {
            panic!("`or_when` comes after `shown_when`");
        };
        when.or = Some((param, choices));
        self
    }

    /// Says what `input` plays while unplugged under each choice of this
    /// parameter, one entry per choice, empty where the input reads its
    /// default (ADR-0066). `unused` names the other inputs and parameters
    /// a cable in `input` leaves unused. The inspector, the port's hover
    /// text, and the screen reader say both. The registry refuses an input
    /// the module does not have, a parameter without choice names, a count
    /// that does not match them, and an unused name the module does not
    /// have.
    pub const fn unplugged(
        mut self,
        input: &'static str,
        plays: &'static [&'static str],
        unused: &'static [&'static str],
    ) -> Self {
        self.options.unplugged = Some(Unplugged {
            input,
            plays,
            cabled: MODE_CABLED,
            unused,
        });
        self
    }

    /// Says what `input` plays while unplugged, for a parameter with no
    /// choice names that sets that source, such as the Ring Modulator's
    /// Frequency, which sets its own sine (ADR-0078). `plays` has one
    /// entry, in words that follow "Not connected, ", such as "plays its
    /// own sine". `cabled` says what a cable does, in words that follow
    /// "Connected, ", such as "replaces the own sine". `unused` names the
    /// other inputs and parameters a cable leaves unused; this parameter
    /// is always one. The registry refuses an input the module does not
    /// have, a parameter with choice names, a `plays` that is not one
    /// entry, empty words, and an unused name the module does not have.
    pub const fn sets_unplugged(
        mut self,
        input: &'static str,
        plays: &'static [&'static str],
        cabled: &'static str,
        unused: &'static [&'static str],
    ) -> Self {
        self.options.unplugged = Some(Unplugged {
            input,
            plays,
            cabled,
            unused,
        });
        self
    }

    /// Makes one arrow key press on a number widget add `step`, in the
    /// parameter's unit. The registry refuses it on a whole-number or
    /// logarithmic parameter.
    pub const fn key_step(mut self, step: f32) -> Self {
        self.options.key_step = Some(step);
        self
    }

    /// Offers `ranges` for the control, from the smallest up, and starts
    /// with `default`. The registry refuses ranges outside `min` and `max`,
    /// a range with `min >= max`, a default not in the list, a default value
    /// outside the default range, and ranges on a logarithmic or
    /// whole-number parameter. Spec: `docs/design/control-ranges.md`.
    pub const fn ranges(mut self, ranges: &'static [ParamRange], default: ParamRange) -> Self {
        self.options.ranges = ranges;
        self.options.default_range = Some(default);
        self
    }

    /// The range a new module starts with, if the parameter offers ranges.
    pub fn default_range(&self) -> Option<ParamRange> {
        if self.options.ranges.is_empty() {
            None
        } else {
            self.options.default_range
        }
    }

    /// This parameter with its control limited to `range`: `min` and `max`
    /// become the range's bounds, and the default is clamped into it. Every
    /// user of the control maps through the result, so the inspector, the
    /// tile knob, MIDI, and the engine's modulation agree (rule 4).
    #[must_use]
    pub fn in_range(&self, range: ParamRange) -> Self {
        let mut spec = *self;
        spec.min = range.min;
        spec.max = range.max;
        spec.default = self.default.clamp(range.min, range.max);
        spec
    }

    /// The same parameter, read and typed as a percent of its range, when
    /// that says more than the number: it has no unit, no names, and is
    /// linear and not a whole number, and this spec's range is narrower than
    /// `full`, the parameter's own (panels.md, Values on the front panel). A
    /// range that goes below 0 keeps its numbers: a share would read "50%"
    /// where the value is 0. A parameter whose descriptor reads in percent
    /// keeps its own percent, the value times 100, at any range, so what it
    /// shows is what typing reads.
    pub fn as_share(&self, full: &ParamSpec) -> Self {
        let mut spec = *self;
        let plain = self.unit.is_empty()
            && self.options.mapping == ParamMapping::Linear
            && !self.options.integer
            && self.options.choices.is_empty();
        let narrower = self.min < self.max && (self.max - self.min) < (full.max - full.min);
        spec.options.percent = full.options.percent;
        spec.options.share_of_range = !full.options.percent && plain && narrower && self.min >= 0.0;
        // Mix words name places on the full range, so a narrowed range
        // reads as a share of itself instead: its bottom is not the dry
        // signal, and its middle is not the AM point.
        if spec.options.share_of_range {
            spec.options.mix_words = None;
        }
        spec
    }

    /// True when the value reads in another form than the number saved in a
    /// patch file: in dB by the decibel mapping or a dB span, as a percent,
    /// or in centred or mix words.
    pub fn reads_other_than_saved(&self) -> bool {
        self.options.mapping.reads_in_decibels()
            || self.reads_as_percent()
            || self.options.centred.is_some()
            || self.options.mix_words.is_some()
            || self.options.db_span.is_some()
            || self.options.note_name
            || self.options.zero_word.is_some()
    }

    /// True when the value reads and is typed as a percent, of either kind:
    /// the value times 100, or the place in a narrowed range.
    pub const fn reads_as_percent(&self) -> bool {
        self.options.percent || self.options.share_of_range
    }

    /// The smallest range in the list that holds `value`: the first one, as
    /// the list goes from the smallest up. `None` if none does, or the
    /// parameter offers no ranges.
    pub fn smallest_range_holding(&self, value: f32) -> Option<ParamRange> {
        self.options.ranges.iter().copied().find(|range| range.contains(value))
    }

    /// The range a loaded module gets for this parameter (rule 7), and
    /// whether the loader reports it. Ranges never change a saved value.
    ///
    /// No saved range: the default range if `value` fits, else the
    /// smallest that holds it, with no report. A saved range in the list
    /// that holds `value` is kept. Any other saved range gets the smallest
    /// range that holds `value`, and a report. `value` must already be
    /// clamped to `min` and `max`. `None` if the parameter offers no ranges.
    pub fn load_range(&self, saved: Option<ParamRange>, value: f32) -> Option<(ParamRange, bool)> {
        let default = self.default_range()?;
        let fallback = self
            .smallest_range_holding(value)
            .unwrap_or(ParamRange::new(self.min, self.max));
        Some(match saved {
            None if default.contains(value) => (default, false),
            None => (fallback, false),
            Some(range) if self.options.ranges.contains(&range) && range.contains(value) => (range, false),
            Some(_) => (fallback, true),
        })
    }

    /// Checks the ranges, as the registry does (rules 2 and 3).
    pub fn check_ranges(&self) -> Result<(), String> {
        let ranges = self.options.ranges;
        if ranges.is_empty() {
            return Ok(());
        }
        let problem = |text: &str| Err(format!("parameter `{}`: {text}", self.name));
        if self.options.integer || self.options.mapping != ParamMapping::Linear {
            return problem("only linear parameters that are not whole numbers can offer ranges");
        }
        for range in ranges {
            if range.min.is_nan() || range.max.is_nan() || range.min >= range.max {
                return problem(&format!("range {range} has a minimum that is not below its maximum"));
            }
            if range.min < self.min || range.max > self.max {
                return problem(&format!(
                    "range {range} is outside the parameter's {} to {}",
                    self.min, self.max
                ));
            }
        }
        let Some(default) = self.options.default_range.filter(|d| ranges.contains(d)) else {
            return problem("the default range is not in the list");
        };
        if !default.contains(self.default) {
            return problem(&format!(
                "the default value {} is outside the default range {default}",
                self.default
            ));
        }
        Ok(())
    }

    /// The name of `value`, if this parameter names its values. The value
    /// is clamped and rounded first, as by [`ParamSpec::clamp`].
    pub fn choice_name(&self, value: f32) -> Option<&'static str> {
        let index = self.clamp(value) - self.min;
        if self.options.choices.is_empty() || !index.is_finite() || index < 0.0 {
            return None;
        }
        self.options.choices.get(index as usize).copied()
    }

    /// Offers earlier choices above one voice and later choices at one voice.
    pub const fn choices_by_count(mut self, param: &'static str, split: usize) -> Self {
        self.options.count_choices = Some(CountChoices { param, split });
        self
    }

    /// The value a count-filtered control shows for `value`: `value` when it
    /// is one of this spec's choices, else the first one offered. Call it on
    /// the spec `ModuleDescriptor::control_spec` gives. For any other spec it
    /// returns `value`. This matches the allocator's fallback
    /// (`Mode::for_capacity`), so the control shows the mode that plays.
    pub fn effective_choice(&self, value: f32) -> f32 {
        if self.options.count_choices.is_some() && !(self.min..=self.max).contains(&value) {
            self.min
        } else {
            value
        }
    }

    /// Control-only view of the choice list. Processing retains the full parameter.
    pub fn for_count(mut self, count: f32) -> Self {
        if let Some(filter) = self.options.count_choices {
            let (start, end) = if count <= 1.0 {
                (filter.split, self.options.choices.len())
            } else {
                (0, filter.split)
            };
            self.options.choices = &self.options.choices[start..end];
            self.min += start as f32;
            self.max = self.min + (end - start - 1) as f32;
            self.default = self.min;
        }
        self
    }

    /// Clamps a value into range, rounding whole-number parameters.
    /// NaN becomes the default. A time mapping snaps a value between 0 and
    /// its floor to 0 ([`ParamMapping::Time`]). It only compares, so the
    /// engine may call it on every sample.
    pub fn clamp(&self, value: f32) -> f32 {
        if value.is_nan() {
            self.default
        } else if self.options.integer {
            value.round().clamp(self.min, self.max)
        } else if let ParamMapping::Time { floor } = self.options.mapping
            && value < floor
            && self.max > floor
        {
            self.min
        } else {
            value.clamp(self.min, self.max)
        }
    }

    /// Where a decibel mapping's straight line in dB starts, in dB: its
    /// floor, or the minimum's level when a narrowed range starts above the
    /// floor, so the whole travel moves the value. `None` when the maximum
    /// is at or below the floor: the range is then mapped linearly.
    fn decibel_low(&self, floor: f32) -> Option<f32> {
        let top = gain_to_db(self.max);
        (top > floor).then(|| gain_to_db(self.min).max(floor))
    }

    /// Where a time mapping's logarithmic part starts, in seconds: its
    /// floor, or the minimum when a narrowed range starts above the floor,
    /// so the whole travel moves the value. `None` when the maximum is at or
    /// below the floor: the range is then mapped linearly.
    fn time_low(&self, floor: f32) -> Option<f32> {
        (self.max > floor).then(|| self.min.max(floor))
    }

    /// Maps a value to its control's position, from 0 to 1. The value is
    /// clamped first, as by [`ParamSpec::clamp`].
    pub fn normalize(&self, value: f32) -> f32 {
        let value = self.clamp(value);
        if self.max <= self.min {
            return 0.0;
        }
        let position = match self.options.mapping {
            ParamMapping::Linear => (value - self.min) / (self.max - self.min),
            ParamMapping::Logarithmic => (octaves(value, self.min) / octaves(self.max, self.min)) as f32,
            // A gain of 0 reads as negative infinity, so it clamps to 0 below.
            ParamMapping::Decibels { floor } => match self.decibel_low(floor) {
                Some(low) => (gain_to_db(value) - low) / (gain_to_db(self.max) - low),
                None => (value - self.min) / (self.max - self.min),
            },
            ParamMapping::Fader => fader_position(value, self.max),
            ParamMapping::Time { floor } => match self.time_low(floor) {
                // The clamp above made any value below the floor the
                // minimum, which is the bottom.
                Some(low) if value < low => 0.0,
                Some(low) => (octaves(value, low) / octaves(self.max, low)) as f32,
                None => (value - self.min) / (self.max - self.min),
            },
        };
        position.clamp(0.0, 1.0)
    }

    /// Maps a control's position, from 0 to 1, to a value. The position is
    /// clamped to 0 to 1, and the result is in range and rounded for whole
    /// numbers, as by [`ParamSpec::clamp`]. NaN gives the default.
    ///
    /// Code that maps every sample keeps a [`ParamSpec::mapper`] instead: it gives
    /// the same value, to the last bit, for less work.
    pub fn denormalize(&self, position: f32) -> f32 {
        self.mapper().denormalize(position)
    }

    /// This parameter's [`denormalize`](Self::denormalize) with what does not
    /// change worked out once, for code that maps every sample. Make a new one when
    /// the bounds change.
    pub fn mapper(&self) -> ParamMapper {
        ParamMapper {
            spec: *self,
            low: match self.options.mapping {
                ParamMapping::Decibels { floor } => self.decibel_low(floor),
                ParamMapping::Time { floor } => self.time_low(floor),
                _ => None,
            },
            span: match self.options.mapping {
                ParamMapping::Linear => f64::from(self.max - self.min),
                ParamMapping::Logarithmic => octaves(self.max, self.min),
                ParamMapping::Decibels { floor } => match self.decibel_low(floor) {
                    Some(low) => f64::from(gain_to_db(self.max) - low),
                    None => f64::from(self.max - self.min),
                },
                ParamMapping::Time { floor } => match self.time_low(floor) {
                    Some(low) => octaves(self.max, low),
                    None => f64::from(self.max - self.min),
                },
                ParamMapping::Fader => 0.0,
            },
        }
    }
}

/// Maps a control's position to a parameter's value, as
/// [`ParamSpec::denormalize`] does. Made by [`ParamSpec::mapper`], which takes the
/// one logarithm a mapping needs, so each sample pays for one power only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamMapper {
    /// The parameter, with the bounds of its selected range.
    spec: ParamSpec,
    /// Where a decibel or time mapping's curve starts: in dB for a decibel
    /// one, in seconds for a time one. `None` for the other mappings, and
    /// for a narrowed range mapped linearly (`ParamSpec::decibel_low`,
    /// `ParamSpec::time_low`).
    low: Option<f32>,
    /// The whole travel: in the parameter's units for a linear mapping or a
    /// narrowed range mapped linearly, in octaves for a logarithmic one and a
    /// time one (from where its curve starts), and in dB for a decibel one.
    /// Octaves need the double precision: a rounding step there is multiplied
    /// by the value, so a wide range in single precision is off by more than a
    /// millionth. The others hold an `f32` exactly.
    span: f64,
}

impl ParamMapper {
    /// The parameter it maps, with the bounds of its selected range.
    #[inline]
    pub fn spec(&self) -> &ParamSpec {
        &self.spec
    }

    /// The value at `position`. See [`ParamSpec::denormalize`].
    #[inline]
    pub fn denormalize(&self, position: f32) -> f32 {
        let spec = &self.spec;
        if position.is_nan() {
            return spec.default;
        }
        let t = position.clamp(0.0, 1.0);
        let value = match spec.options.mapping {
            ParamMapping::Linear => spec.min + t * self.span as f32,
            // The ends of the travel are exactly the bounds, with no rounding
            // from going through octaves or dB and back.
            ParamMapping::Logarithmic if t == 0.0 => spec.min,
            ParamMapping::Logarithmic if t == 1.0 => spec.max,
            ParamMapping::Logarithmic => spec.min * kudelma_dsp::exact::exp2_wide(f64::from(t) * self.span),
            ParamMapping::Decibels { .. } | ParamMapping::Time { .. } if t == 0.0 => spec.min,
            ParamMapping::Decibels { .. } | ParamMapping::Time { .. } if t == 1.0 => spec.max,
            ParamMapping::Decibels { .. } => match self.low {
                Some(low) => db_to_gain(low + t * self.span as f32),
                None => spec.min + t * self.span as f32,
            },
            ParamMapping::Time { .. } => match self.low {
                Some(low) => low * kudelma_dsp::exact::exp2_wide(f64::from(t) * self.span),
                None => spec.min + t * self.span as f32,
            },
            ParamMapping::Fader if t == 1.0 => spec.max,
            ParamMapping::Fader => fader_gain(t, spec.max),
        };
        spec.clamp(value)
    }
}

mod check;
mod shown_when;

pub use shown_when::ShownWhen;

#[cfg(test)]
mod tests;
