use super::*;
use std::collections::BTreeSet;

/// Every channel a key can name: 16 voices, two sides each.
const CHANNELS: usize = MAX_VOICES * 2;
/// The ends of a module or assignment ID's range, and values beside them.
const IDS: [u32; 5] = [0, 1, 0xFFFF, 0x1_0000, u32::MAX];
/// The ends of a port or parameter index's range, and values beside them.
const INDICES: [usize; 4] = [0, 1, 0x7FFF, 0xFFFF];

fn input(module: u32, port: usize) -> InputRef {
    InputRef {
        module: ModuleId(module),
        port,
    }
}

fn output(module: u32, port: usize) -> OutputRef {
    OutputRef {
        module: ModuleId(module),
        port,
    }
}

/// Every tap key at the ends of its ranges, grouped by kind.
fn taps() -> [Vec<TapKey>; 3] {
    let each = |key: &dyn Fn(u32, usize) -> TapKey| -> Vec<TapKey> {
        IDS.iter()
            .flat_map(|&id| (0..CHANNELS).map(move |ch| (id, ch)))
            .map(|(id, ch)| key(id, ch))
            .collect()
    };
    let cables = INDICES
        .iter()
        .flat_map(|&port| each(&move |id, ch| TapKey::cable(input(id, port), ch)))
        .collect();
    [
        each(&|id, ch| TapKey::module(ModuleId(id), ch)),
        cables,
        each(&|id, ch| TapKey::assignment(AssignmentId(id), ch)),
    ]
}

/// Two different delays never share a key, at the ends of every range.
#[test]
fn tap_keys_never_collide() {
    let all: Vec<TapKey> = taps().into_iter().flatten().collect();
    assert_eq!(all.len(), CHANNELS * (5 + 20 + 5));
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len());
}

/// Two different output channels never share a key, and none is the key of a
/// delay with no source.
#[test]
fn source_keys_never_collide() {
    let mut keys = BTreeSet::from([SourceKey::NONE]);
    let mut count = 1;
    for id in IDS {
        for port in INDICES {
            for ch in 0..CHANNELS {
                keys.insert(SourceKey::new(output(id, port), ch));
                count += 1;
            }
        }
    }
    assert_eq!(keys.len(), count);
    assert_eq!(keys.last(), Some(&SourceKey::NONE));
}

/// Two different fills never share a key, and none sorts after
/// [`FillKey::LAST`].
#[test]
fn fill_keys_never_collide() {
    let mut keys = BTreeSet::from([FillKey::LAST]);
    let mut count = 1;
    for id in IDS {
        for param in INDICES {
            for ch in 0..CHANNELS {
                let key = FillKey::new(ModuleId(id), param, ch);
                assert_eq!((key.module(), key.param()), (ModuleId(id), param));
                assert_eq!(key.is_extra_copy(), ch > 0);
                keys.insert(key);
                count += 1;
            }
        }
    }
    assert_eq!(keys.len(), count);
    assert_eq!(keys.last(), Some(&FillKey::LAST));
}

/// The packed numbers, written out, so a change of layout is seen. A voice is
/// counted from 0, so channel 7 is the right side of voice 3.
#[test]
fn keys_pack_as_documented() {
    assert_eq!(TapKey::module(ModuleId(5), 0).bits(), 5);
    assert_eq!(TapKey::module(ModuleId(5), 7).bits(), 0x2300_0000_0000_0005);
    assert_eq!(TapKey::cable(input(5, 2), 0).bits(), 0x8000_0000_0005_0002);
    assert_eq!(TapKey::cable(input(5, 2), 7).bits(), 0xA300_0000_0005_0002);
    assert_eq!(TapKey::assignment(AssignmentId(5), 0).bits(), 0xC000_0000_0000_0005);
    assert_eq!(TapKey::assignment(AssignmentId(5), 7).bits(), 0xE300_0000_0000_0005);
    assert_eq!(SourceKey::new(output(5, 2), 0).bits(), 0x0000_0000_0005_0002);
    assert_eq!(SourceKey::new(output(5, 2), 7).bits(), 0x2300_0000_0005_0002);
    assert_eq!(FillKey::new(ModuleId(5), 2, 0).bits(), 0x0000_0005_0000_0002);
    assert_eq!(FillKey::new(ModuleId(5), 2, 7).bits(), 0x0000_0005_8300_0002);
    // A key is one machine word, so the merges on the audio thread compare one.
    assert_eq!(size_of::<(TapKey, SourceKey, FillKey)>(), 3 * size_of::<u64>());
}

