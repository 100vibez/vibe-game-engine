# ADR-0171: Report graphics startup failure outside the game loop

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-22 |
| Serves | [REQ-CORE-032](../requirements/core/REQ-CORE-032.md), issue #1269 |

## Context

The draw system runs every frame. It can wait for the first drawable window or Viewport target, but repeating a request for a missing graphics adapter keeps an empty window alive. In wgpu-core 31.0.1, `Instance::request_adapters` collects compatible adapters before applying the power preference. High performance sorts that list and an empty list yields `NotFound`. Asking again with no preference would search the same candidates (`src/instance.rs`, lines 488–604).

## Decision

Latch a final error and ask the loop to end through REQ-CORE-024. After the loop returns, print the player message to stderr. A standalone interactive game also shows a native error dialog on the main thread on macOS, then exits with status 1. The game keeps its backend diagnostic in the log. The editor already receives output and exit status from its game process.

Use the editor's existing version and default features of `rfd` as a direct desktop dependency of `vibe-engine`. This avoids implementing three native interfaces. A dialog drawn by the game needs the failed renderer. Terminal output alone misses people launching a game from the desktop.

Skip the dialog for tests, CI, an editor child, an SSH session, captured stderr, or when `VIBE_NO_ERROR_DIALOG` is set. Linux also requires a display. For this message rfd 0.18 uses Zenity directly. A missing helper leaves the stderr message available. Limit the game's wait for the helper to 30 seconds.

## Scope

This decision covers startup. Surface recovery and loss of a running device have separate lifecycles.
