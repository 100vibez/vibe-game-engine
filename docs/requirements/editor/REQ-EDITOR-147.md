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

The individual marker of an entity that the engine draws nothing for (REQ-EDITOR-071, criterion 4, and REQ-EDITOR-149) SHALL be the icon of the entity's kind from the editor's icon font on a disc of the kind's colour, with a dark outline that keeps it visible on bright and on dark pictures, and a selected marker SHALL have a ring of the colour of the selection.

## Rationale

The markers were small hand-drawn shapes in white on a dark disc: a lamp, a camera and a diamond for everything else, so a sun, a lamp, a sky, a player and a trigger all looked alike or nearly. The things of a game, a door, a pressure plate, a pickup, an exit, then still had grey discs with the script icon (issue #794): their kinds now have colours of their own. The kinds have icons and colours in the theme (`docs/editor/design.md`); the markers use the Hierarchy's kinds, so an entity looks the same in both.

## Acceptance criteria

1. The kind of a marker, and its icon and colour, are those of the entity's row in the Hierarchy (REQ-EDITOR-110): a camera the video camera, a directional light the sun, a point light the light bulb, a spot light the flashlight, a sky the cloud and sun, a character the runner, a sensor the door, a game's component the icon and colour that the game names for it or the puzzle piece (REQ-EDITOR-220), a reflection probe the sphere, a source or listener of sound the speaker, a collider only the bounding box, any other the crosshair. Only the disc of an entity without a kind of its own is grey.
2. At full size and medium icons (REQ-EDITOR-157, REQ-EDITOR-158) the disc has a radius of 11 points in the colour of the kind, the icon is 14 points in its fill weight and `text.on-kind`, and a ring of 1.5 points of `bg.base` surrounds the disc.
3. A selected marker has a ring of 2 points of the selection colour (`#FFA028`) outside the disc.
4. The marker is under the pointer, for a click and for the context menu, within the painted disc and its rings. A stack uses the count badge and chooser of REQ-EDITOR-286.
5. The size and the opacity follow the distance and what hides the marker (REQ-EDITOR-157), and in play mode no marker is drawn (REQ-EDITOR-071).

## Verification

`req_editor_147_*` in `crates/vibe-editor/tests/viewport_tools/overlays.rs` draws the window with the editor's painter and finds the colour of each kind's disc and the ring of the selected one; the kinds are tested with the Hierarchy (REQ-EDITOR-110).
