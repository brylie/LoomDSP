use super::*;
use kudelma_core::{input, output, param};
use kudelma_modules::{display, env, filter, io, level, lfo, math, mix, osc, test_modules};
use std::path::PathBuf;

/// The app with a patch from `patch-library/patches` and no audio.
fn open(patch: &str) -> App {
    App::new(Args {
        patch: Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../patch-library/patches")
                .join(patch),
        ),
        ..crate::tests::app_args()
    })
}

/// The same focus hint reaches a command-line dump as a keyboard focus change.
#[test]
fn a_dump_hints_at_typing_only_on_a_one_number_control() {
    use clap::Parser;
    let patch = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/dev/test-widgets.ron");
    for (control, can_type) in [("2:tempo", true), ("2:on", false), ("2:long", false)] {
        let args = Args::try_parse_from([
            "kudelma-app",
            patch.to_str().unwrap(),
            "--test-modules",
            "--dump-ui",
            "--focus",
            control,
        ])
        .unwrap();
        let snapshot = headless(&args).unwrap().ui_snapshot();
        assert_eq!(snapshot.status.contains("Enter types a value"), can_type, "{control}");
    }
}

/// The dump reports the exact focused caption string the tile draws.
#[test]
fn a_dump_shows_the_focused_value_in_place_of_the_caption() {
    use clap::Parser;
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/subtractive.ron");
    let path = path.to_str().unwrap();
    let args = Args::try_parse_from(["kudelma-app", path, "--dump-ui", "--focus", "4:cutoff"]).unwrap();
    let app = headless(&args).unwrap();
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == 4).unwrap();
    let (index, cutoff) = tile
        .widgets
        .iter()
        .enumerate()
        .find(|(_, w)| w.label == "Cutoff")
        .unwrap();
    let module = app.session.scene.module(4).unwrap();
    kudelma_canvas::for_each_tile_text(module, &kudelma_style::DARK, |item| {
        if item.kind == TextKind::Caption(index) {
            assert_eq!(
                cutoff.shown.as_deref(),
                Some(item.fit_value(module, &kudelma_style::DARK, &cutoff.text).as_ref())
            );
        }
    });
}

/// A learned mapping replaces the focused value in the snapshot while Learn is on.
#[test]
fn a_focused_mapped_caption_shows_its_mapping_in_learn_mode() {
    let mut app = open("subtractive.ron");
    let id = kudelma_core::ModuleId(4);
    let parameter = param!(filter::SVF, "cutoff").index();
    app.session
        .controller
        .map_midi(
            kudelma_core::MidiControl {
                channel: 0,
                controller: 74,
            },
            id,
            parameter,
        )
        .unwrap();
    app.commit();
    let index =
        crate::surface::find_control(app.session.controller.graph(), &app.session.hierarchy, id.0, "cutoff").unwrap();
    app.a11y.set_focus(crate::canvas::View::Canvas, Some((id.0, index)));
    let shown = |app: &App| {
        app.ui_snapshot()
            .tiles
            .into_iter()
            .find(|tile| tile.id == id.0)
            .unwrap()
            .widgets[index]
            .shown
            .clone()
    };

    let value = shown(&app);
    assert!(value.as_deref().is_some_and(|text| text != "CC 74"));
    app.learn_message(crate::learn::Message::Toggle);
    assert_eq!(shown(&app).as_deref(), Some("CC 74"));
    app.learn_message(crate::learn::Message::Toggle);
    assert_eq!(shown(&app), value);
}

/// A label that fits has no `shown`. Multimode Filter's Resonance caption was cut
/// until labels could use the empty space beside them (#455).
#[test]
fn a_label_that_fits_has_no_shown() {
    let snapshot = open("subtractive.ron").ui_snapshot();
    let svf = snapshot.tiles.iter().find(|t| t.title == "Multimode Filter").unwrap();
    for label in ["Resonance", "Cutoff"] {
        let widget = svf.widgets.iter().find(|w| w.label == label).unwrap();
        assert_eq!(widget.shown, None, "{label}");
        assert!(serde_json::to_value(widget).unwrap().get("shown").is_none());
    }
}

