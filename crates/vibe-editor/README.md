# vibe-editor

Use the Vibe editor to create projects, edit scenes, play a game and build it
for distribution. Start with the [editor guide](https://docs-next.vibe-engine.com/editor/getting-started).

## Run the editor

Run this command from the repository root.

```bash
cargo run -p vibe-editor
```

Open only projects you trust. By default, the editor can
[build and run project code](https://docs-next.vibe-engine.com/editor/projects-and-scenes#building-in-the-background)
before you press Play.

## Work on a scene

1. Select an entity in the Hierarchy and change its properties in the Inspector.
2. Use the Environment pane to adjust the sky, sun, ambient light, fog and exposure.
3. In a project with a game program, press **F5** to play. Follow the build in the
   Console.
4. In Viewport Play, press **Shift+F1** to return control to the editor. With
   the editor in control, press **Shift+F5** to stop.
5. Choose **File > Build** to make a standalone build.

See the [user interface](https://docs-next.vibe-engine.com/editor/user-interface)
and [keyboard shortcuts](https://docs-next.vibe-engine.com/editor/keyboard-shortcuts)
for more ways to work in the editor.

## License

MIT License - see LICENSE file in repository root.
