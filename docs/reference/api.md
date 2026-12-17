# API Documentation

Build rustdoc at the same commit as the engine used by your game. Run these commands from the repository root.

```bash
cargo doc --locked --no-deps -p vibe-engine
cargo doc --locked --no-deps -p vibe-engine --features physics-2d -p vibe-physics-2d
```

Open `target/doc/vibe_engine/index.html` with the default Cargo target directory. The second command includes the optional integration with 2D physics. To inspect the API available to your game with its actual features, run `cargo doc --locked` from its own package and open the engine entry there. The workspace can enable features your game has never requested.

## Crates

Start with [the engine manifest](https://github.com/100vibez/vibe-game-engine/blob/develop/crates/vibe-engine/Cargo.toml) for feature declarations and the [crate root](https://github.com/100vibez/vibe-game-engine/blob/develop/crates/vibe-engine/src/lib.rs) for module paths. Those links follow development. Use the same files locally for older checkouts.

To find out why a feature is active, run `cargo tree --locked -e features -i vibe-engine` in your game package. Follow the dependency back to the package that enabled it. See [Technical Specifications](../getting-started/specs.md#crates) for the workspace graph.

## The prelude

`use vibe_engine::prelude::*;` imports the names listed in the **prelude** module. Open that module in rustdoc and follow a re-export to see the defining type. If a name is missing, search for it in the crate root before adding more dependencies. For example, [the project launcher](../getting-started/first-project.md#connect-the-game) imports `Project` from `vibe_engine::assets::project`.

## Find a working example

Search for `TileCollidersPlugin` in rustdoc with `physics-2d` enabled. Compare [the platformer manifest](https://github.com/100vibez/vibe-game-engine/blob/develop/examples/platformer/Cargo.toml) and [its game builder](https://github.com/100vibez/vibe-game-engine/blob/develop/examples/platformer/src/lib.rs).

- The feature on `vibe-engine` enables the integration. The platformer also depends directly on `vibe-physics-2d` for its physics types and plugin.
- The builder calls `register_physics_2d()` for scene components and adds both the simulation plugin and `TileCollidersPlugin`. Enabling the Cargo feature alone does not run the simulation.
- Check [Colliders from tile maps](../systems/physics.md#colliders-from-tile-maps) and run [the platformer](../getting-started/a-small-2d-game.md#try-a-platformer) to test the behaviour.

For a missing or deprecated symbol, compare the crate version, feature set and source before applying a snippet from another revision. Check the change with `cargo check --locked` in the consuming project.
