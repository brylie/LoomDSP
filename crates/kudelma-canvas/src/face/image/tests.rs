use super::*;
use crate::face::{Archetype, FaceView, state_space::PathForm};

/// A state space face's layout, 240 world units square.
fn layout() -> FaceLayout {
    let face = FaceView {
        bars_below: 0,
        archetype: Archetype::StateSpace {
            signal: SignalRole::Modulation,
            path: PathForm::Point,
        },
        width: 12,
        height: 12,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(13.0, 77.0), Size::new(240.0, 240.0)), &face)
}

/// An image holds as many points as its side says, or is none.
#[test]
fn an_image_is_whole() {
    assert!(FaceImage::new(2, vec![0; 4]).is_some());
    assert!(FaceImage::new(2, vec![0; 3]).is_none());
    assert!(FaceImage::new(0, Vec::new()).is_none());
}

/// The image fills the well, so its edges lie a little outside the plot, by
/// as much on the left as on the right, and a place on the plot is the same
/// place on the image.
#[test]
fn the_edges_put_the_plot_where_the_image_has_it() {
    let layout = layout();
    let [left, bottom, right, top] = layout.image_edges();
    assert!((-0.2..=0.0).contains(&left) && (1.0..1.2).contains(&right));
    assert!((left + right - 1.0).abs() < 0.01 && bottom < top);
    let place = layout.image_place();
    let middle = layout.at(0.5, 0.5);
    let across = (0.5 - left) / (right - left);
    assert!((place.x + across * place.width - middle.x).abs() < 0.5);
}

/// The colours come from the style: near black inside, and a brighter edge
/// than far outside.
#[test]
fn the_style_gives_the_colours() {
    let image = Arc::new(FaceImage::new(1, vec![0]).expect("an image"));
    let drawn = drawn(&layout(), (3, 0), &image, SignalRole::Modulation, &DARK);
    assert_eq!(drawn.instance.inside, packed(DARK.faces.state.inside));
    assert!(drawn.instance.near[2] > drawn.instance.far[2]);
    assert_eq!(std::mem::size_of::<ImageInstance>(), 80);
}
