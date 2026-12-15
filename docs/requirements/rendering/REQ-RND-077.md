# REQ-RND-077: The fog of a scene is lit by its sun and its sky

| Field | Value |
|---|---|
| ID | REQ-RND-077 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #995, found in #970 (pull request #994); `docs/decisions/ADR-0128-fog-lit-by-the-sun-and-the-sky.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

By default, the fog of a scene (`FogSettings`) SHALL be lit by the scene's first directional light, more brightly in the directions near it, and by the light of the sky and the ambient light around it, with its colour as its albedo; with `lit` false its colour SHALL be its light as the camera shows it, whatever the lights.

## Rationale

The fog was a flat colour mixed over the light of each place, in the units of the picture after the exposure. It did not follow the light of the scene: in the demo's Courtyard, under a late-afternoon sun of 40,000 lux coloured 1.0, 0.8, 0.6, the default fog colour (0.7, 0.8, 0.9) read as a cool blue-grey haze, and towards the sun it was no brighter than away from it (issue #995, pictures of pull request #994). Fog in nature is lit by the sun and the sky and glows around the sun, where its droplets scatter forward.

## Acceptance criteria

1. Lit fog that hides all of the sky, seen level towards a sun of 100,000 lux 10 degrees above the horizon and away from it, differs by the sun's light times the albedo times the difference of the Henyey-Greenstein phase function of the fog's `anisotropy` between the two angles, within 3 % in each of red, green and blue; towards the sun it is more than 3 times as bright.
2. Under a sun coloured 1.0, 0.8, 0.6, the ratio of red to blue of that fog is larger by more than 0.2 towards the sun than away from it.
3. Fog with `lit` false that hides all of the sky has its colour in the picture after the exposure, within 1 %.
4. A scene file whose `FogSettings` have no `lit` and no `anisotropy` gets lit fog with the default anisotropy, 0.6.
5. The fog of sprites and of texts in the world is lit in the same way; sprites in a frame that does not read the sky are lit by the sun and the ambient light alone.
6. A scene without fog draws the same pictures as before, in every byte.

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `req_rnd_077_the_fog_towards_the_sun_is_brighter_and_has_its_colour` in `crates/vibe-engine/tests/render_features/lit_fog.rs` |
| 3 | `req_rnd_077_unlit_fog_keeps_its_colour` in the same file |
| 4 | `req_rnd_077_a_scene_from_before_gets_lit_fog` and `req_rnd_077_the_uniform_carries_the_sun_and_the_ambient_light` in `crates/vibe-renderer/src/fog/tests.rs` |
| 5 | Inspection: `fog.wgsl` is the one fog of `shared.wgsl` (surfaces and texts), `sprite.wgsl` and `skybox.wgsl`; each defines `fog_sky_light`; `SpritePass::sky_light` binds a black cube map when the frame has no sky |
| 6 | `scripts/same_pictures.sh`: all 31 pictures equal in every byte (pull request of issue #995); the counts of the benchmark (`tools/benchmark/counts.json`) change only by the 48 bytes of the larger fog buffer in the first frame |

## Notes

The fog is not shadowed: inside a building the sun still lights it. Light shafts and shadowed fog are issue #762. The light of the sky in the fog is the mean of the sky's irradiance map up and down, the radiance of a sky that is the same in all directions (ADR-0128).
