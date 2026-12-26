//! Unit tests for Melody Chain: the register, the style's moves, a key change,
//! learning on top of the style, the set-aside rule, Clear, Panic, and the
//! seed (generators.md, Melody Chain).

use super::*;
use kudelma_core::scale::{ScaleSet, Tuning};
use kudelma_core::{ModuleConfig, ScaleTables};

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];

/// Cents above middle C as a pitch: 0.1 per octave.
fn cents(c: f64) -> f32 {
    (c / CENTS_PER_UNIT) as f32
}

/// A pitch as cents above middle C, rounded.
fn of(pitch: f32) -> i64 {
    (f64::from(pitch) * CENTS_PER_UNIT).round() as i64
}

/// The patch tables: 12 equal, with these scales, each `(root, classes)`.
fn tables(scales: &[(u8, &[usize])]) -> ScaleTables {
    let scales: Vec<Scale> = scales
        .iter()
        .map(|&(root, classes)| Scale::from_classes(root, classes))
        .collect();
    ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&scales).unwrap(),
    }
}

/// A module in Clock mode with these parameters, as the `Controller`
/// starts one.
fn module(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = MARKOV.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 4_096,
    });
    m.set_param(Markov::SOURCE, 1.0);
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// The module's own state.
fn state(m: &dyn Module) -> &Markov {
    m.as_any().downcast_ref::<Markov>().unwrap()
}

/// What the module sent over a render.
struct Outputs {
    pitch: Vec<f32>,
    trigger: Vec<f32>,
}

/// `m` over the inputs in one block, following scale `active[i]` of
/// `tables`; `phase` has no cable, and the others have cables.
fn process(
    m: &mut dyn Module,
    tables: &ScaleTables,
    active: &[f32],
    [clock, reset, pitch, played]: [&[f32]; 4],
) -> Outputs {
    let frames = clock.len();
    let phase = vec![0.0; frames];
    let (mut pitch_out, mut gate, mut trigger) = (vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]);
    let ctx = ProcessContext::new(48_000.0, frames, &[]).with_scale(tables, active);
    kudelma_core::testing::run_with_context(
        m,
        &ctx,
        &[&phase, clock, reset, pitch, played],
        &[false, true, true, true, true],
        &mut [&mut pitch_out, &mut gate, &mut trigger],
    );
    Outputs {
        pitch: pitch_out,
        trigger,
    }
}

/// A gate high for the first half of every 10 frames.
fn pulses(frames: usize) -> Vec<f32> {
    (0..frames).map(|i| if i % 10 < 5 { 1.0 } else { 0.0 }).collect()
}

/// Plays `notes` (in cents) into `m`, one every 10 frames, with no clock.
fn teach(m: &mut dyn Module, tables: &ScaleTables, notes: &[f64]) {
    let frames = notes.len() * 10;
    let pitch: Vec<f32> = (0..frames).map(|i| cents(notes[i / 10])).collect();
    let silent = vec![0.0; frames];
    process(m, tables, &silent, [&silent, &silent, &pitch, &pulses(frames)]);
}

/// `count` clocks into `m` on scale `active`, one every 10 frames; the pitch
/// in cents at each step, or `None` for a clock that fired nothing.
fn steps(m: &mut dyn Module, tables: &ScaleTables, active: f32, count: usize) -> Vec<Option<i64>> {
    let frames = count * 10;
    let silent = vec![0.0; frames];
    let out = process(
        m,
        tables,
        &vec![active; frames],
        [&pulses(frames), &silent, &silent, &silent],
    );
    (0..count)
        .map(|step| (out.trigger[step * 10] > 0.5).then(|| of(out.pitch[step * 10])))
        .collect()
}

/// The pitches of `count` steps in cents, each of which must fire.
fn line(m: &mut dyn Module, tables: &ScaleTables, active: f32, count: usize) -> Vec<i64> {
    steps(m, tables, active, count)
        .into_iter()
        .map(|p| p.expect("every step fires"))
        .collect()
}

/// Whether `cents` is a note of C major.
fn in_c_major(cents: i64) -> bool {
    MAJOR.contains(&(cents.rem_euclid(1200) as usize / 100)) && cents % 100 == 0
}

