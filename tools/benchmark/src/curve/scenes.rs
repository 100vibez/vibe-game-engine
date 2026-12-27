//! The three scenes: a room, a long hall and a street by day. All are boxes of one grey under an
//! even sky, so that a path tracer can draw them too.

use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{CameraExposure, DirectionalLight, Material, PointLight};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// The part of the light that every surface gives back.
pub const GREY: f32 = 0.5;
/// The name of the box that is taken away when the door opens.
pub const DOOR: &str = "Door";
/// The name of the lamp that is switched.
pub const LAMP: &str = "Lamp";

/// The vertical angle of view, in degrees.
pub const FIELD_OF_VIEW: f32 = 60.0;
/// How far a lamp reaches. The engine lets its light end there, and a path tracer does not: at a
/// tenth of it 2 % are missing.
const REACH: f32 = 200.0;

/// A scene, and what can change in it.
pub struct Place {
    pub name: &'static str,
    pub document: SceneDocument,
    /// The brightness of the even sky, in cd/m².
    pub sky: f32,
    /// The camera: where it stands and what it looks at.
    pub view: (Vec3, Vec3),
    /// Where the camera is set, 60 m away. A small room has no such place.
    pub far: Option<(Vec3, Vec3)>,
    pub has_door: bool,
    /// The way on which the lamp is carried, from corner to corner.
    pub way: Vec<Vec3>,
    pub ev100: f32,
    /// The names of the boxes and two corners of each.
    pub boxes: Vec<(&'static str, Vec3, Vec3)>,
    /// The names of the lamps, their places and their candela.
    pub lamps: Vec<(&'static str, Vec3, f32)>,
    /// Where the light of the sun goes, and its lux.
    pub sun: (Vec3, f32),
}

/// The scenes in the order in which they are measured.
pub fn all() -> Vec<Place> {
    vec![room(), hall(), street()]
}

/// A place that is being built.
struct Builder(Place);

impl Builder {
    fn new(name: &'static str, view: (Vec3, Vec3), (ev100, sky): (f32, f32)) -> Self {
        let (eye, target) = view;
        let mut scene = SceneDocument::new(name);
        let _ = scene
            .spawn("Camera")
            .position_vec(eye)
            .looking_at(target)
            .camera_perspective(FIELD_OF_VIEW)
            .component("CameraExposure", &CameraExposure::new(ev100))
            .build();
        Self(Place {
            name,
            document: scene,
            sky,
            view,
            far: None,
            has_door: false,
            way: Vec::new(),
            ev100,
            boxes: Vec::new(),
            lamps: Vec::new(),
            sun: (Vec3::NEG_Y, 0.0),
        })
    }

    /// A box between two corners.
    fn block(&mut self, low: [f32; 3], high: [f32; 3]) {
        self.named("Box", low, high);
    }

    fn named(&mut self, name: &'static str, low: [f32; 3], high: [f32; 3]) {
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        let size = high - low;
        self.0.boxes.push((name, low, high));
        self.0.has_door |= name == DOOR;
        let grey = Material {
            base_color: Vec4::new(GREY, GREY, GREY, 1.0),
            metallic: 0.0,
            roughness: 1.0,
            ..Default::default()
        };
        let _ = (self.0.document.spawn(name))
            .position_vec((low + high) / 2.0)
            .scale(size.x, size.y, size.z)
            .mesh_cube()
            .material(grey)
            .build();
    }

    fn lamp(&mut self, name: &'static str, place: Vec3, candela: f32) {
        let light = PointLight::new(Vec3::ONE, REACH)
            .with_intensity(candela)
            .with_shadows(true);
        self.0.lamps.push((name, place, candela));
        let _ = (self.0.document.spawn(name))
            .position_vec(place)
            .component("PointLight", &light)
            .build();
    }

    fn sun(&mut self, direction: Vec3, lux: f32) {
        let light = DirectionalLight::new(direction, Vec3::ONE)
            .with_intensity(lux)
            .with_shadows(true);
        self.0.sun = (direction, lux);
        let _ = (self.0.document.spawn("Sun"))
            .component("DirectionalLight", &light)
            .build();
    }
}

/// A wall along z from `from` to `to`, `thick` from `x`, with an opening of 1 × 2.1 m at `door`,
/// which a box fills until it opens.
fn wall_with_door(
    scene: &mut Builder,
    x: (f32, f32),
    (from, to): (f32, f32),
    (door, top): (f32, f32),
) {
    let (left, right) = x;
    scene.block([left, 0.0, from], [right, top, door]);
    scene.block([left, 0.0, door + 1.0], [right, top, to]);
    scene.block([left, 2.1, door], [right, top, door + 1.0]);
    scene.named(DOOR, [left, 0.0, door], [right, 2.1, door + 1.0]);
}

/// Two rooms of 6 × 3 × 5 m and 4 × 3 × 5 m with a door between them. The first has a window and
/// a lamp, the second a brighter lamp.
fn room() -> Place {
    let view = (Vec3::new(-2.4, 1.6, 2.1), Vec3::new(2.6, 1.0, -1.2));
    let mut scene = Builder::new("room", view, (8.0, 600.0));
    let s = &mut scene;
    s.block([-3.2, -0.2, -2.7], [7.4, 0.0, 2.7]);
    s.block([-3.2, 3.0, -2.7], [7.4, 3.2, 2.7]);
    s.block([-3.2, 0.0, -2.7], [7.4, 3.0, -2.5]);
    s.block([-3.2, 0.0, 2.5], [7.4, 3.0, 2.7]);
    s.block([7.2, 0.0, -2.5], [7.4, 3.0, 2.5]);
    // The window, 1.6 × 1.2 m.
    s.block([-3.2, 0.0, -2.5], [-3.0, 0.9, 2.5]);
    s.block([-3.2, 2.1, -2.5], [-3.0, 3.0, 2.5]);
    s.block([-3.2, 0.9, -2.5], [-3.0, 2.1, -1.6]);
    s.block([-3.2, 0.9, 0.0], [-3.0, 2.1, 2.5]);
    wall_with_door(s, (3.0, 3.2), (-2.5, 2.5), (-1.5, 3.0));
    s.block([0.4, 0.0, -2.0], [1.2, 0.8, -1.2]);
    s.lamp(LAMP, Vec3::new(0.0, 2.6, 0.8), 150.0);
    s.lamp("Lamp Of The Other Room", Vec3::new(5.2, 2.6, 0.0), 900.0);
    s.sun(Vec3::new(0.75, -0.6, -0.1), 4_000.0);
    let corner = |x, z| Vec3::new(x, 1.5, z);
    s.0.way = vec![
        corner(-2.2, 1.7),
        corner(2.2, 1.7),
        corner(2.2, -1.7),
        corner(-2.2, -1.7),
        corner(-2.2, 1.7),
    ];
    scene.0
}

/// The hall of ADR-0191, 6 × 4 × 108 m on a plain of 200 × 200 m, with windows every 12 m on its
/// left side, and a lit room behind a door on its right.
fn hall() -> Place {
    let look = Vec3::new(0.3, -0.05, -1.0);
    let eye = Vec3::new(0.0, 2.0, 12.0);
    let there = Vec3::new(0.0, 2.0, -48.0);
    let view = (eye, eye + look);
    let mut scene = Builder::new("hall", view, (9.0, 5_000.0));
    let s = &mut scene;
    s.block([-100.0, -1.4, -140.0], [100.0, -0.4, 60.0]);
    s.block([-3.4, -0.4, -94.4], [8.4, 0.0, 14.4]);
    s.block([-3.4, 4.0, -94.4], [8.4, 4.4, 14.4]);
    s.block([-3.0, 0.0, 14.0], [3.0, 4.0, 14.4]);
    s.block([-3.0, 0.0, -94.4], [3.0, 4.0, -94.0]);
    wall_with_door(s, (3.0, 3.4), (-94.4, 14.4), (5.0, 4.0));
    s.block([-3.4, 0.0, -94.4], [-3.0, 1.2, 14.4]);
    s.block([-3.4, 2.7, -94.4], [-3.0, 4.0, 14.4]);
    let mut from = 14.4;
    for window in 0..9 {
        let to = 7.0 - 12.0 * window as f32;
        s.block([-3.4, 1.2, to], [-3.0, 2.7, from]);
        from = to - 2.0;
    }
    s.block([-3.4, 1.2, -94.4], [-3.0, 2.7, from]);
    // The lit room.
    s.block([8.0, 0.0, 1.0], [8.4, 4.0, 9.4]);
    s.block([3.4, 0.0, 1.0], [8.0, 4.0, 1.4]);
    s.block([3.4, 0.0, 9.0], [8.0, 4.0, 9.4]);
    s.lamp(LAMP, Vec3::new(-1.5, 3.4, 2.0), 500.0);
    s.lamp("Lamp Of The Other Room", Vec3::new(5.7, 3.4, 5.2), 4_000.0);
    s.sun(Vec3::new(0.8, -0.55, -0.2), 20_000.0);
    s.0.far = Some((there, there + look));
    s.0.way = vec![Vec3::new(0.8, 1.5, 9.0), Vec3::new(0.8, 1.5, -21.0)];
    scene.0
}

/// Houses on both sides of a street of 9 m, 110 m long, by day, with a passage under one of them.
/// Its lamp is as bright beside this day as one of a street is at night.
fn street() -> Place {
    let look = Vec3::new(0.35, -0.08, -1.0);
    let eye = Vec3::new(0.0, 1.7, 4.0);
    let there = Vec3::new(0.0, 1.7, -56.0);
    let view = (eye, eye + look);
    let mut scene = Builder::new("street", view, (11.0, 3_000.0));
    let s = &mut scene;
    s.block([-60.0, -1.0, -120.0], [60.0, 0.0, 20.0]);
    for house in 0..16 {
        let (near, tall) = (10.0 - 7.0 * house as f32, [6.0, 9.0, 7.5][house % 3]);
        s.block([-12.5, 0.0, near - 6.4], [-4.5, tall, near]);
        let tall = [8.0, 6.5, 10.0][house % 3];
        if house == 1 {
            // The passage, 3 m high and closed behind.
            s.block([4.5, 3.0, near - 6.4], [12.5, tall, near]);
            s.block([4.5, 0.0, near - 1.0], [12.5, 3.0, near]);
            s.block([4.5, 0.0, near - 6.4], [12.5, 3.0, near - 5.4]);
            s.block([11.5, 0.0, near - 5.4], [12.5, 3.0, near - 1.0]);
        } else {
            s.block([4.5, 0.0, near - 6.4], [12.5, tall, near]);
        }
    }
    s.lamp(LAMP, Vec3::new(3.0, 3.6, -8.0), 40_000.0);
    s.sun(Vec3::new(0.7, -0.7, -0.25), 20_000.0);
    s.0.far = Some((there, there + look));
    s.0.way = vec![Vec3::new(1.0, 1.5, 0.0), Vec3::new(1.0, 1.5, -30.0)];
    scene.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scene_has_what_changes_in_it() {
        for place in all() {
            let count = |name: &str| {
                let entities = place.document.entities.iter();
                entities.filter(|entity| entity.name == name).count()
            };
            assert_eq!(count(LAMP), 1, "{}", place.name);
            assert_eq!(count(DOOR), usize::from(place.has_door), "{}", place.name);
            assert_eq!(count("Sun"), 1, "{}", place.name);
        }
    }
}
