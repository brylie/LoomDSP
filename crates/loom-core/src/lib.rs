//! LoomDSP engine core.
//!
//! The crate is split along the thread boundary described in ADR-0001:
//!
//! - [`Controller`] lives on a control thread (UI, CLI, patch loader). It owns
//!   the editable [`Graph`], compiles it into an execution schedule, and sends
//!   changes to the engine. It may allocate and block.
//! - [`Engine`] lives on the audio thread. It runs the current schedule and
//!   applies changes at block boundaries. It never allocates, frees, locks,
//!   or waits.
//!
//! They talk through bounded single-producer, single-consumer queues.
//!
//! The core has no threads of its own and no audio or file I/O, so it builds
//! for any target, including `wasm32-unknown-unknown` (NFR-PORT-01, 02).

#![warn(missing_docs)]

pub mod audio_input;
pub mod cable_fade;
mod compile;
mod controller;
mod data;
mod descriptor;
mod display;
mod engine;
mod error;
mod graph;
mod live;
mod midi;
mod mpe;
pub use mpe::{MidiConfigTable, MidiConfigTimeline, MidiInputConfig};
mod clock_output;
mod midi_map;
mod module;
mod names;
pub mod offline;
mod panic;
mod registry;
pub mod role;
pub mod safety;
pub mod scale;
pub mod signal;
mod telemetry;
pub mod text;
pub mod transport;
pub use clock_output::{ClockEvent, ClockReader};
/// A built-in wavetable, which a wavetable slot can hold by its name.
pub use loom_dsp::wavetable::builtin::Builtin;
pub use loom_midi::ClockMessage;
mod width;

pub use compile::{CompileReport, FeedbackLoop};
pub use controller::{Controller, EngineParts, MidiSender, TableKey, create_engine};
pub use data::{
    AudioFile, Buffer, Chord, ChordEntry, ChordRoot, ChordShape, Cleaned, ConvertError, Curve, CurvePoint, Cut, Fitted,
    ImportedTuning, Lane, Levels, Note, NoteEvent, NoteName, NotePlayer, Notes, Pattern, Playing, RawData, Samples,
    Scale, SlotData, Step, TuningRefused, Wavetable, builtin_levels, cache_builtin,
};
pub use descriptor::{
    BAR_UNITS, BufferSpec, ButtonMode, CATEGORIES, CELL_UNITS, CURVE_MIN, Category, Centred, Channels, ChoicePlace,
    ChordField, CountChoices, CurveSpec, CurveWidget, DataDefault, DataKind, DataSlotSpec, DbSpan, DisplayFormat,
    DisplayKind, DisplayRange, DisplaySpec, ExampleError, FaceDraw, FaceKind, FaceSpec, Family, GridLane, GridSpec,
    Handle, LABEL_UNITS, LaneKind, LineForm, LineValue, MAX_ACROSS, MAX_BUFFER_SECONDS, MAX_DATA_SLOTS, MAX_DISPLAYS,
    MAX_MARKERS, MAX_SELECT_VALUES, MAX_TABLE_FRAMES, MAX_WAVETABLE_SAMPLES, Magnitude, MissingText, MixWords,
    ModuleConfig, ModuleDescriptor, ModuleRole, NotANumber, Panel, PanelRead, PanelText, ParamMapper, ParamMapping,
    ParamOptions, ParamRange, ParamRef, ParamSpec, PatternSpec, Polarity, PortDefault, PortRange, PortRef, PortSpec,
    Reference, RingForm, Ruler, RulerUnit, ShownWhen, SpecKind, Stem, StepPattern, TIME_FLOOR, Tail, TapsPicture,
    TapsStems, TapsTime, Tempo, Undocumented, Unplugged, Widget, WidgetKind, assert_documented, category_by_slug,
    control_takes_modulation, decibel_text, example_in, number_text, percent_points, percent_text, seconds_text,
};
pub use display::{DisplayReader, DisplaySource, TriggerFlag};
pub use engine::{Engine, EngineConfig, EngineStats, RestartFadeSender};
pub use error::LoomError;
pub use graph::{Assignment, AssignmentId, Graph, InputRef, ModuleId, Node, OutputRef, UnknownModule};
pub use midi::{MAX_MIDI_INPUTS, MidiEvent, MidiInputId, MidiMessage};
pub use midi_map::{
    ControlChangeSeen, MidiControl, MidiEncoding, MidiMapping, MidiMappingId, MidiMappingOptions, MidiMode, MidiReader,
    MidiWaiting, NoteOnSeen,
};
pub use module::{AsAny, Module, Param, PortIo, ProcessContext, copy_state, testing};
pub use names::ModuleNames;
pub use panic::PanicTrigger;
pub use registry::{ModuleKind, Registry, RegistryNote};
pub use role::{FillsRole, ParamKind, RoleDescriptor, RoleMismatch, RoleParam, RolePort, THRU_IN, THRU_OUT, roles};
pub use safety::OutputSafety;
pub use scale::{SCALE_MODULE, ScaleTables, ScaleTablesFn, ScaleView};
pub use signal::SignalType;
pub use telemetry::{
    MeterReading, PAIR_CHUNK, PairChunk, ProbeId, ProbeKind, ProbeTarget, SCOPE_CHUNK, ScopeChunk, Telemetry,
};
pub use transport::{
    SwingPlace, TRANSPORT_GRID, TRANSPORT_MODULE, TimeSignature, TransportInfo, TransportRequest, TransportSettings,
    clamp_tempo,
};
pub use width::Width;
