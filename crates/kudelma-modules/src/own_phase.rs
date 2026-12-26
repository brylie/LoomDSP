//! The own phase: what a phase input reads while no cable is connected
//! ([ADR-0042](../../../docs/adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md),
//! `docs/design/oscillators.md`).
//!
//! Everything a module with an own phase needs is here, so the next one
//! copies nothing: the `pitch`, `phase`, and `phase_mod` ports, the `tune` and
//! `octave` knobs, the phase itself ([`PitchedPhase`], shared with the
//! Phase Generator so the two are bit-identical), [`shift`], which adds `phase_mod`
//! as Phase Shift adds its offset, and [`split`], which reads one call's
//! inputs. The ADR has the checklist, and `tests/own_phase.rs` checks every
//! module that declares [`PortDefault::OwnPhase`]. Why `phase_mod` is phase
//! modulation, and what its depth means:
//! [Phase modulation and FM](../../../docs/learn/phase-modulation.md).

use kudelma_core::signal::{WrapDetector, pitch};
use kudelma_core::{
    Channels, ModuleDescriptor, Param, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, SignalType,
};
use kudelma_dsp::hard_sync::{Synced, Wave, edge_fraction};
use kudelma_dsp::phase::{Phasor, wrap};

/// A phase moved along its cycle by a knob and an offset, all in cycles:
/// `wrap(wrap(phase) + knob + wrap(offset))`, added left to right. A phase
/// that is not finite gives 0, and an offset that is not finite adds 0.
/// Each term is wrapped first, so a huge value cannot overflow the sum or
/// lose its fraction. Phase Shift and the `phase_mod` input of every module with
/// an own phase share it, so the two are the same, bit for bit
/// (oscillators.md, rules 10 and 15).
#[inline]
pub(crate) fn shift(phase: f32, knob: f32, offset: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let moved = if offset.is_finite() { wrap(offset) } else { 0.0 };
    wrap(wrap(phase) + knob + moved)
}

/// The `tune` parameter of Phase.
pub(crate) const TUNE_PARAM: ParamSpec = ParamSpec {
    name: "tune",
    label: "Tune",
    description: "Shifts the pitch in semitones.",
    min: -48.0,
    max: 48.0,
    default: 0.0,
    unit: "st",
    options: ParamOptions::DEFAULT,
}
.signed();

/// The `octave` parameter of Phase.
pub(crate) const OCTAVE_PARAM: ParamSpec = ParamSpec {
    name: "octave",
    label: "Octave",
    description: "Shifts the pitch in whole octaves.",
    min: -10.0,
    max: 10.0,
    default: 0.0,
    unit: "oct",
    options: ParamOptions::DEFAULT,
}
.signed()
.integer();

/// The `pitch` input of a module with an own phase. It must be input 0.
pub(crate) const PITCH_PORT: PortSpec = PortSpec {
    name: "pitch",
    label: "Pitch",
    signal: SignalType::Pitch,
    description: "Sets the frequency. 0 is middle C, and +0.1 is one octave up. Ignored while a phase cable is connected.",
    default: PortDefault::Value(0.0),
    range: kudelma_core::PortRange::Signal,
    channels: Channels::Downmix,
};

/// The `phase` input of a module with an own phase. It must be input 1.
/// With no cable it reads the module's own phase (rule 1).
pub(crate) const PHASE_PORT: PortSpec = PortSpec {
    name: "phase",
    label: "Phase",
    signal: SignalType::Phase,
    description: "Position in the wave, from 0 to 1. With no cable, the oscillator runs its own phase at the pitch. A cable replaces it.",
    default: PortDefault::OwnPhase,
    range: kudelma_core::PortRange::Signal,
    channels: Channels::Downmix,
};

/// The `phase_mod` input of a module with an own phase. It must be input 2. It
/// adds to the phase the wave reads, after the own phase or a cable is
/// chosen (oscillators.md, rules 10 and 11).
pub(crate) const PM_PORT: PortSpec = PortSpec {
    name: "phase_mod",
    label: "Phase mod",
    signal: SignalType::Modulation,
    description: "Adds to where the wave is read, in cycles: 1 is one whole cycle. Patch a modulator here for FM tones. Unlike Pitch, a smooth modulator, such as a sine, keeps the pitch.",
    default: PortDefault::Value(0.0),
    range: kudelma_core::PortRange::Signal,
    channels: Channels::Downmix,
};

