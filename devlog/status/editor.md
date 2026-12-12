# Visual Editor - Current Status

The editor is the `vibe-editor` crate: a native desktop application on `winit`, `wgpu` and egui ([ADR-0002](../../docs/decisions/ADR-0002-editor-ui-toolkit.md)). The move from `vibe-ui` to egui was tracked in issue #57, which is closed.

**Status (2026-12-09):** the interface is complete on egui and every feature has automated tests. The viewport still draws with the editor's own small renderer, not the engine renderer.

This file is a summary. What the editor does is stated by the requirements `REQ-EDITOR-*` in `docs/requirements/editor/`, and described for users in `docs/editor/`.

---

## Architecture

| Part | Where | What it holds |
|---|---|---|
| `EditorSession` | `src/session/` | State and operations: scenes, selection, undo, project, play mode, autosave, preferences. No window and no GPU |
| `EditorShell` | `src/shell/` | The egui interface: menus, scene tabs, panes, dialogs, status bar. No GPU of its own |
| Window | `src/window/` | `winit` and `wgpu`; draws the shell and lends its GPU to the viewport and the model pictures |

The session runs without a window (REQ-EDITOR-001), so the tests call it directly. The shell is tested with `egui_kittest`, which finds widgets through the accessibility tree and compares pictures with stored snapshots.

## What works

| Area | Requirements |
|---|---|
| Window, panes that dock, saved layout, layout presets | REQ-EDITOR-002, 005, 037, 038, 066 |
| Viewport, camera, picking, context menu | 003, 004, 024, 028, 053, 061 |
| Gizmos: move, rotate, scale; several entities; world and local axes | 025 to 027, 049, 062, 063 |
| Hierarchy | 006 to 010 |
| Inspector, with adding and removing components | 011 to 015, 067 |
| Assets pane, with pictures of images and models | 016 to 020, 030, 064 |
| Console | 021 to 023 |
| Projects, scene files, dialogs, scene tabs | 031 to 036, 039, 060 |
| Menus and shortcuts | 040 to 043, 050 |
| Play mode (keeps and restores the scene; runs nothing) | 029, 044, 045 |
| Autosave to a separate file, recovery, interval | 046, 051, 052, 065 |
| Status bar and window title | 047, 048 |

## Measures (2026-12-12)

| Measure | Value |
|---|---|
| Editor requirements | 66: 59 `Verified`, 3 `Implemented` (014, 019, 048), 2 `Accepted` (069, 070), 2 `Proposed` (068, 071) |
| Tests named after a requirement (`req_editor_NNN_*`) | 311 |
| Functions marked `#[test]` in the crate | 489 |
| Picture snapshots | 9 |

Every requirement names its tests. The check of #471 found criteria without a test, and #474 wrote them. Those tests found four bugs (#488, #489, #490, #491), so 014, 019, 051 and 053 were `Implemented` until they are fixed. #488 and #489 are fixed, so 051 and 053 are `Verified` again; 048 needs a change of code before a test can see the title (#494).

## Not done

| Item | Issue | Waits for |
|---|---|---|
| The engine renderer in the viewport: meshes, materials, lights; more than 256 entities (REQ-EDITOR-068 to 071). Children are drawn at their world transform since #443 | #321 | #86 |
| Fixes for the bugs that the tests of #474 found, and the window title for a test | #490, #491, #494 | |
| Play mode that runs the scene | none | the engine renderer in the viewport |
| File operations in the Assets pane | none | |

The known limitations of each area are listed at the end of its page in `docs/editor/`.

## Known debts

- Two files of the crate are longer than the limit of 500 lines: `src/entity_renderer.rs` (516) and `src/grid.rs` (501). Both are in the baseline of `scripts/code_standards.py` and may not grow.
- The length of functions is checked by `scripts/code_standards.py` in CI, against its baseline, although the workspace allows the clippy lint `too_many_lines` for normal builds.
- Line coverage of the crate, first measured on 2026-12-05: 91.6 % of 9225 lines. It is reported nightly and has no gate.

---

*Last updated: 2026-12-12.*
