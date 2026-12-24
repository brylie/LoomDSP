use super::*;

/// Inputs at rest: Phase, no cable, bar 0, nothing on the triggers.
fn rest() -> Input {
    Input {
        source: Source::Phase,
        cabled: false,
        phase: 0.0,
        bars: 0.0,
        jumped: false,
        clock: 0.0,
        reset: 0.0,
        select: 0.0,
    }
}

/// A reader and one lane that enters on `enter`.
struct Lane {
    reader: StepReader,
    lane: LaneEntry,
    steps: u32,
    division: u32,
}

impl Lane {
    /// A lane of `steps` steps at `division` steps per cycle.
    fn new(enter: Enter, steps: u32, division: u32) -> Self {
        Self {
            reader: StepReader::new(),
            lane: LaneEntry::new(enter),
            steps,
            division,
        }
    }

    /// The step entered on a frame of `input`, if any.
    fn frame(&mut self, input: Input) -> Option<u32> {
        let frame = self.reader.frame(input);
        self.lane.frame(&frame, self.steps, self.division)
    }

    /// The steps entered over frames of `inputs`, as (frame, step).
    fn run(&mut self, inputs: impl IntoIterator<Item = Input>) -> Vec<(usize, u32)> {
        let entered = inputs.into_iter().map(|input| self.frame(input)).enumerate();
        entered.filter_map(|(i, step)| step.map(|step| (i, step))).collect()
    }
}

/// Frames of a transport at `bars`, each with no other input.
fn bars(places: &[f64]) -> Vec<Input> {
    places.iter().map(|&bars| Input { bars, ..rest() }).collect()
}

/// Frames of a cable at each phase.
fn cable(phases: &[f32]) -> Vec<Input> {
    let input = |&phase| Input {
        cabled: true,
        phase,
        ..rest()
    };
    phases.iter().map(input).collect()
}

/// With no cable, Phase counts from the transport's position: one step per
/// bar at division 1, two at division 2, and a lane of 4 wraps round.
#[test]
fn phase_counts_the_transports_bars() {
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    let entered = lane.run(bars(&[0.0, 0.5, 1.0, 1.9, 2.0, 3.0, 4.0, 5.25]));
    assert_eq!(entered, [(0, 0), (2, 1), (4, 2), (5, 3), (6, 0), (7, 1)]);
    let mut lane = Lane::new(Enter::OnCount, 4, 2);
    let entered = lane.run(bars(&[0.0, 0.25, 0.5, 1.0, 1.5]));
    assert_eq!(entered, [(0, 0), (2, 1), (3, 2), (4, 3)]);
}

/// A stopped transport holds the step: the position does not move.
#[test]
fn a_stopped_transport_holds_the_step() {
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    assert_eq!(lane.run(bars(&[2.5; 6])), [(0, 2)]);
}

/// A transport Reset from inside a bar, early or late, goes to step 1: the
/// count comes from the position, not from the wraps of the bar phase.
#[test]
fn a_transport_reset_goes_to_step_one() {
    for from in [2.3, 2.7] {
        let mut lane = Lane::new(Enter::OnCount, 4, 1);
        let mut inputs = bars(&[from]);
        inputs.push(Input {
            bars: 0.0,
            jumped: true,
            ..rest()
        });
        assert_eq!(lane.run(inputs), [(0, 2), (1, 0)], "from bar {from}");
    }
}

/// A jump forward lands on the step for its position.
#[test]
fn a_jump_lands_on_its_step() {
    let mut lane = Lane::new(Enter::OnCount, 8, 1);
    let mut inputs = bars(&[0.0, 0.5]);
    inputs.push(Input {
        bars: 5.5,
        jumped: true,
        ..rest()
    });
    assert_eq!(lane.run(inputs), [(0, 0), (2, 5)]);
}