/// The `sync` input of a module with an own phase. It must be input 3. Each
/// wrap of the phase patched here restarts the own phase, band-limited
/// (oscillators.md, [Hard sync](../../../docs/design/oscillators.md#hard-sync)).
pub(crate) const SYNC_PORT: PortSpec = PortSpec {
    name: "sync",
    label: "Sync",
    signal: SignalType::Phase,
    description: "Hard sync. Patch another Phase Generator here: each time it wraps, the wave starts its cycle again. The tone takes that phase's pitch, and this oscillator's own pitch shapes it. While a cable is in, the wave plays two samples late. Ignored while Phase has a cable: put a Phase Generator in that phase's path instead, and use its Reset.",
    default: PortDefault::Value(0.0),
    range: kudelma_core::PortRange::Signal,
    channels: Channels::Downmix,
};

/// The `tune` knob of a module with an own phase: Phase's, with what a
/// phase cable does to it.
pub(crate) const OWN_TUNE: ParamSpec = ParamSpec {
    description: "Shifts the pitch in semitones. Ignored while a phase cable is connected.",
    ..TUNE_PARAM
};

/// The `octave` knob of a module with an own phase: Phase's, with what a
/// phase cable does to it.
pub(crate) const OWN_OCTAVE: ParamSpec = ParamSpec {
    description: "Shifts the pitch in octaves. Ignored while a phase cable is connected.",
    ..OCTAVE_PARAM
};

/// A phase that runs at a pitch, shifted by a tune in semitones and an
/// octave. Phase runs one, and so does every module with an own phase
/// while its phase input has no cable (oscillators.md, rule 1). Sharing it
/// means an own phase is the same, bit for bit, as a Phase Generator in front.
#[derive(Clone)]
pub(crate) struct PitchedPhase {
    phasor: Phasor,
    sample_rate: f32,
    /// The `tune` knob, in semitones.
    tune: f32,
    /// The `octave` knob, a whole number.
    octave: f32,
    /// How far the phase moved to get to where it is now. The step of a
    /// frame moves the phase after it is read, so this is the step of the
    /// frame before, which differs while the pitch moves.
    moved: f64,
    /// True while a phase cable replaced this phase in the last frame read,
    /// so it played no pitch of its own.
    cabled: bool,
}

impl PitchedPhase {
    /// A phase at 0, with both knobs at 0.
    pub(crate) fn new(sample_rate: f32) -> Self {
        Self {
            phasor: Phasor::new(),
            sample_rate,
            tune: 0.0,
            octave: 0.0,
            moved: 0.0,
            cabled: false,
        }
    }

    /// The pitch this phase played at in its last frame, in pitch units,
    /// with the knobs counted: what a face shows as the voice's note. Not a
    /// number before the first frame and while a phase cable drives the
    /// wave, as no pitch of its own plays then.
    pub(crate) fn pitch(&self) -> f32 {
        if self.cabled || self.moved <= 0.0 {
            return f32::NAN;
        }
        let hz = (self.moved * f64::from(self.sample_rate)) as f32;
        pitch::from_hz(hz)
    }

    /// The phase for frame `i`, then one step on at `pitch` plus the knobs.
    /// A modulated knob counts for this frame only, and a modulated octave
    /// rounds to a whole octave as the knob does.
    #[inline]
    pub(crate) fn tick(&mut self, i: usize, pitch_in: f32, tune: Param<'_>, octave: Param<'_>) -> f32 {
        let step = self.step(i, pitch_in, tune, octave);
        self.moved = step;
        self.cabled = false;
        self.phasor.tick(step)
    }

