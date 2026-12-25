# Troubleshooting

Start with the exact command, working directory and revision that failed. In the editor look for the first error in the Console. For a program that initialises a logger such as the demo, run `RUST_LOG=info cargo run --locked -p vibe-demo` from the repository root to collect messages in the terminal.

## The program will not start

- **Build error on Linux.** Check [prerequisites](../getting-started/quick-start.md#what-you-need) and the first missing system library. Resolve dependency errors in the game package as well as the engine checkout. A separate Cargo workspace resolves its own lockfile.
- **No window or graphics adapter.** Check the display session, driver and [platform table](../getting-started/specs.md#platforms). From the repository root try `cargo run --locked -p simple-scene`. Without a display, `cargo check --locked -p simple-scene` can isolate a compile failure.
- **The log says `No graphics adapter that the engine can draw with was found` or `WGPU_BACKEND=... names no graphics API that the engine draws with`.** The engine draws with Vulkan, DirectX 12 and Metal, not with OpenGL. Install a driver of one of them, or remove a `WGPU_BACKEND` that names another API. See [graphics APIs](../getting-started/specs.md#graphics-apis).
- **Play launches nothing.** Check the project's `[game]` section. Its package must exist in the manifest the editor finds. After editing the descriptor outside the editor, reopen the project. See [Connect the game](../getting-started/first-project.md#connect-the-game).
- **Input goes to the wrong window.** During Viewport Play, use Shift+F1 by default to switch input between game and editor. Check [Play settings](../editor/projects-and-scenes.md#play-pause-and-stop) if the game uses its own window.

## The first build of a new project

The editor needs the [development tools](../getting-started/quick-start.md#what-you-need) and access to Cargo dependencies. Check the Console for compilation progress. To see the first error directly, run this from the folder containing the new `.vproject` file.

```bash
cargo run --manifest-path Source/Cargo.toml -- --check-scene .
```

The generated launcher runs one update without opening a window. An empty list is correct for **Empty**. For **Sun and Sky**, look for Camera, Floor, Sky and Sun. If Cargo cannot find `vibe-engine`, check the local path in `Source/Cargo.toml`, especially after moving a checkout. If creation itself reports a missing engine workspace, restore the matching sources or rebuild the editor from the new checkout.

## Playing but nothing moves

If the Viewport tab says **No project open** or **No game program**, the editor entered Play mode and locked the scene without starting a program. The Console warning starts with `No game is running` and gives the reason and the steps. Hover over **Play** for the same steps.

1. Press **Shift+F5** to stop. If **Build** remains grey, hover over it to see why.
2. Without a project, open or create one with a game program. For a project without `[game]`, close the editor and save your scenes when asked. Do not use Save Project first: it writes the editor's copy of the project file. In a text editor, [connect the game program](../getting-started/first-project.md#connect-the-game) in the `.vproject` file. Check the package name and the relative path to its Cargo manifest.
3. Reopen the project and run Play. Check the Console for compilation errors. A working launcher draws your scene. To make it respond to input, [register a gameplay plugin](../getting-started/first-project.md#give-the-scene-a-game-loop).

If the game starts but the keys move the editor camera, return input to the game using the viewport input indicator or **Shift+F1**.

## Missing assets

Use [Trail](../getting-started/first-project.md) to distinguish three path conventions.

| What names the file | Example | Where to look |
|---|---|---|
| Startup scene in the descriptor | `Scenes/Main.vscene` | Under the first content folder, typically `Trail/Content/` |
| Sprite picture inside that scene | `Content/hero.png` | Relative to the project root, `Trail/` |
| A standalone `Game::scene` path without a project | `examples/game-from-scene/assets/main.vscene` | Relative to the program's working directory for this example |

1. Check spelling and case on disk. A `Content/Content/` prefix usually means the wrong base directory. Verify the referenced image, model or sound opens, including any external files named by the model. For the demo, repeat the [content check](../getting-started/quick-start.md#the-demo-game).
2. In the editor, refresh Assets and confirm the expected file. Save the scene and launch the source project directly. A successful thumbnail alone cannot prove the saved scene references the right path.
3. If Build reports a missing reference, locate the scene and entity named in the error. Correct the path in that source scene and rebuild. Check other saved scenes in the content folders too.
4. If only the package fails, verify that both pack files and their matching indexes are present. Check whether a saved scene actually names the asset. A packed lookup does not fall back to loose content. Rebuild and transfer the [complete package](../shipping/package.md#check-the-standalone-launch).

## The game opens on the wrong scene

Play uses the active scene. A standalone game uses the project's saved start scene. Check the descriptor, the scene camera, and whether the program selected a project from a command-line argument or beside its executable. Inspect `InitialSceneError` when startup loading fails. See [Scene-driven games](../scenes/scene-driven-games.md#a-game-on-a-project).

If a minimal example still fails, report the relevant revisions, platform, feature flags, command, first error and smallest reproducible scene. Remove machine-specific paths and private content before posting a [project issue](https://github.com/100vibez/vibe-game-engine/issues).
