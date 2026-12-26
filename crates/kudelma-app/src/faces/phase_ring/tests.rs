use super::*;
use kudelma_core::{EngineConfig, input, output, param};
use kudelma_modules::{clock, gate, lfo, midi, phase, transport};
use std::time::{Duration, Instant};

/// A controller with the built-in modules and nothing in it.
fn controller() -> Controller {
    kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(48_000.0)).controller
}

/// Adds `kind` with `params` set, and gives its id.
fn add(
    c: &mut Controller,
    kind: &'static kudelma_core::ModuleDescriptor,
    params: &[(kudelma_core::ParamKey, f32)],
) -> ModuleId {
    let id = c.add_module(kind).unwrap();
    for &(key, value) in params {
        c.set(id, key, value).unwrap();
    }
    id
}

/// The ring form of a module's face.
fn form_of(c: &Controller, id: ModuleId) -> RingForm {
    let d = c.graph().node(id).unwrap().descriptor;
    match d.face().unwrap().1.draws {
        kudelma_core::FaceDraw::PhaseRing { form } => form,
        _ => panic!("{} has no ring", d.id),
    }
}

/// The patch's Transport, added if it has none yet.
fn transport(c: &mut Controller) -> ModuleId {
    match c.transport_module() {
        Some(transport) => transport,
        None => c.add_module(&transport::TRANSPORT).unwrap(),
    }
}

/// A ring's whole spoken line: its name and settings, then its live words.
fn line(c: &Controller, id: ModuleId, now: &RingInputs) -> String {
    let node = c.graph().node(id).unwrap();
    let d = node.descriptor;
    let form = form_of(c, id);
    let mut parts = value(d, d.face().unwrap().1, &form, node, 0, false).parts;
    parts.extend(live_words(&form, node, now));
    parts.join(" ")
}

/// Each phase ring says the line module-faces.md gives it: each ring
/// named by what it is and where its phase comes from; Clock and Transport
/// never "own phase" (Which phase ring is which).
#[test]
fn each_phase_ring_says_its_line() {
    let mut c = controller();
    let out = |v: f32| RingInputs {
        output: Some(v),
        ..RingInputs::default()
    };
    let both = |input: f32, bar: bool, output: f32| RingInputs {
        input: Some((input, bar)),
        output: Some(output),
        from_bar: bar,
        ..RingInputs::default()
    };
    let clock = add(&mut c, &clock::CLOCK, &[]);
    assert_eq!(
        line(&c, clock, &out(0.5)),
        "Clock phase ring, 1/4 note length. Cycle phase 0.50, from the transport."
    );
    let phase = add(&mut c, &phase::PHASE, &[]);
    assert_eq!(line(&c, phase, &out(0.37)), "Phase Generator phase ring. Phase 0.37.");
    let follows = RingInputs {
        cabled: true,
        ..both(0.37, false, 0.12)
    };
    assert_eq!(
        line(&c, phase, &follows),
        "Phase Generator phase ring. Following a cable. Phase 0.12."
    );
    let scale = add(
        &mut c,
        &phase::SCALE,
        &[
            (param!(phase::SCALE, "multiply"), 3.0),
            (param!(phase::SCALE, "divide"), 2.0),
        ],
    );
    assert_eq!(
        line(&c, scale, &both(0.37, true, 0.56)),
        "Phase Ratio phase ring. 3 over 2. Input: bar phase 0.37, output 0.56. Both meet at 0 every 2 bars."
    );
    let second = RingInputs {
        turn: Some(2.0),
        ..both(0.37, true, 0.56)
    };
    assert_eq!(
        line(&c, scale, &second),
        "Phase Ratio phase ring. 3 over 2. Input: bar phase 0.37, output 0.56, turn 2 of 2. Both meet at 0 every 2 bars."
    );
    let shift = add(&mut c, &phase::SHIFT, &[(param!(phase::SHIFT, "offset"), 0.1)]);
    assert_eq!(
        line(&c, shift, &both(0.37, true, 0.47)),
        "Phase Shift phase ring. Offset 0.10. Input: bar phase 0.37, output 0.47."
    );
    assert_eq!(
        line(&c, shift, &both(0.37, false, 0.47)),
        "Phase Shift phase ring. Offset 0.10. Input 0.37, output 0.47."
    );
    let split = add(&mut c, &phase::SPLIT, &[(param!(phase::SPLIT, "parts"), 4.0)]);
    assert_eq!(
        line(&c, split, &both(0.37, true, 0.0)),
        "Phase Split phase ring. 4 parts. Input: bar phase 0.37, part 2 plays."
    );
    let coupled = add(&mut c, &phase::COUPLED, &[]);
    for (together, words) in [
        (None, ", drifting"),
        (Some(0.0), ", drifting"),
        (Some(1.0), ", drifting"),
        (Some(2.0), ", 2 fire together, 2 apart"),
        (Some(3.0), ", 3 fire together, 1 apart"),
        (Some(4.0), " fire together"),
    ] {
        let now = RingInputs {
            together,
            ..RingInputs::default()
        };
        assert_eq!(
            line(&c, coupled, &now),
            format!("Coupled Phases phase ring. 4 runners{words}.")
        );
    }
    let euclid = add(&mut c, &gate::EUCLID, &[(param!(gate::EUCLID, "source"), 1.0)]);
    let step = RingInputs {
        step: Some(5.0),
        ..RingInputs::default()
    };
    assert_eq!(
        line(&c, euclid, &step),
        "Euclidean Rhythm phase ring, Clock source. 4 hits in 16 steps, step 5 of 16, a hit."
    );
    let rest = RingInputs {
        step: Some(6.0),
        ..RingInputs::default()
    };
    assert!(line(&c, euclid, &rest).ends_with("step 6 of 16, a rest."));
    // A phase cable drives it in Clock mode too (ADR-0066): the step
    // comes from the phase, not the count.
    let cabled = RingInputs {
        input: Some((0.6, false)),
        step: Some(5.0),
        cabled: true,
        ..RingInputs::default()
    };
    assert!(
        line(&c, euclid, &cabled).ends_with("step 10 of 16, a rest."),
        "{}",
        line(&c, euclid, &cabled)
    );
    c.set(euclid, param!(gate::EUCLID, "rotation"), 3.0).unwrap();
    assert!(
        line(&c, euclid, &rest).contains("Clock source. Rotation 3. 4 hits"),
        "{}",
        line(&c, euclid, &rest)
    );
    let from_clock = add(&mut c, &phase::FROM_CLOCK, &[]);
    let with = |running: bool| RingInputs {
        running: Some(running),
        ..out(0.37)
    };
    assert_eq!(
        line(&c, from_clock, &with(true)),
        "Clock to Phase phase ring. Cycle phase 0.37."
    );
    assert_eq!(
        line(&c, from_clock, &with(false)),
        "Clock to Phase phase ring. Stopped. Cycle phase 0.37."
    );
    let words = line(&c, clock, &out(0.5));
    assert!(!words.contains("own phase"), "{words}");
}

