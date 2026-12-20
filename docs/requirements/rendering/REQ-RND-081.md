# REQ-RND-081: Light passes through thin glass in glTF models

| Field | Value |
|---|---|
| ID | REQ-RND-081 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #820, found in #795 |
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
5. The same model gives the same result from loose files and a pack, including a picture used only for transmission. Embedded images, data URIs, external pictures, mixed colour and data uses, missing images and unsupported second UV sets follow REQ-RND-010. A build missing a required external file still fails under REQ-ASSET-012.

## Verification

Planned tests, using generated models without downloads.

- **1, 5** — `req_rnd_081_*` in the loader tests of `vibe-assets`. Check absent and required extensions, omitted and zero factors, image indices, all three image sources, one image in both colour spaces, warning once and fallback to factor alone on an unusable map at runtime. In `crates/vibe-engine/tests/scene_assets.rs`, check that a transmission-only picture is collected through `used_textures` in `crates/vibe-engine/src/asset_loader.rs`. In `crates/vibe-engine/tests/scene_pack.rs`, build and read its pack, then remove the source picture and check the named error on a fresh build.
- **1–5** — Add a glass module beside `crates/vibe-engine/tests/render_features/models/glow.rs` and register it in `models.rs`. Compare interior HDR samples at fixed unit exposure with post effects off, against criterion 3 and loose versus packed controls. Use black and white backgrounds, RGB tint, red values 0, 0.5 and 1 with other channels varied independently, factors 0, 0.5 and 1, textured glow, partial coverage and cutoff below, at and above 0.5. Use a front-on orthographic view, roughness 0, no normal map and F = 0.04. Allow 0.01 absolute error per linear channel for unit-range fixtures, including texture and reflectance lookup rounding. The white full-coverage, full-transmission control over white must therefore give 0.96 ± 0.01 with emission off. Reverse the view, swap depth and entity order, test an opaque occluder, a mixed-part model with and without a material override, and repeat the existing alpha, order and glow suites. Compare a lit matte pane at T = 0, 0.5 and 1 over black with constant illumination and reflections held fixed. Its diffuse contribution must decrease at each step.
- **3, 4** — Repeat REQ-RND-059 criterion 6 at EV100 8.5 with the original industrial wall lamp and no substitute bulb or alpha override. Check the visible bulb is brightest. Keep matched views of the hanging lamp and chandelier against transmission disabled, with their demo glow substitutes excluded for inspection.

## Notes

The future acceptance PR for #820 must include a separately reviewed amendment to the statement and criteria 1–2 of Verified REQ-RND-011, returning it to Accepted pending new verification. Its criterion 1 requires the hanging lamp’s `OPAQUE` glass to hide the bulb, contradicting criterion 2 here. Preserve that promise for zero transmission and distinguish coverage from transmitted light for glass. Reconcile the inspection note of REQ-RND-059, which uses alpha 0.2 today. No existing verification is extended by this proposal.

Scope is direct viewing of thin panes. The normal-incidence check accounts for the light entering a dielectric (`surface_energy` in `crates/vibe-renderer/src/shaders/surface/shared.wgsl`). The 0.04 approximation does not prescribe a constant reflectance at other angles or roughnesses. G3 must address coloured blending, depth, texture availability and the interaction with metallic and rough surfaces. No promise of refraction, volume absorption, transmitted shadows, new indirect lighting or correct sorting of intersecting triangles. Preserve the material text fallback and round trip of #462 and REQ-SCENE-027. No new scene field is required here. Keep the demo's separate glow shapes and lights and #1141's pictures intact pending a separate visual review.