/// A caption with no room even beside it is cut, and the snapshot says
/// what is drawn: the canvas's own text layout decides.
#[test]
fn a_cut_label_shows_what_the_tile_draws() {
    let knob = |x, label: &str| kudelma_canvas::WidgetView {
        kind: WidgetViewKind::Knob { steps: 0 },
        x,
        y: 0,
        label: label.into(),
        hover: kudelma_canvas::HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: true,
        level: false,
        joined: None,
    };
    // Two long captions on touching knobs, filling the panel.
    let module = ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: 1,
        title: "Cramped".into(),
        hover: kudelma_canvas::HoverText::default(),
        choice_icon: None,
        icon: None,
        position: kudelma_ui_core::Point::ORIGIN,
        inputs: Vec::new(),
        outputs: Vec::new(),
        panel: kudelma_canvas::PanelView {
            width: 6,
            height: 3,
            widgets: vec![knob(0, "Much longer caption"), knob(3, "Another long caption")],
            ..kudelma_canvas::PanelView::default()
        },
    };
    let cut = cut_labels(&module, None, None);
    for index in 0..2 {
        let shown = cut.get(&TextKind::Caption(index)).expect("cut");
        assert!(shown.ends_with('…'), "{shown}");
    }
}

/// Every label the example patches cut, so a change that cuts more is
/// noticed. Update the list when a cut is meant.
#[test]
fn the_example_patches_cut_only_these_labels() {
    let mut cut = Vec::new();
    for patch in [
        "fm-feedback-delay1.ron",
        "fm-feedback.ron",
        "plucked-string.ron",
        "polysynth.ron",
        "sine.ron",
        "subtractive.ron",
    ] {
        for tile in open(patch).ui_snapshot().tiles {
            let ports = tile.inputs.iter().map(|p| (&p.label, &p.shown));
            let ports = ports.chain(tile.outputs.iter().map(|p| (&p.label, &p.shown)));
            let all = ports.chain(tile.widgets.iter().map(|w| (&w.label, &w.shown)));
            for (label, shown) in all {
                if let Some(shown) = shown {
                    cut.push(format!("{patch} {}: {label} -> {shown}", tile.title));
                }
            }
        }
    }
    // None since labels use the empty space beside them (#455).
    let expected: [&str; 0] = [];
    assert_eq!(cut, expected);
}

/// No module and no built-in cuts the label of an input that follows the
/// transport to make room for its clock mark (panels.md, Clock mark on
/// transport inputs).
#[test]
fn a_clock_mark_cuts_no_label() {
    let mut app = crate::tests::app();
    let mut added = Vec::new();
    for kind in kudelma_modules::registry().iter() {
        match app.session.controller.add_module(kind) {
            // The new patch has its one Transport already.
            Ok(id) | Err(kudelma_core::KudelmaError::SecondTransport(id)) => added.push((kind.id, id.0)),
            Err(error) => panic!("{}: {error}", kind.id),
        }
    }
    app.commit();
    for (i, builtin) in crate::builtin::ALL.iter().enumerate() {
        let at = kudelma_ui_core::Point::new(i as f32 * 1_000.0, -5_000.0);
        app.insert_builtin(builtin, kudelma_canvas::BrowserPlacement::Pointer(at));
    }
    let tiles = app.ui_snapshot().tiles;
    for (kind, id) in added {
        assert!(tiles.iter().any(|t| t.id == id), "{kind} is on the canvas");
    }
    for builtin in &crate::builtin::ALL {
        assert!(
            tiles.iter().any(|t| t.title == builtin.name),
            "{} is on the canvas",
            builtin.name
        );
    }
    let (mut marked, mut cut) = (0, Vec::new());
    for tile in &tiles {
        for input in tile.inputs.iter().filter(|p| p.follows_transport.is_some()) {
            marked += 1;
            if let Some(shown) = &input.shown {
                cut.push(format!("{}: {} -> {shown}", tile.title, input.label));
            }
        }
    }
    assert!(marked > 0, "no input shows the mark");
    assert_eq!(cut, Vec::<String>::new());
}