/// With nothing patched it plays at once: the first step is the root
/// nearest the middle of the register (C5 in C4 to C6), and every note is in
/// the scale and the register.
#[test]
fn it_plays_the_style_at_once_in_the_scale_and_register() {
    let major = tables(&[(0, &MAJOR)]);
    let mut m = module(&[]);
    let played = line(&mut *m, &major, 0.0, 400);
    assert_eq!(played[0], 1200, "starts on the root nearest the middle");
    assert!(
        played.iter().all(|&c| in_c_major(c) && (0..=2400).contains(&c)),
        "{played:?}"
    );
    assert_eq!(
        state(&*m).degree,
        MAJOR
            .iter()
            .position(|&c| c == (played[399].rem_euclid(1200) / 100) as usize)
            .unwrap() as u8
            + 1
    );
}

/// Folk moves mostly by step, as folk melodies do (more than half the
/// moves 2 semitones or less); Even, every note alike, does not.
#[test]
fn folk_moves_mostly_by_step() {
    let major = tables(&[(0, &MAJOR)]);
    let small = |style: f32| {
        let mut m = module(&[(Markov::STYLE, style)]);
        let played = line(&mut *m, &major, 0.0, 4_000);
        let moves = played.windows(2).filter(|w| (w[1] - w[0]).abs() <= 200).count();
        moves as f64 / 3_999.0
    };
    let folk = small(0.0);
    let even = small(4.0);
    assert!(folk > 0.5, "Folk: {folk}");
    assert!(even < folk - 0.2, "Even: {even}, Folk: {folk}");
}

/// A key change moves the line at the next step, into the new scale: from C
/// major to D major (root D, classes D E F# G A B C#).
#[test]
fn a_key_change_moves_the_line() {
    let d_major: [usize; 7] = [2, 4, 6, 7, 9, 11, 1];
    let both = tables(&[(0, &MAJOR), (2, &d_major)]);
    let mut m = module(&[]);
    let before = line(&mut *m, &both, 0.0, 50);
    assert!(before.iter().all(|&c| in_c_major(c)));
    let after = line(&mut *m, &both, 0.5, 200);
    assert!(
        after
            .iter()
            .all(|&c| d_major.contains(&(c.rem_euclid(1200) as usize / 100))),
        "{after:?}"
    );
    assert!(after.iter().any(|&c| c.rem_euclid(1200) == 600), "F# appears");
}

/// With weight 0, a taught line with one move out of each note plays back
/// exactly; at weight 16 the style still plays notes it was not taught.
#[test]
fn weight_zero_plays_what_it_learned() {
    let major = tables(&[(0, &MAJOR)]);
    // The register C4 to B4: the start note is C4.
    let taught = [0.0, 200.0, 400.0, 0.0, 200.0, 400.0, 0.0];
    let mut m = module(&[(Markov::SPAN, 11.0), (Markov::WEIGHT, 0.0), (Markov::LEARN, 1.0)]);
    teach(&mut *m, &major, &taught);
    assert_eq!(state(&*m).chain.moves(), 6);
    assert_eq!(line(&mut *m, &major, 0.0, 7), [0, 200, 400, 0, 200, 400, 0]);
    let mut m = module(&[(Markov::SPAN, 11.0), (Markov::LEARN, 1.0)]);
    teach(&mut *m, &major, &taught);
    let played = line(&mut *m, &major, 0.0, 400);
    assert!(
        played.iter().any(|c| ![0, 200, 400].contains(c)),
        "the style plays between"
    );
}

/// A played note outside the register is moved into it by octaves, and one
/// between notes is snapped to the nearest: C6 learns as C4, G2 as G4, and
/// F#4 as F4 (the lower on a tie).
#[test]
fn a_note_outside_the_register_is_folded_in() {
    let major = tables(&[(0, &MAJOR)]);
    let mut m = module(&[(Markov::SPAN, 11.0), (Markov::LEARN, 1.0)]);
    teach(&mut *m, &major, &[2400.0, -1700.0, 600.0]);
    let chain = &state(&*m).chain;
    assert_eq!(chain.count(0, 4), 1, "C to G");
    assert_eq!(chain.count(4, 3), 1, "G to F");
    assert_eq!(chain.moves(), 2);
}

