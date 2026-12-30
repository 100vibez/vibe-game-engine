# REQ-PHYS-025: A collider takes its shape from the triangles or the convex hull of a model

| Field | Value |
|---|---|
| ID | REQ-PHYS-025 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #582; item G6 of `devlog/roadmap/demo-game.md`; [ADR-0030](../../decisions/ADR-0030-colliders-from-models.md) |
| Crates | `vibe-physics`, `vibe-engine`, `vibe-editor` |

## Requirement

A `Collider` SHALL be able to take its shape from the meshes of a model: as the triangles of the meshes (`ColliderShape::ModelTriMesh`) or as their convex hull (`ColliderShape::ModelConvexHull`). The model SHALL be the one that the `Mesh` of the entity draws, or a model file that the shape names; the meshes SHALL be every mesh that the model places, or one mesh named by its place in the file or by its name. Each mesh SHALL be where the model places it, as it is drawn.

## Rationale

The levels of the demo game are built from glTF models: walls, floors, stairs, rocks. A triangle collider listed its points in the scene file (`ColliderShape::TriMesh`), and so did a convex hull. Nothing made a collider from a model, so the colliders of a level had to be boxes put by hand, or points copied out of the model, which go out of date when the model changes.

## Acceptance criteria

1. A ball of radius 0.5 dropped from 2 m onto a static floor made from the triangles of a flat model (8 x 8 squares, scaled to 10 m) rests with its centre 0.5 m ± 0.02 above the surface, at the place where it was dropped (± 0.02 m).
2. A dynamic crate made from the convex hull of a box model (half-extents 1, 0.25 and 0.5), dropped tilted onto the ground, comes to rest on a face: after 10 s one of its axes is vertical (the cosine of the angle above 0.999), its centre is at the height of the half-extent on that axis ± 0.02 m, and its speed is under 0.01 m/s.
3. Rays straight down hit the surface of the model and nothing else: on a model of two squares at the heights 0 and 1, a ray over each square hits at its height ± 1e-4, and rays past or beside the model miss. On the convex hull of a pyramid (base 2 m, height 2 m), a ray hits its slanted side at the height that the side has there ± 1e-3, not the top of its box.
4. With a mesh named by its place (`1`) or by its name (`"Pillar"`), the collider has that mesh only, where the node of the file puts it; without a mesh, it has every mesh that the model places. A mesh that no node places is at the origin of the model.
5. A collider can name a model file of its own, on an entity that draws another mesh. The entity then has `ColliderAssets` with the handle of the file.
6. A scene names the shapes as `{"ModelTriMesh": {"model": ..., "mesh": ...}}` and `{"ModelConvexHull": {...}}`, where `model` is a path or `null` and `mesh` a number, a text or `null`. A field that is left out is `null`. Spawning such a scene gives no warning, and the colliders are made. The editor offers both shapes in the list of shapes of a `Collider`, writes them in this form, shows the model and the mesh, and keeps the model and the mesh when the kind changes.
7. Triangles that a game makes in code (`ColliderShape::TriMesh`) are cooked as those of a model. A box of 0.5 m without friction of its own, sliding at 10 m/s for two seconds over a level square of 256 by 256 cells of 1 m, two triangles a cell, rises or falls by less than 1 mm, along the rows and at 17, 45 and 80 degrees from them, and has at the end the speed that it has on one box, ± 2 %. Speed and height do not say how far it went: at 7 m/s it goes as far as on one box, ± 1 %, in its first second and in the two after, from four starts and headings. At 7.5 m/s and more the library sweeps such a box in each step and holds it at the next triangle, so it covers less ground than its speed says, over triangles of every kind: that is issue #1738 and not promised here. The same ground with a scale that differs between its axes, and its triangles made so that the scale brings them level, gives the same slide.
8. An upright square of such triangles stops a ball of 0.25 m that comes at 4 m/s, from its front and from its back.
9. A game that makes triangles anew while it runs can have them built as they are given (`ColliderShape::TriMeshAsGiven`), without the cooking of criterion 7: a ball of 0.25 m that falls on them comes to rest on them, within 10 mm. A body that slides over them can catch on their edges: that is what the caller gives up for the quicker making. The cooked shape is the one that `TriMesh` names, so it is what a game gets that does not choose.
10. Triangles of which the cooking leaves none give no collider, and a warning in the log, and triangles that are put in their place later give one. The triangles of an entity are cooked once: an entity that is turned off and on again, or that gets a body, keeps the shape that it had.