    /// The step for frame `i`, from `pitch` plus the knobs, as [`tick`]
    /// moves by.
    ///
    /// [`tick`]: Self::tick
    #[inline]
    pub(crate) fn step(&self, i: usize, pitch_in: f32, tune: Param<'_>, octave: Param<'_>) -> f64 {
        let octave = octave.map_or(i, self.octave, f32::round);
        let offset = tune.at_or(i, self.tune) * pitch::PER_SEMITONE + octave * pitch::PER_OCTAVE;
        // A high pitch overflows `to_hz` to infinity, and `step_for` limits
        // that, so a patch recovers when the pitch comes back (#121). A
        // pitch that is not a number runs at the same largest step, not at
        // the step of 0 `step_for` gives NaN, so the phase keeps moving
        // (oscillators.md, rule 5).
        let hz = pitch::to_hz(pitch_in + offset);
        let hz = if hz.is_nan() { f32::INFINITY } else { hz };
        Phasor::step_for(hz, self.sample_rate)
    }

    /// The phase for this frame, then one step on by `step`. With `restart`,
    /// the phase starts again at 0 that share of a frame ago, as hard sync
    /// restarts it, and comes here at the speed it already had.
    #[inline]
    fn next(&mut self, step: f64, restart: Option<f32>) -> f64 {
        if let Some(late) = restart {
            self.phasor.set(f64::from(late) * self.moved);
        }
        let phase = self.phasor.phase();
        self.phasor.advance(step);
        self.moved = step;
        self.cabled = false;
        phase
    }

    /// Sets the tune knob, in semitones.
    pub(crate) fn set_tune(&mut self, semitones: f32) {
        self.tune = semitones;
    }

    /// Sets the octave knob. It rounds to a whole octave.
    pub(crate) fn set_octave(&mut self, octaves: f32) {
        self.octave = octaves.round();
    }

    /// Puts the phase at `place`, for a module that goes on from where a
    /// phase cable left it.
    pub(crate) fn set_phase(&mut self, place: f64) {
        self.phasor.set(place);
    }

    /// Sets the phase back to 0.
    pub(crate) fn reset(&mut self) {
        self.phasor.reset();
        self.moved = 0.0;
        self.cabled = false;
    }
}

/// Where a module with an own phase finds its phase input and tuning knobs,
/// read from its descriptor when the crate builds.
#[derive(Clone, Copy)]
pub(crate) struct OwnPhasePorts {
    phase_in: usize,
    /// The `sync` input, or `None` for a module with no hard sync.
    sync_in: Option<usize>,
    tune: usize,
    octave: usize,
}

impl OwnPhasePorts {
    /// The indices in `descriptor`. Fails the build unless `pitch` is input
    /// 0, `phase` input 1, `phase_mod` input 2, and `sync` input 3, which
    /// [`split`] needs, and the module has `tune` and `octave`.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the own-phase names any oscillator shares (ADR-0080)"
    )]
    pub(crate) const fn of(descriptor: &ModuleDescriptor) -> Self {
        let ports = Self::shared(descriptor);
        assert!(
            matches!(descriptor.input_index("sync"), Some(3)),
            "sync must be input 3"
        );
        Self {
            sync_in: Some(3),
            ..ports
        }
    }

    /// The indices in `descriptor`, for a module with no `sync` input, whose
    /// own phase never restarts. Fails the build unless `pitch` is input 0,
    /// `phase` input 1, and `phase_mod` input 2, the module has `tune` and
    /// `octave`, and no input is named `sync`.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the own-phase names any oscillator shares (ADR-0080)"
    )]
    pub(crate) const fn unsynced(descriptor: &ModuleDescriptor) -> Self {
        assert!(
            descriptor.input_index("sync").is_none(),
            "an unsynced module has no sync input"
        );
        Self::shared(descriptor)
    }

    /// The indices both kinds share, with no `sync` input.
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: the own-phase names any oscillator shares (ADR-0080)"
    )]
    #[expect(
        clippy::unwrap_used,
        reason = "the descriptor is fixed, so this fails on every call or on none, and every test that makes the module calls it, so a wrong one never reaches a patch"
    )]
    const fn shared(descriptor: &ModuleDescriptor) -> Self {
        use kudelma_core::shared_names::own_phase::{OCTAVE, PHASE, PHASE_MOD, PITCH, TUNE};
        assert!(
            matches!(descriptor.input_index(PITCH), Some(0)),
            "pitch must be input 0"
        );
        assert!(
            matches!(descriptor.input_index(PHASE), Some(1)),
            "phase must be input 1"
        );
        assert!(
            matches!(descriptor.input_index(PHASE_MOD), Some(2)),
            "phase_mod must be input 2"
        );
        Self {
            phase_in: 1,
            sync_in: None,
            tune: descriptor.param_index(TUNE).unwrap(),
            octave: descriptor.param_index(OCTAVE).unwrap(),
        }
    }

    /// Sets a tuning knob on `phase`, if `index` is `tune` or `octave`.
    /// Returns false for any other parameter, for the module to handle.
    pub(crate) fn set_param(self, phase: &mut PitchedPhase, index: usize, value: f32) -> bool {
        if index == self.tune {
            phase.set_tune(value);
        } else if index == self.octave {
            phase.set_octave(value);
        } else {
            return false;
        }
        true
    }
}

