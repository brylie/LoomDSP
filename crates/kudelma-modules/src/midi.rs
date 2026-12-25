//! MIDI input modules (FR-LIB-07).

use crate::voice;
use kudelma_core::signal::pitch;
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, MidiMessage, Module, ModuleDescriptor, ModuleRole,
    Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
    input_index, output_index, param_index,
};

/// `core.io.midi-note`: polyphonic MIDI notes with per-voice expression.
pub static NOTE_IN: ModuleDescriptor = ModuleDescriptor {
    id: "core.io.midi-note",
    version: 1,
    name: "MIDI Note",
    category: "I/O",
    family: kudelma_core::Family::Interface,
    description: "Allocates MIDI notes to voices, with pitch bend, pressure, and timbre.",
    inputs: &[PortSpec {
        name: "level",
        label: "Level",
        description: "Per-voice envelope level for Quietest stealing.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Voices,
    }],
    outputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "Pitch of this voice, with pitch bend. 0 is middle C.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Voices,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "High while this voice holds a note.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Voices,
        },
        PortSpec {
            name: "velocity",
            label: "Velocity",
            signal: SignalType::Modulation,
            description: "How hard this voice was played, from 0 to 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::Voices,
        },
        PortSpec {
            name: "pressure",
            label: "Pressure",
            description: "Per-note pressure, from 0 to 1.",
            signal: SignalType::Modulation,
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::Voices,
        },
        PortSpec {
            name: "timbre",
            label: "Timbre",
            description: "Per-note CC74 expression, from 0 to 1.",
            signal: SignalType::Modulation,
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::Voices,
        },
    ],
    params: &[
        crate::voice::voices_param(1.0),
        crate::voice::mode_param(voice::LEGATO),
        listen_param("The MIDI channel to listen to, from 1 to 16. 0 listens to all."),
        ParamSpec {
            name: "bend_range",
            label: "Bend range",
            description: "How far a full pitch bend moves the pitch.",
            min: 0.0,
            max: 48.0,
            default: 2.0,
            unit: "st",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "sustain",
            label: "Sustain pedal",
            description: "On: a key let go while the sustain pedal (controller 64) is down keeps sounding until the pedal comes up.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(NoteIn::default())),
    panel: Panel::new(
        9,
        3,
        &[
            Widget::select(0, 0, "mode"),
            Widget::number(6, 0, "voices").wide(3),
            Widget::light(0, 0, "gate").beside("gate"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "gate",
        label: "Gate",
        description: "Lit while a key is held.",
        // A pad can send note-off a few milliseconds after note-on, inside
        // one block, so the gate kind latches a short gate.
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// One remembered key's raw expression, before manager/channel expression is added.
#[derive(Clone, Copy)]
struct Key {
    id: kudelma_dsp::voice::NoteId,
    velocity: f32,
    generation: u64,
    zone: Option<u8>,
    pressure: u8,
    serial: u64,
    /// The pressure and timbre it had when its key was let go, while the
    /// pedal keeps it: a lifted finger sends 0 (polyphony.md, The sustain
    /// pedal).
    frozen: Option<(f32, f32)>,
    /// Whether it follows its channel's expression. A waiting note on an
    /// MPE member channel stops once a new note starts on that channel.
    follows: bool,
}

/// Channel expression belongs to an input, not just a MIDI channel number.
#[derive(Clone, Copy, Default)]
struct Expression {
    zone: Option<u8>,
    bend: i16,
    pressure: u8,
    timbre: u8,
}

/// MIDI source state; the engine owns zone configuration, even while unscheduled.
#[derive(Clone)]
struct NoteIn {
    allocator: kudelma_dsp::voice::Allocator,
    keys: [Option<Key>; 16],
    serial: u64,
    mono_velocity: f32,
    expression: [[Expression; 16]; kudelma_core::MAX_MIDI_INPUTS as usize],
    generations: [u64; kudelma_core::MAX_MIDI_INPUTS as usize],
    channel: u8,
    bend_range: f32,
    previous_range: Option<f32>,
    mode: usize,
    /// The stored Sustain pedal setting.
    sustain: bool,
    /// Each input's channels whose sustain pedal is down, one bit a channel.
    pedals: [u16; kudelma_core::MAX_MIDI_INPUTS as usize],
    /// The notes whose keys are up while a pedal keeps them, in the order
    /// they started waiting: Note Hold's rule, shared.
    waiting: kudelma_dsp::voice::Waiting<16>,
    /// Whether any voice's gate was high at a frame of the block.
    lit: BlockFlag,
}

impl Default for NoteIn {
    fn default() -> Self {
        Self {
            allocator: Default::default(),
            keys: [None; 16],
            serial: 0,
            mono_velocity: 0.0,
            expression: [[Expression::default(); 16]; kudelma_core::MAX_MIDI_INPUTS as usize],
            generations: [0; kudelma_core::MAX_MIDI_INPUTS as usize],
            channel: 0,
            bend_range: 2.0,
            previous_range: None,
            mode: 2,
            sustain: true,
            pedals: [0; kudelma_core::MAX_MIDI_INPUTS as usize],
            waiting: kudelma_dsp::voice::Waiting::default(),
            lit: BlockFlag::default(),
        }
    }
}

impl NoteIn {
    /// Ordinary MIDI filtering used by Controller input.
    fn accepts(listen: u8, channel: u8) -> bool {
        listen == 0 || listen == channel + 1
    }

    const CHANNEL: usize = param_index!(NOTE_IN, "channel");
    const BEND_RANGE: usize = param_index!(NOTE_IN, "bend_range");
    const MODE: usize = param_index!(NOTE_IN, "mode");
    const SUSTAIN: usize = param_index!(NOTE_IN, "sustain");
    const LEVEL: usize = input_index!(NOTE_IN, "level");
    const PITCH: usize = output_index!(NOTE_IN, "pitch");
    const GATE: usize = output_index!(NOTE_IN, "gate");
    const VELOCITY: usize = output_index!(NOTE_IN, "velocity");
    const PRESSURE: usize = output_index!(NOTE_IN, "pressure");
    const TIMBRE: usize = output_index!(NOTE_IN, "timbre");

    /// Packs all three identity parts without collisions, including untracked input 0.
    fn identity(input: u16, channel: u8, note: u8) -> kudelma_dsp::voice::NoteId {
        kudelma_dsp::voice::NoteId((u64::from(input) << 11) | (u64::from(channel) << 7) | u64::from(note))
    }

    /// Converts raw expression using configuration at this exact sample.
    fn note(
        &self,
        key: Key,
        ctx: &ProcessContext<'_>,
        event_position: Option<usize>,
        ordinary_range: f32,
    ) -> kudelma_dsp::voice::Note {
        let input = (key.id.0 >> 11) as u16;
        let channel = ((key.id.0 >> 7) & 15) as u8;
        let config = ctx.midi_config_at_event(input, event_position);
        let member = self.expression[usize::from(input)][usize::from(channel)];
        let mut bend = f32::from(member.bend) / 8192.0 * config.bend_range(channel, ordinary_range);
        let mut pressure = member.pressure.max(key.pressure);
        let mut timbre = member.timbre;
        if let Some(manager) = config.manager(channel).filter(|m| *m != channel) {
            let manager_expression = self.expression[usize::from(input)][usize::from(manager)];
            bend += f32::from(manager_expression.bend) / 8192.0 * config.bend_range(manager, ordinary_range);
            pressure = pressure.max(manager_expression.pressure);
            timbre = timbre.max(manager_expression.timbre);
        }
        let (pressure, timbre) = key
            .frozen
            .unwrap_or((f32::from(pressure) / 127.0, f32::from(timbre) / 127.0));
        kudelma_dsp::voice::Note {
            id: key.id,
            pitch: pitch::from_midi_note((key.id.0 & 127) as f32) + bend * pitch::PER_SEMITONE,
            velocity: if self.allocator.voices().len() == 1 {
                self.mono_velocity
            } else {
                key.velocity
            },
            pressure,
            timbre,
        }
    }

    /// RP-053 2.1.4 resets only channels entering or leaving MPE control.
    fn sync_input(&mut self, input: usize, config: kudelma_core::MidiInputConfig) {
        if config.generation != self.generations[input] {
            self.expression[input].fill(Expression::default());
            self.generations[input] = config.generation;
        }
        for channel in 0..16u8 {
            let zone = config.manager(channel);
            let expression = &mut self.expression[input][usize::from(channel)];
            if expression.zone != zone {
                *expression = Expression {
                    zone,
                    ..Expression::default()
                };
            }
            for key in &mut self.keys {
                if let Some(old) = key.take_if(|key| {
                    key.generation == config.generation
                        && (key.id.0 >> 11) as usize == input
                        && ((key.id.0 >> 7) & 15) as u8 == channel
                        && key.zone != zone
                }) {
                    self.waiting.stop(old.id);
                    self.allocator.note_off(old.id);
                }
            }
        }
    }

    /// The MIDI input a note came from.
    fn input_of(id: kudelma_dsp::voice::NoteId) -> usize {
        (id.0 >> 11) as usize
    }

    /// The MIDI channel a note came from.
    fn channel_of(id: kudelma_dsp::voice::NoteId) -> u8 {
        ((id.0 >> 7) & 15) as u8
    }

    /// Whether a pedal of input `input` keeps a note on `channel`: its own
    /// channel's pedal, or its MPE zone manager's (polyphony.md, The
    /// sustain pedal).
    fn kept(pedals: &[u16], input: usize, channel: u8, manager: Option<u8>) -> bool {
        let down = pedals[input];
        down & (1 << channel) != 0 || manager.is_some_and(|manager| down & (1 << manager) != 0)
    }

    /// Ends note `id` at once: on the allocator, in the waiting list, and in
    /// the remembered keys.
    fn end_note(&mut self, id: kudelma_dsp::voice::NoteId) {
        self.waiting.stop(id);
        self.allocator.note_off(id);
        for key in &mut self.keys {
            if key.is_some_and(|key| key.id == id) {
                *key = None;
            }
        }
    }

    /// Lets go of key `id`: its note ends, or waits while a pedal keeps it,
    /// with the pressure and timbre it has now.
    fn let_go(
        &mut self,
        id: kudelma_dsp::voice::NoteId,
        sustain: bool,
        ctx: &ProcessContext<'_>,
        event_position: Option<usize>,
        range: f32,
    ) {
        let (input, channel) = (Self::input_of(id), Self::channel_of(id));
        let config = ctx.midi_config_at_event(input as u16, event_position);
        let slot = self.keys.iter().position(|key| key.is_some_and(|key| key.id == id));
        let sounds = slot.is_some() || self.allocator.voices_for(id).next().is_some();
        if !(sustain && sounds && Self::kept(&self.pedals, input, channel, config.manager(channel))) {
            self.end_note(id);
            return;
        }
        if let Some(slot) = slot
            && let Some(key) = self.keys[slot]
        {
            let note = self.note(key, ctx, event_position, range);
            self.keys[slot] = Some(Key {
                frozen: Some((note.pressure, note.timbre)),
                ..key
            });
        }
        if let Some(given_up) = self.waiting.start(id) {
            self.end_note(given_up);
        }
    }

    /// Ends every waiting note of input `input` that no pedal keeps now, in
    /// the order they started waiting.
    fn release_pedal(&mut self, input: usize, config: kudelma_core::MidiInputConfig) {
        loop {
            let pedals = &self.pedals;
            let Some(id) = self.waiting.next_free(|id| {
                let channel = Self::channel_of(id);
                Self::input_of(id) != input || Self::kept(pedals, input, channel, config.manager(channel))
            }) else {
                break;
            };
            self.end_note(id);
        }
    }

    /// Every note of input `input` on `channel`, or on a member channel of
    /// the zone `channel` manages: the remembered keys, the waiting notes,
    /// and the sounding voices, each once.
    fn notes_on(
        &self,
        input: usize,
        channel: u8,
        config: kudelma_core::MidiInputConfig,
    ) -> [Option<kudelma_dsp::voice::NoteId>; 48] {
        let mut found = [None; 48];
        let mut count = 0;
        let candidates = self
            .keys
            .iter()
            .flatten()
            .map(|key| key.id)
            .chain(self.waiting.iter())
            .chain(
                self.allocator
                    .voices()
                    .iter()
                    .filter_map(|voice| voice.note.map(|note| note.id)),
            );
        for id in candidates {
            let own = Self::channel_of(id);
            let on = Self::input_of(id) == input && (own == channel || config.manager(own) == Some(channel));
            if on && !found[..count].contains(&Some(id)) && count < found.len() {
                found[count] = Some(id);
                count += 1;
            }
        }
        found
    }

    /// Refreshes held keys only. Released voices retain their last expression.
    fn refresh(&mut self, ctx: &ProcessContext<'_>, event_position: Option<usize>, range: f32) {
        let mut visited = 0u64;
        for key in self.keys.into_iter().flatten() {
            let input = (key.id.0 >> 11) as u16;
            if visited & (1u64 << input) == 0 {
                visited |= 1u64 << input;
                self.sync_input(usize::from(input), ctx.midi_config_at_event(input, event_position));
            }
        }
        for key in self.keys.into_iter().flatten() {
            let input = (key.id.0 >> 11) as u16;
            if key.follows && key.generation == ctx.midi_config_at_event(input, event_position).generation {
                self.allocator.update_note(self.note(key, ctx, event_position, range));
            }
        }
    }

    /// Reclaims expression slots for stolen or removed voices.
    /// Mono's held-key history is retained until an actual capacity change.
    fn retain_sounding_keys(&mut self) {
        for key in &mut self.keys {
            if key.is_some_and(|key| self.allocator.voices_for(key.id).next().is_none()) {
                *key = None;
            }
        }
        // A stolen note no longer waits, so the pedal coming up does not end
        // the note that took its voice.
        let mut stolen = [None; 16];
        for (slot, id) in stolen.iter_mut().zip(self.waiting.iter()) {
            if self.allocator.voices_for(id).next().is_none() {
                *slot = Some(id);
            }
        }
        for id in stolen.into_iter().flatten() {
            self.waiting.stop(id);
        }
    }

    /// Consumes one event. Releases do not depend on the current channel filter.
    fn handle(
        &mut self,
        event: &kudelma_core::MidiEvent,
        listen: u8,
        range: f32,
        sustain: bool,
        ctx: &ProcessContext<'_>,
        event_position: Option<usize>,
    ) {
        let input = usize::from(event.input);
        if input >= self.expression.len() {
            return;
        }
        let config = ctx.midi_config_at_event(event.input, event_position);
        self.sync_input(input, config);
        match event.message() {
            MidiMessage::NoteOn {
                channel,
                note,
                velocity,
            } if config.accepts(listen, channel) => {
                let id = Self::identity(event.input, channel, note);
                // A key played again no longer waits.
                self.waiting.stop(id);
                // On an MPE member channel, the channel's expression now
                // belongs to the new note.
                if config.manager(channel).is_some_and(|manager| manager != channel) {
                    for key in self.keys.iter_mut().flatten() {
                        if Self::input_of(key.id) == input
                            && Self::channel_of(key.id) == channel
                            && self.waiting.is_waiting(key.id)
                        {
                            key.follows = false;
                        }
                    }
                }
                // A new key never waits for room: when every key is
                // remembered, the note that has waited longest ends.
                if self.keys.iter().all(Option::is_some) && !self.keys.iter().flatten().any(|key| key.id == id) {
                    let keys = &self.keys;
                    if let Some(oldest) = self
                        .waiting
                        .next_free(|waiting| !keys.iter().flatten().any(|key| key.id == waiting))
                    {
                        self.end_note(oldest);
                    }
                }
                self.mono_velocity = f32::from(velocity) / 127.0;
                self.serial = self.serial.saturating_add(1);
                let key = Key {
                    id,
                    velocity: f32::from(velocity) / 127.0,
                    generation: config.generation,
                    zone: config.manager(channel),
                    pressure: 0,
                    serial: self.serial,
                    frozen: None,
                    follows: true,
                };
                self.allocator.note_on(self.note(key, ctx, event_position, range));
                if self.allocator.voices().len() > 1 {
                    self.retain_sounding_keys();
                }
                let slot = self
                    .keys
                    .iter()
                    .position(|key| key.is_some_and(|key| key.id == id))
                    .or_else(|| self.keys.iter().position(Option::is_none))
                    .unwrap_or_else(|| {
                        self.keys
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, key)| key.map(|k| k.serial))
                            .map_or(0, |(slot, _)| slot)
                    });
                self.keys[slot] = Some(key);
            }
            MidiMessage::NoteOff { channel, note } => {
                self.refresh(ctx, event_position, range);
                let id = Self::identity(event.input, channel, note);
                self.let_go(id, sustain, ctx, event_position, range);
            }
            // The pedal, tracked on every channel whatever the Channel
            // setting: it decides only which notes start.
            MidiMessage::ControlChange {
                channel,
                controller: 64,
                value,
            } if sustain => {
                if value >= 64 {
                    self.pedals[input] |= 1 << channel;
                } else {
                    self.pedals[input] &= !(1 << channel);
                    self.release_pedal(input, config);
                }
            }
            // Reset All Controllers lifts the pedal: nothing stays held.
            MidiMessage::ControlChange {
                channel,
                controller: 121,
                ..
            } => {
                self.pedals[input] &= !(1 << channel);
                self.release_pedal(input, config);
            }
            // All Sound Off ends every note of the channel at once.
            MidiMessage::ControlChange {
                channel,
                controller: 120,
                ..
            } => {
                for id in self.notes_on(input, channel, config).into_iter().flatten() {
                    self.end_note(id);
                }
            }
            // All Notes Off lets go of every key down on the channel, so a
            // pedal that is down keeps those notes, as for any note off.
            MidiMessage::ControlChange {
                channel,
                controller: 123,
                ..
            } => {
                self.refresh(ctx, event_position, range);
                for id in self.notes_on(input, channel, config).into_iter().flatten() {
                    if !self.waiting.is_waiting(id) {
                        self.let_go(id, sustain, ctx, event_position, range);
                    }
                }
            }
            MidiMessage::PitchBend { channel, value } => self.expression[input][usize::from(channel)].bend = value,
            MidiMessage::ChannelPressure { channel, value } => {
                self.expression[input][usize::from(channel)].pressure = value
            }
            MidiMessage::ControlChange {
                channel,
                controller: 74,
                value,
            } => self.expression[input][usize::from(channel)].timbre = value,
            MidiMessage::PolyPressure { channel, note, value } => {
                let id = Self::identity(event.input, channel, note);
                for key in self.keys.iter_mut().flatten() {
                    if key.id == id {
                        key.pressure = value;
                    }
                }
            }
            _ => {}
        }
    }
}

impl Module for NoteIn {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let capacity = io.output_width(Self::PITCH).voices;
        let channel = io.param(Self::CHANNEL);
        let bend_range = io.param(Self::BEND_RANGE);
        let mode = io.param(Self::MODE);
        let sustain = io.param(Self::SUSTAIN);
        let mut events = ctx.midi_indexed().peekable();
        let mut event_position = None;
        for frame in 0..io.frames() {
            let listen = channel.map_or(frame, self.channel, |v| v.round().clamp(0.0, 16.0) as u8);
            let range = bend_range.at_or(frame, self.bend_range);
            let mode = mode.map_or(frame, self.mode, |v| v.round().clamp(0.0, 3.0) as usize);
            let sustain = sustain.map_or(frame, self.sustain, |v| v >= 0.5);
            // With the setting off, no pedal is down and nothing waits.
            if !sustain {
                self.pedals.fill(0);
                while let Some(id) = self.waiting.next_free(|_| false) {
                    self.end_note(id);
                }
            }
            let resized = self.allocator.voices().len() != capacity;
            let mut refresh = resized || self.previous_range != Some(range);
            self.allocator
                .configure(capacity, crate::voice::allocator_mode(mode), 1);
            if resized {
                self.retain_sounding_keys();
                // Preserve the surviving output when crossing mono's last-note velocity rule.
                for key in self.keys.iter_mut().flatten() {
                    if let Some(note) = self
                        .allocator
                        .voices()
                        .iter()
                        .filter_map(|voice| voice.note)
                        .find(|note| note.id == key.id)
                    {
                        key.velocity = note.velocity;
                    }
                }
                if capacity == 1
                    && let Some(note) = self.allocator.voices()[0].note
                {
                    self.mono_velocity = note.velocity;
                }
            }
            let mut levels = [0.0; 16];
            for (voice, level) in levels[..capacity].iter_mut().enumerate() {
                *level = crate::voice::stereo_mean(io, Self::LEVEL, voice, frame);
            }
            self.allocator
                .begin_frame((!io.uses_default(Self::LEVEL)).then_some(&levels[..capacity]));
            while let Some((at, index, event)) = events.peek() {
                if *at > frame {
                    break;
                }
                event_position = Some(*index);
                self.handle(event, listen, range, sustain, ctx, event_position);
                refresh = true;
                events.next();
            }
            if refresh {
                self.refresh(ctx, event_position, range);
            }
            self.previous_range = Some(range);
            for (voice, state) in self.allocator.voices().iter().enumerate() {
                let note = state.note;
                io.voice_output(Self::PITCH, voice, 0)[frame] = note.map_or(voice::UNUSED_PITCH, |note| note.pitch);
                io.voice_output(Self::GATE, voice, 0)[frame] = if state.gate { 1.0 } else { 0.0 };
                self.lit.record(state.gate);
                io.voice_output(Self::VELOCITY, voice, 0)[frame] = note.map_or(0.0, |note| note.velocity);
                io.voice_output(Self::PRESSURE, voice, 0)[frame] = note.map_or(0.0, |note| note.pressure);
                io.voice_output(Self::TIMBRE, voice, 0)[frame] = note.map_or(0.0, |note| note.timbre);
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::CHANNEL => self.channel = value.round() as u8,
            Self::BEND_RANGE => self.bend_range = value,
            Self::MODE => self.mode = value.round() as usize,
            Self::SUSTAIN => self.sustain = value >= 0.5,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.allocator.reset();
        self.keys.fill(None);
        self.serial = 0;
        self.mono_velocity = 0.0;
        self.previous_range = None;
        self.expression.fill([Expression::default(); 16]);
        self.generations.fill(0);
        // Panic lifts every pedal, so no note waits (panic.md).
        self.pedals.fill(0);
        self.waiting.clear();
        // Defensive: the engine takes the flag after each block, so it is
        // almost always empty here (telemetry.md, Gate values, rule 6).
        self.lit.clear();
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.lit.take();
    }
}

/// `core.io.midi-controller`: one MIDI controller, the pitch bend, or channel
/// aftertouch as a signal (MT-IO-04).
///
/// Spec: `docs/design/p1-modules.md`, Controller input.
pub static CONTROLLER_IN: ModuleDescriptor = ModuleDescriptor {
    id: "core.io.midi-controller",
    version: 1,
    name: "MIDI Controller",
    category: "I/O",
    family: kudelma_core::Family::Interface,
    description: "Turns a MIDI controller, the pitch bend, or channel aftertouch into a signal. Controllers and aftertouch go from 0 to 1, bend from -1 to 1.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The chosen source: 0 to 1 for a controller or aftertouch, -1 to 1 for pitch bend. 0 until a message arrives.",
        default: PortDefault::Value(0.0),
        // Bipolar, as the widest case: a port's polarity is static.
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "source",
            label: "Source",
            description: "What to follow: a controller number, the pitch bend wheel, or channel aftertouch.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Controller", "Pitch bend", "Aftertouch"]),
        ParamSpec {
            name: "controller",
            label: "Controller",
            description: "The controller number to follow, from 0 to 127, when the source is Controller.",
            min: 0.0,
            max: 127.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("source", &[0]),
        listen_param("The MIDI channel to listen to, from 1 to 16. 0 listens to all."),
        ParamSpec {
            name: "smoothing",
            label: "Smoothing",
            description: "About how long the output takes to reach a new value. 0 jumps at once.",
            min: 0.0,
            max: 0.5,
            default: 0.005,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(ControllerIn::new(config.sample_rate))),
    panel: Panel::new(
        11,
        6,
        &[
            Widget::select(0, 0, "source").wide(7),
            // Shown only for the Controller source (ADR-0030).
            Widget::number(7, 0, "controller").wide(4),
            Widget::number(0, 3, "channel").wide(4),
            Widget::knob(7, 3, "smoothing").wide(4),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `core.io.midi-controller`.
#[derive(Clone)]
struct ControllerIn {
    sample_rate: f32,
    /// The knob values. Modulated values count for one frame only.
    source: u8,
    controller: u8,
    channel: u8,
    /// The smoothing coefficient for the knob's `smoothing`.
    coefficient: f32,
    /// The last value of every controller number, from 0 to 1. Kept for
    /// all 128, so turning the `controller` knob shows that controller's
    /// last value at once.
    controllers: [f32; 128],
    /// The last pitch bend, from -1 to 1.
    bend: f32,
    /// The last channel pressure, from 0 to 1.
    pressure: f32,
    /// The smoothed output.
    out: f32,
}

impl ControllerIn {
    const SOURCE: usize = param_index!(CONTROLLER_IN, "source");
    const CONTROLLER: usize = param_index!(CONTROLLER_IN, "controller");
    const CHANNEL: usize = param_index!(CONTROLLER_IN, "channel");
    const SMOOTHING: usize = param_index!(CONTROLLER_IN, "smoothing");

    /// A module that has seen no messages, with the default parameters.
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            source: 0,
            controller: 1,
            channel: 0,
            coefficient: Self::coefficient(0.005, sample_rate),
            controllers: [0.0; 128],
            bend: 0.0,
            pressure: 0.0,
            out: 0.0,
        }
    }

    /// The one-pole coefficient that reaches about 99% of a new value in
    /// `seconds`, the same law as parameter smoothing. 0 seconds is 0: no
    /// smoothing.
    fn coefficient(seconds: f32, sample_rate: f32) -> f32 {
        if seconds.is_finite() && seconds > 0.0 {
            (-5.0 / (seconds * sample_rate).max(1.0)).exp()
        } else {
            0.0
        }
    }

    /// A 14-bit bend from -8192 to 8191 as -1 to 1, with the centre at 0
    /// and both ends reached exactly.
    fn bend_value(value: i16) -> f32 {
        if value < 0 {
            f32::from(value) / 8192.0
        } else {
            f32::from(value) / 8191.0
        }
    }

    /// Records one message, if it is on a channel `listen` accepts.
    fn handle(&mut self, message: MidiMessage, listen: u8) {
        match message {
            MidiMessage::ControlChange {
                channel,
                controller,
                value,
            } if NoteIn::accepts(listen, channel) => {
                self.controllers[usize::from(controller & 0x7F)] = f32::from(value) / 127.0;
            }
            MidiMessage::PitchBend { channel, value } if NoteIn::accepts(listen, channel) => {
                self.bend = Self::bend_value(value);
            }
            MidiMessage::ChannelPressure { channel, value } if NoteIn::accepts(listen, channel) => {
                self.pressure = f32::from(value) / 127.0;
            }
            _ => {}
        }
    }
}

impl Module for ControllerIn {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let source = io.param(Self::SOURCE);
        let controller = io.param(Self::CONTROLLER);
        let channel = io.param(Self::CHANNEL);
        let smoothing = io.param(Self::SMOOTHING);
        let ([], [out]) = io.split::<0, 1>();
        let mut events = ctx.midi().peekable();
        for (i, out) in out.iter_mut().enumerate() {
            let listen = channel.map_or(i, self.channel, |v| v.round().clamp(0.0, 16.0) as u8);
            // Every message at or before this frame lands on this frame,
            // so the output is the same at any block size.
            while let Some((frame, event)) = events.peek() {
                if *frame > i {
                    break;
                }
                self.handle(event.message(), listen);
                events.next();
            }
            let source = source.map_or(i, self.source, |v| v.round().clamp(0.0, 2.0) as u8);
            let number = controller.map_or(i, self.controller, |v| v.round().clamp(0.0, 127.0) as u8);
            let target = match source {
                0 => self.controllers[usize::from(number)],
                1 => self.bend,
                _ => self.pressure,
            };
            let coefficient = smoothing.map_or(i, self.coefficient, |seconds| {
                Self::coefficient(seconds, self.sample_rate)
            });
            self.out = target + (self.out - target) * coefficient;
            if (self.out - target).abs() < 1e-7 {
                // Land exactly, and keep denormals out.
                self.out = target;
            }
            *out = self.out;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SOURCE => self.source = value.round().clamp(0.0, 2.0) as u8,
            Self::CONTROLLER => self.controller = value.round().clamp(0.0, 127.0) as u8,
            Self::CHANNEL => self.channel = value.round().clamp(0.0, 16.0) as u8,
            Self::SMOOTHING => self.coefficient = Self::coefficient(value, self.sample_rate),
            _ => {}
        }
    }

    fn reset(&mut self) {
        // Forget every message: the output is 0 again, as before the first.
        self.controllers = [0.0; 128];
        self.bend = 0.0;
        self.pressure = 0.0;
        self.out = 0.0;
    }
}

/// The MIDI channel a module listens to: 0 every channel, 1 to 16 one.
pub(crate) const fn listen_param(description: &'static str) -> ParamSpec {
    ParamSpec {
        name: "channel",
        label: "Channel",
        description,
        min: 0.0,
        max: 16.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .reads_zero_as("All")
}

/// A gate output that is not per voice.
const fn plain_gate(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A Gate display value of 0 or 1, for a lamp beside a gate output.
const fn lamp(name: &'static str, label: &'static str, description: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description,
        // A pad can send note-off a few milliseconds after note-on, inside
        // one block, so the gate kind latches a short gate.
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// The most keys Key State can count: 128 keys on each of 16 channels of
/// every input.
const MAX_HELD: f32 = 128.0 * 16.0 * kudelma_core::MAX_MIDI_INPUTS as f32;

/// `core.io.key-state` (MT-IO-08): whether one key is held on the MIDI
/// input, whether any is, and how many are. Spec:
/// `docs/design/note-effects.md`, Key state.
pub static KEY_STATE: ModuleDescriptor = ModuleDescriptor {
    id: "core.io.key-state",
    version: 1,
    name: "Key State",
    category: "I/O",
    family: kudelma_core::Family::Interface,
    description: "Reports whether one key is held on the MIDI input, whether any key is, and how many are.",
    inputs: &[],
    outputs: &[
        plain_gate("held", "Held", "High while the chosen key is held."),
        plain_gate("any", "Any", "High while at least one key is held."),
        PortSpec {
            name: "count",
            label: "Count",
            signal: SignalType::Modulation,
            description: "How many keys are held, on the channels it listens to.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 128.0),
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "key",
            label: "Key",
            description: "The key to watch, in semitones from middle C: 0 is C4, MIDI note 60.",
            min: -60.0,
            max: 67.0,
            default: 0.0,
            unit: "st",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .reads_as_note(),
        listen_param("The MIDI channel to listen to, from 1 to 16. 0 listens to all."),
    ],
    role: ModuleRole::Dsp(|_| Box::new(KeyState::default())),
    panel: Panel::new(
        12,
        6,
        &[
            Widget::number(0, 0, "key").wide(6),
            Widget::number(6, 0, "channel").wide(6),
            // The second row stands one grid row lower, so the readout's
            // caption clears the numbers' boxes. The count says "3 held": it
            // is how many keys light Any's lamp.
            Widget::readout_text(3, 3, 6, "count", count_held),
            Widget::light(0, 0, "held").beside("held"),
            Widget::light(0, 0, "any").beside("any"),
        ],
    )
    .spoken(key_state_spoken),
    displays: &[
        lamp("held", "Held", "Lit while the chosen key is held."),
        lamp("any", "Any", "Lit while any key is held."),
        DisplaySpec {
            name: "count",
            label: "Count",
            description: "How many keys are held.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: MAX_HELD,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// A MIDI note number as a name with its octave, "C4" for 60.
pub(crate) fn note_name(note: i32) -> String {
    kudelma_core::note_text((note - 60) as f32 / 120.0)
}

/// Key State's count as its readout says it: "3 held".
fn count_held(read: &PanelRead<'_>) -> String {
    let count = read
        .displays
        .get(KeyState::COUNT_DISPLAY)
        .copied()
        .filter(|v| v.is_finite());
    format!("{} held", count.unwrap_or(0.0).round() as u32)
}

/// "all" for 0, else the channel number.
fn channel_words(value: f32) -> String {
    match value.round() as i32 {
        0 => "all".to_string(),
        n => n.to_string(),
    }
}

/// "Key State, Key C4, Channel all, held, 3 keys".
fn key_state_spoken(read: &PanelRead<'_>) -> String {
    let key = read.params.get(KeyState::KEY).copied().unwrap_or(0.0);
    let channel = read.params.get(KeyState::CHANNEL).copied().unwrap_or(0.0);
    let held = read.displays.get(KeyState::HELD_DISPLAY).is_some_and(|v| *v > 0.5);
    let count = read
        .displays
        .get(KeyState::COUNT_DISPLAY)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
        .round() as u32;
    let keys = if count == 1 {
        "1 key".to_string()
    } else {
        format!("{count} keys")
    };
    format!(
        "Key State, Key {}, Channel {}, {}, {keys}",
        note_name(key.round() as i32 + 60),
        channel_words(channel),
        if held { "held" } else { "not held" }
    )
}

/// State for `core.io.key-state`: how many inputs hold each key on each
/// channel, and the total per channel. Every channel is tracked whatever
/// `channel` says, so changing it counts at once from the keys held now.
#[derive(Clone)]
struct KeyState {
    /// For each input, a bit per key per channel.
    held: [[u128; 16]; kudelma_core::MAX_MIDI_INPUTS as usize],
    /// How many inputs hold each key on each channel.
    holders: [[u8; 128]; 16],
    /// Keys held per channel, over every input.
    per_channel: [u32; 16],
    key: f32,
    channel: f32,
    /// Whether Held was high at a frame of the block.
    held_lit: BlockFlag,
    /// Whether Any was high at a frame of the block.
    any_lit: BlockFlag,
    /// The last frame's count, for its display.
    count: f32,
}

impl Default for KeyState {
    fn default() -> Self {
        Self {
            held: [[0; 16]; kudelma_core::MAX_MIDI_INPUTS as usize],
            holders: [[0; 128]; 16],
            per_channel: [0; 16],
            key: 0.0,
            channel: 0.0,
            held_lit: BlockFlag::default(),
            any_lit: BlockFlag::default(),
            count: 0.0,
        }
    }
}

impl KeyState {
    const KEY: usize = param_index!(KEY_STATE, "key");
    const CHANNEL: usize = param_index!(KEY_STATE, "channel");
    const HELD_DISPLAY: usize = 0;
    const COUNT_DISPLAY: usize = 2;

    /// Marks one key held or released on one input and channel. A second
    /// note-on for a held key, or a note-off for a free one, changes nothing.
    fn set(&mut self, input: usize, channel: u8, note: u8, down: bool) {
        let Some(bits) = self.held.get_mut(input) else {
            return;
        };
        let (channel, note) = (usize::from(channel & 15), note & 127);
        let bit = 1u128 << note;
        if (bits[channel] & bit != 0) == down {
            return;
        }
        bits[channel] ^= bit;
        let holders = &mut self.holders[channel][usize::from(note)];
        if down {
            *holders += 1;
            self.per_channel[channel] += 1;
        } else {
            *holders -= 1;
            self.per_channel[channel] -= 1;
        }
    }
}

impl Module for KeyState {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let key = io.param(Self::KEY);
        let channel = io.param(Self::CHANNEL);
        let ([], [held_out, any_out, count_out]) = io.split::<0, 3>();
        let mut events = ctx.midi().peekable();
        for i in 0..held_out.len() {
            // Every message at or before this frame lands on this frame,
            // so the outputs are the same at any block size.
            while let Some((frame, event)) = events.peek() {
                if *frame > i {
                    break;
                }
                match event.message() {
                    MidiMessage::NoteOn { channel, note, .. } => {
                        self.set(usize::from(event.input), channel, note, true)
                    }
                    MidiMessage::NoteOff { channel, note } => self.set(usize::from(event.input), channel, note, false),
                    _ => {}
                }
                events.next();
            }
            let listen = channel.map_or(i, self.channel, |v| v).round().clamp(0.0, 16.0) as usize;
            let note = (key.at_or(i, self.key).round().clamp(-60.0, 67.0) as i32 + 60) as usize;
            let channels = if listen == 0 { 0..16 } else { listen - 1..listen };
            let mut count = 0;
            let mut held = false;
            for c in channels {
                count += self.per_channel[c];
                held |= self.holders[c][note] > 0;
            }
            let held = if held { 1.0 } else { 0.0 };
            let any = if count > 0 { 1.0 } else { 0.0 };
            held_out[i] = held;
            any_out[i] = any;
            count_out[i] = count as f32;
            self.held_lit.record(held > 0.0);
            self.any_lit.record(any > 0.0);
            self.count = count as f32;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::KEY => self.key = value,
            Self::CHANNEL => self.channel = value,
            _ => {}
        }
    }

    fn reset(&mut self) {
        // Release every key.
        self.held = [[0; 16]; kudelma_core::MAX_MIDI_INPUTS as usize];
        self.holders = [[0; 128]; 16];
        self.per_channel = [0; 16];
        // Defensive: the engine takes the flag after each block, so it is
        // almost always empty here (telemetry.md, Gate values, rule 6).
        self.held_lit.clear();
        self.any_lit.clear();
        self.count = 0.0;
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.held_lit.take();
        values[1] = self.any_lit.take();
        values[2] = self.count;
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &NOTE_IN,
    &CONTROLLER_IN,
    &KEY_STATE,
];

#[cfg(test)]
mod tests;
