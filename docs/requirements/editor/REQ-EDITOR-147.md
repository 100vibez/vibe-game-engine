# REQ-EDITOR-147: The marker of an entity without a mesh is the icon of its kind on a disc of the kind's colour

| Field | Value |
|---|---|
| ID | REQ-EDITOR-147 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Design language" and "Viewport" |
| Crates | `vibe-editor` |

## Requirement

The marker of an entity that the engine draws nothing for (REQ-EDITOR-071, criterion 4) SHALL be the icon of the entity's kind from the editor's icon font on a disc of the kind's colour, with a dark outline that keeps it visible on bright and on dark pictures, and a selected marker SHALL have a ring of the colour of the selection.

## Rationale

The markers were small hand-drawn shapes in white on a dark disc: a lamp, a camera and a diamond for everything else, so a sun, a lamp, a sky, a player and a trigger all looked alike or nearly. The kinds have icons and colours in the theme (`docs/editor/design.md`); the markers use them, as the Hierarchy does.

## Acceptance criteria

1. The kind and its icon: a directional light the sun, a point light the light bulb, a spot light the flashlight, a camera the video camera, a sky the cloud and sun, a sound source the speaker, a character the runner, a door the door, an entity with a collider only the bounding box, any other the crosshair.
2. The disc has a radius of 11 points in the colour of the kind (`kind.light`, `kind.camera`, `kind.sky`, `kind.sound`, `kind.character`, and `kind.other` for the rest), the icon is 14 points in `text.on-kind`, and a ring of 1.5 points of `bg.base` surrounds the disc.
3. A selected marker has a ring of 2 points of the selection colour (`#FFA028`) outside the disc.
4. The marker is under the pointer, for a click and for the context menu, within the disc and its ring.
5. The size does not follow the distance, and in play mode no marker is drawn (REQ-EDITOR-071).

## Verification

`req_editor_147_*` in `crates/vibe-editor/tests/viewport_tools/overlays.rs` draws the window with the editor's painter and finds the colour of each kind's disc and the ring of the selected one; a unit test in `crates/vibe-editor/src/session/picture.rs` checks the kind of each component.
