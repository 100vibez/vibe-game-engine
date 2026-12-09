# Physics Demo

Interactive physics simulation demonstrating Rapier3D integration with the Vibe engine.

## Features Demonstrated

- **Rigid Body Dynamics** - Dynamic bodies with gravity and collision
- **Collider Shapes** - Box and sphere colliders
- **Physics Properties** - Restitution (bounciness) and friction
- **Runtime Spawning** - Spawn objects with keyboard input
- **Gravity Control** - Adjust gravity in real-time
- **Transform Sync** - Physics transforms synchronized to ECS components

## Controls

| Key | Action |
|-----|--------|
| SPACE | Spawn a random cube |
| S | Spawn a sphere |
| R | Reset scene (remove all dynamic bodies) |
| UP | Increase gravity |
| DOWN | Decrease gravity |
| G | Reset gravity to default (-9.81) |

## Scene Setup

- **Ground**: Large static collider (20x1x20)
- **Initial Cubes**: 5 randomly positioned falling cubes
- **Camera**: Fixed isometric view at (15, 12, 15)

## Physics Configuration

| Property | Cubes | Spheres |
|----------|-------|---------|
| Restitution | 0.3 | 0.6 |
| Friction | 0.5 | 0.3 |
| Size | Random 0.3-0.8 | Random 0.3-0.6 |

## Running

```bash
cargo run -p physics-demo
```

## Code Structure

- Uses custom render callback with `UnlitPipeline`
- ECS systems for spawning, gravity control, and title updates
- Physics systems: `sync_new_bodies`, `sync_new_colliders`, `physics_step`, `sync_transforms_to_ecs`

## Notes

- Window title shows entity count and current gravity
- Bodies are colored randomly on spawn
- `PhysicsPlugin`, which is part of `DefaultPlugins`, runs the simulation in the fixed step of the engine
