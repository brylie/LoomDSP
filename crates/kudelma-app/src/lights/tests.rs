use super::*;
use kudelma_core::{input, output, param};
use kudelma_modules::{dynamics, filter, logic, math, test_modules};

/// [`super::changed`], for entries that are not readouts.
fn changed(last: &[Option<i32>], readings: &[f32], ranges: &[Option<DisplayRange>]) -> Option<Vec<Option<i32>>> {
    super::changed(last, readings, ranges, &vec![None; readings.len()])
}

#[test]
fn only_visible_changes_are_sent() {
    let ranges = [None; 2];
    let first = changed(&[None, None], &[0.0, 1.0], &ranges).expect("the first reading is sent");
    assert_eq!(first, vec![Some(0), Some(255)]);
    // Less than one level of 256: not drawn, not sent.
    assert_eq!(changed(&first, &[0.001, 0.999], &ranges), None);
    assert_eq!(changed(&first, &[0.5, 1.0], &ranges), Some(vec![Some(128), Some(255)]));
    // Out of range values are clamped, as the light draws them.
    assert_eq!(changed(&first, &[-3.0, 7.0], &ranges), None);
}

/// A light whose display names its values is measured by the name's index,
/// so a change between two values the light draws dark, such as from Off (0)
/// to "Waiting for play" (−1), is sent, and its words change.
#[test]
fn a_named_value_changes_by_its_index() {
    const NAMES: &[&str] = &["Lane is empty", "Waiting for play", "Off", "On"];
    let ranges = [Some(DisplayRange {
        min: -2.0,
        max: 1.0,
        unit: "",
        format: kudelma_core::DisplayFormat::Choices(NAMES),
    })];
    let first = changed(&[None], &[0.0], &ranges).expect("the first reading is sent");
    assert_eq!(first, vec![Some(2)]);
    assert_eq!(changed(&first, &[-1.0], &ranges), Some(vec![Some(1)]));
    assert_eq!(changed(&first, &[-2.0], &ranges), Some(vec![Some(0)]));
    assert_eq!(changed(&first, &[0.0], &ranges), None);
    // Both negative values draw dark, as Off does.
    assert_eq!((level(-2.0), level(-1.0), level(0.0)), (0, 0, 0));
}

/// A meter on a display value moves within its own range, so a value below 0
/// is a visible change. Clamped to 0..1, every such value would read the same.
#[test]
fn a_change_is_measured_in_the_range_of_the_value() {
    let ranges = [Some(DisplayRange {
        format: kudelma_core::DisplayFormat::Number { decimals: 1 },
        min: -36.0,
        max: 0.0,
        unit: "dB",
    })];
    let first = changed(&[None], &[0.0], &ranges).expect("the first reading is sent");
    assert_eq!(first, vec![Some(255)]);
    assert_eq!(changed(&first, &[-18.0], &ranges), Some(vec![Some(128)]));
    // Less than one level of 256 is about 0.14 dB here.
    assert_eq!(changed(&first, &[-0.01], &ranges), None);
    // Past the end of the range the bar stops, but the text changes.
    let far = changed(&first, &[-40.0], &ranges).expect("a change of text is sent");
    assert!(changed(&far, &[-60.0], &ranges).is_some());
    assert_eq!(changed(&far, &[-40.01], &ranges), None);
}

/// A meter measures a change in the display value's range. A light on the same
/// value measures it as brightness, because that is what it draws.
#[test]
fn a_light_compares_brightness_and_a_meter_its_range() {
    let d = &dynamics::DYNAMICS;
    let meter = range(d, &Widget::meter(0, 0, "reduction")).expect("a meter has a range");
    assert_eq!(meter.min, -36.0);
    assert_eq!(range(d, &Widget::light(0, 0, "reduction")), None);
}

/// A flash starts at full and is dark 120 ms later. A new flash starts
/// over at full.
#[test]
fn a_trigger_light_fades_in_120_ms() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut fade = Fade::default();
    assert_eq!(fade.brightness(0.0, at(0)), 0.0, "dark before any trigger");
    assert_eq!(fade.brightness(1.0, at(10)), 1.0);
    assert!((fade.brightness(0.0, at(70)) - 0.5).abs() < 1e-3);
    assert_eq!(fade.brightness(0.0, at(130)), 0.0, "dark 120 ms after the flash");
    assert_eq!(fade.brightness(0.0, at(1_000)), 0.0);
    assert_eq!(fade.brightness(1.0, at(1_010)), 1.0, "a new trigger flashes again");
}

