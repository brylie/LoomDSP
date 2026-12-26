use super::*;
use crate::faces::tests::one;
use kudelma_canvas::Lift;
use kudelma_modules::env::ENVELOPE;

/// An Envelope's node with its defaults, and then `params` set.
fn node(params: &[(&str, f32)]) -> Node {
    let (controller, id) = one(&ENVELOPE);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        let index = ENVELOPE.param_index(name).unwrap();
        node.params[index] = value;
    }
    node
}

/// The Envelope's face.
fn face() -> &'static FaceSpec {
    ENVELOPE.panel.widgets.iter().find_map(|w| w.face_spec()).unwrap()
}

/// The line says the settings the mode shows, in shape order, and leaves
/// out a delay and a hold of 0.
#[test]
fn the_line_says_the_four_stages() {
    let value = value(&ENVELOPE, face(), &node(&[]), None);
    assert_eq!(
        value.line,
        "Envelope contour, ADSR mode. Attack 10.0 ms, decay 200 ms, sustain 0.70, release 300 ms."
    );
    let held = value_words_of(&node(&[("hold", 0.05)]));
    assert!(held.contains("hold 50.0 ms"), "{held}");
}

/// The line of `node`.
fn value_words_of(node: &Node) -> String {
    value(&ENVELOPE, face(), node, None).line
}

/// A handle stands on each corner: the attack's at the peak, the sustain's
/// at its level, and the release's at the end of the axis.
#[test]
fn the_handles_stand_on_the_corners() {
    let value = value(&ENVELOPE, face(), &node(&[]), None);
    let [delay, attack, _hold, decay, sustain, release] = value.handles[..] else {
        panic!("six handles");
    };
    assert_eq!((delay.x, delay.y), (0.0, 0.0));
    assert_eq!(attack.y, 1.0);
    assert!((decay.y - 0.7).abs() < 1e-6);
    assert!((sustain.y - 0.7).abs() < 1e-6);
    assert!(sustain.x > decay.x);
    assert!((release.x - 1.0).abs() < 1e-6);
}

/// AR hides the hold, the decay, and the sustain, as their boxes hide.
#[test]
fn a_mode_hides_its_handles() {
    let value = value(&ENVELOPE, face(), &node(&[("mode", 2.0)]), None);
    let shown: Vec<bool> = value.handles.iter().map(|h| h.shown).collect();
    assert_eq!(shown, [true, true, false, false, false, true]);
}

/// A held axis keeps the attack's corner where the drag began: a longer
/// attack under it moves the corner right, where afresh it would rescale.
#[test]
fn a_held_axis_keeps_the_scale() {
    let before = value(&ENVELOPE, face(), &node(&[]), None);
    let seconds = (match face().draws {
        FaceDraw::Contour(draw) => draw.contour,
        _ => unreachable!(),
    })(&node(&[]).params)
    .seconds();
    let longer = node(&[("attack", 0.1)]);
    let held = value(&ENVELOPE, face(), &longer, Some(seconds));
    let afresh = value(&ENVELOPE, face(), &longer, None);
    assert!(held.handles[1].x > before.handles[1].x);
    assert!(
        held.handles[1].x > afresh.handles[1].x,
        "the held axis does not shrink the others"
    );
}

/// The live words name each playing voice by number and stage, one voice
/// as "Voice 1: decay.", and nothing at idle (module-faces.md, One voice).
#[test]
fn the_live_words_name_each_voice_and_stage() {
    assert_eq!(live_words(&[(0, ContourPart::Decay)]), ["Voice 1: decay."]);
    assert_eq!(live_words(&[(2, ContourPart::Release)]), ["Voice 3: release."]);
    let three = [
        (0, ContourPart::Decay),
        (1, ContourPart::Sustain),
        (2, ContourPart::Release),
    ];
    assert_eq!(live_words(&three), ["3 voices: 1 decay, 2 sustain, 3 release."]);
    assert!(live_words(&[]).is_empty());
}

/// Readings for the Envelope's face, module 1 widget `widget`: `count`
/// voices, the voice at each index of `places` at that place.
fn voice_readings(widget: usize, count: usize, places: &[(usize, f32)]) -> FaceReadings {
    let mut readings = FaceReadings::default();
    readings
        .reads
        .insert((1, widget, VOICE_READS + MAX_VOICE_VALUES), count as f32);
    for voice in 0..count {
        let place = places.iter().find(|(v, _)| *v == voice).map_or(0.0, |&(_, p)| p);
        readings.reads.insert((1, widget, VOICE_READS + voice), place);
    }
    readings
}