/// The `reset` input makes the frame step 0, and later steps count from the
/// place it stored. A transport jump clears that place, so a transport Reset
/// still goes to step 1; a jump and a reset edge on one frame give step 0.
#[test]
fn a_reset_counts_from_its_place() {
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    let reset_at = |bars| Input {
        bars,
        reset: 1.0,
        ..rest()
    };
    let inputs = vec![
        Input { bars: 2.5, ..rest() },
        reset_at(2.5),
        Input { bars: 2.9, ..rest() },
        Input { bars: 3.0, ..rest() },
        Input {
            bars: 0.5,
            jumped: true,
            ..rest()
        },
    ];
    // Bar 3.0 is the next bar line: step 1 counted from the reset's bar 2.
    assert_eq!(lane.run(inputs), [(0, 2), (1, 0), (3, 1), (4, 0)]);
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    let both = Input {
        bars: 1.5,
        jumped: true,
        reset: 1.0,
        ..rest()
    };
    assert_eq!(
        lane.run([Input { bars: 3.5, ..rest() }, both, Input { bars: 2.0, ..rest() }]),
        [(0, 3), (1, 0), (2, 1)]
    );
}

/// A jump while a cable is in keeps the stored reset: the cable is the
/// source, not the transport.
#[test]
fn a_jump_with_a_cable_keeps_the_reset() {
    let mut lane = Lane::new(Enter::OnCount, 4, 4);
    let mut inputs = cable(&[0.1, 0.6]);
    inputs[1].reset = 1.0;
    inputs.push(Input {
        cabled: true,
        phase: 0.7,
        jumped: true,
        ..rest()
    });
    inputs.push(Input {
        cabled: true,
        phase: 0.8,
        ..rest()
    });
    // At 0.6 the reset makes step 0. Division 4: 0.8 is the next quarter.
    assert_eq!(lane.run(inputs), [(0, 0), (1, 0), (3, 1)]);
}

/// A cable's phase counts its cycles both ways, so a backward phase counts
/// down, and the step stays valid below 0.
#[test]
fn a_backward_cable_counts_down() {
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    let entered = lane.run(cable(&[0.5, 0.2, 0.9, 0.4, 0.95, 0.5]));
    assert_eq!(entered, [(0, 0), (2, 3), (4, 2)]);
}

/// A cable's phase is wrapped first: 1.0 is 0 of the next cycle, −0.25 is
/// 0.75, and a phase that is not finite holds the step.
#[test]
fn a_cable_phase_is_wrapped_first() {
    let mut lane = Lane::new(Enter::OnCount, 4, 4);
    let entered = lane.run(cable(&[0.9, 1.0, -0.25, f32::NAN, f32::INFINITY]));
    assert_eq!(entered, [(0, 3), (1, 0), (2, 3)]);
}

/// On a frame with both a wrap and a reset, the reset applies last, so the
/// frame is step 0.
#[test]
fn a_wrap_and_a_reset_on_one_frame_give_step_zero() {
    let mut lane = Lane::new(Enter::OnCount, 4, 2);
    let mut inputs = cable(&[0.6, 0.8, 0.1, 0.3, 0.6]);
    inputs[2].reset = 1.0;
    assert_eq!(lane.run(inputs), [(0, 1), (2, 0), (4, 1)]);
}

/// Plugging the cable starts its cycles at 0: the lane enters the phase's
/// step on the next frame where it differs, and no change of source counts as
/// a cycle. Pulling it in Clock mode keeps the count until the next clock.
#[test]
fn plugging_and_pulling_count_no_cycle() {
    let mut lane = Lane::new(Enter::OnCount, 8, 4);
    let mut inputs = bars(&[0.0]);
    // The cable's phase is far from the bar's, which is no wrap.
    inputs.extend(cable(&[0.9, 0.95]));
    inputs.extend(bars(&[0.0]));
    assert_eq!(lane.run(inputs), [(0, 0), (1, 3), (3, 0)]);

    let mut lane = Lane::new(Enter::OnCount, 8, 1);
    let clock = |clock| Input {
        source: Source::Clock,
        clock,
        ..rest()
    };
    let mut inputs = cable(&[0.2]);
    inputs[0].source = Source::Clock;
    inputs.extend([clock(0.0), clock(0.0), clock(1.0)]);
    assert_eq!(lane.run(inputs), [(0, 0), (3, 1)]);
}