/// When the register's size changes, learned moves are set aside, shown,
/// and not used; they come back when the size matches again.
#[test]
fn learned_moves_wait_for_their_register() {
    let major = tables(&[(0, &MAJOR)]);
    let mut m = module(&[(Markov::SPAN, 11.0), (Markov::LEARN, 1.0)]);
    teach(&mut *m, &major, &[0.0, 200.0, 400.0]);
    m.set_param(Markov::LEARN, 0.0);
    let mut values = [0.0; 4];
    m.set_param(Markov::SPAN, 24.0);
    line(&mut *m, &major, 0.0, 2);
    m.displays(&mut values);
    assert_eq!((values[2], values[3]), (2.0, 3.0), "two moves, set aside, major");
    m.set_param(Markov::SPAN, 11.0);
    line(&mut *m, &major, 0.0, 2);
    m.displays(&mut values);
    assert_eq!((values[2], values[3]), (2.0, 1.0), "back in use");
}

/// Clear forgets once per press and the style plays on; `reset()`, as Panic
/// calls it, forgets the moves and the style plays on.
#[test]
fn clear_and_panic_return_to_the_style() {
    let major = tables(&[(0, &MAJOR)]);
    let mut m = module(&[(Markov::LEARN, 1.0)]);
    teach(&mut *m, &major, &[0.0, 200.0, 400.0]);
    assert_eq!(state(&*m).chain.moves(), 2);
    m.set_param(Markov::CLEAR, 1.0);
    line(&mut *m, &major, 0.0, 3);
    assert_eq!(state(&*m).chain.moves(), 0);
    // A held press forgets once: a note learned while it is held stays.
    teach(&mut *m, &major, &[0.0, 200.0]);
    assert_eq!(state(&*m).chain.moves(), 1);
    m.set_param(Markov::CLEAR, 0.0);
    m.reset();
    assert_eq!(state(&*m).chain.moves(), 0);
    assert_eq!(line(&mut *m, &major, 0.0, 3)[0], 1200, "the style plays from the start");
}

/// The same seed gives the same line, and another seed another.
#[test]
fn the_seed_picks_the_line() {
    let major = tables(&[(0, &MAJOR)]);
    let first = line(&mut *module(&[]), &major, 0.0, 64);
    let again = line(&mut *module(&[]), &major, 0.0, 64);
    let other = line(&mut *module(&[(Markov::SEED, 2.0)]), &major, 0.0, 64);
    assert_eq!(first, again);
    assert_ne!(first, other);
}

/// A register with no note of the scale plays nothing, and the gate stays
/// low.
#[test]
fn an_empty_register_plays_nothing() {
    let only_c = tables(&[(0, &[0])]);
    let mut m = module(&[(Markov::LOWEST, 1.0), (Markov::SPAN, 5.0)]);
    assert!(steps(&mut *m, &only_c, 0.0, 8).iter().all(Option::is_none));
}

/// A new take does not join the last, and with Learn off nothing is learned.
#[test]
fn takes_and_learn_off() {
    let major = tables(&[(0, &MAJOR)]);
    let mut m = module(&[(Markov::SPAN, 11.0), (Markov::LEARN, 1.0)]);
    teach(&mut *m, &major, &[0.0, 200.0]);
    m.set_param(Markov::LEARN, 0.0);
    teach(&mut *m, &major, &[700.0, 900.0]);
    assert_eq!(state(&*m).chain.moves(), 1, "Learn off learns nothing");
    m.set_param(Markov::LEARN, 1.0);
    teach(&mut *m, &major, &[400.0, 500.0]);
    let chain = &state(&*m).chain;
    assert_eq!(chain.count(1, 2), 0, "no move joins the takes");
    assert_eq!(chain.moves(), 2);
}

