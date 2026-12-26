use super::*;
use kudelma_core::{Lane, SlotData, Step};

/// The parameters at their defaults, with these changed.
fn params(changed: &[(usize, f32)]) -> Vec<f32> {
    let mut params = ADDITIVE.default_params();
    for &(index, value) in changed {
        params[index] = value;
    }
    params
}

/// The default drawing.
fn saw() -> std::sync::Arc<Pattern> {
    match SlotData::played_default(&ADDITIVE.data[Additive::LEVELS]) {
        SlotData::Pattern(pattern) => pattern,
        other => panic!("a pattern slot holds {other:?}"),
    }
}

/// The default picture is a saw that starts and ends at 0, rises between as
/// the Saw does, peaks near 1.2, and stays inside the plot.
#[test]
fn the_default_picture_is_a_saw_inside_the_plot() {
    let points = cycle(&params(&[]), &saw(), STEPS);
    assert_eq!(points.len(), STEPS + 1);
    assert!(points[0].abs() < 1e-6 && points[STEPS].abs() < 1e-4);
    assert!(points[STEPS / 4] < -0.4 && points[3 * STEPS / 4] > 0.4, "it rises");
    let peak = points.iter().fold(0.0_f32, |m, y| m.max(y.abs()));
    assert!((1.1..1.25).contains(&peak), "{peak}");
}

/// The picture moves with the drawing, Slope, Balance, and Partials, and not
/// with Stretch or Drift (rule 16).
#[test]
fn the_picture_follows_what_the_bars_make() {
    let at = |changed: &[(usize, f32)]| cycle(&params(changed), &saw(), STEPS);
    let still = at(&[]);
    for (index, value) in [
        (Additive::SLOPE, -1.0),
        (Additive::BALANCE, 0.5),
        (Additive::PARTIALS, 4.0),
    ] {
        assert_ne!(at(&[(index, value)]), still, "{}", ADDITIVE.params[index].name);
    }
    for index in [Additive::STRETCH, Additive::DRIFT] {
        assert_eq!(at(&[(index, 1.0)]), still, "{}", ADDITIVE.params[index].name);
    }
    let one = vec![Lane::Steps(vec![Step {
        value: 1.0,
        ..Step::DEFAULT
    }])];
    let sine = cycle(&params(&[]), &Pattern::new(one, Vec::new()).0, STEPS);
    assert!((sine[STEPS / 4] + core::f32::consts::FRAC_2_PI).abs() < 1e-5);
}

/// The words show while Stretch or Drift is up, as Drift is on a new
/// Additive, and while the partials glide back, and at no other time.
#[test]
fn the_words_show_only_while_the_partials_are_apart() {
    let said = |changed: &[(usize, f32)], apart: f32| {
        words(&PanelRead {
            displays: &[apart],
            params: &params(changed),
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            data: &[],
            link: None,
        })
    };
    let still = (Additive::DRIFT, 0.0);
    assert_eq!(said(&[], 0.0), "Partials in line");
    assert_eq!(said(&[still], 0.0), "");
    assert_eq!(said(&[still], 1.0), "Partials in line");
    assert_eq!(said(&[still, (Additive::STRETCH, 0.1)], 0.0), "Partials in line");
}
