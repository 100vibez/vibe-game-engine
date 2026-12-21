# REQ-EDITOR-288: Environment identifies the physical sky without a picture

| Field | Value |
|---|---|
| ID | REQ-EDITOR-288 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #1031, third editor review, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1031#issuecomment-7897071079) |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

For a sky without a picture, the Environment pane SHALL identify the physical sky and show which settings control its light.

## Rationale

In a new scene the Sky section offers picture calibration at 0 lux beside a Sun set to 100,000 lux. Zero skips calibration of a picture. It says nothing about the light from the air. At `7e714a48`, `shell/inspector/environment/parts.rs` always shows the four Sky fields. Only the picture source in `vibe-engine/src/render/state/sky.rs` uses illuminance and rotation.

## Acceptance criteria

1. With the Sky section expanded and its Skybox picture unset, show “Physical sky”. Keep Picture and Intensity ×. Explain that Intensity scales the sky and its light. Omit Sky Illuminance and Rotation, including from keyboard traversal and the accessibility tree. Keep the mode and explanation readable without hover and available to a screen reader. With a scene directional light, identify the Sun of REQ-EDITOR-270 as the light source.
2. With no scene directional light, keep Add Sun and show “No scene sun”. Distinguish two cases using the lights sent to the renderer. With any point or spot light, explain that the physical sky is dark. With neither, explain that a fallback sun of π lux lights the sky and its appearance depends on exposure. Mention that it can look nearly black at EV100 15 only when the active camera has that exposure. Ambient light alone does not prevent this fallback. Update the explanation as lights are added, removed or disabled. With no Skybox keep Add Sky instead of the mode and fields. Adding Sky creates the physical sky. Keep the no-scene and no-camera states of REQ-EDITOR-270 and 271.
3. Choose the mode from the assigned Picture field, including after switching scenes or changing the component in the Inspector. With a picture assigned hide the physical sky text and show the existing picture controls, including Illuminance and Rotation, even while the file is pending or unavailable. Clearing Picture restores criterion 1 or 2. Each assignment or clearing is one undo step. Preserve the stored rotation, calibration and intensity across these changes, Undo, Redo and save and reopen. Simply viewing either state changes neither the scene nor history.
4. In a new scene show sky intensity 1, Sun illuminance 100,000 lux and active camera exposure 15 EV100. Editing the sky multiplier leaves the sun and exposure values alone. Keep the Sun controls and their units, entity links, selection independence and live editing under REQ-EDITOR-270.

## Verification

Tests named `req_editor_288_*`:

- **1–2.** `crates/vibe-editor/tests/environment/physical_sky.rs` checks the accessible names, Tab through the Sky section, Add Sky and Add Sun, the fallback with ambient light, disabled entities, point and spot lamps and the active exposure. `crates/vibe-engine/src/render/extraction/light_direction_tests.rs` checks the light count and π lux before exposure. In `crates/vibe-editor/tests/viewport_renderer/grid_floors/ground.rs` the editor looks directly at the disc.
- **3–4.** The same Environment tests check an unavailable picture, clearing, switching tabs, history, saved values and independent intensity edits. The REQ-EDITOR-270 tests in `crates/vibe-editor/tests/environment.rs` check the starter and Courtyard values and units, selection, editing and both snapshots. The Mac inspection at 1× and 2× showed all three lines of explanation. Only `environment_new_scene` changed.

## Notes

REQ-EDITOR-270 criterion 2 now distinguishes the two modes. ADR-0127 still applies. The controls retain the accessible names `Skybox Picture`, `Skybox Intensity`, `Skybox Illuminance` and `Skybox Rotation` when present.

This concerns the Environment pane only. #675 owns alignment with HDR pictures. The mode describes the scene setting, not file readiness or a measurement. The fallback in `render/extraction.rs` supplies the renderer's sun without adding an entity. Without that fallback or a scene sun, the built-in source in `render/state/sky.rs` gives no sky light (REQ-RND-048 criterion 5). Check the extracted direction count and illuminance before exposure in both cases. A dark screenshot alone cannot distinguish them.

The starter, orbit defaults, sky field list, sky source selection and sky shader agree at `ec409a17` and `7e714a48`. REQ-RND-048 and ADR-0040 already call for a sun disc. Its direction is opposite the light rays, about 47.9° above the horizon. The editor looks 11.7° down with a 45° vertical field of view, the scene camera 14.7° down with 60°. Both face away from the sun. For #1031 the editor preserves both compositions, including the REQ-EDITOR-170 horizon and the view of the floor where the first object goes. The disc is outside both frames. To see it, turn the editor view in place towards azimuth 53.1° from −Z towards +X and elevation 47.9° above horizontal, without moving the Sun or changing the scene camera. The original crops were unavailable. The offscreen picture facing the sun on the Mac showed the disc at the centre.
