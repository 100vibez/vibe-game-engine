# REQ-DEMO-003: The levels of the demo are grouped, keep simple pieces, show their materials at their size and have clean joints

| Field | Value |
|---|---|
| ID | REQ-DEMO-003 |
| Area | Demo |
| Priority | Medium |
| Status | Verified |
| Source | Issue #795; ADR-0041 |
| Crates | `vibe-demo` |

## Requirement

Each level of the demo SHALL group its entities under the parents `Walls`, `Floor`, `Lighting`, `Props` and `Gameplay`, SHALL give the pieces of its puzzles colliders of primitive shapes, and SHALL place each fetched material that it maps by the box at the size of its pictures in metres, and SHALL join its boxes so that no two of their faces flicker and no two of them meet only at an edge.

## Rationale

A review of the demo found its levels read as a blockout: 55 boxes on a grid, one plaster at too large a scale on every wall, and a flat Hierarchy of 55 entities in the editor. The levels were made again with more CC0 content (issue #795). The Hierarchy is how a person finds a thing in a level, so it has a fixed set of parents. The playthrough tests (`demo/game/tests/playthrough.rs`, `pieces.rs`) depend on the colliders of the pieces, which must not change with the content. Two faces in one plane flicker as the camera moves, and boxes that share only an edge let the sun through as white dots; both were seen in play (issue #1258). A material placed at another size than its pictures show makes stones, planks and tiles too large or too small (ADR-0041, REQ-RND-046).

## Acceptance criteria

1. The entities without a parent of `Courtyard.vscene`, `Room.vscene` and `Archive.vscene` are exactly `Floor`, `Gameplay`, `Lighting`, `Props` and `Walls`, and none of them has a component.
2. The player, the box, the plate, the gate, the exit and the ledge of the courtyard, the player and the exit of the room, and the player, both boxes, both plates, the gate, the lever, the powered door and the exit of the Archive are under `Gameplay`, and each has a collider of a box, capsule, sphere or cylinder.
3. `scripts/fetch_demo_content.json` gives each material the size of its pictures (`metres`), and each material of a level with the mapping `Box` and a fetched picture repeats once in that many metres.
4. No place of a level that the player can see has two faces of boxes that look the same way and are less than 2 mm apart. The depth test would show one or the other of them from frame to frame.
5. No two boxes of a level that are not turned touch only along an edge of 0.3 m or more with nothing beside it. Light would come through as dots.
6. Seen from the hall of the Archive, the wall to its first room is one plane with the door in it: no box of the room stands out of it, and it has no hollow.

## Verification

Tests in `demo/game/tests/levels.rs`, which read the scenes and the manifest and need no fetched content:

| Criterion | Test |
|---|---|
| 1 | `req_demo_003_the_entities_of_a_level_are_grouped_under_parents` |
| 2 | `req_demo_003_the_pieces_of_the_puzzles_have_colliders_of_primitives` |
| 3 | `req_demo_003_a_material_of_a_level_shows_its_pictures_at_their_size` |
| 4 | `req_demo_003_no_visible_place_of_a_level_has_two_faces_in_one_plane` |
| 5 | `req_demo_003_no_boxes_of_a_level_are_joined_only_by_an_edge` |
| 6 | `req_demo_003_the_wall_at_the_entry_of_the_archive_is_flat_from_the_hall`, which looks from the hall towards the room every 10 cm, in `Archive.vscene` and in its copy for the showcase, `Showcase/SunlitArchive.vscene` |

## Notes

The sizes come from the pages of the materials on Poly Haven. A material may tint its pictures (`base_color`) for variation; the size stays.

The tests of criteria 4 and 5 know the boxes only, not the models, and find no slit between boxes that are apart. They look from places that they list for each level, one eye each metre, and take doors that open and things that are carried as away.
