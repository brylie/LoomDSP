use super::*;

/// A flag keeps any trigger until it is taken, once.
#[test]
fn a_block_flag_is_taken_once() {
    let flag = BlockFlag::default();
    assert_eq!(flag.take(), 0.0);
    flag.record(true);
    flag.record(false);
    assert_eq!(flag.take(), 1.0);
    assert_eq!(flag.take(), 0.0);
    flag.record(true);
    flag.clear();
    assert_eq!(flag.take(), 0.0);
}

#[test]
fn values_belong_to_their_owner() {
    let table = DisplayTable::new(2);
    table.claim(1, 7, Latches::default());
    table.write(1, &[0.5, 0.25]);
    assert_eq!(table.read(1, 7, 0, Cell::Value), 0.5);
    assert_eq!(table.read(1, 7, 1, Cell::Value), 0.25);
    // Another module, or an empty slot, reads 0.
    assert_eq!(table.read(1, 8, 0, Cell::Value), 0.0);
    assert_eq!(table.read(0, 7, 0, Cell::Value), 0.0);
}

#[test]
fn a_new_owner_starts_at_zero() {
    let table = DisplayTable::new(1);
    table.claim(0, 7, Latches::default());
    table.write(0, &[1.0, 1.0, 1.0, 1.0]);
    table.release(0);
    assert_eq!(table.read(0, 7, 0, Cell::Value), 0.0);
    table.claim(0, 9, Latches::default());
    assert!((0..MAX_DISPLAYS).all(|i| table.read(0, 9, i, Cell::Value) == 0.0));
}

/// A trigger written in one block stays until it is read, even when
/// later blocks write 0, and a read takes it.
#[test]
fn a_trigger_is_latched_until_read() {
    let table = DisplayTable::new(1);
    // Value 1 is a trigger, value 0 a level.
    table.claim(0, 7, Latches::of([DisplayKind::Level, DisplayKind::Trigger]));
    table.write(0, &[0.5, 1.0]);
    table.write(0, &[0.25, 0.0]);
    table.write(0, &[0.125, 0.0]);
    // The level shows the latest block, the trigger any block since the read.
    assert_eq!(table.read(0, 7, 0, Cell::Value), 0.125);
    assert_eq!(table.read(0, 7, 1, Cell::Trigger), 1.0);
    assert_eq!(table.read(0, 7, 1, Cell::Trigger), 0.0);
    // Values out of range and NaN are kept to 0 to 1.
    table.write(0, &[0.0, f32::NAN]);
    assert_eq!(table.read(0, 7, 1, Cell::Trigger), 0.0);
    table.write(0, &[0.0, -3.0]);
    assert_eq!(table.read(0, 7, 1, Cell::Trigger), 0.0);
    table.write(0, &[0.0, 7.0]);
    assert_eq!(table.read(0, 7, 1, Cell::Trigger), 1.0);
}

/// A table with one module in slot 0 whose value 0 is a gate.
fn gate_table() -> DisplayTable {
    let table = DisplayTable::new(1);
    table.claim(0, 7, Latches::of([DisplayKind::Gate]));
    table
}

/// A gate high in one block and low in the next, before any read, still
/// reads lit once, then dark.
#[test]
fn a_short_gate_reads_lit_once() {
    let table = gate_table();
    table.write(0, &[1.0]);
    table.write(0, &[0.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 1.0);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 0.0);
}

/// A held gate stays lit across several reads between two publishes:
/// a read clears the latch, never "high".
#[test]
fn a_held_gate_stays_lit_between_publishes() {
    let table = gate_table();
    table.write(0, &[1.0]);
    for _ in 0..3 {
        assert_eq!(table.read(0, 7, 0, Cell::Gate), 1.0);
    }
    // A 1.0 and then a 0.0 with no read between: the latch still lights it.
    table.write(0, &[1.0]);
    table.write(0, &[0.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 1.0, "the latch from the last 1.0");
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 0.0);
    // A 1.0 already read, then a 0.0: it was seen lit, so now it is dark.
    table.write(0, &[1.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 1.0);
    table.write(0, &[0.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 0.0);
}

/// A new owner in the slot reads dark at once, even with the old owner's
/// latch set.
#[test]
fn a_new_owner_does_not_see_an_old_gate() {
    let table = gate_table();
    table.write(0, &[1.0]);
    table.claim(0, 9, Latches::of([DisplayKind::Gate]));
    assert_eq!(table.read(0, 9, 0, Cell::Gate), 0.0);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 0.0, "the old owner reads nothing");
}

/// A gate value reads back as the mask that was published, read either
/// way: the reader's path and the engine's `latest`. A new owner sees none
/// of it.
#[test]
fn a_gate_value_reads_back_as_its_mask() {
    let table = gate_table();
    for mask in [1.0, 0.0, 5.0, 65_535.0, 0.0] {
        table.write(0, &[mask]);
        assert_eq!(table.latest(0, 0), mask, "latest");
        assert_eq!(table.read_now(0, 7, 0), mask, "now");
    }
    table.write(0, &[6.0]);
    table.claim(0, 9, Latches::of([DisplayKind::Gate]));
    assert_eq!(table.read(0, 9, 0, Cell::Gate), 0.0);
}

/// Every display kind maps to one storage path, and a module's latches
/// follow the kinds in order.
#[test]
fn each_kind_has_one_storage_path() {
    assert_eq!(Cell::of(DisplayKind::Level), Cell::Value);
    assert_eq!(Cell::of(DisplayKind::Voices), Cell::Value);
    assert_eq!(Cell::of(DisplayKind::Trigger), Cell::Trigger);
    assert_eq!(Cell::of(DisplayKind::Gate), Cell::Gate);
    let packed = Latches::of([DisplayKind::Level, DisplayKind::Gate, DisplayKind::Trigger]).pack();
    assert_eq!(Latches::cell(packed, 0), Cell::Value);
    assert_eq!(Latches::cell(packed, 1), Cell::Gate);
    assert_eq!(Latches::cell(packed, 2), Cell::Trigger);
}

/// A text's read of a gate reads its last published value and leaves the
/// latch, so the light still sees a gate shorter than one read
/// (telemetry.md, Gate values, rule 5).
#[test]
fn reading_a_gate_now_leaves_the_latch() {
    let table = gate_table();
    table.write(0, &[1.0]);
    assert_eq!(table.read_now(0, 7, 0), 1.0);
    table.write(0, &[0.0]);
    assert_eq!(table.read_now(0, 7, 0), 0.0, "low now");
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 1.0, "the light still sees it");
    assert_eq!(table.read_now(0, 8, 0), 0.0, "another owner reads nothing");
}

