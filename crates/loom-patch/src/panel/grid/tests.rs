use super::*;

/// Two rectangles that only touch do not overlap.
#[test]
fn touching_is_not_overlapping() {
    let a = Area::new((0, 0), (3, 3));
    assert!(!a.overlaps(&Area::new((3, 0), (3, 3))));
    assert!(a.overlaps(&Area::new((2, 2), (3, 3))));
    assert!(a.holds(&Area::new((1, 1), (2, 2))));
    assert!(!a.holds(&Area::new((1, 1), (3, 2))));
}

/// A panel with widgets on `taken`.
fn board(taken: &[Area]) -> Board {
    let mut board = Board::new([]);
    for area in taken {
        board.take(area);
    }
    board
}

/// The corner of a place.
fn corner(place: Option<Area>) -> Option<(i64, i64)> {
    place.map(|area| (area.x, area.y))
}

/// The first free place goes by rows and then columns, and stays in the
/// panel's width while there is room.
#[test]
fn the_first_free_place_is_in_reading_order() {
    let mut board = board(&[Area::new((0, 0), (3, 3))]);
    let first = |board: &mut Board, size, width| corner(board.first_free(size, width, Clear::OfWidgets));
    assert_eq!(first(&mut board, (3, 3), 12), Some((3, 0)));
    board.take(&Area::new((3, 0), (9, 1)));
    assert_eq!(first(&mut board, (3, 3), 12), Some((3, 1)), "under what is in the way");
    assert_eq!(
        first(&mut board, (6, 2), 4),
        Some((12, 0)),
        "too wide for the panel's width"
    );
}

/// The nearest free place is the nearest, and of two the first in reading
/// order. A number far off the panel counts as its edge.
#[test]
fn the_nearest_free_place() {
    let mut taken = board(&[Area::new((10, 10), (3, 3))]);
    let nearest = |board: &mut Board, at| corner(board.nearest_free((3, 3), at, Clear::OfWidgets));
    assert_eq!(nearest(&mut taken, (10, 10)), Some((10, 7)));
    assert_eq!(nearest(&mut board(&[]), (i64::MAX, 0)), Some((61, 0)));
}

/// A full panel has no free place, and only grows taller.
#[test]
fn a_full_panel_grows_down() {
    let mut full = board(&[Area::wide((0, 0), (64, 64))]);
    assert_eq!(full.first_free((3, 3), 12, Clear::OfWidgets), None);
    assert_eq!(full.nearest_free((3, 3), (0, 0), Clear::OfWidgets), None);
    let place = full.below((3, 3)).unwrap();
    assert_eq!((place.x, place.y), (0, 64));
    assert!(!place.fits());
    assert_eq!(board(&[Area::wide((0, 0), (64, 255))]).below((3, 3)), None);
}

/// Marks are in the way only of a search that must be clear of them.
#[test]
fn marks_are_in_the_way_when_asked() {
    let mut board = Board::new([Area::wide((0, 0), (12, 3)), Area::wide((-5, 300), (9, 9))]);
    assert_eq!(corner(board.first_free((3, 3), 12, Clear::OfAll)), Some((0, 3)));
    assert_eq!(corner(board.first_free((3, 3), 12, Clear::OfWidgets)), Some((0, 0)));
    assert!(
        board.is_free(&Area::new((0, 0), (3, 3))),
        "a mark takes no widget's place"
    );
    board.take(&Area::new((2, 2), (1, 1)));
    assert!(!board.is_free(&Area::new((0, 0), (3, 3))));
}

/// The search agrees with one that looks at every place, on many panels:
/// the first, the nearest, and the first below.
#[test]
fn the_search_agrees_with_a_plain_one() {
    let side = i64::from(MAX_SIDE);
    let mut seed = 7u64;
    let mut pick = |below: i64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as i64).rem_euclid(below)
    };
    for _ in 0..60 {
        let taken: Vec<Area> = (0..pick(90))
            .map(|_| Area::wide((pick(side), pick(MOST_ROWS)), (1 + pick(20), 1 + pick(12))))
            .collect();
        let size = (1 + pick(14) as u8, 1 + pick(9) as u8);
        let wanted = (pick(side), pick(side));
        let free: Vec<Area> = (0..=MOST_ROWS - i64::from(size.1))
            .flat_map(|y| (0..=side - i64::from(size.0)).map(move |x| Area::new((x, y), size)))
            .filter(|area| !taken.iter().any(|t| t.overlaps(area)))
            .collect();
        let far = |a: &&Area| (a.x - wanted.0).pow(2) + (a.y - wanted.1).pow(2);
        let mut board = board(&taken);
        let first = free.iter().find(|a| a.fits() && a.right() <= 12);
        let first = first.or_else(|| free.iter().find(|a| a.fits()));
        assert_eq!(board.first_free(size, 12, Clear::OfWidgets), first.copied());
        let nearest = free.iter().filter(|a| a.fits()).min_by_key(far);
        assert_eq!(board.nearest_free(size, wanted, Clear::OfWidgets), nearest.copied());
        assert_eq!(board.below(size), free.iter().find(|a| !a.fits()).copied());
        for area in free.iter().step_by(97) {
            assert!(board.is_free(area));
        }
    }
}

/// A search that found nothing is not made again for a size as large.
#[test]
fn a_full_panel_is_searched_once() {
    let mut board = board(&[Area::wide((0, 0), (64, 255))]);
    for _ in 0..1_000 {
        assert_eq!(board.nearest_free((3, 3), (9, 9), Clear::OfWidgets), None);
        assert_eq!(board.below((4, 5)), None);
    }
    assert!(board.rows_read < 2_000, "{}", board.rows_read);
}
