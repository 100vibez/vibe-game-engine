//! The contrast ratio of WCAG 2.2, by which the design page states the contrast of its tokens.

use egui::Color32;

/// The contrast ratio of two opaque colours, from 1 (the same) to 21 (black and white), as
/// WCAG 2.2 defines it: `(L1 + 0.05) / (L2 + 0.05)`, where L1 is the relative luminance of the
/// lighter colour. Alpha is ignored.
#[must_use]
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The relative luminance of WCAG 2.2: sRGB channels made linear, weighted by how bright each
/// looks.
fn relative_luminance(colour: Color32) -> f32 {
    let linear = |channel: u8| {
        let c = f32::from(channel) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(colour.r()) + 0.7152 * linear(colour.g()) + 0.0722 * linear(colour.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_21_and_a_colour_on_itself_is_1() {
        let ratio = contrast_ratio(Color32::BLACK, Color32::WHITE);
        assert!((ratio - 21.0).abs() < 1e-4, "{ratio}");
        let grey = Color32::from_gray(119);
        assert!((contrast_ratio(grey, grey) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_order_of_the_colours_does_not_matter() {
        let (a, b) = (
            Color32::from_rgb(76, 141, 255),
            Color32::from_rgb(26, 27, 30),
        );
        assert_eq!(contrast_ratio(a, b), contrast_ratio(b, a));
    }

    /// #767676 on white is the darkest grey that meets 4.5:1, the example of WCAG's
    /// understanding document of 1.4.3.
    #[test]
    fn grey_767676_on_white_is_just_over_4_5() {
        let ratio = contrast_ratio(Color32::from_gray(0x76), Color32::WHITE);
        assert!((4.5..4.6).contains(&ratio), "{ratio}");
    }
}