/// The face's widget index on the Envelope's panel.
fn widget() -> usize {
    ENVELOPE
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap()
}

/// Idle voices draw no dot and are not counted past the eighth: twelve
/// voices at rest show nothing, not "+4" (module-faces.md, One voice).
#[test]
fn idle_voices_have_no_dots() {
    let readings = voice_readings(widget(), 12, &[]);
    let (live, stages) = live(ModuleId(1), widget(), face(), &node(&[]), &readings, None);
    assert!(live.every_voice);
    assert!(!live.any());
    assert_eq!(live.more, 0);
    assert!(stages.is_empty());
}

/// Voices that play past the eighth still take the first dots, in voice
/// order, and the line names them by their own numbers.
#[test]
fn late_voices_take_the_first_dots() {
    let readings = voice_readings(widget(), 12, &[(8, 2.5), (9, 4.5), (10, 6.5)]);
    let (live, stages) = live(ModuleId(1), widget(), face(), &node(&[]), &readings, None);
    assert_eq!(live.dots.iter().flatten().count(), 3);
    assert!(live.dots[..3].iter().all(Option::is_some));
    assert_eq!(live.more, 0);
    assert_eq!(live_words(&stages), ["3 voices: 9 attack, 10 decay, 11 release."]);
}

/// Twelve playing voices: eight dots, and "+4" for the rest.
#[test]
fn past_eight_playing_voices_the_rest_are_counted() {
    let places: Vec<(usize, f32)> = (0..12).map(|voice| (voice, 5.5)).collect();
    let readings = voice_readings(widget(), 12, &places);
    let (live, stages) = live(ModuleId(1), widget(), face(), &node(&[]), &readings, None);
    assert!(live.dots.iter().all(Option::is_some));
    assert_eq!(live.more, 4);
    assert_eq!(stages.len(), 12);
}

/// Before any voice values come, the face shows voice 1 from its own read.
#[test]
fn without_voice_values_the_face_shows_voice_1() {
    let mut readings = FaceReadings::default();
    let read = face().reads.iter().position(|r| *r == "place").unwrap();
    readings.reads.insert((1, widget(), read), 4.5);
    let (live, stages) = live(ModuleId(1), widget(), face(), &node(&[]), &readings, None);
    assert!(!live.every_voice);
    assert!(live.dots[0].is_some());
    assert_eq!(live_words(&stages), ["Voice 1: decay."]);
}

/// A stage of no length gives way: its corner is its neighbour's, so a press
/// there takes the stage that has length. At the defaults that is the delay
/// and the hold, whose dot hangs under the peak (module-faces.md, Handles that
/// meet).
#[test]
fn a_stage_of_no_length_gives_way() {
    let at = |params: &[(&str, f32)]| value(&ENVELOPE, face(), &node(params), None);
    let defaults = at(&[]);
    assert_eq!(defaults.yields, [0, 2], "the delay and the hold");
    let (peak, hold) = (defaults.handles[1], defaults.handles[2]);
    assert_eq!([hold.x, hold.y], [peak.x, peak.y], "the hold ends at the peak");
    assert_eq!([peak.lifted, hold.lifted], [None, Some(Lift::Below)]);
    assert_eq!(at(&[("hold", 0.05), ("delay", 0.1)]).yields, [0; 0]);
}

/// Each stage whose corner would touch an earlier one hangs under it, and one
/// with room stands on its corner; the sustain's bar never leaves its place
/// (module-faces.md, Handles that meet).
#[test]
fn a_later_stage_hangs_under_the_corner_it_shares() {
    let lifts = |params: &[(&str, f32)]| {
        let value = value(&ENVELOPE, face(), &node(params), None);
        value.handles.iter().map(|handle| handle.lifted).collect::<Vec<_>>()
    };
    let (once, twice) = (Some(Lift::Below), Some(Lift::BelowTwice));
    let hold = ("hold", 0.2);
    let short = ("decay", 0.0005);
    let full = ("sustain", 1.0);
    assert_eq!(lifts(&[hold]), [None; 6], "each corner has room");
    assert_eq!(
        lifts(&[hold, short, full]),
        [None, None, None, once, None, None],
        "decay under hold"
    );
    assert_eq!(
        lifts(&[short, full]),
        [None, None, once, twice, None, None],
        "three on the peak"
    );
}
