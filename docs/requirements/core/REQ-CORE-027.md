# REQ-CORE-027: A game in the editor's Viewport says with each frame the view of its camera and where the watched entities are, where all its entities are on request, and stops a body whose place an edit sets

| Field | Value |
|---|---|
| ID | REQ-CORE-027 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #951; ADR-0130 |
| Crates | `vibe-engine`, `vibe-renderer`, `vibe-scene` |

## Requirement

A game made with `Game` that plays in the editor's Viewport SHALL send with each `ToEditor::Frame` the `CameraView` of the camera that drew the frame and the drawn world matrices, with those of their parents, of the entities that the last `ToGame::Watch` named; SHALL answer `ToGame::AskPlaces` with the drawn world matrix of every entity of its scenes that has a sprite, or a mesh that is seen (REQ-RND-157); and SHALL set to zero the velocity of a dynamic body whose position, rotation or scale an edit of the scene sets. The editor SHALL refuse a game of version 5 of the channel.

## Rationale

The editor draws its gizmo, the outline of the selection and picking over the game's picture (REQ-EDITOR-273). It needs that picture's camera, and the places where the game draws the entities, which physics and the game's systems move away from the scene. A body that a drag holds in place would gather the speed of gravity between the frames of the drag, shake, and fall with it when let go (ADR-0130, "Measurements").

## Acceptance criteria

1. The view of a frame is that of the camera that drew it, in pixels of the frame. Use the editor's camera while the editor gives one (REQ-CORE-031), otherwise the game's active camera. Without either it is none.
2. The places are the world matrices that the frame drew, between two steps of physics for a body; the parent's is the identity for an entity without a parent; an id that the world does not have is left out.
3. `ToGame::Watch` replaces the list; an empty list ends it.
4. `ToEditor::Places` answers at once, from the frame drawn last, sorted by id.
5. A dynamic body that edits hold at one place for half a second has a speed of less than one step of gravity, and stays there.
6. `CHANNEL_VERSION` is 8 or later, and a hello of version 7 is refused with a message that says to build the game.

## Verification

Unit tests `req_core_027_*` in `crates/vibe-engine/src/editor_channel/sight_tests.rs`, with a `Game` and the loop's `Player`: the places of a fallen crate and of its child (2), the view of the camera and none without one (1), the watch and the answer to `AskPlaces` (3, 4), the messages as lines of JSON and the refusal of version 5 (6), a body held by edits (5), and a game that draws for the editor on the GPU and sends the view with each frame (1, 2).