/// An unpatched phase input reads the bar phase from its probe, and the
/// line says "input: bar phase"; with a cable it reads the probe on the
/// output its cable comes from (module-faces.md, Which phase ring is which).
#[test]
fn an_unpatched_phase_input_shows_the_bar_phase() {
    let mut c = controller();
    let scale = add(&mut c, &phase::SCALE, &[]);
    let readings = crate::faces::FaceReadings {
        bar: Some(0.37),
        ..Default::default()
    };
    let now = inputs_now(&c, scale, 0, &form_of(&c, scale), &readings);
    assert_eq!(now.input, Some((0.37, true)));
    let clock = add(&mut c, &clock::CLOCK, &[]);
    c.connect_ports(
        clock,
        output!(clock::CLOCK, "phase"),
        scale,
        input!(phase::SCALE, "phase"),
    )
    .unwrap();
    let from = c.output(clock, output!(clock::CLOCK, "phase")).unwrap();
    let readings = crate::faces::FaceReadings {
        bar: Some(0.37),
        lasts: [(from, 0.5)].into_iter().collect(),
        ..Default::default()
    };
    let now = inputs_now(&c, scale, 0, &form_of(&c, scale), &readings);
    assert_eq!(now.input, Some((0.5, false)), "from Clock's phase");
}

/// Clock to Phase's ring reads its own phase and its `running` gate from the
/// probes on those outputs, so it says "Stopped." with no display value of its
/// own. No other ring says it.
#[test]
fn clock_to_phase_reads_whether_it_runs() {
    let mut c = controller();
    let id = add(&mut c, &phase::FROM_CLOCK, &[]);
    let phase = c.output(id, output!(phase::FROM_CLOCK, "phase")).unwrap();
    let running = c.output(id, output!(phase::FROM_CLOCK, "running")).unwrap();
    assert_eq!(crate::scene::line_outputs(&c, &[id.0]), [phase, running]);
    for (gate, expected) in [(0.0, false), (1.0, true)] {
        let readings = crate::faces::FaceReadings {
            lasts: [(phase, 0.25), (running, gate)].into_iter().collect(),
            ..Default::default()
        };
        let now = inputs_now(&c, id, 0, &form_of(&c, id), &readings);
        assert_eq!((now.output, now.running), (Some(0.25), Some(expected)));
    }
    for kind in [&phase::PHASE, &clock::CLOCK] {
        let other = add(&mut c, kind, &[]);
        let now = inputs_now(&c, other, 0, &form_of(&c, other), &Default::default());
        assert_eq!(now.running, None, "{kind}");
    }
    // A stop is said at once under reduced motion, while the hand waits.
    let mut rings = RingSteps::default();
    let at = |output: f32, running: bool| RingInputs {
        output: Some(output),
        running: Some(running),
        ..RingInputs::default()
    };
    let now = Instant::now();
    rings.step((1, 0), at(0.2, true), false, (false, false), true, now);
    let held = rings.step((1, 0), at(0.9, false), false, (false, false), false, now);
    assert_eq!((held.output, held.running), (Some(0.2), Some(false)));
}

/// A phase cable into Euclidean Rhythm in Clock mode makes its ring read
/// the cable (ADR-0066): the cable's output is among the outputs the faces
/// read, the ring's inputs say it is cabled, and a cable from Clock drives
/// it. With no cable, none of the three holds.
#[test]
fn a_cable_into_a_clock_mode_euclid_reaches_its_ring() {
    let mut c = controller();
    let euclid = add(&mut c, &gate::EUCLID, &[(param!(gate::EUCLID, "source"), 1.0)]);
    let clock = add(&mut c, &clock::CLOCK, &[]);
    let phase = c.output(clock, output!(clock::CLOCK, "phase")).unwrap();
    let form = form_of(&c, euclid);
    assert!(!crate::scene::line_outputs(&c, &[euclid.0]).contains(&phase));
    assert!(!inputs_now(&c, euclid, 0, &form, &Default::default()).cabled);
    assert!(!is_driven(&c, euclid, &form));
    c.connect_ports(
        clock,
        output!(clock::CLOCK, "phase"),
        euclid,
        input!(gate::EUCLID, "phase"),
    )
    .unwrap();
    let form = form_of(&c, euclid);
    assert!(crate::scene::line_outputs(&c, &[euclid.0]).contains(&phase));
    assert!(inputs_now(&c, euclid, 0, &form, &Default::default()).cabled);
    assert!(is_driven(&c, euclid, &form));
}

