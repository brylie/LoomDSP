//! The colour measures that the floors, the tests, and the token export
//! share: the WCAG 2.2 contrast ratio, CIE76 ΔE in CIE Lab, and the
//! colour-vision simulations of Machado, Oliveira, and Fernandes (2009) at
//! severity 1, in linear sRGB.
//!
//! Background: [Colour roles and colour vision](../../docs/learn/colour-roles-and-colour-vision.md).

use kudelma_ui_core::Color;

/// Relative luminance of a colour, from 0 (black) to 1 (white), as defined
/// by [WCAG 2](https://www.w3.org/TR/WCAG22/#dfn-relative-luminance), with
/// its 0.03928 threshold. Alpha is ignored: pass the colour as it looks
/// over its background.
pub fn relative_luminance(colour: Color) -> f32 {
    let linear = |c: f32| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(colour.r) + 0.7152 * linear(colour.g) + 0.0722 * linear(colour.b)
}

/// Contrast ratio between two colours, from 1 (identical) to 21 (black on
/// white). The order does not matter. WCAG 2.2 asks for 4.5 for normal
/// text ([1.4.3](https://www.w3.org/TR/WCAG22/#contrast-minimum)) and 3 for
/// a mark that identifies a control
/// ([1.4.11](https://www.w3.org/TR/WCAG22/#non-text-contrast)). The same
/// number is the luminance ratio of two marks drawn side by side.
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// An sRGB channel in linear light (IEC 61966-2-1).
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light as an sRGB channel, clamped to 0 to 1.
fn encode(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// CIE L*a*b* of an sRGB colour, D65 white.
pub fn lab(colour: Color) -> [f32; 3] {
    let (r, g, b) = (linear(colour.r), linear(colour.g), linear(colour.b));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.950_47;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.088_83;
    let f = |t: f32| {
        if t > 0.008_856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    [116.0 * f(y) - 16.0, 500.0 * (f(x) - f(y)), 200.0 * (f(y) - f(z))]
}

/// The CIE76 colour difference: the distance between two colours in CIE
/// Lab. About 2.3 is the smallest difference most people notice side by
/// side; the role colours keep at least 14 apart.
pub fn delta_e(a: Color, b: Color) -> f32 {
    let (a, b) = (lab(a), lab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// How a viewer sees colour: normal vision, or one of the three
/// dichromacies the floors check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vision {
    /// Normal colour vision.
    Normal,
    /// No long-wavelength (red) cones.
    Protanopia,
    /// No medium-wavelength (green) cones.
    Deuteranopia,
    /// No short-wavelength (blue) cones.
    Tritanopia,
}

impl Vision {
    /// Every vision the floors check.
    pub const ALL: [Self; 4] = [Self::Normal, Self::Protanopia, Self::Deuteranopia, Self::Tritanopia];

    /// Machado, Oliveira, and Fernandes (IEEE TVCG 2009), severity 1: the
    /// matrix that maps linear sRGB to what this viewer sees. `None` for
    /// normal vision.
    fn matrix(self) -> Option<[[f32; 3]; 3]> {
        match self {
            Self::Normal => None,
            Self::Protanopia => Some([
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ]),
            Self::Deuteranopia => Some([
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ]),
            Self::Tritanopia => Some([
                [1.255_528, -0.076_749, -0.178_779],
                [-0.078_411, 0.930_809, 0.147_602],
                [0.004_733, 0.691_367, 0.303_900],
            ]),
        }
    }

    /// `colour` as this viewer sees it, applied in linear light. Alpha is
    /// kept.
    pub fn simulate(self, colour: Color) -> Color {
        let Some(m) = self.matrix() else { return colour };
        let rgb = [linear(colour.r), linear(colour.g), linear(colour.b)];
        let row = |r: [f32; 3]| encode(r[0] * rgb[0] + r[1] * rgb[1] + r[2] * rgb[2]);
        Color::rgba(row(m[0]), row(m[1]), row(m[2]), colour.a)
    }

    /// A picture as this viewer sees it: RGBA bytes, four to a pixel.
    pub fn simulate_rgba(self, pixels: &[u8]) -> Vec<u8> {
        let part = |byte: u8| f32::from(byte) / f32::from(u8::MAX);
        let byte = |part: f32| (part.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8;
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                let c = self.simulate(Color::rgba(part(p[0]), part(p[1]), part(p[2]), part(p[3])));
                [byte(c.r), byte(c.g), byte(c.b), p[3]]
            })
            .collect()
    }

    /// The ΔE between two colours as this viewer sees them.
    pub fn delta_e(self, a: Color, b: Color) -> f32 {
        delta_e(self.simulate(a), self.simulate(b))
    }
}

#[cfg(test)]
mod tests;
