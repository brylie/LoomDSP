//! MIDI Note follows the sustain pedal, controller 64 (polyphony.md, The
//! sustain pedal): a key let go while the pedal is down waits until the
//! pedal comes up, and 120, 121 and 123 end what they should.
use kudelma_core::signal::pitch;
use kudelma_core::{MidiEvent, MidiInputId, output, param};
use kudelma_modules::midi::NOTE_IN;
use kudelma_test::{Harness, Render};

/// Frames each render runs for.
const FRAMES: usize = 1024;

/// MIDI Note with `voices` voices, playing `events`, checked at every block
/// size (AGENTS.md hard rule 2).
fn play(voices: usize, events: impl IntoIterator<Item = MidiEvent>) -> Render {
    Harness::new(&NOTE_IN)
        .frames(FRAMES)
        .param(param!(NOTE_IN, "voices"), voices as f32)
        .midi(events)
        .check_block_sizes()
}

/// A pedal message on `channel` at `frame`.
fn pedal(frame: u32, channel: u8, value: u8) -> MidiEvent {
    MidiEvent::control_change(frame, channel, 64, value)
}

/// Voice `voice`'s gate.
fn gate(render: &Render, voice: usize) -> &[f32] {
    render.voice_output(output!(NOTE_IN, "gate"), voice, 0)
}

/// Whether any of `voices` voices has its gate high at `frame`.
fn any_high(render: &Render, voices: usize, frame: usize) -> bool {
    (0..voices).any(|voice| gate(render, voice)[frame] > 0.0)
}

/// A key let go while the pedal is down keeps its gate high until the
/// pedal comes up, and its gate falls on that frame.
#[test]
fn a_key_let_go_waits_until_the_pedal_comes_up() {
    let render = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 0, 60),
            pedal(300, 0, 0),
        ],
    );
    assert!(gate(&render, 0)[100..300].iter().all(|v| *v == 1.0), "the note waits");
    assert_eq!(gate(&render, 0)[300], 0.0, "it ends as the pedal comes up");
}

/// 63 puts the pedal up and 64 puts it down, as the MIDI 1.0 control
/// change table reads them, so a half-pedal value is one of the two.
#[test]
fn sixty_four_and_up_is_down() {
    for (value, waits) in [(63, false), (64, true), (0, false), (127, true)] {
        let render = play(
            4,
            [
                MidiEvent::note_on(10, 0, 60, 100),
                pedal(50, 0, value),
                MidiEvent::note_off(100, 0, 60),
            ],
        );
        assert_eq!(gate(&render, 0)[100] == 1.0, waits, "value {value}");
    }
}

/// Each channel has its own pedal: a pedal on channel 2 holds channel 2's
/// notes and not channel 1's.
#[test]
fn each_channel_has_its_own_pedal() {
    let render = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            MidiEvent::note_on(10, 1, 64, 100),
            pedal(50, 1, 127),
            MidiEvent::note_off(100, 0, 60),
            MidiEvent::note_off(100, 1, 64),
        ],
    );
    assert_eq!(gate(&render, 0)[100], 0.0, "channel 1 has no pedal down");
    assert_eq!(gate(&render, 1)[100], 1.0, "channel 2's pedal holds its note");
}

/// A pedal on another input does not hold this input's notes.
#[test]
fn each_input_has_its_own_pedal() {
    let render = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100).from_input(MidiInputId(1)),
            pedal(50, 0, 127).from_input(MidiInputId(2)),
            MidiEvent::note_off(100, 0, 60).from_input(MidiInputId(1)),
        ],
    );
    assert_eq!(gate(&render, 0)[100], 0.0);
}

/// A key played again while it waits starts its voice again, with no
/// second voice, and then waits again when it is let go.
#[test]
fn a_key_played_again_while_it_waits_retriggers_its_voice() {
    let render = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 0, 60),
            MidiEvent::note_on(200, 0, 60, 90),
            MidiEvent::note_off(300, 0, 60),
            pedal(400, 0, 0),
        ],
    );
    assert_eq!(
        &gate(&render, 0)[199..202],
        &[1.0, 0.0, 1.0],
        "the same voice starts again"
    );
    assert!(gate(&render, 1).iter().all(|v| *v == 0.0), "no second voice");
    assert!(gate(&render, 0)[300..400].iter().all(|v| *v == 1.0), "it waits again");
    assert_eq!(gate(&render, 0)[400], 0.0);
}

/// All Sound Off ends every note of its channel at once, the waiting ones
/// and the ones whose keys are down.
#[test]
fn all_sound_off_ends_every_note_of_its_channel() {
    let render = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            MidiEvent::note_on(10, 0, 64, 100),
            MidiEvent::note_on(10, 1, 67, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 0, 60),
            MidiEvent::control_change(200, 0, 120, 0),
        ],
    );
    assert_eq!(gate(&render, 0)[200], 0.0, "the waiting note ends");
    assert_eq!(gate(&render, 1)[200], 0.0, "the note whose key is down ends");
    assert_eq!(gate(&render, 2)[200], 1.0, "another channel's note plays on");
}