## Verification

Tests in `crates/vibe-engine/tests/model_colliders.rs`, with glTF models made in the test: `req_phys_025_a_ball_lands_on_a_floor_made_from_a_model` (criterion 1), `req_phys_025_a_crate_rests_on_a_face_of_its_hull` (2), `req_phys_025_rays_hit_the_surface_of_the_model` (3), `req_phys_025_one_mesh_is_chosen_by_index_or_name` (4), `req_phys_025_a_collider_names_a_model_file_of_its_own` (5) and `req_phys_025_a_scene_names_the_shapes_made_from_models` (6, the scene). `req_phys_025_the_editor_offers_the_shapes_made_from_models` in `crates/vibe-editor/tests/inspector_physics.rs` checks criterion 6 in the editor. Criteria 7 and 8: `req_phys_025_a_box_slides_over_level_triangles_made_in_code_without_a_hop` and `req_phys_025_triangles_made_in_code_stop_a_body_from_either_side` in `crates/vibe-physics/tests/mesh_slide.rs`; criterion 9: `req_phys_025_triangles_as_given_hold_a_body_and_are_not_cooked` there; the way that the box goes: `req_phys_025_a_box_goes_as_far_over_triangles_as_over_one_box`, and at 10 m/s `req_phys_025_a_fast_box_goes_as_far_over_triangles_as_over_one_box`, which fails and is ignored until issue #1738 is cured; the scale: `req_phys_025_triangles_slide_the_same_under_a_scale`; criterion 10: `req_phys_025_triangles_that_leave_no_face_give_no_collider` and `req_phys_025_triangles_are_cooked_once_for_an_entity`. That a scene stored before `TriMeshAsGiven` reads back the same: `crates/vibe-engine/tests/stored_colliders.rs`.

## Notes

The triangles are cooked with these options of the library: vertices at the same place are joined, triangles that then have a vertex twice and triangles that are there twice are dropped, and a contact at an edge between two triangles of the surface pushes along the surface, from either side. So a body slides over a floor of many triangles without bumping at their edges, and a wall stops a body from either side.

Triangles made in code got these options with issue #1709. Until then they were built as they were given, and a body that slid over them hopped at their edges and stopped: the box of criterion 7 rose by 169 mm along the rows and lost all its speed. They are cooked in the frame in which the collider is made, not on a thread as those of a model are ([REQ-PHYS-028](REQ-PHYS-028.md)), and the options cost time there: the frame that makes 450 triangles takes 0.62 ms where it takes 0.17 ms for the same triangles as given, that of 20 000 takes 56 ms for 9 ms, and that of 320 000 takes 2.0 s for 0.18 s (Intel i7-9700K, `cargo test` profile, the best of five, the same to 1% in three runs). A ground of that size belongs in many meshes of some hundred triangles each, or in a model. Who pays, and when: the frame in which the collider is made, and each frame in which its triangles or its scale change (20 000 triangles under a new scale: 56 ms), because the shape is then cooked again. The cooked triangles are kept for the entity: turning it on again takes 0.07 ms for 20 000 triangles, and giving it a body 0.4 ms. A cast that a game makes with such a shape builds it anew in each call, as it is given and without the cooking: 8 ms for 20 000 triangles. A step in which none of that happens takes the same with both kinds, 0.013 ms. A game that loads its ground once pays at loading. A game that makes ground anew while it runs would pay in play each time, so it has the choice of criterion 9: `TriMeshAsGiven` costs what the triangles cost before, and bodies can catch on its edges as before.

A triangle shape is for bodies that do not move. On a dynamic body it has a mass, but two triangle shapes do not touch each other; use the convex hull for a body that moves.

Left out, as in [ADR-0030](../../decisions/ADR-0030-colliders-from-models.md): convex decomposition (several convex parts for a concave body that moves), the levels of detail of a mesh, a collision mesh found by its name in the file, options of cooking per collider, meshes that are animated or skinned, and the primitive meshes of the engine (a `Box` or a `Sphere` collider fits them already).
