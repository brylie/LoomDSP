//! Kudelma engine core.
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
// The real-time bans (CONTRIBUTING, "Rules for audio code"). The audio
// thread must not panic, print, or stop. A control-thread module or a
// build-time check opts out with an `expect` attribute that gives a reason.
// Tests may unwrap, panic, and print: `allow-*-in-tests` in clippy.toml.
#![deny(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented
)]

pub mod audio_input;
pub mod cable_fade;
mod compile;
mod controller;
mod data;
mod descriptor;
mod display;
mod readout;
pub use readout::MAX_READOUT;
pub use readout::ReadoutStore;
mod engine;
mod error;
mod graph;
mod link;
mod live;
mod midi;
mod mpe;
pub use mpe::MidiConfigTable;
pub use mpe::MidiConfigTimeline;
pub use mpe::MidiInputConfig;
mod clock_output;
mod midi_map;
mod module;
mod names;
pub mod offline;
mod panic;
mod registry;
pub mod role;
pub mod safety;
mod saved_value;
pub use saved_value::SavedValue;
pub mod scale;
pub mod shared_names;
pub mod signal;
mod state_probe;
mod telemetry;
pub mod text;
pub mod transport;
pub use clock_output::ClockEvent;
pub use clock_output::ClockReader;
/// A built-in wavetable, which a wavetable slot can hold by its name.
pub use kudelma_dsp::wavetable::builtin::Builtin;
pub use kudelma_midi::ClockMessage;
mod width;

