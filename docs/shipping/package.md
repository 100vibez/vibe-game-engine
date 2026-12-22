# Package and launch a game

## A game built entirely in code

For the [Quick Start scene](../getting-started/quick-start.md#a-scene-in-code) without external assets, run `cargo build --release` in the `my-game` directory. Run `./target/release/my-game` on macOS or Linux, or `.\target\release\my-game.exe` on Windows. These paths assume Cargo’s default output directory. Test the executable from an empty directory on the target platform. Cargo does not copy files opened by path, such as textures and sounds.

## An editor project

Use [Trail](../getting-started/first-project.md) for a small 2D or 3D build. The same procedure works with the [demo project](../getting-started/quick-start.md#the-demo-game) once its assets have been fetched and checked.

## Before building

> **Protect the last working package.** Build deletes both `Build/` and `.vibe/Building/` under the project before compiling. Move any output you need to keep outside the project. Cancellation or failure can leave no build.

1. Use a trusted project. Build invokes the game program to create its packs.
2. Save the active scene. Verify `startup.default_scene` in the `.vproject` file. Play uses the active scene, including unsaved edits. A package starts on the saved startup scene in the first content folder.
3. Confirm that the program opens the project passed to it and can find a project beside the executable. The [launcher example](../getting-started/first-project.md#connect-the-game) handles both paths.
4. Test with the target computer's [platform and graphics backend](../getting-started/specs.md#platforms) in mind. The following commands assume a Linux or macOS build for the same OS and CPU architecture as the test computer.

## Make the package

Stop Play. Choose **File > Build**. For a Cargo package, the editor builds the release program. It uses that program to encode the scenes with the game's own component types. Check the Console and wait for completion before using the output. Choose **File > Run Build** to check it locally.

Inspect `Trail/Build/`. The [build layout](../scenes/scene-driven-games.md#a-build-of-a-project) includes the program, a copy of the project descriptor that points to the built executable, configuration when present, and two indexed packs. Transfer the whole directory together.

The build looks for saved scenes throughout the content folders. Even an unused scene can break the build. The asset pack follows references in the scenes. Files referenced only by a string constructed in Rust may be absent. Test any content loaded later in the game. Keep source files, downloaded originals and version history separately.

## Check the standalone launch

From the repository root, copy the output to a new temporary directory. The subshell starts in a different working directory and supplies no project argument.

```bash
out=$(mktemp -d) && cp -R ../Trail/Build "$out/Trail" &&
  (cd "$out" && ./Trail/vibe-game)
```

For the older external launcher the program is `my-game`. For the demo use `demo/project/Build` as the source and `vibe-demo` as the program. A successful launch on the development machine can still depend on files outside the package.

1. Copy only the complete output directory to a second compatible desktop without the checkout, source assets or Cargo. Preserve the executable bit and relative paths. Provide any system libraries and graphics driver the build requires.
2. Launch the program from outside its directory, as above. The scene must match the saved cube or character from Trail. For the demo, verify that Courtyard opens with its models and textures. Check input, sound where used and any later scene transitions.
3. Record the engine commit, game commit, target, graphics backend and observed result. Test separately for each platform you intend to distribute. Include applicable licenses and asset credits with the distribution.

If a lookup fails, [diagnose the missing asset](../reference/troubleshooting.md#missing-assets) in the source project, rebuild and replace the whole test copy. For an engine change, follow [Upgrade a project](migrate.md).

If graphics startup fails, the game writes the reason to the log, prints advice to stderr and exits with status 1. An interactive desktop launch also shows the advice in a native dialog. On Linux, showing the dialog requires Zenity to be installed. Set `VIBE_NO_ERROR_DIALOG=1` in a launcher or test script to receive the error on stderr without opening a dialog.
