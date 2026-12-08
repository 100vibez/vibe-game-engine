//! Measures how long the world transforms take when all entities moved, when a few moved
//! and when none moved.
//!
//! It is the program of criterion 7 of REQ-CORE-016: the time with 100 entities moved has
//! to be less than a tenth of the time with all of them moved.
//!
//! ```text
//! cargo run --release -p vibe-core --example transform_speed
//! ```

use std::time::{Duration, Instant};
use vibe_core::ecs::{Entity, World};
use vibe_core::systems::compute_global_transforms;
use vibe_core::{Parent, Transform};

const ENTITIES: usize = 100_000;
/// One entity in ten is under a parent.
const CHILDREN: usize = ENTITIES / 10;
/// The children of one parent.
const UNDER_ONE: usize = 10;
const MOVED: usize = 100;
const FRAMES: u32 = 50;

fn build(world: &mut World) -> Vec<Entity> {
    let mut entities = Vec::with_capacity(ENTITIES);
    for row in 0..ENTITIES - CHILDREN {
        entities.push(world.spawn(Transform::from_xyz(row as f32, 0.0, 0.0)));
    }
    for row in 0..CHILDREN {
        let parent = entities[row / UNDER_ONE];
        entities.push(world.spawn((Transform::from_xyz(0.0, 1.0, 0.0), Parent(parent))));
    }
    entities
}

fn nudge(world: &mut World, entity: Entity) {
    if let Some(mut transform) = world.get_mut::<Transform>(entity) {
        transform.position.z += 1.0;
    }
}

/// The shortest time of the system over some frames, each after `change` ran.
fn best(world: &mut World, mut change: impl FnMut(&mut World)) -> Duration {
    let mut best = Duration::MAX;
    for _ in 0..FRAMES {
        change(world);
        let start = Instant::now();
        compute_global_transforms(world);
        best = best.min(start.elapsed());
    }
    best
}

fn main() {
    let mut world = World::new();
    let entities = build(&mut world);
    compute_global_transforms(&mut world);

    let all = best(&mut world, |world| {
        for &entity in &entities {
            nudge(world, entity);
        }
    });
    // Spread over the world: 90 entities with no parent and no children, and 10 children.
    let step = ENTITIES / MOVED;
    let few = best(&mut world, |world| {
        for &entity in entities.iter().step_by(step) {
            nudge(world, entity);
        }
    });
    let none = best(&mut world, |_| {});

    println!("{ENTITIES} entities with a transform, {CHILDREN} of them under a parent");
    println!("all moved:  {all:?}");
    println!("{MOVED} moved:  {few:?}");
    println!("none moved: {none:?}");
    let part = few.as_secs_f64() / all.as_secs_f64();
    println!(
        "{MOVED} moved take {:.2}% of the time of all moved",
        part * 100.0
    );
    if part >= 0.1 {
        eprintln!("criterion 7 of REQ-CORE-016 is not met: that has to be under 10%");
        std::process::exit(1);
    }
}
