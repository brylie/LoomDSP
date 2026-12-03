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

/// The first free place goes by rows and then columns, and stays in the
/// panel's width while there is room.
#[test]
fn the_first_free_place_is_in_reading_order() {
    let mut taken = vec![Area::new((0, 0), (3, 3))];
    let place = first_free((3, 3), 12, &taken).unwrap();
    assert_eq!((place.x, place.y), (3, 0));
    taken.push(Area::new((3, 0), (9, 1)));
    let place = first_free((3, 3), 12, &taken).unwrap();
    assert_eq!((place.x, place.y), (3, 1), "under what is in the way");
    let place = first_free((6, 2), 4, &taken).unwrap();
    assert_eq!((place.x, place.y), (12, 0), "too wide for the panel's width");
}

/// The nearest free place is the nearest, and of two the first in reading
/// order. A number far off the panel counts as its edge.
#[test]
fn the_nearest_free_place() {
    let taken = [Area::new((10, 10), (3, 3))];
    let place = nearest_free((3, 3), (10, 10), &taken).unwrap();
    assert_eq!((place.x, place.y), (10, 7));
    let place = nearest_free((3, 3), (i64::MAX, 0), &[]).unwrap();
    assert_eq!((place.x, place.y), (61, 0));
}

/// A full panel has no free place, and only grows taller.
#[test]
fn a_full_panel_grows_down() {
    let full = [Area::wide((0, 0), (64, 64))];
    assert_eq!(first_free((3, 3), 12, &full), None);
    assert_eq!(nearest_free((3, 3), (0, 0), &full), None);
    let place = below((3, 3), &full).unwrap();
    assert_eq!((place.x, place.y), (0, 64));
    assert!(!place.fits());
    assert_eq!(below((3, 3), &[Area::wide((0, 0), (64, 255))]), None);
}
