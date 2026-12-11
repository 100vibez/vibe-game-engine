# REQ-PHYS-013: The physics configuration does not depend on the order of the plugins

| Field | Value |
|---|---|
| ID | REQ-PHYS-013 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #50; `crates/vibe-physics/src/plugin.rs`, `crates/vibe-engine/src/convenience.rs` (`DefaultPlugins`) |
| Crates | `vibe-physics` |

## Requirement

Adding a physics plugin SHALL NOT replace a `PhysicsConfig` that the game supplied or a `PhysicsWorld` that already exists, whatever the order in which plugins and resources are added.

## Rationale

`PhysicsPlugin::build` inserts `PhysicsConfig::default()` and `PhysicsWorld::new()` with `insert_resource`, which replaces a resource that is already there. `PhysicsPluginWithConfig::build` inserts its own configuration and also a new `PhysicsWorld`. `DefaultPlugins` adds `PhysicsPlugin`. So:

- `PhysicsPluginWithConfig` added before `DefaultPlugins` loses its configuration to the default.
- A `PhysicsConfig` inserted with `App::insert_resource` before `DefaultPlugins` is lost in the same way.
- Whichever plugin is added second replaces the `PhysicsWorld` of the first, with everything in it.

The configuration takes effect only when it is given after `DefaultPlugins`, and nothing reports the case where it is lost.

The rationale describes the code before issue #302.

## Acceptance criteria

1. `PhysicsPlugin` is added, then `PhysicsPluginWithConfig` with gravity (0, -20, 0). The `PhysicsConfig` resource has gravity (0, -20, 0).
2. The same two plugins are added in the opposite order. The gravity is (0, -20, 0).
3. A `PhysicsConfig` with gravity (0, -20, 0) is inserted with `App::insert_resource`, then `PhysicsPlugin` is added. The gravity is (0, -20, 0).
4. `PhysicsPlugin` alone gives `PhysicsConfig::default()`.
5. Two `PhysicsPluginWithConfig` with different configurations are added. The configuration of the one added last is in effect.
6. A physics plugin is added to an app whose `PhysicsWorld` holds a body. The body is still in the `PhysicsWorld` afterwards.
7. With both plugins added, a falling body covers the same distance in one update of the app as with one plugin: no physics system runs twice.

## Verification

Tests named `req_phys_013_*` in `crates/vibe-physics/tests/plugin.rs`. They build a `vibe_core::App`, add the plugins in each order and read the resources from `App::world`. The only physics plugin that `DefaultPlugins` adds is `PhysicsPlugin`, so the tests use `PhysicsPlugin` and need no renderer.

## Notes

Criterion 7 depends on REQ-PHYS-001, under which both plugins add the systems of physics (issue #302). It is here because those systems would otherwise step the world twice when both plugins are added.

Design choice in criterion 5: an explicit configuration wins over the default, and between two explicit ones the last wins. The alternatives are that the first wins, or that the second is refused with an error in the log.

Alternative to the whole requirement: remove `PhysicsPluginWithConfig` and document `App::insert_resource` as the one way to configure physics. Criteria 3, 4 and 6 would remain.

**As built (issue #302).** `PhysicsPlugin` inserts the default configuration only when the app has none. `PhysicsPluginWithConfig` always inserts its own. Both insert a `PhysicsWorld` only when the app has none, and add the systems only once. The tests are `req_phys_013_*` in `crates/vibe-physics/tests/plugin.rs`.
