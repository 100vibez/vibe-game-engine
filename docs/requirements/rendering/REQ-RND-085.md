# REQ-RND-085: A material can hide the repeats of a texture

| Field | Value |
|---|---|
| ID | REQ-RND-085 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #765, step 11 of the rendering roadmap |
| Crates | `vibe-renderer`, `vibe-scene`, `vibe-engine`, `vibe-editor` |

## Requirement

An opaque material SHALL offer a way to vary repeated texture detail across a surface while keeping the size and direction of the grain and the maps aligned with one another.

## Rationale

On a long plaster wall the same stain appears every metre. Changing the scale changes the size of the grain too. A surface such as plaster, grass or earth should keep its grain without the regular pattern. Bricks and planks need their lines to meet, so the author chooses per material.

## Acceptance criteria

1. One on/off setting on the scene's `Material` defaults to off, including when absent. Text save and reload, a rebuilt pack without source files, Play and the running game agree. A model using only its own materials stays unchanged. With the setting off the pictures match the previous revision byte for byte.
2. The Inspector offers the on/off choice from the description of `Material`. The choice is retained but has no effect on a material with any `alpha_cutoff` (even zero) or a transparent material (base colour alpha below 1). The same applies to the whole material if any assigned map clamps at the edges, uses nearest filtering or has mipmaps disabled ([REQ-RND-041](REQ-RND-041.md)). No picture settings change. Ordinary mapping applies until all assigned maps are ready and eligible. Colour, depth, holes, shadows and motion for excluded materials match off. The material guide lists the exclusions and when ordinary mapping applies.
3. On both `Mesh` and `Box`, [REQ-RND-046](REQ-RND-046.md) still sets the axes and scale. For example, with `Box` and a scale of 0.5 the width of the source texture still represents two metres, but the same stain need not recur every two metres. Moving the object leaves the pattern fixed to it. Copies are neither turned nor mirrored. Base colour, metallic and roughness, normal, emission and occlusion use the same positions and relative contributions wherever present. Absent maps keep their ordinary defaults.
4. On the plane below, the mean absolute difference of linear texture colour one repeat apart, over all overlapping pixels and RGB channels, is at most 0.001 off and at least 0.05 on, separately along each axis. With the option on, each channel's mean differs from off by at most 0.02 and its standard deviation is at least 80% of that with it off.
5. The normal of a flat map stays flat. A tilted bump stays under its colour mark and faces the same way under side lighting. The normal stays finite and of unit length, also for steep slopes. Forward and deferred give the same placement and lighting within the picture tolerance below.
6. No boundary introduced by the variation produces a line or flash, near or far. Mip selection follows the original scaled coordinates and camera bias through each boundary. An unchanged view and material always give the same pattern.
7. In each colour path a shaded fragment takes at most three samples of each ordinary material map, at most 15 for five maps. A sample is one shader sampling operation regardless of texels fetched. Count the worst executed path through helpers and fallback maps. Count any auxiliary lookups separately. Off or ineligible adds no samples or variation calculations apart from selecting the ordinary path. No extra pass, draw or growth of the object row. Auxiliary lookups, bindings, extra resident and packed bytes and added frame time must fit the limits set by the study before trials on M5 and RTX 2080 SUPER. A project that never opts in pays no additional texture or buffer storage.

## Verification

Planned tests named `req_rnd_085_*`. The numerical targets are proposals for review before the study, not measured results.

- **1–2, without a device.** In `vibe-scene` check the component description, defaults and text round trip. In `vibe-engine` build and spawn a small pack with both values and old text, exercising the text fallback and a fully populated binary material with a cutoff ([REQ-SCENE-027](../scene/REQ-SCENE-027.md)). In `vibe-editor` check the choice and its saved value in a windowless Inspector. Test eligibility in both loose and packed cases with a cutoff of zero, transparency and each excluded picture setting on just one of five maps, then restore defaults. Inspect `docs/rendering/materials.md` for the exclusions.
- **3–7, without a device.** In `vibe-renderer` compare the candidate's scalar sampling rules with independently calculated cases at negative and positive coordinates, on both sides of boundaries and at corners. Use aligned marks in all five maps, missing maps, unequal scales and flat and grazing normals. Check the plane statistics, normal length within 0.0001 and identical samples after translation. Inspect both assembled shaders for worst-path sample counts and resource declarations. Test the object row size and compare packed texture entries and sizes. These checks cannot establish GPU behaviour.
- **1–6, pictures.** Extend the cases of `crates/vibe-engine/tests/render_features/texture_mapping.rs` and `materials.rs`. Use a face-on orthographic 16 by 16 repeat plane at 1024 by 1024, one repeat per 64 pixels. Use a periodic 64 by 64 texture with a 24 by 24 central light square on dark grey (linear 0.8 and 0.2 in each channel), texel centres aligned. For criterion 4 use the square as the emissive map with white emission at unit intensity, black base colour, no other illumination, fog or screen effects and TAA off. Read linear RGB with `render_hdr(1)` at native scale in both paths. Check the two off colours against the decoded texels first. This measures emission. Check base colour separately under light with the same marks for alignment. Also inspect irregular plaster and a withheld earth texture. Compare lit paths at fixed exposure with a single directional light, screen effects and temporal accumulation off. For each interior pixel compare forward directly with deferred. Allow 2/255 per display channel above the absolute difference between the two paths at that pixel with variation off. Report both raw differences. Check opposite light directions, scaled box faces, a moving object and a masked panel. Run `scripts/same_pictures.sh` against the pre-change commit without a tolerance switch.
- **6, boundaries.** Use a distinct constant colour per mip level. Cross all boundary orientations at 64 and 8 pixels per repeat with zero and negative bias, translating the view one pixel per frame for a repeat. On every frame the interior must match off within 1/255 per channel. Repeat with detailed maps, first without temporal accumulation and then with TAA after history settles. Inspect the moving sequence for lines or flashes and compare motion error to the limit fixed before trials.
- **7, cost.** Compare matched full-screen planes with five maps off and on, in each path at 1920 × 1080 on M5 and RTX 2080 SUPER. Toggle variation with all five maps present in both runs. Record paired frame and pass times, ordinary and auxiliary samples, bindings, peak texture and buffer bytes and packed bytes. Include preparation, all mip levels and copies retained for shared pictures used both ways. Include a mixed draw list to expose costs paid by ordinary materials.

## Notes

At `24997a19`, `pbr/uniforms.rs` sets the fourth component of `ModelUniformPbr.texture_mapping` to zero and tests a 272-byte row. `gbuffer.wgsl` takes five samples. `surface/forward.wgsl` tests which maps are present. The square covers 9/64 of a repeat. Independently shifted binary copies would differ by about 0.145 on average. The proposed 0.05 asks for roughly a third of that signal while the mean and contrast checks guard against washing it out. The sample ceiling allows three contributions as proposed in #765. It bounds texture work, not elapsed time.

Before acceptance follow ADR-0005 and ADR-0007. Compare at least the sharpened blend and the distribution-preserving alternative in #765 on identical inputs. Account for preparation, compression, base and full configurations, reference error and motion. Establish sourced limits for time on both machines, motion error, auxiliary shader work, bindings and memory and fix fixtures, tolerances and timing protocol before trials. Do not accept this requirement until the limits in criterion 7 are specified. The maintainer chooses the field name. Technique, format compatibility and public API belong to design review.
