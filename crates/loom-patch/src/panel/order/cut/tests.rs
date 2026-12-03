use super::*;

/// A frame at (x, y), w by h.
fn frame(x: i64, y: i64, w: i64, h: i64) -> Block {
    Block {
        area: Area::wide((x, y), (w, h)),
        frame: true,
    }
}

/// Something in no frame at (x, y), w by h.
fn loose(x: i64, y: i64, w: i64, h: i64) -> Block {
    Block {
        frame: false,
        ..frame(x, y, w, h)
    }
}

/// `blocks` sorted as [`read`] takes them.
fn sorted(mut blocks: Vec<Block>) -> Vec<Block> {
    blocks.sort_by_key(|block| (block.area.y, block.area.x, !block.frame, block.area.w, block.area.h));
    blocks
}

/// The names of `blocks`, in the order they are read.
fn names<'a>(blocks: &[(&'a str, Block)]) -> Vec<&'a str> {
    let listed = sorted(blocks.iter().map(|(_, block)| *block).collect());
    let name = |block: &Block| blocks.iter().find(|(_, other)| other == block).expect("a block").0;
    read(&listed).order.iter().map(|at| name(&listed[*at])).collect()
}

/// A line between two rows that nothing crosses splits the panel, with no
/// empty row: four frames two by two read along the rows.
#[test]
fn rows_are_cut_where_nothing_crosses() {
    let order = names(&[
        ("A", frame(0, 0, 6, 6)),
        ("B", frame(8, 0, 6, 6)),
        ("C", frame(0, 6, 6, 6)),
        ("D", frame(8, 6, 6, 6)),
    ]);
    assert_eq!(order, ["A", "B", "C", "D"]);
}

/// One uneven row, so no line goes across: the four read by columns.
#[test]
fn uneven_rows_read_by_columns() {
    let order = names(&[
        ("A", frame(0, 0, 6, 8)),
        ("B", frame(8, 0, 6, 6)),
        ("C", frame(0, 9, 6, 5)),
        ("D", frame(8, 7, 6, 7)),
    ]);
    assert_eq!(order, ["A", "C", "B", "D"]);
}

/// What is below a small frame beside a tall one is read after both.
#[test]
fn a_block_below_a_small_frame_is_read_after_it() {
    let order = names(&[
        ("Tall", frame(0, 0, 6, 12)),
        ("Small", frame(8, 0, 6, 4)),
        ("knob", loose(8, 6, 3, 3)),
    ]);
    assert_eq!(order, ["Tall", "Small", "knob"]);
}

/// A knob to the right of two stacked frames, in rows of both, is read
/// after both.
#[test]
fn a_block_beside_two_stacked_frames_is_read_after_both() {
    let order = names(&[
        ("F1", frame(0, 0, 6, 5)),
        ("F2", frame(0, 6, 6, 5)),
        ("knob", loose(8, 3, 3, 4)),
    ]);
    assert_eq!(order, ["F1", "F2", "knob"]);
}

/// With no clear cut, a block waits for what is right above it and, beside
/// a frame, for what is to its left.
#[test]
fn with_no_cut_a_block_waits_for_those_before_it() {
    let order = names(&[
        ("F1", frame(1, 2, 7, 6)),
        ("k", loose(6, 8, 3, 5)),
        ("F2", frame(11, 4, 7, 8)),
        ("k2", loose(10, 12, 3, 3)),
    ]);
    assert_eq!(order, ["F1", "k", "F2", "k2"]);
}

/// Two frames that overlap are read before what is beside both.
#[test]
fn overlapping_frames_are_read_before_what_is_beside_them() {
    let order = names(&[
        ("A", frame(0, 0, 6, 6)),
        ("B", frame(3, 3, 6, 6)),
        ("k", loose(10, 4, 3, 3)),
    ]);
    assert_eq!(order, ["A", "B", "k"]);
}

/// Four frames around a hole leave no clear cut: the first by row and
/// column is read, and the rest can then be cut.
#[test]
fn a_ring_of_frames_is_read_from_its_first() {
    let order = names(&[
        ("top", frame(0, 0, 8, 3)),
        ("right", frame(8, 0, 3, 8)),
        ("bottom", frame(3, 8, 8, 3)),
        ("left", frame(0, 3, 3, 8)),
    ]);
    assert_eq!(order, ["top", "left", "right", "bottom"]);
}

