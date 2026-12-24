use super::*;

#[test]
fn a_line_is_key_value_pairs() {
    let w = Window {
        frames: 120,
        elapsed: Duration::from_secs(1),
        totals: RenderCounts {
            frames: 600,
            scene_builds: 1,
            control_builds: 2,
            scene_uploads: 1,
            control_uploads: 2,
            overlay_uploads: 0,
            trace_builds: 3,
            trace_uploads: 3,
            data_builds: 1,
            data_uploads: 1,
            text_uploads: 4,
            glyph_rasters: 50,
            glyph_skips: 0,
            face_draws: 30,
            face_skips: 2,
        },
        worst: Duration::from_millis(9),
        causes: FrameCauses([2, 70, 1, 5, 0, 3, 0, 44, 8, 1, 0]),
        cpu: 4.1,
        panel_builds: 7,
        face_budget: (Duration::from_nanos(950), 1),
    };
    assert_eq!(
        line(&w),
        "fps=120.0 avg_ms=8.33 worst_ms=9.00 frames=600 panel_builds=7 scene_builds=1 control_builds=2 \
             scene_uploads=1 control_uploads=2 overlay_uploads=0 trace_uploads=3 \
             text_uploads=4 glyph_rasters=50 glyph_skips=0 face_draws=30 face_skips=2 face_unit_ns=950 faces_simplified=1 \
             causes=tick:2,live:70,meters:1,lights:5,control:0,input:3,redraw:0,forced:44,audio:8,lifecycle:1,other:0 cpu=4.1"
    );
}

#[test]
fn an_idle_line_has_no_frames() {
    let w = Window {
        frames: 0,
        elapsed: Duration::from_secs(1),
        totals: RenderCounts::default(),
        worst: Duration::ZERO,
        causes: FrameCauses::default(),
        cpu: 0.0,
        panel_builds: 0,
        face_budget: (Duration::ZERO, 0),
    };
    assert!(line(&w).starts_with("fps=0.0 avg_ms=0.00 worst_ms=0.00 frames=0 "));
}

#[test]
fn bench_seconds_must_be_a_usable_duration() {
    assert_eq!(seconds("10"), Ok(10.0));
    assert_eq!(seconds("0.5"), Ok(0.5));
    for bad in ["inf", "NaN", "-1", "1e30", "ten"] {
        assert!(seconds(bad).is_err(), "{bad}");
    }
}

#[test]
fn report_only_with_a_flag() {
    assert!(Options::default().reporter().is_none());
    let idle = Options {
        measure_idle: true,
        ..Default::default()
    };
    assert!(idle.reporter().is_some());
    assert!(!idle.redraws());
}

/// A measured run reports a settled interval and then ends on time.
#[test]
fn measured_run_reports_and_finishes() {
    let reporter = Reporter {
        seconds: Some(Duration::from_millis(2_100)),
        tree: true,
    };
    let started = Instant::now();
    let updates = crate::watcher::run_for_test(1, move |outlet| run(&reporter, outlet));
    assert_eq!(updates.recv_timeout(Duration::from_secs(5)), Some(()));
    assert!(started.elapsed() >= Duration::from_secs(2));
}

/// A zero wall interval has no CPU percentage; later CPU time is a
/// percentage of one core.
#[test]
fn cpu_percent_uses_the_report_interval() {
    assert_eq!(
        cpu_percent(Duration::ZERO, Duration::from_millis(1), Duration::ZERO),
        0.0
    );
    assert_eq!(
        cpu_percent(
            Duration::from_millis(10),
            Duration::from_millis(60),
            Duration::from_millis(100)
        ),
        50.0
    );
}

/// `--measure-tree` adds the tree's build count to a line, and without it
/// a line is unchanged, so scripts that read the report keep working.
#[test]
fn the_tree_counts_come_only_with_their_flag() {
    assert_eq!(tree_part(false), "");
    let part = tree_part(true);
    assert!(part.starts_with(" tree_builds="), "{part}");
    let options = Options {
        measure_idle: true,
        measure_tree: true,
        ..Options::default()
    };
    assert!(options.reporter().is_some_and(|reporter| reporter.tree));
}

/// Startup and audio status each have a named cause in an idle window.
#[test]
fn audio_and_startup_have_their_own_frame_causes() {
    use kudelma_canvas::stats::{FrameCause, requests_this_thread};
    let mut app = crate::tests::app();
    let audio = requests_this_thread(FrameCause::Audio);
    let lifecycle = requests_this_thread(FrameCause::Lifecycle);
    let other = requests_this_thread(FrameCause::Other);
    app.apply(crate::Message::StartWatching);
    app.apply(crate::Message::Audio(crate::audio_watch::Event::Stats {
        dropouts: 0,
        at: Instant::now(),
        peak: 0.1,
        max: 0.1,
        silenced: false,
        clipped: false,
    }));
    assert_eq!(requests_this_thread(FrameCause::Audio), audio + 1);
    assert_eq!(requests_this_thread(FrameCause::Lifecycle), lifecycle + 1);
    assert_eq!(requests_this_thread(FrameCause::Other), other);
}
