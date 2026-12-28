# REQ-RND-081: Light passes through thin glass in glTF models

| Field | Value |
|---|---|
| ID | REQ-RND-081 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #820, found in #795, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/820#issuecomment-7897072286) |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-renderer` |

## Requirement

A glTF part drawn with its own material SHALL show the scene behind it through thin glass according to `KHR_materials_transmission`, tinted by the base colour, while retaining the part's own glow.

## Rationale

At `7e714a48`, `crates/vibe-assets/src/gltf_loader/materials.rs` reads alpha mode and emissive strength but drops transmission. The engine chooses the surface kind by alpha mode in `crates/vibe-engine/src/render/model.rs`. A surface can cover the whole pixel yet pass light through it. Simply lowering alpha also dims emission and cannot give transmitted light a different tint in each channel.

The demo manifest has three different examples, all double-sided with transmission factor 1. The hanging industrial lamp uses the default `OPAQUE` with grey base colour (0.8 per channel) and no base picture. The industrial wall lamp uses `BLEND` with a JPEG. The chandelier also uses `BLEND` and names a separate JPEG as its transmission texture. Its red channel can carry transmission without an alpha channel.

## Acceptance criteria

1. For a thin pane the transmission setting T is the factor (default 0) times the linear red channel of the transmission texture (1 without a texture). Other channels have no effect. A missing extension, zero factor or black sample gives the ordinary material at that point. A zero factor does so even with a white texture.
2. Coverage C follows REQ-RND-011. It is 1 for `OPAQUE` regardless of alpha, 0 below the cutoff and 1 otherwise for `MASK`, and base factor alpha times texture alpha for `BLEND` (missing alpha is 1). A hole passes the background unchanged and emits nothing. At full coverage a white nonmetallic pane with T = 1 still shows the background.
3. For a smooth, flat nonmetallic pane viewed at normal incidence, with black reflected surroundings, no direct or indirect illumination and a background visible only through the pane, the linear picture per channel is `(1 − C) × B + C × (T × (1 − F) × K × B + E)`. F is the fraction reflected at the surface, approximately 0.04 for the default dielectric at this angle. B is the unobstructed background, K the linear base factor times decoded base texture RGB (white if absent), and E the pane's emission under REQ-RND-059. At fixed coverage, increasing transmission never dims that emission. Under fixed lighting over black, increasing T from 0 through 0.5 to 1 progressively reduces the diffuse contribution of a lit matte pane. Both faces of a double-sided pane work.
4. An opaque part behind the pane remains visible through it, including a bulb in the same model. An opaque object in front hides both. Separate panes and ordinary blended objects follow REQ-RND-040, including its equal-depth rule. Models without transmission and explicit entity material overrides keep their appearance under REQ-RND-009 to 011.
5. The same model gives the same result from loose files and a pack, including a picture used only for transmission. Embedded images, data URIs, external pictures, mixed colour and data uses, missing images and unsupported sets of texture coordinates follow REQ-RND-010. A build missing a required external file still fails under REQ-ASSET-012.

## Verification

Generated models require no downloads. The GPU tests in `crates/vibe-engine/tests/render_features/models/glass.rs` read linear HDR with unit exposure, an orthographic camera, no post effects and black surroundings. They allow 0.01 absolute error per channel for unit-range fixtures.

- **1, 5** — `req_rnd_081_transmission_uses_the_texture_index_and_coordinates_of_a_mesh` in the loader tests checks the required extension, defaults, zero, texture indices, data and external images and a set of coordinates that a mesh does not carry. `req_rnd_081_transmission_only_picture_is_required_in_the_pack` in `crates/vibe-engine/tests/scene_assets.rs` discovers the picture through the scene, builds and reads the asset pack and checks the named error when a new build cannot find the picture.
- **1–3, 5** — `req_rnd_081_linear_red_from_three_sources` uses files, data URIs and an embedded image. `req_rnd_081_zero_factor_and_unavailable_map` checks zero, missing and unsupported maps. `req_rnd_081_transmission_and_emission_share_a_picture` uses one picture for linear transmission, base colour and glow. `req_rnd_081_transmission_map_survives_packing` compares the loose and packed samples.
- **2–4** — `req_rnd_081_transmission_and_coverage` varies the background, tint, coverage and cutoff. `req_rnd_081_both_faces_and_depth` checks 0.96 from either face and an opaque foreground. `req_rnd_081_diffuse_falls_with_transmission` checks the three matte levels. `req_rnd_081_blended_objects_and_glass_follow_depth` changes the entity order and the depth, including equal depth. `req_rnd_081_a_light_behind_glass_in_one_model_and_an_override` checks a bulb in the same model and an entity material.
- **3, 4** — On 21 December 2026 the industrial wall lamp at EV100 8.5 showed the bulb as the brightest part, without a substitute bulb or alpha override. The peak HDR luminance rose from 2.14 with transmission disabled to 29.32 with the original glass. The hanging lamp's bulb also became visible. The chandelier changed little and its peak stayed at 0.406. All three comparisons used the original models alone and controls with only the transmission factor set to zero.

## Notes

The [decision on #820](https://github.com/100vibez/vibe-game-engine/issues/820#issuecomment-7897072286) changes REQ-RND-011 criteria 1–2 to distinguish coverage from transmission. Its `BLEND` rule stays unchanged, and REQ-RND-059 criterion 6 is checked again with the original lamp.

Scope is direct viewing of thin panes. The normal-incidence check accounts for the light entering a dielectric (`surface_energy` in `crates/vibe-renderer/src/shaders/surface/shared.wgsl`). The 0.04 approximation does not prescribe a constant reflectance at other angles or roughnesses. [ADR-0154](../../decisions/ADR-0154-light-through-thin-glass.md) covers coloured blending, depth, texture availability and the interaction with metallic and rough surfaces. No promise of refraction, volume absorption, transmitted shadows, new indirect lighting or correct sorting of intersecting triangles. Preserve the material text fallback and round trip of #462 and REQ-SCENE-027. No new scene field is required here. Keep the demo's separate glow shapes and lights and #1141's pictures intact pending a separate visual review.