/// The watcher sends while a trigger light fades, and nothing once it
/// is dark: an idle patch draws no frames (panels.md, Redraw).
#[test]
fn a_faded_light_asks_for_no_more_frames() {
    let start = Instant::now();
    let mut fade = Fade::default();
    let mut last = vec![Some(0)];
    let mut sent = Vec::new();
    for tick in 0..30u32 {
        let now = start + INTERVAL * tick;
        // One trigger, read at the first tick.
        let reading = if tick == 0 { 1.0 } else { 0.0 };
        if let Some(levels) = changed(&last, &[fade.brightness(reading, now)], &[None]) {
            sent.push(tick);
            last = levels;
        }
    }
    // Full, three steps of the fade, then dark: 120 ms at 33 ms a tick.
    assert_eq!(sent, [0, 1, 2, 3, 4]);
    assert_eq!(last, vec![Some(0)]);
}

/// A range that writes whole numbers, for the readout tests.
fn whole_numbers() -> DisplayRange {
    DisplayRange {
        min: 0.0,
        max: 100.0,
        unit: "",
        format: kudelma_core::DisplayFormat::Number { decimals: 0 },
    }
}

/// A readout's text changes at most 10 times a second, and only when it looks
/// different, even while a light beside it fades at 30 Hz and sends a snapshot
/// each time (panel-widgets.md, Readout).
#[test]
fn a_readout_holds_its_value_under_a_30_hz_light() {
    let start = Instant::now();
    let (_app, lights) = lights_on_screen();
    let list = [
        lights.levels[0],
        Entry {
            readout: Some(whole_numbers()),
            ..lights.levels[1]
        },
    ];
    let mut tracker = Tracker::default();
    let mut sends_with_new_text = 0;
    let mut shown = f32::NAN;
    // One second at 30 snapshots. The readout's value moves every time, and
    // the light's brightness does too, so every snapshot is sent.
    for frame in 0..30_u32 {
        let now = start + INTERVAL * frame;
        let readings = [frame as f32 / 30.0, frame as f32 * 2.0];
        if let Some(change) = tracker.read(&list, &readings, now) {
            tracker.sent(&change);
            if change.snapshot[1].1.to_bits() != shown.to_bits() {
                shown = change.snapshot[1].1;
                sends_with_new_text += 1;
            }
        }
    }
    assert!(
        (7..=10).contains(&sends_with_new_text),
        "at most 10 changes a second, got {sends_with_new_text}"
    );
}

/// A reading whose text does not change sends nothing, however long it runs. A
/// change that does not show in the text keeps the value already shown.
#[test]
fn a_readout_sends_nothing_while_its_text_is_the_same() {
    let start = Instant::now();
    let range = whole_numbers();
    let mut hold = ReadoutHold::default();
    assert_eq!(hold.held(7.2, &range, start), 7.2, "the first reading shows");
    let later = start + READOUT_INTERVAL * 5;
    assert_eq!(hold.held(7.4, &range, later), 7.2, "still reads 7");
    assert_eq!(
        hold.held(8.0, &range, later),
        8.0,
        "reads 8, and enough time has passed"
    );
    assert_eq!(hold.held(9.0, &range, later), 8.0, "too soon");
    let readouts = [Some(range)];
    let ranges = [None];
    let first = super::changed(&[None], &[8.0], &ranges, &readouts).unwrap();
    assert_eq!(super::changed(&first, &[8.0], &ranges, &readouts), None);
}

/// The range of a value a module's own text reads, as Number's: a number
/// with three decimals, which its text does not use.
fn three_decimals() -> DisplayRange {
    DisplayRange {
        min: -1.0,
        max: 1.0,
        unit: "",
        format: kudelma_core::DisplayFormat::Number { decimals: 3 },
    }
}

/// Plays `readings`, one every [`READOUT_INTERVAL`], through a tracker with
/// one readout entry under widget `widget`, and gives the value sent last.
fn last_sent(widget: usize, readings: &[f32]) -> f32 {
    let start = Instant::now();
    let (_app, lights) = lights_on_screen();
    let base = lights.levels[0];
    let entry = Entry {
        light: (base.light.0, widget, 0),
        readout: Some(three_decimals()),
        ..base
    };
    let mut tracker = Tracker::default();
    let mut shown = f32::NAN;
    for (i, &reading) in readings.iter().enumerate() {
        let now = start + READOUT_INTERVAL * i as u32;
        if let Some(change) = tracker.read(&[entry], &[reading], now) {
            tracker.sent(&change);
            shown = change.snapshot[0].1;
        }
    }
    shown
}

/// A value a module's own text reads changes on any change, once the
/// interval has passed, though the range's three decimals stay the same:
/// a Number's peak falling from 0.0004 to silence reads 0, so its dB text
/// reaches "−∞ dB", and a pitch move of 0.0004, 5 cents, is sent. A plain
/// readout keeps the value whose three decimals look the same.
#[test]
fn a_value_an_own_text_reads_sends_any_change() {
    assert_eq!(last_sent(TEXTS, &[0.0004, 0.0]), 0.0);
    assert_eq!(last_sent(TEXTS, &[0.0, 0.0004]), 0.0004);
    assert_eq!(last_sent(3, &[0.0, 0.0004]), 0.0, "\"0.000\" both times");
}

