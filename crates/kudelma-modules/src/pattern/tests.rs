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

/// With Centre X at 0.5, so the view's middle is c = 0, and Zoom 2, X at 1 reads c = 1, which escapes on the
/// third step; at 1,000 steps per second the first escape is at frame 144
/// (three steps of 48 frames), and the count is the 2 steps that stayed,
/// over Limit.
#[test]
fn one_escapes_on_the_third_step_at_the_rate() {
    let mut m = make(&[
        (param!(ESCAPE_TIME, "centre_x"), 0.5),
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

/// With Centre at its default the point stands on each set's own middle:
/// -0.5 for Mandelbrot, and 0 for every Julia set. Centre X reaches the
/// whole Mandelbrot set, from -2 to 1/4 on the real line.
#[test]
fn centre_counts_from_the_sets_own_middle() {
    for (choice, own) in [(0.0, -0.5), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0), (4.0, 0.0), (5.0, 0.0)] {
        for (centre, place) in [(0.0, own), (0.25, own + 0.25)] {
            let mut m = EscapeTimeFractal::new(&ModuleConfig {
                sample_rate: RATE,
                max_block: 64,
            });
            m.params[EscapeTimeFractal::SET] = choice;
            m.params[EscapeTimeFractal::CENTRE_X] = centre;
            let _ = render(&mut m, 0.0, 0.0, 64);
            assert_eq!(m.point, (place, 0.0), "set {choice}, Centre X {centre}");
            let view = fractal_face::view(&m.params);
            assert_eq!(fractal_face::seen(&view, m.point), [0.0, 0.0], "the picture agrees");
        }
    }
    let reach = &ESCAPE_TIME.params[EscapeTimeFractal::CENTRE_X];
    let from = middle(Set::Mandelbrot);
    assert!(from + f64::from(reach.min) <= -2.0 && from + f64::from(reach.max) >= 0.25);
}

/// Julia with constant 0 is the unit circle: a point at 0.9 stays inside,
/// one at 1.1 escapes. At Zoom 1 the inputs span 2 units each way.
#[test]
fn julia_reads_its_own_constant() {
    let julia = [
        (param!(ESCAPE_TIME, "set"), OWN_C as f32),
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

/// The X and Y settings add to the jacks, and the sum stays in the view.
#[test]
fn the_settings_add_to_the_jacks() {
    let still = |x: f32, y: f32, jacks: [f32; 2]| {
        let mut m = make(&[(param!(ESCAPE_TIME, "x"), x), (param!(ESCAPE_TIME, "y"), y)]);
        render(m.as_mut(), jacks[0], jacks[1], 4_800)
    };
    assert_eq!(still(0.5, 0.25, [0.0, 0.0]), still(0.0, 0.0, [0.5, 0.25]));
    assert_eq!(still(0.75, 0.0, [0.75, 0.0]), still(0.0, 0.0, [1.0, 0.0]));
    assert_eq!(still(0.5, 0.25, [f32::NAN, 0.0]), still(0.5, 0.25, [0.0, 0.0]));
}

/// The face gets whole pictures, about 60 a second: the point, then the
/// orbit's 32 last places. Asking changes nothing the module plays.
#[test]
fn the_face_gets_the_point_and_its_orbit() {
    let set = [(param!(ESCAPE_TIME, "x"), -0.125), (param!(ESCAPE_TIME, "rate"), 100.0)];
    let (mut m, mut twin) = (make(&set), make(&set));
    let mut points = Vec::new();
    for _ in 0..RATE as usize / 64 {
        let heard = render(m.as_mut(), 0.0, 0.0, 64);
        assert_eq!(heard, render(twin.as_mut(), 0.0, 0.0, 64));
        m.state_points(&mut StateSink::new(&mut |point, _| points.push(point)));
    }
    let whole = fractal_face::PLACES + 1;
    assert_eq!(points.len() % whole, 0);
    assert!((50..=60).contains(&(points.len() / whole)));
    assert!(points.chunks(whole).all(|picture| picture[0] == [-0.125, 0.0]));
    let last = &points[points.len() - whole..];
    assert!(
        last[1..].iter().all(|p| p[0].is_finite()),
        "the orbit settles slowly, so its places fill"
    );
}
