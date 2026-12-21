//! The keys that drop, clear and change gravity, and the window title.

use rand::RngExt;
use vibe_engine::core::WindowHandle;
use vibe_engine::physics::PhysicsConfig;
use vibe_engine::prelude::*;

use super::scene::{spawn_cube, spawn_sphere, DropRng, Dropped};
use super::weather::Weather;
use super::SpawnCount;

/// The vertical gravity that G restores, in m/s².
pub(crate) const GRAVITY: f32 = -9.81;

/// What the window title shows; kept as a resource so that it can be read without a window.
#[derive(Default)]
pub(crate) struct Title(pub(crate) String);

/// Space drops a cube, S drops a sphere and R removes every dropped body.
pub(crate) fn drop_system(world: &mut World) {
    let (cube, sphere, clear) = {
        let keyboard = world.resource::<Keyboard>();
        (
            keyboard.just_pressed(KeyCode::Space),
            keyboard.just_pressed(KeyCode::S),
            keyboard.just_pressed(KeyCode::R),
        )
    };
    if cube {
        let at = drop_point(world);
        let name = format!("Cube_{}", next_drop(world));
        spawn_cube(world, at, 0.5, name);
        log::info!("Spawned cube #{}", world.resource::<SpawnCount>().0);
    }
    if sphere {
        let at = drop_point(world);
        let radius = world.resource_mut::<DropRng>().0.random_range(0.3..0.6);
        let name = format!("Sphere_{}", next_drop(world));
        spawn_sphere(world, at, radius, name);
        log::info!("Spawned sphere #{}", world.resource::<SpawnCount>().0);
    }
    if clear {
        clear_drops(world);
    }
}

/// A random point over the middle of the platform to drop from.
fn drop_point(world: &mut World) -> Vec3 {
    let rng = &mut world.resource_mut::<DropRng>().0;
    Vec3::new(
        rng.random_range(-4.0..4.0),
        rng.random_range(8.0..12.0),
        rng.random_range(-4.0..4.0),
    )
}

/// Counts one more drop, and returns the number of the drops before it.
fn next_drop(world: &mut World) -> u32 {
    let mut count = world.resource_mut::<SpawnCount>();
    count.0 += 1;
    count.0 - 1
}

/// Removes every body marked [`Dropped`], leaving the ground, the character and the rest.
fn clear_drops(world: &mut World) {
    let dropped: Vec<Entity> = {
        let mut query = world.query_filtered::<Entity, With<Dropped>>();
        query.iter(world).collect()
    };
    for entity in dropped {
        world.despawn(entity);
    }
    world.resource_mut::<SpawnCount>().0 = 0;
    log::info!("Scene reset!");
}

/// Up and Down change vertical gravity by one; G restores it.
pub(crate) fn gravity_control_system(keyboard: Res<Keyboard>, mut config: ResMut<PhysicsConfig>) {
    if keyboard.just_pressed(KeyCode::ArrowUp) {
        config.gravity.y += 1.0;
        log::info!("Gravity: {:?}", config.gravity);
    }

    if keyboard.just_pressed(KeyCode::ArrowDown) {
        config.gravity.y -= 1.0;
        log::info!("Gravity: {:?}", config.gravity);
    }

    if keyboard.just_pressed(KeyCode::G) {
        config.gravity = Vec3::new(0.0, GRAVITY, 0.0);
        log::info!("Gravity reset to default: {:?}", config.gravity);
    }
}

/// Writes the title: the bodies, the vertical gravity, the rain and the wind.
pub(crate) fn update_title_system(
    window_handle: OptionalRes<WindowHandle>,
    config: Res<PhysicsConfig>,
    weather: Res<Weather>,
    mut title: ResMut<Title>,
    query: Query<Entity, With<RigidBodyType>>,
) {
    let text = format!(
        "Physics Demo | Bodies: {} | Gravity: {:.1} m/s² | Rain: {} drops/s | Wind: {} m/s \
         | [SPACE] cube [S] sphere [R] clear [G] gravity [Z/X] rain [C/V] wind [←/→] walk",
        query.iter().count(),
        config.gravity.y,
        weather.rain(),
        weather.wind(),
    );
    if text == title.0 {
        return;
    }
    if let Some(handle) = window_handle.get() {
        handle.window().set_title(&text);
    }
    title.0 = text;
}
