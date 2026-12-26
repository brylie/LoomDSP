//! Static module descriptions.

#![expect(
    clippy::panic,
    reason = "a descriptor is checked when it builds or loads, before any audio runs; a bad one stops the build"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "edge: checks and reads a descriptor's own panel and face data (ADR-0080)"
)]

mod category;
mod data;
mod display;
mod face;
mod format;
mod key;
mod lint;
mod panel;
mod param;
mod port;
mod reference;
mod seconds;

pub use category::{CATEGORIES, Category, category_by_slug};
pub use data::{
    BufferSpec, CurveMarker, CurveSpec, DataDefault, DataKind, DataSlotSpec, LaneKind, MAX_BUFFER_SECONDS,
    MAX_DATA_SLOTS, MAX_MARKERS, MAX_TABLE_FRAMES, MAX_TEXT_CHARS, MAX_WAVETABLE_SAMPLES, MarkerFlag, PatternSpec,
    TextSpec, WAVETABLE_FRAME, builtin_level_samples, wavetable_default_length, wavetable_frames,
    wavetable_length_choices, wavetable_length_problem, wavetable_level_samples,
};
pub use display::{DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, MAX_DISPLAYS, MAX_VOICE_VALUES};
pub use face::{
    BarDraw, BodyShape, BodyTone, BodyTones, BodyWords, CHAIN_NOTES, ChainState, ChoicePlace, ChordKeysState, Contour,
    ContourAxis, ContourDraw, ContourPart, ContourStage, DrawnCycle, FACE_ROWS, FaceDraw, FaceKind, FaceSpec, FanDraw,
    Followed, ForkDraw, Handle, HandleStand, ImageView, LampCells, LampLit, LampWords, LampsDraw, LevelForm, LineForm,
    LineValue, MAX_PARTS, MAX_TONES, MAX_TRACE_LINES, Magnitude, MarkLook, NOTE_SPANS, NoteBar, NotePicture, NotePlace,
    NoteRun, NoteSteps, NoteWords, NotesDraw, NotesInput, PartCells, PartOf, PartsDraw, PitchJoin, PitchLine,
    PitchLineDraw, PitchLineInput, ROW_STEPS, RUNNERS, ResponseAxis, ResponseContext, ResponseLevels, ResponsePeaks,
    ResponseTurns, RingForm, RowsDraw, RowsState, Ruler, RulerUnit, SLICE_AFTER, SLICE_BEFORE, SLICE_COLUMNS,
    SLICE_SCALES, STATE_PATH_POINTS, STATE_PATH_STEP, SignalForm, SliceDraw, SliceMode, SliceState, Slope, SlopesDraw,
    SplitDots, SplitDraw, SplitsDraw, StandAt, StateArms, StateDraw, StateHandle, StateImage, StateLive, StateLook,
    StateNow, StatePath, StatePlace, StateRule, StateRun, StateShape, StateView, Stem, StemKind, StemTones, StemsDraw,
    StemsState, StepPattern, SweepDraw, TRACE_SECONDS, Tail, TapsPicture, TapsStems, TapsSweep, TapsTime, Tempo, Tone,
    TraceDraw, TraceFrom, TraceLine, TraceLook, TraceMark, TraceMarks, TraceRange, TransferDraw, TransferForm,
    VoiceCell, VoiceCells, VoiceFan, VoicesDraw, WaveCapture, WaveCycle, WaveStack, WaveformDraw, no_marks,
    slice_scale,
};
pub use format::{
    CHORD_NAMES, SHARP_NAMES, decibel_text, minus_signs, near_note_text, note_text, note_text_in, number_text,
    percent_points, percent_text, shown_number,
};
pub use key::{DataKey, DisplayKey, InputKey, OutputKey, ParamKey};
pub use lint::{MissingText, SpecKind, Undocumented, assert_documented};
pub use panel::{
    BAR_UNITS, ButtonMode, CELL_UNITS, CURVE_MIN, CURVE_SNAP, ChordField, Crossing, CrossingSpec, CurveSnap,
    CurveWidget, DrivenBy, GridLane, GridLayout, GridSpec, GridUnit, KEYS_IN_WIDGET, LabelSpec, MAX_ACROSS, MAX_BARS,
    MAX_RING_LANES, MAX_RING_STEPS, MAX_SELECT_VALUES, OutputBands, Panel, PanelRead, PanelSpan, PanelStatus,
    PanelText, PortSymbol, SoundingLevel, StatusLine, Symbol, Turns, Widget, WidgetKind, XY_LONGEST_TRAIL,
    XY_SHORTEST_TRAIL, XyTrail, closed_lines, control_takes_modulation,
};
pub use param::{
    BoundsPerChoice, Centred, CountChoices, DbSpan, InputLabels, MixWords, NotANumber, ParamMapper, ParamMapping,
    ParamOptions, ParamRange, ParamSpec, ShownWhen, TIME_FLOOR, Unplugged,
};
pub use port::{Channels, Polarity, PortDefault, PortRange, PortSpec};
pub use reference::{ExampleError, ParamRef, PortRef, Reference, example_in};
pub use seconds::{read_long_time, seconds_text};