/// An own text's value still changes at most 10 times a second.
#[test]
fn a_value_an_own_text_reads_waits_the_interval() {
    let start = Instant::now();
    let mut hold = TextsHold::default();
    assert_eq!(hold.held(vec![(0, 0.5)], start), [(0, 0.5)]);
    assert_eq!(
        hold.held(vec![(0, 0.6)], start + READOUT_INTERVAL / 2),
        [(0, 0.5)],
        "too soon"
    );
    assert_eq!(hold.held(vec![(0, 0.6)], start + READOUT_INTERVAL), [(0, 0.6)]);
}

/// The values one module's own texts read change together, on one
/// interval, so a text never joins a new value with an old one. A Delay's
/// time moves by a step too small to see at 132 ms, and at 165 ms both its
/// time and its held state change: the text keeps both old values until
/// the interval from 132 ms has passed, then takes both new ones. A hold
/// for each value apart would send the new held state at 165 ms beside the
/// old time.
#[test]
fn a_modules_own_text_values_change_together() {
    let start = Instant::now();
    let (_app, lights) = lights_on_screen();
    let base = lights.levels[0];
    let field = |read: usize| Entry {
        light: (base.light.0, TEXTS, read),
        readout: Some(three_decimals()),
        ..base
    };
    let entries = [field(0), field(1)];
    let mut tracker = Tracker::default();
    let mut shown = Vec::new();
    for (ms, time, held) in [
        (0, 0.0076, 0.0),
        (132, 0.007_62, 0.0),
        (165, 0.02, 1.0),
        (232, 0.02, 1.0),
    ] {
        if let Some(change) = tracker.read(&entries, &[time, held], start + Duration::from_millis(ms)) {
            tracker.sent(&change);
            shown.push((ms, change.snapshot[0].1, change.snapshot[1].1));
        }
    }
    assert_eq!(
        shown,
        [(0, 0.0076, 0.0), (132, 0.007_62, 0.0), (232, 0.02, 1.0)],
        "nothing at 165 ms, then both together"
    );
}

/// A module whose text lights are new starts a fresh hold, as each light
/// does, so it shows its reading at once, though its last values changed
/// less than 100 ms before. This covers a module whose lights read a new
/// source, as after undo restores it in another slot, and one that leaves
/// the list and comes back.
#[test]
fn a_module_back_with_new_text_lights_shows_its_reading_at_once() {
    let start = Instant::now();
    let (_app, lights) = lights_on_screen();
    let [old, new] = lights.levels;
    let fields = |source: &Entry| {
        [0, 1].map(|read| Entry {
            light: (old.light.0, TEXTS, read),
            readout: Some(three_decimals()),
            source: source.source,
            ..old
        })
    };
    let at = |ms| start + Duration::from_millis(ms);
    let shown = |change: Option<Change>| change.map(|c| (c.snapshot[0].1, c.snapshot[1].1));
    // A new source for the same lights.
    let mut tracker = Tracker::default();
    assert_eq!(shown(tracker.read(&fields(&old), &[1.0, 0.0], at(0))), Some((1.0, 0.0)));
    assert_eq!(
        shown(tracker.read(&fields(&new), &[2.0, 1.0], at(33))),
        Some((2.0, 1.0))
    );
    // The module leaves the list and comes back.
    let mut tracker = Tracker::default();
    assert_eq!(shown(tracker.read(&fields(&old), &[1.0, 0.0], at(0))), Some((1.0, 0.0)));
    assert_eq!(tracker.read(&[], &[], at(33)), None);
    assert_eq!(
        shown(tracker.read(&fields(&old), &[2.0, 1.0], at(66))),
        Some((2.0, 1.0))
    );
}

/// Only a readout gets a readout range.
#[test]
fn only_a_readout_writes_its_value_as_text() {
    let d = &test_modules::READOUT;
    assert_eq!(
        readout(d, &Widget::readout(0, 0, 3, "count")).map(|r| r.max),
        Some(100.0)
    );
    assert_eq!(readout(d, &Widget::meter(0, 0, "cents")), None);
    assert_eq!(readout(d, &Widget::light(0, 0, "cents")), None);
}

/// Lights from a real engine, as `App::watched_lights` lists them: Clock
/// Divide's trigger light, and the level lights of two Memory modules.
struct TestLights {
    trigger: Entry,
    levels: [Entry; 2],
}

