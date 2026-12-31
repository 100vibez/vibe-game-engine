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

## Verification

Tests in `crates/vibe-engine/tests/model_colliders.rs`, with glTF models made in the test: `req_phys_025_a_ball_lands_on_a_floor_made_from_a_model` (criterion 1), `req_phys_025_a_crate_rests_on_a_face_of_its_hull` (2), `req_phys_025_rays_hit_the_surface_of_the_model` (3), `req_phys_025_one_mesh_is_chosen_by_index_or_name` (4), `req_phys_025_a_collider_names_a_model_file_of_its_own` (5) and `req_phys_025_a_scene_names_the_shapes_made_from_models` (6, the scene). `req_phys_025_the_editor_offers_the_shapes_made_from_models` in `crates/vibe-editor/tests/inspector_physics.rs` checks criterion 6 in the editor.

## Notes

The triangles are cooked with these options of the library: vertices at the same place are joined, triangles without area and triangles that are there twice are dropped, and a contact at an edge between two triangles of the surface pushes along the surface, from either side. So a body slides over a floor of many triangles without bumping at their edges, and a wall of one layer stops a body from either side. A closed mesh pushes only outward ([REQ-PHYS-049](REQ-PHYS-049.md)).

A triangle shape is for bodies that do not move. On a dynamic body it has a mass, but two triangle shapes do not touch each other; use the convex hull for a body that moves.

Left out, as in [ADR-0030](../../decisions/ADR-0030-colliders-from-models.md): convex decomposition (several convex parts for a concave body that moves), the levels of detail of a mesh, a collision mesh found by its name in the file, options of cooking per collider, meshes that are animated or skinned, and the primitive meshes of the engine (a `Box` or a `Sphere` collider fits them already).