/// The transport drives Clock's ring, an unpatched phase
/// input, and one cabled from Clock or Transport, directly or through
/// Phase Generator, Phase Ratio, and Phase Shift, Phase Generator's own ring with such a cable
/// among them; not Phase Generator's own ring with none, a ring
/// after Phase Mirror or Phase Warp, a ring cabled from a trigger or another
/// output, nor
/// Euclidean Rhythm in Clock mode with no phase cable. A phase cable from
/// Clock drives a Clock mode Euclid's ring as it would in Phase mode
/// (ADR-0066; module-faces.md, Reduced motion).
#[test]
fn which_rings_the_transport_drives() {
    let mut c = controller();
    transport(&mut c);
    let clock = add(&mut c, &clock::CLOCK, &[]);
    let phase = add(&mut c, &phase::PHASE, &[]);
    let shift = add(&mut c, &phase::SHIFT, &[]);
    let scale = add(&mut c, &phase::SCALE, &[]);
    let on_lfo = add(&mut c, &phase::SHIFT, &[]);
    let after_free = add(&mut c, &phase::SHIFT, &[]);
    let follower = add(&mut c, &phase::PHASE, &[]);
    let after_follower = add(&mut c, &phase::SHIFT, &[]);
    let on_a_trigger = add(&mut c, &phase::SHIFT, &[]);
    let lfo = add(&mut c, &lfo::LFO, &[]);
    let euclid = add(&mut c, &gate::EUCLID, &[(param!(gate::EUCLID, "source"), 1.0)]);
    let cabled_euclid = add(&mut c, &gate::EUCLID, &[(param!(gate::EUCLID, "source"), 1.0)]);
    let unpatched = add(&mut c, &phase::SHIFT, &[]);
    c.connect_ports(
        clock,
        output!(clock::CLOCK, "phase"),
        cabled_euclid,
        input!(gate::EUCLID, "phase"),
    )
    .unwrap();
    c.connect_ports(
        clock,
        output!(clock::CLOCK, "phase"),
        shift,
        input!(phase::SHIFT, "phase"),
    )
    .unwrap();
    c.connect_ports(
        shift,
        output!(phase::SHIFT, "phase"),
        scale,
        input!(phase::SCALE, "phase"),
    )
    .unwrap();
    let warp = add(&mut c, &phase::WARP, &[]);
    let mirror = add(&mut c, &phase::MIRROR, &[]);
    let after_warp = add(&mut c, &phase::SHIFT, &[]);
    let after_mirror = add(&mut c, &phase::SHIFT, &[]);
    c.connect_ports(
        clock,
        output!(clock::CLOCK, "phase"),
        warp,
        input!(phase::WARP, "phase"),
    )
    .unwrap();
    c.connect_ports(
        warp,
        output!(phase::WARP, "phase"),
        after_warp,
        input!(phase::SHIFT, "phase"),
    )
    .unwrap();
    c.connect_ports(
        clock,
        output!(clock::CLOCK, "phase"),
        mirror,
        input!(phase::MIRROR, "phase"),
    )
    .unwrap();
    c.connect_ports(
        mirror,
        output!(phase::MIRROR, "phase"),
        after_mirror,
        input!(phase::SHIFT, "phase"),
    )
    .unwrap();
    let to_shift = input!(phase::SHIFT, "phase");
    c.connect_ports(lfo, output!(lfo::LFO, "out"), on_lfo, to_shift)
        .unwrap();
    c.connect_ports(phase, output!(phase::PHASE, "phase"), after_free, to_shift)
        .unwrap();
    c.connect_ports(
        clock,
        output!(clock::CLOCK, "phase"),
        follower,
        input!(phase::PHASE, "phase"),
    )
    .unwrap();
    c.connect_ports(follower, output!(phase::PHASE, "phase"), after_follower, to_shift)
        .unwrap();
    c.connect_ports(shift, output!(phase::SHIFT, "trigger"), on_a_trigger, to_shift)
        .unwrap();
    let driven = |c: &Controller, id| is_driven(c, id, &form_of(c, id));
    assert!(driven(&c, clock), "Clock");
    assert!(driven(&c, unpatched), "an unpatched input reads the bar phase");
    assert!(driven(&c, shift) && driven(&c, scale), "Clock, through Shift");
    assert!(!driven(&c, after_warp), "a ring after Phase Warp");
    assert!(!driven(&c, after_mirror), "a ring after Phase Mirror");
    assert!(!driven(&c, phase), "Phase Generator's own ring");
    assert!(driven(&c, follower), "a Phase Generator that follows Clock");
    assert!(!driven(&c, on_lfo), "a ring cabled from an LFO");
    assert!(
        !driven(&c, after_free),
        "a ring after a Phase Generator that runs by itself"
    );
    assert!(
        driven(&c, after_follower),
        "a ring after a Phase Generator that follows Clock"
    );
    assert!(!driven(&c, on_a_trigger), "a trigger is not a phase");
    assert!(!driven(&c, euclid), "Euclidean Rhythm in Clock mode");
    assert!(driven(&c, cabled_euclid), "Clock mode, with a cable from Clock");
}

/// What a ring shows at each reading of a run with motion reduced: a beat
/// phase and the ring's own phase, read every 33 ms, the ring's cycle
/// `cycle` beats long, at `bpm` in `signature`; the transport stopped when
/// `running` is false. The beat's length reaches the steps as the app
/// gives it, from [`beat_duration`], while the readings' own beat comes
/// from the tempo and the bottom number here, so a wrong length in the app
/// shows. Between readings come refreshes with no new reading, as lights
/// and meters cause, one at each 250 ms boundary. Gives the times, in ms,
/// at which the shown phase changed.
fn steps(bpm: f32, signature: (u32, u32), cycle: f32, driven: bool, running: bool) -> Vec<u64> {
    let mut rings = RingSteps::default();
    // A quarter note lasts 60 000 / bpm ms; the beat is 4 / bottom of it.
    let beat_ms = 60_000.0 / bpm * 4.0 / signature.1 as f32;
    let signature = kudelma_core::TimeSignature::new(signature.0, signature.1);
    rings.set_beat_length(beat_duration(f64::from(bpm), signature));
    let mut gate = crate::motion::Gate::default();
    let start = Instant::now();
    let mut shown = None;
    let mut changes = Vec::new();
    for n in 0..(4_000 / 33) {
        let ms = n as f32 * 33.0;
        let now = start + Duration::from_millis(ms as u64);
        let beats = if running { ms / beat_ms } else { 0.25 };
        let beat = beats.fract();
        let ring = (beats / cycle).fract();
        let inputs = RingInputs {
            input: Some((ring, true)),
            output: Some(ring),
            ..RingInputs::default()
        };
        let boundary = gate.open(now, crate::motion::STEP);
        let beat_now = rings.beat(Some(beat), now);
        let held = rings.step((1, 0), inputs.clone(), driven, beat_now, boundary, now);
        if shown != held.input {
            shown = held.input;
            changes.push(ms as u64);
        }
        // A refresh with the same readings, for a light, 16 ms later: at a
        // 250 ms boundary when one falls there.
        let later = now + Duration::from_millis(16);
        let boundary = gate.open(later, crate::motion::STEP);
        let beat_now = rings.beat(Some(beat), later);
        let held = rings.step((1, 0), inputs, driven, beat_now, boundary, later);
        if shown != held.input {
            shown = held.input;
            changes.push(ms as u64 + 16);
        }
    }
    changes
}

/// A beat lasts a quarter note times 4 over the bottom number: an eighth
/// in 6/8, a sixteenth in 4/16.
#[test]
fn a_beat_follows_the_bottom_number() {
    let at = |bpm: f64, top: u32, bottom: u32| {
        beat_duration(bpm, kudelma_core::TimeSignature::new(top, bottom)).map(|beat| beat.as_millis())
    };
    assert_eq!(at(120.0, 4, 4), Some(500));
    assert_eq!(at(120.0, 6, 8), Some(250));
    assert_eq!(at(300.0, 4, 16), Some(50));
    assert_eq!(at(0.0, 4, 4), None, "a tempo of 0 gives no length");
}