/// Clock waits for its first clock, then moves one step per clock; `reset`
/// returns it to the wait.
#[test]
fn clock_waits_then_steps() {
    let mut lane = Lane::new(Enter::OnCount, 3, 1);
    let clock = |clock, reset| Input {
        source: Source::Clock,
        clock,
        reset,
        ..rest()
    };
    let inputs = [
        clock(0.0, 0.0),
        clock(1.0, 0.0),
        clock(0.0, 0.0),
        clock(1.0, 0.0),
        clock(0.0, 0.0),
        clock(1.0, 0.0),
        clock(0.0, 0.0),
        clock(1.0, 0.0),
        clock(0.0, 1.0),
        clock(0.0, 0.0),
        clock(1.0, 0.0),
    ];
    assert_eq!(lane.run(inputs), [(1, 0), (3, 1), (5, 2), (7, 0), (10, 0)]);
    assert_eq!(lane.lane.step(), Some(0));
}

/// Select plays `floor(select × steps)`, limited to the last step; it enters
/// on a change, never on a constant value.
#[test]
fn select_points_at_a_step() {
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    let select = |select| Input {
        source: Source::Select,
        select,
        ..rest()
    };
    let inputs = [0.0, 0.0, 0.3, 0.3, 1.0, 0.99, 2.0].map(select);
    assert_eq!(lane.run(inputs), [(0, 0), (2, 1), (4, 3)]);
}

/// In Select mode, a reset holds step 0 until `select` points at another step.
#[test]
fn select_holds_step_zero_after_a_reset() {
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    let select = |select, reset| Input {
        source: Source::Select,
        select,
        reset,
        ..rest()
    };
    let inputs = [
        select(0.6, 0.0),
        select(0.6, 1.0),
        select(0.6, 0.0),
        select(0.6, 0.0),
        select(0.8, 0.0),
    ];
    assert_eq!(lane.run(inputs), [(0, 2), (1, 0), (4, 3)]);
}

/// A reset in Clock mode forgets the step Select held at its own reset, so
/// going back to Select plays the step it points at.
#[test]
fn a_clock_reset_forgets_the_select_hold() {
    let mut lane = Lane::new(Enter::OnCount, 4, 1);
    let select = |reset| Input {
        source: Source::Select,
        select: 0.6,
        reset,
        ..rest()
    };
    let clock = |reset| Input {
        source: Source::Clock,
        reset,
        ..rest()
    };
    let inputs = [select(0.0), select(1.0), clock(0.0), clock(1.0), select(0.0)];
    assert_eq!(lane.run(inputs), [(0, 2), (1, 0), (4, 2)]);
}

/// A Chord lane of one step enters it again on every count; a sequencer lane
/// enters only when the step number changes.
#[test]
fn a_count_lane_enters_every_count() {
    let mut chord = Lane::new(Enter::OnCount, 1, 1);
    assert_eq!(chord.run(bars(&[0.0, 1.0, 2.0])), [(0, 0), (1, 0), (2, 0)]);
    let mut sequencer = Lane::new(Enter::OnStep, 1, 1);
    assert_eq!(sequencer.run(bars(&[0.0, 1.0, 2.0])), [(0, 0)]);
}