use crate::module::Module;

/// Settings passed to a module factory.
#[derive(Debug, Clone, Copy)]
pub struct ModuleConfig {
    /// Sample rate in Hz.
    pub sample_rate: f32,
    /// Largest number of frames the module will be asked to process at once.
    pub max_block: usize,
}

/// Builds a fresh DSP module for an engine configuration.
pub type ModuleFactory = fn(&ModuleConfig) -> Box<dyn Module>;

/// How the engine runs a module.
#[derive(Clone, Copy)]
pub enum ModuleRole {
    /// A normal module created by this factory.
    Dsp(ModuleFactory),
    /// The patch's clock controls and signals, backed by a DSP module.
    Transport {
        /// Creates the Transport module.
        create: ModuleFactory,
        /// The gate input that can override the Run parameter.
        run_input: usize,
    },
    /// The patch's Scale and Tuning module, backed by a DSP module
    /// (`docs/design/scale-and-tuning.md`). The compiler builds the patch's
    /// tables from it, and runs every module that follows the patch scale
    /// after it (the follow edge, ADR-0033).
    Scale {
        /// Creates the module.
        create: ModuleFactory,
        /// The output that gives the active scale's index for each frame,
        /// from 0. It never carries more than one voice.
        output: usize,
        /// Builds the patch's tables from the module's parameters and data.
        tables: crate::ScaleTablesFn,
    },
    /// A one-sample delay, handled by the engine itself. It can break
    /// feedback loops without adding extra delay (ADR-0002).
    /// It has one input and one output. With no instance of its own, it
    /// takes no parameters, display values, or data slots.
    UnitDelay,
    /// Sends its two inputs (left, right) to the engine output.
    /// It has one stereo input and no outputs. The engine adds its input to
    /// the output, times the level its instance works out
    /// ([`Module::output_level`](crate::Module::output_level)), before the
    /// output safety stage. With no factory it plays at full level, and like
    /// the unit delay has no parameters, display values, or data slots.
    AudioOutput(Option<ModuleFactory>),
    /// One end of a named link, a Send or a Receive (ADR-0083). The control
    /// thread joins the two ends as a cable before it compiles the graph, so
    /// neither runs while joined. An unjoined Receive runs, and outputs 0.
    /// Its first data slot is a text slot that holds the link's name.
    Link {
        /// Creates the module, for a Receive that runs unjoined.
        create: ModuleFactory,
        /// Which end it is.
        end: LinkEnd,
    },
}

/// Which end of a named link a module is (ADR-0083).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkEnd {
    /// Takes a signal at its one input, and has no outputs.
    Send,
    /// Gives the signal of the Send of its name at its one output, and has
    /// no inputs.
    Receive,
}

impl ModuleRole {
    /// The factory for a role implemented by a module instance.
    pub const fn factory(self) -> Option<ModuleFactory> {
        match self {
            Self::Dsp(create)
            | Self::Transport { create, .. }
            | Self::Scale { create, .. }
            | Self::Link { create, .. } => Some(create),
            Self::AudioOutput(create) => create,
            Self::UnitDelay => None,
        }
    }

    /// The Transport's Run input, when this is a Transport role.
    pub const fn transport_run_input(self) -> Option<usize> {
        match self {
            Self::Transport { run_input, .. } => Some(run_input),
            _ => None,
        }
    }

