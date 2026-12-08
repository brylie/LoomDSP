use super::Fading;

/// A side that only names its setting, and counts how often it was loaded.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Setting {
    name: u32,
    loads: u32,
}

/// A side playing `name`, never loaded.
fn setting(name: u32) -> Setting {
    Setting { name, loads: 0 }
}

/// The side to move toward for `name`, loading a copy named `name`.
fn toward(fading: &mut Fading<Setting>, name: u32) -> usize {
    fading.target(
        |side| side.name == name,
        |playing| Setting {
            name,
            loads: playing.loads + 1,
        },
    )
}

/// Runs `frames` frames toward `name`.
fn run(fading: &mut Fading<Setting>, name: u32, frames: usize) {
    for _ in 0..frames {
        let target = toward(fading, name);
        fading.tick(target);
    }
}

/// The setting playing stays, with no fade and no load.
#[test]
fn the_setting_playing_stays() {
    let mut fading = Fading::new(setting(1), 4);
    run(&mut fading, 1, 10);
    assert!(!fading.is_fading());
    assert_eq!(*fading.side(fading.member()), setting(1));
}

/// A new setting loads the other side from the one playing, and a linear
/// fade over its length moves to it, from a gain of 0 on its first frame.
#[test]
fn a_new_setting_loads_the_other_side_and_fades_linearly() {
    let mut fading = Fading::new(setting(1), 4);
    let target = toward(&mut fading, 2);
    assert_eq!(*fading.side(target), Setting { name: 2, loads: 1 });
    let mut gains = Vec::new();
    for _ in 0..5 {
        let target = toward(&mut fading, 2);
        let blend = fading.tick(target);
        gains.push(blend.gain_to);
    }
    assert_eq!(gains, [0.0, 0.25, 0.5, 0.75, 1.0]);
    assert!(!fading.is_fading());
    assert_eq!(fading.side(fading.member()).name, 2);
}

/// A change back during a fade turns it around without loading again.
#[test]
fn a_change_back_turns_the_fade_around() {
    let mut fading = Fading::new(setting(1), 4);
    run(&mut fading, 2, 1);
    assert!(fading.is_fading());
    run(&mut fading, 1, 1);
    assert_eq!(fading.side(fading.member()).name, 1);
    run(&mut fading, 1, 4);
    assert!(!fading.is_fading());
    assert_eq!(*fading.side(fading.member()), setting(1));
}

/// A third setting waits until the fade ends, then fades from the latest.
#[test]
fn a_third_setting_waits_for_the_fade() {
    let mut fading = Fading::new(setting(1), 4);
    run(&mut fading, 2, 2);
    run(&mut fading, 3, 2);
    assert_eq!(fading.side(fading.member()).name, 2, "the first fade ends first");
    run(&mut fading, 3, 1);
    assert!(fading.is_fading());
    assert_eq!(*fading.side(fading.member()), Setting { name: 3, loads: 2 });
}

/// Reset plays the side given alone, with no fade.
#[test]
fn reset_plays_one_side() {
    let mut fading = Fading::new(setting(1), 4);
    run(&mut fading, 2, 1);
    fading.reset(setting(5));
    assert!(!fading.is_fading());
    assert_eq!(*fading.side(0), setting(5));
    assert_eq!(*fading.side(1), setting(5));
}
