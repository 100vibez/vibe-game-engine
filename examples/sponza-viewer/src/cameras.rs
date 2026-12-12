//! The six cameras of the file, and the path of the benchmark.

use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::{Camera, Projection, Transform};

/// A camera of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The name of its node in the file.
    pub name: &'static str,
    /// The picture that comes with the scene and shows the same view, 1920×1080 pixels.
    pub picture: &'static str,
    /// Metres.
    pub position: Vec3,
    /// The camera looks along its -Z axis, with +Y up.
    pub rotation: Quat,
    /// Vertical angle of view in radians.
    pub fov: f32,
}

impl View {
    /// Puts a camera of the engine at this place, with this angle of view. The camera sees
    /// from 0.1 m to 1,000 m. The file says 10,000 m, which shows nothing more.
    pub fn apply(&self, transform: &mut Transform, camera: &mut Camera) {
        transform.position = self.position;
        transform.rotation = self.rotation;
        camera.projection = Projection::Perspective {
            fov: self.fov,
            aspect: 16.0 / 9.0,
            near: 0.1,
            far: 1000.0,
        };
    }
}

const fn view(
    name: &'static str,
    picture: &'static str,
    position: [f32; 3],
    rotation: [f32; 4],
    fov: f32,
) -> View {
    View {
        name,
        picture,
        position: Vec3::from_array(position),
        rotation: Quat::from_array(rotation),
        fov,
    }
}

/// The cameras of `NewSponza_Main_glTF_003.gltf`, with the numbers of the file.
pub const CAMERAS: [View; 6] = [
    view(
        "PhysCamera001",
        "Render_Main_A.png",
        [-8.80743, 1.592_219_5, -0.858_257_83],
        [0.062_298_596, -0.766_231_54, 0.075_160_95, 0.635_105_43],
        1.021_226_6,
    ),
    view(
        "PhysCamera002",
        "Render_Main_B.png",
        [10.531_103, 7.352_985, 1.528_251_3],
        [0.008_424_938, 0.661_326_05, -0.007_428_735_5, 0.750_014_5],
        1.023_230_3,
    ),
    view(
        "PhysCamera003",
        "Render_Main_C.png",
        [2.703_018_4, 1.354_895_6, 2.111_381_5],
        [0.035_302_49, 0.577_018_14, -0.024_976_105, 0.815_585_73],
        0.632_761_5,
    ),
    view(
        "PhysCamera004",
        "Render_Main_D.png",
        [-9.594_356, 6.921_101, 5.352_78],
        [-0.008_261_681, -0.575_773_84, -0.005_818_486, 0.817_546_55],
        1.016_467_9,
    ),
    view(
        "PhysCamera005",
        "Render_Main_E.png",
        [-2.237_14, 0.744_054_6, 2.360_801_7],
        [0.104_251_83, -0.522_603_4, 0.064_574_69, 0.843_710_54],
        0.649_561_76,
    ),
    view(
        "PhysCamera006",
        "Render_Main_F.png",
        [-6.595_485_7, 10.879_122, -0.629_061_3],
        [-0.095_385_79, -0.706_841_05, -0.097_129_82, 0.694_149_2],
        0.650_028_94,
    ),
];

/// The vertical angle of view on the path, in degrees. The first camera has 58.51.
pub const PATH_FOV_DEGREES: f32 = 58.5;

/// The path of the benchmark: places in metres, and the points that the camera looks at from
/// them. Between two places it moves in a straight line. It goes along the courtyard, into the
/// arcade and up through its vault into the gallery, whose floor is at 5.42 m.
pub const PATH: [(Vec3, Vec3); 4] = [
    (Vec3::new(-8.8, 1.6, -0.9), Vec3::new(0.0, 2.5, 0.0)),
    (Vec3::new(0.0, 1.6, 0.0), Vec3::new(9.0, 3.0, 0.5)),
    (Vec3::new(8.0, 1.6, 3.5), Vec3::new(0.0, 1.6, 4.0)),
    (Vec3::new(-6.0, 7.0, 4.5), Vec3::new(6.0, 5.0, -2.0)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_rnd_016_the_cameras_are_turned_and_not_distorted() {
        for camera in CAMERAS {
            let length = camera.rotation.length();
            assert!((length - 1.0).abs() < 1e-5, "{}: {length}", camera.name);
        }
    }

    /// Criterion 4: the first camera looks along the courtyard and a little up, as a
    /// calculation from the file gives it.
    #[test]
    fn req_rnd_016_the_first_camera_looks_along_the_courtyard() {
        let forward = CAMERAS[0].rotation * Vec3::NEG_Z;
        let expected = Vec3::new(0.964, 0.194, 0.182);
        assert!(forward.distance(expected) < 0.001, "{forward}");
    }

    #[test]
    fn a_view_moves_the_camera_and_sets_its_angle() {
        let (mut transform, mut camera) = (Transform::default(), Camera::default());
        CAMERAS[2].apply(&mut transform, &mut camera);
        assert_eq!(transform.position, CAMERAS[2].position);
        assert_eq!(transform.rotation, CAMERAS[2].rotation);
        let Projection::Perspective { fov, .. } = camera.projection else {
            panic!("the camera has no perspective");
        };
        assert_eq!(fov, CAMERAS[2].fov);
    }

    /// Criterion 6. The floor of the gallery is at 5.42 m, and its ceiling above 10 m. The
    /// heights and the width (z from 3.9 to 6) come from the triangles of the file.
    #[test]
    fn req_rnd_016_the_path_goes_through_the_ground_floor_and_the_gallery() {
        let frames = 300;
        let place = |frame: usize| {
            let part = frame as f32 / (frames - 1) as f32 * (PATH.len() - 1) as f32;
            let index = (part as usize).min(PATH.len() - 2);
            PATH[index].0.lerp(PATH[index + 1].0, part - index as f32)
        };
        let ground = (0..frames).filter(|&frame| place(frame).y < 2.0).count();
        let gallery = |place: Vec3| (5.5..10.0).contains(&place.y) && place.z > 3.9;
        let gallery = (0..frames).filter(|&frame| gallery(place(frame))).count();
        assert!(ground > 200, "{ground} frames on the ground floor");
        assert!(gallery >= 25, "{gallery} frames in the gallery");
    }
}