/// A new division is taken at the lane's next count move: the step playing is
/// judged with the division it was entered with.
#[test]
fn a_division_change_waits_for_the_next_step() {
    let mut lane = Lane::new(Enter::OnCount, 16, 1);
    assert_eq!(lane.frame(Input { bars: 0.0, ..rest() }), Some(0));
    lane.division = 4;
    // Still bar 0 at division 1: no entry, though division 4 would say step 2.
    assert_eq!(lane.frame(Input { bars: 0.6, ..rest() }), None);
    assert_eq!(lane.frame(Input { bars: 0.9, ..rest() }), None);
    // The next bar moves the count, and the new division counts it.
    assert_eq!(lane.frame(Input { bars: 1.0, ..rest() }), Some(4));
    assert_eq!(lane.frame(Input { bars: 1.25, ..rest() }), Some(5));
}

/// The same frames give the same steps whatever the reader saw before them,
/// because nothing is counted per block: a reset reader and a fresh one agree.
#[test]
fn a_reset_reader_is_a_new_one() {
    let mut used = Lane::new(Enter::OnCount, 4, 2);
    used.run(cable(&[0.2, 0.9, 0.1]));
    used.reader.reset();
    used.lane.reset();
    let mut fresh = Lane::new(Enter::OnCount, 4, 2);
    let frames = cable(&[0.3, 0.6, 0.1]);
    assert_eq!(used.run(frames.clone()), fresh.run(frames));
}

/// `read` values pick their sources, rounding.
#[test]
fn read_values_pick_sources() {
    assert_eq!(Source::from_value(0.0), Source::Phase);
    assert_eq!(Source::from_value(1.2), Source::Clock);
    assert_eq!(Source::from_value(2.0), Source::Select);
    assert_eq!(Source::from_value(9.0), Source::Phase);
}

/// Clock mode after time on a cable goes on from the cable's count, not
/// from the clocks counted before the cable, and Clock mode after Select
/// starts again at step 0.
#[test]
fn clock_mode_forgets_its_clocks_on_another_source() {
    let clock = |clock| Input {
        source: Source::Clock,
        clock,
        ..rest()
    };
    let mut lane = Lane::new(Enter::OnCount, 8, 4);
    let mut inputs: Vec<Input> = (0..5).flat_map(|_| [clock(1.0), clock(0.0)]).collect();
    // The cable lands the count on 3, below the 4 the clocks reached.
    let mut plugged = cable(&[0.9]);
    plugged[0].source = Source::Clock;
    inputs.extend(plugged);
    inputs.push(clock(1.0));
    let entered = lane.run(inputs);
    assert_eq!(entered.last(), Some(&(11, 4)), "{entered:?}");

    let mut lane = Lane::new(Enter::OnCount, 8, 4);
    let select = Input {
        source: Source::Select,
        select: 0.6,
        ..rest()
    };
    let inputs = [clock(1.0), clock(0.0), clock(1.0), select, clock(0.0), clock(1.0)];
    assert_eq!(lane.run(inputs), [(0, 0), (2, 1), (3, 4), (5, 0)]);
}

/// A lane at ×2 moves on every half step of the shared count and meets a
/// lane at ×1 on each of its steps; a lane at ×½ moves on every second
/// shared step.
#[test]
fn a_rate_moves_on_the_shared_count() {
    let run = |rate: Rate| {
        let mut reader = StepReader::new();
        let mut lane = LaneEntry::new(Enter::OnStep);
        let places = [0.0, 0.2, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5];
        places
            .iter()
            .enumerate()
            .filter_map(|(i, &bars)| {
                let frame = reader.frame(Input { bars, ..rest() });
                lane.frame_at(&frame, 16, 2, rate).map(|step| (i, step))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(run(Rate::ONE), [(0, 0), (3, 1), (5, 2), (7, 3)]);
    assert_eq!(
        run(Rate::from_value(4.0)),
        [(0, 0), (2, 1), (3, 2), (4, 3), (5, 4), (6, 5), (7, 6)]
    );
    assert_eq!(run(Rate::from_value(2.0)), [(0, 0), (5, 1)]);
}
