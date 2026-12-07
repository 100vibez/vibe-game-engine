//! Measures how long a system takes to go over a million rows with a query.
//!
//! It is the program of the speed criteria of REQ-CORE-007 and REQ-CORE-009: run it before
//! and after a change to the query or entity types, and compare.
//!
//! ```text
//! cargo run --release -p vibe-core --example query_speed
//! ```

use std::time::{Duration, Instant};
use vibe_core::ecs::{Entity, Query, ResMut};
use vibe_core::{component, resource, App};

const ROWS: u32 = 1_000_000;
const FRAMES: u32 = 200;

struct Position(f32);
component!(Position);

struct Best {
    components: Duration,
    with_entity: Duration,
}
resource!(Best);

fn read_components(positions: Query<&Position>, mut best: ResMut<Best>) {
    let start = Instant::now();
    let mut sum = 0.0;
    for position in &positions {
        sum += position.0;
    }
    std::hint::black_box(sum);
    best.components = best.components.min(start.elapsed());
}

fn read_with_entity(positions: Query<(Entity, &Position)>, mut best: ResMut<Best>) {
    let start = Instant::now();
    let mut sum = 0.0;
    let mut last = None;
    for (entity, position) in &positions {
        sum += position.0;
        last = Some(entity);
    }
    std::hint::black_box((sum, last));
    best.with_entity = best.with_entity.min(start.elapsed());
}

fn main() {
    let mut app = App::new();
    app.insert_resource(Best {
        components: Duration::MAX,
        with_entity: Duration::MAX,
    });
    for row in 0..ROWS {
        app.world_mut().spawn(Position(row as f32));
    }
    app.add_system(read_components);
    app.add_system(read_with_entity);
    for _ in 0..FRAMES {
        app.update();
    }
    let best = app.world().resource::<Best>();
    println!("rows: {ROWS}, best of {FRAMES} frames");
    println!(
        "one component:          {:.3} ms",
        best.components.as_secs_f64() * 1e3
    );
    println!(
        "entity and a component: {:.3} ms",
        best.with_entity.as_secs_f64() * 1e3
    );
}
