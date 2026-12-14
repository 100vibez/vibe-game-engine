# REQ-PHYS-017: A query meets only the colliders that its filter lets it meet

| Field | Value |
|---|---|
| ID | REQ-PHYS-017 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #562; item G4 of `devlog/roadmap/demo-game.md` (tracker #558) |
| Crates | `vibe-physics` |

## Requirement

A ray cast and a shape cast SHALL take a `QueryFilter`, and SHALL pass through every collider that the filter leaves out: a collider that is not in a group of the mask of the filter, a collider of an entity that the filter excludes, and a sensor when the filter skips sensors.

## Rationale

A ray cast met every collider. A game cannot cast a ray from the player without hitting the player, cannot ignore the trigger of a door when it looks for the ground, and cannot pick only the things that can be carried.

The three engines that were looked at filter their casts in the same ways: all three by a mask of layers or a channel, two by a list of what is left out, and two by a choice for sensors.

## Acceptance criteria

1. Three boxes lie on the path of a ray and of a sphere cast. With a mask, the query meets the first box whose `CollisionGroups::memberships` has a bit in common with the mask, whatever the `filters` of the box. An entity without `CollisionGroups` is in every group. A mask of 0 meets nothing.
2. Without a mask the groups are not looked at: a collider whose memberships and filters are 0 is met.
3. The collider of an excluded entity is passed through, for one excluded entity and for several. Excluding an entity that has no collider changes nothing.
4. A sensor in the path is met by default, and passed through with `without_sensors`.
5. The three filters together leave out the union of what each leaves out.
6. Each criterion holds for a ray cast and for a shape cast with the same filter.

## Verification

Tests named `req_phys_017_*` in `crates/vibe-physics/tests/query_filters.rs`. Each places boxes without bodies above each other, runs one step, and checks that a ray and a sphere cast straight down meet the same, expected entity.

## Notes

Design choices, with the alternatives:

- **The mask is tested against the memberships only**, as the masks of two of the three engines are. The rule of REQ-PHYS-009 for two colliders also tests the filters of the other side; for a query that would mean giving it groups of its own, which none of the three engines asks for.
- **Sensors are met by default**, as in one of the three engines, where queries hit sensors unless told not to, and as in Rapier. Another of the three leaves them out by default. With this default, `ray_cast` with no filter is the ray cast of REQ-PHYS-016.
- **An entity is excluded by its collider.** A collider in this engine belongs to one entity. The colliders of the children of an entity are not excluded with it; a game lists them.

`point_intersections` takes no filter. It meets every collider, as REQ-PHYS-009, criterion 8 asks.
