//! How a two-way box draws its choice (panel-widgets.md, Two-way box).

use super::*;

/// A two-way box's pips say which choice is chosen by shape: on the first
/// choice the left pip is filled and the right a ring, and on the second
/// the other way round, both centred where a list's arrow is. Their colour
/// is 3:1 or more on the box, on a tile's well and on a face's slot (WCAG
/// 2.2, SC 1.4.1 and 1.4.11; panel-widgets.md, Two-way box).
#[test]
fn the_pips_of_a_two_way_box_show_the_choice_by_shape_at_3_to_1() {
    let style = kudelma_style::DARK;
    let controls = &style.canvas.controls;
    let box_rect = Rect::new(Point::new(10.0, 20.0), Size::new(90.0, 28.0));
    let dim = style.surfaces.text_dim;
    let radius = controls.two_way_pip * 0.5;
    let middle = box_rect.x + box_rect.width - controls.arrow_inset + controls.arrow[0] * 0.5;
    let offset = (controls.two_way_pip + controls.two_way_pip_gap) * 0.5;
    let at = |x: f32| Point::new(x, box_rect.center_y());
    let filled = |x: f32| circle(at(x), radius, dim, Color::TRANSPARENT, 0.0);
    let ring = |x: f32| circle(at(x), radius, Color::TRANSPARENT, dim, controls.two_way_pip_ring);
    let (left, right) = (middle - offset, middle + offset);
    // A shape has no equality of its own; its debug text holds every field.
    let text = |shapes: [Shape; 2]| format!("{shapes:?}");
    assert_eq!(
        text(two_way_pips(box_rect, 0.0, &style)),
        text([filled(left), ring(right)])
    );
    assert_eq!(
        text(two_way_pips(box_rect, 1.0, &style)),
        text([ring(left), filled(right)])
    );
    for behind in [style.surfaces.well, style.surfaces.slot] {
        let contrast = kudelma_style::measure::contrast_ratio(dim, behind);
        assert!(contrast >= 3.0, "{contrast}");
    }
}
