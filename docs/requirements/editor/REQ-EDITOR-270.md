# REQ-EDITOR-270: The Environment pane shows and changes the sky, the sun, the ambient light, the fog and the exposure of the active scene

| Field | Value |
|---|---|
| ID | REQ-EDITOR-270 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #970; ADR-0127 |
| Crates | `vibe-editor`, `vibe-scene` |

## Requirement

The editor SHALL have an Environment pane, a tab beside the Inspector in every layout, that shows for the active scene, whatever is selected, the sky, the sun, the ambient light, the fog, the exposure, the bloom, the color grading, the film grain and vignette, and the bounced light that the game uses, each in a section with the Inspector's rows and units, and SHALL make each change there through the same operations as the Inspector.

## Rationale

What lights a scene is spread over entities and settings: the `Skybox` of one entity, the `DirectionalLight` of another, the `CameraExposure` of the camera, and the scene's `AmbientLight`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight` and `SceneSmoothing`, which an entity carries. The Inspector shows one of them at a time, once its entity is selected, and showed the settings as raw numbers and text. Shipped editors edit a scene's environment in a panel of its own that is there for every scene (ADR-0127).

## Acceptance criteria

1. The Environment pane is a tab after the Inspector in the Standard, Wide Viewport and Debug layouts and in the Window menu; a layout saved before it gets it as a tab beside the Inspector, the rest kept.
2. For the active scene, with or without a selection, the pane shows: Sky of the first spawned `Skybox` (Picture and Intensity × always, Illuminance lux and Rotation ° only with a picture assigned, otherwise the physical sky and light source of REQ-EDITOR-288); Sun (Elevation and Azimuth in degrees, Illuminance lux, Color, Shadows) of the first directional light that casts shadows, or else the first; Ambient Light (Color, Intensity cd/m²); Fog (Enabled, Falloff, Density /m or, for linear fog, Start and End m, Color, Height Falloff /m, Base Height m); Exposure (EV100) of the active camera; Bloom (Strength %, Width %); Color Grading (Temperature K, Tint, Contrast, Saturation, each with a slider; Shadows, Midtones, Highlights); Film (Grain, Grain Size, Vignette, each with a slider); Bounced Light (Largest Step of 255, Rounds Before Picture); Smoothing (Keep Thin Things); Bodies of Lamps (the glowing bodies that belong to a lamp, REQ-RND-102), when there are some. Without a scene it says "No scene open".
3. A change in the pane changes the component of its entity as one undo step, a drag as one step, and while a game plays in the Viewport the change reaches it. Elevation and azimuth set the direction of the sun in the world: the azimuth from -Z towards +X, written back in the space of the entity.
4. The bar of a section names the entity that holds it; a click on the name selects that entity.
5. The registry describes `AmbientLight`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight` and `SceneSmoothing` for the editor: their colours as colours, the falloff of the fog as a choice, and the units of their fields.
6. The demo's Courtyard shows its picture of a late afternoon sky with 14,000 lux, its sun of 40,000 lux 24 degrees above the horizon, and the exposure of 13 EV100.

## Verification

| Criterion | Verification |
|---|---|
| 1 | `req_editor_270_*` in `crates/vibe-editor/tests/layout.rs` and `req_editor_002_*` in `crates/vibe-editor/tests/shell.rs` |
| 2, 3, 4, 6 | `req_editor_270_*` in `crates/vibe-editor/tests/environment.rs`; the bounced light in `environment/bounced_light.rs`, the bodies of lamps in `glow_of_lamp.rs`; the change during Play in `req_editor_270_fog_added_and_changed_in_the_environment_pane_reaches_the_game` in `crates/vibe-editor/tests/play_game/live_settings.rs`; the angles in the unit tests of `crates/vibe-editor/src/session/environment.rs` |
| 5 | `req_editor_270_the_settings_of_a_scene_are_described_with_colours_and_choices` and `req_editor_088_built_in_types_give_the_units_of_light` in `crates/vibe-scene/src/registry/described.rs` |

The look is judged by the snapshots `environment_new_scene` and `environment_courtyard_fog`, and by screenshots of the editor with the Courtyard and with a new scene.
