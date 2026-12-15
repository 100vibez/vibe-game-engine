//! The time to give one parent many children and to take them away again (issue #883,
//! REQ-CORE-004). Ignored by default: it prints times, and is run by hand with
//! `cargo test --release -p vibe-ecs --test many_children -- --ignored --nocapture`.

use std::time::{Duration, Instant};
use vibe_ecs::engine::EngineWorld;
use vibe_ecs::{resource, Commands, Entity, Parent, Res, World};

const COUNTS: [usize; 3] = [1_000, 10_000, 50_000];

fn timed(work: impl FnOnce()) -> Duration {
    let start = Instant::now();
    work();
    start.elapsed()
}

/// What the system of `by_commands` spawns: this many children of this parent.
struct Spawn(Entity, usize);
resource!(Spawn);

fn spawn_children(spawn: Res<Spawn>, mut commands: Commands) {
    for _ in 0..spawn.1 {
        commands.spawn(Parent(spawn.0));
    }
}

fn with_children(count: usize) -> (World, Entity, Vec<Entity>) {
    let mut world = World::new();
    let parent = world.spawn_empty();
    let children = (0..count).map(|_| world.spawn(Parent(parent))).collect();
    (world, parent, children)
}

fn on_spawn(count: usize) -> Duration {
    let mut world = World::new();
    let parent = world.spawn_empty();
    timed(|| {
        for _ in 0..count {
            world.spawn(Parent(parent));
        }
    })
}

fn set_later(count: usize) -> Duration {
    let mut world = World::new();
    let parent = world.spawn_empty();
    let children: Vec<Entity> = (0..count).map(|_| world.spawn_empty()).collect();
    timed(|| {
        for child in children {
            world.set_parent(child, parent).expect("a parent");
        }
    })
}

fn by_commands(count: usize) -> Duration {
    let mut world = World::new();
    let parent = world.spawn_empty();
    world.insert_resource(Spawn(parent, count));
    timed(|| world.run_kept(spawn_children))
}

fn despawn_first_to_last(count: usize) -> Duration {
    let (mut world, _, children) = with_children(count);
    timed(|| {
        for child in children {
            world.despawn(child);
        }
    })
}

fn despawn_last_to_first(count: usize) -> Duration {
    let (mut world, _, children) = with_children(count);
    timed(|| {
        for child in children.into_iter().rev() {
            world.despawn(child);
        }
    })
}

fn remove_parent_each(count: usize) -> Duration {
    let (mut world, _, children) = with_children(count);
    timed(|| {
        for child in children {
            world.remove_parent(child);
        }
    })
}

fn despawn_the_parent(count: usize) -> Duration {
    let (mut world, parent, _) = with_children(count);
    timed(|| {
        world.despawn(parent);
    })
}

/// The shortest of three runs.
fn best(case: fn(usize) -> Duration, count: usize) -> Duration {
    (0..3).map(|_| case(count)).min().expect("three runs")
}

#[test]
#[ignore = "a measurement: run it by hand in release"]
fn req_core_004_time_for_many_children_of_one_parent() {
    let cases: [(&str, fn(usize) -> Duration); 7] = [
        ("Parent on spawn", on_spawn),
        ("set_parent later", set_later),
        ("Parent on spawn, by commands", by_commands),
        ("despawn each, first to last", despawn_first_to_last),
        ("despawn each, last to first", despawn_last_to_first),
        ("remove_parent each", remove_parent_each),
        ("despawn the parent", despawn_the_parent),
    ];
    println!("| case | {} |", COUNTS.map(|n| n.to_string()).join(" | "));
    let mut slow = Vec::new();
    for (name, case) in cases {
        let times = COUNTS.map(|count| best(case, count));
        let shown = times.map(|time| format!("{:.1} ms", time.as_secs_f64() * 1e3));
        println!("| {name} | {} |", shown.join(" | "));
        // Five times as many children: about five times the time when it is linear, and
        // about 25 times when it grows with the square.
        if times[2] > times[1] * 12 {
            slow.push(name);
        }
    }
    assert!(slow.is_empty(), "not linear: {slow:?}");
}
