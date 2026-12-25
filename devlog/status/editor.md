# Visual Editor - Current Status

The editor is the `vibe-editor` crate: a native desktop application on `winit`, `wgpu` and egui ([ADR-0002](../../docs/decisions/ADR-0002-editor-ui-toolkit.md)). The move from `vibe-ui` to egui was tracked in issue #57, which is closed.

**Status (2026-12-16):** the interface is complete on egui and every feature has automated tests. The viewport draws the scene with the engine's renderer (`SceneRenderer`), as a game does, and has a 2D mode for each scene ([ADR-0080](../../docs/decisions/ADR-0080-the-2d-mode-of-the-viewport.md), [ADR-0110](../../docs/decisions/ADR-0110-the-2d-mode-is-a-view-of-the-user.md)). The Inspector adds and edits the components that the game of a project describes in `Components.vtypes` ([ADR-0028](../../docs/decisions/ADR-0028-game-types-in-the-editor.md), #573). Play starts the program of the game that the project file names on the open scene ([ADR-0033](../../docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md), #608) and shows the game in the Viewport ([ADR-0076](../../docs/decisions/ADR-0076-play-in-the-viewport.md)). During Play the scene stays editable, and each edit reaches the running game ([ADR-0115](../../docs/decisions/ADR-0115-changes-to-a-scene-reach-the-running-game.md), #920 to #926). The editor builds the game in the background when its code changes ([ADR-0114](../../docs/decisions/ADR-0114-the-build-in-the-background.md), #862).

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
| Window, panes that dock, saved layout, layout presets; a dark title bar | REQ-EDITOR-002, 005, 037, 038, 066, 245 |
| Theme: tokens, Inter in three weights, Phosphor icons, widget states, tabs of the panes; drop-downs, check boxes, dialogs and text fields of the theme | 090 to 094, 210 to 212, 254 |
| Welcome window, recent projects, a new project from a template | 200 to 203 (035 superseded) |
| Play and Build from both new project templates | [REQ-EDITOR-275](../../docs/requirements/editor/REQ-EDITOR-275.md), [ADR-0139](../../docs/decisions/ADR-0139-a-game-program-for-new-projects.md) |
| Play without a project or a game program says why at Play, in the Viewport tab and in the Console (#1093) | [REQ-EDITOR-277](../../docs/requirements/editor/REQ-EDITOR-277.md) |
| Viewport with the engine's picture, grid, outline and markers; camera, picking, context menu | 003, 004, 024, 028, 053, 068 to 071, 170, 180, 221, 240 |
| Local position and rotation of 3D colliders, with a wire over the scene view | [REQ-EDITOR-280](../../docs/requirements/editor/REQ-EDITOR-280.md) (Implemented; remaining checks in its Verification) |
| Gizmos: move, rotate, scale; several entities; world and local axes | 025 to 027, 049, 062, 063 |
| Model drops and Shift Move on mesh surfaces, with optional alignment (ADR-0149, #674) | 279 |
| Controls over the viewport, snapping, the flying camera, the axis gizmo, orthographic views, view modes, statistics | 140 to 146 |
| Unlit and Wireframe view modes (ADR-0146, #705) | 298 (Implemented), with REQ-RND-082 and REQ-RND-083 |
| Markers for entities that draw nothing, distance fading, Gizmos menu, stack badges and the Viewport markers list (manual display checks pending) | 147, 149, 157, 158, 286 |
| The 2D mode of the viewport (ADR-0080, ADR-0110) | 148 |
| Hierarchy: kinds and icons, search, hide and lock, drops between rows, keyboard | 006 to 010, 110 to 118 |
| Inspector: words, a property grid, sections, search, several entities, units, choices as words, the Mesh section | 011 to 015, 067, 072, 088, 120 to 126, 213, 215, 216 |
| Dragging a number at a rate that suits its size | 272 |
| Inspector and Environment aligned units, precision and colour entry in hex, bytes or linear values | 281, 283 |
| Components of the game, fields by their kind, entities, assets, tags; the kind, icon and colour of a component | 073 to 077, 214, 220 |
| The scan writes a path relative to the content folder in each new `.vmeta` (#821) | REQ-ASSET-016 |
| Assets pane: tiles and list, folder names, breadcrumbs, import, file inspection, recording playback and saved scene pictures | 016 to 020, 030, 064, 130 to 134, 222, 292 to 294, 297 |
| Environment pane: sky, sun, ambient light, fog and exposure of the scene (#994) | 270, 271, 288 |
| The sun of a level follows the sun in the picture of its sky (ADR-0144, #675) | 287 (Implemented) |
| Console | 021 to 023, 089 |
| Projects, scene files, dialogs, scene tabs | 031 to 034, 036, 039, 060, 160 to 162, 255 |
| Menus and shortcuts | 040 to 043, 050 |
| Copy, Paste and Duplicate of an entity with its children; Redo keeps the ids of created entities | 265, 266 |
| Play mode (keeps and restores the scene) | 044, 045 |
| Top bar: menus, play controls, project, Build, Settings; frame of play mode | 100 to 104 (029 superseded) |
| Play runs the program of the game; Stop ends it; its output in the Console; writing the component types | 078 to 081, 230 |
| Build makes a folder with the program, the packs and the project file; Run Build | 082, 083 |
| Progress of Play and Build: stage, Cargo's units, time, Cancel, start of the game, first error | 084 to 087 |
| The game in the Viewport, the input given to it and back; on macOS its frames as IOSurfaces (ADR-0076, ADR-0137) | 250 to 253, 256, 278 (input strip above the picture) |
| The gizmo, the outline and picking over the game in the Viewport, from the camera and places that the game sends (ADR-0130, #1009) | 273 (tools and picking use the displayed frame below the strip) |
| The build in the background when the game's code changes (ADR-0114) | 257 to 260 |
| Edits during Play reach the game: values, entities, the scene's settings, Restart Scene, changed content files, shaders from the sources; Stop keeps the edits (ADR-0115) | 261 to 264, 267 to 269 |
| Long work in the status bar, toasts and the bell; import, save and open as tasks (ADR-0070, ADR-0073) | 150 to 156, 190 to 194 |
| Import progress in bytes, and autosave off the interface thread (#782) | 284, 285 (Implemented) |
| A new scene starts with a sun, a sky, a camera exposed for them and a floor; New Empty Scene | 097, 098, 289 |
| Autosave to a separate file, recovery, interval | 046, 051, 052, 065 |
| Status bar and window title | 047, 048 |
| The project's render settings in the viewport, Project Settings with categories and search (ADR-0045) | 095, 096, 217, 218 |

Some of these requirements are `Implemented` and not yet `Verified`; `python3 scripts/requirements_index.py --check` prints the counts, and the requirements index of the book, which `scripts/requirements_index.py` generates, lists each one with its status.

## New Project timings (2026-12-19)

Measured with `req_editor_275_first_and_repeat_play` on an Apple M5, macOS 27.3, Rust and Cargo 1.100.1. Each row used a fresh project and target directory with dependencies already downloaded. Times are seconds. The background column describes the editor setting. With it on, the test waited for background work to finish before pressing Play. Each Play time ends when the editor receives and displays the first 640 × 360 game texture. Stop separates attempts. These are individual runs, not performance limits.

| Template | Background | Wait before Play | First Play | Second | Third |
|---|---|---:|---:|---:|---:|
| Empty | off | 0.00 | 44.63 | 1.50 | 1.52 |
| Sun and Sky | off | 0.00 | 34.01 | 1.59 | 1.52 |
| Empty | on | 35.63 | 1.53 | 1.49 | 1.47 |
| Sun and Sky | on | 35.86 | 1.66 | 1.55 | 1.52 |

Pressing Play while the first build is pending also worked for both templates. A first run can take longer if Cargo needs to download dependencies.

## Measures (2026-12-16)

| Measure | Value |
|---|---|
| Editor requirements | 190 files in `docs/requirements/editor/`, 3 of them `Superseded` (029, 035, 061) |
| Tests named after a requirement (`req_editor_NNN_*`) | 895 in the crate, and 6 in `vibe-engine` and `vibe-scene` |
| Functions marked `#[test]` in the crate | 1114 |
| Picture snapshots | 26 |

Every requirement names its tests. The check of #471 found criteria without a test, and #474 wrote them; the four bugs those tests found (#488 to #491) are fixed.

On Linux with Vulkan, Play shares images directly between the game and editor on the same GPU and driver when supported, with the file store as fallback (REQ-CORE-029, Linux criteria of REQ-EDITOR-291, [ADR-0169](../../docs/decisions/ADR-0169-frames-as-shared-vulkan-memory-on-linux.md)). The RTX measurements and physical test results are recorded there.

## Not done

| Item | Issue | Waits for |
|---|---|---|
| The game in the Viewport with shared textures on Windows (DirectX 12); there the frames go through a file | #861 | A Windows machine (#1373) |
| The values of the running game shown in the Inspector, with a command that keeps them in the scene | none on purpose | A study of its own (ADR-0115, option 6) |
| File operations in the Assets pane: rename and move with references kept, new folder, duplicate, delete to the system's trash, undo and redo | #1376, #1377, #1378, #1379, #1380 | #1377 to #1380 wait for #1376 (REQ-EDITOR-276, ADR-0142) |
| A material as a file of the project that entities share | #671 | |
| Editing and hearing materials of the world, `.vsound` and `.vmusic` | #983, #943 | |

The known limitations of each area are listed at the end of its page in `docs/editor/`.

## Known debts

- A model file is read twice: by the engine for the picture, and by the editor for the hit test. The editor's own viewport reads neither again when the file changes on disk; only the game in the Viewport is told of a changed file (REQ-EDITOR-269). Fonts, sprite sheets, the tiles of tile maps and `.vsurface` files are not read again by the game either (#1013).
- The length of functions is checked by `scripts/code_standards.py` in CI, against its baseline, although the workspace allows the clippy lint `too_many_lines` for normal builds.
- Line coverage of the crate, first measured on 2026-12-05: 91.6 % of 9225 lines. It is reported nightly and has no gate.

---

*Last updated: 2026-12-16.*