    /// Which end of a named link this is, for a Send or a Receive.
    pub const fn link(self) -> Option<LinkEnd> {
        match self {
            Self::Link { end, .. } => Some(end),
            _ => None,
        }
    }

    /// Whether this role drives the patch's shared transport.
    pub const fn is_transport(self) -> bool {
        matches!(self, Self::Transport { .. })
    }

    /// Whether this role is the patch's Scale and Tuning module.
    pub const fn is_scale(self) -> bool {
        matches!(self, Self::Scale { .. })
    }

    /// The Scale and Tuning module's active-scale output and its tables
    /// builder, when this is that role.
    pub const fn scale(self) -> Option<(usize, crate::ScaleTablesFn)> {
        match self {
            Self::Scale { output, tables, .. } => Some((output, tables)),
            _ => None,
        }
    }
}

impl std::fmt::Debug for ModuleRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModuleRole::Dsp(_) => f.write_str("Dsp"),
            ModuleRole::Transport { .. } => f.write_str("Transport"),
            ModuleRole::Scale { .. } => f.write_str("Scale"),
            ModuleRole::UnitDelay => f.write_str("UnitDelay"),
            ModuleRole::AudioOutput(_) => f.write_str("AudioOutput"),
            ModuleRole::Link { end, .. } => write!(f, "Link({end:?})"),
        }
    }
}

/// One of the eight groups a module belongs to (ADR-0029). It sets the
/// icon on the tile's header (`Family::icon`) and the module's place in
/// the browser; no family has a colour (ADR-0052). The descriptor's
/// `category` stays as a finer label for search and help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    /// Oscillators, noise, and other sound makers.
    Sources,
    /// Filters, shapers, delays, and other processors.
    FiltersAndEffects,
    /// Envelopes, LFOs, and random sources that move parameters.
    Modulation,
    /// The transport, clocks, phase, gates, and sequencers.
    TimeAndRhythm,
    /// Pitches, scales, and note effects.
    NotesAndPitch,
    /// Arithmetic, comparison, and gate logic.
    LogicAndMath,
    /// Levels, mixing, routing, and utilities that shape any signal.
    LevelAndRouting,
    /// Audio and MIDI in and out, displays, and controls for the player.
    Interface,
}

impl Family {
    /// Every family, in browser order.
    pub const ALL: [Self; 8] = [
        Self::Sources,
        Self::FiltersAndEffects,
        Self::Modulation,
        Self::TimeAndRhythm,
        Self::NotesAndPitch,
        Self::LogicAndMath,
        Self::LevelAndRouting,
        Self::Interface,
    ];

    /// The name of the family's icon. The engine core keeps the name only;
    /// the style definition holds the drawing under it (`kudelma-style`'s
    /// `icons`; visual-system.md, The icons' path data; ADR-0052).
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Sources => "sources",
            Self::FiltersAndEffects => "filters_and_effects",
            Self::Modulation => "modulation",
            Self::TimeAndRhythm => "time_and_rhythm",
            Self::NotesAndPitch => "notes_and_pitch",
            Self::LogicAndMath => "logic_and_math",
            Self::LevelAndRouting => "level_and_routing",
            Self::Interface => "interface",
        }
    }

    /// The name users see.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sources => "Sources",
            Self::FiltersAndEffects => "Filters and effects",
            Self::Modulation => "Modulation",
            Self::TimeAndRhythm => "Time and rhythm",
            Self::NotesAndPitch => "Notes and pitch",
            Self::LogicAndMath => "Logic and math",
            Self::LevelAndRouting => "Level and routing",
            Self::Interface => "Interface",
        }
    }
}

