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

/// The gate with no length gets one, and a gate that was dropped does not.
#[test]
fn the_open_gate_is_closed() {
    let mut waiting = Waiting::new();
    waiting.add(gate(10, 1));
    waiting.add(gate(20, 0));
    waiting.add(gate(30, 3));
    waiting.close(NonZeroU32::new(7).unwrap());
    waiting.close(NonZeroU32::new(9).unwrap());
    assert_eq!(drain(&mut waiting, 40), [(10, 1), (20, 7), (30, 3)]);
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