/// With no audio the stats show the label and zero load, and the
/// snapshot has no pointer: nothing drew one.
#[test]
fn the_stats_without_audio() {
    let snapshot = open("sine.ron").ui_snapshot();
    assert!(!snapshot.stats.playing);
    assert_eq!(snapshot.stats.load, 0.0);
    assert_eq!(snapshot.stats.max_load, 0.0);
    assert_eq!(snapshot.stats.dropouts, 0);
    assert!(snapshot.stats.label.contains("no audio"), "{:?}", snapshot.stats);
    assert_eq!(snapshot.pointer, None);
}

/// With `--fake-audio` the clock plays: the label names it, the bar
/// shows the load, and no dropouts are counted.
#[test]
fn the_stats_name_the_clock_with_fake_audio() {
    let app = App::new(Args {
        fake_audio: true,
        no_audio: false,
        ..crate::tests::app_args()
    });
    let stats = app.ui_snapshot().stats;
    assert!(stats.playing);
    assert!(stats.label.contains("clock"), "{stats:?}");
    assert_eq!(stats.dropouts, 0);
    // The fake clock plays on its own thread, so the load can move
    // between the two reads. Everything else must match.
    let steady = |s: &Stats| Stats {
        load: 0.0,
        max_load: 0.0,
        ..s.clone()
    };
    assert_eq!(
        steady(&stats),
        steady(&app.stats_model()),
        "the bar and the snapshot read one model"
    );
    assert!(stats.load_text().starts_with("load "), "{}", stats.load_text());
}

/// A headless run carries the scope's trace into the UI snapshot.
#[test]
fn running_the_subtractive_patch_shows_scope_trace() {
    let mut app = open("subtractive.ron");
    app.run_engine(4_800);
    let scope = app
        .ui_snapshot()
        .tiles
        .into_iter()
        .find(|tile| tile.title == "Scope")
        .expect("the example has a scope");
    let trace = scope
        .widgets
        .iter()
        .find_map(|widget| widget.trace)
        .expect("scope trace");
    assert!(trace.points > 100);
    assert!(trace.high > trace.low);
}

/// Headless activity and meter text include a signal only on the right.
#[test]
fn headless_snapshot_shows_right_only_stereo_activity() {
    let mut app = crate::tests::app();
    let source = app.session.controller.add_module(&math::CONSTANT).unwrap();
    let join = app.session.controller.add_module(&mix::JOIN).unwrap();
    let meter = app.session.controller.add_module(&display::METER).unwrap();
    let output = app.session.controller.add_module(&io::AUDIO_OUT).unwrap();
    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), 0.5)
        .unwrap();
    app.session
        .controller
        .connect_ports(source, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
        .unwrap();
    app.session
        .controller
        .connect_ports(join, output!(mix::JOIN, "out"), meter, input!(display::METER, "in"))
        .unwrap();
    app.session
        .controller
        .connect_ports(
            meter,
            output!(display::METER, "out"),
            output,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
    assert!(app.commit());
    app.run_engine(4_800);
    let snapshot = app.ui_snapshot();
    let join_tile = snapshot.tiles.iter().find(|tile| tile.id == join.0).unwrap();
    assert!(join_tile.outputs[0].carrying);
    let meter_tile = snapshot.tiles.iter().find(|tile| tile.id == meter.0).unwrap();
    assert!(meter_tile.inputs[0].carrying);
    assert!(meter_tile.outputs[0].carrying);
    let value = &meter_tile.widgets[0];
    assert_eq!(value.position, 0.0);
    assert!(value.right.unwrap().0 > 0.0);
    assert!(value.text.starts_with("Out: L below \u{2212}60 dB, R "));

    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), 0.00005)
        .unwrap();
    // Silent at most 432 ms after the signal stops, after two quiet peak
    // reads 208 ms apart, as on the live path (#424): 500 ms of the quiet
    // value is past them.
    app.run_engine(24_000);
    let quiet = app.ui_snapshot();
    assert!(!quiet.tiles.iter().find(|tile| tile.id == join.0).unwrap().outputs[0].carrying);

    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), -0.5)
        .unwrap();
    app.run_engine(4_800);
    let negative = app.ui_snapshot();
    assert!(negative.tiles.iter().find(|tile| tile.id == join.0).unwrap().outputs[0].carrying);
}