/// Where a module reads its phase for one call: its own, run from the
/// pitch and the knobs, or the cable's (oscillators.md, rules 1 and 2),
/// moved by `phase_mod` (rule 10).
pub(crate) struct PhaseIn<'a> {
    /// True while this voice reads the phase input's default.
    own: bool,
    pitch: &'a [f32],
    cable: &'a [f32],
    /// The `phase_mod` input, in cycles. Unplugged, it reads 0 and adds nothing.
    pm: &'a [f32],
    /// The `sync` input: a phase whose wraps restart the own phase.
    sync: &'a [f32],
    /// True while this voice syncs: `sync` has a cable and the own phase
    /// plays (rule 20).
    syncing: bool,
    /// True when every `phase_mod` value of this call is 0, so the sum can be
    /// skipped. It keys on the values only, never on the cable: for 5 ms
    /// after a pull the input still ramps to 0 (rule 16).
    still: bool,
    tune: Param<'a>,
    octave: Param<'a>,
}

impl PhaseIn<'_> {
    /// The phase cable's value at frame `i`, before `phase_mod`; `None`
    /// while the own phase plays.
    #[inline]
    pub(crate) fn cable_at(&self, i: usize) -> Option<f32> {
        (!self.own).then(|| self.cable[i])
    }

    /// The own phase's step for frame `i`, from the pitch and the knobs, as
    /// the own phase would move by. A wave that changes with its speed, such
    /// as the Additive's fade at the top of the band, reads it while hard
    /// sync plays, when no read phase is at hand.
    #[inline]
    pub(crate) fn own_step(&self, i: usize, own: &PitchedPhase) -> f64 {
        own.step(i, self.pitch[i], self.tune, self.octave)
    }

    /// The `phase_mod` input at frame `i`, in cycles, as it moves the read:
    /// 0 while it is not finite. A wave that changes with its speed takes
    /// this input's change into it (oscillators.md, rule 14).
    #[inline]
    pub(crate) fn moved_by(&self, i: usize) -> f32 {
        let pm = self.pm[i];
        if pm.is_finite() { wrap(pm) } else { 0.0 }
    }

    /// True while `sync` restarts the own phase: it has a cable, and no
    /// cable on `phase` replaces the own phase (oscillators.md, rule 20).
    #[inline]
    pub(crate) fn syncing(&self) -> bool {
        self.syncing
    }

    /// The `sync` input at frame `i`, for a module that restarts more than
    /// its phase on a wrap, such as the Chaotic source's system. 0 for a
    /// module with no `sync` input.
    #[inline]
    pub(crate) fn sync_at(&self, i: usize) -> f32 {
        self.sync.get(i).copied().unwrap_or(0.0)
    }

    /// The phase the wave reads at frame `i`: the own phase or the
    /// cable's, moved by `phase_mod` as Phase Shift with its knob at 0 would move
    /// it. The own phase only moves while it is used, so it holds while a
    /// cable is connected (rule 3).
    #[inline]
    pub(crate) fn at(&self, i: usize, own: &mut PitchedPhase) -> f32 {
        let phase = if self.own {
            own.tick(i, self.pitch[i], self.tune, self.octave)
        } else {
            own.cabled = true;
            self.cable[i]
        };
        if !self.still {
            shift(phase, 0.0, self.pm[i])
        } else if phase.is_finite() {
            // What `shift` gives with nothing to add, bit for bit. The own
            // phase is wrapped too: `Phasor` rounds its f64 phase to f32,
            // so a phase just under 1 can read 1.0, which `shift` gives as
            // 0. A reader that does not wrap first must see the same.
            wrap(phase)
        } else {
            0.0
        }
    }
}

