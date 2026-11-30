use super::*;

/// A stroke is a box as long as the line and as wide as asked, turned to
/// the line's angle about its middle.
#[test]
fn a_stroke_is_a_turned_box() {
    let s = stroke(Point::new(0.0, 10.0), Point::new(10.0, 0.0), 1.5, Color::WHITE);
    let [x, y, w, h] = s.rect();
    assert!((w - 200f32.sqrt()).abs() < 1e-4 && (h - 1.5).abs() < 1e-6);
    assert!((x + w * 0.5 - 5.0).abs() < 1e-4 && (y + h * 0.5 - 5.0).abs() < 1e-4);
    assert!((s.angle() + std::f32::consts::FRAC_PI_4).abs() < 1e-6);
}

/// A dashed outline lays dashes along every edge, each `dash` long with
/// `gap` between, inside the box, and lays none for a zero dash.
#[test]
fn a_dashed_outline_runs_round_the_box() {
    let rect = Rect::new(Point::ORIGIN, Size::new(14.0, 7.0));
    let dashes = dashed(rect, 1.0, 4.0, 3.0, Color::WHITE);
    // 14 long: dashes at 0 and 7, each 4; 7 high: one at 0 of 4 and one of
    // 0 at 7, which is not laid.
    let top: Vec<[f32; 4]> = dashes
        .iter()
        .map(Shape::rect)
        .filter(|r| r[1] == 0.0 && r[3] == 1.0)
        .collect();
    assert_eq!(top, [[0.0, 0.0, 4.0, 1.0], [7.0, 0.0, 4.0, 1.0]]);
    assert!(dashes.iter().all(|d| {
        let [x, y, w, h] = d.rect();
        x >= 0.0 && y >= 0.0 && x + w <= 14.0 + 1e-4 && y + h <= 7.0 + 1e-4
    }));
    assert!(dashed(rect, 1.0, 0.0, 3.0, Color::WHITE).is_empty());
}
