# ADR-0045: The render settings of a game are a file of its project, which the game and the editor's viewport both draw with

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#701) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-052, REQ-RND-053, REQ-EDITOR-095, REQ-EDITOR-096. Issue #681 |

## Context

The editor's viewport and the game draw the same scene with different render settings. Checked on `develop` at 042c05b9:

- A game chooses its settings in code, with `Game::render_pipeline_config(RenderConfig)`. Without the call it gets `RenderConfig::default()`: no shadows, light from the sky only, no ambient occlusion, no smoothing.
- The demo calls it with `vibe_demo::render_config()` (`demo/game/src/lib.rs`): shadows of the sun and of lamps at the high tier, light that bounces in probes, ambient occlusion and reflections at the medium tier, contact shadows, bloom and temporal smoothing.
- The editor cannot run the code of the game, so its viewport draws with `viewport_config()` (`crates/vibe-editor/src/window/scene_picture.rs`): the default with the shadows of the sun and of lamps (issue #658). The faces in the shade of the courtyard are lit by the sky alone, the same everywhere, and look flat; in the game the probes and the occlusion give them form.
- The viewport draws one picture after each change and then stops (REQ-EDITOR-005). The probes measure for up to 400 frames before they rest (`ROUNDS * probes / PROBES_PER_FRAME`, `crates/vibe-renderer/src/gi/grid.rs`), and temporal smoothing mixes up to 32 frames (`MAX_FRAMES`, `temporal.wgsl`). One picture of them is noisy and dark. That is why `viewport_config()` leaves them out, and a unit test fails when it gets an effect that needs several frames.
- A project has a folder of configuration, `Config/` by default (`[paths] config_root` of the project file), which a build copies (ADR-0034). The demo keeps its key bindings in `Config/Bindings.json` there, which the game reads over its defaults.
- ADR-0010 made one model of settings: `RenderConfig`, with one slot for each job of the frame and the settings of each version in it. A slot can also hold a version of the game (`Occlusion::Custom`), and `added` holds the game's own features. Both are code.

## Options considered

### 1. Where the settings live

1. **A file `Config/Rendering.json`** in the folder of configuration, beside `Bindings.json`. The game reads it when it starts on a project, the editor reads and writes it, a build copies it with the folder.
2. **A section `[rendering]` of the project file.** One file less. The project file is read by `vibe-assets`, which knows nothing of the renderer, and written by the editor from its descriptor, which would have to keep a section that it does not understand or learn the renderer's types.
3. **A setting of each scene**, as the sky and the sun are. Quality is a choice of the game, not of a level; every new scene would start without it.

### 2. What the file holds

1. **A choice for each slot**, in words: a quality tier (`Off`, `Low`, `Medium`, `High`, `Ultra`) for shadows, ambient occlusion and reflections, a version (`SkyOnly`, `Probes`; `Off`, `Fast`, `Temporal`; `Fixed`, `Adapting`) where there is no tier, and on or off for contact shadows, bloom and transparent objects. The engine turns it into a `RenderConfig` with the ready sets of each tier, as the demo does in code. The file is short and stays valid when the settings of a version change; a field that is left out takes the engine's default.
2. **The whole `RenderConfig` in serde form.** Every number of every version is in the file, about eighty, and the file breaks whenever a version gets a new setting. A version of the game and the game's features cannot be written into a file anyway. The Project Settings would show eighty fields or hide most of them.

Option 1 is a second description of the same frame, which ADR-0010 wanted to avoid. It is not a second model: the passes read only `RenderConfig`, and the choices are a way to write one down, as a quality menu of a game is.

### 3. How a game that sets them in code keeps working

1. **The file over the code.** When the project has the file, each slot that it describes replaces the one of `Game::render_pipeline_config`. What it cannot describe stays as the code set it: the game's features (`added`), the debug settings and the output (scale, depth format, exposure in stops). Without the file nothing changes. Whatever the order of the builder's calls, the file is applied when the app is made.
2. **The code over the file.** The editor's Project Settings would have no effect in a game that calls `render_pipeline_config`, as the demo does, and the user would not know why.
3. **Only the fields that the file names** replace those of the code. The editor writes every field, so it changes nothing for a file of the editor, and the editor still could not know the code's values of the others.

### 4. How the viewport draws temporal effects

1. **It goes on drawing until the picture has settled.** The renderer that the editor draws with (`SceneRenderer`) says whether the next picture can differ from the last one only by the work of its effects: the probes still measure, smoothing has mixed fewer than 32 pictures since the last change, or adapting exposure has had less than the time it needs. The viewport then asks for another frame at once. When the picture has settled, the editor stops drawing again, so an editor that is left alone uses no GPU.
2. **It draws the settled picture at once**, with many frames in one go after each change. A change would block the editor for hundreds of frames.
3. **It leaves out what needs several frames**, as today. The picture is not the game's.

### 5. While the camera moves

1. **The same settings.** Smoothing follows the motion as it does in a game, and the probes measure again when their grid follows the camera, as in a game.
2. **A cheaper set while the camera moves**, the full one when it stops. The picture would jump at each stop.

Measured on the M5 with the courtyard of the demo, the camera moving in every frame, the time of a whole frame by the clock with the picture read back: 11.8 ms (median; 13.3 ms at most) with the settings of the demo at 1914 × 1000 pixels, the size of the viewport in a window of 1512 × 900 points, against 5.4 ms with the viewport's settings of before. The game at 2560 × 1440 takes 21.3 ms in the same measure. The full settings stay interactive in the viewport.

## Decision

Option 1 for each.

- **`Config/Rendering.json`.** `vibe_engine::renderer::RenderChoices` is the content, with `serde`; `RenderChoices::config()` gives the `RenderConfig`, `RenderChoices::apply_to` writes its slots into one that the code made. `vibe_engine::RENDERING_FILE` names the file, `rendering_file(config_dir)` gives its path, `read_render_choices` reads it (`Ok(None)` when it is not there) and `write_render_choices` writes it. A field that is not known is an error, so that a word written wrong is not ignored. The enums of the slots that need no settings (`Surface`, `IndirectLight`, `Transparent`, `Tonemapping`) are written by their own names.
- **The game.** `Game::project` reads the file. When the app is made, its choices are applied over the configuration of `Game::render_pipeline_config`, or over the default. A file that cannot be read is written to the log, with the file and the reason, and the game draws with the configuration of the code.
- **The demo** keeps its settings in `demo/project/Config/Rendering.json` and no longer sets them in code.
- **New projects** get the file, with the choices of the demo, so that a new scene has shadows, bounced light and ambient occlusion in the viewport and in the game.
- **The viewport** draws with the choices of the open project's file. When the project has none, it draws as a game that sets nothing draws, with the engine's defaults, and says so above the picture, with the hint that a game may still set them in code; when the file cannot be read or describes a frame that the renderer refuses, it says why and draws with the defaults. Without a project there is no game to match; the viewport keeps the editor's settings of today (`viewport_config()`).
- **Settling.** `SceneRenderer::is_settled` says whether the last picture is the one that the renderer keeps showing. A change of the scene, of the camera, of the size or of the configuration starts it again. The viewport asks for frames until it is true.
- **Project Settings.** `Edit > Project Settings...` opens a window with one row for each choice. A change is in the next picture of the viewport and written to the file at once. The window says which file it writes, that a game's code can add its own features, and that the game reads the file when it starts.

The public names are for the maintainer to choose: `RenderChoices`, `Quality`, `SmoothingChoice`, `ExposureChoice`, `RENDERING_FILE`, `rendering_file`, `read_render_choices`, `write_render_choices`, `SceneRenderer::configure`, `SceneRenderer::config` and `SceneRenderer::is_settled`; in the editor `EditorSession::render_choices`, `set_render_choices`, `read_render_choices`, `rendering_file`, `viewport_render` and `RenderSource`.

## Consequences

- What the user sees in the viewport is what the player sees, for every slot that the file describes. A game that adds its own features, or chooses its own version of a slot, in code is drawn without them in the viewport; the Project Settings say that the viewport cannot draw them.
- After a change the viewport draws for up to some seconds before it rests: about 400 frames while the probes measure a large scene, 32 for smoothing alone. With the courtyard the editor drew 476 frames after it opened, in about four seconds, and none after that. The editor uses the GPU as a game does during that time. A still scene with a still camera costs nothing.
- The finer settings of each version (the radius of the occlusion, the steps of the reflections) can only be set in code. A game that sets them in code and has the file gets the tier's set in their place, since the file replaces the slot. A later field of the file can carry them.
- A game that starts without a project (`Game::scene`) reads no file and draws as before.
- The unit test that failed when the viewport's configuration got an effect that needs several frames goes; REQ-EDITOR-068's criterion 6 holds through `is_settled`, and its comparison with the game is made with the settings of a new project.
- `Camera` and `Projection` of the renderer can be compared (`PartialEq`), so that the renderer sees whether the camera of the caller moved.