/// An app with a Clock Divide and two Memory modules on screen, and their
/// lights.
fn lights_on_screen() -> (crate::App, TestLights) {
    let mut app = crate::tests::app();
    let divide = app.session.controller.add_module(&logic::DIVIDE).unwrap();
    let first = app.session.controller.add_module(&logic::MEMORY).unwrap();
    let second = app.session.controller.add_module(&logic::MEMORY).unwrap();
    app.commit();
    app.set_visible_displays(crate::canvas::View::Canvas, vec![divide.0, first.0, second.0]);
    let on = app.watched_lights().expect("lights on screen");
    let find = |module: kudelma_core::ModuleId, kind: DisplayKind| {
        *on.lights
            .iter()
            .find(|entry| entry.light.0 == module.0 && entry.source.kind() == kind)
            .expect("the light")
    };
    let lights = TestLights {
        trigger: find(divide, DisplayKind::Trigger),
        levels: [find(first, DisplayKind::Level), find(second, DisplayKind::Level)],
    };
    (app, lights)
}

/// The value `change` shows for `light`.
fn shown(change: &Change, light: Light) -> f32 {
    change
        .snapshot
        .iter()
        .find(|(l, _)| *l == light)
        .map(|&(_, value)| value)
        .expect("the light is in the snapshot")
}

/// A trigger light that stays on the list while another leaves keeps its
/// fade: it goes on fading, and does not flash again (panels.md, Redraw, A
/// pan or zoom does not disturb a light).
#[test]
fn a_light_that_stays_keeps_its_fade() {
    let (_app, lights) = lights_on_screen();
    let (trigger, level) = (lights.trigger, lights.levels[0]);
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let first = tracker.read(&[trigger, level], &[0.0, 0.5], start).unwrap();
    tracker.sent(&first);
    let lit = tracker
        .read(&[trigger, level], &[1.0, 0.5], start + INTERVAL)
        .expect("a trigger lights it");
    assert_eq!(shown(&lit, trigger.light), 1.0);
    tracker.sent(&lit);
    // A pan: the level light leaves, the trigger light stays.
    let later = tracker
        .read(&[trigger], &[0.0], start + INTERVAL * 2)
        .expect("the fade goes on");
    let fading = shown(&later, trigger.light);
    assert!(
        fading > 0.0 && fading < 1.0,
        "still fading, not flashed again: {fading}"
    );
}

/// A light new to the list has no last step, so its first reading is sent,
/// even one the same as what the other lights show.
#[test]
fn a_new_lights_first_reading_is_sent() {
    let (_app, lights) = lights_on_screen();
    let [first, second] = lights.levels;
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let change = tracker.read(&[first], &[0.0], start).expect("the first reading");
    tracker.sent(&change);
    assert_eq!(tracker.read(&[first], &[0.0], start + INTERVAL), None, "nothing moved");
    let change = tracker
        .read(&[first, second], &[0.0, 0.0], start + INTERVAL * 2)
        .expect("a light came into view");
    assert_eq!(
        change.snapshot,
        Sent::from(vec![(first.light, 0.0), (second.light, 0.0)])
    );
}

/// A trigger light new to the list throws its first read away and starts
/// dark, though the latch held a trigger. It flashes at the next trigger.
#[test]
fn a_trigger_light_new_to_the_list_starts_dark() {
    let (_app, lights) = lights_on_screen();
    let trigger = lights.trigger;
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let change = tracker.read(&[trigger], &[1.0], start).expect("its first reading");
    assert_eq!(shown(&change, trigger.light), 0.0, "an old trigger shows nothing");
    tracker.sent(&change);
    assert_eq!(tracker.read(&[trigger], &[0.0], start + INTERVAL), None, "still dark");
    let change = tracker
        .read(&[trigger], &[1.0], start + INTERVAL * 2)
        .expect("a new trigger");
    assert_eq!(shown(&change, trigger.light), 1.0, "flashes at the next trigger");
}

/// A light that leaves the list is forgotten: back on it, its first reading
/// is sent again, and a trigger light starts dark again, mid-fade or not.
#[test]
fn a_light_that_leaves_is_forgotten() {
    let (_app, lights) = lights_on_screen();
    let (trigger, level) = (lights.trigger, lights.levels[0]);
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let both = [trigger, level];
    let change = tracker.read(&both, &[0.0, 0.5], start).unwrap();
    tracker.sent(&change);
    let change = tracker.read(&both, &[1.0, 0.5], start + INTERVAL).unwrap();
    tracker.sent(&change);
    // Both leave mid-fade, and nothing is sent for lights not on screen.
    assert_eq!(tracker.read(&[], &[], start + INTERVAL * 2), None);
    let back = tracker
        .read(&both, &[1.0, 0.5], start + INTERVAL * 3)
        .expect("both are new again");
    assert_eq!(shown(&back, trigger.light), 0.0, "the trigger light starts dark");
    assert_eq!(shown(&back, level.light), 0.5, "the level light is sent again");
}

