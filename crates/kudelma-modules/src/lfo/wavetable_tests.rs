//! The LFO's Wavetable shape (`docs/design/wavetables.md`, The LFO's
//! Wavetable shape).

use super::*;
use kudelma_core::{SlotData, data, param};
use kudelma_test::{Harness, Signal};

/// The LFO at `shape`, with the table `table`.
fn lfo(shape: f32, table: kudelma_core::Builtin) -> Harness {
    Harness::new(&LFO)
        .seconds(0.5)
        .param(param!(LFO, "rate"), 7.0)
        .param(param!(LFO, "shape"), shape)
        .data(data!(LFO, "table"), SlotData::Builtin(table))
}

/// The most two renders' four wave outputs differ by.
fn most_apart(a: &kudelma_test::Render, b: &kudelma_test::Render) -> f32 {
    a.outputs()[..4]
        .iter()
        .zip(&b.outputs()[..4])
        .flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a - b).abs()))
        .fold(0.0, f32::max)
}

/// Basic's first frame is a sine that rises through its middle at phase 0,
/// as the LFO's Sine does, so on all four outputs the Wavetable shape plays
/// the Sine shape, each output its quarter cycle ahead.
#[test]
fn basic_plays_the_sine_on_every_output() {
    let table = lfo(5.0, kudelma_core::Builtin::Basic).render();
    let sine = lfo(0.0, kudelma_core::Builtin::Basic).render();
    assert!(table.outputs()[1].iter().any(|&v| v > 0.9), "out90 moves");
    let most = most_apart(&table, &sine);
    assert!(most < 1e-3, "{most}");
}

/// Synced, it follows the bar phase of the transport, as the Sine shape
/// does.
#[test]
fn synced_it_follows_the_transport() {
    let synced = |shape| {
        lfo(shape, kudelma_core::Builtin::Basic)
            .param(param!(LFO, "rate_mode"), 2.0)
            .transport(kudelma_core::TransportSettings {
                running: true,
                tempo: 480.0,
                ..kudelma_core::TransportSettings::default()
            })
            .render()
    };
    let (table, sine) = (synced(5.0), synced(0.0));
    assert!(
        table.outputs()[0].iter().any(|&v| v.abs() > 0.5),
        "it moves with the bar"
    );
    let most = most_apart(&table, &sine);
    assert!(most < 1e-3, "{most}");
}

/// The same output at every block size: between frames, with the position
/// and the shape changed while it plays, across the edge of the Wavetable
/// shape both ways, and driven by a phase cable.
#[test]
fn block_sizes_give_the_same_output() {
    let harmonics = || lfo(5.0, kudelma_core::Builtin::Harmonics).param(param!(LFO, "position"), 0.37);
    harmonics().check_block_sizes();
    harmonics()
        .param_at(0.1, param!(LFO, "position"), 0.9)
        .param_at(0.2, param!(LFO, "shape"), 2.0)
        .param_at(0.3, param!(LFO, "shape"), 5.0)
        .check_block_sizes();
    harmonics()
        .input(kudelma_core::input!(LFO, "phase"), Signal::phase(3.0))
        .check_block_sizes();
}

/// `reset` and `copy_state_from` give the output of a fresh module and of
/// one that kept running, with the readers' state.
#[test]
fn reset_and_copy_state_hold() {
    let harness = lfo(5.0, kudelma_core::Builtin::PulseWidth).param(param!(LFO, "position"), 0.5);
    harness.check_reset();
    assert!(harness.check_copy_state(1_000));
}

/// A step of `position` glides over 5 ms, and the module says so (ADR-0022).
#[test]
fn position_glides_and_says_so() {
    let ModuleRole::Dsp(create) = LFO.role else {
        unreachable!("a DSP module")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    module.reset();
    assert_eq!(module.param_glide(Lfo::POSITION), None);
    module.set_param(Lfo::POSITION, 1.0);
    assert!(module.param_glide(Lfo::POSITION).is_some());
}

/// Position and the table show on the Wavetable shape only.
#[test]
fn position_and_the_table_show_on_the_wavetable_shape_only() {
    let mut values: Vec<f32> = LFO.params.iter().map(|p| p.default).collect();
    for shape in 0..=5 {
        values[Lfo::SHAPE] = shape as f32;
        let shown = shape == 5;
        assert_eq!(LFO.is_shown(Lfo::POSITION, &values), shown, "{shape}");
        assert_eq!(LFO.is_slot_shown(Lfo::TABLE, &values), shown, "{shape}");
    }
}

/// The face's words name the table and the two frames Position mixes: by
/// name for Basic, by number for the others, and one frame alone on a
/// frame. A slot at its default reads Basic. Off the Wavetable shape they
/// say nothing.
#[test]
fn the_words_name_the_table_and_its_frames() {
    let text = |data: &[SlotData], at: f32| {
        let mut params: Vec<f32> = LFO.params.iter().map(|p| p.default).collect();
        params[Lfo::SHAPE] = 5.0;
        params[Lfo::POSITION] = at;
        table_text(&kudelma_core::PanelRead {
            displays: &[],
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            data,
            link: None,
        })
    };
    assert_eq!(text(&[SlotData::Empty], 0.5), "Basic · triangle → ramp");
    assert_eq!(text(&[SlotData::Empty], 0.0), "Basic · sine");
    assert_eq!(text(&[SlotData::Empty], 1.0), "Basic · square");
    let harmonics = [SlotData::Builtin(kudelma_core::Builtin::Harmonics)];
    assert_eq!(text(&harmonics, 23.5 / 63.0), "Harmonics · 24 → 25");
    let pulse = [SlotData::Builtin(kudelma_core::Builtin::PulseWidth)];
    assert_eq!(text(&pulse, 0.0), "Pulse width · 1");
}

/// On every shape the shown widgets cover all ten rows, so the tile keeps
/// its size: the readout fills the preview's well on the Wavetable shape
/// (ADR-0030; wavetables.md, The LFO's Wavetable shape).
#[test]
fn the_tile_keeps_its_size_on_every_shape() {
    let mut values: Vec<f32> = LFO.params.iter().map(|p| p.default).collect();
    for shape in 0..=5 {
        values[Lfo::SHAPE] = shape as f32;
        let shown: Vec<_> = LFO
            .panel
            .widgets
            .iter()
            .filter(|w| LFO.is_widget_shown(w, &values))
            .collect();
        for row in 0..LFO.panel.height {
            let covered = shown.iter().any(|w| {
                let (_, h) = LFO.widget_size(w);
                w.y <= row && row < w.y + h
            });
            assert!(covered, "shape {shape} leaves row {row} empty");
        }
    }
}
