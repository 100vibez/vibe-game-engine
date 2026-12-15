# REQ-CORE-018: A game chooses the theme of its window's title bar

| Field | Value |
|---|---|
| ID | REQ-CORE-018 |
| Area | Core |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #852 (second user review); `docs/decisions/ADR-0099-the-theme-of-the-window.md` |
| Crates | `vibe-core`, `vibe-engine` |

## Requirement

The window of a game SHALL have the title bar and borders of the theme that the game chose: the system's, light, or dark.

## Rationale

With macOS in the light mode, the window of the demo had a white title bar over its dark picture. `WindowConfig` had no setting for the frame, so `vibe-core` asked for none and the system chose.

## Acceptance criteria

1. `WindowConfig` has a `theme`, `WindowTheme::System` by default, and `with_theme` sets it.
2. The window is asked for no theme for `System`, the light theme for `Light` and the dark theme for `Dark`, with the title, size and resizing of the config.
3. `Game::window_theme` sets the theme of the window that `Game::into_app` configures. Without it, the theme is `System`.
4. The demo asks for `Dark`.
5. On macOS in the light mode, the window of the demo has a dark title bar.

## Verification

| Criterion | Verification |
|---|---|
| 1, 2 | `test_window_config_default`, `req_core_018_the_window_is_asked_for_the_theme_of_the_config` in `crates/vibe-core/src/window.rs` |
| 3 | `req_core_018_a_game_chooses_the_theme_of_its_window` in `crates/vibe-engine/tests/window_config.rs` |
| 4 | `req_core_018_the_window_of_the_demo_has_a_dark_title_bar` in `demo/game/tests/start.rs` |
| 5 | By hand: a picture of the demo's window with macOS in the light mode |

## Notes

The window library sets the theme on macOS, on Windows and for the decorations that it draws on Wayland, and nowhere else. Criterion 5 needs a real window and a person, so the status is `Implemented`.