/// Only a whole number from 0 to 65535 is a gate mask; anything else, NaN
/// included, publishes 0 (telemetry.md, Gate values).
#[test]
fn only_a_whole_number_to_65535_is_a_mask() {
    for good in [0.0, 1.0, 3.0, 65_535.0] {
        assert_eq!(gate_mask(good), Some(good as u32), "{good}");
    }
    for bad in [
        0.5,
        -1.0,
        -f32::MIN_POSITIVE,
        f32::NAN,
        f32::INFINITY,
        65_536.0,
        70_000.0,
    ] {
        assert_eq!(gate_mask(bad), None, "{bad}");
    }
}

/// A module that publishes a gate value that is no mask stops a debug
/// build, so the bug shows in its tests.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "a gate value is a mask")]
fn a_value_that_is_no_mask_stops_a_debug_build() {
    gate_table().write(0, &[0.5]);
}

/// Two gates in one value: a held gate and a short one. Each lights on its
/// own, and a read takes only the latches, so the held one stays lit.
#[test]
fn each_gate_of_a_mask_latches_on_its_own() {
    let table = gate_table();
    // Gate 0 held; gate 1 high for one block, then low, before any read.
    table.write(0, &[3.0]);
    table.write(0, &[1.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 3.0, "both, the short one by its latch");
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 1.0, "only the held one");
    assert_eq!(table.read_now(0, 7, 0), 1.0);
    // Gate 1 rises while gate 0 falls.
    table.write(0, &[2.0]);
    assert_eq!(table.read_now(0, 7, 0), 2.0);
    assert_eq!(
        table.read(0, 7, 0, Cell::Gate),
        2.0,
        "gate 0 was read high, so it is dark now"
    );
    // Gate 1 still high, then low before the next read: its latch shows it.
    table.write(0, &[0.0]);
    assert_eq!(table.read_now(0, 7, 0), 0.0, "low now");
    assert_eq!(
        table.read(0, 7, 0, Cell::Gate),
        0.0,
        "read high already, so nothing new"
    );
    table.write(0, &[2.0]);
    table.write(0, &[0.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 2.0, "gate 1's latch");
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 0.0);
}

/// All sixteen gates fit, and the highest one latches as the lowest does.
#[test]
fn the_sixteenth_gate_latches() {
    let table = gate_table();
    table.write(0, &[65_535.0]);
    table.write(0, &[0.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 65_535.0);
    table.write(0, &[32_768.0]);
    table.write(0, &[0.0]);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 32_768.0);
    assert_eq!(table.read(0, 7, 0, Cell::Gate), 0.0);
}

/// Each gate of a mask read on its own takes only its own latch, so two
/// lights of one display each see their own short gate.
#[test]
fn each_gate_read_alone_takes_only_its_own_latch() {
    let table = gate_table();
    table.write(0, &[3.0]);
    table.write(0, &[0.0]);
    assert_eq!(table.read_gate(0, 7, 0, 0), 1.0, "gate 0's latch");
    assert_eq!(table.read_gate(0, 7, 0, 0), 0.0, "taken");
    assert_eq!(table.read_gate(0, 7, 0, 1), 1.0, "gate 1's latch is still there");
    assert_eq!(table.read_gate(0, 7, 0, 1), 0.0);
    // A held gate stays lit through its own reads.
    table.write(0, &[2.0]);
    assert_eq!(table.read_gate(0, 7, 0, 1), 1.0);
    assert_eq!(table.read_gate(0, 7, 0, 1), 1.0);
    assert_eq!(table.read_gate(0, 7, 0, 0), 0.0);
    // Another owner reads nothing.
    assert_eq!(table.read_gate(0, 9, 0, 1), 0.0);
}
