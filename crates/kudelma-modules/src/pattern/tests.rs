use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{output_high, run};

const RATE: f32 = 48_000.0;

/// An Escape-Time Fractal with these parameters set and reset.
fn make(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = ESCAPE_TIME.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 64,
    });
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// Renders `frames` frames with the probe held at (`x`, `y`), in blocks of
/// 64, and returns the four outputs.
fn render(m: &mut dyn Module, x: f32, y: f32, frames: usize) -> [Vec<f32>; 4] {
    let mut outs: [Vec<f32>; 4] = core::array::from_fn(|_| vec![0.0; frames]);
    let (xs, ys) = (vec![x; frames], vec![y; frames]);
    for start in (0..frames).step_by(64) {
        let end = (start + 64).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(
            m,
            RATE,
            &[&xs[start..end], &ys[start..end]],
            &[true, true],
            &mut slices,
            &[],
        );
    }
    outs
}

/// With Centre at 0 and Zoom 2, X at 1 reads c = 1, which escapes on the
/// third step; at 1,000 steps per second the first escape is at frame 144
/// (three steps of 48 frames), and the count is the 2 steps that stayed,
/// over Limit.
#[test]
fn one_escapes_on_the_third_step_at_the_rate() {
    let mut m = make(&[
        (param!(ESCAPE_TIME, "centre_x"), 0.0),
        (param!(ESCAPE_TIME, "zoom"), 2.0),
        (param!(ESCAPE_TIME, "rate"), 1_000.0),
        (param!(ESCAPE_TIME, "limit"), 16.0),
    ]);
    let [count, escape, _, _] = render(m.as_mut(), 1.0, 0.0, 4_800);
    let fires: Vec<usize> = (0..escape.len()).filter(|&i| output_high(escape[i])).collect();
    assert_eq!(fires[0], 143);
    assert_eq!(fires[1] - fires[0], 144);
    assert_eq!(count[143], 2.0 / 16.0);
    assert_eq!(count[142], 0.0);
}

/// The default view's middle, c = -0.5, is inside the set: Count goes to 1
/// after Limit steps and Escape never fires.
#[test]
fn the_middle_is_inside() {
    let mut m = make(&[
        (param!(ESCAPE_TIME, "rate"), 2_000.0),
        (param!(ESCAPE_TIME, "limit"), 8.0),
    ]);
    let [count, escape, orbit_x, orbit_y] = render(m.as_mut(), 0.0, 0.0, 4_800);
    assert!(!escape.iter().any(|&v| output_high(v)));
    assert_eq!(*count.last().unwrap(), 1.0);
    assert!(orbit_x.iter().chain(&orbit_y).all(|v| (-1.0..=1.0).contains(v)));
}

/// Julia with constant 0 is the unit circle: a point at 0.9 stays inside,
/// one at 1.1 escapes. At Zoom 1 the inputs span 2 units each way.
#[test]
fn julia_reads_its_own_constant() {
    let julia = [
        (param!(ESCAPE_TIME, "set"), OWN_C as f32),
        (param!(ESCAPE_TIME, "centre_x"), 0.0),
        (param!(ESCAPE_TIME, "julia_x"), 0.0),
        (param!(ESCAPE_TIME, "julia_y"), 0.0),
        (param!(ESCAPE_TIME, "rate"), 2_000.0),
    ];
    let [_, escape, _, _] = render(make(&julia).as_mut(), 0.45, 0.0, 9_600);
    assert!(!escape.iter().any(|&v| output_high(v)));
    let [_, escape, _, _] = render(make(&julia).as_mut(), 0.55, 0.0, 9_600);
    assert!(escape.iter().any(|&v| output_high(v)));
}

/// A named Julia set uses its own number, whatever Julia X and Y say. The
/// Dendrite adds `i`: from 0 the orbit is 0, i, -1 + i, -i, -1 + i, ... and
/// never escapes; from 1 it is 1, 1 + i, 3i, -9 + i and escapes.
#[test]
fn a_named_set_uses_its_own_number() {
    let dendrite = [
        (param!(ESCAPE_TIME, "set"), 2.0),
        (param!(ESCAPE_TIME, "centre_x"), 0.0),
        (param!(ESCAPE_TIME, "julia_x"), 0.0),
        (param!(ESCAPE_TIME, "julia_y"), 0.0),
        (param!(ESCAPE_TIME, "rate"), 2_000.0),
    ];
    let [count, escape, _, _] = render(make(&dendrite).as_mut(), 0.0, 0.0, 9_600);
    assert!(!escape.iter().any(|&v| output_high(v)));
    assert_eq!(*count.last().unwrap(), 1.0);
    let [_, escape, _, _] = render(make(&dendrite).as_mut(), 0.5, 0.0, 9_600);
    assert!(escape.iter().any(|&v| output_high(v)));
}

