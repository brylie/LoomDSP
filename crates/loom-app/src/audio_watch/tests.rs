use super::*;

/// A stopped callback stream wakes the app without a UI timer, and a
/// new stream gets a distinct subscription identity.
#[test]
fn stream_reports_a_stopped_device() {
    use std::collections::hash_map::DefaultHasher;
    let watch = Watch {
        stats: Arc::new(CallbackStats::default()),
        engine: Arc::new(EngineStats::default()),
        generation: 0,
    };
    let hash = |watch: &Watch| {
        let mut hasher = DefaultHasher::new();
        watch.hash(&mut hasher);
        hasher.finish()
    };
    assert_eq!(hash(&watch), hash(&watch.clone()));
    assert_ne!(
        hash(&watch),
        hash(&Watch {
            stats: Arc::new(CallbackStats::default()),
            engine: watch.engine.clone(),
            generation: 0,
        })
    );
    let watched = watch.clone();
    let updates = crate::watcher::run_for_test(4, move |outlet| run(&watched, outlet));
    let first = updates.recv();
    assert!(matches!(first, Some((0, Event::Stalled { callbacks: 0, .. }))));
    let second = updates.recv();
    assert!(matches!(second, Some((0, Event::Stalled { callbacks: 0, .. }))));
}

fn stats(callbacks: u64, load: f64, overruns: u64) -> StatsSnapshot {
    StatsSnapshot {
        callbacks,
        last_load: load,
        max_load: load,
        overruns,
        ..StatsSnapshot::default()
    }
}

/// Steady callbacks at a steady load: nothing to send, so an idle
/// patch draws no frames (#90).
#[test]
fn steady_audio_sends_nothing_after_first_load_tick() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    for read in 1..=40u64 {
        let now = start + INTERVAL * read as u32;
        let events = watcher.read(&stats(read * 10, 0.02, 0), 0, now);
        assert_eq!(events.len(), usize::from(read == 2), "read {read}");
    }
}

/// A load change of one percent or more shows within two reads, once.
/// Less than half a percent shows the same text, so nothing is sent.
#[test]
fn a_load_change_is_sent_once() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    let mut sent = Vec::new();
    for read in 0..10u32 {
        let load = match read {
            0..2 => 0.02,
            2..4 => 0.021,
            _ => 0.05,
        };
        let now = start + INTERVAL * read;
        sent.extend(watcher.read(&stats(u64::from(read) + 1, load, 0), 0, now));
    }
    assert_eq!(
        sent,
        vec![
            Event::Stats {
                dropouts: 0,
                at: start + INTERVAL,
                peak: 0.02,
                max: 0.02,
                silenced: false,
                clipped: false,
            },
            Event::Stats {
                dropouts: 0,
                at: start + INTERVAL * 5,
                peak: 0.05,
                max: 0.05,
                silenced: false,
                clipped: false,
            },
        ]
    );
}

/// One callback spike colours its tick and leaves the ten-second max.
#[test]
fn callback_spike_is_visible_then_expires() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    let low = stats(1, 0.2, 0);
    let _ = watcher.read_peak(&low, 0.2, EngineRead::default(), start);
    let spike = watcher.read_peak(&low, 0.95, EngineRead::default(), start + INTERVAL);
    assert!(spike.iter().any(|event| matches!(
        event,
        Event::Stats {
            peak: 0.95,
            max: 0.95,
            ..
        }
    )));
    let mut expired = false;
    for read in 2..44 {
        let events = watcher.read_peak(&low, 0.2, EngineRead::default(), start + INTERVAL * read);
        expired |= events
            .iter()
            .any(|event| matches!(event, Event::Stats { max: 0.2, .. }));
    }
    assert!(expired, "the max should fall after ten seconds of quiet");
}

/// A dropout is sent, and so is the end of its alarm ten seconds later.
/// Nothing is sent in between.
#[test]
fn dropouts_and_the_end_of_their_alarm_are_sent() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    let mut sent = Vec::new();
    for read in 0..60u32 {
        let now = start + INTERVAL * read;
        let overruns = u64::from(read >= 4);
        for event in watcher.read(&stats(u64::from(read) + 1, 0.02, overruns), 0, now) {
            sent.push((read, event));
        }
    }
    let at = |read: u32| start + INTERVAL * read;
    assert_eq!(
        sent,
        vec![
            (
                1,
                Event::Stats {
                    dropouts: 0,
                    at: at(1),
                    peak: 0.02,
                    max: 0.02,
                    silenced: false,
                    clipped: false,
                }
            ),
            (
                4,
                Event::Stats {
                    dropouts: 1,
                    at: at(4),
                    peak: 0.02,
                    max: 0.02,
                    silenced: false,
                    clipped: false,
                }
            ),
            // Red for ten seconds from read 4: off at read 44.
            (
                44,
                Event::Stats {
                    dropouts: 1,
                    at: at(44),
                    peak: 0.02,
                    max: 0.02,
                    silenced: false,
                    clipped: false,
                }
            ),
        ]
    );
}

