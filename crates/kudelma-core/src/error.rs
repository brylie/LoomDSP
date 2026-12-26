use crate::graph::{AssignmentId, ModuleId};
use crate::midi_map::MidiControl;
use crate::telemetry::ProbeId;
use crate::transport::TimeSignature;

/// Errors from the control side of the engine.
#[derive(Debug, thiserror::Error)]
pub enum KudelmaError {
    /// Structural parameters cannot be driven on the audio thread.
    #[error("parameter {module}:{param} changes the graph and cannot take modulation or a MIDI mapping")]
    StructuralParam {
        /// Target module.
        module: ModuleId,
        /// Target parameter name.
        param: String,
    },
    /// A kind string could not be parsed.
    #[error("invalid module kind `{0}` (expected `id@version`)")]
    InvalidKind(String),
    /// No module type with this ID is registered.
    #[error("unknown module kind `{0}`")]
    UnknownModuleKind(String),
    /// The patch needs a newer module version than this build has.
    #[error("module `{kind}` is newer than this version of Kudelma supports (up to version {supported})")]
    UnsupportedModuleVersion {
        /// The requested kind.
        kind: String,
        /// Highest supported version.
        supported: u32,
    },
    /// No role with this ID is registered.
    #[error("unknown role `{0}`")]
    UnknownRole(String),
    /// The patch names a newer role version than this build has.
    #[error("role `{kind}` is newer than this version of Kudelma supports (up to version {supported})")]
    UnsupportedRoleVersion {
        /// The requested kind.
        kind: String,
        /// Highest supported version.
        supported: u32,
    },
    /// A module descriptor is invalid.
    #[error("invalid module descriptor `{id}`: {reason}")]
    InvalidDescriptor {
        /// Module ID.
        id: String,
        /// What is wrong.
        reason: String,
    },
    /// No module with this ID in the graph.
    #[error("no module with id {0}")]
    UnknownModule(ModuleId),
    /// A module type that this controller's registry does not hold: no
    /// module of that ID, or a different descriptor with the same ID
    /// (ADR-0080).
    #[error("module type `{0}` is not the one registered under that ID")]
    UnregisteredDescriptor(&'static str),
    /// A typed key used on a module of another type (ADR-0080): a port,
    /// parameter, or data slot of `key` asked of a module that is a
    /// `module_kind`.
    #[error("module {module} is a `{module_kind}`, but the {what} key belongs to `{key}`")]
    WrongModuleType {
        /// The module.
        module: ModuleId,
        /// Its type's ID.
        module_kind: &'static str,
        /// The type the key was looked up on.
        key: &'static str,
        /// "input", "output", "parameter", or "data slot".
        what: &'static str,
    },
    /// A face asked for the voice values of a module that has no display
    /// value for each voice (telemetry.md, Voice values).
    #[error("module {0} has no display value for each voice")]
    NoVoiceValues(ModuleId),
    /// A probe asked what a module plays, and the module is not an audio
    /// output (telemetry.md, How it works, step 3).
    #[error("module {0} is not an audio output, so it has no played level")]
    NotAnAudioOutput(ModuleId),
    /// A scope asked for on what an audio output plays, which has a meter
    /// only (telemetry.md, How it works, step 3).
    #[error("what module {0} plays can be metered, not drawn as a scope")]
    PlayedIsMeterOnly(ModuleId),
    /// A module ID is already used.
    #[error("module id {0} is already in use")]
    DuplicateModuleId(ModuleId),
    /// A second Transport module. A patch has exactly one (clock.md). The
    /// ID is the Transport the patch has; the message leaves it out, since
    /// a player knows the Transport by its tile, not its number
    /// (module-browser.md, Rows that cannot be added).
    #[error("This patch already has a Transport.")]
    SecondTransport(ModuleId),
    /// The Transport module cannot be removed: a patch has exactly one.
    #[error("the Transport (module {0}) cannot be removed, because every patch has one")]
    TransportCannotBeRemoved(ModuleId),
    /// A module ID is out of range. The largest `u32` is kept to mean "no
    /// module" (#44).
    #[error("module id {0} is too large (the largest is {max})", max = ModuleId::MAX.0)]
    ModuleIdOutOfRange(ModuleId),
    /// A port name or index does not exist.
    #[error("module {module} has no {direction} port `{port}`")]
    NoSuchPort {
        /// The module.
        module: ModuleId,
        /// "input" or "output".
        direction: &'static str,
        /// The port name or index.
        port: String,
    },
    /// No modulation assignment with this id.
    #[error("no modulation assignment {0}")]
    UnknownAssignment(AssignmentId),
    /// A modulation assignment id is already used.
    #[error("modulation assignment {0} is already in use")]
    DuplicateAssignmentId(AssignmentId),
    /// A parameter name or index does not exist.
    #[error("module {module} has no parameter `{param}`")]
    NoSuchParam {
        /// The module.
        module: ModuleId,
        /// The parameter name or index.
        param: String,
    },
    /// A control range a parameter does not offer.
    #[error("parameter `{param}` of module {module} offers no range {range}")]
    NoSuchRange {
        /// The module.
        module: ModuleId,
        /// The parameter name.
        param: String,
        /// The range asked for, as its name.
        range: String,
    },
    /// A limit that is not a finite span inside the parameter's bounds
    /// (see [`Controller::set_limits`](crate::Controller::set_limits)).
    #[error("parameter `{param}` of module {module} cannot be limited to {range}")]
    InvalidLimit {
        /// The module.
        module: ModuleId,
        /// The parameter name.
        param: String,
        /// The limit asked for.
        range: String,
    },
    /// An unmodulated choice, such as a module's Quality, cannot be a
    /// modulation target. A MIDI mapping can still drive it.
    #[error("parameter `{param}` of module {module} is a setting that modulation cannot change")]
    UnmodulatedParam {
        /// The module.
        module: ModuleId,
        /// The parameter name.
        param: String,
    },
    /// A transient parameter cannot be modulated or mapped to MIDI, because
    /// it carries a live gesture, not a setting (transient-params.md).
    #[error("parameter `{param}` of module {module} is a live control and cannot be modulated or mapped")]
    TransientParam {
        /// The module.
        module: ModuleId,
        /// The parameter name.
        param: String,
    },
    /// A MIDI input id is 0 or not below [`MAX_MIDI_INPUTS`](crate::MAX_MIDI_INPUTS).
    #[error("invalid MIDI input {0} (inputs are 1 to {max})", max = crate::MAX_MIDI_INPUTS - 1)]
    InvalidMidiInput(u16),
    /// A MIDI channel or controller number is out of range.
    #[error("invalid MIDI control: channel {} and controller {} (channels are 0 to 15, controllers 0 to 127)", .0.channel, .0.controller)]
    InvalidMidiControl(MidiControl),
    /// A MIDI mapping's options cannot be used. The text says why.
    #[error("invalid MIDI mapping: {0}")]
    InvalidMidiOptions(&'static str),
    /// The patch has more modules than the engine was configured for.
    #[error("too many modules (limit is {0})")]
    TooManyModules(usize),
    /// No probe with this ID.
    #[error("no {0}")]
    UnknownProbe(ProbeId),
    /// A time signature is out of range. The transport did not change.
    #[error("invalid time signature {0} (the top number must be 1 to 32, the bottom 1, 2, 4, 8, or 16)")]
    InvalidTimeSignature(TimeSignature),
    /// A value does not fit the data slot it was set on. Nothing changed.
    #[error("module {module}: data slot `{slot}`: {reason}")]
    DataDoesNotFit {
        /// The module.
        module: ModuleId,
        /// The slot's name.
        slot: String,
        /// Why not.
        reason: &'static str,
    },
    /// A module has no data slot of this index.
    #[error("module {module} has no data slot {index}")]
    NoSuchData {
        /// The module.
        module: ModuleId,
        /// The index asked for.
        index: usize,
    },
    /// The command queue to the audio thread is full. Try again after the
    /// engine has processed a block.
    #[error("the engine command queue is full; is the audio engine running?")]
    QueueFull,
}
