//! Colour grading: the white balance, the contrast, the saturation and the tints that a scene
//! sets, on the light just before the tone curve (REQ-RND-098, ADR-0178).

mod white;

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec3};
use serde::{Deserialize, Serialize};

/// The temperature that changes nothing: that of the white of a display.
const NEUTRAL_TEMPERATURE: f32 = 6500.0;
/// The part of each channel in the brightness of a colour (Rec. 709).
const BRIGHTNESS: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
/// The strongest contrast and saturation that the shader gets. Above it, very bright light
/// would leave the range of numbers.
const MOST: f32 = 4.0;

/// The colour grading of a scene: a setting that an entity of the scene carries, as it carries
/// the fog. The defaults change nothing, and a scene without it has none.
///
/// The three colours tint the dark, the middle and the bright parts of the picture. Only
/// their hue and their strength count, not how bright they are: any grey changes nothing.
///
/// A value outside of what makes sense, such as a temperature of 0, takes the nearest one that
/// does. A value that is not a number is the default.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneGrade {
    /// The colour temperature, in kelvin, of the light that becomes white, as on a camera.
    /// 6500 changes nothing, a lower value makes the picture cooler, a higher one warmer.
    pub temperature: f32,
    /// From green at -100 to magenta at 100. 0 changes nothing.
    pub tint: f32,
    /// How far light is from middle grey: 1 changes nothing, below 1 is flatter.
    pub contrast: f32,
    /// How strong the colours are: 1 changes nothing, 0 is black and white.
    pub saturation: f32,
    /// The tint of the dark parts, in linear RGB.
    pub shadows: [f32; 3],
    /// The tint of the parts around middle grey, in linear RGB.
    pub midtones: [f32; 3],
    /// The tint of the bright parts, in linear RGB.
    pub highlights: [f32; 3],
}
vibe_core::resource!(SceneGrade);

impl Default for SceneGrade {
    fn default() -> Self {
        Self {
            temperature: NEUTRAL_TEMPERATURE,
            tint: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            shadows: [1.0; 3],
            midtones: [1.0; 3],
            highlights: [1.0; 3],
        }
    }
}

/// What the shader reads of a [`SceneGrade`]. All zeros is no grading.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub(crate) struct GradeUniform {
    /// The columns of the matrix of the white balance. The fourth value of the first is 1 if
    /// there is anything to do.
    white: [[f32; 4]; 3],
    /// The tint of the dark parts, and the contrast.
    shadows: [f32; 4],
    /// The tint of the middle, and the saturation.
    midtones: [f32; 4],
    /// The tint of the bright parts.
    highlights: [f32; 4],
}

impl SceneGrade {
    /// The contrast that the shader gets.
    pub(crate) fn contrast(&self) -> f32 {
        if self.contrast.is_nan() {
            return 1.0;
        }
        self.contrast.clamp(0.0, MOST)
    }

    /// What the shader reads for these settings.
    pub(crate) fn uniform(&self) -> GradeUniform {
        let default = Self::default();
        let within = |value: f32, neutral: f32, low, high| {
            let value = if value.is_nan() { neutral } else { value };
            value.clamp(low, high)
        };
        let contrast = self.contrast();
        let saturation = within(self.saturation, default.saturation, 0.0, MOST);
        let temperature = within(
            self.temperature,
            default.temperature,
            white::COOLEST_LIGHT,
            white::HOTTEST_LIGHT,
        );
        let green = within(self.tint, default.tint, -100.0, 100.0);
        let tints = [self.shadows, self.midtones, self.highlights].map(tint);
        #[allow(clippy::float_cmp)]
        let neutral = (temperature, green, contrast, saturation)
            == (NEUTRAL_TEMPERATURE, 0.0, 1.0, 1.0)
            && tints == [Vec3::ONE; 3];
        if neutral {
            return GradeUniform::default();
        }
        let white = if (temperature, green) == (NEUTRAL_TEMPERATURE, 0.0) {
            Mat3::IDENTITY
        } else {
            white::balance(temperature, green)
        };
        GradeUniform {
            white: [
                white.x_axis.extend(1.0).to_array(),
                white.y_axis.extend(0.0).to_array(),
                white.z_axis.extend(0.0).to_array(),
            ],
            shadows: tints[0].extend(contrast).to_array(),
            midtones: tints[1].extend(saturation).to_array(),
            highlights: tints[2].extend(0.0).to_array(),
        }
    }
}

/// The factor for the light that `colour` stands for: its hue with a brightness of 1.
fn tint(colour: [f32; 3]) -> Vec3 {
    let colour = colour.map(|part| if part.is_nan() { 1.0 } else { part });
    let colour = Vec3::from(colour).clamp(Vec3::ZERO, Vec3::splat(f32::MAX));
    let largest = colour.max_element();
    // Black has no hue. All greys are the same one, to the last bit.
    if largest <= 0.0 || colour == Vec3::splat(largest) {
        return Vec3::ONE;
    }
    let colour = colour / largest;
    colour / colour.dot(BRIGHTNESS)
}

#[cfg(test)]
mod tests;
