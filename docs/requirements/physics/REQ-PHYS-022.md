# REQ-PHYS-022: A character falls, lands, follows the ground and jumps

| Field | Value |
|---|---|
| ID | REQ-PHYS-022 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #563; [ADR-0025](../../decisions/ADR-0025-character-controller.md) |
| Crates | `vibe-physics` |

## Requirement

A character SHALL fall with the gravity of `PhysicsConfig` times `CharacterController::gravity_scale` while nothing holds it, SHALL stop on walkable ground and report it in `CharacterState::grounded`, SHALL follow the ground down by up to `snap_to_ground` while it stands on it, and SHALL jump to `jump_height` when the game asks for a jump while it is grounded.

## Rationale

The controller owns the vertical motion, so that a game sets a walking velocity and a jump and writes no system in the fixed step (ADR-0025). The jump is given as a height, so that it does not change with the gravity scale. The default jumps of two engines that were looked at are 0.90 m and 1.03 m; the default here is 1.0 m.

## Acceptance criteria

The test character of REQ-PHYS-020.

1. A character 5 m over the floor falls ½ g t² in 0.5 s, within 1 %, with g = 9.81 m/s². It is not grounded, and its `vertical_speed` is −4.905 m/s within 0.01 m/s.
2. With a gravity of 5 m/s² in `PhysicsConfig` and a `gravity_scale` of 2, it falls ½ · 10 m/s² · t², within 1 %.
3. A character that falls 2 m lands, is never lower than where it stands, and then stands on the floor within 1 cm, grounded, not sliding, with a `vertical_speed` of zero and the floor in `ground`.
4. A character that stands is grounded on the entity under it, does not move, and its `velocity` is zero. Its place is the same in every bit from one step to the next, and it rests at its skin over the ground within the band inside which the controller does not move a character: 0.1 mm, and on top of it 2 µm for the rounding of the measure and 1.2 × 10⁻⁷ of its height for the spacing of `f32` numbers there (24 µm at 200 m). In 3D this holds with a capsule, a cylinder, a box and a ball as its shape, on a box of a few metres, on a floor of 100 m, on two boxes side by side and on a mesh of triangles, also where the ground is 200 m high in the world and where its top is 200 m from the centre of its collider. It holds for the test character at a wall, also up to 1 mm inside its skin there, at an edge, over an edge, and on a slope that it can stand on, where the skin is kept along the normal of the slope. A character that starts in its skin or in the ground comes out of it and then stands so: a capsule or a ball from any depth at which its middle is in a box, and out of a mesh of triangles from any depth less than its height. The front of the triangles has to look up when the middle of the character is under them. A character whose head starts in a ceiling does not go up through it.
5. With a `jump_height` of 0.5, 1.0 and 1.5 m, the highest place of the character after a jump is that much over where it stood, within 1 %. It then lands again and is grounded, and `CharacterMotion::jump` is `false` after the step that used it.
6. A jump asked for while the character falls does not change its fall, and `jump` is set back to `false`.
7. A ceiling 0.5 m over the head stops a jump: the character rises between 0.45 and 0.5 m and is back on the floor within one second.
8. Walking down a ramp of 30° at 8 m/s, a character with a `snap_to_ground` of 0.3 m is grounded in every step; with 0 it is not.
9. A character that walks off a ledge 2 m high falls, is not grounded on the way down, and lands on the floor below.
10. While `PhysicsConfig::paused` is set, the character does not move.

## Verification

Tests named `req_phys_022_*` in `crates/vibe-physics/tests/character_fall.rs`, and for the second and third sentence of criterion 4 in `crates/vibe-physics/tests/character_still.rs`: one test for each ground, with each shape at 147 places of it, started at rest, a little over it and from a fall of 0.31 m, and its height read in six steps after it settled; `req_phys_022_a_character_stands_still_at_a_wall_at_an_edge_and_on_a_slope` for the test character; on triangles and boxes of up to 400 m that are not level, also 390 m from the origin of the world and 70 % of the way to a corner, on the seam of two and at a rim, `crates/vibe-physics/tests/character_far.rs`, which also checks that a character that only grazes the side of a deck has no ground; `req_phys_022_a_character_that_starts_in_the_ground_comes_out_and_stands_still` for the last sentence, and `crates/vibe-physics/tests/character_sunk.rs` for a capsule and a ball deeper than their radius, in boxes, a mesh, a closed mesh and a ramp, on a mesh that shows its back, and with the head in a ceiling. The measure itself has tests beside it, in `crates/vibe-physics/src/character/exact/tests.rs` and the files under `exact/tests/`: that the parts of a mesh which it leaves out cannot be the ground (`req_phys_022_the_parts_of_a_mesh_that_are_left_out_cannot_be_the_ground`, `req_phys_022_a_capsule_in_the_ground_beside_a_kerb_comes_out_by_the_kerb`, `req_phys_022_coplanar_triangles_under_a_flat_bottom_give_the_answer_of_every_part`), that its answer is right at a height of 0, 200 and 1,000 m for each shape (`req_phys_022_the_measure_answers_within_a_few_spacings_at_any_height`), that it is as exact over a large triangle or box that is not level as over a small one (the tests of `exact/tests/far.rs`), and how many searches of closest points it asks for on a dense mesh (`req_phys_022_on_a_dense_mesh_few_of_the_near_triangles_are_searched`) and on a slope of large triangles (`req_phys_022_on_a_slope_of_large_triangles_few_searches_are_asked_for`). The time of a step is printed by the ignored test of `crates/vibe-physics/tests/character_ground_cost.rs`.

## Notes

[REQ-PHYS-033](REQ-PHYS-033.md) applies on a translating 3D platform. Criterion 4 above tests standing on a fixed floor. A rider with zero walk follows the deck while grounded. A jump leaves before carry and takes no velocity from the deck.

The fall follows the exact path under constant gravity in each step, so the top of a jump does not depend on the length of the step.

Ground counts as walkable by the normal of its surface under the character, read by a short ray, and not by the normal of the contact: on the edge of a step that normal points to the round bottom of the capsule.

**Standing still (issues #1307, #1405 and #1418).** A character went down and up again by 0.15 mm in every step at one place of a scene, without end, and what it carried moved with it. The cause was the answer of the library to "how far can this shape go down": a cast, whose search ends by a tolerance that grows with the size of the shapes. Whether there is a ground, and how far it is, now comes from the closest points of the two shapes. The measured errors, the cases in which the answer of the cast stays, how far from the origin of the world the criterion can hold (about 1 km, where the spacing of `f32` reaches the band; on level ground only the height counts, on a slope the distance along the ground too) and the cost are in [ADR-0025](../../decisions/ADR-0025-character-controller.md), amendments of 26 December 2026.

The answer of the cast stays, with its error, only for a collider that cannot be measured: where the library gives no closest points because the two intersect, as a box or a cylinder that is deeper in the ground than its skin. It stays too for a capsule or a ball that is deeper in the ground than about its radius: the cast then takes it up by a skin in a step. Where the measure finds no ground there is none, whatever the cast says. A mesh has no inside. There the triangles that cross the upright axis of the character say that it is in the ground, and it comes out in one step (#1467; ADR-0025, fifth part of the amendment of 26 December 2026). A character that is deeper than its height falls.
