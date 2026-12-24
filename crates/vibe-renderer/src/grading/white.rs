//! The white balance: which light becomes white, and the matrix that does it.

use glam::{Mat3, Vec3};

use super::{BRIGHTNESS, NEUTRAL_TEMPERATURE};

/// The lowest temperature, in kelvin, that the formula of the black body is made for.
pub(super) const COOLEST_LIGHT: f32 = 1667.0;
/// The highest temperature, in kelvin, that the formula of daylight is made for.
pub(super) const HOTTEST_LIGHT: f32 = 25_000.0;
/// Below the first temperature light is that of a black body, as in a lamp. Above the second
/// it is daylight, which is a little greener. Between them it goes from one to the other.
const LAMP_TO_DAY: [f32; 2] = [4000.0, 5000.0];

/// From linear sRGB to XYZ.
const TO_XYZ: Mat3 = Mat3::from_cols(
    Vec3::new(0.412_390_8, 0.212_639, 0.019_330_8),
    Vec3::new(0.357_584_3, 0.715_168_7, 0.119_194_8),
    Vec3::new(0.180_480_8, 0.072_192_3, 0.950_532_2),
);
/// From XYZ to the narrowed cones of Bradford.
const TO_CONES: Mat3 = Mat3::from_cols(
    Vec3::new(0.8951, -0.7502, 0.0389),
    Vec3::new(0.2664, 1.7135, -0.0685),
    Vec3::new(-0.1614, 0.0367, 1.0296),
);

/// The matrix, for linear sRGB, that makes the light of `temperature` white and keeps the
/// brightness of white. `tint` is how much greener than that the light is which becomes white:
/// a stop at 100.
pub(super) fn balance(temperature: f32, tint: f32) -> Mat3 {
    let mut light = TO_XYZ.inverse() * light(temperature);
    light.y *= (tint / 100.0).exp2();
    let to_cones = TO_CONES * TO_XYZ;
    let light = to_cones * (light / light.dot(BRIGHTNESS));
    let white = TO_CONES * self::light(NEUTRAL_TEMPERATURE);
    let matrix = to_cones.inverse() * Mat3::from_diagonal(white / light) * to_cones;
    matrix * (1.0 / (matrix * Vec3::ONE).dot(BRIGHTNESS))
}

/// The light of `temperature` in XYZ, with a brightness of 1.
fn light(temperature: f32) -> Vec3 {
    let [lamp, day] = LAMP_TO_DAY;
    let part = ((temperature - lamp) / (day - lamp)).clamp(0.0, 1.0);
    let part = part * part * (3.0 - 2.0 * part);
    let lamp = || xyz(black_body(temperature));
    let day = || xyz(daylight(temperature));
    if part <= 0.0 {
        lamp()
    } else if part >= 1.0 {
        day()
    } else {
        lamp().lerp(day(), part)
    }
}

fn xyz([x, y]: [f32; 2]) -> Vec3 {
    Vec3::new(x / y, 1.0, (1.0 - x - y) / y)
}

/// `a + b·x + c·x² + d·x³`
fn cubic([a, b, c, d]: [f32; 4], x: f32) -> f32 {
    a + x * (b + x * (c + x * d))
}

/// The chromaticity of a black body, by the cubic splines of Kim et al.
fn black_body(temperature: f32) -> [f32; 2] {
    let per = 1000.0 / temperature;
    let (of_x, of_y) = if temperature <= 4000.0 {
        let of_y = if temperature <= 2222.0 {
            [-0.202_196_83, 2.185_558_3, -1.348_110_2, -1.106_381_4]
        } else {
            [-0.167_488_67, 2.091_37, -1.374_185_9, -0.954_947_6]
        };
        ([0.179_910, 0.877_695_6, -0.234_358, -0.266_123_9], of_y)
    } else {
        (
            [0.240_390, 0.222_634_7, 2.107_037_9, -3.025_847],
            [-0.370_014_83, 3.751_13, -5.873_387, 3.081_758],
        )
    };
    let x = cubic(of_x, per);
    [x, cubic(of_y, x)]
}

/// The chromaticity of daylight, by the formula of the CIE.
fn daylight(temperature: f32) -> [f32; 2] {
    let per = 1000.0 / temperature;
    let of_x = if temperature <= 7000.0 {
        [0.244_063, 0.099_11, 2.9678, -4.6070]
    } else {
        [0.237_040, 0.247_48, 1.9018, -2.0064]
    };
    let x = cubic(of_x, per);
    [x, cubic([-0.275, 2.870, -3.0, 0.0], x)]
}
