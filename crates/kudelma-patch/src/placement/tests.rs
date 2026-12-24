use super::*;

/// Round numbers, so a position can be read off the rules.
const SPACING: Spacing = Spacing {
    column_gap: 4.0,
    gap: 2.0,
    min_width: 10.0,
};

/// A tile 10 wide and `height` tall that is no sink.
fn tile(height: f32) -> PlacedTile {
    PlacedTile {
        width: 10.0,
        height,
        sink: false,
    }
}

/// The positions of `tiles`, fed by `cables` of `(from, to)`, starting from
/// the `saved` ones.
fn placed(
    tiles: &[(u32, PlacedTile)],
    cables: &[(u32, u32)],
    saved: &[(u32, (f32, f32))],
) -> BTreeMap<u32, (f32, f32)> {
    let mut sources: Sources = tiles.iter().map(|&(id, _)| (id, Vec::new())).collect();
    for &(from, to) in cables {
        let list = sources.get_mut(&to).expect("the cable ends at a tile");
        list.push((list.len(), from));
    }
    let mut positions = saved.iter().copied().collect();
    place(&tiles.iter().copied().collect(), sources, SPACING, &mut positions);
    positions
}

/// Rules 1 and 5: a chain is one row, each column past the widest tile of
/// the one before it.
#[test]
fn a_chain_is_one_row_in_columns_of_the_widest_tile() {
    let wide = PlacedTile {
        width: 25.0,
        ..tile(5.0)
    };
    let p = placed(&[(1, wide), (2, tile(5.0)), (3, tile(5.0))], &[(1, 2), (2, 3)], &[]);
    assert_eq!(p[&1], (0.0, 0.0));
    assert_eq!(p[&2], (29.0, 0.0), "25 wide, and a gap of 4");
    assert_eq!(p[&3], (43.0, 0.0), "10 wide, and a gap of 4");
}

/// Rule 6: tiles of one column keep the gap below the tile's own height.
#[test]
fn tiles_of_a_column_stack_by_their_height() {
    let p = placed(&[(1, tile(7.0)), (2, tile(5.0))], &[], &[]);
    assert_eq!((p[&1], p[&2]), ((0.0, 0.0), (0.0, 9.0)));
}

/// Rule 3: a sink goes in the last column, though its source is in the
/// first.
#[test]
fn a_sink_goes_in_the_last_column() {
    let sink = PlacedTile {
        sink: true,
        ..tile(5.0)
    };
    let p = placed(&[(1, tile(5.0)), (2, tile(5.0)), (3, sink)], &[(1, 2), (1, 3)], &[]);
    assert!(p[&3].0 > p[&2].0, "{p:?}");
}

/// Rule 2: a loop opens where the signal enters it, so only its return
/// cable runs backwards.
#[test]
fn a_loop_opens_where_the_signal_enters() {
    let tiles = [(1, tile(5.0)), (2, tile(5.0)), (3, tile(5.0))];
    let p = placed(&tiles, &[(1, 3), (3, 2), (2, 3)], &[]);
    assert!(p[&1].0 < p[&3].0 && p[&3].0 < p[&2].0, "{p:?}");
}

/// A saved position stays, and a new tile goes below it.
#[test]
fn saved_positions_stay_and_new_tiles_go_below() {
    let p = placed(&[(1, tile(5.0)), (2, tile(5.0))], &[], &[(1, (30.0, 8.0))]);
    assert_eq!(p[&1], (30.0, 8.0));
    assert_eq!(p[&2], (0.0, 15.0), "8 down, 5 tall, and a gap of 2");
}

/// The columns as rules 1 and 2 of auto-placement.md give them, worked out
/// the plain way: before each placement, scan every module left for the
/// lowest ID whose sources all have a column, or else the one with the most
/// sources placed. Slow on a large patch, so only a check for
/// [`columns_by_flow`].
fn plain_columns(sources: &Sources) -> BTreeMap<u32, usize> {
    let mut depth: BTreeMap<u32, usize> = BTreeMap::new();
    while depth.len() < sources.len() {
        let placed = |list: &[(usize, u32)]| list.iter().filter(|(_, s)| depth.contains_key(s)).count();
        let waiting = sources.iter().filter(|(id, _)| !depth.contains_key(id));
        let next = waiting
            .clone()
            .find(|(_, list)| placed(list) == list.len())
            .or_else(|| waiting.max_by_key(|(id, list)| (placed(list), Reverse(**id))))
            .map(|(id, _)| *id);
        let Some(id) = next else { break };
        let d = sources[&id]
            .iter()
            .filter_map(|(_, s)| depth.get(s))
            .map(|d| d + 1)
            .max()
            .unwrap_or(0);
        depth.insert(id, d);
    }
    depth
}

/// [`columns_by_flow`] gives the columns the plain scan gives, on random
/// graphs with chains, loops, cables to themselves, several cables from one
/// source, and sources that are not tiles.
#[test]
fn the_columns_agree_with_a_plain_scan() {
    let mut seed = 0x1234_5678_9ABC_DEF1_u64;
    let mut below = |most: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % most
    };
    for _ in 0..500 {
        let modules = 1 + below(30);
        let mut sources: Sources = (0..modules).map(|id| (id as u32 * 3, Vec::new())).collect();
        for port in 0..below(3 * modules + 1) {
            let to = below(modules) as u32 * 3;
            // Now and then a source that is not a tile.
            let from = below(modules + 2) as u32 * 3;
            sources.get_mut(&to).unwrap().push((port as usize, from));
        }
        assert_eq!(columns_by_flow(&sources), plain_columns(&sources), "{sources:?}");
    }
}
