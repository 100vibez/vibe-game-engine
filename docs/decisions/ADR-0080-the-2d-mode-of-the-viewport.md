# ADR-0080: The 2D mode of a scene is kept in its file, and a sprite is hit anywhere in its rectangle

| Field | Value |
|---|---|
| Status | Proposed. Where the mode is kept (option A) is replaced by [ADR-0110](ADR-0110-the-2d-mode-is-a-view-of-the-user.md) |
| Date | 2026-12-15 |
| Serves | [ADR-0014](ADR-0014-2d-games.md), decision 8; issue #631; [REQ-EDITOR-148](../requirements/editor/REQ-EDITOR-148.md) |

## Context

Decision 8 of ADR-0014 gives the viewport a 2D mode: an orthographic camera that looks along -Z and is moved and zoomed in the plane, a grid in the plane of X and Y, a gizmo for X, Y, the angle and the 2D scale, and picking against the rectangles of sprites. "The mode is a setting of each scene in the editor." Two questions are left open:

1. **Where the mode of a scene is kept.**
2. **Whether a click on a transparent pixel of a sprite hits the sprite.** "The rectangles of sprites" can be read as the whole rectangle, or as the pixels that the picture shows.

What exists: a scene file has `metadata`, a map of JSON values that the engine stores and does not read (`docs/scenes/scene-format.md`), and that the binary form of a scene for a game does not carry (REQ-SCENE-026). The editor keeps what the user hid and locked in the viewport with the open scene and does not save it (ADR-0053). The project's `.vibe/Saved` folder holds the list of open scenes of one user, not kept in version control. All scenes share one camera of the viewport.

## Question 1: where the mode is kept

| | Kept in | Shared with the team | A switch marks the scene as changed | A new scene of a 2D template starts in 2D |
|---|---|---|---|---|
| A | `metadata` of the scene file, `"editor_view": "2d"` | yes, through version control | yes | yes, the template carries it |
| B | A file per user in `.vibe/Saved`, by the path of the scene | no | no | only with a rule of its own |
| C | Nowhere: worked out from the scene, for example 2D when its active camera is orthographic and looks along -Z | yes | no | yes, if the template has such a camera |
| D | The project's settings: one mode for all scenes | yes | no; the project changes | yes, for all |

- **A** needs no change of the scene format and nothing reaches a game: the engine does not read `metadata`, and the binary scene drops it. A level made in 2D opens in 2D for everyone who opens it. Switching is a change of the file, which a save writes and a diff shows as one line; a scene that stays in 3D has no line. It is not a step of undo, because it is a view, as hiding is (ADR-0053).
- **B** keeps the files clean, but a fresh clone opens every 2D level in 3D, from the side, until each user switches it once.
- **C** stores nothing, but guesses: an isometric 3D game also has an orthographic camera, and a 2D scene without a camera has nothing to go by. The user could not choose.
- **D** is wrong for example 6 of ADR-0014, a game that mixes 2D and 3D scenes, and decision 8 asks for a setting of each scene.

## Question 2: what of a sprite a click hits

| | Hit | Cost |
|---|---|---|
| R | The whole rectangle of the sprite: its part of the picture (`rect`, or the whole picture), its pixels per unit and anchor, at the place, turn, scale and mirror of its entity | The size of the picture, read from the head of its file |
| P | The pixels of that rectangle whose alpha is above a limit | The pixels of every picture in the memory of the editor as well as on the GPU, or a picture of entity ids drawn by the GPU and read back |

- **R** is what decision 8 names, is the shape that the mark of the selection draws, and is the same for a sprite whose picture is not loaded yet. A small sprite or a thin one, such as a line of a few pixels with space around it in its cell, is easy to hit. Its fault: a click on the transparent corner of a tree selects the tree, not what shows through behind it.
- **P** selects what the user sees, but costs memory for each picture, or a pass of ids on the GPU, which the viewport does not have for meshes either (meshes are hit by their triangles on the CPU, `crates/vibe-editor/src/shapes.rs`). A sprite with soft edges would be hit only in its middle, and a sprite with a hole, such as a ring, not in the hole.

## Decision

**A and R.**

- The mode of a scene is the value `"2d"` of the key `editor_view` in the `metadata` of its file; without the key the scene is seen in 3D. The button **2D** in the controls of the viewport, beside the view mode, switches it for the active scene. The switch marks the scene as changed, is not a step of undo, and is refused in play mode.
- The viewport has a camera for 3D scenes and a camera for 2D scenes; each stays as it was while the other is used, as all scenes shared one camera before. A scene that opens in 2D shows the plane around its active camera, as high as the camera's orthographic view.
- A sprite is hit anywhere in its rectangle, also where its picture is transparent. Of sprites that overlap, the one drawn in front is hit: the nearest along the view by the place of its entity, and of two at the same depth the later entity, as the sprite pass orders them.
- P can follow when a game needs it: the hit test is one function (`SpriteRect`), and a test of the alpha would be added there, with the pixels of the picture read once, as the shapes of model files are.

## Consequences

- A scene file of a 2D level has one more line. A game that loads it is not changed.
- Two users can disagree on the mode of a shared scene only through version control, as on any change of it.
- A click on a transparent part of a sprite selects that sprite. The Hierarchy, and the lock of REQ-EDITOR-114, select what is behind it.
- The camera of the 2D mode stands 20 units in front of its distance, as every orthographic view of the editor (REQ-EDITOR-144, criterion 4), so a sprite more than about 20 units in front of the plane Z = 0 is cut off when zoomed in. It can stand farther back when the cascades of the sun's shadows follow an orthographic view (#706).
- Whether the text form of a transform accepts a single angle in place of a quaternion (ADR-0014, decision 7) is not decided here: the scene format does not change.