// keep-sorted start
pub use compile::CompileReport;
pub use compile::FeedbackLoop;
pub use controller::Controller;
pub use controller::EngineParts;
pub use controller::MidiSender;
pub use controller::TableKey;
pub use controller::create_engine;
pub use data::AudioFile;
pub use data::Buffer;
pub use data::Chord;
pub use data::ChordEntry;
pub use data::ChordRoot;
pub use data::ChordShape;
pub use data::Cleaned;
pub use data::ConvertError;
pub use data::Curve;
pub use data::CurvePoint;
pub use data::Cut;
pub use data::Fitted;
pub use data::ImportedTuning;
pub use data::Lane;
pub use data::Levels;
pub use data::Note;
pub use data::NoteEvent;
pub use data::NoteName;
pub use data::NotePlayer;
pub use data::Notes;
pub use data::Pattern;
pub use data::Playing;
pub use data::RawData;
pub use data::Samples;
pub use data::Scale;
pub use data::SlotData;
pub use data::Step;
pub use data::TuningRefused;
pub use data::Wavetable;
pub use data::builtin_levels;
pub use data::cache_builtin;
pub use descriptor::BAR_UNITS;
pub use descriptor::BoundsPerChoice;
pub use descriptor::BufferSpec;
pub use descriptor::ButtonMode;
pub use descriptor::CATEGORIES;
pub use descriptor::CELL_UNITS;
pub use descriptor::CHAIN_NOTES;
pub use descriptor::CURVE_MIN;
pub use descriptor::Category;
pub use descriptor::Centred;
pub use descriptor::Channels;
pub use descriptor::ChoicePlace;
pub use descriptor::ChordField;
pub use descriptor::CountChoices;
pub use descriptor::DataDefault;
pub use descriptor::DataKey;
pub use descriptor::DataKind;
pub use descriptor::DataSlotSpec;
pub use descriptor::DbSpan;
pub use descriptor::DisplayFormat;
pub use descriptor::DisplayKey;
pub use descriptor::DisplayKind;
pub use descriptor::DisplayRange;
pub use descriptor::DisplaySpec;
pub use descriptor::DrivenBy;
pub use descriptor::ExampleError;
pub use descriptor::FaceDraw;
pub use descriptor::FaceKind;
pub use descriptor::FaceSpec;
pub use descriptor::Family;
pub use descriptor::GridLane;
pub use descriptor::GridLayout;
pub use descriptor::GridSpec;
pub use descriptor::GridUnit;
pub use descriptor::Handle;
pub use descriptor::InputKey;
pub use descriptor::KEYS_IN_WIDGET;
pub use descriptor::LabelSpec;
pub use descriptor::LaneKind;
pub use descriptor::LineForm;
pub use descriptor::LineValue;
pub use descriptor::MAX_ACROSS;
pub use descriptor::MAX_BARS;
pub use descriptor::MAX_BUFFER_SECONDS;
pub use descriptor::MAX_DATA_SLOTS;
pub use descriptor::MAX_DISPLAYS;
pub use descriptor::MAX_MARKERS;
pub use descriptor::MAX_RING_LANES;
pub use descriptor::MAX_RING_STEPS;
pub use descriptor::MAX_SELECT_VALUES;
pub use descriptor::MAX_TABLE_FRAMES;
pub use descriptor::MAX_TEXT_CHARS;
pub use descriptor::MAX_VOICE_VALUES;
pub use descriptor::MAX_WAVETABLE_SAMPLES;
pub use descriptor::MissingText;
pub use descriptor::MixWords;
pub use descriptor::ModuleConfig;
pub use descriptor::ModuleDescriptor;
pub use descriptor::NotANumber;
pub use descriptor::OutputKey;
pub use descriptor::Panel;
pub use descriptor::PanelRead;
pub use descriptor::PanelSpan;
pub use descriptor::ParamKey;
pub use descriptor::ParamMapper;
pub use descriptor::ParamMapping;
pub use descriptor::ParamOptions;
pub use descriptor::ParamRange;
pub use descriptor::ParamRef;
pub use descriptor::ParamSpec;
pub use descriptor::PartOf;
pub use descriptor::PatternSpec;
pub use descriptor::Polarity;
pub use descriptor::PortDefault;
pub use descriptor::PortRange;
pub use descriptor::PortRef;
pub use descriptor::PortSpec;
pub use descriptor::RUNNERS;
pub use descriptor::Reference;
pub use descriptor::RingForm;
pub use descriptor::Ruler;
pub use descriptor::RulerUnit;
pub use descriptor::ShownWhen;
pub use descriptor::SoundingLevel;
pub use descriptor::SpecKind;
pub use descriptor::Stem;
pub use descriptor::StemKind;
pub use descriptor::StepPattern;
pub use descriptor::Symbol;
pub use descriptor::TIME_FLOOR;
pub use descriptor::Tail;
pub use descriptor::TapsPicture;
pub use descriptor::TapsStems;
pub use descriptor::TapsSweep;
pub use descriptor::TapsTime;
pub use descriptor::Tempo;
pub use descriptor::TextSpec;
pub use descriptor::Undocumented;
pub use descriptor::WAVETABLE_FRAME;
pub use descriptor::Widget;
pub use descriptor::WidgetKind;
pub use descriptor::XY_LONGEST_TRAIL;
pub use descriptor::XY_SHORTEST_TRAIL;
pub use descriptor::XyTrail;
pub use descriptor::assert_documented;
pub use descriptor::builtin_level_samples;
pub use descriptor::category_by_slug;
pub use descriptor::closed_lines;
pub use descriptor::control_takes_modulation;
pub use descriptor::decibel_text;
pub use descriptor::example_in;
pub use descriptor::number_text;
pub use descriptor::percent_points;
pub use descriptor::slice_scale;
pub use descriptor::wavetable_default_length;
pub use descriptor::wavetable_frames;
pub use descriptor::wavetable_length_choices;
pub use descriptor::wavetable_length_problem;
pub use descriptor::wavetable_level_samples;
pub use descriptor::{BarDraw, BodyShape, BodyWords, Contour, ContourAxis, ContourDraw, ContourPart, ContourStage};
pub use descriptor::{BodyTone, BodyTones};
pub use descriptor::{CHORD_NAMES, SHARP_NAMES, note_text_in};
pub use descriptor::{CURVE_SNAP, CurveSnap, CurveWidget};
pub use descriptor::{ChainState, ChordKeysState};
pub use descriptor::{Crossing, CrossingSpec, Turns};
pub use descriptor::{CurveMarker, CurveSpec, MarkerFlag};
pub use descriptor::{DrawnCycle, WaveCapture, WaveCycle, WaveStack, WaveformDraw};
pub use descriptor::{FACE_ROWS, ROW_STEPS, RowsDraw, RowsState};
pub use descriptor::{FanDraw, VoiceFan};
pub use descriptor::{Followed, MAX_PARTS, PartCells, PartsDraw, VoiceCell, VoiceCells, VoicesDraw};
pub use descriptor::{ForkDraw, LampCells, LampLit, LampWords, LampsDraw};
pub use descriptor::{HandleStand, StandAt};
pub use descriptor::{ImageView, STATE_PATH_POINTS, STATE_PATH_STEP, StateArms, StateDraw, StateHandle, StateImage};
pub use descriptor::{InputLabels, Unplugged};
pub use descriptor::{LevelForm, SignalForm, TransferDraw, TransferForm};
pub use descriptor::{LinkEnd, ModuleRole};
pub use descriptor::{MAX_TONES, StemTones, StemsDraw, StemsState, Tone};
pub use descriptor::{MAX_TRACE_LINES, MarkLook, TRACE_SECONDS, TraceDraw, TraceFrom, TraceLine, TraceLook};
pub use descriptor::{Magnitude, ResponseAxis, ResponseContext, ResponseLevels, ResponsePeaks, ResponseTurns};
pub use descriptor::{NOTE_SPANS, NoteBar, NotePicture, NotePlace, NoteRun, NoteSteps};
pub use descriptor::{NoteWords, NotesDraw, NotesInput};
pub use descriptor::{OutputBands, PortSymbol};
pub use descriptor::{PanelStatus, PanelText, StatusLine};
pub use descriptor::{PitchJoin, PitchLine, PitchLineDraw, PitchLineInput};
pub use descriptor::{SLICE_AFTER, SLICE_BEFORE, SLICE_COLUMNS, SLICE_SCALES, SliceDraw, SliceMode, SliceState};
pub use descriptor::{Slope, SlopesDraw, SplitDraw, SweepDraw};
pub use descriptor::{SplitDots, SplitsDraw};
pub use descriptor::{StateLive, StateLook, StateNow, StatePath, StatePlace};
pub use descriptor::{StateRule, StateRun, StateShape, StateView};
pub use descriptor::{TraceMark, TraceMarks, TraceRange, no_marks};
pub use descriptor::{minus_signs, near_note_text, note_text, percent_text, shown_number};
pub use descriptor::{read_long_time, seconds_text};
pub use display::BlockFlag;
pub use display::DisplayReader;
pub use display::DisplaySource;
pub use display::VoiceSource;
pub use engine::Engine;
pub use engine::EngineConfig;
pub use engine::EngineStats;
pub use engine::RestartFadeSender;
pub use error::KudelmaError;
pub use graph::Assignment;
pub use graph::AssignmentId;
pub use graph::Graph;
pub use graph::InputRef;
pub use graph::ModuleId;
pub use graph::Node;
pub use graph::OutputRef;
pub use graph::UnknownModule;
pub use link::LinkState;
pub use midi::MAX_MIDI_INPUTS;
pub use midi::MidiEvent;
pub use midi::MidiInputId;
pub use midi::MidiMessage;
pub use midi_map::ControlChangeSeen;
pub use midi_map::MidiControl;
pub use midi_map::MidiEncoding;
pub use midi_map::MidiMapping;
pub use midi_map::MidiMappingId;
pub use midi_map::MidiMappingOptions;
pub use midi_map::MidiMode;
pub use midi_map::MidiReader;
pub use midi_map::MidiWaiting;
pub use midi_map::NoteOnSeen;
pub use module::AsAny;
pub use module::Module;
pub use module::Param;
pub use module::PortIo;
pub use module::ProcessContext;
pub use module::copy_state;
pub use module::testing;
pub use names::ModuleNames;
pub use panic::PanicTrigger;
pub use registry::ModuleKind;
pub use registry::Registry;
pub use registry::RegistryNote;
pub use role::FillsRole;
pub use role::ParamKind;
pub use role::RoleDescriptor;
pub use role::RoleMismatch;
pub use role::RoleParam;
pub use role::RolePort;
pub use role::THRU_IN;
pub use role::THRU_OUT;
pub use role::roles;
pub use safety::OutputSafety;
pub use scale::SCALE_MODULE;
pub use scale::ScaleTables;
pub use scale::ScaleTablesFn;
pub use scale::ScaleView;
pub use signal::SignalType;
pub use state_probe::StateRing;
pub use state_probe::StateSink;
pub use telemetry::MeterReading;
pub use telemetry::PAIR_CHUNK;
pub use telemetry::PairChunk;
pub use telemetry::PairKind;
pub use telemetry::ProbeId;
pub use telemetry::ProbeKind;
pub use telemetry::ProbeTarget;
pub use telemetry::SCOPE_CHUNK;
pub use telemetry::ScopeChunk;
pub use telemetry::Telemetry;
pub use transport::SwingPlace;
pub use transport::TRANSPORT_GRID;
pub use transport::TRANSPORT_MODULE;
pub use transport::TimeSignature;
pub use transport::TransportInfo;
pub use transport::TransportRequest;
pub use transport::TransportSettings;
pub use transport::clamp_tempo;
pub use width::Width;
// keep-sorted end