/// With reduced motion, a ring the transport drives moves only on the
/// first reading after each beat starts, while the transport runs and a
/// beat lasts at least the 250 ms step (60 BPM in 4/4, or in 6/8, where a
/// beat is an eighth note); with faster beats
/// (300 BPM in 4/4, a beat each 200 ms, or in 4/16, each 50 ms) it steps
/// every 250 ms and never freezes. A ring whose cycle is one beat or
/// shorter, a ring the transport does not drive, and every ring while the
/// transport is stopped step every 250 ms; a two-ring face steps both
/// rings together (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_a_driven_ring_steps_once_per_beat() {
    // 60 BPM: a beat each second; a bar-long cycle steps once a beat.
    let beats = steps(60.0, (4, 4), 4.0, true, true);
    assert!(beats.len() >= 3 && beats.len() <= 5, "{beats:?}");
    for pair in beats.windows(2).skip(1) {
        let gap = pair[1] - pair[0];
        assert!((960..=1_040).contains(&gap), "a beat apart: {beats:?}");
    }
    // 300 BPM: a beat each 200 ms, faster than the step: every 250 ms.
    let fast = steps(300.0, (4, 4), 4.0, true, true);
    assert!(fast.len() >= 14, "it keeps stepping: {fast:?}");
    for pair in fast.windows(2).skip(1) {
        assert!((231..=264).contains(&(pair[1] - pair[0])), "{fast:?}");
    }
    // 300 BPM in 4/16: a beat each 50 ms, shorter than a reading, so no
    // wrap of the beat phase is ever seen. It still steps every 250 ms.
    let faster = steps(300.0, (4, 16), 4.0, true, true);
    assert!(faster.len() >= 14, "it never freezes: {faster:?}");
    for pair in faster.windows(2).skip(1) {
        assert!((231..=264).contains(&(pair[1] - pair[0])), "{faster:?}");
    }
    // 60 BPM in 6/8: the beat is an eighth note, 500 ms. A cycle of two
    // beats steps once a beat, 500 ms apart.
    let eighths = steps(60.0, (6, 8), 2.0, true, true);
    assert!(eighths.len() >= 6, "{eighths:?}");
    for pair in eighths.windows(2).skip(1) {
        assert!(
            (462..=538).contains(&(pair[1] - pair[0])),
            "an eighth apart: {eighths:?}"
        );
    }
    // A cycle of one beat steps every 250 ms instead.
    let short = steps(60.0, (4, 4), 1.0, true, true);
    for pair in short.windows(2).skip(3) {
        assert!((231..=264).contains(&(pair[1] - pair[0])), "{short:?}");
    }
    // A ring the transport does not drive steps every 250 ms.
    let free = steps(60.0, (4, 4), 4.0, false, true);
    for pair in free.windows(2).skip(1) {
        assert!((231..=264).contains(&(pair[1] - pair[0])), "{free:?}");
    }
    // The transport stopped: its phase holds still, so nothing moves after
    // the first reading.
    assert_eq!(steps(60.0, (4, 4), 4.0, true, false).len(), 1);
    // A two-ring face's input and output step together: the held inputs
    // are one value, both rings.
    let mut rings = RingSteps::default();
    let now = Instant::now();
    let held = rings.step(
        (1, 0),
        RingInputs {
            input: Some((0.2, true)),
            output: Some(0.7),
            ..RingInputs::default()
        },
        true,
        (false, true),
        false,
        now,
    );
    assert_eq!((held.input, held.output), (Some((0.2, true)), Some(0.7)));
}

/// A step past a smaller Steps setting is not shown, and the hand stays on
/// the ring (#947 Checkpoint B review, item 12).
#[test]
fn a_step_past_the_count_is_not_shown() {
    let mut c = controller();
    let euclid = add(
        &mut c,
        &gate::EUCLID,
        &[
            (param!(gate::EUCLID, "source"), 1.0),
            (param!(gate::EUCLID, "steps"), 8.0),
        ],
    );
    let node = c.graph().node(euclid).unwrap();
    let now = RingInputs {
        step: Some(12.0),
        ..RingInputs::default()
    };
    let (shown, _) = live(&form_of(&c, euclid), node, &now);
    assert_eq!(shown.step, None);
    assert_eq!(shown.outer, Some(7.0 / 8.0), "the hand on the last step");
}

/// Phase Shift's handle sits at the far end of its arc, the input's phase
/// turned by the Offset knob, between the two rings; Euclidean Rhythm's
/// hand in Clock mode is at its step's place (module-faces.md, Handles on
/// the number line and the phase ring; Which phase ring is which).
#[test]
fn a_rings_live_places_follow_its_phases() {
    let mut c = controller();
    let shift = add(&mut c, &phase::SHIFT, &[(param!(phase::SHIFT, "offset"), 0.25)]);
    let node = c.graph().node(shift).unwrap();
    let now = RingInputs {
        input: Some((0.5, true)),
        output: Some(0.75),
        ..RingInputs::default()
    };
    let (shown, handles) = live(&form_of(&c, shift), node, &now);
    assert_eq!(shown.shift, Some([0.5, 0.75]));
    assert_eq!(handles[0].x, 0.75);
    let euclid = add(
        &mut c,
        &gate::EUCLID,
        &[
            (param!(gate::EUCLID, "source"), 1.0),
            (param!(gate::EUCLID, "steps"), 8.0),
        ],
    );
    let node = c.graph().node(euclid).unwrap();
    let now = RingInputs {
        step: Some(3.0),
        ..RingInputs::default()
    };
    let (shown, _) = live(&form_of(&c, euclid), node, &now);
    assert_eq!((shown.step, shown.outer), (Some(2), Some(0.25)));
}

/// Phase Shift's handle moves with every arrow as an arrow on its Offset
/// knob does, Shift finer (module-faces.md, Handles on the number line and
/// the phase ring; ADR-0055).
#[test]
fn phase_shifts_handle_moves_as_its_twins_arrows() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("../../examples/dev/phase-rings.ron");
    let shift = 5;
    let offset = |ui: &crate::ui_test::Ui| {
        let node = ui.app().session.controller.graph().node(ModuleId(shift)).unwrap();
        node.params[param!(phase::SHIFT, "offset").index()]
    };
    ui.app_mut().session.selection = [shift].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((shift, 0)));
    let _ = ui.redraw();
    let before = offset(&ui);
    // One step of the Offset knob: 1% of its range, -1 to 1.
    ui.tap(Key::Right, Modifiers::NONE);
    assert!((offset(&ui) - (before + 0.02)).abs() < 1e-5);
    ui.tap(Key::Down, Modifiers::SHIFT);
    assert!(
        (offset(&ui) - (before + 0.02 - 0.002)).abs() < 1e-5,
        "Shift is finer; Down moves along"
    );
}

/// With more than one voice reaching it, a ring's description says
/// "Voice 1." after its live words, and with one voice it does not
/// (module-faces.md, One voice; #947 Checkpoint B review, item 7).
#[test]
fn a_polyphonic_ring_says_voice_1() {
    let mut ui = crate::ui_test::Ui::open("../../examples/dev/phase-rings.ron");
    let shift = ModuleId(6);
    let words = |ui: &crate::ui_test::Ui| {
        ui.app()
            .session
            .values
            .face_text(shift.0, 0)
            .unwrap_or_default()
            .to_string()
    };
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
            vec![shift.0],
        )));
    ui.app_mut().refresh_values();
    assert!(
        !words(&ui).contains(crate::faces::VOICE_ONE),
        "one voice: {}",
        words(&ui)
    );
    let app = ui.app_mut();
    let note = app.session.controller.add_module(&midi::NOTE_IN).unwrap();
    app.session
        .controller
        .set(note, param!(midi::NOTE_IN, "voices"), 3.0)
        .unwrap();
    app.session
        .controller
        .connect_named(note, "pitch", shift, "phase")
        .unwrap();
    app.commit();
    app.refresh_values();
    assert!(words(&ui).contains(crate::faces::VOICE_ONE), "{}", words(&ui));
}