/// Everything the engine and editor need to know about a module type.
#[derive(Debug)]
pub struct ModuleDescriptor {
    /// Stable, namespaced ID, for example `"core.osc.oscillator"`.
    pub id: &'static str,
    /// Version of the module's ports and parameters. Increase it when they
    /// change in a way that needs a patch migration.
    pub version: u32,
    /// Display name.
    pub name: &'static str,
    /// A finer label than the family, for search and help.
    pub category: &'static str,
    /// The group that sets the tile's icon and browser place (ADR-0029,
    /// ADR-0052).
    pub family: Family,
    /// One-line description.
    pub description: &'static str,
    /// Inputs (at most 64).
    pub inputs: &'static [PortSpec],
    /// Outputs.
    pub outputs: &'static [PortSpec],
    /// Parameters.
    pub params: &'static [ParamSpec],
    /// How the engine runs it.
    pub role: ModuleRole,
    /// What the module's tile shows between its port columns (ADR-0013).
    pub panel: Panel,
    /// The values the module publishes for displays, at most
    /// [`MAX_DISPLAYS`]. It writes them in
    /// [`Module::displays`](crate::Module::displays).
    pub displays: &'static [DisplaySpec],
    /// The data the module keeps beyond its parameters (ADR-0032), at most
    /// [`MAX_DATA_SLOTS`]. Empty on most modules.
    pub data: &'static [DataSlotSpec],
    /// The roles this module fills (ADR-0017, sub-patches.md Roles), each
    /// with the role names it maps to its own. Empty on most modules. The
    /// registry checks each one when the module is registered.
    pub roles: &'static [crate::role::FillsRole],
}

/// Shows the module ID, for messages.
impl core::fmt::Display for ModuleDescriptor {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.pad(self.id)
    }
}

impl ModuleDescriptor {
    /// How many words its read-out has: what its face names, and 0 for a
    /// module whose face reads none (telemetry.md, Module read-outs).
    pub fn readout_words(&self) -> usize {
        self.panel
            .widgets
            .iter()
            .find_map(|widget| match widget.face_spec()?.draws {
                FaceDraw::Slice(_) => Some(SliceState::WORDS),
                FaceDraw::Stems(_) => Some(StemsState::WORDS),
                FaceDraw::Chain { words, .. }
                | FaceDraw::ChordKeys { words, .. }
                | FaceDraw::Voices(crate::VoicesDraw { words, .. })
                | FaceDraw::Parts(crate::PartsDraw { words, .. }) => Some(words),
                FaceDraw::Notes(draw) => Some(draw.readout),
                FaceDraw::Rows(draw) => Some(draw.words),
                _ => None,
            })
            .unwrap_or(0)
    }

    /// Index of the input with this name.
    ///
    /// A `const fn`, so a module can name its ports by looking them up in
    /// its own descriptor at compile time. A wrong name is then a build
    /// error, and reordering the descriptor cannot leave an index behind:
    ///
    /// ```
    /// # static SVF: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
    /// #     id: "doc.svf", version: 1, name: "Multimode Filter", category: "Doc", family: kudelma_core::Family::FiltersAndEffects, description: "",
    /// #     inputs: &[], outputs: &[], params: &[], role: kudelma_core::ModuleRole::UnitDelay,
    /// #     panel: kudelma_core::Panel::EMPTY, displays: &[], data: &[], roles: &[],
    /// # };
    /// # const _: Option<usize> = SVF.input_index("in");
    /// // In a module: const IN: usize = SVF.input_index("in").unwrap();
    /// ```
    pub const fn input_index(&self, name: &str) -> Option<usize> {
        port_position(self.inputs, name)
    }

    /// Index of the output with this name. A `const fn`, like
    /// [`input_index`](Self::input_index).
    pub const fn output_index(&self, name: &str) -> Option<usize> {
        port_position(self.outputs, name)
    }