/// User delays come before inserted cable delays, and those before assignment
/// delays, on every channel.
#[test]
fn tap_keys_sort_by_kind() {
    let [modules, cables, assignments] = taps();
    assert!(modules.iter().max() < cables.iter().min());
    assert!(cables.iter().max() < assignments.iter().min());
}

/// Fills sort by module, then side, then voice, then parameter.
#[test]
fn fill_keys_sort_by_module_side_voice_and_parameter() {
    let mut expected = Vec::new();
    for id in IDS {
        for side in 0..2 {
            for voice in 0..MAX_VOICES {
                for param in INDICES {
                    expected.push(FillKey::new(ModuleId(id), param, voice * 2 + side));
                }
            }
        }
    }
    assert!(expected.is_sorted());
}

/// Only a user's delay names a module to run.
#[test]
fn only_a_user_delay_names_its_module() {
    let [modules, cables, assignments] = taps();
    for (i, key) in modules.iter().enumerate() {
        assert_eq!(key.user_module(), Some(ModuleId(IDS[i / CHANNELS])));
    }
    assert!(cables.iter().chain(&assignments).all(|key| key.user_module().is_none()));
}

/// A right side falls back to the left side of its own voice, and a left side to
/// nothing.
#[test]
fn a_right_tap_or_source_falls_back_to_its_own_voice() {
    for voice in 0..MAX_VOICES {
        let (left, right) = (voice * 2, voice * 2 + 1);
        let taps: [fn(usize) -> TapKey; 3] = [
            |ch| TapKey::module(ModuleId(3), ch),
            |ch| TapKey::cable(input(3, 1), ch),
            |ch| TapKey::assignment(AssignmentId(3), ch),
        ];
        for tap in taps {
            assert_eq!(tap(right).left(), Some(tap(left)));
            assert_eq!(tap(left).left(), None);
        }
        let source = |ch| SourceKey::new(output(3, 1), ch);
        assert_eq!(source(right).left(), Some(source(left)));
        assert_eq!(source(left).left(), None);
    }
    assert_eq!(SourceKey::NONE.left(), None, "no output to fall back to");
}

/// A right side's fill falls back to its own voice's left side, another voice's
/// to voice 0, and voice 0's left side to nothing. The fill it falls back to
/// sorts first, so a pass in key order has settled it.
#[test]
fn a_fill_falls_back_to_one_that_sorts_first() {
    let fill = |ch| FillKey::new(ModuleId(9), 4, ch);
    for ch in 0..CHANNELS {
        let expected = match (ch / 2, ch % 2) {
            (0, 0) => None,
            (_, 1) => Some(fill(ch - 1)),
            _ => Some(fill(0)),
        };
        assert_eq!(fill(ch).fallback(), expected, "channel {ch}");
        assert!(expected.is_none_or(|fallback| fallback < fill(ch)));
    }
}

/// The live value table's key is that of voice 1, left side: the module and the
/// parameter.
#[test]
fn the_live_key_is_the_module_and_parameter() {
    assert_eq!(FillKey::new(ModuleId(3), 1, 0).live(), (3 << 32) | 1);
}

/// A field that does not fit its bits is caught in a debug build.
#[test]
#[cfg(debug_assertions)]
fn a_field_that_does_not_fit_is_caught() {
    let too_large: [fn(); 8] = [
        || _ = TapKey::module(ModuleId(1), CHANNELS),
        || _ = TapKey::cable(input(1, 0x1_0000), 0),
        || _ = TapKey::cable(input(1, 0), CHANNELS),
        || _ = TapKey::assignment(AssignmentId(1), CHANNELS),
        || _ = SourceKey::new(output(1, 0x1_0000), 0),
        || _ = SourceKey::new(output(1, 0), CHANNELS),
        || _ = FillKey::new(ModuleId(1), 0x1_0000, 0),
        || _ = FillKey::new(ModuleId(1), 0, CHANNELS),
    ];
    for (i, make) in too_large.into_iter().enumerate() {
        assert!(std::panic::catch_unwind(make).is_err(), "case {i}");
    }
}