/// Phase Ratio says where its two rings meet at 0, always, from the
/// divisor over the greatest common divisor: in bars when its input is the
/// bar phase, in input cycles when a cable brings another phase, and with
/// no reading yet (module-faces.md, the phase ring's row; #947 Checkpoint B
/// review, item 8).
#[test]
fn phase_scale_says_where_its_rings_meet() {
    let mut c = controller();
    let says = |c: &Controller, id: ModuleId| {
        let readings = crate::faces::FaceReadings::default();
        let form = form_of(c, id);
        let now = inputs_now(c, id, 0, &form, &readings);
        live_words(&form, c.graph().node(id).unwrap(), &now).join(" ")
    };
    let scale = add(
        &mut c,
        &phase::SCALE,
        &[
            (param!(phase::SCALE, "multiply"), 3.0),
            (param!(phase::SCALE, "divide"), 2.0),
        ],
    );
    assert_eq!(says(&c, scale), "Both meet at 0 every 2 bars.", "with no reading yet");
    c.set(scale, param!(phase::SCALE, "divide"), 4.0).unwrap();
    c.set(scale, param!(phase::SCALE, "multiply"), 6.0).unwrap();
    assert_eq!(says(&c, scale), "Both meet at 0 every 2 bars.", "6 over 4 is 3 over 2");
    c.set(scale, param!(phase::SCALE, "divide"), 3.0).unwrap();
    assert_eq!(says(&c, scale), "Both meet at 0 every bar.", "6 over 3 meets each bar");
    let lfo = add(&mut c, &lfo::LFO, &[]);
    c.set(scale, param!(phase::SCALE, "divide"), 5.0).unwrap();
    c.connect_ports(lfo, output!(lfo::LFO, "phase"), scale, input!(phase::SCALE, "phase"))
        .unwrap();
    assert_eq!(says(&c, scale), "Both meet at 0 every 5 input cycles.");
}

/// Euclidean Rhythm in Clock mode counts a clock and reads no phase, so it
/// asks for no bar phase probe; in Phase mode its unpatched input does
/// (#947 Checkpoint B review, item 13).
#[test]
fn a_clocked_euclid_asks_for_no_bar_probe() {
    let mut c = controller();
    let euclid = add(&mut c, &gate::EUCLID, &[(param!(gate::EUCLID, "source"), 1.0)]);
    assert!(!crate::scene::rings_read_the_bar(&c, &[euclid.0]), "Clock mode");
    c.set(euclid, param!(gate::EUCLID, "source"), 0.0).unwrap();
    assert!(crate::scene::rings_read_the_bar(&c, &[euclid.0]), "Phase mode");
}

/// Runs the engine for `seconds` of audio and hands the app the meter
/// readings it made, as the telemetry thread would, without a refresh.
fn run_and_read(ui: &mut crate::ui_test::Ui, seconds: f32) {
    let rate = ui.app().session.engine.stream.sample_rate();
    ui.app_mut().process((seconds * rate).round() as usize);
    let levels = ui.app().session.engine.monitor.read();
    ui.app_mut().session.meter_levels.extend(levels);
}

/// The transport's probe on `target`, if the app has one now.
fn transport_probe(ui: &crate::ui_test::Ui, target: kudelma_core::ProbeTarget) -> Option<kudelma_core::ProbeId> {
    ui.app().session.engine.live.transport_probe(target)
}

/// On the ring patch with the engine running: an unpatched ring says
/// "Input: bar phase" from a real probe, and the bar phase's probe exists
/// only while a ring that reads it is on screen (module-faces.md, Only
/// while drawn; #947 Checkpoint B review, item 10).
#[test]
fn an_unpatched_ring_reads_the_bar_from_a_real_probe() {
    use kudelma_core::ProbeTarget;
    let mut ui = crate::ui_test::Ui::open("../../examples/dev/phase-rings.ron");
    let shift = ModuleId(6);
    let show = |ui: &mut crate::ui_test::Ui, ids: Vec<u32>| {
        let _ = ui
            .app_mut()
            .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
                ids,
            )));
    };
    show(&mut ui, vec![shift.0]);
    assert!(
        transport_probe(&ui, ProbeTarget::BarPhase).is_some(),
        "a bar probe while it shows"
    );
    run_and_read(&mut ui, 0.3);
    ui.app_mut().refresh_values();
    let words = ui
        .app()
        .session
        .values
        .face_text(shift.0, 0)
        .unwrap_or_default()
        .to_string();
    assert!(words.contains("Input: bar phase 0."), "{words}");
    // Clock alone reads no bar phase: the probe goes.
    show(&mut ui, vec![3]);
    assert!(
        transport_probe(&ui, ProbeTarget::BarPhase).is_none(),
        "no ring reads it"
    );
}

/// The beat phase's probe exists only while motion is reduced and a ring
/// the transport drives is on screen; and with motion reduced, an unpatched
/// Phase Shift's ring, driven by the running engine through the bar phase,
/// shows a new phase once per beat
/// (module-faces.md, Reduced motion; #947 Checkpoint B review, item 10).
#[test]
fn with_reduced_motion_a_driven_ring_steps_per_beat_from_the_engine() {
    use kudelma_core::ProbeTarget;
    let mut ui = crate::ui_test::Ui::open("../../examples/dev/phase-rings.ron");
    let show = |ui: &mut crate::ui_test::Ui, ids: Vec<u32>| {
        let _ = ui
            .app_mut()
            .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
                ids,
            )));
    };
    // An unpatched Phase Shift reads the bar phase: driven.
    show(&mut ui, vec![6]);
    assert!(
        transport_probe(&ui, ProbeTarget::BeatPhase).is_none(),
        "full motion: no beat probe"
    );
    ui.app_mut().preferences(crate::settings::Message::ReducedMotion(
        crate::preferences::ReducedMotion::On,
    ));
    assert!(
        transport_probe(&ui, ProbeTarget::BeatPhase).is_some(),
        "reduced, driven ring shown"
    );
    // Phase Generator's own ring is not driven.
    show(&mut ui, vec![2]);
    assert!(
        transport_probe(&ui, ProbeTarget::BeatPhase).is_none(),
        "no driven ring shown"
    );
    show(&mut ui, vec![6]);
    assert!(transport_probe(&ui, ProbeTarget::BeatPhase).is_some());

    assert_a_step_per_beat(&mut ui, 6);
}

/// With motion reduced in 6/8, the app's beat is an eighth note: at 60 BPM
/// a Clock at 1/4, one quarter note long, is two beats, so its ring steps
/// once a beat, 500 ms apart. A beat taken as a quarter note would call
/// that ring one beat long and step it every 250 ms (module-faces.md,
/// Reduced motion; module audit A-09).
#[test]
fn with_reduced_motion_the_apps_beat_follows_the_bottom_number() {
    let mut ui = reduced_rings(vec![3]);
    // Set on the Transport's tile, as a player does. The `beat_unit`'s
    // choices are 1, 2, 4, 8, and 16.
    let c = &mut ui.app_mut().session.controller;
    let transport = c.transport_module().unwrap();
    c.set(transport, param!(transport::TRANSPORT, "tempo"), 60.0).unwrap();
    c.set(transport, param!(transport::TRANSPORT, "beats"), 6.0).unwrap();
    c.set(transport, param!(transport::TRANSPORT, "beat_unit"), 3.0)
        .unwrap();
    assert_steps_apart(&mut ui, 3, 0, 460..=540);
}

