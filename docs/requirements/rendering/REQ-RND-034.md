# REQ-RND-034: A game can turn vertical sync off

| Field | Value |
|---|---|
| ID | REQ-RND-034 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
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
| 1 to 3 | Unit tests named `req_rnd_034_*` in `vibe-renderer` of the choice of the present mode from the value of `vsync` and the list of modes that a surface offers |
| 4 | A unit test or review of `RenderContext::resize` |
| 5 | A unit test of `Game::into_app` that reads `WindowConfig` from the app |
| 6 | By hand, on a machine with a window; the result is written in the pull request |

No test exists yet.

## Notes

A change of `vsync` while the game runs is not part of this requirement: the value is read when the window's surface is created. The headless renderer has no surface, and the value does not apply to it.
