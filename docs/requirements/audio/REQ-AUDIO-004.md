# REQ-AUDIO-004: The sound components are read from a scene, and the default plugins play them

| Field | Value |
|---|---|
| ID | REQ-AUDIO-004 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #574; line G10 of `devlog/roadmap/demo-game.md`; ADR-0027 |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

The registry of the engine SHALL know `AudioSource` and `AudioListener` by those names, with the defaults of each field that a scene leaves out, and `DefaultPlugins` SHALL include the plugin that plays them.

## Rationale

The levels of the demo are scene files, made in the editor later. A machine that hums and a camera that hears are entities of a scene, so their sound has to be in the scene and play without code.

## Acceptance criteria

1. A scene file with `AudioSource` and `AudioListener` spawns them without a warning; each field that the file leaves out has its default.
2. Both components have a binary encoding for runtime scenes, and the component from the bytes is the component from the text.
3. A `Game` with such a scene plays its sources that start by themselves, and not the one with `autoplay` off, with no system of the game.

## Verification

Tests named `req_audio_004_*` in `crates/vibe-engine/tests/audio_scene.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_audio_004_the_sound_components_of_a_scene_file_are_spawned_with_defaults` |
| 2 | `req_audio_004_the_sound_components_go_through_the_encoding` |
| 3 | `req_audio_004_the_default_plugins_play_the_sources_of_a_scene` |

## Notes

The editor does not offer the sound components in its Inspector yet.

Since issue #578 the test of criterion 3 runs frames until the loading threads have read the sounds (REQ-AUDIO-006); before, the sources played in the first frame.