/// Opens the ring patch with motion reduced and only `rings` on screen.
fn reduced_rings(rings: Vec<u32>) -> crate::ui_test::Ui {
    let mut ui = crate::ui_test::Ui::open("../../examples/dev/phase-rings.ron");
    ui.app_mut().preferences(crate::settings::Message::ReducedMotion(
        crate::preferences::ReducedMotion::On,
    ));
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
            rings,
        )));
    ui
}

/// With motion reduced, a ring after Phase Mirror steps every 250 ms. Clock
/// at 1/4 has a cycle of one beat, so one step per beat would show the ring
/// standing still, and the mirrored phase has no wrap that would tell the
/// ring how short its cycle is (module-faces.md, Reduced motion; #576).
#[test]
fn with_reduced_motion_a_ring_after_phase_mirror_steps_every_250_ms() {
    let mut ui = reduced_rings(vec![14]);
    assert_steps_apart(&mut ui, 14, 0, 220..=280);
}

/// Plays and checks that the hand of module `ring` moves once per beat.
fn assert_a_step_per_beat(ui: &mut crate::ui_test::Ui, ring: u32) {
    assert_steps_apart(ui, ring, 0, 460..=540);
}

/// Plays the patch (at 120 BPM in 4/4 unless a test changes it, where a
/// beat takes 500 ms), and checks that the hand of module `ring` moves each
/// time `gap` ms after it last moved, once `from` ms
/// have passed. It reads every 33 ms of audio for 3 s, each with a second
/// refresh 16 ms later that brings no reading.
fn assert_steps_apart(ui: &mut crate::ui_test::Ui, ring: u32, from: u64, gap: std::ops::RangeInclusive<u64>) {
    let start = std::time::Instant::now();
    let mut gate = crate::motion::Gate::default();
    let mut shown = None;
    let mut changes = Vec::new();
    for n in 0..90_u64 {
        run_and_read(ui, 0.033);
        for offset in [0, 16] {
            let ms = n * 33 + offset;
            let now = start + Duration::from_millis(ms);
            let boundary = gate.open(now, crate::motion::STEP);
            let readings = ui.app().face_readings();
            let held = ui.app_mut().step_rings(&readings, boundary, now);
            let output = held.get(&(ring, 0)).and_then(|inputs| inputs.output);
            if output != shown {
                shown = output;
                changes.push(ms);
            }
        }
    }
    changes.retain(|&ms| ms >= from);
    let gaps: Vec<u64> = changes.windows(2).skip(1).map(|pair| pair[1] - pair[0]).collect();
    assert!(gaps.len() >= 3, "{changes:?}");
    for step in gaps {
        assert!(gap.contains(&step), "{gap:?} ms apart: {changes:?}");
    }
}

/// Euclidean Rhythm's handle stands at the step its pattern starts on, a
/// hit, with a stop for each step at Rotation's position there; a Rotation
/// past the last step goes round.
#[test]
fn euclidean_rhythms_handle_is_its_rotation() {
    let mut c = controller();
    let set = [
        (param!(gate::EUCLID, "steps"), 8.0),
        (param!(gate::EUCLID, "hits"), 3.0),
        (param!(gate::EUCLID, "rotation"), 2.0),
    ];
    let euclid = add(&mut c, &gate::EUCLID, &set);
    let rotation = param!(gate::EUCLID, "rotation");
    let of = |c: &Controller| {
        let node = c.graph().node(euclid).unwrap();
        let d = node.descriptor;
        let face = d.face().unwrap().1;
        let kudelma_core::FaceDraw::PhaseRing { form } = face.draws else {
            panic!("a ring");
        };
        value(d, face, &form, node, 0, false)
    };
    let shown = of(&c);
    assert_eq!(shown.handles, [phase_ring::step_place(2, 8)]);
    let kudelma_canvas::FacePicture::PhaseRing(ring) = &shown.picture else {
        panic!("a ring picture");
    };
    assert!(ring.steps[2], "the pattern starts on a hit");
    let spec = c.graph().node(euclid).unwrap().control_spec(rotation.index()).unwrap();
    let values: Vec<f32> = shown.stops[0]
        .iter()
        .map(|stop| spec.denormalize(stop.position).round())
        .collect();
    assert_eq!(values, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
    c.set(euclid, rotation, 11.0).unwrap();
    assert_eq!(of(&c).handles, [phase_ring::step_place(3, 8)]);
}

/// A drag on Euclidean Rhythm's handle to the far side of the ring stops at
/// the step there, and the tile stays (module-faces.md, A whole number's
/// handle; headless `Ui` test).
#[test]
fn a_drag_round_the_ring_stops_at_the_step_under_the_pointer() {
    use kudelma_ui_core::{Key, Modifiers, Point};
    /// The Euclidean Rhythm with 8 steps in the example.
    const TILE: u32 = 10;
    let mut ui = crate::ui_test::Ui::open("../../examples/dev/phase-rings.ron");
    let face = |ui: &crate::ui_test::Ui| {
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == TILE).expect("the tile");
        tile.widgets
            .iter()
            .find(|w| !w.handles.is_empty())
            .expect("the face")
            .clone()
    };
    let bounds = face(&ui).bounds.expect("the face's bounds");
    let middle = Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    let over = crate::faces::tests::on_screen(&mut ui, middle);
    ui.move_to(over);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    ui.hold(Modifiers::NONE);
    let rotation = |ui: &crate::ui_test::Ui| {
        let node = ui.app().session.controller.graph().node(ModuleId(TILE)).unwrap();
        node.params[param!(gate::EUCLID, "rotation").index()]
    };
    assert_eq!(rotation(&ui), 1.0);
    let place = ui.app().session.positions[&TILE];
    let target = face(&ui).handles[0];
    let from = Point::new(target.x + target.width / 2.0, target.y + target.height / 2.0);
    // Straight across the ring's centre from step 1 of 8 is step 5.
    let plot_centre = crate::faces::own_layout(&gate::EUCLID, gate::EUCLID.face().unwrap().1, &[])
        .map(|layout| layout.plot.center())
        .expect("the face's layout");
    let centre = Point::new(bounds.x + plot_centre.x, bounds.y + plot_centre.y);
    let to = Point::new(2.0 * centre.x - from.x, 2.0 * centre.y - from.y);
    let (from, to) = (
        crate::faces::tests::on_screen(&mut ui, from),
        crate::faces::tests::on_screen(&mut ui, to),
    );
    ui.drag(from, to, 8);
    assert_eq!(rotation(&ui), 5.0);
    assert_eq!(ui.app().session.positions[&TILE], place, "the tile stays");
}

