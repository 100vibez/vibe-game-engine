# ADR-0015: The editor draws egui with a painter of its own, on the engine's wgpu

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Serves | No requirement. Issue #417; it unblocks the upgrade to wgpu 31 (#399). It changes one consequence of [ADR-0002](ADR-0002-editor-ui-toolkit.md) |

## Context

The editor's interface is built on egui ([ADR-0002](ADR-0002-editor-ui-toolkit.md)). Until this record, `egui_wgpu::Renderer` drew it: in the window (`crates/vibe-editor/src/window/gpu.rs`) and for the picture snapshots of the tests, through the `wgpu` feature of `egui_kittest`. The viewport pane shows the engine's picture through a wgpu texture that the editor renders and registers with that renderer (`window/viewport_target.rs`). So `egui-wgpu` and the engine have to use the same `wgpu` crate, and ADR-0002 accepted that "the engine's wgpu version and the egui version move together".

How long that has taken:

| wgpu | Released | First `egui-wgpu` on it |
|---|---|---|
| 28 | 2025-12-18 | none: egui went from 27 to 29 |
| 29 | 2026-03-19 | 0.34.0, 2026-03-26 (7 days) |
| 30 | 2026-07-01 | 0.36.0, 2026-08-05 (5 weeks) |
| 31 | 2026-12-04 | not yet (emilk/egui#9018 open); #399 waits |

The rest of egui does not touch the GPU. `egui` lays out the interface and gives each frame as a list of meshes with clip rectangles, and a list of texture changes. `egui-winit` turns window events into egui's input. Only `egui-wgpu` uploads and draws.

## Options considered

### 1. Wait for `egui-wgpu`

- Nothing to write or maintain.
- Every wgpu upgrade of the engine waits for an egui release, from a week to never (wgpu 28). The renderer cannot use a new wgpu feature or fix until then.

### 2. Fork `egui-wgpu` when an upgrade needs it

- Unblocks an upgrade on the day it is needed: the fork changes its `wgpu` version and its API calls.
- The fork is the whole crate (about 3,700 lines with window setup, screenshots and paint callbacks), most of which the editor does not use. It has to be kept in step with egui's own changes, or dropped again when egui catches up, at every upgrade.
- A fork is a `[patch]` in the root `Cargo.toml`, shared by every crate of the workspace.

### 3. Replace egui

- Does not remove the link. Any toolkit that draws with wgpu on the engine's device has to be on the engine's wgpu version. iced, Slint and `imgui-wgpu` all do, and most follow wgpu later than egui does.
- A toolkit that does not draw with wgpu has to receive the engine's picture by a copy every frame (ADR-0002 rejected gpui for this reason).
- The editor's interface (ADR-0002, #57 and the panes since) is rewritten again.

### 4. A painter of our own

- Keeps `egui` and `egui-winit`. Replaces only `egui-wgpu`, with a small module in `vibe-editor` that draws egui's output with the workspace's `wgpu`.
- The drawing part of `egui-wgpu` 0.38 is about 1,300 lines of Rust and a 200-line shader (MIT OR Apache-2.0). The editor needs a subset: one surface, meshes only, no paint callbacks, no multisampling, no depth buffer.
- `egui_kittest` accepts a renderer of our own (`TestRenderer`, `HarnessBuilder::renderer`), so the picture snapshots are drawn by the same painter as the window.

## Decision

Option 4. The maintainer chose it on 2026-12-11 over a fork of `egui-wgpu` and over replacing egui (#417).

- `crates/vibe-editor/src/window/egui_painter/` draws egui's meshes with their clip rectangles, applies egui's texture changes (whole pictures, parts of pictures, removal) and shows textures of the editor's own, registered from a wgpu `TextureView` (the viewport).
- Its colour handling is that of `egui-wgpu` 0.38: the same shader, the same blend state, gamma output on a target that is not sRGB and linear output on one that is, dithering in the window, filtering in the shader for the snapshots. The stored snapshots did not change. While the painter was written, a test drew each of the 9 snapshots with both `egui-wgpu` and the painter on the same device, for four targets (`Rgba8Unorm` as in the snapshots, `Bgra8Unorm` with the window's options, and `Rgba8UnormSrgb` with both): no pixel differed.
- It does not draw paint callbacks or `Primitive::Clear`. The editor uses neither (no `egui_wgpu::Callback`, no embedded views); the painter logs a warning and skips them.
- The module is adapted from `renderer.rs` and `egui.wgsl` of `egui-wgpu` 0.38.0, under the MIT licence. The copyright notice and the licence text are at the top of `egui_painter/mod.rs`, and each adapted file names its source.
- The snapshot tests draw through `tests/support/painter.rs`, a `TestRenderer` with the painter. `egui_kittest` is used without its `wgpu` feature, and `egui-wgpu` is not in `Cargo.lock`.

## Consequences

- The engine's wgpu version no longer waits for egui. This replaces the first consequence of ADR-0002. [ADR-0016](ADR-0016-wgpu-types-stay-in-the-workspace.md) makes this a rule for every dependency: none from outside the workspace takes the engine's wgpu types.
- The project maintains the painter: about 930 lines of Rust and a 160-line shader, with 140 lines of unit tests and a 210-line renderer for the snapshot tests. Every wgpu upgrade changes it in the same pull request as the renderer, and the snapshot tests check that it still draws the same pixels.
- A fix or a feature of `egui-wgpu` reaches the editor only when someone carries it over. Paint callbacks, multisampling and a depth buffer are not there; a pane that needs one of them adds it to the painter.
- The egui version is still upgraded as a whole (`egui`, `egui-winit`, `egui_tiles`, `egui_kittest`), and a new egui can change the meshes or the texture changes that the painter receives.
- winit stays linked: `egui-winit` 0.38 and the engine both use winit 0.30. A winit upgrade still waits for an `egui-winit` release. winit releases are rare; this is not in the scope of this record.

## Not decided here

- **Moving the painter out of the editor.** Games do not draw egui; the debug overlay uses `vibe-text`. If a game or a tool ever needs egui, the painter can become a crate of its own then.
- **winit.** If `egui-winit` ever holds back a winit upgrade, the same choice comes back for input.
