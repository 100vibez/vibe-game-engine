# REQ-PHYS-031: A collider in 2D can be solid from one side only, for bodies and characters

| Field | Value |
|---|---|
| ID | REQ-PHYS-031 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #848; [ADR-0113](../../decisions/ADR-0113-a-character-and-one-way-colliders-in-2d.md) |
| Crates | `vibe-physics-2d`, `vibe-engine` |

## Requirement

A collider of `vibe-physics-2d` with `OneWay` SHALL hold a dynamic body or a character only while it is wholly on the side that `OneWay::normal` points to, and SHALL let it pass from any other side. A body or a character with `PassOneWay`, and a character that asks for `CharacterMotion::drop` while it stands on one-way ground, SHALL pass through one-way colliders.

## Rationale

Most platformers have platforms that a character jumps through from below and stands on from above, and drops through when the player asks. Neither physics crate had them, and `examples/platformer` left them out. ADR-0113 gives the rule, why it reads where the body is and not the normal of the contact, and what the library needs for fast bodies.

## Acceptance criteria

The platforms are static boxes, or a `Segments` line as a tile layer makes, with `OneWay` of +Y. The test box is 0.5 × 0.5; the test character is that of REQ-PHYS-030. Gravity 9.81, steps of 1/60 s.

1. A box that falls 1.65 m onto a one-way platform takes the same path, within 1 mm, as onto a platform without `OneWay`, and rests on it.
2. A box thrown up at 8 m/s from 1 m under a platform passes through it, rises to over 2 m, and comes to rest on top of it.
3. A box that moves sideways at 4 m/s into a platform 1 m thick, without gravity, passes through it at the same speed.
4. A box that falls at 50 and at 200 m/s onto a platform 0.2 thick and onto a line rests on top of each; one that rises at those speeds from below passes through both as a box beside them that meets nothing, within 1 mm.
5. A box that rests on a platform drops through it while it has `PassOneWay`; once the component is removed, six steps later, it goes on through and lands on the floor under it.
6. With a normal of +X, a box from the right stops at the platform and one from the left passes; with +Y on an entity turned a quarter turn about z, a box from the left stops.
7. A character falls onto a platform, stands on it grounded, with the platform in `ground`. A character whose jump lifts its feet over a line through its body passes the line and lands on it. A character that walks into a platform 0.6 high on the floor walks through it. A character thrown up at 60 m/s through a line, under ten times the gravity, rises over 10 m and lands on the line, grounded on it.
8. A character on a platform that asks for `drop` is not grounded after the next step, `drop` is set back to `false`, and it lands on the floor under the platform. A `drop` on ground without `OneWay` changes nothing and is set back. A character with `PassOneWay` drops through.
9. `TileColliders::one_way` makes the colliders of a layer the upper edges of its solid tiles only, each with `OneWay`: a box thrown up from under a platform of tiles two thick, and a box that falls onto it, both rest on its top.

## Verification

Tests named `req_phys_031_*`: criteria 1 to 6 in `crates/vibe-physics-2d/src/tests/one_way/mod.rs`, criteria 7 and 8 in `crates/vibe-physics-2d/src/tests/one_way/character.rs`, both tests of the library of the 2D crate; criterion 9 in `crates/vibe-engine/src/tile_colliders/tests/one_way.rs`, with the feature `physics-2d`. The tests of criteria 2 to 8 fail when `sync_one_way` records no one-way collider.

## Notes

The rule reads where the body is along the normal, so a body on the edge of a platform, which touches it with a corner, stands on it. A body that is partly in a one-way collider passes through it, also towards the solid side.

Ray and shape casts of `PhysicsWorld` see one-way colliders from every side.

**In a game (issue #902).** `examples/platformer` has a layer of planks with `TileColliders` and `one_way`. Its character jumps up through them and lands on them, and drops through them when the jump key is pressed with the down key held (`it_jumps_up_through_the_planks_and_lands_on_them` and `down_and_jump_drop_through_the_planks_and_jump_elsewhere` in `examples/platformer/tests/play/moves.rs`). A scene file names the components `OneWay` and `PassOneWay` (REQ-PHYS-007).