/// The hand and the marked step of Euclidean Rhythm come from one reading,
/// so the hand always stands inside the marked step: from its place up to
/// the next one's.
#[test]
fn the_hand_stands_in_the_marked_step() {
    let mut c = controller();
    let id = add(&mut c, &gate::EUCLID, &[]);
    let node = c.graph().node(id).expect("the module");
    let form = form_of(&c, id);
    for n in 0..4_000 {
        let phase = n as f32 / 4_000.0;
        let now = RingInputs {
            input: Some((phase, true)),
            ..RingInputs::default()
        };
        let (shown, _) = live(&form, node, &now);
        let (hand, step) = (shown.outer.expect("a hand"), shown.step.expect("a step"));
        assert_eq!(hand, phase);
        assert_eq!(step, (hand * 16.0) as usize, "phase {phase}");
    }
}

/// Phase Ratio's handle stands where the output first starts again after the
/// top, and at the top for a Multiply of 1; each value of Multiply has its
/// stop. Phase Split's stands at the end of its first part.
#[test]
fn a_whole_number_handle_stands_at_its_first_part() {
    let mut c = controller();
    let shown = |c: &Controller, id: ModuleId| {
        let node = c.graph().node(id).unwrap();
        let d = node.descriptor;
        value(d, d.face().unwrap().1, &form_of(c, id), node, 0, false)
    };
    let values = |c: &Controller, id: ModuleId, key: kudelma_core::ParamKey| {
        let spec = c.graph().node(id).unwrap().control_spec(key.index()).unwrap();
        let stops = &shown(c, id).stops[0];
        stops
            .iter()
            .map(|stop| (spec.denormalize(stop.position).round(), stop.place.x))
            .collect::<Vec<_>>()
    };
    let multiply = param!(phase::SCALE, "multiply");
    let scale = add(
        &mut c,
        &phase::SCALE,
        &[(multiply, 3.0), (param!(phase::SCALE, "divide"), 2.0)],
    );
    assert_eq!(shown(&c, scale).handles, [phase_ring::ring_place(1.0 / 3.0)]);
    let stops: Vec<_> = (1..=16_u8).map(|n| (f32::from(n), 1.0 / f32::from(n))).collect();
    assert_eq!(values(&c, scale, multiply), stops);
    let parts = param!(phase::SPLIT, "parts");
    let split = add(&mut c, &phase::SPLIT, &[(parts, 8.0)]);
    assert_eq!(shown(&c, split).handles, [phase_ring::ring_place(1.0 / 8.0)]);
    let stops: Vec<_> = (2..=8_u8).map(|n| (f32::from(n), 1.0 / f32::from(n))).collect();
    assert_eq!(values(&c, split, parts), stops);
}

/// The input phases at which Phase Ratio fires over one whole meeting of
/// both phases, and the turns it says it is in, from the module itself.
fn starts_of(multiply: f32, divide: f32) -> (Vec<f32>, Vec<f32>) {
    // A cycle of the input that every Multiply here divides evenly.
    const CYCLE: usize = 720;
    let kudelma_core::ModuleRole::Dsp(create) = phase::SCALE.role else {
        unreachable!()
    };
    let mut m = create(&kudelma_core::ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 1,
    });
    m.set_param(param!(phase::SCALE, "multiply").index(), multiply);
    m.set_param(param!(phase::SCALE, "divide").index(), divide);
    m.reset();
    let (mut starts, mut turns) = (Vec::new(), Vec::new());
    // The middle of each step, so no rounding moves a start to the next, and
    // one cycle more, since nothing starts on the first frame.
    for frame in 0..CYCLE * (divide as usize + 1) {
        let phase = ((frame % CYCLE) as f32 + 0.5) / CYCLE as f32;
        let (mut out, mut fired) = ([0.0], [0.0]);
        kudelma_core::testing::run(
            m.as_mut(),
            48_000.0,
            &[&[phase], &[0.0]],
            &[true, false],
            &mut [&mut out[..], &mut fired[..]],
            &[],
        );
        if kudelma_core::testing::output_high(fired[0]) {
            starts.push(phase);
        }
        let mut shown = [0.0; 2];
        m.displays(&mut shown);
        turns.push(shown[0]);
    }
    turns.dedup();
    (starts, turns)
}

/// The dots stand where the module really starts its output again: over all
/// the turns to the next meeting, each start is at a dot and each dot has a
/// start, at ratios with and without a shared factor. The module counts as
/// many turns as the caption says.
#[test]
fn phase_scales_dots_are_where_its_output_starts() {
    for (multiply, divide, dots, turns) in [
        (3.0, 1.0, 3, 1),
        (3.0, 2.0, 3, 2),
        (4.0, 2.0, 2, 1),
        (6.0, 4.0, 3, 2),
        (1.0, 2.0, 1, 2),
        (5.0, 3.0, 5, 3),
    ] {
        let mut c = controller();
        let set = [
            (param!(phase::SCALE, "multiply"), multiply),
            (param!(phase::SCALE, "divide"), divide),
        ];
        let scale = add(&mut c, &phase::SCALE, &set);
        let node = c.graph().node(scale).unwrap();
        let (ring, _) = picture(&form_of(&c, scale), node, false);
        assert_eq!(ring.starts, dots, "{multiply} over {divide}");
        let (starts, counted) = starts_of(multiply, divide);
        let near = |phase: f32, n: usize| {
            let apart = (phase - n as f32 / dots as f32).rem_euclid(1.0);
            apart.min(1.0 - apart) < 0.004
        };
        assert!(
            starts.iter().all(|&at| (0..dots).any(|n| near(at, n))),
            "{multiply} over {divide}: a start with no dot: {starts:?}"
        );
        assert!(
            (0..dots).all(|n| starts.iter().any(|&at| near(at, n))),
            "{multiply} over {divide}: a dot with no start: {starts:?}"
        );
        let highest = counted.iter().copied().fold(0.0, f32::max);
        assert_eq!(highest, turns as f32, "{multiply} over {divide}: {counted:?}");
        let now = RingInputs {
            turn: Some(1.0),
            ..RingInputs::default()
        };
        let caption = live(&form_of(&c, scale), node, &now).0.caption;
        let expected = if turns > 1 {
            format!("1 of {turns}")
        } else {
            String::new()
        };
        assert_eq!(caption, expected, "{multiply} over {divide}");
    }
}

/// The ratio stands in the middle as it is set, "3/2" or "×3"; a turn past
/// those its settings give is said alone.
#[test]
fn phase_scale_writes_its_ratio() {
    let mut c = controller();
    let (multiply, divide) = (param!(phase::SCALE, "multiply"), param!(phase::SCALE, "divide"));
    let scale = add(&mut c, &phase::SCALE, &[(multiply, 3.0), (divide, 2.0)]);
    let centre = |c: &Controller| {
        let node = c.graph().node(scale).unwrap();
        picture(&form_of(c, scale), node, false).0.centre
    };
    assert_eq!(centre(&c), "3/2");
    let node = c.graph().node(scale).unwrap();
    let past = RingInputs {
        turn: Some(5.0),
        ..RingInputs::default()
    };
    assert_eq!(live(&form_of(&c, scale), node, &past).0.caption, "turn 5");
    c.set(scale, divide, 1.0).unwrap();
    assert_eq!(centre(&c), "\u{d7}3");
}

