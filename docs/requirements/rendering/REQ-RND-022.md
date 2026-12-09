# REQ-RND-022: An HDR picture can be the sky

| Field | Value |
|---|---|
| ID | REQ-RND-022 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Finding #40, `devlog/research/engine-review-2026-12-02.md`; step 6 of the Renderer Design |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A scene SHALL be able to name an HDR picture of all directions as its sky. The picture SHALL be the background, light matt surfaces, and appear in mirrors.

## Rationale

The sky was always the built-in gradient. A loader for HDR pictures existed, and nothing used it. The light of objects came from a second, slightly different gradient, so the background and its light did not agree, and the brightness of the sky changed only the background.

## Acceptance criteria

1. The picture is seen in the right directions: its middle is at -Z, and what is right of the middle is at +X.
2. Matt surfaces and mirrors get the light of the picture from the direction that they face.
3. The picture can be turned around the vertical axis.
4. The brightness of the sky changes the background and its light.
5. A small and very bright sun in the picture gives even light, without spots.
6. A picture that cannot be loaded is reported in the log, and the built-in sky is used.
7. Scenes that were saved before can still be loaded.

## Verification

Picture tests are in `crates/vibe-engine/tests/render_features/lighting.rs`.

| Criterion | Test |
|---|---|
| 1, 3 | `a_picture_is_the_sky_and_lights_the_scene` |
| 2 | The same for matt surfaces, and `metal_reflects_the_sky` for mirrors, with the built-in sky |
| 4 | `sky_intensity_changes_the_background_and_its_light` |
| 5 | `a_small_sun_in_a_picture_lights_evenly` |
| 6 | `a_sky_that_cannot_be_loaded_is_replaced_by_the_built_in_one` |
| 7 | `scenes_from_before_pictures_can_be_read` in `crates/vibe-renderer/src/sky/skybox.rs` |

## Notes

The picture is loaded while the frame waits, as all textures are.

A sun in the picture casts no shadow map. A scene that needs its shadows has a `DirectionalLight` in the same direction.