/// A frame's right side cuts as its left side does: what stands there is
/// loose and no line goes across, since the frame is as tall as the knobs
/// beside it are staggered. The knobs left of that side are read first,
/// with the frame.
#[test]
fn the_right_side_of_a_frame_cuts() {
    let order = names(&[
        ("frame", frame(0, 0, 6, 9)),
        ("foot", loose(2, 9, 4, 4)),
        ("high", loose(6, 1, 3, 4)),
        ("low", loose(7, 4, 3, 8)),
    ]);
    assert_eq!(order, ["frame", "foot", "high", "low"]);
    // With no frame there is no such cut: by row, then column.
    let order = names(&[
        ("block", loose(0, 0, 6, 9)),
        ("foot", loose(2, 9, 4, 4)),
        ("high", loose(6, 1, 3, 4)),
        ("low", loose(7, 4, 3, 8)),
    ]);
    assert_eq!(order, ["block", "high", "low", "foot"]);
}

/// Numbers in a fixed run.
struct Numbers(u64);

impl Numbers {
    /// The next number below `end`.
    fn below(&mut self, end: i64) -> i64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        i64::try_from(self.0 >> 33).expect("31 bits") % end
    }
}

/// Four thousand panels of up to 14 blocks, with and without overlaps: each
/// block is read once, none before one right above it, or before one to its
/// left in the same rows when one of the two is a frame. A panel with no
/// frame reads by row, then column.
#[test]
fn nothing_is_read_before_what_leads_it() {
    let mut numbers = Numbers(76);
    let mut with_frames = 0;
    for panel in 0..4000 {
        let apart = panel % 2 == 0;
        let frames = panel % 5 != 0;
        let mut blocks: Vec<Block> = Vec::new();
        for _ in 0..2 + numbers.below(13) {
            let framed = frames && numbers.below(3) == 0;
            let (w, h) = if framed {
                (3 + numbers.below(7), 3 + numbers.below(7))
            } else {
                (1 + numbers.below(4), 1 + numbers.below(3))
            };
            let (x, y) = (numbers.below(22), numbers.below(18));
            let block = Block {
                frame: framed,
                ..frame(x, y, w, h)
            };
            if !apart || !blocks.iter().any(|other| other.area.overlaps(&block.area)) {
                blocks.push(block);
            }
        }
        let blocks = sorted(blocks);
        let order = read(&blocks).order;
        let mut all = order.clone();
        all.sort_unstable();
        assert_eq!(all, (0..blocks.len()).collect::<Vec<_>>(), "panel {panel}: each once");
        if !blocks.iter().any(|block| block.frame) {
            assert_eq!(order, all, "panel {panel}: by row, then column");
            continue;
        }
        with_frames += 1;
        for (at, later) in order.iter().enumerate() {
            for earlier in &order[..at] {
                assert!(
                    !blocks[*later].leads(&blocks[*earlier]),
                    "panel {panel}: {:?} is read before {:?}",
                    blocks[*earlier],
                    blocks[*later]
                );
            }
        }
    }
    assert!(with_frames > 2000, "{with_frames}");
}

/// A tall frame, one block across its side at its foot, and a staircase of
/// knobs to its left: no cut is clear, so nearly all are read one at a
/// time.
fn staircase(knobs: i64) -> Vec<Block> {
    let mut blocks = vec![frame(3 * knobs + 40, 0, 6, knobs + 40)];
    blocks.push(loose(3 * knobs + 38, knobs + 30, 4, 1));
    blocks.extend((0..knobs).map(|knob| loose(3 * knob, knob, 3, 3)));
    sorted(blocks)
}

/// What reading costs grows as the square of the blocks, also where they
/// are read one at a time, and never as its cube.
#[test]
fn a_staircase_costs_the_square_of_its_blocks() {
    let small = read(&staircase(120));
    assert_eq!((small.order.len(), small.singles), (122, 121));
    for knobs in [120, 431, 800] {
        let blocks = staircase(knobs);
        let read = read(&blocks);
        assert_eq!(read.singles, blocks.len() - 1);
        let square = blocks.len() * blocks.len();
        assert!(
            read.looks <= 6 * square,
            "{} looks for {} blocks",
            read.looks,
            blocks.len()
        );
    }
}
