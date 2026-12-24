use super::*;

/// Black on white is 21:1, a colour on itself 1:1, in either order; #767676
/// on white is the well-known 4.54:1 grey.
#[test]
fn contrast_ratio_matches_reference_values() {
    assert!((contrast_ratio(Color::BLACK, Color::WHITE) - 21.0).abs() < 1e-3);
    assert!((contrast_ratio(Color::WHITE, Color::BLACK) - 21.0).abs() < 1e-3);
    assert!((contrast_ratio(Color::WHITE, Color::WHITE) - 1.0).abs() < 1e-6);
    let grey = Color::rgb8(0x76, 0x76, 0x76);
    assert!((contrast_ratio(grey, Color::WHITE) - 4.54).abs() < 0.01);
}

/// Pure black to pure white is ΔE 100 in CIE76, and a colour is ΔE 0 from
/// itself.
#[test]
fn delta_e_matches_reference_values() {
    assert!((delta_e(Color::BLACK, Color::WHITE) - 100.0).abs() < 0.1);
    let red = Color::rgb8(0xE0, 0x4F, 0x4F);
    assert!(delta_e(red, red) < 1e-6);
    assert!((lab(Color::WHITE)[0] - 100.0).abs() < 0.1);
}

/// The simulations keep greys grey and leave normal vision as it is; red
/// and green, far apart in normal vision, come close for a viewer with no
/// red or no green cones, and blue and green for one with no blue cones.
#[test]
fn the_simulations_lose_the_axis_each_viewer_lacks() {
    let grey = Color::rgb(0.5, 0.5, 0.5);
    for vision in Vision::ALL {
        let seen = vision.simulate(grey);
        assert!(
            (seen.r - seen.g).abs() < 0.01 && (seen.g - seen.b).abs() < 0.01,
            "{vision:?}"
        );
    }
    let red = Color::rgb8(0xD0, 0x50, 0x30);
    let green = Color::rgb8(0x70, 0x90, 0x30);
    assert_eq!(Vision::Normal.simulate(red), red);
    let normal = Vision::Normal.delta_e(red, green);
    assert!(Vision::Protanopia.delta_e(red, green) < normal / 2.0);
    assert!(Vision::Deuteranopia.delta_e(red, green) < normal / 2.0);
    let blue = Color::rgb8(0x30, 0x80, 0xD0);
    let teal = Color::rgb8(0x30, 0xA0, 0x90);
    assert!(Vision::Tritanopia.delta_e(blue, teal) < Vision::Normal.delta_e(blue, teal));
    assert_eq!(
        Vision::Protanopia.simulate(Color::rgba(0.5, 0.5, 0.5, 0.3)).a,
        0.3,
        "alpha kept"
    );
}

/// A picture's pixels are each seen as their colour is, with their alpha
/// kept, and normal vision changes none.
#[test]
fn a_picture_is_seen_pixel_by_pixel() {
    let pixels = [0xD0, 0x50, 0x30, 0xFF, 0x80, 0x80, 0x80, 0x40];
    assert_eq!(Vision::Normal.simulate_rgba(&pixels), pixels);
    let seen = Vision::Protanopia.simulate_rgba(&pixels);
    let colour = Vision::Protanopia.simulate(Color::rgb8(0xD0, 0x50, 0x30));
    let bytes = [colour.r, colour.g, colour.b].map(|part| (part * 255.0).round() as u8);
    assert_eq!(seen[..3], bytes);
    assert_eq!((seen[3], seen[7]), (0xFF, 0x40));
    assert_eq!(seen.len(), pixels.len());
}