    /// Index of the parameter with this name. A `const fn`, like
    /// [`input_index`](Self::input_index).
    pub const fn param_index(&self, name: &str) -> Option<usize> {
        let mut i = 0;
        while i < self.params.len() {
            if same_name(self.params[i].name, name) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// Index of the data slot with this name. A `const fn`, like
    /// [`input_index`](Self::input_index).
    pub const fn data_index(&self, name: &str) -> Option<usize> {
        let mut i = 0;
        while i < self.data.len() {
            if same_name(self.data[i].name, name) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// Parameter `index` for a module that holds `values`: a value that
    /// reads in dB by another parameter's choice ([`DbSpan::PerChoice`])
    /// takes the span of the choice held, as the knob, the inspector, typed
    /// text, and the help page read it (shapers.md, Drive). A value missing
    /// from `values` counts as its default, so `&[]` gives the spec at the
    /// defaults. It follows the stored values, not a modulated choice, as
    /// every control shows its stored value.
    pub fn spec_at(&self, index: usize, values: &[f32]) -> Option<ParamSpec> {
        let mut spec = *self.params.get(index)?;
        // Bounds that follow a choice (ADR-0095), such as Macro's Value.
        if let Some(BoundsPerChoice { param, spans }) = spec.options.bounds {
            let choice = self
                .param_index(param)
                .map_or(0, |choice| self.held_choice(choice, values));
            if let Some(&(min, max)) = spans.get(choice).or(spans.last()) {
                spec = spec.in_range(ParamRange { min, max });
            }
        }
        let Some(DbSpan::PerChoice { param, spans }) = spec.options.db_span else {
            return Some(spec);
        };
        let choice = self
            .param_index(param)
            .map_or(0, |choice| self.held_choice(choice, values));
        let span = spans.get(choice).or(spans.last()).copied()?;
        Some(spec.with_db_span(span))
    }

    /// True when the whole module is held back: one of its parameters has
    /// every choice held back ([`ParamSpec::held_back`]). It still loads,
    /// plays, and has help, but no list offers to add it. Spec:
    /// `docs/design/panels.md`, Choices held back.
    pub fn is_held_back(&self) -> bool {
        self.params.iter().any(ParamSpec::holds_every_choice)
    }

    /// The index of the choice that parameter `choice` holds in `values`,
    /// from 0. A value missing from `values` counts as its default.
    pub fn held_choice(&self, choice: usize, values: &[f32]) -> usize {
        let held = (self.effective_value(choice, values) - self.params[choice].min).round();
        if held > 0.0 { held as usize } else { 0 }
    }

    /// The range of parameter `index` at the module's defaults, as a help
    /// page shows it. A value that reads in dB by a choice reads in the
    /// default choice's span and names it: "0 to 1 (shown as 0 dB to +30 dB in
    /// Overdrive)" (shapers.md, rule 41).
    pub fn range_text_at_defaults(&self, index: usize) -> Option<String> {
        let range = self.spec_at(index, &[])?.range_text();
        // Bounds that follow a choice name the others: `0 to 1, or -1 to 1
        // on "-1 to 1"` (ADR-0095).
        if let Some(BoundsPerChoice { param, spans }) = self.params[index].options.bounds
            && let Some(choice) = self.param_index(param).map(|choice| &self.params[choice])
        {
            let first = self.params[index].in_range(ParamRange {
                min: spans.first()?.0,
                max: spans.first()?.1,
            });
            let others: Vec<String> = spans
                .iter()
                .zip(choice.options.choices)
                .skip(1)
                .map(|(&(min, max), name)| {
                    format!("{} on \"{name}\"", first.in_range(ParamRange { min, max }).range_text())
                })
                .collect();
            if others.is_empty() {
                return Some(first.range_text());
            }
            return Some(format!("{}, or {}", first.range_text(), others.join(", or ")));
        }
        let Some(DbSpan::PerChoice { param, .. }) = self.params[index].options.db_span else {
            return Some(range);
        };
        Some(match self.param_index(param).map(|choice| &self.params[choice]) {
            // "0 to 1 (shown as 0 dB to +30 dB in Overdrive)": the choice
            // names the reading, not the saved range.
            Some(choice) => match range.strip_suffix(')') {
                Some(open) => format!("{open} in {})", choice.default_text()),
                None => format!("{range} in {}", choice.default_text()),
            },
            None => range,
        })
    }

    /// Choice controls filtered by a one-versus-many integer parameter, from
    /// [`ModuleDescriptor::spec_at`]. Stored values and the processing
    /// parameter range stay unchanged. A count missing from `values` counts
    /// as the count parameter's default.
    pub fn control_spec(&self, index: usize, values: &[f32]) -> Option<ParamSpec> {
        let spec = self.spec_at(index, values)?;
        Some(match spec.options.count_choices {
            Some(filter) => spec.for_count(
                self.param_index(filter.param)
                    .map_or(1.0, |i| values.get(i).copied().unwrap_or(self.params[i].default)),
            ),
            None => spec,
        })
    }

    /// True when parameter `index` shows its widget for these values
    /// (ADR-0030): always, unless it is `shown_when` a choice that is not
    /// the current one. With a second condition ([`ParamSpec::or_when`]),
    /// either one shows it.
    pub fn is_shown(&self, index: usize, values: &[f32]) -> bool {
        self.holds(self.params.get(index).and_then(|p| p.options.shown_when), values)
    }

    /// True when data slot `index` shows its row and its controls for these
    /// values (ADR-0030), as [`ModuleDescriptor::is_shown`] is for a
    /// parameter. A hidden slot still holds its data, and its audio counts.
    pub fn is_slot_shown(&self, index: usize, values: &[f32]) -> bool {
        self.holds(self.data.get(index).and_then(|slot| slot.shown_when), values)
    }

    /// True when one of the conditions of `when` holds for these values, or
    /// there is no `when`.
    fn holds(&self, when: Option<ShownWhen>, values: &[f32]) -> bool {
        when.is_none_or(|when| {
            when.conditions().any(|(param, choices)| {
                let Some(mode) = self.param_index(param) else {
                    return true;
                };
                let value = self.effective_value(mode, values);
                let choice = (value - self.params[mode].min).round();
                choices.iter().any(|&c| c as f32 == choice)
            })
        })
    }

    /// The label input `input` shows for these values: the word its mode's
    /// stored choice gives it, such as Memory's "Clock" in Data, or its own
    /// label (port-and-parameter-text.md, A label that follows a mode). Every
    /// view that names an input of a placed module asks here. An `input` past
    /// the end gives "".
    pub fn input_label(&self, input: usize, values: &[f32]) -> &'static str {
        let Some(spec) = self.inputs.get(input) else {
            return "";
        };
        self.params
            .iter()
            .enumerate()
            .find_map(|(index, param)| {
                let labels = param.options.input_labels.iter().find(|l| l.input == spec.name)?;
                let choice = param.clamp(self.effective_value(index, values)) - param.min;
                labels.labels.get(choice.round().max(0.0) as usize).copied()
            })
            .unwrap_or(spec.label)
    }

    /// Every label input `input` can show, each once, in the order of the
    /// choices that give them. An input with no labels for a mode has its
    /// own label alone, and an `input` past the end has none.
    pub fn input_labels(&self, input: usize) -> Vec<&'static str> {
        let Some(spec) = self.inputs.get(input) else {
            return Vec::new();
        };
        let by_mode = self
            .params
            .iter()
            .flat_map(|param| param.options.input_labels)
            .find(|labels| labels.input == spec.name);
        let mut labels = Vec::new();
        for &label in by_mode.map_or(&[spec.label][..], |by_mode| by_mode.labels) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        labels
    }

    /// What unconnected input `input` plays now, in words that follow
    /// "Not connected, ": "reads bar phase" from the input's default, the
    /// words the current choice of a mode parameter gives, such as "runs at
    /// the rate" (ADR-0066), or the words of a parameter with no choices
    /// that sets the source, such as "plays its own sine" (ADR-0078). It follows the stored values, not a
    /// modulated mode.
    pub fn unplugged_text(&self, input: usize, values: &[f32]) -> String {
        let Some(spec) = self.inputs.get(input) else {
            return String::new();
        };
        let plays = self.params.iter().enumerate().find_map(|(index, param)| {
            let unplugged = param.options.unplugged.filter(|u| u.input == spec.name)?;
            // A parameter with no choices sets the source: one entry
            // (ADR-0078).
            let choice = if param.options.choices.is_empty() {
                0.0
            } else {
                param.clamp(self.effective_value(index, values)) - param.min
            };
            let plays = unplugged.plays.get(choice.round().max(0.0) as usize)?;
            (!plays.is_empty()).then_some(*plays)
        });
        match plays {
            Some(plays) => plays.to_string(),
            None => format!("reads {}", spec.default.text()),
        }
    }

    /// What a cable in input `input` does, in words that follow
    /// "Connected, ", when a parameter says what the input plays
    /// unplugged: "drives the module in every mode" for a mode
    /// (ADR-0066), or the parameter's own words, such as "replaces the own
    /// sine" (ADR-0078). `None` for any other input.
    pub fn cabled_text(&self, input: usize) -> Option<&'static str> {
        let spec = self.inputs.get(input)?;
        self.params
            .iter()
            .find_map(|p| p.options.unplugged.filter(|u| u.input == spec.name))
            .map(|u| u.cabled)
    }

    /// "Not used while a phase cable is connected" for the input or
    /// parameter `name` that a cable leaves unused: a parameter that says
    /// what an input plays unplugged, and each name it lists as unused,
    /// while `cabled` says that input has a cable (ADR-0066, ADR-0078).
    /// `cabled` takes the input's index.
    pub fn cable_unused_text(&self, name: &str, cabled: impl Fn(usize) -> bool) -> Option<String> {
        self.params.iter().find_map(|p| {
            let unplugged = p.options.unplugged?;
            if p.name != name && !unplugged.unused.contains(&name) {
                return None;
            }
            let input = self.input_index(unplugged.input)?;
            let label = self.inputs[input].label.to_lowercase();
            cabled(input).then(|| format!("Not used while a {label} cable is connected"))
        })
    }

    /// The value parameter `index` acts with: for a choice filtered by a voice
    /// count (`choices_by_count`), the stored value when the count offers it,
    /// else the first choice offered there, as the allocator falls back; for
    /// any other parameter, the stored value. A value missing from `values`
    /// counts as the default, and an `index` past the parameters gives 0.
    pub fn effective_value(&self, index: usize, values: &[f32]) -> f32 {
        let Some(spec) = self.params.get(index) else {
            return 0.0;
        };
        let stored = values.get(index).copied().unwrap_or(spec.default);
        match self.control_spec(index, values) {
            Some(filtered) => filtered.effective_choice(stored),
            None => stored,
        }
    }

    /// Index of a display value by name. A `const fn`, like
    /// [`input_index`](Self::input_index), so a module's display can be
    /// named by a constant looked up from its descriptor.
    pub const fn display_index(&self, name: &str) -> Option<usize> {
        let mut i = 0;
        while i < self.displays.len() {
            if same_name(self.displays[i].name, name) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// Parameter values as the patch keeps them: each transient parameter
    /// at its default, every other value as given. Undo, copy, and paste
    /// use this, so a live gesture is never an edit or copied
    /// (transient-params.md).
    pub fn saved_values(&self, values: &[f32]) -> Vec<f32> {
        values
            .iter()
            .enumerate()
            .map(|(index, &value)| match self.params.get(index) {
                Some(spec) if spec.is_transient() => spec.default,
                _ => value,
            })
            .collect()
    }

    /// The range a loaded module gets for parameter `index`, and whether the
    /// loader reports it, as [`ParamSpec::load_range`] says. A parameter on a
    /// range widget shares its range: the pair keeps a saved range they agree
    /// on that holds both values, and otherwise takes the smallest that does
    /// (control-ranges.md, Ranges on a range widget). `saved` and `value` give
    /// a parameter's saved range and its value, clamped to `min` and `max`.
    pub fn load_range(
        &self,
        index: usize,
        saved: impl Fn(&ParamSpec) -> Option<ParamRange>,
        value: impl Fn(&ParamSpec) -> f32,
    ) -> Option<(ParamRange, bool)> {
        let spec = self.params.get(index)?;
        let Some(other) = self.range_partner(index).and_then(|i| self.params.get(i)) else {
            return spec.load_range(saved(spec), value(spec));
        };
        let default = spec.default_range()?;
        let (a, b) = (value(spec), value(other));
        let holds = |range: &ParamRange| range.contains(a) && range.contains(b);
        let smallest = spec
            .options
            .ranges
            .iter()
            .copied()
            .find(|range| holds(range))
            .unwrap_or(ParamRange::new(spec.min, spec.max));
        Some(match (saved(spec), saved(other)) {
            (None, None) if holds(&default) => (default, false),
            (None, None) => (smallest, false),
            (Some(x), Some(y)) if x == y && spec.options.ranges.contains(&x) && holds(&x) => (x, false),
            _ => (smallest, true),
        })
    }

    /// The `"id@version"` string used in patch files.
    pub fn kind(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }

    /// This module's declaration for the role `role_id`, if it fills it.
    pub fn fills(&self, role_id: &str) -> Option<&'static crate::role::FillsRole> {
        self.roles.iter().find(|f| f.role.id == role_id)
    }

    /// Default parameter values.
    pub fn default_params(&self) -> Vec<f32> {
        self.params.iter().map(|p| p.default).collect()
    }
}

/// Index of the port named `name` in `ports`.
const fn port_position(ports: &[PortSpec], name: &str) -> Option<usize> {
    let mut i = 0;
    while i < ports.len() {
        if same_name(ports[i].name, name) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// `a == b`, in a `const fn`, where `str` equality is not available yet.
const fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod tests;
