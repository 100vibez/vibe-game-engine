# vibe-editor

The scene editor of the Vibe Game Engine: a desktop program for creating and editing scene files.

Its interface is drawn with [egui](https://github.com/emilk/egui). It has a viewport, a Hierarchy, an Inspector, an Assets pane and a Console, which can be arranged by dragging.

## Running

```bash
cargo run -p vibe-editor
```

## Documentation

The user guide is in [`docs/editor/`](../../docs/editor/overview.md):

- [Getting started](../../docs/editor/getting-started.md)
- [User interface](../../docs/editor/user-interface.md)
- [Keyboard shortcuts](../../docs/editor/keyboard-shortcuts.md)

What the editor has to do is stated by the requirements in [`docs/requirements/editor/`](../../docs/requirements/editor/).

## Structure

| Module | Holds |
|---|---|
| `session` | The state of the editor and its operations. No window, no GPU |
| `shell` | The interface, drawn with egui. Tested with `egui_kittest` |
| `window` | The window and the GPU device that host the shell |
| `commands` | The changes of a scene that can be undone |
| `scene` | The open scenes and their files |
| `gizmo` | The mathematics of the transform gizmos |

## License

MIT OR Apache-2.0
