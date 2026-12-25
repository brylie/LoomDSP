//! The Oscillator's change of shape (`docs/design/oscillators.md`, The
//! Oscillator). That each shape plays what it should is checked by the
//! reference renders and by the tests every oscillator shares.

use super::*;
use kudelma_core::signal::pitch;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;
/// Samples of one fade at `RATE`.
const FADE: usize = 240;
/// Every pair of two different shapes, by number.
fn pairs() -> impl Iterator<Item = (usize, usize)> {
    (0..4).flat_map(|from| (0..4).filter(move |&to| to != from).map(move |to| (from, to)))
}

/// An Oscillator playing `shape` at a width of 0.3, reset as the controller
/// does.
fn oscillator(shape: usize) -> Oscillator {
    let mut module = Oscillator::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    module.set_param(Oscillator::SHAPE, shape as f32);
    module.set_param(Oscillator::WIDTH, 0.3);
    module.reset();
    module
}

/// What drives a render: the pitch in Hz, and the master's step per frame
/// when Sync has a cable.
#[derive(Clone, Copy)]
struct Drive {
    hz: f32,
    sync: Option<f32>,
}

/// Renders `frames` frames in blocks of `block`, and sets each of `changes`,
/// a frame and a shape, right before its frame.
fn render(module: &mut Oscillator, drive: Drive, frames: usize, block: usize, changes: &[(usize, usize)]) -> Vec<f32> {
    let pitch = vec![pitch::from_hz(drive.hz); frames];
    let zeros = vec![0.0; frames];
    let sync: Vec<f32> = (0..frames)
        .map(|n| (n as f32 * drive.sync.unwrap_or(0.0)).fract())
        .collect();
    let mut out = vec![0.0; frames];
    let mut at = 0;
    while at < frames {
        for &(_, shape) in changes.iter().filter(|&&(frame, _)| frame == at) {
            module.set_param(Oscillator::SHAPE, shape as f32);
        }
        let next = changes
            .iter()
            .map(|&(frame, _)| frame)
            .filter(|&frame| frame > at)
            .min();
        let end = (at + block).min(frames).min(next.unwrap_or(frames));
        run(
            module,
            RATE,
            &[&pitch[at..end], &zeros[at..end], &zeros[at..end], &sync[at..end]],
            &[true, false, false, drive.sync.is_some()],
            &mut [&mut out[at..end]],
            &[],
        );
        at = end;
    }
    out
}

/// Asserts no step of `out` is larger than a fade of the waves in `alone`
/// allows: the largest step any of them makes there, plus the fade's own
/// slope across the widest gap between them. `reach` is how many frames on
/// each side count, more than 0 under sync, whose filter spreads a frame.
fn assert_no_click(name: &str, out: &[f32], alone: &[Vec<f32>], reach: usize) {
    for n in reach + 1..out.len() - reach {
        let near = n - reach..=n + reach;
        let moved = near
            .clone()
            .flat_map(|m| alone.iter().map(move |wave| (wave[m] - wave[m - 1]).abs()))
            .fold(0.0, f32::max);
        let apart = (n - reach - 1..=n + reach)
            .map(|m| {
                let at = |wave: &Vec<f32>| wave[m];
                let high = alone.iter().map(at).fold(f32::MIN, f32::max);
                high - alone.iter().map(at).fold(f32::MAX, f32::min)
            })
            .fold(0.0, f32::max);
        let limit = moved + (1 + reach) as f32 * apart / FADE as f32 + 1e-4;
        let step = (out[n] - out[n - 1]).abs();
        assert!(step <= limit, "{name}: frame {n} steps {step}, past {limit}");
    }
}

