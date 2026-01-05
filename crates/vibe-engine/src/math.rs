//! Math types re-exported under the vibe namespace.
//!
//! This module provides a stable API boundary for math types, wrapping
//! glam types and adding convenience types like `Color`.
//!
//! # Example
//!
//! ```rust
//! use vibe_engine::math::{Vec3, Quat, Color};
//!
//! let position = Vec3::new(1.0, 2.0, 3.0);
//! let rotation = Quat::IDENTITY;
//! let color = Color::RED;
//! ```

// Re-export glam types under vibe namespace
pub use glam::{
    // Affine transforms
    Affine2,
    Affine3A,
    // Vectors
    IVec2,
    IVec3,
    IVec4,
    // Matrices
    Mat2,
    Mat3,
    Mat4,
    // Quaternions
    Quat,
    UVec2,
    UVec3,
    UVec4,
    Vec2,
    Vec3,
    Vec4,
};

use serde::{Deserialize, Serialize};

/// RGBA color with values in the range [0.0, 1.0].
///
/// Provides convenient constructors and named color constants.
///
/// # Example
///
/// ```rust
/// use vibe_engine::math::Color;
///
/// // Using named constants
/// let red = Color::RED;
/// let blue = Color::BLUE;
///
/// // Using constructors
/// let custom = Color::rgb(0.5, 0.3, 0.8);
/// let translucent = Color::rgba(1.0, 0.0, 0.0, 0.5);
///
/// // From hex (0xRRGGBBAA)
/// let hex_color = Color::hex(0xFF5500FF);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    /// Red component [0.0, 1.0]
    pub r: f32,
    /// Green component [0.0, 1.0]
    pub g: f32,
    /// Blue component [0.0, 1.0]
    pub b: f32,
    /// Alpha component [0.0, 1.0]
    pub a: f32,
}

impl Color {
    // Named color constants
    /// Pure red (1, 0, 0, 1)
    pub const RED: Self = Self::rgb(1.0, 0.0, 0.0);
    /// Pure green (0, 1, 0, 1)
    pub const GREEN: Self = Self::rgb(0.0, 1.0, 0.0);
    /// Pure blue (0, 0, 1, 1)
    pub const BLUE: Self = Self::rgb(0.0, 0.0, 1.0);
    /// White (1, 1, 1, 1)
    pub const WHITE: Self = Self::rgb(1.0, 1.0, 1.0);
    /// Black (0, 0, 0, 1)
    pub const BLACK: Self = Self::rgb(0.0, 0.0, 0.0);
    /// Yellow (1, 1, 0, 1)
    pub const YELLOW: Self = Self::rgb(1.0, 1.0, 0.0);
    /// Cyan (0, 1, 1, 1)
    pub const CYAN: Self = Self::rgb(0.0, 1.0, 1.0);
    /// Magenta (1, 0, 1, 1)
    pub const MAGENTA: Self = Self::rgb(1.0, 0.0, 1.0);
    /// Orange (1, 0.5, 0, 1)
    pub const ORANGE: Self = Self::rgb(1.0, 0.5, 0.0);
    /// Gray (0.5, 0.5, 0.5, 1)
    pub const GRAY: Self = Self::rgb(0.5, 0.5, 0.5);
    /// Dark gray (0.25, 0.25, 0.25, 1)
    pub const DARK_GRAY: Self = Self::rgb(0.25, 0.25, 0.25);
    /// Light gray (0.75, 0.75, 0.75, 1)
    pub const LIGHT_GRAY: Self = Self::rgb(0.75, 0.75, 0.75);
    /// Transparent (0, 0, 0, 0)
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);

    /// Creates a new color with the given RGB values and alpha of 1.0.
    #[inline]
    #[must_use]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// Creates a new color with the given RGBA values.
    #[inline]
    #[must_use]
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates a color from a hex value (0xRRGGBBAA format).
    ///
    /// # Example
    ///
    /// ```rust
    /// use vibe_engine::math::Color;
    ///
    /// let orange = Color::hex(0xFF8800FF); // Opaque orange
    /// let translucent_blue = Color::hex(0x0000FF80); // 50% transparent blue
    /// ```
    #[inline]
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // u8 values (0-255) fit precisely in f32
    pub fn hex(hex: u32) -> Self {
        Self::rgba(
            ((hex >> 24) & 0xFF) as f32 / 255.0,
            ((hex >> 16) & 0xFF) as f32 / 255.0,
            ((hex >> 8) & 0xFF) as f32 / 255.0,
            (hex & 0xFF) as f32 / 255.0,
        )
    }

    /// Creates a color from RGB bytes (0-255) with alpha of 255.
    #[inline]
    #[must_use]
    pub fn rgb_u8(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            1.0,
        )
    }

    /// Creates a color from RGBA bytes (0-255).
    #[inline]
    #[must_use]
    pub fn rgba_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::rgba(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            f32::from(a) / 255.0,
        )
    }

    /// Creates a grayscale color with the given intensity.
    #[inline]
    #[must_use]
    pub const fn grayscale(intensity: f32) -> Self {
        Self::rgb(intensity, intensity, intensity)
    }

    /// Returns the color with a new alpha value.
    #[inline]
    #[must_use]
    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self::rgba(self.r, self.g, self.b, alpha)
    }

    /// Linearly interpolates between two colors.
    #[inline]
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self::rgba(
            self.r + (other.r - self.r) * t,
            self.g + (other.g - self.g) * t,
            self.b + (other.b - self.b) * t,
            self.a + (other.a - self.a) * t,
        )
    }

    /// Converts to an array [r, g, b, a].
    #[inline]
    #[must_use]
    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// Converts to an RGB array [r, g, b].
    #[inline]
    #[must_use]
    pub const fn to_rgb_array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::WHITE
    }
}

