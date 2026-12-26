# REQ-EDITOR-097: A new scene starts with a sun, a sky, a camera exposed for them and a floor

| Field | Value |
|---|---|
| ID | REQ-EDITOR-097 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #682; `docs/decisions/ADR-0040-light-in-physical-units.md` |
| Crates | `vibe-editor` |

## Requirement

A scene that the editor makes for the user SHALL start with a directional light of a clear day, a sky without a picture, an active camera with the exposure of a sunny day and a floor of a neutral grey that takes the shadows and that what falls in a game lands on, each named for what it is.

## Rationale

Since ADR-0040 the light of a scene has physical units: a sun in lux, the exposure of the camera in EV100. A new scene had no entity. A user who placed an object in it saw the engine's fallback light, and one who then added a sun of 100,000 lux without a `CameraExposure` got a white picture, since the exposure is 1 without one. A shipped engine's new scene is lit and exposed so that the first object placed in it already looks right.

The values are those of the demo's courtyard and of the daylight tests of the renderer (`crates/vibe-engine/tests/render_features/daylight.rs`): a sun of 100,000 lux, the illuminance of a clear day on a surface that faces the sun (`docs/rendering/light-units.md`), with the colour (1, 0.95, 0.88), and EV100 15, the exposure of a sunny day (`CameraExposure::SUNNY`). The sun stands 47.9 degrees above the horizon, as in the courtyard; it comes from the right of the view the editor's camera starts with, so that view shows a face of a box in the sun, one in the shade and the shadow on the ground. The sky without a picture is lit by that sun (REQ-RND-048).

A new scene had no ground: below the horizon the viewport showed the ground of the sky, which takes no shadow, so the first object placed showed no shadow and seemed to float, and a model dropped below the horizon had nothing to stand on (issue #794). A new level of a shipped editor starts with a floor: a large plane with a neutral material. The floor is 2 kilometres wide, so that from the scene's camera and the editor's start view its edge lies about a tenth of a degree below the horizon and no strip of the sky's ground shows between them; a floor of 200 metres left a brown strip and its corner in view. It is matte, of albedo 0.3, the albedo of concrete, with subtle surface detail to show distance even with the grid off. A floor of 0.5 was so light in the sun that the grid on it could hardly be seen. It has a static collider: a player or a box placed in a new scene and played otherwise fell through it. The floor is a slab 10 centimetres thick, not a plane, because a collider cannot be placed against its entity yet (issue #673): the box of the slab is its collider, and its top is at the height 0.

The limits of the test come from the clear-sky model of the European Solar Radiation Atlas (Rigollier et al. 2000), as for the daylight tests: with the sun at 47.9 degrees and a Linke turbidity from 2.5 to 4.5, the light of the sky on a horizontal surface is 0.117 to 0.295 of that of the sun on it, and with 1.1 times the luminous efficacy for the light of the sky (Kinghorn and Muneer, in the annex to CIBSE Guide A, 2015) 0.13 to 0.33 in illuminance.

## Acceptance criteria

1. File > New Scene, its shortcut Ctrl+N, a project that opens with no scene (REQ-EDITOR-031), a new project (REQ-EDITOR-032) and the start of the editor without a project (REQ-EDITOR-035) make a scene with four entities: "Sun", a `DirectionalLight` of 100,000 lux with the colour (1, 0.95, 0.88) that casts shadows; "Sky", a `Skybox` without a picture; "Camera", an active perspective `Camera` with `CameraExposure` of EV100 15; "Floor", a slab of 2,000 by 2,000 metres and 0.1 metre thick whose top is at the height 0, with a `Material` of base colour 0.3, metallic 0 and roughness 1, with the subtle neutral surface detail of REQ-EDITOR-289, a `Static` `RigidBody` and a box `Collider` of its size.
2. The floor of that scene and a box of one metre placed on it, seen from its camera with the configuration of the viewport: the sun gives the floor the luminance of `0.3 · 100,000 · sin 47.9° / π` within 10 %; in the shadow of the box the floor has 0.065 to 0.33 of the luminance that the sun adds beside the shadow (half of the least light of the sky at least, since the box hides part of it); the top of the box and its side towards the sun are more than 1.5 times as bright as its side in the shade; the side in the shade has at least a quarter of the least light of the sky; and the floor in the sun is brighter than the sky.
3. In that picture, the top of the box and the floor in the sun are not white: no channel is above 244 of 255.
4. The viewport draws that scene with the exposure of its camera: the top of the box is not white, it is brighter than the side in the shade, and the side in the shade is not black.
5. An untitled scene that is still as it was made is not asked about when it is closed (REQ-EDITOR-034); a change to it, such as a new entity or the removal of the sun, is asked about.
6. A dynamic box and a character dropped into that scene come to rest on its floor when a game runs it: the box with its bottom at the height 0, the character standing on the floor, within 0.1 metre.

## Verification

Tests in `crates/vibe-editor/tests/new_scene.rs`, except where named.

| Criterion | Test |
|---|---|
| 1 | `req_editor_097_a_new_scene_has_a_sun_a_sky_an_exposed_camera_and_a_floor` in `crates/vibe-editor/src/scene/starter.rs`; `req_editor_098_the_file_menu_offers_an_empty_scene`; `req_editor_097_a_new_project_has_a_scene_in_daylight`; no test for the start of the editor without a project: its test was removed with #822, since when the editor starts with the project browser alone ([REQ-EDITOR-200](REQ-EDITOR-200.md)); `req_editor_031_switching_project_replaces_the_scenes_unless_it_fails` in `crates/vibe-editor/tests/session/projects.rs`; the shortcut is `Action::NewScene`, as the menu item (REQ-EDITOR-041) |
| 2, 3 | `req_editor_097_a_new_scene_is_lit_by_a_clear_day` |
| 4 | `req_editor_097_the_viewport_draws_a_new_scene_exposed_for_its_sun` |
| 5 | `req_editor_034_a_new_scene_in_daylight_is_asked_about_only_once_changed` in `crates/vibe-editor/tests/session/projects.rs` |
| 6 | `req_editor_097_the_floor_has_a_static_collider_of_its_size` in `crates/vibe-editor/src/scene/starter.rs`; `req_editor_097_what_falls_in_a_new_scene_lands_on_its_floor` |

## Notes

An empty scene stays a choice: REQ-EDITOR-098. The entities are added in `crates/vibe-editor/src/scene/starter.rs`. The test of criterion 2 measures a sky part of 0.21 on the floor and a sun within 3 % of its illuminance.