/// A light whose display source changed while it stayed on the list starts
/// again: its first reading from the new source is sent.
#[test]
fn a_light_whose_source_changes_starts_again() {
    let (_app, lights) = lights_on_screen();
    let [first, second] = lights.levels;
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let change = tracker.read(&[first], &[0.5], start).unwrap();
    tracker.sent(&change);
    let moved = Entry {
        source: second.source,
        ..first
    };
    assert!(
        tracker.read(&[moved], &[0.5], start + INTERVAL).is_some(),
        "a new source counts as a new light"
    );
}

/// `--frames` reads every light once with no thread, and keeps the latch:
/// a trigger that fired during the run shows lit (panels.md, Redraw).
#[test]
fn the_frames_read_shows_a_fired_trigger_lit() {
    let mut app = crate::tests::app();
    let gate = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.session
        .controller
        .set(gate, param!(math::CONSTANT, "value"), 1.0)
        .unwrap();
    let divide = app.session.controller.add_module(&logic::DIVIDE).unwrap();
    app.session
        .controller
        .set(divide, param!(logic::DIVIDE, "division"), 1.0)
        .unwrap();
    app.session
        .controller
        .connect_ports(
            gate,
            output!(math::CONSTANT, "out"),
            divide,
            input!(logic::DIVIDE, "clock"),
        )
        .unwrap();
    app.commit();
    let d = app.session.controller.graph().node(divide).unwrap().descriptor;
    let light = d.panel.widgets.iter().position(|w| w.binds("fired")).unwrap();
    // The constant's rise is one trigger in the first frame.
    app.run_engine(4_800);
    assert_eq!(app.session.lights.get(&(divide.0, light, 0)), Some(&1.0));
}

/// A trigger light panned away mid-fade is dark when it comes back, before
/// the thread's first reading, so the pan's own frame does not draw it lit.
/// A level light keeps its last value.
#[test]
fn a_trigger_light_panned_away_comes_back_dark() {
    let mut ui = crate::ui_test::Ui::open("sine.ron");
    let (trigger, level) = {
        let app = ui.app_mut();
        let divide = app.session.controller.add_module(&logic::DIVIDE).unwrap().0;
        let env = app.session.controller.add_module(&logic::MEMORY).unwrap().0;
        app.session.positions.insert(divide, (600.0, 0.0));
        app.session.positions.insert(env, (600.0, 200.0));
        app.commit();
        let widget = |id: u32, name: &str| {
            let d = app
                .session
                .controller
                .graph()
                .node(kudelma_core::ModuleId(id))
                .unwrap()
                .descriptor;
            d.panel.widgets.iter().position(|w| w.binds(name)).unwrap()
        };
        ((divide, widget(divide, "fired"), 0), (env, widget(env, "state"), 0))
    };
    ui.redraw();
    let show = |ui: &mut crate::ui_test::Ui, ids: Vec<u32>| {
        let _ = ui
            .app_mut()
            .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
                ids,
            )));
    };
    show(&mut ui, vec![trigger.0, level.0]);
    // Mid-fade, as the thread sends it.
    let _ = ui
        .app_mut()
        .send(crate::Message::Lights(vec![(trigger, 0.6), (level, 0.8)].into()));
    show(&mut ui, Vec::new());
    show(&mut ui, vec![trigger.0, level.0]);
    ui.redraw();
    let drawn = |ui: &crate::ui_test::Ui, (module, widget, _): Light| {
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == module).expect("a tile");
        tile.widgets[widget].position
    };
    assert_eq!(drawn(&ui, trigger), 0.0, "the trigger light comes back dark");
    assert_eq!(drawn(&ui, level), 0.8, "the level light keeps its value");
}

/// A reading that was still in the queue when its trigger light left the
/// screen does not light it again: the app ignores it, and the light comes
/// back dark (panels.md, Redraw).
#[test]
fn a_late_reading_for_a_trigger_light_that_left_is_ignored() {
    let mut ui = crate::ui_test::Ui::open("sine.ron");
    let trigger = {
        let app = ui.app_mut();
        let divide = app.session.controller.add_module(&logic::DIVIDE).unwrap().0;
        app.session.positions.insert(divide, (600.0, 0.0));
        app.commit();
        let d = app
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(divide))
            .unwrap()
            .descriptor;
        (
            divide,
            d.panel.widgets.iter().position(|w| w.binds("fired")).unwrap(),
            0,
        )
    };
    ui.redraw();
    let show = |ui: &mut crate::ui_test::Ui, ids: Vec<u32>| {
        let _ = ui
            .app_mut()
            .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
                ids,
            )));
    };
    show(&mut ui, vec![trigger.0]);
    show(&mut ui, Vec::new());
    // Sent before the light left, and delivered after.
    let _ = ui.app_mut().send(crate::Message::Lights(vec![(trigger, 0.6)].into()));
    let position = |ui: &crate::ui_test::Ui| {
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == trigger.0).expect("a tile");
        tile.widgets[trigger.1].position
    };
    // Off screen, the snapshot and the accessibility tree still read the
    // light, so the late reading must not reach it there either.
    assert_eq!(position(&ui), 0.0, "the late reading is ignored off screen");
    show(&mut ui, vec![trigger.0]);
    ui.redraw();
    assert_eq!(position(&ui), 0.0, "the light comes back dark");
}

