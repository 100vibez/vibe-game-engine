# REQ-PHYS-032: A contact that starts with force sends its impulse and its speed

| Field | Value |
|---|---|
| ID | REQ-PHYS-032 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #975; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 1 |
| Crates | `vibe-physics`, `vibe-physics-2d`, `vibe-engine`, `vibe-editor` |

## Requirement

A collider whose component has `impact_events` set SHALL make the physics send a `ContactImpact` for a pair of colliders in the step in which the impulse along the normal between them goes above the lower threshold of the two (`impact_threshold`, in N·s) after a step in which it was not above it. The event SHALL have both entities, the point and the normal of the contact that pushed hardest, the impulse of the pair in the step in N·s, and the speed at which the two surfaces came toward each other along the normal before the step in m/s. The two physics crates SHALL do this with the same code, the 2D one with 2D vectors.

## Rationale

`CollisionStarted` has the two entities only. A sound of a hit (ADR-0124), a damage or a break needs how hard two things met. The library reports the force of a pair after its solver, for colliders that ask, and the engine turned the reports off: `sync.rs` gave every collider the collision events only, and the handler of contact-force reports in `step.rs` did nothing.

The impulse is the measure: it grows with the mass and the speed, so a heavy box sounds heavier than a light one at the same speed. A threshold per collider keeps resting contacts silent: a body at rest pushes with its weight times the step in every step, and that push does not start again while it stays above the threshold.

## Acceptance criteria

The floor is a static box whose top is at y = 0; gravity 9.81 m/s², steps of 1/60 s, restitution 0. Each criterion holds in 3D, and those marked (2D) in 2D too.

1. (2D) A ball of radius 0.5 m that asks with a threshold of 0.5 N·s, dropped from 2 m, gives one event; its impulse is more than 1.5 times that of the same ball dropped from 0.5 m. Its relative speed is within 3 % of √(2·g·h), and its impulse within 1 % of m·(relative speed + g·dt): the contact took its momentum and held its weight for the step.
2. (2D) The normal has length one and points from `entity_a` to `entity_b`; for the ball it is ±Y, and the point is under the ball, within 2 cm of the floor's top.
3. (2D) A box of 1 kg and a box of 10 kg, each with a threshold of 0.5 N·s, dropped from 0.5 m, give one event each over 10 s. The box of 10 kg pushes with 1.6 N·s in every step at rest, above its threshold, and gives no second event.
4. A box that lands tilted by 0.4 rad on an edge, tips over and falls flat gives two events, the edge with the larger impulse first. One step gives at most one event for one pair.
5. (2D) A sensor gives no event, also when it and what it passes through ask with a threshold of 0. A pair in which no collider asks gives no event.
6. Of two colliders that ask, the lower threshold counts: a ball with a threshold of 5 N·s that hits with about 1.7 N·s gives none on a floor that does not ask, and one on a floor that asks from 1 N·s.
7. A change of the `Collider` turns the events on or off from the next step.
8. Two balls of equal mass that meet head on at 2 m/s each, without gravity, give one event with a relative speed of 4 m/s within 0.01 m/s and an impulse of the momentum of one ball within 2 %.
9. A scene names the fields `impact_events` and `impact_threshold` of `Collider` and `Collider2d`; left out, they are `false` and 0.5. The editor's Inspector shows both for a `Collider`, the threshold in N·s and not below 0, and a game reads what it writes.

## Verification

- Criteria 1 to 8: the tests `req_phys_032_*` in `crates/vibe-physics/tests/impacts.rs` (3D) and in `crates/vibe-physics-2d/src/tests/impacts.rs` (2D). Each drops bodies in an app with `PhysicsPlugin`, keeps the events that a system reads, and checks their count, the step and the values.
- Criterion 9: `req_phys_032_the_impacts_of_a_collider_are_changed` in `crates/vibe-editor/tests/inspector_physics.rs` sets both fields in the Inspector and spawns the scene; the fields are read like the other fields of a collider, so the tests of scene files that every scene of the repository passes cover what is left out.

## Notes

The library compares the force of a pair (its impulse divided by the step) with its threshold, and remembers whether a pair was above it. The engine gives the library the threshold of impulse as its threshold, which lets through every pair above it for any step of up to one second, then compares the impulse itself and keeps its own set of the pairs that were above it, because the step of the engine can change.

The relative speed uses the velocities of the bodies before the step: after the step the contact has stopped them. A body that is not dynamic moves only as the game moves it, so its velocity in the step is used.

A contact that lasts, such as one that slides or rolls, gives no event while its impulse stays above the threshold. Contacts of one pair close in time are each an event; ADR-0124 merges them into one hit in the sound, not here.