/// One call's phase inputs and the first output, for a module with an own
/// phase. Read any other parameter from `io` before calling this.
#[inline]
pub(crate) fn split<'a>(io: &'a mut PortIo<'_>, ports: OwnPhasePorts) -> (PhaseIn<'a>, &'a mut [f32]) {
    let (phase_in, [out]) = split_outputs::<1>(io, ports);
    (phase_in, out)
}

/// [`split`] for a module with `N` outputs, all of them returned.
#[inline]
pub(crate) fn split_outputs<'a, const N: usize>(
    io: &'a mut PortIo<'_>,
    ports: OwnPhasePorts,
) -> (PhaseIn<'a>, [&'a mut [f32]; N]) {
    let own = io.uses_default(ports.phase_in);
    let syncing = own && ports.sync_in.is_some_and(|sync| !io.uses_default(sync));
    let (tune, octave) = (io.param(ports.tune), io.param(ports.octave));
    let ([pitch, cable, pm, sync], outs) = if ports.sync_in.is_some() {
        io.split::<4, N>()
    } else {
        // No sync input: an empty one, never read, as `syncing` stays false.
        let ([pitch, cable, pm], outs) = io.split::<3, N>();
        ([pitch, cable, pm, &[][..]], outs)
    };
    let still = pm.iter().all(|&v| v == 0.0);
    (
        PhaseIn {
            own,
            pitch,
            cable,
            pm,
            sync,
            syncing,
            still,
            tune,
            octave,
        },
        outs,
    )
}

/// How many frames the change to the synced wave takes, and the change back.
/// It is short, two thirds of a millisecond at 48 kHz, as the two waves are
/// [`DELAY`](kudelma_dsp::hard_sync::DELAY) samples apart and cancel at some high
/// tones while both play.
const FADE: u16 = 32;

/// The state of hard sync for one voice of a module with an own phase
/// (oscillators.md, [Hard sync](../../../docs/design/oscillators.md#hard-sync)).
///
/// While `sync` has no cable, the module runs its usual code and calls
/// [`HardSync::rest`], so the wave is the same, bit for bit, as with no
/// `sync` at all (rule 19). While it has one, or the synced wave still fades
/// out after a pull ([`HardSync::fading`]), the module calls
/// [`HardSync::run`]. That plays the usual wave until the master first wraps,
/// so a cable that never wraps, such as one at 0, sounds as no cable does
/// (ADR-0043). From the first wrap on, each wrap restarts the own phase, and
/// the synced wave fades in over the usual one (rule 21).
#[derive(Clone)]
pub(crate) struct HardSync {
    /// Finds the master's wraps.
    master: WrapDetector,
    /// The master's last finite phase, for the share of a sample since a
    /// wrap; `None` before the first.
    previous: Option<f32>,
    /// The last `phase_mod`, wrapped, in `f64`.
    pm: f64,
    /// The phase the wave was read at last, in `f64`.
    read: f64,
    /// The synced wave.
    synced: Synced,
    /// True from the first wrap after `sync` was plugged in: the wave
    /// restarts at each wrap.
    engaged: bool,
    /// While the synced wave fades in, the phase the usual wave reads, with
    /// no restart in it, so only the filtered wave ever jumps at a wrap.
    /// `None` once the synced wave plays alone, or while it fades out.
    free: Option<f64>,
    /// How much of the synced wave plays, from 0 to [`FADE`]. It moves one
    /// step per frame, so the block size cannot change it.
    fade: u16,
}

impl HardSync {
    /// No sync yet.
    pub(crate) fn new() -> Self {
        Self {
            master: WrapDetector::default(),
            previous: None,
            pm: 0.0,
            read: 0.0,
            synced: Synced::new(),
            engaged: false,
            free: None,
            fade: 0,
        }
    }

    /// Back to no sync, with no fade.
    #[inline]
    pub(crate) fn reset(&mut self) {
        self.rest();
        self.pm = 0.0;
        self.read = 0.0;
        self.synced.reset();
        self.free = None;
        self.fade = 0;
    }

    /// True while the synced wave still plays under the usual one, after the
    /// cable was pulled.
    #[inline]
    pub(crate) fn fading(&self) -> bool {
        self.fade > 0
    }