impl From<Color> for [f32; 4] {
    #[inline]
    fn from(color: Color) -> Self {
        color.to_array()
    }
}

impl From<Color> for [f32; 3] {
    #[inline]
    fn from(color: Color) -> Self {
        color.to_rgb_array()
    }
}

impl From<Color> for Vec4 {
    #[inline]
    fn from(color: Color) -> Self {
        Vec4::new(color.r, color.g, color.b, color.a)
    }
}

impl From<Vec4> for Color {
    #[inline]
    fn from(v: Vec4) -> Self {
        Self::rgba(v.x, v.y, v.z, v.w)
    }
}

impl From<[f32; 4]> for Color {
    #[inline]
    fn from(arr: [f32; 4]) -> Self {
        Self::rgba(arr[0], arr[1], arr[2], arr[3])
    }
}

impl From<[f32; 3]> for Color {
    #[inline]
    fn from(arr: [f32; 3]) -> Self {
        Self::rgb(arr[0], arr[1], arr[2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_constants() {
        assert_eq!(Color::RED.to_array(), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(Color::GREEN.to_array(), [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(Color::BLUE.to_array(), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(Color::WHITE.to_array(), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(Color::BLACK.to_array(), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn test_color_hex() {
        let color = Color::hex(0xFF0000FF);
        assert_eq!(color.r, 1.0);
        assert_eq!(color.g, 0.0);
        assert_eq!(color.b, 0.0);
        assert_eq!(color.a, 1.0);
    }

    #[test]
    fn test_color_lerp() {
        let a = Color::BLACK;
        let b = Color::WHITE;
        let mid = a.lerp(b, 0.5);
        assert!((mid.r - 0.5).abs() < 0.001);
        assert!((mid.g - 0.5).abs() < 0.001);
        assert!((mid.b - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_color_with_alpha() {
        let color = Color::RED.with_alpha(0.5);
        assert_eq!(color.r, 1.0);
        assert_eq!(color.a, 0.5);
    }

    #[test]
    fn test_color_conversions() {
        let color = Color::rgb(0.5, 0.6, 0.7);
        let arr: [f32; 4] = color.into();
        assert_eq!(arr, [0.5, 0.6, 0.7, 1.0]);

        let vec: Vec4 = color.into();
        assert_eq!(vec, Vec4::new(0.5, 0.6, 0.7, 1.0));

        let back: Color = vec.into();
        assert_eq!(back, color);
    }
}
