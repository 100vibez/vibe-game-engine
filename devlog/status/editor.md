# Visual Editor - Current Status

The editor is the `vibe-editor` crate: a native desktop application on `winit`, `wgpu` and egui ([ADR-0002](../../docs/decisions/ADR-0002-editor-ui-toolkit.md)). The move from `vibe-ui` to egui was tracked in issue #57, which is closed.

**Status (2026-12-13):** the interface is complete on egui and every feature has automated tests. The viewport draws the scene with the engine's renderer (`SceneRenderer`), as a game does. The Inspector adds and edits the components that the game of a project describes in `Components.vtypes` ([ADR-0028](../../docs/decisions/ADR-0028-game-types-in-the-editor.md), #573). Play starts the program of the game that the project file names on the open scene ([ADR-0033](../../docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md), #608).

This file is a summary. What the editor does is stated by the requirements `REQ-EDITOR-*` in `docs/requirements/editor/`, and described for users in `docs/editor/`.

---

## Architecture

| Part | Where | What it holds |
|---|---|---|
| `EditorSession` | `src/session/` | State and operations: scenes, selection, undo, project, play mode, autosave, preferences. No window and no GPU |
| `EditorShell` | `src/shell/` | The egui interface: top bar, scene tabs, panes, dialogs, status bar. No GPU of its own |
| Window | `src/window/` | `winit` and `wgpu`; draws the shell, draws the viewport with the engine's renderer, and lends its GPU to the model pictures |

The session runs without a window (REQ-EDITOR-001), so the tests call it directly. The shell is tested with `egui_kittest`, which finds widgets through the accessibility tree and compares pictures with stored snapshots.

## What works

| Area | Requirements |
|---|---|
| Window, panes that dock, saved layout, layout presets | REQ-EDITOR-002, 005, 037, 038, 066 |
| Theme: tokens, Inter in three weights, Phosphor icons, widget states, tabs of the panes | 090 to 094 |
| Viewport with the engine's picture, grid, outline and markers; camera, picking, context menu | 003, 004, 024, 028, 053, 068 to 071 |
| Gizmos: move, rotate, scale; several entities; world and local axes | 025 to 027, 049, 062, 063 |
| Controls over the viewport, snapping, the flying camera, the axis gizmo, orthographic views, view modes, statistics, markers of kinds | 140 to 147 |
| Hierarchy | 006 to 010 |
| Inspector, with adding and removing components | 011 to 015, 067 |
| Components of the game, fields by their kind, entities, assets, tags | 073 to 077 |
| Assets pane, with pictures of images and models | 016 to 020, 030, 064 |
| Console | 021 to 023 |
| Projects, scene files, dialogs, scene tabs | 031 to 036, 039, 060 |
| Menus and shortcuts | 040 to 043, 050 |
| Play mode (keeps and restores the scene) | 044, 045 |
| Top bar: menus, play controls, project, Build, Settings; frame of play mode | 100 to 104 (029 superseded) |
| Play runs the program of the game; Stop ends it; its output in the Console; writing the component types | 078 to 081 |
| Progress of Play and Build: stage, Cargo's units, time, Cancel, start of the game, first error | 084 to 087 |
| A new scene starts with a sun, a sky and a camera exposed for them; New Empty Scene | 097, 098 |
| Autosave to a separate file, recovery, interval | 046, 051, 052, 065 |
| Status bar and window title | 047, 048 |
| The project's render settings in the viewport, Project Settings (ADR-0045) | 095, 096 |

## Measures (2026-12-13)

| Measure | Value |
|---|---|
| Editor requirements | 71: 70 `Verified`, 1 `Superseded` (061) |
| Tests named after a requirement (`req_editor_NNN_*`) | 367, and one in `vibe-engine` |
| Functions marked `#[test]` in the crate | 547 |
| Picture snapshots | 9 |

Every requirement names its tests. The check of #471 found criteria without a test, and #474 wrote them. Those tests found four bugs (#488, #489, #490, #491), so 014, 019, 051 and 053 were `Implemented` until they are fixed. All four are fixed, so 014, 019, 051 and 053 are `Verified` again. 048 is `Verified` since the window reports its title to a window trial (#494).

## Not done

| Item | Issue | Waits for |
|---|---|---|
| The window of the game shown inside the editor, and the values of the running game seen in it | none | A decision (ADR-0028, ADR-0033) |
| File operations in the Assets pane | none | |

The known limitations of each area are listed at the end of its page in `docs/editor/`.

## Known debts

- One file of the crate is longer than the limit of 500 lines: `src/grid.rs` (501). It is in the baseline of `scripts/code_standards.py` and may not grow.
- A model file is read twice: by the engine for the picture, and by the editor for the hit test. Neither reads it again when it changes on disk.
- The length of functions is checked by `scripts/code_standards.py` in CI, against its baseline, although the workspace allows the clippy lint `too_many_lines` for normal builds.
- Line coverage of the crate, first measured on 2026-12-05: 91.6 % of 9225 lines. It is reported nightly and has no gate.

---

*Last updated: 2026-12-13.*
