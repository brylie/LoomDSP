use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{output_high, run};

const RATE: f32 = 48_000.0;

/// Drifting Cells with these parameters set and reset.
fn make(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = VORONOI.role else {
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

/// Renders the probe path `xs`, `ys` and the reset gate `reset` in blocks of
/// 64, and returns the three outputs.
fn render(m: &mut dyn Module, xs: &[f32], ys: &[f32], reset: &[f32]) -> [Vec<f32>; 3] {
    let frames = xs.len();
    let mut outs: [Vec<f32>; 3] = core::array::from_fn(|_| vec![0.0; frames]);
    for start in (0..frames).step_by(64) {
        let end = (start + 64).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(
            m,
            RATE,
            &[&xs[start..end], &ys[start..end], &reset[start..end]],
            &[true, true, true],
            &mut slices,
            &[],
        );
    }
    outs
}

/// A probe sweep from -1 to 3 across X, so it wraps around the plane twice.
fn sweep(frames: usize) -> (Vec<f32>, Vec<f32>) {
    let xs = (0..frames).map(|i| -1.0 + 4.0 * i as f32 / frames as f32).collect();
    (xs, vec![0.25; frames])
}

/// The outputs are the plane's reading, scaled: Cell is the seed's number
/// over Seeds less 1, Edge is the distance times the square root of Seeds,
/// clamped to 1, and Cross fires on each change of cell.
#[test]
fn outputs_are_the_planes_reading_scaled() {
    let mut m = make(&[(param!(VORONOI, "seeds"), 5.0), (param!(VORONOI, "drift"), 2.0)]);
    let (xs, ys) = sweep(9_600);
    let [cell, edge, cross] = render(m.as_mut(), &xs, &ys, &vec![0.0; xs.len()]);
    let mut plane = Plane::new(VORONOI_STREAMS.word(1, 0, 0));
    let step = 2.0 / f64::from(RATE);
    for i in 0..xs.len() {
        let tick = plane.tick((f64::from(xs[i]), f64::from(ys[i])), 5, step);
        assert_eq!(cell[i], (tick.cell as f64 / 4.0) as f32, "cell at {i}");
        assert_eq!(edge[i], (tick.edge * 5f64.sqrt()).min(1.0) as f32, "edge at {i}");
        assert_eq!(output_high(cross[i]), tick.crossed, "cross at {i}");
    }
    assert!(cross.iter().filter(|&&v| output_high(v)).count() >= 4);
}

/// With two seeds the cell is only ever 0 or 1, and the edge stays in 0 to 1.
#[test]
fn two_seeds_give_two_cells() {
    let mut m = make(&[(param!(VORONOI, "seeds"), 2.0)]);
    let (xs, ys) = sweep(4_800);
    let [cell, edge, _] = render(m.as_mut(), &xs, &ys, &vec![0.0; xs.len()]);
    assert!(cell.iter().all(|&c| c == 0.0 || c == 1.0));
    assert!(cell.contains(&0.0) && cell.contains(&1.0));
    assert!(edge.iter().all(|e| (0.0..=1.0).contains(e)));
}

/// A rising edge at Reset puts the seed points back at their starts, so the
/// cells wander the same way again.
#[test]
fn reset_starts_the_wander_again() {
    let mut m = make(&[(param!(VORONOI, "drift"), 10.0)]);
    let frames = 4_800;
    let still = vec![0.1; 2 * frames];
    let mut reset = vec![0.0; 2 * frames];
    reset[frames..frames + 10].fill(1.0);
    let [_, edge, _] = render(m.as_mut(), &still, &still, &reset);
    assert_ne!(edge[1], edge[frames - 1], "the cells drift past a still probe");
    assert_eq!(edge[..frames], edge[frames..]);
}

/// The X and Y settings add to the jacks: a setting alone reads the plane as
/// the same value at the jack does, and at 0 it changes nothing.
#[test]
fn the_settings_add_to_the_jacks() {
    let still = |x: f32, y: f32, jacks: [f32; 2]| {
        let mut m = make(&[(param!(VORONOI, "x"), x), (param!(VORONOI, "y"), y)]);
        render(m.as_mut(), &vec![jacks[0]; 640], &vec![jacks[1]; 640], &vec![0.0; 640])
    };
    assert_eq!(still(0.5, -0.25, [0.0, 0.0]), still(0.0, 0.0, [0.5, -0.25]));
    assert_eq!(still(0.25, 0.5, [0.25, -0.75]), still(0.0, 0.0, [0.5, -0.25]));
    assert_eq!(still(0.5, -0.25, [f32::NAN, 0.0]), still(0.5, -0.25, [0.0, 0.0]));
}

/// The face gets one whole picture at a time, about 60 a second: a place for
/// each of the 16 seed points, those past Seeds not a number, then the probe,
/// wrapped onto the plane. Asking changes nothing the module plays.
#[test]
fn the_face_gets_whole_pictures() {
    let mut m = make(&[(param!(VORONOI, "seeds"), 3.0), (param!(VORONOI, "x"), 0.75)]);
    let mut twin = make(&[(param!(VORONOI, "seeds"), 3.0), (param!(VORONOI, "x"), 0.75)]);
    let (xs, zeros) = (vec![0.5; 64], vec![0.0; 64]);
    let mut points = Vec::new();
    for _ in 0..RATE as usize / 64 {
        let heard = render(m.as_mut(), &xs, &zeros, &zeros);
        assert_eq!(heard, render(twin.as_mut(), &xs, &zeros, &zeros));
        m.state_points(&mut StateSink::new(&mut |point, lost| {
            assert_eq!(lost, 0);
            points.push(point);
        }));
    }
    assert_eq!(points.len() % (MOST_SEEDS + 1), 0);
    let pictures = points.len() / (MOST_SEEDS + 1);
    assert!((50..=60).contains(&pictures), "{pictures} a second");
    for picture in points.chunks(MOST_SEEDS + 1) {
        assert_eq!(picture.iter().filter(|p| p[0].is_finite()).count(), 4);
        assert_eq!(picture[MOST_SEEDS], [-0.75, 0.0]);
    }
}