/// Empty and nonempty traces give bounded, ordered snapshot values.
#[test]
fn trace_snapshot_bounds() {
    let empty = TraceShown::from(&kudelma_canvas::Trace {
        points: Vec::new(),
        second: Vec::new(),
        level: 0.0,
        ..Default::default()
    });
    assert_eq!((empty.points, empty.low, empty.high), (0, 0.0, 0.0));
    let shown = TraceShown::from(&kudelma_canvas::Trace {
        points: vec![[0.0, -0.5], [1.0, 0.75]],
        second: Vec::new(),
        level: 0.8,
        ..Default::default()
    });
    assert_eq!((shown.points, shown.low, shown.high, shown.level), (2, -0.5, 0.75, 0.8));
}

/// `--frames` for longer than the telemetry queues hold, with a scope and an
/// XY scope on screen, drops nothing: the run reads the queues after every
/// block of its lead-in too (control-channel.md, Stats and cut labels in the
/// snapshot). Four seconds is past what each queue holds: about 1.4 s of
/// scope or pair chunks, and 2.7 s of meter readings at 128 frames a block.
#[test]
fn a_long_run_drops_no_telemetry() {
    let mut app = open("subtractive.ron");
    let c = &mut app.session.controller;
    let xy = c.add_module(&display::XY).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    let meter = c.add_module(&display::METER).unwrap();
    c.connect_ports(lfo, output!(lfo::LFO, "out"), xy, input!(display::XY, "x"))
        .unwrap();
    c.connect_ports(lfo, output!(lfo::LFO, "out90"), xy, input!(display::XY, "y"))
        .unwrap();
    c.connect_ports(lfo, output!(lfo::LFO, "out"), meter, input!(display::METER, "in"))
        .unwrap();
    assert!(app.commit());
    app.run_engine(4 * 48_000);
    let watch = app.session.engine.monitor.watched();
    assert!(
        !watch.scopes.is_empty() && !watch.xy.is_empty(),
        "a scope and an XY scope on screen"
    );
    assert!(!watch.meters.is_empty(), "and meters");
    assert_eq!(app.ui_snapshot().stats.telemetry_dropped, 0);
}