/// Callbacks that stop advancing are reported on every read, with the
/// time they last advanced, so the UI times the stall from there.
#[test]
fn a_stall_is_reported_with_the_last_advance() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    assert!(watcher.read(&stats(5, 0.02, 0), 0, start).is_empty());
    let later = start + INTERVAL;
    assert_eq!(
        watcher.read(&stats(5, 0.02, 0), 0, later),
        vec![
            Event::Stalled {
                callbacks: 5,
                advanced: start
            },
            Event::Stats {
                dropouts: 0,
                at: later,
                peak: 0.02,
                max: 0.02,
                silenced: false,
                clipped: false,
            },
        ]
    );
    let dead = StatsSnapshot {
        is_dead: true,
        ..stats(9, 0.02, 0)
    };
    assert!(matches!(
        watcher.read(&dead, 0, later + INTERVAL)[..],
        [Event::Stalled { callbacks: 9, .. }, ..]
    ));
}

/// A read with these output counts.
fn output(watcher: &mut Watcher, silenced: u64, clipped: u64, now: Instant) -> Vec<Event> {
    let engine = EngineRead {
        silenced,
        clipped,
        ..EngineRead::default()
    };
    watcher.read_peak(&stats(1, 0.02, 0), 0.02, engine, now)
}

/// The two flags in the events among `events`, if any.
fn flags(events: &[Event]) -> Option<(bool, bool)> {
    events.iter().rev().find_map(|event| match event {
        Event::Stats { silenced, clipped, .. } => Some((*silenced, *clipped)),
        Event::Stalled { .. } => None,
    })
}

/// A warning starts when its count grows and ends ten seconds after the last
/// growth. Nothing is sent in between, so an idle patch stays idle.
#[test]
fn an_output_warning_starts_and_ends_with_one_event_each() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    output(&mut watcher, 0, 0, start);
    let at = |seconds: u32| start + Duration::from_secs(u64::from(seconds));

    assert_eq!(flags(&output(&mut watcher, 7, 0, at(1))), Some((true, false)));
    assert_eq!(flags(&output(&mut watcher, 7, 0, at(5))), None, "no change");
    assert_eq!(flags(&output(&mut watcher, 7, 0, at(12))), Some((false, false)));

    assert_eq!(flags(&output(&mut watcher, 7, 3, at(13))), Some((false, true)));
}

/// Bad samples that keep coming keep the warning on past ten seconds. The
/// watcher owns the time, so no second clock can end it early.
#[test]
fn continuous_bad_samples_keep_the_warning_on() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    output(&mut watcher, 0, 0, start);
    let mut sent = Vec::new();
    for second in 1..=30u64 {
        let now = start + Duration::from_secs(second);
        sent.extend(output(&mut watcher, second * 100, 0, now));
    }
    assert_eq!(flags(&sent), Some((true, false)));
    let ended = sent
        .iter()
        .any(|event| matches!(event, Event::Stats { silenced: false, .. }));
    assert!(!ended, "the warning never ended: {sent:?}");
}

/// Each stream gets a new engine, so a count already there at the first read
/// is new. A brief fault before that read still shows, once.
#[test]
fn a_fault_before_the_first_read_shows() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    assert_eq!(flags(&output(&mut watcher, 500, 0, start)), Some((true, false)));
    let later = start + Duration::from_secs(1);
    // This read may carry the load's first tick, with the warning still on.
    assert_ne!(flags(&output(&mut watcher, 500, 0, later)), Some((false, false)));
    let end = start + Duration::from_secs(11);
    assert_eq!(flags(&output(&mut watcher, 500, 0, end)), Some((false, false)));
}

/// A first read with nothing to warn about sends nothing, as before: the UI
/// drew the bar when it started.
#[test]
fn a_clean_first_read_sends_nothing() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    assert_eq!(flags(&output(&mut watcher, 0, 0, start)), None);
}

/// A `Stats` event the UI was too busy to take is sent again by the next read,
/// and only that one. Without this, a dropped "warning ended" on an idle patch
/// would leave the warning on for good.
#[test]
fn a_dropped_event_is_sent_again() {
    let start = Instant::now();
    let mut watcher = Watcher::new(start);
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    output(&mut watcher, 0, 0, at(0));
    output(&mut watcher, 0, 0, at(1));
    assert_eq!(flags(&output(&mut watcher, 0, 0, at(2))), None, "settled");

    assert_eq!(flags(&output(&mut watcher, 7, 0, at(3))), Some((true, false)));
    watcher.stats_not_sent();
    assert_eq!(flags(&output(&mut watcher, 7, 0, at(4))), Some((true, false)), "again");
    assert_eq!(flags(&output(&mut watcher, 7, 0, at(5))), None, "once");
}