/// Rule 43: a change between any two shapes never clicks, at a low, a
/// middle, and a high note, wherever in the cycle it falls. With a fade one
/// sample long this fails.
#[test]
fn a_change_of_shape_never_clicks() {
    for hz in [55.0, 440.0, 3_520.0] {
        let drive = Drive { hz, sync: None };
        let alone: Vec<Vec<f32>> = (0..4)
            .map(|s| render(&mut oscillator(s), drive, 2_400, 512, &[]))
            .collect();
        let cycle = RATE / hz;
        for (from, to) in pairs() {
            for place in 0..16 {
                let at = 960 + (cycle * place as f32 / 16.0) as usize;
                let out = render(&mut oscillator(from), drive, 2_400, 512, &[(at, to)]);
                let both = [alone[from].clone(), alone[to].clone()];
                assert_no_click(&format!("{from} to {to}, {hz} Hz, frame {at}"), &out, &both, 0);
            }
        }
    }
}

/// The check above sees a click: a jump from one wave to the other with no
/// fade passes its limit.
#[test]
#[should_panic(expected = "steps")]
fn the_click_check_catches_a_cut() {
    let drive = Drive { hz: 55.0, sync: None };
    let alone: Vec<Vec<f32>> = [0, 3]
        .map(|s| render(&mut oscillator(s), drive, 2_400, 512, &[]))
        .to_vec();
    let cut: Vec<f32> = (0..2_400).map(|n| alone[usize::from(n >= 1_000)][n]).collect();
    assert_no_click("cut", &cut, &alone, 0);
}

/// Rules 43 and 45: the phase goes on through a change. Once the fade ends
/// the output is, bit for bit, that of an Oscillator that had the new shape
/// from the start, with and without sync.
#[test]
fn after_the_fade_it_is_as_if_the_shape_had_always_played() {
    for sync in [None, Some(0.0031)] {
        let drive = Drive { hz: 440.0, sync };
        for (from, to) in pairs() {
            let out = render(&mut oscillator(from), drive, 2_400, 512, &[(1_000, to)]);
            let always = render(&mut oscillator(to), drive, 2_400, 512, &[]);
            // The sync filter still holds a few frames of the fade.
            let settled = 1_000 + FADE + if sync.is_some() { 8 } else { 0 };
            for n in settled..2_400 {
                assert_eq!(
                    out[n].to_bits(),
                    always[n].to_bits(),
                    "{from} to {to}, sync {sync:?}, frame {n}"
                );
            }
        }
    }
}

/// Rule 46: under sync a change fades too, also while the master wraps
/// inside the fade.
#[test]
fn a_change_under_sync_never_clicks() {
    let drive = Drive {
        hz: 594.0,
        sync: Some(220.0 / RATE),
    };
    let alone: Vec<Vec<f32>> = (0..4)
        .map(|s| render(&mut oscillator(s), drive, 3_000, 512, &[]))
        .collect();
    for (from, to) in pairs() {
        for at in (1_000..1_220).step_by(13) {
            let out = render(&mut oscillator(from), drive, 3_000, 512, &[(at, to)]);
            let both = [alone[from].clone(), alone[to].clone()];
            assert_no_click(&format!("{from} to {to}, frame {at}"), &out, &both, 4);
        }
    }
}

/// Rule 44: a change back turns the fade round where it is, and is back at
/// the first shape after as long as it had gone.
#[test]
fn a_change_back_turns_the_fade_round() {
    let drive = Drive { hz: 440.0, sync: None };
    for (from, to) in pairs() {
        let out = render(&mut oscillator(from), drive, 2_400, 512, &[(1_000, to), (1_096, from)]);
        let alone = [from, to].map(|s| render(&mut oscillator(s), drive, 2_400, 512, &[]));
        assert_no_click(&format!("{from} to {to} and back"), &out, &alone, 0);
        for n in 1_000 + 2 * 96..2_400 {
            assert_eq!(
                out[n].to_bits(),
                alone[0][n].to_bits(),
                "{from} to {to} and back, frame {n}"
            );
        }
    }
}