    /// Forgets the master, for a call with no `sync` cable.
    #[inline]
    pub(crate) fn rest(&mut self) {
        self.engaged = false;
        self.previous = None;
        self.master.reset();
    }

    /// Fills `out` while `sync` has a cable or the synced wave fades out. A
    /// fade in that has begun ends before a fade out begins, as the own phase
    /// and the free one differ by then.
    /// `wave(i)` is the wave for frame `i`, called once per frame, in order;
    /// `plain(wave, phase)` is the module's usual sample at a read phase.
    /// `phase_mod` moves the read as it does unsynced, and a restart lands
    /// where it puts the read (rule 27).
    #[inline]
    pub(crate) fn run<W: Wave>(
        &mut self,
        input: &PhaseIn<'_>,
        own: &mut PitchedPhase,
        out: &mut [f32],
        mut wave: impl FnMut(usize) -> W,
        mut plain: impl FnMut(&W, f32) -> f32,
    ) {
        if !input.syncing {
            self.rest();
        }
        for (i, out) in out.iter_mut().enumerate() {
            let wave = wave(i);
            let edge = if input.syncing { self.edge(input.sync[i]) } else { None };
            let pm = Self::wrapped(input.pm[i]);
            // The shorter way round from the last `phase_mod` to this one.
            let moved = pm - self.pm;
            let moved = moved - moved.round();
            self.pm = pm;
            // How far the read phase came since the last frame.
            let read_step = own.moved + moved;
            if !self.engaged && edge.is_none() && self.free.is_none() {
                // As unsynced, bit for bit: the own phase moved by
                // `phase_mod` as `PhaseIn::at` moves it.
                let phase = input.at(i, own);
                let last = core::mem::replace(&mut self.read, f64::from(phase));
                *out = plain(&wave, phase);
                if self.fade > 0 {
                    let step = if input.own {
                        read_step
                    } else {
                        // A phase cable came in: its step, the shorter way
                        // round.
                        let step = self.read - last;
                        step - step.round()
                    };
                    let synced = self.synced.tick_at(&wave, self.read, step, None);
                    *out = self.mixed(*out, synced);
                    self.fade -= 1;
                }
                continue;
            }
            if edge.is_some() {
                if self.fade == 0 && self.free.is_none() {
                    // The first wrap. A synced wave that still fades goes on
                    // as it is.
                    self.synced.resume(&wave, self.read, read_step);
                }
                if self.fade < FADE && self.free.is_none() {
                    self.free = Some(own.phasor.phase());
                }
                self.engaged = true;
            }
            let step = own.step(i, input.pitch[i], input.tune, input.octave);
            let phase = own.next(step, edge) + pm;
            let synced = self.synced.tick_at(&wave, phase, read_step, edge);
            self.read = self.synced.phase();
            *out = synced;
            if let Some(free) = self.free {
                let read = free + pm;
                *out = self.mixed(plain(&wave, wrap((read - read.floor()) as f32)), synced);
                self.fade += 1;
                self.free = (self.fade < FADE).then(|| {
                    let next = free + step;
                    next - next.floor()
                });
            }
        }
    }

    /// The usual wave and the synced one, mixed by the fade: the two are
    /// nearly the same wave, so their shares add up to 1.
    #[inline]
    fn mixed(&self, plain: f32, synced: f32) -> f32 {
        plain + f32::from(self.fade) / f32::from(FADE) * (synced - plain)
    }

    /// The share of a sample since the master wrapped, on a frame where it
    /// did. A phase that is not finite is no wrap, and the first frame after
    /// the cable came in has nothing to wrap from.
    #[inline]
    fn edge(&mut self, master: f32) -> Option<f32> {
        if !master.is_finite() {
            return None;
        }
        let wrapped = self.master.wrapped(master);
        let previous = self.previous.replace(master)?;
        wrapped.then(|| edge_fraction(previous, master))
    }

    /// `phase_mod` as a place in the cycle; 0 when it is not finite, as
    /// [`shift`] adds nothing for it.
    #[inline]
    fn wrapped(pm: f32) -> f64 {
        if pm.is_finite() { f64::from(wrap(pm)) } else { 0.0 }
    }
}

#[cfg(test)]
mod tests;
