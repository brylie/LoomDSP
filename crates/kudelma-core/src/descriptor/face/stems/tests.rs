use super::*;

/// What a module writes, the face reads back, and words nobody wrote, too
/// few of them, and numbers that are not finite give a body at rest.
#[test]
fn a_state_comes_back_from_its_words() {
    let mut state = StemsState {
        pitch: 0.125,
        ..StemsState::default()
    };
    for (tone, level) in state.levels.iter_mut().enumerate() {
        *level = 1.0 / (tone + 1) as f32;
    }
    let mut words = [0; StemsState::WORDS];
    state.write(&mut words);
    assert_eq!(StemsState::read(&words), state);
    assert_eq!(StemsState::read(&[0; StemsState::WORDS]), StemsState::default());
    assert_eq!(StemsState::read(&[]), StemsState::default());
    assert_eq!(
        StemsState::read(&[f32::NAN.to_bits(); StemsState::WORDS]),
        StemsState::default()
    );
}
