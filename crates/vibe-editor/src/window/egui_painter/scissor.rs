//! The clip rectangle of a primitive in pixels of the target.
//!
//! Adapted from `ScissorRect` of egui-wgpu 0.38.0 (<https://github.com/emilk/egui>),
//! Copyright (c) 2018-2021 Emil Ernerfeldt <emil.ernerfeldt@gmail.com>, used under the MIT
//! licence; its text is in `mod.rs`.

/// A rectangle in pixels, inside the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScissorRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl ScissorRect {
    /// The pixels of a clip rectangle given in points: each edge is rounded to the nearest
    /// pixel, then the rectangle is clamped to a target of `target_size` pixels.
    pub fn new(clip_rect: &egui::Rect, pixels_per_point: f32, target_size: [u32; 2]) -> Self {
        // A negative value becomes 0 in the conversion to `u32`.
        let to_pixel = |points: f32| (pixels_per_point * points).round() as u32;
        let min_x = to_pixel(clip_rect.min.x).clamp(0, target_size[0]);
        let min_y = to_pixel(clip_rect.min.y).clamp(0, target_size[1]);
        let max_x = to_pixel(clip_rect.max.x).clamp(min_x, target_size[0]);
        let max_y = to_pixel(clip_rect.max.y).clamp(min_y, target_size[1]);
        Self {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }

    /// Whether the rectangle covers no pixel.
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[cfg(test)]
mod tests {
    use super::ScissorRect;

    fn rect(min: [f32; 2], max: [f32; 2]) -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(min[0], min[1]), egui::pos2(max[0], max[1]))
    }

    #[test]
    fn points_are_scaled_and_rounded_to_pixels() {
        let scissor = ScissorRect::new(&rect([10.2, 20.6], [30.5, 40.4]), 2.0, [200, 200]);
        assert_eq!(
            scissor,
            ScissorRect {
                x: 20,
                y: 41,
                width: 41,
                height: 40,
            }
        );
    }

    #[test]
    fn a_rect_larger_than_the_target_is_clamped_to_it() {
        let scissor = ScissorRect::new(&rect([-50.0, -10.0], [900.0, 700.0]), 1.0, [800, 600]);
        assert_eq!(
            scissor,
            ScissorRect {
                x: 0,
                y: 0,
                width: 800,
                height: 600,
            }
        );
    }

    #[test]
    fn a_rect_outside_the_target_is_empty() {
        let right = ScissorRect::new(&rect([900.0, 10.0], [950.0, 20.0]), 1.0, [800, 600]);
        assert!(right.is_empty());
        assert_eq!(right.x, 800);
        let above = ScissorRect::new(&rect([10.0, -40.0], [20.0, -5.0]), 1.0, [800, 600]);
        assert!(above.is_empty());
    }

    #[test]
    fn an_inverted_rect_is_empty() {
        let scissor = ScissorRect::new(&rect([40.0, 40.0], [10.0, 10.0]), 1.0, [800, 600]);
        assert!(scissor.is_empty());
    }

    #[test]
    fn an_infinite_rect_covers_the_target() {
        let scissor = ScissorRect::new(&egui::Rect::EVERYTHING, 1.5, [640, 480]);
        assert_eq!(
            scissor,
            ScissorRect {
                x: 0,
                y: 0,
                width: 640,
                height: 480,
            }
        );
    }
}
