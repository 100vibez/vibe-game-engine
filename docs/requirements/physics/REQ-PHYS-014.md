# REQ-PHYS-014: Collision events are delivered once and then dropped

| Field | Value |
|---|---|
| ID | REQ-PHYS-014 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #50; `crates/vibe-physics/src/plugin.rs`, `crates/vibe-core/src/app.rs` |
| Crates | `vibe-physics`, `vibe-core` |

## Requirement

Each `CollisionStarted`, `CollisionStopped` and `ContactForceEvent` SHALL be delivered exactly once to every system that reads the event type on each update of the app, and SHALL be dropped from its queue no later than two updates after it was sent.

## Rationale

`PhysicsPlugin::build` and `PhysicsPluginWithConfig::build` create an `Events<T>` resource for each of the three types. An `Events<T>` drops old events only when its `update` method is called. Nothing calls it: `App` in `vibe-core` has `add_system`, `add_plugin` and `insert_resource` and no way to register an event type, and `App::update` only runs the schedule.

Today the queues stay empty, because nothing sends an event: `physics_step` passes `&()` to rapier as its event handler (REQ-PHYS-001, criterion 4). Once REQ-PHYS-001 is implemented, every event that is sent stays in memory until the app exits.

## Acceptance criteria

1. Two bodies come into contact. A system with `EventReader<CollisionStarted>` that runs on every update reads one event for the pair, counted over all updates.
2. Criterion 1 holds when the reading system runs before the physics systems and when it runs after them.
3. Two updates after the last event was sent, `World::event_count::<CollisionStarted>()` is 0.
4. After 1000 contacts that start and stop, the lengths of the three queues are below a fixed bound that does not depend on the number of contacts.
5. When one update of the app runs several physics steps, the events of all of them are delivered.
6. When an update of the app runs no physics step, events that were sent in the update before and not yet read are still delivered.
7. Criteria 1 to 4 hold for `CollisionStopped`.

## Verification

Tests named `req_phys_014_*` in `crates/vibe-physics/tests/events.rs`. They use a `vibe_core::App` with `PhysicsPlugin` and a system that counts the events it reads, update the app a known number of times and assert the count and the lengths of the queues, read with `World::event_count`.

## Notes

Depends on REQ-PHYS-001, which makes the events exist. Criteria 5 and 6 depend on the fixed-timestep schedule of REQ-CORE-002 and REQ-PHYS-003.

Whether `ContactForceEvent` is sent at all is not decided here: REQ-PHYS-001 names only the start and stop events. If it is sent, this requirement applies to it. If it is not wanted, the type and its queue should be removed.

[REQ-CORE-012](../core/REQ-CORE-012.md) is that general support, and the plugin now adds its three event types through it. Its criterion 3 counts the frames in which the fixed step ran; criterion 3 here is read in the same way.

Alternative: give `App` general support for events, a method that registers an event type and keeps its queue up to date. That would be a requirement of the `CORE` area, and this one would be met through it. The requirement here says only what the physics events must do, so either design satisfies it.

**As built (issue #302).** The queues are those of [REQ-CORE-012](../core/REQ-CORE-012.md). The tests are `req_phys_014_*` in `crates/vibe-physics/tests/events.rs`: a ball that lands on a floor and is pushed off it, with one reader before the fixed step and one after it and with frames that run no step between (criteria 1, 2, 3, 6 and 7); a body that is moved into a sensor and out of it in every step, 1000 times each (criterion 4) and three times in one frame (criterion 5).

`ContactForceEvent` is not sent. The type and its queue are still there; whether to send it or remove it is not decided.

No event is sent for a collider whose entity is gone, so a contact that ends because an entity was removed gives no `CollisionStopped`.