/// All Notes Off lets go of every key down on its channel: with the pedal
/// up the notes end, and with it down they wait, as for any note off.
#[test]
fn all_notes_off_lets_go_of_the_keys() {
    let up = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            MidiEvent::control_change(200, 0, 123, 0),
        ],
    );
    assert_eq!(gate(&up, 0)[200], 0.0, "with the pedal up the note ends");
    let down = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            pedal(50, 0, 127),
            MidiEvent::control_change(200, 0, 123, 0),
            pedal(300, 0, 0),
        ],
    );
    assert_eq!(gate(&down, 0)[200], 1.0, "with the pedal down it waits");
    assert_eq!(gate(&down, 0)[300], 0.0, "and ends as the pedal comes up");
}

/// Reset All Controllers puts its channel's pedal up, so the waiting notes
/// end.
#[test]
fn reset_all_controllers_lifts_the_pedal() {
    let render = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 0, 60),
            MidiEvent::control_change(200, 0, 121, 0),
        ],
    );
    assert_eq!(gate(&render, 0)[199], 1.0);
    assert_eq!(gate(&render, 0)[200], 0.0);
}

/// A run of 40 short keys with the pedal down, past the 16 keys MIDI Note
/// remembers: every key starts, and no gate stays high once the pedal
/// comes up. At 1 voice in Legato and Retrigger, at 4 in Oldest and
/// Quietest, and at 16 in Oldest.
#[test]
fn a_long_run_with_the_pedal_down_plays_every_key() {
    // The modes' places in MIDI Note's Mode list.
    let (oldest, quietest, legato, retrigger) = (0.0, 1.0, 2.0, 3.0);
    for (voices, mode) in [(1, legato), (1, retrigger), (4, oldest), (4, quietest), (16, oldest)] {
        let keys = (0..40u32).map(|k| (20 + k * 20, 40 + k as u8));
        let events = [pedal(5, 0, 127)]
            .into_iter()
            .chain(keys.clone().flat_map(|(frame, note)| {
                [
                    MidiEvent::note_on(frame, 0, note, 100),
                    MidiEvent::note_off(frame + 10, 0, note),
                ]
            }))
            .chain([pedal(900, 0, 0)]);
        let render = Harness::new(&NOTE_IN)
            .frames(FRAMES)
            .param(param!(NOTE_IN, "voices"), voices as f32)
            .param(param!(NOTE_IN, "mode"), mode)
            .midi(events)
            .check_block_sizes();
        for (frame, note) in keys {
            // A key that steals a voice, or retriggers one, drops its gate
            // for one frame first, so the key sounds from the next frame.
            let frame = frame as usize + 1;
            let starts = (0..voices).any(|voice| {
                gate(&render, voice)[frame] == 1.0
                    && render.voice_output(output!(NOTE_IN, "pitch"), voice, 0)[frame]
                        == pitch::from_midi_note(f32::from(note))
            });
            assert!(
                starts,
                "{voices} voices, mode {mode}: key {note} at frame {frame} sounds"
            );
        }
        assert!(
            !any_high(&render, voices, 900),
            "{voices} voices, mode {mode}: nothing stays high"
        );
    }
}

/// A waiting note that a new key steals no longer waits: the pedal coming
/// up does not end the note that took its voice.
#[test]
fn a_stolen_waiting_note_does_not_end_its_thief() {
    let render = play(
        2,
        [
            pedal(5, 0, 127),
            MidiEvent::note_on(10, 0, 60, 100),
            MidiEvent::note_off(20, 0, 60),
            MidiEvent::note_on(30, 0, 64, 100),
            // Oldest steals the waiting 60's voice for 67, whose key stays down.
            MidiEvent::note_on(40, 0, 67, 100),
            pedal(100, 0, 0),
        ],
    );
    let thief = (0..2)
        .find(|&voice| render.voice_output(output!(NOTE_IN, "pitch"), voice, 0)[50] == pitch::from_midi_note(67.0))
        .expect("67 sounds");
    assert_eq!(gate(&render, thief)[100], 1.0, "67's key is still down");
}

/// A waiting note still follows the channel's bend, and keeps the pressure
/// it had when its key was let go, as a lifted finger sends 0.
#[test]
fn a_waiting_note_follows_bend_and_keeps_its_pressure() {
    let render = play(
        4,
        [
            MidiEvent::note_on(10, 0, 60, 100),
            MidiEvent::channel_pressure(20, 0, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 0, 60),
            MidiEvent::channel_pressure(110, 0, 0),
            MidiEvent::pitch_bend(200, 0, 4096),
        ],
    );
    let pressure = render.voice_output(output!(NOTE_IN, "pressure"), 0, 0);
    assert_eq!(pressure[150], 100.0 / 127.0, "the pressure at the key's end stays");
    let pitch = render.voice_output(output!(NOTE_IN, "pitch"), 0, 0);
    assert!(pitch[250] > pitch[150], "the bend moves the waiting note");
}

