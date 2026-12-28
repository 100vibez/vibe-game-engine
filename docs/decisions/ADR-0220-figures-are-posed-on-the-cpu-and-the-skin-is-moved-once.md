# ADR-0220: Figures are posed on the CPU, and their skin is moved once by a compute shader

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-28 |
| Serves | [REQ-ASSET-043](../requirements/assets/REQ-ASSET-043.md), issues #1634 and #1275 |
| Rests on | — |

## Context

Three games need figures: 24 fighters in view of one player who walk, aim and hold things (#1594), the hands and a pursuer of the horror game (#1588), and a driver who leans and steers (#1590). The engine read a model as meshes at fixed places. It dropped names, parents, skins and animations, and a vertex could not move against its object.

The design with its numbers is on [#1634](https://github.com/100vibez/vibe-game-engine/issues/1634). The maintainer accepted it on 28 December 2026 with its recommendations.

## Options considered

Where the skin is moved:

1. **Once for each frame in a compute shader**, into a buffer that every pass draws as a mesh. The work is done once, and no drawing shader changes except for motion. It takes 60 bytes a vertex for each figure: 22 MB for 24 figures of 15,000 vertices.
2. **In each vertex shader.** No extra memory. Eight or more shaders get a second form, and the same work is done in the depth, the shadows, the surface and the motion.
3. **On the CPU.** It works everywhere. It is too slow for 24 figures, and all vertices are sent in every frame.

How joints are mixed: matrices (linear blending), or dual quaternions (Kavan et al. 2007). Matrices pinch a wrist that is twisted far, which extra joints in the model cure. Dual quaternions bulge at bent joints and cannot scale.

## Decision

- **The skin is moved once, in a compute shader**, with matrices. Up to four joints move a vertex.
- **The pose is made on the CPU, in layers:** a base of one or more clips mixed by weights, a second clip for a part of the body, and a turn for the aim. A game sets them; there is no graph at first.
- **A model keeps one list of nodes**, with names, parents and places at rest. A joint of a skin, a place for a thing in the hand and the lid of a chest are all nodes. The list of placed meshes, which the engine draws today, is computed from it and not kept beside it.
- **The reader writes a clip as evenly spread poses**, 30 for a second. A game reads one simple form and never the keys and curves of a source format. The spacing is changed a little so that the last pose is the last one of the file, because a walk that repeats must close.
- **The pose is never a rule.** Walls, hits and sight use the capsule and the shapes of the game.
- **All fighters of the shooter share one skeleton**, for the demo. Clips find their joints by name. Moving clips to another skeleton is not built.
- **Fingers and faces may stand still** on the lowest preset.

The order: first a grey figure of rigid parts, which needs no skin and no new shader; then the skin; then the layers for a part of the body and for the aim.

## Consequences

- A pack that was built before has to be built again: the form of a model has version 2.
- Code that made a `Model` by hand names a node by `ModelNode::of_mesh`, and code that read the placed meshes calls `Model::placed_meshes`.
- An animation that is broken now refuses the model, where it was ignored before.
- A step in an animation can come up to 1/30 s late.
- Movement faster than 30 poses a second, such as a blow, loses its finest detail.

## Evidence

`crates/vibe-assets/src/gltf_loader/`, `crates/vibe-assets/src/model/`; L. Kavan, S. Collins, J. Žára, C. O'Sullivan, *Skinning with Dual Quaternions*, I3D 2007.
