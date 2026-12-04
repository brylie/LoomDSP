//! How much audio a patch has, when its files are strange (module-data.md, One count).

use super::*;
use crate::audio_file::{LENGTH, MICROS};
use loom_core::{
    BufferSpec, DataDefault, DataKind, DataSlotSpec, Family, Module, ModuleDescriptor, ModuleRole, Panel, PortIo,
    ProcessContext,
};

/// A module with a slot for 30 minutes of stereo audio, the most that a slot holds, and one for 10 seconds of mono.
static LONG: ModuleDescriptor = ModuleDescriptor {
    id: "test.long",
    version: 1,
    name: "Test Long",
    category: "Test",
    family: Family::Sources,
    description: "Has slots for long audio, for tests.",
    inputs: &[],
    outputs: &[],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Silent)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[LONG_SLOT],
    roles: &[],
};

/// The slot of [`LONG`].
const LONG_SLOT: DataSlotSpec = DataSlotSpec {
    name: "long",
    label: "long",
    description: "Audio for a test.",
    kind: DataKind::Buffer(BufferSpec {
        channels: 2,
        max_seconds: 1_800.0,
        frame_length: None,
    }),
    saved: true,
    default: DataDefault::Empty,
};

/// The module behind [`LONG`].
struct Silent;

impl Module for Silent {
    fn process(&mut self, _: &ProcessContext<'_>, _: &mut PortIo<'_>) {}
}

/// The modules of the other tests, and [`LONG`].
fn with_long() -> Arc<Registry> {
    let mut registry = Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    loom_modules::test_modules::register(&mut registry).unwrap();
    registry.register(&LONG).unwrap();
    Arc::new(registry)
}

/// A FLAC file of 48 kHz mono that states `frames`, with room for them: its end is empty.
fn stating(frames: u64) -> Vec<u8> {
    let format = Format {
        sample_rate: 48_000,
        channels: 1,
        bits: 16,
    };
    let mut writer = Writer::new(format).unwrap();
    writer.write(&[&[0; 4_096]]).unwrap();
    let mut file = writer.finish().unwrap();
    let bytes = frames.to_be_bytes();
    file[21] = (file[21] & 0xf0) | (bytes[3] & 0x0f);
    file[22..26].copy_from_slice(&bytes[4..]);
    file.resize(100_000, 0);
    file
}

/// A home whose patch names a file for each of `frames`, which states as many.
fn long_song(frames: &[u64]) -> Home {
    let home = Home::new();
    fs::create_dir_all(home.path("Song.audio")).unwrap();
    let module = |(id, frames): (usize, &u64)| {
        let file = format!("Song.audio/{id}.flac");
        fs::write(home.path(&file), stating(*frames)).unwrap();
        format!("(id: {id}, kind: \"test.long@1\", data: {{\"long\": Buffer(file: \"{file}\")}})")
    };
    let modules: Vec<String> = (1..).zip(frames).map(module).collect();
    home.patch("Song.ron", &format!("modules: [{}]", modules.join(", ")));
    home
}

/// A tiny file can state the whole length, and opens with the memory it needs. One
/// frame more is refused, as hours are.
#[test]
fn a_tiny_file_can_state_the_whole_length() {
    // The whole length at the files' rate.
    let whole = LENGTH * 48_000 / MICROS;
    let decide = |frames: &[u64]| long_song(frames).read().look_now().decide(&with_long(), 44_100.0);
    let count = amounts(decide(&[whole]));
    assert_eq!(count.files, 100_000);
    assert_eq!(count.originals, whole * 4);
    assert_eq!(decide(&[whole, 1]).err(), Some(Limit::Length));
    assert_eq!(decide(&[6 * whole, 6 * whole]).err(), Some(Limit::Length));
}

/// A file that states no frames, or more than its bytes can hold, cannot be read, so it
/// counts its size alone.
#[test]
fn a_wrong_number_of_frames_takes_no_memory() {
    for frames in [0, (1 << 36) - 1] {
        let home = long_song(&[frames]);
        let count = amounts(home.read().look_now().decide(&with_long(), RATE));
        assert_eq!(
            (count.files, count.memory(), count.micros, count.places),
            (100_000, 0, 0, 1)
        );
    }
}
