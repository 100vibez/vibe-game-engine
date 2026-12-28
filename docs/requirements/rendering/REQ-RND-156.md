# REQ-RND-156: A surface gets the light of the part of the sky that it sees

| Field | Value |
|---|---|
| ID | REQ-RND-156 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Issue #1660, from the measured shade of a cut, a span and a wood, and of the cabin of a car |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The renderer SHALL be able to give each surface the matt and the mirrored light of that part of the sky that is not hidden by things around it, outdoors and indoors, for things that rest and for things that move. How finely it does so SHALL be a choice of the frame. One value of it SHALL be cheap enough for a phone, and one SHALL leave the picture as it is without this.

## Rationale

Shade outdoors is lit by the sky alone. A road in a cut, under a bridge or in a wood sees a small part of it, and the inside of a car a few windows of it. Lit by the whole sky, all of them look as if nothing stood over them, and no exposure repairs that. The light probes know this, but they cost almost as much as the rest of the frame while the camera drives and know nothing of the inside of a thing that moves.

## Acceptance criteria

1. The part of the sky that lights a matt surface is compared with a count of 20,000 rays, for surfaces in 26 directions. It differs by at most 2 % of the full sky on open ground. Beside a wall, in a cut 6.6 m wide with faces of 8 m, under a roof and under a span that is open on both sides it differs by at most 14 % in the worst direction and by 4.5 % on average. A closed room gets nothing.
2. The mirrored light of the sky is held back where the mirrored direction is closed: under a span, in a room and in a cut, for smooth and for rough surfaces.
3. The inside of a thing that moves has the same light in every place and direction under an even sky, as far as nothing else is over it.
4. A thing that moves under a span gets darker without a step.
5. The volume follows the camera over a route of any length with the same memory. Until a part that comes in is known, a wider one is read, and no surface has the light of the full sky meanwhile.
6. With the choice at its lowest value the picture is that of before, bit for bit.
7. A card with a mask holds back the mean part of the light that its mask covers, and several cards one after the other each hold back their part.
8. A block of the volume follows from the triangles around it alone. Made twice, it is equal in every byte.
9. On an Apple M5 at 1920 × 1080 the frame takes at most 0.5 ms more at Medium and 1 ms more at High. In motion the picture keeps to the limits of [REQ-RND-110](REQ-RND-110.md).

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_156_a_place_sees_as_much_of_the_sky_as_many_rays_find` and `req_rnd_156_a_closed_room_sees_nothing_and_a_cell_in_a_wall_sees_the_free_side` in `crates/vibe-renderer/src/sky_openness/block/tests.rs` |
| 5 | `req_rnd_156_a_drive_asks_once_for_each_block_and_none_loses_its_place` in `crates/vibe-renderer/src/sky_openness/window.rs` |
| 7, 8 | `req_rnd_156_a_card_of_leaves_holds_back_its_cover` and `req_rnd_156_a_block_is_the_same_however_often_it_is_made` in `block/tests.rs` |

## Notes

The 14 % are measured and come from the form in which a cell is stored: four numbers, the part of the directions that is open and their mean. The worst cases are 12 % in the cut and at the wall and 13 % under the span. Without this requirement the shade of such places is two to five times too bright. A form with nine numbers would come nearer and cost more memory and more reads at each pixel. It is left for a higher level later.

Not covered: light that bounces, which the light probes measure ([REQ-RND-020](REQ-RND-020.md)) and which is estimated here, and storing the volume in a pack (#1676).
