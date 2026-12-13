# ADR-0002: The editor's interface is built on egui

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Serves | No requirement yet. Issue #57 tracks the work; the editor requirements are written under #45 and #47 |

## Context

The editor draws its interface with `vibe-ui`, a toolkit written for this project: about 17,000 lines, with its own layout, text and wgpu pipeline. A review on 2026-12-03 found that its foundations are incomplete:

- an event goes to one widget and does not travel to its parents;
- there are no layers, so menus and popups are drawn in a second pass by the editor;
- there is no focus model, no clipboard, no text input for languages that need an input method, and no accessibility tree;
- docking, scrolling and images are half finished.

The editor carries the cost. `EditorApp` owns the window, the GPU and all state in one struct, so nothing in the editor can run without a window, and no test drives the interface. About 16,000 of the editor's 26,000 lines either draw with `vibe-ui` or depend on that struct.

The question is whether to finish `vibe-ui` or to replace it, and with what.

## Options considered

### 1. Finish `vibe-ui`

- No new dependency, full control.
- Everything on the list above has to be designed and written, then maintained. None of it is specific to a game engine. Accessibility and text input alone are large.
- A test harness that finds widgets by name needs the accessibility tree first.

### 2. egui

Immediate mode. Renders through `egui-wgpu` into a render pass that the application owns, and takes input from `winit` through `egui-winit`.

- Docking (`egui_tiles`, `egui_dock`), menus, popups, focus, clipboard, text input and an AccessKit tree exist.
- `egui_kittest` runs an interface without a window, finds widgets by accessible name, clicks and types, and compares pictures with stored snapshots.
- egui 0.38 needs wgpu 30. Each egui release follows the wgpu release of its time, so the engine's wgpu version and the egui version move together from now on.
- The look is egui's. It can be themed, not redesigned.

### 3. iced

- Its last release (0.14, December 2025) is built on wgpu 27. It cannot share a device with an engine on wgpu 28 or later.

### 4. gpui

- It owns the window, the event loop and the renderer (its own, not wgpu). The engine's viewport would have to be copied into it every frame. It replaces the application, not the toolkit.

## What the spike measured

Issue #58, branch `spike/58-egui-editor`. The branch is not merged.

**The engine on wgpu 30.** 41 files changed, about 100 of the changes applied by script from the compiler's own suggestions. All tests passed. One defect passed every test: a surface could no longer be created, because wgpu 30 needs the display handle. It showed only when a program opened a window. The upgrade is its own issue, #60.

**An editor shell on egui.** Menu bar, four docked panes with `egui_tiles`, a hierarchy that selects, an inspector that deletes, undo from the menu, and the editor's own grid and entity renderers drawing into a texture shown in the viewport pane. 650 lines, of which 210 are the window and the frame loop.

**No duplicate versions.** egui 0.38, `egui_tiles` 0.19 and `egui_kittest` 0.38 resolve to the same wgpu 30 and winit 0.30 as the engine. They add 84 packages to `Cargo.lock`.

**What the editor keeps.** The spike includes these editor files unchanged, and they compile without `vibe-ui` and without `EditorApp`: commands and undo history (2,200 lines), open scenes and the scene manager (1,010), grid (510), entity renderer (547), orbit camera and viewport (306). Their 57 unit tests pass there. Picking, gizmos and thumbnails (4,470 lines) do not use `vibe-ui` either; the spike did not include them.

**Tests without a window.** Three interaction tests (select a row in the hierarchy; create from the menu, then undo; delete from the inspector) and one picture snapshot of the whole shell run in 0.3 seconds. A fifth test renders the viewport on a device without a surface and reads the picture back.

**The same tests in CI.** All five pass on Mesa's software driver, in about a second each for the two that use the GPU. The snapshot picture was produced on an NVIDIA card and still matched within the default tolerance.

**One check failed: licences.** egui's bundled fonts (`epaint_default_fonts`) are under OFL-1.1 and the Ubuntu Font Licence 1.0, which `deny.toml` does not allow. Advisories, bans and sources passed.

## Decision

The editor's interface is rebuilt on egui, with `egui_tiles` for docking and `egui_kittest` for tests. `vibe-ui` is removed when nothing uses it.

Three rules come with the decision:

1. **Editor state and logic do not know about the window or the GPU.** The shell is a value that draws into an `egui::Ui`; a separate, thin layer owns the window, the surface and the frame loop. This is what makes the tests above possible, and it does not depend on egui.
2. **Every editor requirement names the test that verifies it**, at the lowest level that can: logic without an interface, interface without a window, picture snapshot, or viewport read back.
3. **At least one test opens a window and presents a frame**, where the platform allows it. The surface defect above is the reason.

## Consequences

- The engine's wgpu version is tied to egui's release cycle. A wgpu upgrade waits for the egui release that supports it; so far that has been a matter of weeks. Changed by [ADR-0015](ADR-0015-editor-egui-painter.md) on 2026-12-11: the editor draws egui with a painter of its own, so a wgpu upgrade no longer waits for egui.
- About 16,000 lines of editor interface code are rewritten, panel by panel. The spike suggests the result is several times smaller, but it built four simple panes, not the asset browser or the console.
- `vibe-engine` uses `vibe-ui` to draw the text of its debug overlay. That needs a replacement before `vibe-ui` can be removed.
- Issue #49 (requirements for `vibe-ui`) is closed as not planned. The editor requirements (#45, #47) describe behaviour and do not name the toolkit.
- The documentation changes with the pull requests that change the code: `docs/systems/ui.md`, `docs/getting-started/specs.md`, the editor pages, `CLAUDE.md` and `devlog/process/sdlc.md`.
- Snapshot pictures are stored in the repository. One picture matched across two drivers in the spike; if that stops holding, pictures are produced by the driver that CI uses.
- The licence check needs one of two changes before egui can enter `develop`: allow OFL-1.1 and Ubuntu-font-1.0 in `deny.toml` (both permit redistribution with the software), or turn off egui's bundled fonts and ship a font whose licence is already allowed. The first is a change to a quality gate and is decided by the maintainer. Done with the first (#78): `deny.toml` allows both licences for `epaint_default_fonts` only.

## Not decided here

- **Interface inside games.** Games need a retained interface that artists can lay out and that is saved in scenes. egui is not that. Whether part of `vibe-ui` survives for this purpose is a separate decision; until then the engine offers no in-game interface beyond the debug overlay. Decided in [ADR-0029](ADR-0029-game-ui.md): menus of the engine's own, a component drawn by the renderer; laying them out in the editor is still open.
- **`egui_tiles` or `egui_dock`.** The spike used `egui_tiles`. `egui_dock` has close buttons on tabs and built-in scrolling; `egui_tiles` has grids and freer layouts. The issue that builds the real shell chooses. Chosen: the editor uses `egui_tiles` (#94).
