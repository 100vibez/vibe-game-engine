//! A picture of a fixed size in pixels, shown in the window by a whole factor (REQ-RND-057,
//! `docs/decisions/ADR-0077-fixed-view.md`).

use glam::Vec2;

/// The picture is drawn at a fixed size in pixels, such as 320 × 180, and shown in the middle
/// of the window, each of its pixels a square of N × N pixels of the window. N is the largest
/// whole number with which the picture fits, and the rest of the window has the colour
/// [`border`](Self::border).
///
/// A window that is smaller than the picture shows all of it, made smaller with a linear
/// filter. Its pixels then cannot all be of the same size.
///
/// It is a version of [`Smoothing`](crate::Smoothing), as it delivers the picture at the size
/// of the window. It smooths no edge.
///
/// ```
/// use vibe_renderer::{FixedView, RenderConfig, Smoothing};
///
/// let config = RenderConfig {
///     smoothing: Smoothing::FixedView(FixedView::new(320, 180).with_border([0x1d, 0x2b, 0x53])),
///     ..RenderConfig::for_2d()
/// };
/// // In a window of 1920 × 1080, each pixel of the picture is 6 × 6 pixels.
/// assert_eq!(FixedView::new(320, 180).factor((1920, 1080)), 6.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedView {
    /// The width of the picture in pixels, at least 1.
    pub width: u32,
    /// The height of the picture in pixels, at least 1.
    pub height: u32,
    /// The colour around the picture: red, green and blue as a picture file stores them, as
    /// [`RenderConfig::background`](crate::RenderConfig::background). It reaches the screen as
    /// it is when tone mapping, exposure and bloom leave the picture as it is, as in
    /// [`RenderConfig::for_2d`](crate::RenderConfig::for_2d). Black when it is not set.
    pub border: [u8; 3],
}

impl FixedView {
    /// A picture of `width` × `height` pixels, with a black border.
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            border: [0; 3],
        }
    }

    /// The same with another colour around the picture.
    #[must_use]
    pub const fn with_border(self, border: [u8; 3]) -> Self {
        Self { border, ..self }
    }

    /// How many pixels of a window of this size, in pixels, show one pixel of the picture, in
    /// each direction. A whole number of at least 1, and a part of 1 in a window that is
    /// smaller than the picture.
    #[must_use]
    pub fn factor(&self, window: (u32, u32)) -> f32 {
        shown_in((self.width, self.height), window).factor
    }

    /// Where the top left corner of the picture is in a window of this size, in pixels from the
    /// top left corner of the window. A whole number of pixels, unless the picture is made
    /// smaller.
    #[must_use]
    pub fn corner(&self, window: (u32, u32)) -> Vec2 {
        shown_in((self.width, self.height), window).corner
    }
}

/// Where a picture is in a window, and how large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shown {
    /// The top left corner, in pixels of the window.
    pub corner: Vec2,
    /// The width and the height, in pixels of the window.
    pub size: Vec2,
    /// Pixels of the window for one pixel of the picture.
    pub factor: f32,
}

/// Where a picture of `picture` pixels is shown in a window of `window` pixels: as large as a
/// whole factor allows, in the middle, and closer to the top left corner by half a pixel when
/// the rest is odd. In a smaller window, as large as fits.
pub(crate) fn shown_in(picture: (u32, u32), window: (u32, u32)) -> Shown {
    let picture = (picture.0.max(1), picture.1.max(1));
    let whole = (window.0 / picture.0).min(window.1 / picture.1);
    if whole >= 1 {
        let size = (picture.0 * whole, picture.1 * whole);
        let corner = ((window.0 - size.0) / 2, (window.1 - size.1) / 2);
        return Shown {
            corner: Vec2::new(corner.0 as f32, corner.1 as f32),
            size: Vec2::new(size.0 as f32, size.1 as f32),
            factor: whole as f32,
        };
    }
    let picture = Vec2::new(picture.0 as f32, picture.1 as f32);
    let window = Vec2::new(window.0 as f32, window.1 as f32);
    let factor = (window / picture).min_element();
    let size = picture * factor;
    Shown {
        corner: ((window - size) / 2.0).floor().max(Vec2::ZERO),
        size,
        factor,
    }
}

#[cfg(test)]
mod tests;
