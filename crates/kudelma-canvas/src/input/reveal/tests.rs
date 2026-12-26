//! The slide of a tile that grew (free-places.md, A tile that grows).

use super::*;

/// The outline starts on the old place, is past half the way at half the
/// time, and ends on the new place. A clock that stands still ends nothing.
#[test]
fn the_outline_slides_from_the_old_place_to_the_new() {
    let rect = |x: f32| Rect::new(Point::new(x, 0.0), Size::new(100.0, 60.0));
    let start = Instant::now();
    let mut grown = Grown {
        key: Some(1),
        slide: Some(Slide {
            tile: GrownTile {
                from: rect(0.0),
                to: rect(200.0),
            },
            start,
            now: start,
        }),
    };
    let x = |grown: &Grown| grown.slide.as_ref().map(|slide| slide.outline().x);
    assert!(grown.step(start));
    assert_eq!(x(&grown), Some(0.0));
    assert!(grown.step(start + kudelma_style::limits::TILE_SLIDE / 2));
    assert_eq!(x(&grown), Some(175.0));
    assert!(grown.step(start + kudelma_style::limits::TILE_SLIDE));
    assert!(!grown.slides());
    assert!(!grown.step(start + kudelma_style::limits::TILE_SLIDE));
}
