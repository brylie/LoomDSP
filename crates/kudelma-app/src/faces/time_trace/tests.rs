use super::*;
use kudelma_modules::{level, logic};

/// The face's draw of a module's first time trace.
fn draw(d: &ModuleDescriptor) -> kudelma_core::TraceDraw {
    d.panel
        .widgets
        .iter()
        .find_map(|w| w.face_spec().and_then(|face| face.time_trace()))
        .expect("the module has a time trace")
}

/// Compare's words name A and the level, B plus Threshold, on the plot, and its gate under them.
#[test]
fn compare_names_its_inputs_and_its_gate() {
    let words = lines_words(&logic::COMPARE, draw(&logic::COMPARE).lines);
    assert_eq!(words, ["A and Level over the last 2 seconds.", "Gate under them."]);
}

/// Slew has no lane, so its words are one sentence.
#[test]
fn slew_names_its_input_and_output() {
    let words = lines_words(&level::SLEW, draw(&level::SLEW).lines);
    assert_eq!(words, ["In and Out over the last 2 seconds."]);
}

/// No lines say nothing, and a port not found reads by its name.
#[test]
fn no_lines_say_nothing_and_a_lost_port_reads_by_name() {
    assert!(lines_words(&logic::COMPARE, &[]).is_empty());
    let lost = [TraceLine::output("ghost")];
    assert_eq!(lines_words(&logic::COMPARE, &lost), ["ghost over the last 2 seconds."]);
}

/// Compare says A and B now, then whether its gate is high and how many
/// times it rose in the window.
#[test]
fn compare_says_its_values_and_its_gate() {
    let now = [
        LineNow {
            value: Some(0.5),
            peak: Some(0.5),
            rises: 0,
        },
        LineNow {
            value: Some(-0.25),
            peak: Some(0.25),
            rises: 0,
        },
        LineNow {
            value: Some(1.0),
            peak: Some(1.0),
            rises: 3,
        },
    ];
    let words = live_words(&logic::COMPARE, draw(&logic::COMPARE).lines, &now, &[]);
    assert_eq!(
        words,
        [
            "A 0.50, Level minus 0.25.",
            "Gate high, rose 3 times in the last 2 seconds."
        ]
    );
}

/// An audio line says its peak in the window, not a value that changes on
/// every sample; a line with no reading yet says nothing.
#[test]
fn audio_says_its_peak_and_an_empty_line_says_nothing() {
    let d = &kudelma_modules::math::MUL;
    let now = [
        LineNow {
            value: Some(-0.1),
            peak: Some(0.85),
            rises: 0,
        },
        LineNow::default(),
        LineNow {
            value: Some(0.2),
            peak: Some(0.34),
            rises: 0,
        },
    ];
    let words = live_words(d, draw(d).lines, &now, &[]);
    assert_eq!(words, ["A peak 0.85, Out peak 0.34."]);
}

/// A gate that rose once says "once".
#[test]
fn one_rise_says_once() {
    let d = &kudelma_modules::rand::SAMPLE_HOLD;
    let now = [
        LineNow::default(),
        LineNow::default(),
        LineNow {
            value: Some(0.0),
            peak: Some(1.0),
            rises: 1,
        },
    ];
    let words = live_words(d, draw(d).lines, &now, &[]);
    assert_eq!(words, ["Trigger low, rose once in the last 2 seconds."]);
}

/// A gate that never rose says so plainly, not "rose 0 times".
#[test]
fn no_rise_says_it_did_not_rise() {
    let now = [
        LineNow::default(),
        LineNow::default(),
        LineNow {
            value: Some(0.0),
            peak: Some(0.0),
            rises: 0,
        },
    ];
    let words = live_words(&logic::COMPARE, draw(&logic::COMPARE).lines, &now, &[]);
    assert_eq!(words, ["Gate low, did not rise in the last 2 seconds."]);
}

/// With a cable in B, Compare's level also says what Threshold adds to
/// B, so a listener hears both parts of the level.
#[test]
fn compares_level_says_what_threshold_adds_to_a_cable() {
    let now = [
        LineNow {
            value: Some(0.3),
            peak: Some(0.3),
            rises: 0,
        },
        LineNow {
            value: Some(0.8),
            peak: Some(0.8),
            rises: 0,
        },
        LineNow {
            value: Some(0.0),
            peak: Some(0.0),
            rises: 0,
        },
    ];
    let words = live_words(
        &logic::COMPARE,
        draw(&logic::COMPARE).lines,
        &now,
        &[None, Some(0.5), None],
    );
    assert_eq!(words[0], "A 0.30, Level 0.80, B plus Threshold 0.50.");
}
