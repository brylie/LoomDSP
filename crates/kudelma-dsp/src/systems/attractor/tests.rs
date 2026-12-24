use super::*;

/// Runs Lorenz one step per call for `steps` steps.
fn lorenz_run(a: &mut Attractor, chaos: f64, steps: usize) -> Vec<Point> {
    (0..steps).map(|_| a.lorenz(1.0, chaos)).collect()
}

/// The ends of Chaos are the settings named in the papers.
#[test]
fn chaos_ends_are_the_classic_settings() {
    assert_eq!(rho(1.0), 28.0);
    assert_eq!(rho(0.0), 14.0);
    assert_eq!(henon_a(1.0), 1.4);
    assert_eq!(henon_a(0.0), 0.2);
    assert_eq!(rho(f64::NAN), 28.0);
    assert_eq!(henon_a(-3.0), 0.2);
}

/// At ρ = 14 Lorenz settles on a still point, `x = y = ±sqrt(β (ρ - 1))`,
/// `z = ρ - 1` (Strogatz, chapter 9).
#[test]
fn lorenz_settles_at_low_chaos() {
    let mut a = Attractor::new();
    let p = *lorenz_run(&mut a, 0.0, 128 * 200).last().unwrap();
    let c = (8.0 / 3.0 * 13.0_f64).sqrt();
    assert!((p.x.abs() - c).abs() < 1e-6, "{p:?}");
    assert!((p.z - 13.0).abs() < 1e-6, "{p:?}");
}

/// At ρ = 28 Lorenz visits both lobes, stays in its box, and its `z`
/// maxima come as Lorenz saw: roughly one per turn round a lobe.
#[test]
fn lorenz_is_chaotic_at_full_chaos() {
    let mut a = Attractor::new();
    let path = lorenz_run(&mut a, 1.0, 128 * 50);
    assert!(path.iter().any(|p| p.x > 5.0) && path.iter().any(|p| p.x < -5.0));
    assert!(
        path.iter()
            .all(|p| p.x.abs() < 25.0 && p.y.abs() < 35.0 && (0.0..55.0).contains(&p.z))
    );
    let maxima: Vec<f64> = path.iter().filter(|p| p.step).map(|p| p.z).collect();
    assert!((30..90).contains(&maxima.len()), "{}", maxima.len());
    assert!(maxima.iter().all(|&z| z > 25.0), "{maxima:?}");
}

/// A Lorenz step event marks a real maximum: `z` rose into it and falls
/// after it.
#[test]
fn lorenz_steps_are_maxima_of_z() {
    let mut a = Attractor::new();
    let path = lorenz_run(&mut a, 1.0, 128 * 20);
    for i in 2..path.len() - 1 {
        if path[i].step {
            assert!(path[i - 1].z >= path[i - 2].z && path[i].z < path[i - 1].z, "at {i}");
        }
    }
}

/// Hénon at low Chaos settles on its still point, the root of
/// `x = 1 - a x^2 + b x`; at full Chaos it stays on its attractor's box.
#[test]
fn henon_settles_then_wanders() {
    let mut a = Attractor::new();
    let mut p = a.henon(0.0);
    for _ in 0..2_000 {
        p = a.henon(0.0);
    }
    let (aa, b): (f64, f64) = (0.2, 0.3);
    let fixed = ((b - 1.0) + ((1.0 - b) * (1.0 - b) + 4.0 * aa).sqrt()) / (2.0 * aa);
    assert!((p.x - fixed).abs() < 1e-9, "{} against {fixed}", p.x);
    let mut a = Attractor::new();
    let xs: Vec<f64> = (0..5_000).map(|_| a.henon(1.0).x).collect();
    assert!(xs.iter().all(|x| x.abs() < 1.5));
    assert!(xs.iter().any(|&x| x > 1.0) && xs.iter().any(|&x| x < -1.0));
}

/// Hénon passes through a cycle of 2 between still and chaos: at a = 0.8
/// (Chaos 0.5) it alternates between two values.
#[test]
fn henon_has_a_cycle_of_two() {
    let mut a = Attractor::new();
    for _ in 0..4_000 {
        a.henon(0.5);
    }
    let (p, q, r) = (a.henon(0.5).x, a.henon(0.5).x, a.henon(0.5).x);
    assert!((p - r).abs() < 1e-9 && (p - q).abs() > 0.1, "{p} {q} {r}");
}

/// Reset puts both systems back at their starts, and a run repeats exactly.
#[test]
fn reset_repeats_exactly() {
    let mut a = Attractor::new();
    let first = lorenz_run(&mut a, 1.0, 1_000);
    a.reset();
    let again = lorenz_run(&mut a, 1.0, 1_000);
    assert_eq!(first, again);
}
