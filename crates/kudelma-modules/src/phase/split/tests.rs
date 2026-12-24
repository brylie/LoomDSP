use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::signal::WrapDetector;
use kudelma_core::testing::run;

/// A Phase Split with `parts` parts, as the `Controller` starts one.
fn module(parts: f32) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = SPLIT.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 4_096,
    });
    m.set_param(PhaseSplit::PARTS, parts);
    m
}

/// Every output of `module` over a cabled phase, in one block.
fn outputs(m: &mut dyn Module, phase: &[f32]) -> Vec<Vec<f32>> {
    let mut outs = vec![vec![0.0; phase.len()]; SPLIT.outputs.len()];
    let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run(m, 48_000.0, &[phase], &[true], &mut refs, &[]);
    outs
}

/// A ramp from 0 up to 1 over `frames` frames.
fn ramp(frames: usize) -> Vec<f32> {
    (0..frames).map(|i| i as f32 / frames as f32).collect()
}

/// For every count of parts, the part's output runs `p × N − k` across its
/// part, every other output reads 0, and outputs past the count stay at 0.
#[test]
fn each_output_runs_across_its_own_part_only() {
    let phase = ramp(960);
    for parts in 2..=8 {
        let outs = outputs(module(parts as f32).as_mut(), &phase);
        for (i, &p) in phase.iter().enumerate() {
            let place = f64::from(p) * parts as f64;
            let k = (place.floor() as usize).min(parts - 1);
            let within = (place - k as f64) as f32;
            assert_eq!(outs[PhaseSplit::PART_PHASE_OUT][i], within, "parts {parts}, frame {i}");
            for n in 0..PARTS_MAX {
                let want = if n == k { within } else { 0.0 };
                assert_eq!(
                    outs[PhaseSplit::PHASE1_OUT + n][i],
                    want,
                    "parts {parts}, output {n}, frame {i}"
                );
            }
        }
    }
}

/// A Phase Trigger on part K's output fires once per cycle, on the frame the
/// next part starts: the end of part K, never its start.
#[test]
fn a_phase_trigger_on_a_part_fires_at_its_end() {
    let phase: Vec<f32> = ramp(400).into_iter().cycle().take(1200).collect();
    let outs = outputs(module(4.0).as_mut(), &phase);
    for k in 0..4 {
        let mut wrap = WrapDetector::new();
        let fired: Vec<usize> = (0..phase.len())
            .filter(|&i| wrap.wrapped(outs[PhaseSplit::PHASE1_OUT + k][i]))
            // Frame 0 is at exactly 0, which a Phase Trigger's first frame
            // fires on whatever drives it.
            .filter(|&i| i > 0)
            .collect();
        // Part k ends where part k + 1 begins: frame 100 × (k + 1) of each
        // cycle; the last part ends at the wrap.
        let end = 100 * (k + 1) % 400;
        let want: Vec<usize> = (0..3).map(|c| c * 400 + end).filter(|&f| f > 0 && f < 1200).collect();
        assert_eq!(fired, want, "part {}", k + 1);
    }
}

/// The part output, read back by a reader of N steps, gives the part.
#[test]
fn the_part_reads_back_as_its_number() {
    for parts in 2..=8usize {
        let phase = ramp(parts * 50);
        let outs = outputs(module(parts as f32).as_mut(), &phase);
        for (i, &p) in phase.iter().enumerate() {
            let read = (outs[PhaseSplit::PART_NUMBER_OUT][i] * parts as f32) as usize;
            assert_eq!(read, split(p, parts).0, "parts {parts}, frame {i}");
        }
    }
}

/// A phase that is not finite reads as 0, and one outside 0 to 1 wraps.
#[test]
fn a_bad_or_large_phase_is_held_in_range() {
    assert_eq!(split(f32::NAN, 4), (0, 0.0));
    assert_eq!(split(1.25, 4), (1, 0.0));
    assert_eq!(split(-0.25, 4), (3, 0.0));
    let (_, within) = split(1.0_f32.next_down(), 3);
    assert!(within < 1.0);
}

/// A parameter index other than `parts` changes nothing.
#[test]
fn an_unknown_parameter_changes_nothing() {
    let phase = ramp(1_200);
    let mut changed = module(3.0);
    changed.set_param(SPLIT.params.len(), 8.0);
    assert_eq!(outputs(changed.as_mut(), &phase), outputs(module(3.0).as_mut(), &phase));
}