/// A clip during the lead-in lights the meter's clip light, and its peak
/// stays in the readout. An AD envelope fires once as its gate goes high at
/// the start, added to itself so it peaks at 2.0, and is back at 0 after a
/// fifth of a second. The last second of a 3 s run is silent, so only the
/// lead-in can light the light.
#[test]
fn a_clip_in_the_lead_in_lights_the_meter() {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let gate = c.add_module(&math::CONSTANT).unwrap();
    c.set(gate, param!(math::CONSTANT, "value"), 1.0).unwrap();
    let envelope = c.add_module(&env::ENVELOPE).unwrap();
    c.set(envelope, param!(env::ENVELOPE, "mode"), 1.0).unwrap(); // AD: once
    let twice = c.add_module(&math::ADD).unwrap();
    let meter = c.add_module(&display::METER).unwrap();
    c.connect_ports(
        gate,
        output!(math::CONSTANT, "out"),
        envelope,
        input!(env::ENVELOPE, "gate"),
    )
    .unwrap();
    c.connect_ports(envelope, output!(env::ENVELOPE, "out"), twice, input!(math::ADD, "a"))
        .unwrap();
    c.connect_ports(envelope, output!(env::ENVELOPE, "out"), twice, input!(math::ADD, "b"))
        .unwrap();
    c.connect_ports(twice, output!(math::ADD, "out"), meter, input!(display::METER, "in"))
        .unwrap();
    assert!(app.commit());
    app.run_engine(3 * 48_000);
    let tile = app.ui_snapshot().tiles.into_iter().find(|t| t.id == meter.0).unwrap();
    assert_eq!(tile.widgets[0].position, 0.0, "the run ends silent");
    let hold = app.session.clip_holds.get((meter.0, 0));
    assert!(hold.lit, "the lead-in's clip lights the light");
    assert!(hold.peak > 1.9, "the readout holds the lead-in's peak: {}", hold.peak);
}

/// The patch both paths of [`the_headless_run_shows_what_the_live_path_shows`]
/// play: a sine into a Scope (a triggered trace) and a Spectrum, a quiet
/// constant below -80 dB into a Meter, and two loud constants into Meters
/// of their own, which the test turns off at different times.
struct Parity {
    app: App,
    /// The constant below -80 dB.
    quiet: kudelma_core::ModuleId,
    /// A constant of 0.5 the test turns off 500 ms before the end.
    early: kudelma_core::ModuleId,
    /// A constant of 0.5 the test turns off 150 ms before the end.
    late: kudelma_core::ModuleId,
}

/// Builds the [`Parity`] patch.
fn parity_patch() -> Parity {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let scope = c.add_module(&display::SCOPE).unwrap();
    c.connect_ports(
        sine,
        output!(osc::OSCILLATOR, "out"),
        scope,
        input!(display::SCOPE, "in"),
    )
    .unwrap();
    let spectrum = c.add_module(&display::SPECTRUM).unwrap();
    c.connect_ports(
        sine,
        output!(osc::OSCILLATOR, "out"),
        spectrum,
        input!(display::SPECTRUM, "in"),
    )
    .unwrap();
    let mut metered = |value: f32| {
        let constant = c.add_module(&math::CONSTANT).unwrap();
        c.set(constant, param!(math::CONSTANT, "value"), value).unwrap();
        let meter = c.add_module(&display::METER).unwrap();
        c.connect_ports(
            constant,
            output!(math::CONSTANT, "out"),
            meter,
            input!(display::METER, "in"),
        )
        .unwrap();
        constant
    };
    let (quiet, early, late) = (metered(0.00005), metered(0.5), metered(0.5));
    assert!(app.commit());
    Parity {
        app,
        quiet,
        early,
        late,
    }
}

/// One tile's part of [`activity_and_traces`]: its ID, its inputs' and
/// outputs' activity, and its widgets' traces.
type TileShown = (u32, Vec<bool>, Vec<bool>, Vec<Option<TraceShown>>);

/// What both paths must agree on: each tile's port activity and the traces
/// its widgets draw, with each trace's bounds and level rounded to a
/// thousandth. *Why rounded:* the live path sends a trace only when it moved
/// by more than the player can see, so a last change smaller than that stays
/// unsent, while a headless run shows the trace as it stands. Meter readouts
/// are left out: the live path smooths levels over time, and a headless run
/// shows the last 100 ms instead.
fn activity_and_traces(app: &App) -> Vec<TileShown> {
    let round = |value: f32| (value * 1000.0).round() / 1000.0;
    app.ui_snapshot()
        .tiles
        .into_iter()
        .map(|tile| {
            (
                tile.id,
                tile.inputs.iter().map(|port| port.carrying).collect(),
                tile.outputs.iter().map(|port| port.carrying).collect(),
                tile.widgets
                    .iter()
                    .map(|widget| {
                        widget.trace.map(|trace| TraceShown {
                            low: round(trace.low),
                            high: round(trace.high),
                            level: round(trace.level),
                            ..trace
                        })
                    })
                    .collect(),
            )
        })
        .collect()
}

