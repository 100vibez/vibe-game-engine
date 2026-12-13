# ADR-0030: A collider names a model, and the engine cooks its shape on a thread

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-PHYS-025 to REQ-PHYS-028. Issue #582, item G6 of the demo game plan |

## Context

The levels of the demo game are made of glTF models, and their colliders have to follow the models. `ColliderShape::TriMesh` and `ColliderShape::ConvexHull` hold their points in the component, so a scene would have to copy the points of each model into its file.

`vibe-physics` knows nothing of assets; `vibe-engine` loads models on threads into the store `Assets<GltfScene>` (ADR-0013, REQ-ASSET-009). Cooking a large triangle mesh for the physics library (the tree of boxes over the triangles, the joined vertices) takes about 130 ms for 320 000 triangles, too long for a frame.

How others do it:

- **Unity.** A `MeshCollider` component names a mesh (`sharedMesh`) and has a `convex` switch. A mesh that is not convex works on static colliders and kinematic bodies only; a convex one has at most 255 triangles. `cookingOptions` choose the cleaning, the welding of vertices and the speed of the cooking. A mesh is cooked when it is given to the collider, on the main thread; `Physics.BakeMesh` cooks it beforehand on any thread, from a job.
- **Godot.** `Mesh.create_trimesh_shape()` gives a `ConcavePolygonShape3D`, for static bodies, and `Mesh.create_convex_shape(clean, simplify)` a `ConvexPolygonShape3D`. The editor does this from the Mesh menu, and also makes several convex shapes (convex decomposition); the import makes them from names such as `-col`. The points are saved in the scene, as a resource.
- **Unreal.** The collision is part of the static mesh asset: simple collision (boxes, spheres, capsules, convex parts, made by hand or by convex decomposition) and complex collision (the triangles of one level of detail, or another mesh). "Use complex collision as simple" lets the triangles be the shape of a body that does not move. Collision is cooked in the editor and shipped cooked.

## Options considered

### How a scene names the shape

1. **Two more variants of `ColliderShape`**, `ModelTriMesh` and `ModelConvexHull`, with the model and the mesh. The rest of `Collider` (sensor, friction, density) works as for any shape, the editor's list of shapes offers them, and physics keeps one path for every collider.
2. **A component of its own**, `MeshCollider`, as in Unity. It would repeat the fields of `Collider`, and an entity could have both.
3. **Points in the scene**, made by the editor from the model, as in Godot. `TriMesh` and `ConvexHull` do this already. The file grows with each model, and the points go out of date when the model changes.
4. **Collision in the model asset**, as in Unreal. It needs settings beside each model file, and a step that cooks them before the game runs; neither exists.

### Where the cooked shape is

1. **In the component, not written to a scene.** The engine gives the cooked shape to the `ModelShape` of the `Collider`; physics sees the change of the component and makes the collider, as for any change. A shape that was cooked for another model, mesh or kind counts as not cooked. A copy of the component shares the shape.
2. **In a resource of physics, by entity.** Physics would need a system that watches the resource, besides the components.

### When the shape is cooked

1. **On a thread of the engine**, when the model is loaded, once for each model, mesh and kind.
2. **In the frame, within a budget of time.** Cooking one mesh cannot be cut into parts, so a large mesh would still take a whole frame.

### What the body does before the shape is there

1. **It waits**, disabled in the library, at its place, and joins when the collider is made.
2. **It moves without a collider.** A dynamic body without a collider has no mass and touches nothing, and would be somewhere else, perhaps under the floor, when its collider comes.

## Decision

Option 1 in each case.

- **`ColliderShape::ModelTriMesh(ModelShape)`** is the triangles, for bodies that do not move, and **`ColliderShape::ModelConvexHull(ModelShape)`** the convex hull, for bodies that move. `ModelShape` has `model`, a path or `None` for the model that the `Mesh` of the entity draws, and `mesh`, a `MeshOfModel` (a place in the file or a name) or `None` for every mesh that the model places. In a scene: `{"ModelTriMesh": {"model": null, "mesh": null}}`. `Collider::model_trimesh()` and `Collider::model_convex_hull()` make the usual cases.
- **`CookedShape`** in `vibe-physics` cooks triangles or a convex hull, so the types of the library stay in that crate. The triangles are cooked with joined vertices, without triangles that have no area or are there twice, and with contacts at inner edges that push along the surface, from either side.
- **`vibe-engine`** derives `ColliderAssets` from a collider that names its own file, so the file is loaded and counted as a use like any model (REQ-ASSET-010). In the phase `Derive`, after the loading, `make_model_colliders` gives the store's data of a loaded model, without a copy, to the thread `vibe-colliders`, and gives each waiting collider its cooked shape. The cooked shapes are kept by model, mesh and kind while the model is loaded. `ModelColliders` counts the colliders that wait and the shapes being cooked.
- **Physics** makes no collider for a shape that waits, and disables the body of the entity; it enables it when the collider is made, when the shape fails, or when the `Collider` is removed. The scale of the entity is applied when the collider is made, as for every shape.
- **A failure** gives no collider and a body as usual. A model file that failed is logged by the loader, once for the file; a missing mesh, a mesh without triangles or an entity without a model gets one warning for each change of its collider.

## Consequences

- A level can use its models as colliders with one line in the scene, and the editor adds them from its list of shapes.
- A body does not wait for the collider of another entity. A game starts the simulation of a level when `AssetQueue::is_idle` and `ModelColliders::is_idle`, or keeps `PhysicsConfig::paused` until then.
- The model that only a collider names is loaded whole, with its pictures, because the store of models has no lighter kind.
- Physics still does some work in proportion to the size of the mesh on the thread of the frame: the copy of a shape whose scale is not 1, and the mass of the shape (REQ-PHYS-028 measures it).

## Not decided here

- **Convex decomposition** (several convex parts for a concave body that moves). The library has it (V-HACD); it would be a third variant, and it is slow enough to need the same thread.
- **Levels of detail of a mesh**, and a separate collision mesh found by its name in the file (Unreal's `UCX_`, Godot's `-col`).
- **Options of cooking per collider**, as Unity's `cookingOptions`.
- **Cooking before the game runs**, into the pack of assets, as Unreal does.
- **Meshes that are animated or skinned**, and the primitive meshes of the engine.