/// A change that reaches the app after its light left the list does not
/// bring the light back: the light stays forgotten, so when it returns its
/// first reading is sent again, as for any light new to the list.
#[test]
fn a_late_change_for_a_light_that_left_keeps_it_forgotten() {
    let (_app, lights) = lights_on_screen();
    let level = lights.levels[0];
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let late = tracker.read(&[level], &[0.5], start).expect("its first reading");
    assert_eq!(tracker.read(&[], &[], start + INTERVAL), None, "it left");
    tracker.sent(&late);
    let back = tracker
        .read(&[level], &[0.5], start + INTERVAL * 2)
        .expect("new again, so its reading is sent");
    assert_eq!(shown(&back, level.light), 0.5);
}

/// `entry` with reduced motion on.
fn reduced(entry: Entry) -> Entry {
    Entry { reduced: true, ..entry }
}

/// The times, in ms from the start, at which `light`'s value changed when
/// `readings` were read every 33 ms, each sent as soon as read.
fn changes(list: &[Entry], light: Light, readings: impl Fn(u32) -> Vec<f32>, frames: u32) -> Vec<(u64, f32)> {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let mut shown_value = f32::NAN;
    let mut times = Vec::new();
    for frame in 0..frames {
        let ms = u64::from(frame) * 33;
        if let Some(change) = tracker.read(list, &readings(frame), start + Duration::from_millis(ms)) {
            tracker.sent(&change);
            let value = shown(&change, light);
            if value.to_bits() != shown_value.to_bits() {
                shown_value = value;
                times.push((ms, value));
            }
        }
    }
    times
}

/// With reduced motion on, a trigger light is lit at full when it fires and
/// dark 250 ms later, with no fade between, at any tempo; a fire within the
/// hold keeps it lit (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_a_trigger_light_holds_250_ms_with_no_fade() {
    let (_app, lights) = lights_on_screen();
    let trigger = reduced(lights.trigger);
    // The first read of a light new to the list is thrown away, then one
    // fire at 33 ms.
    let once = changes(
        &[trigger],
        trigger.light,
        |frame| vec![if frame == 1 { 1.0 } else { 0.0 }],
        30,
    );
    assert_eq!(
        once,
        vec![(0, 0.0), (33, 1.0), (297, 0.0)],
        "lit, then dark after 250 ms"
    );
    // Fires every 200 ms, faster than the hold: it stays lit throughout.
    let often = changes(
        &[trigger],
        trigger.light,
        |frame| vec![if frame % 6 == 1 { 1.0 } else { 0.0 }],
        30,
    );
    assert_eq!(often, vec![(0, 0.0), (33, 1.0)], "a fire within the hold keeps it lit");
}

/// With reduced motion on, a light drawn at its brightness steps every
/// 250 ms, showing its value at each boundary, under a percussive envelope
/// retriggered at 8 Hz (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_a_brightness_light_steps_every_250_ms() {
    let (_app, lights) = lights_on_screen();
    let level = reduced(lights.levels[0]);
    // Attack 0, decay 50 ms, retriggered every 125 ms.
    let envelope = |frame: u32| {
        let t = (frame as f32 * 0.033) % 0.125;
        vec![(-t / 0.05).exp()]
    };
    let times = changes(&[level], level.light, envelope, 60);
    assert!(times.len() <= 9, "at most four changes a second: {times:?}");
    for (ms, _) in &times {
        assert!(ms % 250 < 33, "a change only on the first read of a step, at {ms} ms");
    }
    // Full motion follows every read.
    let full = changes(&[lights.levels[0]], level.light, envelope, 60);
    assert!(full.len() > 30, "full motion moves with the envelope: {}", full.len());
}