/// Plays `frames` as the telemetry thread sees them: the watcher takes what
/// arrived every [`crate::monitor::SCOPE_INTERVAL`] of audio time and at
/// the end, and the app applies each update it sends. `start` is the
/// clock's time at frame 0 and `played` the frames played before.
fn play_live(
    app: &mut App,
    watcher: &mut crate::monitor::Watcher,
    start: std::time::Instant,
    played: &mut usize,
    frames: usize,
) {
    let watch = app.session.engine.monitor.watched();
    let rate = app.session.engine.monitor.sample_rate();
    let read_every = (crate::monitor::SCOPE_INTERVAL.as_secs_f64() * f64::from(rate)) as usize;
    let block = app.session.controller.config().max_block;
    let (mut meters, mut chunks, mut pairs) = (Vec::new(), Vec::new(), Vec::new());
    let mut since_read = 0;
    let mut left = frames;
    while left > 0 {
        let n = left.min(block);
        app.process(n);
        left -= n;
        *played += n;
        since_read += n;
        let (m, c) = app.session.engine.monitor.take_telemetry();
        meters.extend(m);
        chunks.extend(c);
        pairs.extend(app.session.engine.monitor.take_pairs());
        if since_read >= read_every || left == 0 {
            since_read = 0;
            let now = start + std::time::Duration::from_secs_f64(*played as f64 / f64::from(rate));
            let mut update = watcher.take(&watch, &meters, chunks.drain(..), rate, now);
            update.xy = watcher.take_pairs(&watch, pairs.drain(..), rate);
            meters.clear();
            if !update.is_empty() {
                app.apply(crate::Message::Telemetry(update.clone()));
                watcher.sent(&update);
            }
        }
    }
}

/// A headless run and the live path share one telemetry reducer (#424), so
/// a 1.5 s run, with a lead-in before its last second, shows the same
/// traces and the same port activity on both: a sine's triggered trace and
/// its spectrum, a quiet signal that never carries, a signal that stops
/// 500 ms before the end and has gone silent, and one that stops 150 ms
/// before the end, which still carries because a port goes silent only
/// after two quiet activity reads 208 ms apart.
#[test]
fn the_headless_run_shows_what_the_live_path_shows() {
    /// Three slices of the run: the early constant stops at 1 s, the late
    /// one at 1.35 s, and the run ends at 1.5 s.
    const SLICES: [usize; 3] = [48_000, 16_800, 7_200];
    let total = SLICES.iter().sum();
    // What each slice turns off before it plays.
    let stops = |p: &Parity| [None, Some(p.early), Some(p.late)];
    let stop = |app: &mut App, module: Option<kudelma_core::ModuleId>| {
        if let Some(module) = module {
            app.session
                .controller
                .set(module, param!(math::CONSTANT, "value"), 0.0)
                .unwrap();
        }
    };

    let mut headless = parity_patch();
    let mut run = headless.app.start_run(total);
    for (frames, module) in SLICES.into_iter().zip(stops(&headless)) {
        stop(&mut headless.app, module);
        headless.app.run_slice(&mut run, frames);
    }
    headless.app.finish_run(run);

    let mut live = parity_patch();
    live.app.session.seen.canvas.displays = live.app.display_tiles();
    live.app.sync_probes();
    let mut watcher = crate::monitor::Watcher::default();
    let start = std::time::Instant::now();
    let mut played = 0;
    for (frames, module) in SLICES.into_iter().zip(stops(&live)) {
        stop(&mut live.app, module);
        play_live(&mut live.app, &mut watcher, start, &mut played, frames);
    }
    live.app.show_live();

    let shown = activity_and_traces(&headless.app);
    assert_eq!(shown, activity_and_traces(&live.app));
    let outputs = |id: kudelma_core::ModuleId| &shown.iter().find(|tile| tile.0 == id.0).unwrap().2;
    assert_eq!(outputs(headless.quiet), &[false], "below -80 dB, never carrying");
    assert_eq!(outputs(headless.early), &[false], "stopped 500 ms ago, silent");
    assert_eq!(outputs(headless.late), &[true], "stopped 150 ms ago, still carrying");
    let traces: Vec<TraceShown> = shown
        .iter()
        .flat_map(|tile| &tile.3)
        .filter_map(|trace| *trace)
        .collect();
    assert_eq!(traces.len(), 2, "the scope and the spectrum: {traces:?}");
    assert!(
        traces.iter().all(|trace| trace.points > 10 && trace.high > trace.low),
        "{traces:?}"
    );
}

