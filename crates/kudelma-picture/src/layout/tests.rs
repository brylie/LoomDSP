use super::*;

/// Cables between these pairs.
fn cables(pairs: &[Pair]) -> Vec<Edge> {
    pairs.iter().map(|&pair| Edge { pair, cable: true }).collect()
}

/// The columns of `count` tiles, the last of which is a sink.
fn columns(count: usize, edges: &[Edge]) -> Columns {
    let mut sinks = vec![false; count];
    sinks[count - 1] = true;
    Columns::new(&sinks, edges)
}

/// A module goes right of its furthest source, a module with nothing
/// coming in just before what it feeds, the sink last, and a module with no
/// lines nowhere.
#[test]
fn columns_follow_the_signal() {
    // 0 to 1 to 2 to 5, and 3 to 2. 4 is loose.
    let found = columns(6, &cables(&[(0, 1), (1, 2), (2, 5), (3, 2)]));
    assert_eq!(found.of, [Some(0), Some(1), Some(2), Some(1), None, Some(3)]);
    // A short way to the sink still ends in the last column.
    let found = columns(5, &cables(&[(0, 1), (1, 2), (3, 4)]));
    assert_eq!(found.of, [Some(0), Some(1), Some(2), Some(1), Some(2)]);
    assert!(found.back.is_empty());
}

/// A loop of cables is opened where the signal enters it, and what follows
/// the loop still runs forwards.
#[test]
fn a_loop_opens_where_the_signal_enters() {
    // 4 feeds 2 in the loop 1, 2, 3; 3 also feeds 0, which 4 feeds too.
    let found = columns(6, &cables(&[(1, 2), (2, 3), (3, 1), (4, 2), (3, 0), (4, 0), (0, 5)]));
    assert_eq!(found.back, [(1, 2)]);
    assert!(found.forward.contains(&(3, 0)));
}

/// A loop made by modulation is opened there, whichever way round the
/// modules are, and a module that feeds itself always goes back.
#[test]
fn a_loop_opens_at_its_modulation() {
    for pair in [(0, 1), (1, 2), (2, 0)] {
        let edges: Vec<Edge> = [(0, 1), (1, 2), (2, 0), (1, 1)]
            .iter()
            .map(|&other| Edge {
                pair: other,
                cable: other != pair,
            })
            .collect();
        let mut back = vec![pair, (1, 1)];
        back.sort_unstable();
        assert_eq!(columns(4, &edges).back, back);
    }
}

/// The loop found is one that no other loop leads into, wherever the search
/// starts, with loops inside it counted as part of it.
#[test]
fn the_first_loop_has_no_loop_before_it() {
    // 0, 1, 2 and 3 are one loop made of two. It feeds the loop 4, 5, which
    // feeds 6, a tile alone.
    let pairs = [(0, 1), (1, 0), (1, 2), (2, 3), (3, 1), (3, 4), (4, 5), (5, 4), (5, 6)];
    let sources = targets(7, pairs.iter().map(|&(from, to)| (to, from)));
    let mut placed = [false; 7];
    for start in 0..7 {
        let mut found = first_loop(&sources, &placed, start);
        found.sort_unstable();
        assert_eq!(found, [0, 1, 2, 3], "from {start}");
    }
    placed[..4].fill(true);
    let mut found = first_loop(&sources, &placed, 6);
    found.sort_unstable();
    assert_eq!(found, [4, 5]);
}

/// Two lines that start in the order they end do not cross, whatever the
/// modules' IDs.
#[test]
fn a_column_follows_what_it_joins() {
    let columns = columns(5, &cables(&[(0, 3), (1, 2), (2, 4), (3, 4)]));
    let mut grid = Grid::new(&columns);
    assert_eq!(grid.crossings(), 1);
    grid.order();
    assert_eq!(grid.crossings(), 0);
}

/// A chain is a straight line, beside a lane that keeps its distance, and
/// return lines run under everything they pass, the shortest first.
#[test]
fn heights_keep_their_distances() {
    let room = Room {
        above: 50.0,
        below: 26.0,
    };
    let spaces = Spaces {
        row: 96.0,
        lane: 24.0,
        clear: 10.0,
    };
    let found = columns(4, &cables(&[(0, 1), (1, 2), (2, 3), (0, 3), (2, 1), (3, 0)]));
    assert_eq!(found.back, [(2, 1), (3, 0)]);
    let heights = Heights::new(&found, &[room; 4], spaces);
    assert_eq!(heights.tiles[1], heights.tiles[2]);
    let at = found.forward.binary_search(&(0, 3)).unwrap();
    assert_eq!(heights.lanes[at].len(), 2);
    for (lane, tile) in heights.lanes[at].iter().zip(&heights.tiles[1..3]) {
        assert!(*lane <= tile - 60.0 || *lane >= tile + 36.0, "{heights:?}");
    }
    let (near, far) = (heights.back[0].unwrap(), heights.back[1].unwrap());
    assert!(near >= heights.tiles[1] + 50.0 && far >= near + 24.0, "{heights:?}");
}

/// Numbers that would fall take their average, and rising ones stay.
#[test]
fn a_run_that_falls_is_evened_out() {
    let even = |numbers: &[f32]| rising(numbers.iter().copied());
    assert_eq!(even(&[1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    assert_eq!(even(&[4.0, 2.0, 3.0]), [3.0, 3.0, 3.0]);
    assert_eq!(even(&[1.0, 6.0, 2.0]), [1.0, 4.0, 4.0]);
    assert!(even(&[]).is_empty());
}