/// Rule 44: a third shape waits until the fade ends, then fades. A shape
/// asked for in between and taken back is never heard.
#[test]
fn a_third_shape_waits_and_the_ones_between_are_skipped() {
    let drive = Drive { hz: 440.0, sync: None };
    let alone: Vec<Vec<f32>> = (0..4)
        .map(|s| render(&mut oscillator(s), drive, 2_400, 512, &[]))
        .collect();
    // Sine to Triangle; then Saw, then Pulse, while that fade still runs.
    let changes = [(1_000, 1), (1_050, 2), (1_100, 3)];
    let out = render(&mut oscillator(0), drive, 2_400, 512, &changes);
    let no_third = render(&mut oscillator(0), drive, 2_400, 512, &[(1_000, 1)]);
    assert_eq!(
        out[..1_000 + FADE],
        no_third[..1_000 + FADE],
        "the first fade is not cut"
    );
    assert_eq!(out[1_000 + 2 * FADE..], alone[3][1_000 + 2 * FADE..], "then Pulse");
    assert_no_click(
        "the second fade",
        &out[1_000 + FADE..],
        &[alone[1][1_000 + FADE..].to_vec(), alone[3][1_000 + FADE..].to_vec()],
        0,
    );
}

/// Rule 47: Width glides on every shape, so one that moved while hidden is
/// in place when the shape becomes Pulse.
#[test]
fn a_width_moved_while_hidden_is_in_place_for_the_pulse() {
    let drive = Drive { hz: 440.0, sync: None };
    let mut moved = oscillator(0);
    render(&mut moved, drive, 100, 100, &[]);
    moved.set_param(Oscillator::WIDTH, 0.8);
    assert!(moved.param_glide(Oscillator::WIDTH).is_some(), "it glides while hidden");
    render(&mut moved, drive, 4_800, 512, &[]);
    assert_eq!(moved.param_glide(Oscillator::WIDTH), None, "and arrives");
    let late = render(&mut moved, drive, 1_000, 512, &[(0, 3)]);

    let mut always = oscillator(3);
    render(&mut always, drive, 100, 100, &[]);
    always.set_param(Oscillator::WIDTH, 0.8);
    render(&mut always, drive, 4_800, 512, &[]);
    let early = render(&mut always, drive, 1_000, 512, &[]);
    assert_eq!(late[FADE..], early[FADE..]);
}

/// Blocks of 1, 77, and 512 frames give the same output through changes,
/// with and without sync.
#[test]
fn a_change_is_the_same_at_every_block_size() {
    let changes = [(700, 2), (760, 0), (1_300, 3), (1_400, 1)];
    for sync in [None, Some(0.0046)] {
        let drive = Drive { hz: 313.0, sync };
        let whole = render(&mut oscillator(0), drive, 2_400, 2_400, &changes);
        for block in [1, 77, 512] {
            let out = render(&mut oscillator(0), drive, 2_400, block, &changes);
            assert_eq!(out, whole, "blocks of {block}, sync {sync:?}");
        }
    }
}

/// Rule 49: a new instance that takes the state in the middle of a fade goes
/// on with it.
#[test]
fn a_swap_carries_the_fade_over() {
    let drive = Drive { hz: 440.0, sync: None };
    let mut old = oscillator(0);
    render(&mut old, drive, 1_000, 512, &[(900, 2)]);
    let mut new = oscillator(0);
    assert!(new.copy_state_from(&old));
    assert!(new.fade.is_fading());
    let (went_on, stayed) = (
        render(&mut new, drive, 600, 512, &[]),
        render(&mut old, drive, 600, 512, &[]),
    );
    assert_eq!(went_on, stayed);
}

/// A reset ends a fade: the module starts at once on the shape that is set.
#[test]
fn a_reset_ends_a_fade() {
    let drive = Drive { hz: 440.0, sync: None };
    let mut module = oscillator(0);
    render(&mut module, drive, 1_000, 512, &[(950, 3)]);
    assert!(module.fade.is_fading());
    module.reset();
    assert_eq!(
        render(&mut module, drive, 600, 512, &[]),
        render(&mut oscillator(3), drive, 600, 512, &[])
    );
}

/// A value outside the list, or one that is no number, still picks a shape.
#[test]
fn any_value_is_a_shape() {
    for (value, shape) in [(0.0, 0), (1.4, 1), (2.6, 3), (9.0, 3), (-1.0, 0), (f32::NAN, 0)] {
        assert_eq!(shape_number(value), shape, "{value}");
    }
}