/// The readout names the style, the scale's colour, the degree and note,
/// and what was learned.
#[test]
fn the_readout_says_what_it_plays() {
    let read = |displays: &[f32], style: f32| {
        let mut params: Vec<f32> = MARKOV.params.iter().map(|p| p.default).collect();
        params[Markov::STYLE] = style;
        degree_text(&kudelma_core::PanelRead {
            data: &[],
            displays,
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    assert_eq!(read(&[5.0, cents(700.0), 0.0, 1.0], 0.0), "Folk, major · degree 5, G4");
    assert_eq!(
        read(&[1.0, cents(-300.0), 12.0, 0.0], 1.0),
        "Hymn, minor · degree 1, A3 · learned 12 moves, not saved"
    );
    assert_eq!(read(&[0.0, 0.0, 1.0, 3.0], 4.0), "Even · 1 learned move set aside");
    assert_eq!(
        read(&[5.0, cents(688.0), 0.0, 1.0], 0.0),
        "Folk, major · degree 5, G4 \u{2212}12¢"
    );
}

/// One frame at a time plays the same as one block.
#[test]
fn one_frame_at_a_time_plays_the_same() {
    let major = tables(&[(0, &MAJOR)]);
    let frames = 600;
    let clock = pulses(frames);
    let silent = vec![0.0; frames];
    let block = process(&mut *module(&[]), &major, &silent, [&clock, &silent, &silent, &silent]);
    let mut m = module(&[]);
    let mut pitch = Vec::new();
    for i in 0..frames {
        let out = process(&mut *m, &major, &[0.0], [&clock[i..=i], &[0.0], &[0.0], &[0.0]]);
        pitch.push(out.pitch[0]);
    }
    assert_eq!(block.pitch, pitch);
}

/// The face's chain, read back through the read-out's words.
fn chain_of(m: &dyn Module) -> ChainState {
    let mut out = vec![0; words::LEN];
    m.readout(&mut out);
    chain_state(&out)
}

/// The read-out carries the register, the chances out of the note now as
/// the pick weighs them, the learned moves while they apply, the note now,
/// and the note heard while learning (module-faces.md, The chain form).
#[test]
fn the_readout_carries_the_register_and_the_chances() {
    let tables = tables(&[(0, &MAJOR)]);
    let mut m = module(&[]);
    assert_eq!(chain_of(&*m), ChainState::default());
    let before = m.readout_version();
    line(&mut *m, &tables, 0.0, 1);
    assert_ne!(m.readout_version(), before, "a step changes the read-out");
    let chain = chain_of(&*m);
    // C4 to C6 in C major: 15 notes, and the first step is C5.
    assert_eq!(chain.notes, 15);
    assert_eq!(chain.cents[..3], [0, 200, 400]);
    assert_eq!(chain.now, Some(7));
    let total: u32 = chain.chances[..15].iter().map(|&c| u32::from(c)).sum();
    assert!((995..=1005).contains(&total), "{total}");
    let step = chain.chances[6].max(chain.chances[8]);
    assert!(step > chain.chances[0], "a step outweighs a leap of an octave");
    assert!(chain.counts.iter().flatten().all(|&c| c == 0));
}

/// Learned moves show while they apply, and the note heard shows while
/// learning.
#[test]
fn the_readout_shows_learned_moves_and_the_note_heard() {
    let tables = tables(&[(0, &MAJOR)]);
    let mut m = module(&[(Markov::LEARN, 1.0)]);
    teach(&mut *m, &tables, &[1200.0, 1400.0, 1200.0, 1400.0]);
    line(&mut *m, &tables, 0.0, 1);
    let chain = chain_of(&*m);
    assert!(chain.learning);
    assert_eq!(chain.heard, Some(8));
    assert_eq!(chain.counts[7][8], 2);
    assert_eq!(chain.counts[8][7], 1);
}

/// A step into a register with no scale note says so in the read-out.
#[test]
fn the_readout_says_when_the_register_is_empty() {
    // C alone, with a register of C#4 to F#4: no C.
    let tables = tables(&[(0, &[0])]);
    let mut m = module(&[(Markov::LOWEST, 1.0), (Markov::SPAN, 5.0)]);
    assert!(!chain_of(&*m).empty);
    steps(&mut *m, &tables, 0.0, 1);
    let chain = chain_of(&*m);
    assert!(chain.empty);
    assert_eq!(chain.notes, 0);
}
