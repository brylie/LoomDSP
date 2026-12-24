//! Players and monitors (`docs/design/note-effects.md`, Players and
//! monitors): XY Pad, Key State, and Note Monitor.

use kudelma_core::testing::{run, run_with_context};
use kudelma_core::{MidiEvent, Module, ModuleConfig, ModuleDescriptor, PanelRead, ParamKey, ProcessContext, param};
use kudelma_modules::{display, midi, ui};

const RATE: f32 = 48_000.0;

/// A module of type `descriptor`, with its defaults and then these
/// parameters, reset so every glide has landed.
fn module(descriptor: &'static ModuleDescriptor, params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let create = descriptor.role.factory().expect("a DSP module");
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for (i, spec) in descriptor.params.iter().enumerate() {
        m.set_param(i, spec.default);
    }
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// The module's display values now.
fn displays(m: &dyn Module, descriptor: &ModuleDescriptor) -> Vec<f32> {
    let mut values = vec![f32::NAN; descriptor.displays.len()];
    m.displays(&mut values);
    values
}

/// The spoken line of `descriptor`'s panel, from these values.
fn spoken(descriptor: &ModuleDescriptor, displays: &[f32], params: &[f32]) -> String {
    let line = descriptor.panel.spoken.expect("a spoken line");
    line(&PanelRead {
        data: &[],
        displays,
        params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    })
}

/// Runs the XY pad for `frames` and returns its six outputs.
fn pad(x: f32, y: f32, frames: usize) -> Vec<Vec<f32>> {
    let mut m = module(
        &ui::XY_PAD,
        &[(param!(ui::XY_PAD, "x"), x), (param!(ui::XY_PAD, "y"), y)],
    );
    let mut outs = vec![vec![0.0; frames]; 6];
    let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run(m.as_mut(), RATE, &[], &[], &mut refs, &[]);
    outs
}

/// The four corners blend at a steady power: their squares sum to 1 at
/// every point, each corner is 1 at its own corner, and all are 0.5 at the
/// centre.
#[test]
fn the_corners_keep_a_steady_power() {
    for xi in 0..=10 {
        for yi in 0..=10 {
            let (x, y) = (xi as f32 / 10.0, yi as f32 / 10.0);
            let outs = pad(x, y, 4);
            let power: f32 = outs[2..].iter().map(|o| o[3] * o[3]).sum();
            assert!((power - 1.0).abs() < 1e-5, "power {power} at {x}, {y}");
            assert_eq!((outs[0][3], outs[1][3]), (x, y), "X and Y follow the point");
        }
    }
    // Order: top left, top right, bottom left, bottom right.
    let corner = |x: f32, y: f32| pad(x, y, 4)[2..].iter().map(|o| o[3]).collect::<Vec<_>>();
    assert_eq!(corner(0.0, 1.0), [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(corner(1.0, 1.0), [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(corner(0.0, 0.0), [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(corner(1.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(corner(0.5, 0.5), [0.5; 4]);
}

/// A moved point glides over about 5 ms, so a jump never clicks.
#[test]
fn the_point_glides() {
    let mut m = module(&ui::XY_PAD, &[]);
    m.set_param(param!(ui::XY_PAD, "x").index(), 1.0);
    let frames = 480;
    let mut outs = vec![vec![0.0; frames]; 6];
    let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run(m.as_mut(), RATE, &[], &[], &mut refs, &[]);
    assert!(
        outs[0][0] > 0.5 && outs[0][0] < 0.6,
        "starts near the old point: {}",
        outs[0][0]
    );
    assert!(
        outs[0][frames - 1] > 0.99,
        "lands within 10 ms: {}",
        outs[0][frames - 1]
    );
    assert!(outs[0].windows(2).all(|w| w[1] >= w[0]), "moves one way");
}

/// The spoken line names the point.
#[test]
fn the_pad_speaks_its_point() {
    assert_eq!(spoken(&ui::XY_PAD, &[], &[0.5, 0.25]), "XY Pad, Point, X 0.50, Y 0.25");
}

/// Runs Key State over one buffer of `frames` with `events`; returns held,
/// any, and count.
fn keys(m: &mut dyn Module, frames: usize, events: &[MidiEvent]) -> [Vec<f32>; 3] {
    let mut outs = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
    {
        let [a, b, c] = &mut outs;
        run(m, RATE, &[], &[], &mut [a, b, c], events);
    }
    outs
}

/// A key is held from its note-on to its note-off; a repeated note-on does
/// not count twice, and a note-on of velocity 0 is a note-off.
#[test]
fn key_state_follows_note_on_and_off() {
    let mut m = module(&midi::KEY_STATE, &[]);
    let [held, any, count] = keys(
        m.as_mut(),
        64,
        &[
            MidiEvent::note_on(10, 0, 60, 100),
            MidiEvent::note_on(20, 0, 64, 100),
            MidiEvent::note_on(30, 0, 64, 90),
            MidiEvent::note_off(40, 0, 60),
            MidiEvent::from_bytes(50, &[0x90, 64, 0]),
        ],
    );
    assert_eq!((held[9], any[9], count[9]), (0.0, 0.0, 0.0), "nothing before frame 10");
    assert_eq!((held[10], any[10], count[10]), (1.0, 1.0, 1.0), "lands on its frame");
    assert_eq!(count[20], 2.0);
    assert_eq!(count[30], 2.0, "a repeated note-on counts once");
    assert_eq!(
        (held[40], any[40], count[40]),
        (0.0, 1.0, 1.0),
        "C4 let go, E4 still held"
    );
    assert_eq!((any[50], count[50]), (0.0, 0.0), "velocity 0 is a note-off");
    // Held and Any were high at frames of the block, so their lamps light
    // though both are low at its end; the count is the last frame's.
    assert_eq!(displays(m.as_ref(), &midi::KEY_STATE), [1.0, 1.0, 0.0]);
    keys(m.as_mut(), 64, &[]);
    assert_eq!(
        displays(m.as_ref(), &midi::KEY_STATE),
        [0.0, 0.0, 0.0],
        "a quiet block is dark"
    );
}

/// The output is the same at any block size.
#[test]
fn key_state_is_block_size_invariant() {
    let events = [
        MidiEvent::note_on(3, 0, 60, 100),
        MidiEvent::note_on(77, 1, 61, 100),
        MidiEvent::note_off(200, 0, 60),
    ];
    let whole = keys(module(&midi::KEY_STATE, &[]).as_mut(), 300, &events);
    for block in [1, 77] {
        let mut m = module(&midi::KEY_STATE, &[]);
        let mut joined = [Vec::new(), Vec::new(), Vec::new()];
        for start in (0..300).step_by(block) {
            let len = block.min(300 - start);
            let local: Vec<MidiEvent> = events
                .iter()
                .filter(|e| (start..start + len).contains(&(e.frame as usize)))
                .map(|e| MidiEvent {
                    frame: e.frame - start as u32,
                    ..*e
                })
                .collect();
            let part = keys(m.as_mut(), len, &local);
            for (j, p) in joined.iter_mut().zip(part) {
                j.extend(p);
            }
        }
        assert_eq!(joined, whole, "block {block}");
    }
}

/// `channel` filters, and changing it counts at once from the keys held
/// now; `reset` releases every key.
#[test]
fn key_state_listens_to_its_channel() {
    let channel = param!(midi::KEY_STATE, "channel");
    let mut m = module(&midi::KEY_STATE, &[(channel, 2.0)]);
    let [held, _, count] = keys(
        m.as_mut(),
        8,
        &[MidiEvent::note_on(0, 0, 60, 100), MidiEvent::note_on(0, 1, 62, 100)],
    );
    assert_eq!((held[7], count[7]), (0.0, 1.0), "only channel 2's D4 counts");
    m.set_param(channel.index(), 0.0);
    let [held, _, count] = keys(m.as_mut(), 8, &[]);
    assert_eq!((held[0], count[0]), (1.0, 2.0), "all channels at once");
    m.reset();
    let [held, any, count] = keys(m.as_mut(), 8, &[]);
    assert_eq!((held[0], any[0], count[0]), (0.0, 0.0, 0.0), "reset releases");
}

/// The key is chosen in semitones from middle C.
#[test]
fn key_state_watches_its_key() {
    let mut m = module(&midi::KEY_STATE, &[(param!(midi::KEY_STATE, "key"), 7.0)]);
    let [held, _, _] = keys(m.as_mut(), 4, &[MidiEvent::note_on(0, 0, 60, 100)]);
    assert_eq!(held[3], 0.0, "C4 is not G4");
    let [held, _, _] = keys(m.as_mut(), 4, &[MidiEvent::note_on(0, 0, 67, 100)]);
    assert_eq!(held[3], 1.0, "G4");
    assert_eq!(
        spoken(&midi::KEY_STATE, &displays(m.as_ref(), &midi::KEY_STATE), &[7.0, 0.0]),
        "Key State, Key G4, Channel all, held, 2 keys"
    );
}

/// Runs Note Monitor over one buffer with `events` and returns its displays.
fn monitor(m: &mut dyn Module, events: &[MidiEvent]) -> Vec<f32> {
    // No outputs, so the frame count comes from the context.
    let ctx = ProcessContext::new(RATE, 64, events);
    run_with_context(m, &ctx, &[], &[], &mut []);
    displays(m, &display::NOTE_MONITOR)
}

/// Before anything arrives each row says it has had nothing yet; then the
/// last note and the last controller, bend, or pressure.
#[test]
fn note_monitor_shows_the_last_note_and_controller() {
    let mut m = module(&display::NOTE_MONITOR, &[]);
    let shown = monitor(m.as_mut(), &[]);
    assert!(shown.iter().all(|v| v.is_nan()), "nothing yet");
    assert_eq!(
        spoken(&display::NOTE_MONITOR, &shown, &[0.0]),
        "Note Monitor, No notes yet, No controllers yet"
    );
    let shown = monitor(
        m.as_mut(),
        &[
            MidiEvent::note_on(0, 0, 69, 100),
            MidiEvent::note_off(1, 0, 69),
            MidiEvent::control_change(2, 0, 74, 64),
        ],
    );
    assert_eq!(
        spoken(&display::NOTE_MONITOR, &shown, &[0.0]),
        "Note Monitor, Note A4, Velocity 100, CC 74, Value 64",
        "a note-off changes nothing"
    );
    let shown = monitor(m.as_mut(), &[MidiEvent::pitch_bend(0, 0, -8192)]);
    assert_eq!(
        spoken(&display::NOTE_MONITOR, &shown, &[0.0]),
        "Note Monitor, Note A4, Velocity 100, Pitch bend, Value -8192"
    );
    let shown = monitor(m.as_mut(), &[MidiEvent::channel_pressure(0, 0, 30)]);
    assert_eq!(
        spoken(&display::NOTE_MONITOR, &shown, &[0.0]),
        "Note Monitor, Note A4, Velocity 100, Pressure, Value 30"
    );
    m.reset();
    assert!(monitor(m.as_mut(), &[]).iter().all(|v| v.is_nan()), "reset forgets");
}

/// `channel` filters what the monitor shows.
#[test]
fn note_monitor_listens_to_its_channel() {
    let mut m = module(
        &display::NOTE_MONITOR,
        &[(param!(display::NOTE_MONITOR, "channel"), 3.0)],
    );
    let shown = monitor(m.as_mut(), &[MidiEvent::note_on(0, 0, 60, 100)]);
    assert!(shown[0].is_nan(), "channel 1 is not heard");
    let shown = monitor(m.as_mut(), &[MidiEvent::note_on(0, 2, 60, 100)]);
    assert_eq!(shown[0], 0.0, "channel 3: C4 is pitch 0");
}

/// Key State's count readout sits on Any's line and says the count as "3
/// held" (note-effects.md, Key state).
#[test]
fn key_state_says_how_many_are_held() {
    let descriptor = &midi::KEY_STATE;
    let widget = descriptor
        .panel
        .widgets
        .iter()
        .find(|w| w.bind() == "count")
        .expect("the count readout");
    let kudelma_core::WidgetKind::Readout { text: Some(text), .. } = widget.kind else {
        panic!("the count says its own words");
    };
    let read = |count: f32| {
        let mut displays = vec![0.0; descriptor.displays.len()];
        displays[descriptor
            .displays
            .iter()
            .position(|d| d.name == "count")
            .expect("count")] = count;
        let params: Vec<f32> = descriptor.params.iter().map(|p| p.default).collect();
        text(&PanelRead {
            data: &[],
            displays: &displays,
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    assert_eq!(read(3.0), "3 held");
    assert_eq!(read(0.0), "0 held");
}

/// The XY Pad marks each corner output with a tick, and the registry
/// refuses a pad whose corner names no output (panel-widgets.md, XY pad).
#[test]
fn the_xy_pad_s_corners_name_its_outputs() {
    let pad = ui::XY_PAD.panel.widgets[0];
    let kudelma_core::WidgetKind::XyPad {
        corners: Some(corners), ..
    } = pad.kind
    else {
        panic!("the pad marks its corners");
    };
    assert_eq!(corners, ["top_left", "top_right", "bottom_left", "bottom_right"]);
    assert!(ui::XY_PAD.check_panel().is_ok());
    static WRONG: ModuleDescriptor = ModuleDescriptor {
        panel: kudelma_core::Panel::new(
            11,
            11,
            &[kudelma_core::Widget::xy_pad(0, 0, "x", "y", "Point").wide(11).corners([
                "top_left",
                "top_right",
                "bottom_left",
                "nowhere",
            ])],
        ),
        ..ui::XY_PAD
    };
    let wrong = &WRONG;
    let problem = wrong.check_panel().expect_err("a corner that names no output");
    assert!(problem.contains("corner"), "{problem}");
}