/// In an MPE zone, the manager channel's pedal holds the member channels'
/// notes, and 120 on the manager channel ends them.
#[test]
fn a_manager_channel_acts_on_its_members() {
    let input = MidiInputId(1);
    let zone = [
        MidiEvent::control_change(0, 0, 101, 0),
        MidiEvent::control_change(0, 0, 100, 6),
        MidiEvent::control_change(0, 0, 6, 3),
    ];
    let held = play(
        4,
        zone.into_iter()
            .chain([
                MidiEvent::note_on(10, 1, 60, 100),
                pedal(50, 0, 127),
                MidiEvent::note_off(100, 1, 60),
            ])
            .map(|e| e.from_input(input)),
    );
    assert_eq!(gate(&held, 0)[100], 1.0, "the manager's pedal holds a member's note");
    let ended = play(
        4,
        zone.into_iter()
            .chain([
                MidiEvent::note_on(10, 1, 60, 100),
                MidiEvent::control_change(100, 0, 120, 0),
            ])
            .map(|e| e.from_input(input)),
    );
    assert_eq!(gate(&ended, 0)[100], 0.0, "120 on the manager ends a member's note");
}

/// With Sustain pedal off, MIDI Note ignores controller 64, as before the
/// setting.
#[test]
fn the_setting_off_ignores_the_pedal() {
    let render = Harness::new(&NOTE_IN)
        .frames(FRAMES)
        .param(param!(NOTE_IN, "voices"), 4.0)
        .param(param!(NOTE_IN, "sustain"), 0.0)
        .midi([
            MidiEvent::note_on(10, 0, 60, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 0, 60),
        ])
        .check_block_sizes();
    assert_eq!(gate(&render, 0)[100], 0.0);
}

/// Turning Sustain pedal off while notes wait ends them.
#[test]
fn turning_the_setting_off_ends_the_waiting_notes() {
    let render = Harness::new(&NOTE_IN)
        .frames(FRAMES)
        .param(param!(NOTE_IN, "voices"), 4.0)
        .param_at(300.0 / 48_000.0, param!(NOTE_IN, "sustain"), 0.0)
        .midi([
            MidiEvent::note_on(10, 0, 60, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 0, 60),
        ])
        .check_block_sizes();
    assert_eq!(gate(&render, 0)[290], 1.0, "the note waits while the setting is on");
    assert_eq!(gate(&render, 0)[310], 0.0, "it ends once the setting is off");
}

/// 123 and 121 on an MPE manager channel act on the member channels, as
/// the manager's pedal does.
#[test]
fn notes_off_and_reset_on_a_manager_channel_reach_its_members() {
    let input = MidiInputId(1);
    let zone = [
        MidiEvent::control_change(0, 0, 101, 0),
        MidiEvent::control_change(0, 0, 100, 6),
        MidiEvent::control_change(0, 0, 6, 3),
    ];
    let notes_off = play(
        4,
        zone.into_iter()
            .chain([
                MidiEvent::note_on(10, 1, 60, 100),
                MidiEvent::control_change(100, 0, 123, 0),
            ])
            .map(|e| e.from_input(input)),
    );
    assert_eq!(
        gate(&notes_off, 0)[100],
        0.0,
        "123 on the manager lets go of a member's key"
    );
    let reset = play(
        4,
        zone.into_iter()
            .chain([
                MidiEvent::note_on(10, 1, 60, 100),
                pedal(50, 0, 127),
                MidiEvent::note_off(100, 1, 60),
                MidiEvent::control_change(200, 0, 121, 0),
            ])
            .map(|e| e.from_input(input)),
    );
    assert_eq!(gate(&reset, 0)[199], 1.0);
    assert_eq!(
        gate(&reset, 0)[200],
        0.0,
        "121 on the manager lifts the pedal for its members"
    );
}

/// On an MPE member channel, a waiting note stops following the channel
/// once a new note starts on it, since the channel's bend then belongs to
/// the new note.
#[test]
fn a_waiting_member_note_stops_following_a_new_note_on_its_channel() {
    let input = MidiInputId(1);
    let render = play(
        4,
        [
            MidiEvent::control_change(0, 0, 101, 0),
            MidiEvent::control_change(0, 0, 100, 6),
            MidiEvent::control_change(0, 0, 6, 3),
            MidiEvent::note_on(10, 1, 60, 100),
            pedal(50, 0, 127),
            MidiEvent::note_off(100, 1, 60),
            MidiEvent::note_on(200, 1, 64, 100),
            MidiEvent::pitch_bend(300, 1, 4096),
        ]
        .map(|e| e.from_input(input)),
    );
    let waiting = render.voice_output(output!(NOTE_IN, "pitch"), 0, 0);
    let new = render.voice_output(output!(NOTE_IN, "pitch"), 1, 0);
    assert_eq!(gate(&render, 0)[350], 1.0, "the first note still waits");
    assert_eq!(waiting[350], waiting[250], "it no longer follows the channel's bend");
    assert!(new[350] > new[250], "the new note follows it");
}
