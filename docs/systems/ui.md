# User Interface

The engine has no toolkit for user interfaces in games. What exists today:

| Part | Where | Page |
|---|---|---|
| The editor's interface | `vibe-editor`, drawn with egui and docked with `egui_tiles` | [ADR-0002](../decisions/ADR-0002-editor-ui-toolkit.md), [Editor](../editor/user-interface.md) |
| Text: fonts, layout, drawing on the screen | `vibe-text` and the `text` module of `vibe-renderer` | [Text](text.md) |
| Text of a game on the screen | `TextOnScreen`, a component | [Text](text.md#text-on-the-screen) |
| Text of a game in the world | `TextInWorld`, a component | [Text](text.md#text-in-the-world) |
| The debug overlay of games | `vibe-engine`, `DebugOverlay` | [Text](text.md#debug-overlay) |

egui is used by the editor only. Games do not depend on it, and a game cannot draw egui widgets.

An interface inside games, laid out by artists and saved in scenes, is not decided yet ([ADR-0002](../decisions/ADR-0002-editor-ui-toolkit.md#not-decided-here)). Until then a game can show text at a place on the screen and in the world, which does not react to input.

The widget toolkit that the editor used before egui, `vibe-ui`, was removed from the workspace (issue #77).