/// Phase draws its own ring alone, and with a cable the phase it follows
/// outside it; its key tells the two apart, so the picture is built again.
#[test]
fn phase_shows_the_phase_it_follows() {
    let mut c = controller();
    let id = add(&mut c, &phase::PHASE, &[]);
    let node = c.graph().node(id).unwrap();
    let form = form_of(&c, id);
    let (alone, _) = picture(&form, node, false);
    let (cabled, _) = picture(&form, node, true);
    assert!(alone.follows && !alone.two && cabled.follows && cabled.two);
    assert_ne!(key(7, false), key(7, true));
    let now = |cabled: bool| RingInputs {
        input: cabled.then_some((0.25, false)),
        output: Some(0.75),
        cabled,
        ..RingInputs::default()
    };
    let (shown, _) = live(&form, node, &now(false));
    assert_eq!((shown.outer, shown.inner), (Some(0.75), None));
    let (shown, _) = live(&form, node, &now(true));
    assert_eq!((shown.outer, shown.inner), (Some(0.25), Some(0.75)));
}

/// Phase Split lights the part its hand is in, from one reading, at each
/// number of parts.
#[test]
fn phase_split_lights_the_part_under_its_hand() {
    let mut c = controller();
    let id = add(&mut c, &phase::SPLIT, &[]);
    for parts in 2..=8_usize {
        c.set(id, param!(phase::SPLIT, "parts"), parts as f32).unwrap();
        let node = c.graph().node(id).unwrap();
        let form = form_of(&c, id);
        assert_eq!(picture(&form, node, false).0.parts, parts);
        for n in 0..1_000 {
            let phase = n as f32 / 1_000.0;
            let now = RingInputs {
                input: Some((phase, true)),
                ..RingInputs::default()
            };
            let (shown, _) = live(&form, node, &now);
            let (part, of) = shown.part.expect("a part");
            assert_eq!(of, parts);
            let ends = [part, part + 1].map(|end| end as f32 / parts as f32);
            assert!(phase >= ends[0] - 1e-6 && phase < ends[1] + 1e-6, "{phase} in {ends:?}");
        }
    }
}

/// Coupled Phases reads each of its phases from its own output, and how many
/// fire together from its display value.
#[test]
fn coupled_phases_reads_its_four_phases() {
    let mut c = controller();
    let id = add(&mut c, &phase::COUPLED, &[]);
    let outputs = [
        output!(phase::COUPLED, "phase1"),
        output!(phase::COUPLED, "phase2"),
        output!(phase::COUPLED, "phase3"),
        output!(phase::COUPLED, "phase4"),
    ]
    .map(|key| c.output(id, key).unwrap());
    assert_eq!(crate::scene::line_outputs(&c, &[id.0]), outputs);
    let places = [0.1, 0.35, 0.6, 0.85];
    let readings = crate::faces::FaceReadings {
        lasts: outputs.into_iter().zip(places).collect(),
        reads: [((id.0, 0, 4), 4.0)].into_iter().collect(),
        ..Default::default()
    };
    let form = form_of(&c, id);
    let now = inputs_now(&c, id, 0, &form, &readings);
    let (shown, handles) = live(&form, c.graph().node(id).unwrap(), &now);
    assert_eq!(shown.runners, places.map(Some));
    assert_eq!((shown.caption.as_str(), handles.len()), ("Fire together", 0));
    assert!(!is_driven(&c, id, &form), "they run by themselves");
}

/// The white ring round a phase that starts a cycle stays 250 ms from the
/// start, longer than its lamp takes to fade, and a lamp that stays full
/// keeps it on.
#[test]
fn a_start_shows_for_250_ms() {
    let mut fires = RunnerFires::default();
    let start = Instant::now();
    let mut at = |ms: u64, lamp: f32| {
        let now = start + Duration::from_millis(ms);
        fires.note((1, 0), [lamp, 0.0, 0.0, 0.0], false, now).shown
    };
    assert_eq!(at(0, 0.0), [false; 4]);
    assert_eq!(at(33, 1.0), [true, false, false, false]);
    assert!(at(66, 0.7)[0] && at(160, 0.0)[0] && at(280, 0.0)[0]);
    assert!(!at(290, 0.0)[0], "250 ms after the start");
    // Faster than the readings: the lamp never falls.
    for n in 0..20 {
        assert!(at(400 + n * 33, 1.0)[0]);
    }
}

/// With motion reduced, a start shows at one step and only one, wherever it
/// falls between two; a lamp held full for longer than one start holds it
/// shows at each step.
#[test]
fn with_reduced_motion_a_start_shows_at_one_step() {
    // The lamp as the light thread holds it: full for 250 ms.
    let lit = |starts: &[u64], ms: u64| starts.iter().any(|&at| ms >= at && ms < at + 250);
    let shows = |starts: &[u64]| {
        let (mut fires, mut rings) = (RunnerFires::default(), RingSteps::default());
        let mut gate = crate::motion::Gate::default();
        let start = Instant::now();
        let mut steps = Vec::new();
        for n in 0..125_u64 {
            let ms = n * 16;
            let now = start + Duration::from_millis(ms);
            let lamp = f32::from(u8::from(lit(starts, ms)));
            let inputs = RingInputs {
                fired: fires.note((1, 0), [lamp, 0.0, 0.0, 0.0], true, now),
                ..RingInputs::default()
            };
            let boundary = gate.open(now, crate::motion::STEP);
            let held = rings.step((1, 0), inputs, false, (false, false), boundary, now);
            if boundary {
                steps.push(held.fired.shown[0]);
            }
        }
        steps.iter().filter(|&&shown| shown).count()
    };
    for at in (500..760).step_by(20) {
        assert_eq!(shows(&[at]), 1, "a start at {at} ms");
    }
    let all: Vec<u64> = (0..2_000).step_by(20).collect();
    assert!(shows(&all) >= 5, "it never goes dark for good");
}

/// A start that ended before motion was reduced stays dark at the first
/// step, and one that still shows then shows at that step only.
#[test]
fn turning_reduced_motion_on_shows_no_old_start() {
    let first = |age: u64| {
        let (mut fires, mut rings) = (RunnerFires::default(), RingSteps::default());
        let start = Instant::now() + Duration::from_secs(1);
        let mut note = |lamp: f32, now| RingInputs {
            fired: fires.note((1, 0), [lamp, 0.0, 0.0, 0.0], false, now),
            ..RingInputs::default()
        };
        note(1.0, start);
        let mut step = |ms: u64| {
            let now = start + Duration::from_millis(ms);
            let held = rings.step((1, 0), note(0.0, now), false, (false, false), true, now);
            held.fired.shown[0]
        };
        [step(age), step(age + 250)]
    };
    assert_eq!(first(100), [true, false]);
    assert_eq!(first(400), [false, false]);
}
