# REQ-EDITOR-103: Build in the top bar builds the game and shows its progress

| Field | Value |
|---|---|
| ID | REQ-EDITOR-103 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #664; `docs/editor/design.md`, "Top bar and play controls" |
| Crates | `vibe-editor` |

## Requirement

The top bar SHALL have a Build button that builds the project as File > Build does, is enabled when File > Build is, and shows the progress of the build while it runs.

## Rationale

Building was only an item of the File menu. A build is started often while a game is made, and its progress belongs where it was started.

## Acceptance criteria

1. The button shows the build icon and the word "Build"; its accessible name is "Build the game".
2. It is enabled exactly when File > Build is (REQ-EDITOR-082), and a click starts the same build. A disabled button says why in its tooltip: no project, a project that names no program, play mode, or a program of the game that runs.
3. While the build runs, the button shows a spinner in place of its icon and a bar of the progress under it, and its tooltip gives the stage and Cargo's units; a click shows the card of the build (REQ-EDITOR-084), also after the card was hidden.

## Verification

`req_editor_103_*` in `crates/vibe-editor/tests/top_bar.rs` checks criterion 2 with a project without a program, and starts a build with a small program as `crates/vibe-editor/tests/build_game.rs` does to check criteria 2 and 3. The look is judged by eye with screenshots of the real editor.