/// A second headless run on the same app replaces every picture: a
/// Spectrum that showed a sine in the first run shows nothing once its
/// input is silent, although the second run's watcher never saw the sine
/// (#424).
#[test]
fn a_second_run_replaces_the_first_runs_pictures() {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let level = c.add_module(&level::AMP).unwrap();
    let spectrum = c.add_module(&display::SPECTRUM).unwrap();
    c.connect_ports(sine, output!(osc::OSCILLATOR, "out"), level, input!(level::AMP, "in"))
        .unwrap();
    c.connect_ports(
        level,
        output!(level::AMP, "out"),
        spectrum,
        input!(display::SPECTRUM, "in"),
    )
    .unwrap();
    assert!(app.commit());
    let trace = |app: &App| {
        app.ui_snapshot()
            .tiles
            .into_iter()
            .find(|tile| tile.id == spectrum.0)
            .unwrap()
            .widgets
            .iter()
            .find_map(|widget| widget.trace)
            .expect("the spectrum's trace")
    };
    app.run_engine(48_000);
    let loud = trace(&app);
    assert!(loud.high > loud.low, "the sine shows: {loud:?}");

    app.session
        .controller
        .set(level, param!(level::AMP, "gain"), 0.0)
        .unwrap();
    app.run_engine(48_000);
    let quiet = trace(&app);
    assert_ne!(quiet, loud, "the first run's picture is gone");
    assert_eq!(quiet.high, quiet.low, "a silent input shows a flat spectrum: {quiet:?}");
}

/// A step grid reports its value as text: each lane's name and summary, as a screen
/// reader's description gives them (panel-widgets.md, Acceptance criteria).
#[test]
fn a_step_grid_reports_its_lanes_as_text() {
    let mut ui = crate::ui_test::Ui::with_app(App::new(Args {
        test_modules: true,
        ..crate::tests::app_args()
    }));
    let sequence = &test_modules::SEQUENCE;
    ui.app_mut()
        .add_module(sequence, kudelma_ui_core::Point::new(200.0, 200.0));
    ui.send(crate::Message::Tick);
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.title.contains("Sequence")).unwrap();
    let grids: Vec<&str> = (tile.widgets.iter())
        .filter(|w| w.kind == "step_grid")
        .map(|w| w.text.as_str())
        .collect();
    assert_eq!(grids.len(), 3);
    assert_eq!(
        grids[0],
        "Gate and value: Values set on 0 of 16 steps. Gate: 0 of 16 steps on. \
         Value: Values set on 0 of 16 steps. Chord: Chords set on 0, rests on 0 of 16 steps."
    );
    assert_eq!(grids[1], "Scale: Steps on: 1, 2, 3 of 12.");
    assert!(grids[2].starts_with("Row 1: 0 of 64 steps on. Row 2:"), "{}", grids[2]);
}
