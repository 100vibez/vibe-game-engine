# ADR-0099: A game chooses the theme of its window's frame, and the editor's frame is dark

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#867) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-CORE-018, REQ-EDITOR-245. Issue #852 |

## Context

Checked on `develop` at 80cdf49d:

- The editor opens its window in `crates/vibe-editor/src/window/gpu.rs` with `Window::default_attributes()`, a title and a size. The window library then draws the frame as the system is set.
- A game's window is opened by `vibe-core` (`crates/vibe-core/src/window_loop.rs`) from the resource `WindowConfig`: title, size, whether it can be resized, vertical sync. Nothing says how the frame looks.

With macOS in the light mode, both windows have a white title bar. The editor is dark, and so is the picture of the demo. The window library (0.30) has `WindowAttributes::with_theme(Option<Theme>)`: `None` follows the system, `Some(Theme::Light)` and `Some(Theme::Dark)` force one. On macOS it sets the appearance of the window, on Windows the dark mode of the title bar, and on Wayland the decorations that the library draws. Elsewhere it does nothing.

## Options considered

1. **The editor asks for a dark frame. `WindowConfig` gets a field `theme` with an enum of the engine's own, `WindowTheme` (`System`, `Light`, `Dark`). The default is `System`, and `Game::window_theme` sets it.** A game says what its picture needs. Games that set nothing keep today's frame.
2. **The same, with `Dark` as the default for games.** Most game pictures are dark, but a game with a light picture would get a dark frame it did not ask for. The default would also differ from every other window on the desktop.
3. **The same, with the window library's `Option<Theme>` in `WindowConfig`.** One type fewer, but a public type of the window library in the engine's API: an upgrade of the library would then change the engine's API too. `WindowConfig` has no type of the library so far.

## Decision

Option 1. The demo asks for `WindowTheme::Dark`, because its picture is dark.

## Consequences

- `WindowConfig` has one more public field. Code that builds it field by field adds `theme`. The examples in the documentation do.
- `Game` keeps its window settings in a `WindowConfig`. `Game::title`, `Game::window_size` and `Game::window_theme` change that config. A `WindowConfig` that the game gives with `Game::resource` still replaces all of them.
- On a system where the library cannot set the theme, the frame stays as the system draws it. The tests check what the window library is asked for, not the pixels of the frame.
