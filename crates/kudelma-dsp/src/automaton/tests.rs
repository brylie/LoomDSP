use super::*;

/// A row as text, cell 0 first: `x` for a live cell.
fn shown(cells: u64, width: u32) -> String {
    (0..width)
        .map(|i| if cells >> i & 1 == 1 { 'x' } else { '.' })
        .collect()
}

/// A row from text, cell 0 first.
fn row(text: &str) -> u64 {
    text.chars()
        .enumerate()
        .filter(|&(_, c)| c == 'x')
        .fold(0, |cells, (i, _)| cells | 1 << i)
}

/// `n` choose `k`, for the small numbers of the Pascal test.
fn choose(n: u64, k: u64) -> u64 {
    (0..k).fold(1, |acc, i| acc * (n - i) / (i + 1))
}

/// Each of the 256 rules gives its own bit for each of the eight cases: on a
/// ring of three cells, the middle cell's next state is bit k of the rule
/// when (left, centre, right) read as binary is k (Wolfram 1983).
#[test]
fn every_rule_gives_its_bit_for_every_case() {
    for rule in 0..=255u8 {
        for case in 0..8u64 {
            // Cell 0 is left, cell 1 the centre, cell 2 right.
            let cells = (case >> 2 & 1) | (case >> 1 & 1) << 1 | (case & 1) << 2;
            let next = grow(cells, 3, rule);
            assert_eq!(next >> 1 & 1, u64::from(rule >> case & 1), "rule {rule}, case {case}");
        }
    }
}

/// Rule 90 from one cell is Pascal's triangle mod 2: in row g, the cell k
/// places from the start is live when C(g, (g + k) / 2) is odd. The ring is
/// wide enough that nothing wraps round in the rows tested.
#[test]
fn rule_90_is_pascals_triangle_mod_2() {
    let (width, centre) = (64, 32i64);
    let mut cells = 1u64 << centre;
    for g in 0..30i64 {
        for k in -g..=g {
            let live = cells >> (centre + k) & 1 == 1;
            let expected = (g + k) % 2 == 0 && choose(g as u64, ((g + k) / 2) as u64) % 2 == 1;
            assert_eq!(live, expected, "row {g}, offset {k}");
        }
        cells = grow(cells, width, 90);
    }
}

/// Rule 30's centre column from one cell starts as OEIS A051023 does. The
/// ring is wide enough that nothing wraps round in the rows tested.
#[test]
fn rule_30_centre_column_matches_oeis_a051023() {
    let expected = [1, 1, 0, 1, 1, 1, 0, 0, 1, 1, 0, 0, 0, 1, 0, 1];
    let mut cells = 1u64 << 32;
    for (g, &bit) in expected.iter().enumerate() {
        assert_eq!(cells >> 32 & 1, bit, "row {g}");
        cells = grow(cells, 64, 30);
    }
}

/// On a ring of 16, rule 90 from one cell wraps round: the two fronts meet
/// on the far side, the row of row 7 is every other cell, and row 8 is empty.
/// Worked by hand: each cell is the exclusive or of its two neighbours.
#[test]
fn rule_90_on_a_ring_of_16_meets_itself() {
    let mut cells = 1u64;
    let mut rows = Vec::new();
    for _ in 0..9 {
        rows.push(shown(cells, 16));
        cells = grow(cells, 16, 90);
    }
    assert_eq!(rows[1], ".x.............x");
    assert_eq!(rows[6], "..x...x...x...x.");
    assert_eq!(rows[7], ".x.x.x.x.x.x.x.x");
    assert_eq!(rows[8], "................");
}

/// Rule 184 moves each live cell right when the next cell is free, so the
/// number of live cells never changes.
#[test]
fn rule_184_keeps_the_live_count() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for width in [3, 16, 32, 64] {
        // A few seeded rows, from a plain xorshift.
        for _ in 0..20 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let mut cells = state & mask(width);
            for _ in 0..40 {
                let next = grow(cells, width, 184);
                assert_eq!(next.count_ones(), cells.count_ones(), "width {width}");
                cells = next;
            }
        }
    }
    assert_eq!(shown(grow(row("xx.x...."), 8, 184), 8), "x.x.x...");
}

/// Rule 204 keeps every row, and rule 0 kills every row.
#[test]
fn rule_204_keeps_and_rule_0_kills() {
    for width in [1, 2, 7, 32, 64] {
        let cells = 0xa5a5_5a5a_f00f_3cc3 & mask(width);
        assert_eq!(grow(cells, width, 204), cells, "width {width}");
        assert_eq!(grow(cells, width, 0), 0, "width {width}");
    }
}

/// A ring of one cell is its own left and right neighbour.
#[test]
fn a_ring_of_one_is_its_own_neighbour() {
    // Case 7 (all live) is bit 7, and case 0 (all dead) is bit 0.
    assert_eq!(grow(1, 1, 0b1000_0000), 1);
    assert_eq!(grow(1, 1, 0b0111_1111), 0);
    assert_eq!(grow(0, 1, 0b0000_0001), 1);
}

/// Cells past the width are ignored and come out dead, at every width.
#[test]
fn cells_past_the_width_stay_dead() {
    for width in 1..=MAX_WIDTH {
        for rule in [1u8, 30, 90, 255] {
            assert_eq!(grow(u64::MAX, width, rule) & !mask(width), 0, "width {width}");
        }
    }
}

/// A wider row adds dead cells at the end, and a narrower one is cut from the
/// end.
#[test]
fn resize_adds_dead_cells_or_cuts_from_the_end() {
    let cells = row("x.xx");
    assert_eq!(shown(resize(cells, 8), 8), "x.xx....");
    assert_eq!(shown(resize(row("x.xx...x"), 3), 3), "x.x");
}
