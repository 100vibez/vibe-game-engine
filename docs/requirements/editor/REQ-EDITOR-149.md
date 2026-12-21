# REQ-EDITOR-149: Only an entity that draws nothing and holds nothing that draws has a marker

| Field | Value |
|---|---|
| ID | REQ-EDITOR-149 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #850 (second user review of the editor) |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL draw a marker (REQ-EDITOR-147) only for an enabled entity that draws nothing itself and has no descendant that draws, and SHALL draw none for a group of other entities or for the collider of something that draws.

## Rationale

The viewport drew a marker for every entity without a mesh or a sprite. In the demo's Courtyard that was about 15 discs in the default view and about 30 in the Top view, most of them on things the user already sees: the empty parents of the lamps and lanterns, the parent of the gate (four markers stacked over it, hiding the centre of the move gizmo), the colliders of the plants, barrels and crates, and the groups of the walls and the floor. The editors of shipped engines show an icon only for what the picture does not show: lights, cameras, sounds, triggers, probes and empty entities. A group is seen and selected through what it holds (its outline goes around its children, REQ-EDITOR-221) and from the Hierarchy.

## Acceptance criteria

1. An entity draws when the engine draws a mesh or a sprite for it (REQ-EDITOR-071, criterion 4): a mesh whose file cannot be read, and a primitive without a `Material`, draw nothing. Whether an entity draws does not depend on whether it or its descendants are enabled or hidden in the viewport.
2. An entity with a descendant that draws has no marker, whatever its components: a lamp made of a model, a glow and a light; the door of a game whose child is its model.
3. An entity of no kind of its own (the crosshair of the Hierarchy, REQ-EDITOR-110) with children has no marker; without children it has one.
4. A collider of 3D or 2D that is not a sensor, with no component other than those of physics (`Collider`, `RigidBody`, `Velocity`, `GravityScale`, `Damping`, `LockedAxes`, `Ccd`, `CollisionGroups`, `ExternalForce`, the same names with `2d` at the end, `OneWay` and `PassOneWay`), has no marker when an ancestor draws; alone, as an invisible wall, it has one.
5. Lights, skies, cameras, sources and listeners of sound, triggers, reflection probes, characters, instances of other scenes and the entities of a game's components that hold nothing that draws have markers.
6. In the demo's Courtyard, opened as File > Open opens it, the marker candidates are the three lamps in view and the exit: none sits on an entity that draws or holds something that draws. From the Top view the whole Courtyard has eleven candidates including all five lamps, the sun, the sky, the player, its camera, ArcadeProbes and the exit. These are list members before placement under REQ-EDITOR-286.
7. A marker is under the pointer, for a click and for the context menu, only where it is drawn (REQ-EDITOR-157).

## Verification

Unit tests `req_editor_149_*` in `crates/vibe-editor/src/shell/viewport/markers/rule.rs` (criteria 2 to 5) and `crates/vibe-editor/src/session/picture/lineage.rs` (criterion 1, the lineage of an entity). Criterion 6: `req_editor_149_the_courtyard_has_markers_only_where_nothing_draws` in `crates/vibe-editor/tests/viewport_tools/markers.rs` opens `demo/project/Content/Scenes/Courtyard.vscene`, checks the complete Viewport markers list in the default and the Top view, and checks that none sits on an entity whose subtree has a `Mesh` or a `Sprite`. Criteria 4 and 5 in 2D: `req_editor_149_a_collider_of_2d_has_the_marker_of_one_of_3d` in the same file, with a wall and a character of 2D and the 2D shape of a cube. Criterion 7: `req_editor_071_a_click_selects_the_nearest_mesh_or_marker` and `req_editor_157_a_marker_on_the_gizmo_does_not_take_its_click`.

## Notes

The kinds of the Hierarchy gained a reflection probe and a sound (REQ-EDITOR-110), so that their markers have icons of their own. A rigid body, which the engine registers without describing its fields, made the Hierarchy and the markers take a collider for a component of the game; the kind now counts every component that the engine registers as the engine's.

**Physics in 2D (issue #902).** The 2D shape of something that draws had a marker, because the rule looked for `Collider` only ([ADR-0116](../../decisions/ADR-0116-the-2d-character-and-one-way-colliders-in-scenes-and-the-editor.md)).
