# Engine boundaries

Use this map to find the side of a boundary that owns a change. Check the [workspace
manifest](../../Cargo.toml) and the crate manifests for the dependency graph at your
revision. For example, run `cargo tree -p vibe-engine --depth 1 -e normal` with and
without `--features physics-2d` to see the optional integration.

## Frame and simulation

| Boundary | Implementation | Decision and checks |
|---|---|---|
| Game code ↔ ECS | [vibe-ecs](../../crates/vibe-ecs/src/lib.rs) isolates the ECS library. Games import the [engine's public names](../../crates/vibe-engine/src/lib.rs). | [ADR-0012](../../docs/decisions/ADR-0012-ecs-border.md), [game-facing imports](../../crates/vibe-engine/tests/ecs_border.rs) |
| Platform ↔ frame | The [window loop](../../crates/vibe-core/src/window_loop.rs) reports events. [Input systems](../../crates/vibe-input/src/systems.rs) update game input. [The app](../../crates/vibe-core/src/app.rs) schedules systems. | [Frame phases](../../docs/requirements/core/REQ-CORE-010.md), [registration tests](../../crates/vibe-engine/tests/frame.rs) |
| ECS ↔ simulation | The [physics plugin](../../crates/vibe-physics/src/plugin.rs) registers systems. The [2D crate](../../crates/vibe-physics-2d/Cargo.toml) shares the implementation. | [ADR-0079](../../docs/decisions/ADR-0079-physics-in-2d-beside-3d.md), [REQ-PHYS-007](../../docs/requirements/physics/REQ-PHYS-007.md), [pose tests](../../crates/vibe-physics/tests/poses.rs) |
| Game ↔ GPU | [Engine rendering](../../crates/vibe-engine/src/render/) gathers the world. The [renderer](../../crates/vibe-renderer/src/pipeline_builder.rs) composes passes. | [ADR-0010](../../docs/decisions/ADR-0010-borders-in-the-renderer.md), [render checks and known gaps](../status/rendering.md) |
| Game UI ↔ editor UI | [Game menus](../../crates/vibe-engine/src/ui/) belong to the game. The [editor shell](../../crates/vibe-editor/src/shell/) uses egui. | [Game UI decision](../../docs/decisions/ADR-0029-game-ui.md), [scene tests](../../crates/vibe-engine/tests/ui_scene.rs), [editor toolkit decision](../../docs/decisions/ADR-0002-editor-ui-toolkit.md) |
| Game ↔ audio device | [Audio systems](../../crates/vibe-audio/src/systems.rs) start sounds. [Admission](../../crates/vibe-audio/src/limit.rs) decides which voices play. | [REQ-AUDIO-012](../../docs/requirements/audio/REQ-AUDIO-012.md), [voice tests](../../crates/vibe-audio/tests/voice_limit.rs), [review and measurements](https://github.com/100vibez/vibe-game-engine/pull/1043) |

## From a project to a running game

1. **Open.** [Project descriptors](../../crates/vibe-assets/src/project/) identify the project.
   [Editor opening](../../crates/vibe-editor/src/session/opening.rs) and
   [background builds](../../crates/vibe-editor/src/session/background_build/) are separate
   paths. Use a trusted project. [Opening tests](../../crates/vibe-editor/tests/play_game/opening_build.rs)
   cover a build starting before Play.
2. **Edit.** [Scene documents](../../crates/vibe-scene/src/) carry serialized component
   values. The [component registry](../../crates/vibe-engine/src/scene_components.rs) connects
   names to game types. Check a change against [repository scenes](../../crates/vibe-engine/tests/repository_scenes.rs)
   with the 2D feature enabled.
3. **Play in the viewport.** The game runs in a separate process. The
   [editor session](../../crates/vibe-editor/src/session/live_edits.rs) sends changes through
   the [channel](../../crates/vibe-engine/src/editor_channel.rs). The
   [game loop](../../crates/vibe-engine/src/editor_channel/play.rs) processes messages and
   returns frames. The editor owns the undo history. Follow the
   [Stop and undo trace](../process/documentation.md#example-of-a-trace) for the decisions,
   criteria and specific tests.
4. **Build.** [Scene asset collection](../../crates/vibe-engine/src/scene_assets.rs) finds
   dependencies. [Scene packing](../../crates/vibe-engine/src/scene_pack.rs) records a
   component stamp. [Asset packing](../../crates/vibe-assets/src/pack_build.rs) and
   [reading](../../crates/vibe-assets/src/pack_read.rs) own the container.
   [ADR-0034](../../docs/decisions/ADR-0034-a-build-of-the-project.md) explains the handoff.
   A mismatch must be caught when loading a pack built for different types
   ([REQ-SCENE-029](../../docs/requirements/scene/REQ-SCENE-029.md),
   [stamp test](../../crates/vibe-engine/tests/scene_stamp.rs)).

When reviewing a change, match each criterion to its assertion or inspection. Record
the run and its revision, target and features. A source link alone cannot establish
a passing result.