/// With reduced motion on, a light whose display names its values is drawn
/// at its brightness, so it steps every 250 ms too: a gate that goes from Off
/// to On and back within one step never shows.
#[test]
fn with_reduced_motion_a_named_light_steps_every_250_ms() {
    const NAMES: &[&str] = &["Lane is empty", "Waiting for play", "Off", "On"];
    let (_app, lights) = lights_on_screen();
    let named = Entry {
        range: Some(DisplayRange {
            min: -2.0,
            max: 1.0,
            unit: "",
            format: DisplayFormat::Choices(NAMES),
        }),
        ..lights.levels[0]
    };
    // On from 99 ms to 165 ms, then Off.
    let blink = |frame: u32| vec![if (3..5).contains(&frame) { 1.0 } else { 0.0 }];
    let times = changes(&[reduced(named)], named.light, blink, 20);
    assert_eq!(times, vec![(0, 0.0)], "the blink falls inside one step");
    // Full motion shows it.
    let full = changes(&[named], named.light, blink, 20);
    assert_eq!(full, vec![(0, 0.0), (99, 1.0), (165, 0.0)]);
}

/// A meter keeps its ballistics with reduced motion on: its bar follows the
/// level, which is information, not decoration.
#[test]
fn with_reduced_motion_a_meter_keeps_its_ballistics() {
    let (_app, lights) = lights_on_screen();
    let meter = reduced(Entry {
        range: Some(whole_numbers()),
        ..lights.levels[0]
    });
    let ramp = |frame: u32| vec![frame as f32 * 3.0];
    let times = changes(&[meter], meter.light, ramp, 30);
    assert_eq!(times.len(), 30, "every read shows");
}

/// With reduced motion on, a face's read sends the range of the last
/// second's readings, which changes only when a quarter second ends; the
/// ring takes every read, before the readout hold (module-faces.md, The
/// band).
#[test]
fn with_reduced_motion_a_faces_read_sends_its_last_seconds_range() {
    let mut app = crate::tests::app();
    let svf = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    app.set_visible_displays(crate::canvas::View::Canvas, vec![svf.0]);
    let on = app.watched_lights().expect("the face's read");
    let face = on
        .lights
        .iter()
        .find(|entry| entry.face)
        .copied()
        .expect("a face's read");
    let face = reduced(face);
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let mut ranges = Vec::new();
    for frame in 0..60_u32 {
        let ms = u64::from(frame) * 33;
        let hz = 1000.0 + 600.0 * (std::f32::consts::TAU * 8.0 * frame as f32 * 0.033).sin();
        if let Some(change) = tracker.read(&[face], &[hz], start + Duration::from_millis(ms)) {
            tracker.sent(&change);
            if let Some(&(_, range)) = change.snapshot.ranges.first()
                && ranges.last().is_none_or(|(_, last)| *last != range)
            {
                ranges.push((ms, range));
            }
        }
    }
    assert!(ranges.len() <= 9, "at most four changes a second: {ranges:?}");
    for (ms, _) in &ranges[1..] {
        assert!(ms % 250 < 33, "a change only as a quarter ends, at {ms} ms");
    }
    let [low, high] = ranges.last().expect("a range").1;
    assert!(low < 450.0 && high > 1550.0, "the sweep: {low} to {high}");
}

/// Reduced motion turned off forgets a face's last second on the light
/// thread, so turned on again it starts a fresh one: no old sweep shows.
#[test]
fn full_motion_forgets_a_faces_last_second() {
    let mut app = crate::tests::app();
    let svf = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    app.set_visible_displays(crate::canvas::View::Canvas, vec![svf.0]);
    let face = app
        .watched_lights()
        .expect("the face's read")
        .lights
        .into_iter()
        .find(|entry| entry.face)
        .expect("a face's read");
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let at = |ms: u64| start + Duration::from_millis(ms);
    tracker.read(&[reduced(face)], &[500.0], at(0));
    tracker.read(&[reduced(face)], &[2000.0], at(100));
    tracker.read(&[face], &[700.0], at(200));
    let change = tracker
        .read(&[reduced(face)], &[700.0], at(300))
        .expect("a fresh range");
    assert_eq!(change.snapshot.ranges, vec![(face.light, [700.0, 700.0])]);
}

/// A Gate Shaper's gate light, watched on screen, and the app that holds it.
fn gate_light_on_screen() -> (crate::App, Entry) {
    let mut app = crate::tests::app();
    let shaper = app
        .session
        .controller
        .add_module(&kudelma_modules::gate::SHAPER)
        .unwrap();
    app.commit();
    app.set_visible_displays(crate::canvas::View::Canvas, vec![shaper.0]);
    let on = app.watched_lights().expect("lights on screen");
    let gate = *on
        .lights
        .iter()
        .find(|entry| entry.light.0 == shaper.0 && entry.source.kind() == DisplayKind::Gate)
        .expect("the gate light");
    (app, gate)
}

