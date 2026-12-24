//! The tours in the patch library: one tune that goes round every instrument of a
//! module, a new one each bar. Their notes name the instruments in order, so
//! these tests check that order.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, SavedValue, create_engine};
use kudelma_modules::{io, math};
use kudelma_patch::{Patch, PatchModule};

/// One tour: its file, its tempo, and its instruments in the order its notes
/// give.
struct Tour {
    file: &'static str,
    tempo: f32,
    instruments: &'static [&'static str],
}

/// Every tour in the library.
const TOURS: [Tour; 3] = [
    Tour {
        file: "eight-bells-one-tune.ron",
        tempo: 88.0,
        instruments: &[
            "Marimba",
            "Xylophone",
            "Vibraphone",
            "Glockenspiel",
            "Tubular bells",
            "Singing bowl",
            "Kalimba",
            "Celesta",
        ],
    },
    Tour {
        file: "six-plucked-strings-one-tune.ron",
        tempo: 84.0,
        instruments: &["Nylon guitar", "Steel guitar", "Harp", "Lute", "Koto", "Kora"],
    },
    Tour {
        file: "six-bowed-strings-one-tune.ron",
        tempo: 72.0,
        instruments: &["Violin", "Viola", "Cello", "Double bass", "Viola da gamba", "Erhu"],
    },
];

/// The id given to a module a test adds.
const ADDED: u32 = 99;

/// The left channel of `patch`, output safety off.
fn play(patch: &Patch, frames: usize) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    render(&mut parts, frames, 512, &[]).0
}

/// The row of instruments is at its first value in the first bar, and moves up
/// by one instrument each bar, then starts again.
#[test]
fn the_row_moves_on_by_one_instrument_each_bar() {
    for tour in TOURS {
        let mut patch = common::load_patch(&patch_path(tour.file));
        let source = patch.modulation[0].source.clone();
        let out = patch
            .modules
            .iter()
            .find(|m| m.kind == io::AUDIO_OUT.kind())
            .expect("an Audio Out")
            .id;
        patch.cables.retain(|c| c.to.0 != out);
        patch.cables.push(kudelma_patch::PatchCable {
            from: source,
            to: (out, "in".to_string()),
        });
        let bar = 4.0 * 60.0 / tour.tempo * SAMPLE_RATE;
        let count = tour.instruments.len();
        let row = play(&patch, ((count as f32 + 1.0) * bar) as usize);
        for number in 0..=count {
            let now = row[((number as f32 + 0.5) * bar) as usize];
            let wanted = (number % count) as f32 / (count - 1) as f32;
            assert!(
                (now - wanted).abs() < 0.001,
                "{}, bar {}: {now}, not {wanted}",
                tour.file,
                number + 1
            );
        }
    }
}

/// Each value of the row plays what the instrument its notes name plays when it is
/// chosen by hand, sample for sample.
#[test]
fn each_value_of_the_row_is_the_instrument_the_notes_name() {
    let frames = SAMPLE_RATE as usize;
    for tour in TOURS {
        let patch = common::load_patch(&patch_path(tour.file));
        let target = patch.modulation[0].target.0;
        let last = (tour.instruments.len() - 1) as f32;
        for (number, &name) in tour.instruments.iter().enumerate() {
            let mut by_row = patch.clone();
            let mut value = PatchModule::new(ADDED, math::CONSTANT.kind());
            value
                .params
                .insert("value".to_string(), SavedValue::Number(number as f32 / last));
            by_row.modules.push(value);
            by_row.modulation[0].source = (ADDED, "out".to_string());

            let mut by_hand = patch.clone();
            by_hand.modulation.clear();
            let module = by_hand
                .modules
                .iter_mut()
                .find(|m| m.id == target)
                .expect("the instrument");
            module
                .params
                .insert("instrument".to_string(), SavedValue::Choice(name.to_string()));

            let sound = play(&by_row, frames);
            assert!(common::rms(&sound) > 0.001, "{}: {name} sounds", tour.file);
            assert!(sound == play(&by_hand, frames), "{}: {name}", tour.file);
        }
    }
}

/// The lanes that move once a bar in the showcase patches, by file and label, with
/// the tempo of the patch. Each shares its patch with parts that follow the
/// transport.
const ONCE_A_BAR: [(&str, &str, f32); 7] = [
    ("eight-bells-one-tune.ron", "Which instrument", 88.0),
    ("six-plucked-strings-one-tune.ron", "Which instrument", 84.0),
    ("six-bowed-strings-one-tune.ron", "Which instrument", 72.0),
    ("pizzicato-and-bow.ron", "Roots", 76.0),
    ("pizzicato-and-bow.ron", "High line", 76.0),
    ("pocket-orchestra.ron", "Roots", 80.0),
    ("drum-draws-the-bow.ron", "Cello notes", 90.0),
];

/// Back to bar 1 while the patch plays, a lane that moves once a bar is at its first
/// step again, as the chords and the tune are, so the parts stay together.
#[test]
fn a_reset_takes_the_once_a_bar_lanes_back_to_the_start() {
    const BLOCK: usize = 512;
    for (file, label, tempo) in ONCE_A_BAR {
        let mut patch = common::load_patch(&patch_path(file));
        let id_of =
            |found: &dyn Fn(&PatchModule) -> bool| patch.modules.iter().find(|m| found(m)).expect("the module").id;
        let lane = id_of(&|m| m.label.as_deref() == Some(label));
        let out = id_of(&|m| m.kind == io::AUDIO_OUT.kind());
        patch.cables.retain(|c| c.to.0 != out);
        patch.cables.push(kudelma_patch::PatchCable {
            from: (lane, "value1".to_string()),
            to: (out, "in".to_string()),
        });
        let config = EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::with_sample_rate(SAMPLE_RATE)
        };
        let mut parts = create_engine(kudelma_modules::registry(), config);
        patch.load_into(&mut parts.controller).expect("the patch loads");
        let bar = (4.0 * 60.0 / tempo * SAMPLE_RATE) as usize;
        // In the third bar, where each lane is away from its first step.
        let reset = (5 * bar / 2).next_multiple_of(BLOCK);
        let row = common::render_with(&mut parts, reset + 2 * bar, BLOCK, &[], |start, parts| {
            if start == reset {
                parts.controller.reset_transport().expect("the reset is sent");
            }
        })
        .0;
        for after in [bar / 4, bar / 2, 5 * bar / 4] {
            assert_eq!(
                row[reset + after],
                row[after],
                "{file}, {label}, {after} frames after the reset"
            );
        }
        assert!(
            row[bar / 2] != row[3 * bar / 2] || row[bar / 2] != row[reset - 1],
            "{file}, {label}: the lane moves"
        );
    }
}
