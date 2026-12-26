use super::*;

/// Brighter to the right, and to the top by the view's first number.
fn slope(view: &ImageView, [x, y]: [f32; 2]) -> u8 {
    (100.0 * x + view[0] as f32 * y) as u8
}

/// An image of [`slope`] over the unit square.
fn want(first: f64) -> ImageWant {
    ImageWant {
        view: [first, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        at: slope,
        edges: [0.0, 0.0, 1.0, 1.0],
        tile: 1,
    }
}

/// The coarse image comes first and the sharp one after it, each once, with
/// its rows from the top; then there is nothing left to do.
#[test]
fn a_coarse_image_comes_before_the_sharp_one() {
    let wants = HashMap::from([((1, 0), want(100.0))]);
    let mut painter = Painter::default();
    // As many rows as the coarse image has.
    let mut rows = 0;
    painter.work(&wants, || {
        rows += 1;
        rows > SIDES[0]
    });
    let coarse = painter.ready();
    assert_eq!(coarse.len(), 1);
    assert_eq!(coarse[0].1.side(), SIDES[0]);
    let values = coarse[0].1.values();
    assert!(
        values[0] > values[values.len() - SIDES[0] as usize],
        "the top is brighter"
    );
    assert!(values[SIDES[0] as usize - 1] > values[0], "the right is brighter");
    assert!(painter.is_busy());
    painter.sent(&coarse);
    assert!(painter.ready().is_empty());
    painter.work(&wants, || false);
    assert_eq!(painter.ready()[0].1.side(), SIDES[1]);
    assert!(!painter.is_busy());
}

/// The same view is not worked out again; a new one, or one on another tile,
/// starts from the coarse image; and a face that left the screen is forgotten.
#[test]
fn only_a_new_view_is_worked_out() {
    let mut painter = Painter::default();
    let first = HashMap::from([((1, 0), want(100.0))]);
    painter.work(&first, || false);
    painter.sent(&painter.ready());
    painter.work(&first, || panic!("nothing to work out"));
    let moved = ImageWant { tile: 9, ..want(100.0) };
    painter.work(&HashMap::from([((1, 0), moved)]), || true);
    assert!(painter.is_busy(), "the new tile has no image");
    painter.work(&HashMap::from([((1, 0), want(50.0))]), || true);
    assert!(painter.is_busy() && painter.ready().is_empty());
    painter.work(&HashMap::new(), || false);
    assert!(!painter.is_busy() && painter.ready().is_empty());
}
