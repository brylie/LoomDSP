use super::*;

/// A gate that starts on `start`, marked by its length.
fn gate(start: u64, length: u32) -> Gate {
    Gate {
        start,
        length: NonZeroU32::new(length),
    }
}

/// Every gate that is due, with its start and mark, up to frame `last`.
fn drain(waiting: &mut Waiting, last: u64) -> Vec<(u64, u32)> {
    let mut out = Vec::new();
    for now in 0..=last {
        while let Some(gate) = waiting.due(now) {
            assert_eq!(gate.start, now);
            out.push((gate.start, gate.length.map_or(0, NonZeroU32::get)));
        }
    }
    out
}

/// Gates come out in the order they start, and equal starts in the order they
/// came in.
#[test]
fn gates_come_out_in_order() {
    let mut waiting = Waiting::new();
    for (start, mark) in [(30, 1), (10, 2), (20, 3), (10, 4), (30, 5)] {
        waiting.add(gate(start, mark));
    }
    assert_eq!(drain(&mut waiting, 40), [(10, 2), (10, 4), (20, 3), (30, 1), (30, 5)]);
}

/// The ring wraps round the array, also when gates are put in the middle.
#[test]
fn the_ring_wraps() {
    let mut waiting = Waiting::new();
    let mut expected = Vec::new();
    for now in 0..3 * CAPACITY as u64 {
        waiting.add(gate(now + 300, 1));
        waiting.add(gate(now + 100, 2));
        while let Some(gate) = waiting.due(now) {
            expected.push((gate.start, gate.length.unwrap().get()));
        }
    }
    let starts: Vec<u64> = expected.iter().map(|&(start, _)| start).collect();
    assert!(starts.is_sorted());
    // Frame 300 is the first with one of each kind.
    let at_300: Vec<u32> = expected.iter().filter(|g| g.0 == 300).map(|g| g.1).collect();
    assert_eq!(at_300, [1, 2]);
    assert!(expected.iter().filter(|g| g.1 == 1).count() > CAPACITY);
}

/// Gates put in at every place, near the front and near the back, from every
/// start of the ring, come out as a stable sort gives them.
#[test]
fn every_place_keeps_the_order() {
    // A count that is odd against the array's size, so the starts of the ring
    // and the places differ from round to round.
    let mut seed = 1_u32;
    let mut waiting = Waiting::new();
    for round in 0..40_u64 {
        let base = 10_000 * round;
        let mut expected = Vec::new();
        for mark in 1..=(37 + 11 * round as u32) {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let start = base + u64::from(seed >> 24);
            waiting.add(gate(start, mark));
            expected.push((start, mark));
        }
        expected.sort_by_key(|g| g.0);
        let mut out = Vec::new();
        while let Some(gate) = waiting.due(u64::MAX) {
            out.push((gate.start, gate.length.map_or(0, NonZeroU32::get)));
        }
        assert_eq!(out, expected, "round {round}");
    }
}

/// When the queue is full, the gate that would start last is dropped: the new
/// one when it is the latest or equal, or else the latest of those that wait.
#[test]
fn a_full_queue_drops_the_latest_start() {
    let full = || {
        let mut waiting = Waiting::new();
        for n in 0..CAPACITY as u64 {
            waiting.add(gate(1_000 + n, 1));
        }
        waiting
    };
    let last = 1_000 + CAPACITY as u64 - 1;
    for late in [last, last + 1] {
        let mut waiting = full();
        waiting.add(gate(late, 2));
        let out = drain(&mut waiting, 3_000);
        assert_eq!(out.len(), CAPACITY);
        assert!(out.iter().all(|&(_, mark)| mark == 1), "the new one is dropped");
    }
    let mut waiting = full();
    waiting.add(gate(500, 2));
    let out = drain(&mut waiting, 3_000);
    assert_eq!(out.len(), CAPACITY);
    assert_eq!(out[0], (500, 2));
    assert_eq!(out[CAPACITY - 1], (last - 1, 1), "the latest is dropped");
}

/// The gate with no length gets one, wherever it is in the order, and the
/// others keep theirs.
#[test]
fn the_open_gate_is_closed() {
    for (start, expected) in [
        (5, [(5, 7), (10, 1), (30, 3)]),
        (20, [(10, 1), (20, 7), (30, 3)]),
        (40, [(10, 1), (30, 3), (40, 7)]),
    ] {
        let mut waiting = Waiting::new();
        waiting.add(gate(10, 1));
        waiting.add(gate(30, 3));
        waiting.add(gate(start, 0));
        waiting.close(NonZeroU32::new(7).unwrap());
        waiting.close(NonZeroU32::new(9).unwrap());
        assert_eq!(drain(&mut waiting, 40), expected);
    }
}

/// A gate that has left the queue open, or that a full queue dropped, or that
/// was cleared, has no length to set, and no other gate takes it.
#[test]
fn a_gone_gate_is_not_closed() {
    let length = NonZeroU32::new(7).unwrap();
    let mut waiting = Waiting::new();
    waiting.add(gate(30, 3));
    waiting.add(gate(10, 0));
    assert_eq!(waiting.due(10), Some(gate(10, 0)), "started while open");
    waiting.close(length);
    assert_eq!(drain(&mut waiting, 40), [(30, 3)]);
    for n in 0..CAPACITY as u64 {
        waiting.add(gate(n, 1));
    }
    waiting.add(gate(9_000, 0));
    waiting.close(length);
    let kept = drain(&mut waiting, 9_000);
    assert_eq!(kept.len(), CAPACITY, "the dropped gate took no other with it");
    assert!(kept.iter().all(|&(_, mark)| mark == 1), "dropped");
    waiting.add(gate(10, 0));
    waiting.clear();
    waiting.close(length);
    waiting.add(gate(10, 2));
    assert_eq!(drain(&mut waiting, 10), [(10, 2)], "cleared");
}

/// Clearing drops everything.
#[test]
fn clear_drops_every_gate() {
    let mut waiting = Waiting::new();
    waiting.add(gate(10, 1));
    waiting.clear();
    assert!(drain(&mut waiting, 40).is_empty());
    waiting.add(gate(50, 2));
    assert_eq!(drain(&mut waiting, 60), [(50, 2)]);
}

/// The size that the spec gives for one voice.
#[test]
fn a_gate_takes_16_bytes() {
    assert_eq!(size_of::<Gate>(), 16);
}
