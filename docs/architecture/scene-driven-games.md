# Scene-Driven Game Architecture

## Vision

Games should be buildable with minimal code. The editor creates scenes, and the runtime loads and runs them.

## Target API

```rust
// Minimal game - everything defined in scene files
use vibe_engine::prelude::*;

fn main() {
    Game::new()
        .scene("assets/main.scene")
        .run();
}
```

```rust
// Game with custom systems
use vibe_engine::prelude::*;

fn main() {
    Game::new()
        .plugin(MyGamePlugin)       // Custom behaviors
        .scene("assets/main.scene") // Scene from editor
        .run();
}
```

## Architecture Components

### 1. Scene Format (Already Exists: SceneDocument)

Scenes are JSON files containing:
- Entity hierarchy
- Component data (serialized)
- Optional: system bindings, prefab references

```json
{
  "name": "Level 1",
  "entities": [...],
  "prefabs": ["player.prefab", "enemy.prefab"],
  "settings": {
    "physics": { "gravity": [0, -9.81, 0] },
    "render": { "clear_color": [0.1, 0.1, 0.15, 1] }
  }
}
```

### 2. Game Builder (New)

A simplified entry point that handles:
- Plugin loading
- Scene loading
- Auto-rendering
- Default systems

```rust
pub struct Game {
    app: App,
    initial_scene: Option<SceneSource>,
}

pub enum SceneSource {
    File(PathBuf),
    Embedded(&'static str),
    Baked(fn(&mut World)),
}

impl Game {
    pub fn new() -> Self { ... }

    pub fn plugin<P: Plugin>(mut self, plugin: P) -> Self {
        self.app.add_plugin(plugin);
        self
    }

    pub fn scene(mut self, path: &str) -> Self {
        self.initial_scene = Some(SceneSource::File(path.into()));
        self
    }

    pub fn scene_embedded(mut self, json: &'static str) -> Self {
        self.initial_scene = Some(SceneSource::Embedded(json));
        self
    }

    pub fn run(mut self) {
        // Add default plugins
        self.app.add_plugin(DefaultPlugins);

        // Load and spawn initial scene
        if let Some(scene) = self.initial_scene {
            self.app.insert_resource(InitialScene(scene));
            self.app.add_startup_system(load_initial_scene);
        }

        // Add auto-render system
        self.app.add_system(auto_render_system);

        self.app.run();
    }
}
```

### 3. Auto-Render System (Needed)

Automatically renders all entities with Mesh + Material + Transform:

```rust
fn auto_render_system(
    query: Query<(&Transform, &Mesh, &Material), With<Renderable>>,
    mut render_world: ResMut<RenderWorld>,
) {
    for (transform, mesh, material) in query.iter() {
        render_world.draw(mesh, material, transform);
    }
}
```

### 4. Behavior Components (New Pattern)

Instead of writing systems, attach behavior components:

```json
{
  "name": "Player",
  "components": {
    "PlayerController": { "speed": 5.0 },
    "Health": { "current": 100, "max": 100 },
    "Inventory": { "slots": 10 }
  }
}
```

The engine provides built-in behavior systems:
- `CharacterController` - WASD movement
- `CameraFollow` - Follow target entity
- `Spawner` - Spawn prefabs on trigger
- `TriggerZone` - Detect entity entry/exit

Custom behaviors via plugins:

```rust
pub struct MyGamePlugin;

impl Plugin for MyGamePlugin {
    fn build(&self, app: &mut App) {
        app.register_behavior::<ScoreTracker>()
           .register_behavior::<EnemyAI>();
    }
}
```

### 5. Baked Scenes (build.rs)

For release builds, convert scenes to pure Rust code:

```rust
// build.rs
fn main() {
    vibe_build::bake_scenes("assets/", "src/generated/");
}
```

Generated code:
```rust
// src/generated/main_scene.rs
pub fn spawn(world: &mut World) {
    world.spawn((
        Name::new("MainCamera"),
        Transform::from_xyz(0.0, 5.0, 10.0),
        Camera::perspective(60.0),
    ));

    world.spawn((
        Name::new("Player"),
        Transform::from_xyz(0.0, 1.0, 0.0),
        Mesh::cube(),
        Material::color(Color::RED),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
}
```

## Implementation Phases

### Phase 1: Game Builder
- Create `Game` struct with fluent API
- Support `scene()` for file loading
- Support `scene_embedded()` for static strings

### Phase 2: Auto-Render
- Implement automatic rendering for Mesh+Material entities
- Remove need for manual render callbacks

### Phase 3: Behavior Components
- Create built-in behaviors (CharacterController, etc.)
- Allow custom behavior registration

### Phase 4: Scene Baking
- Create `vibe-build` crate
- Generate Rust code from scene files
- Integrate with cargo build

## Benefits

1. **Designer-Friendly**: Non-programmers can build games in editor
2. **Fast Iteration**: Change scenes without recompiling
3. **Optimized Release**: Baked scenes have zero parsing overhead
4. **Flexible**: Can mix scene-driven and code-driven approaches

## Example: Complete Platformer

```rust
// main.rs
use vibe_engine::prelude::*;

fn main() {
    Game::new()
        .plugin(PlatformerPlugin)
        .scene("assets/levels/world1-1.scene")
        .run();
}

// platformer.rs
pub struct PlatformerPlugin;

impl Plugin for PlatformerPlugin {
    fn build(&self, app: &mut App) {
        app.register_behavior::<PlayerController>()
           .register_behavior::<Enemy>()
           .register_behavior::<Collectible>()
           .register_behavior::<Checkpoint>();
    }
}
```

All level design happens in the editor - code only defines behaviors.