/// The Count readout writes two decimals, and "1.00, inside" for an orbit
/// that stayed inside.
#[test]
fn the_count_readout_says_inside() {
    let read = |count: f32| {
        let displays = [0.0, count];
        let params: Vec<f32> = ESCAPE_TIME.params.iter().map(|p| p.default).collect();
        count_text(&PanelRead {
            data: &[],
            displays: &displays,
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    assert_eq!(read(0.421_875), "0.42");
    assert_eq!(read(1.0), "1.00, inside");
    assert_eq!(read(f32::NAN), "--");
}

/// Each named Julia set's number is the one its name says, worked out from
/// first principles: Rabbit solves `c^3 + 2c^2 + c + 1 = 0`, the orbit of 0
/// under Dendrite lands on a cycle of 2, San Marco is where the cardioid
/// meets the period-2 disc, and Siegel disk is on the cardioid's edge at the
/// golden-mean angle.
#[test]
fn the_named_sets_are_worked_out() {
    let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let add = |a: (f64, f64), b: (f64, f64)| (a.0 + b.0, a.1 + b.1);
    let [rabbit, dendrite, san_marco, siegel] = NAMED;

    let r2 = mul(rabbit, rabbit);
    let r3 = mul(r2, rabbit);
    let p = add(add(add(r3, (2.0 * r2.0, 2.0 * r2.1)), rabbit), (1.0, 0.0));
    assert!(p.0.hypot(p.1) < 1e-15, "{p:?}");
    assert!(rabbit.1 > 0.0);

    let mut z = (0.0, 0.0);
    let mut orbit = Vec::new();
    for _ in 0..5 {
        z = add(mul(z, z), dendrite);
        orbit.push(z);
    }
    assert_eq!(orbit, [(0.0, 1.0), (-1.0, 1.0), (0.0, -1.0), (-1.0, 1.0), (0.0, -1.0)]);

    // The cardioid's edge is c = e^(iθ)/2 - e^(2iθ)/4; at θ = π that is
    // -1/2 - 1/4, and the period-2 disc is centred on -1 with radius 1/4.
    assert_eq!(san_marco, (-0.75, 0.0));
    assert_eq!(san_marco.0 - (-1.0), 0.25);

    let theta = 2.0 * core::f64::consts::PI * (5f64.sqrt() - 1.0) / 2.0;
    let edge = (
        theta.cos() / 2.0 - (2.0 * theta).cos() / 4.0,
        theta.sin() / 2.0 - (2.0 * theta).sin() / 4.0,
    );
    assert!(
        (edge.0 - siegel.0).abs() < 1e-12 && (edge.1 - siegel.1).abs() < 1e-12,
        "{edge:?}"
    );
}

/// The scope shows a whole orbit at the highest Limit, one dot per step,
/// since an orbit's steps are points and not a path (living-systems.md,
/// Escape-time fractal, rule 4).
#[test]
fn the_scope_shows_a_whole_orbit_as_dots() {
    let scope = ESCAPE_TIME.panel.widgets.iter().find_map(|w| match w.kind {
        kudelma_core::WidgetKind::XyScope { trail, dots, .. } => Some((trail, dots)),
        _ => None,
    });
    let (trail, dots) = scope.expect("the panel has an XY scope");
    assert!(dots, "the steps are dots");
    let trail = trail.expect("the scope keeps a trail of its own");
    let rate = &ESCAPE_TIME.params[param_index!(ESCAPE_TIME, "rate")];
    let limit = &ESCAPE_TIME.params[param_index!(ESCAPE_TIME, "limit")];
    assert_eq!(trail.rate, rate.name);
    for hz in [rate.default, rate.max] {
        let steps = trail.seconds(hz) * hz;
        assert!(steps >= limit.max, "{hz} Hz shows {steps} steps");
    }
}
