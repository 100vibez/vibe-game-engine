# REQ-RND-034: A game can turn vertical sync off

| Field | Value |
|---|---|
| ID | REQ-RND-034 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #51; `RenderContext::new` in `crates/vibe-renderer/src/context.rs` |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-core` |

## Requirement

When `WindowConfig::vsync` is false, the window's surface SHALL present frames without waiting for the display's vertical blank, if the surface offers a way to do so; when it is true, the surface SHALL wait for it.

## Rationale

`WindowConfig::vsync` is documented as "Whether to enable vertical sync (limits frame rate to display refresh rate)", but nothing reads it. `RenderContext::new` always configures the surface with `PresentMode::AutoVsync`, so the frame rate cannot exceed the refresh rate of the display. `docs/architecture/overview.md` says so: "`WindowConfig::vsync` is not read. The renderer always asks for vertical sync."

`Game::into_app` also inserts a `WindowConfig` with `vsync: true` of its own, after the resources that the game gave, so a game started with `Game` cannot set the value at all.

## Acceptance criteria

1. With `vsync` true, the surface uses the present mode `Fifo`, which every surface offers.
2. With `vsync` false and a surface that offers `Immediate` or `Mailbox`, the surface uses one of the two.
3. With `vsync` false and a surface that offers neither, the surface uses `Fifo`, and a warning that names the present modes it offers is written once.
4. The present mode chosen at the start is kept when the surface is configured again, for example after the window is resized.
5. A game started with `Game` can run with `vsync` false.
6. With `vsync` false, on a display of 60 Hz that offers `Immediate` or `Mailbox`, an example whose frame takes clearly less than 16 ms runs at more than 60 frames per second.

## Verification

| Criterion | How |
|---|---|
| 1 to 3 | Unit tests named `req_rnd_034_*` in `crates/vibe-renderer/src/context/present_mode.rs` of the choice of the present mode from the value of `vsync` and the list of modes that a surface offers. `RenderContext::set_vsync` makes the choice and writes the warning; the renderer of `vibe-engine` calls it once, when it creates the surface |
| 4 | Review of `RenderContext::resize`: it changes only the size in `surface_config`, which holds the chosen mode. Configuring the surface again after `Outdated` or `Lost` goes through `resize` |
| 5 | Tests named `req_rnd_034_*` in `crates/vibe-engine/tests/window_config.rs` that read `WindowConfig` from the app of `Game::into_app` |
| 6 | By hand, in pull request #363: `simple-scene` in a release build, on an NVIDIA RTX 2080 Super with Vulkan and a display of 60 Hz, a window of 1280×720, about 8 s each. With `vsync` true the present mode was `Fifo`, at 60.0 frames per second. With `vsync` false it was `Immediate`, at about 3,500 to 3,700 frames per second |

## Notes

A change of `vsync` while the game runs is not part of this requirement: the value is read when the window's surface is created. A program can call `RenderContext::set_vsync` on the context of its `RenderState` at any time, as the key V of `examples/sponza-viewer` does. The headless renderer has no surface, and the value does not apply to it.

Accepted by the maintainer on 2026-12-12 (#471).
