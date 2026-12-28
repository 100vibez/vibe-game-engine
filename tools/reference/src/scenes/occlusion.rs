//! Scenes for ambient occlusion alone.

use vibe_engine::renderer::PrimitiveType;

use super::{Known, Object, Part, Scene, Shape, Surface};

/// Distance in which surroundings count. The engine's setting is the same.
const RADIUS: f32 = 0.5;

/// Turns a scene into one that shows only its ambient occlusion.
pub fn alone(mut scene: Scene) -> Scene {
    scene.part = Part::Occlusion { radius: RADIUS };
    scene.sun = None;
    scene.sky = 1.0;
    scene.shadows = false;
    scene.samples = 512;
    scene
}

fn scene(name: &'static str, purpose: &'static str, eye: [f32; 3], target: [f32; 3]) -> Scene {
    let mut scene = alone(Scene::new(name, purpose));
    scene.size = [640, 360];
    scene.camera.eye = eye;
    scene.camera.target = target;
    scene.camera.fov_degrees = 35.0;
    scene
}

fn add(scene: &mut Scene, primitive: PrimitiveType, position: [f32; 3], scale: [f32; 3]) {
    scene.objects.push(Object {
        shape: Shape::of(primitive),
        position,
        scale,
        material: Some(Surface {
            base_color: [0.8; 3],
            metallic: 0.0,
            roughness: 1.0,
            coat: None,
        }),
    });
}

/// A floor and a wall, where the answer is known.
pub fn corner() -> Scene {
    let mut scene = scene(
        "occlusion-corner",
        "Whether the darkness in a corner has the right size and shape",
        [1.4, 1.0, 1.6],
        [0.25, 0.0, 0.0],
    );
    add(
        &mut scene,
        PrimitiveType::Cube,
        [0.0, -0.1, 0.0],
        [8.0, 0.2, 8.0],
    );
    add(
        &mut scene,
        PrimitiveType::Cube,
        [-0.1, 1.0, 0.0],
        [0.2, 2.0, 8.0],
    );
    for distance in [0.1, 0.2, 0.3, 0.4, 0.8] {
        scene.known.push(Known {
            place: [distance, 0.0, 0.0],
            light: beside_wall(distance / RADIUS),
            reason: "the part of a circle that a wall cuts off",
        });
    }
    scene
}

/// Free part of the surroundings at a distance from a wall, in radii.
///
/// Directions weighted by the cosine are evenly spread over a circle when they
/// are seen from above. Those that reach the wall within the radius are the part
/// of the circle beyond a straight line.
fn beside_wall(distance: f32) -> f32 {
    if distance >= 1.0 {
        return 1.0;
    }
    let cut_off = distance.acos() - distance * (1.0 - distance * distance).sqrt();
    1.0 - cut_off / std::f32::consts::PI
}

/// Thin bars in front of a wall. Light passes behind them, which a picture of
/// the depth does not show.
pub fn thin() -> Scene {
    let mut scene = scene(
        "occlusion-thin",
        "Whether thin things darken too much behind them",
        [0.9, 0.4, 3.2],
        [0.0, 0.0, 0.0],
    );
    add(
        &mut scene,
        PrimitiveType::Cube,
        [0.0, 0.0, -0.1],
        [8.0, 6.0, 0.2],
    );
    let bars = [
        (-0.9, 0.01, 0.1),
        (-0.5, 0.02, 0.2),
        (-0.1, 0.03, 0.3),
        (0.3, 0.05, 0.2),
    ];
    for (x, width, distance) in bars {
        add(
            &mut scene,
            PrimitiveType::Cube,
            [x, 0.0, distance],
            [width, 6.0, width],
        );
    }
    // A board seen from the front, and one that stands on the wall.
    add(
        &mut scene,
        PrimitiveType::Cube,
        [0.75, 0.35, 0.2],
        [0.3, 0.3, 0.01],
    );
    add(
        &mut scene,
        PrimitiveType::Cube,
        [0.75, -0.3, 0.15],
        [0.4, 0.01, 0.3],
    );
    scene
}

/// Solid things of several sizes on a floor.
pub fn objects() -> Scene {
    let mut scene = scene(
        "occlusion-objects",
        "Contact of solid things with the floor and with each other",
        [2.2, 1.8, 3.4],
        [0.0, 0.2, 0.0],
    );
    add(
        &mut scene,
        PrimitiveType::Cube,
        [0.0, -0.1, 0.0],
        [12.0, 0.2, 12.0],
    );
    let sphere = PrimitiveType::Sphere { subdivisions: 64 };
    add(&mut scene, sphere.clone(), [-0.7, 0.35, 0.3], [0.7; 3]);
    add(&mut scene, sphere.clone(), [0.75, 0.15, 0.6], [0.3; 3]);
    add(&mut scene, sphere, [0.15, 0.06, 0.9], [0.12; 3]);
    add(&mut scene, PrimitiveType::Cube, [0.1, 0.4, -0.3], [0.8; 3]);
    add(
        &mut scene,
        PrimitiveType::Cube,
        [0.8, 0.1, -0.1],
        [0.4, 0.2, 0.4],
    );
    add(&mut scene, PrimitiveType::Cube, [0.1, 0.9, -0.3], [0.2; 3]);
    // A step of 10 cm, and a block that nearly touches another.
    add(
        &mut scene,
        PrimitiveType::Cube,
        [-1.0, 0.05, -1.0],
        [1.0, 0.1, 0.6],
    );
    add(
        &mut scene,
        PrimitiveType::Cube,
        [0.56, 0.3, -0.5],
        [0.1, 0.6, 0.3],
    );
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_takes_half_of_the_surroundings_at_most() {
        assert!((beside_wall(0.0) - 0.5).abs() < 1e-6);
        assert!((beside_wall(0.5) - 0.804_499).abs() < 1e-5);
        assert_eq!(beside_wall(1.0), 1.0);
        assert_eq!(beside_wall(2.0), 1.0);
    }
}
