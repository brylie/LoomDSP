use super::*;
use kudelma_core::{param_index, testing::run};

const RATE: f32 = 48_000.0;

/// A machine with these parameters.
fn machine(params: &[(usize, f32)]) -> StateMachine {
    let mut module = StateMachine::new();
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module
}

/// The parameter index of the move for state `s` and event `e`, from 1.
fn move_of(s: usize, e: usize) -> usize {
    StateMachine::move_index(s - 1, e - 1)
}

/// What the machine did after each frame: its state from the gates, the
/// `state` output, and `changed`.
#[derive(Debug, PartialEq)]
struct Frame {
    state: usize,
    count: f32,
    changed: bool,
}

/// Plays the four events and the reset, each given as the frames it rises
/// on (high for one frame), over `frames` frames.
fn play(module: &mut StateMachine, frames: usize, events: [&[usize]; 4], reset: &[usize]) -> Vec<Frame> {
    let signal = |at: &[usize]| -> Vec<f32> { (0..frames).map(|i| trigger(at.contains(&i))).collect() };
    let inputs: Vec<Vec<f32>> = events.iter().map(|at| signal(at)).chain([signal(reset)]).collect();
    let refs: Vec<&[f32]> = inputs.iter().map(Vec::as_slice).collect();
    let mut outs = vec![vec![0.0; frames]; STATES + 2];
    let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run(module, RATE, &refs, &[true; 5], &mut parts, &[]);
    (0..frames)
        .map(|i| {
            let high: Vec<usize> = (0..STATES).filter(|&s| outs[s][i] > 0.5).map(|s| s + 1).collect();
            assert_eq!(high.len(), 1, "one gate is high at frame {i}: {high:?}");
            Frame {
                state: high[0],
                count: outs[StateMachine::STATE_OUT][i],
                changed: outs[StateMachine::CHANGED][i] > 0.5,
            }
        })
        .collect()
}

/// At its defaults, event 1 walks State 1 to States and back to State 1.
#[test]
fn the_defaults_walk_the_states() {
    for states in 2..=STATES {
        let mut module = machine(&[(StateMachine::STATES, states as f32)]);
        let edges: Vec<usize> = (1..=2 * states).map(|k| k * 2).collect();
        let played = play(&mut module, 4 * states + 2, [&edges, &[], &[], &[]], &[]);
        let after: Vec<usize> = edges.iter().map(|&i| played[i].state).collect();
        let want: Vec<usize> = (1..=2 * states).map(|k| k % states + 1).collect();
        assert_eq!(after, want, "{states} states");
        assert!(edges.iter().all(|&i| played[i].changed), "{states} states");
        assert_eq!(played[0].state, 1);
    }
}

/// The table moves by the event that rose, and Stay does not move.
#[test]
fn the_table_moves_by_event() {
    let mut module = machine(&[(move_of(1, 2), 3.0), (move_of(3, 3), 2.0), (move_of(2, 4), 1.0)]);
    // Event 3 in State 1 stays; event 2 goes to 3; event 3 to 2; event 4 to 1.
    let played = play(&mut module, 10, [&[], &[2], &[1, 4], &[6]], &[]);
    let states: Vec<usize> = played.iter().map(|f| f.state).collect();
    assert_eq!(states, vec![1, 1, 3, 3, 2, 2, 1, 1, 1, 1]);
    assert!(!played[1].changed);
}

/// Two events on one frame move once, by the first in order, and the second
/// edge is used up.
#[test]
fn one_move_per_frame() {
    let mut module = machine(&[(move_of(1, 2), 3.0)]);
    let played = play(&mut module, 4, [&[1], &[1], &[], &[]], &[]);
    assert_eq!(played[1].state, 2);
    assert_eq!(played[3].state, 2);
}

/// Reset goes to State 1 without `changed`, before the events on its frame.
#[test]
fn reset_goes_to_state_1_quietly() {
    let mut module = machine(&[]);
    let played = play(&mut module, 10, [&[1, 3, 8], &[], &[], &[]], &[5, 8]);
    assert_eq!(played[3].state, 3);
    assert_eq!(played[5].state, 1);
    assert!(!played[5].changed);
    // The reset on frame 8 comes first, then event 1 moves from State 1.
    assert_eq!(played[8].state, 2);
    assert!(played[8].changed);
}

/// A target above States goes to State 1, and the count reads the state as
/// a share of States.
#[test]
fn a_target_above_states_goes_to_state_1() {
    let mut module = machine(&[(StateMachine::STATES, 3.0), (move_of(1, 2), 7.0)]);
    let played = play(&mut module, 6, [&[1], &[3], &[], &[]], &[]);
    assert_eq!(played[1].state, 2);
    assert_eq!(played[1].count, fraction(1, 3));
    // Event 2 in State 2 is Stay.
    assert_eq!(played[3].state, 2);
    let mut module = machine(&[(StateMachine::STATES, 3.0), (move_of(1, 2), 7.0)]);
    let played = play(&mut module, 4, [&[], &[1], &[], &[]], &[]);
    assert_eq!(played[1].state, 1);
    assert!(!played[1].changed);
}

/// A move to the state it is in does not fire `changed`.
#[test]
fn a_move_to_the_same_state_is_not_a_change() {
    let mut module = machine(&[(move_of(1, 2), 1.0)]);
    let played = play(&mut module, 3, [&[], &[1], &[], &[]], &[]);
    assert_eq!(played[1].state, 1);
    assert!(!played[1].changed);
}

/// A move to the state it is in still uses up its frame: event 1 on the
/// same frame, after it in order, does not move the machine.
#[test]
fn a_same_state_move_uses_up_the_frame() {
    let mut module = machine(&[(move_of(1, 1), 1.0), (move_of(1, 2), 2.0)]);
    // Event 1 stays in State 1 by its move; event 2 on that frame is not used.
    let played = play(&mut module, 3, [&[1], &[1], &[], &[]], &[]);
    assert_eq!(played[1].state, 1);
    assert!(!played[1].changed);
}

/// When States is lowered below the current state, the machine is in State
/// 1 without `changed`, and the gates above States stay low.
#[test]
fn lowering_states_goes_to_state_1() {
    let mut module = machine(&[]);
    let played = play(&mut module, 8, [&[1, 3, 5], &[], &[], &[]], &[]);
    assert_eq!(played[7].state, 4);
    module.set_param(StateMachine::STATES, 2.0);
    let played = play(&mut module, 3, [&[], &[], &[], &[]], &[]);
    assert!(played.iter().all(|f| f.state == 1 && !f.changed), "{played:?}");
    assert_eq!(played[0].count, 0.0);
}

/// A parameter index past the last move changes nothing.
#[test]
fn an_unknown_parameter_changes_nothing() {
    let mut module = machine(&[]);
    let (states, moves) = (module.states, module.moves);
    module.set_param(StateMachine::FIRST_MOVE + STATES * EVENTS, 3.0);
    assert_eq!(module.states, states);
    assert_eq!(module.moves, moves);
}

/// Each output that States can leave out says so in its hover text, since its
/// jack stays on the panel with no lamp (logic-and-gate-tools.md, State
/// Machine).
#[test]
fn an_output_says_when_its_state_is_not_in_use() {
    let states = &STATE_MACHINE.params[param_index!(STATE_MACHINE, "states")];
    for (index, output) in STATE_MACHINE.outputs.iter().take(8).enumerate() {
        let number = index + 1;
        let says = output
            .description
            .contains(&format!("Not in use while States is below {number}."));
        assert_eq!(says, number as f32 > states.min, "{}", output.label);
    }
}