/// A gate light is full while the gate is high and, once it is low, fades
/// as a trigger light does, one level under full so its value says "low".
/// A gate high again during the fade is full at once, and once the fade
/// ends nothing more is sent, so an idle patch draws no frames
/// (module-faces.md, A lamp beside one jack).
#[test]
fn a_gate_light_is_full_while_high_then_fades() {
    let (_app, gate) = gate_light_on_screen();
    let start = Instant::now();
    let at = |tick: u32| start + INTERVAL * tick;
    let mut tracker = Tracker::default();
    let mut read = |tick: u32, reading: f32| {
        let change = tracker.read(&[gate], &[reading], at(tick));
        if let Some(change) = &change {
            tracker.sent(change);
        }
        change.map(|change| shown(&change, gate.light))
    };
    assert_eq!(read(0, 1.0), Some(0.0), "a new gate light starts dark");
    assert_eq!(read(1, 1.0), Some(1.0), "full while high");
    assert_eq!(read(2, 1.0), None, "still full");
    let low = read(3, 0.0).expect("the fade begins at once");
    assert!(low > 0.0 && low <= GATE_LOW_TOP, "fading, and under full: {low}");
    assert_eq!(read(4, 1.0), Some(1.0), "high again during the fade is full at once");
    let fading: Vec<_> = (5..20).map(|tick| read(tick, 0.0)).collect();
    let last_sent = fading.iter().rposition(Option::is_some).expect("the fade is sent");
    assert_eq!(fading[last_sent], Some(0.0), "the fade ends dark");
    assert!(
        INTERVAL * (last_sent as u32 + 1) <= FADE + INTERVAL * 2,
        "dark within the trigger fade"
    );
    assert!(
        fading[last_sent + 1..].iter().all(Option::is_none),
        "no frames once dark"
    );
}

/// With reduced motion a gate light holds full for the trigger's hold once
/// low, with no fade, and its value is still one level under full.
#[test]
fn a_gate_light_holds_under_reduced_motion() {
    let (_app, mut gate) = gate_light_on_screen();
    gate.reduced = true;
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let mut read = |at: Instant, reading: f32| {
        let change = tracker.read(&[gate], &[reading], at);
        if let Some(change) = &change {
            tracker.sent(change);
        }
        change.map(|change| shown(&change, gate.light))
    };
    read(start, 0.0);
    assert_eq!(read(start + INTERVAL, 1.0), Some(1.0));
    assert_eq!(read(start + INTERVAL * 2, 0.0), Some(GATE_LOW_TOP), "held, but low");
    assert_eq!(
        read(start + INTERVAL + STEP + INTERVAL, 0.0),
        Some(0.0),
        "dark after the hold"
    );
}

/// The two sides of a Gate light's value agree: the value the watcher makes
/// while the gate is high reads "on", the one it makes while the gate is low
/// and the light still draws full reads "off", and the two draw at most one
/// level apart. Fails if the fade, the cap, or `gate_is_on` changes alone.
#[test]
fn a_gate_lights_value_says_whether_the_gate_is_high() {
    let (_app, gate) = gate_light_on_screen();
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let first = tracker.read(&[gate], &[0.0], start).expect("its first reading");
    tracker.sent(&first);
    let high = tracker.read(&[gate], &[1.0], start + INTERVAL).expect("high");
    tracker.sent(&high);
    let high = shown(&high, gate.light);
    // Low at the same instant, so the fade has not begun and only the cap
    // keeps the value under full.
    let low = tracker.read(&[gate], &[0.0], start + INTERVAL);
    let low = shown(&low.expect("low"), gate.light);
    assert!(gate_is_on(high), "high reads on: {high}");
    assert!(!gate_is_on(low), "low reads off, though still bright: {low}");
    assert!(level(high) - level(low) <= 1, "a low gate still draws full at first");
}

/// Key State's spoken line reads its Held and Any gates as levels, whether
/// each was high in the last block published, so it says "held" while a key
/// is down; its lamps read the same gates through the latch (telemetry.md,
/// Gate values, rule 5).
#[test]
fn a_spoken_line_reads_a_gate_as_it_is_now() {
    let mut app = crate::tests::app();
    let keys = app
        .session
        .controller
        .add_module(&kudelma_modules::midi::KEY_STATE)
        .unwrap();
    app.commit();
    app.set_visible_displays(crate::canvas::View::Canvas, vec![keys.0]);
    let on = app.watched_lights().expect("lights on screen");
    let held = kudelma_core::display_index!(kudelma_modules::midi::KEY_STATE, "held");
    let kinds = |widget_is_text: bool| -> Vec<DisplayKind> {
        on.lights
            .iter()
            .filter(|e| e.light.0 == keys.0 && (e.light.1 == TEXTS) == widget_is_text && e.light.2 == held)
            .map(|e| e.source.kind())
            .collect()
    };
    assert_eq!(kinds(true), [DisplayKind::Level], "the text reads Held as it is now");
    assert!(kinds(false).contains(&DisplayKind::Gate), "the lamp reads Held's latch");
}
