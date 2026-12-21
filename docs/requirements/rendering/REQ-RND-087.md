# REQ-RND-087: A decal gives the solid surfaces in its box the colour, normal and roughness of its material

| Field | Value |
|---|---|
| ID | REQ-RND-087 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #818; step 11 of `docs/rendering/design.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The renderer SHALL draw a decal onto the solid surfaces inside its box as if its material were painted, by its coverage, into the material of those surfaces, before their light is computed.

## Rationale

The levels of the demo are made of scaled boxes with materials at their size (REQ-RND-046). A level of a shipped game breaks the repetition of such materials with decals: dirt and damp at the base of a wall, stains under a lamp, wear along a walk, cracks, puddles. The renderer has no way to draw them, and no vertex colours or blending of two materials on one surface either. The design lists decals in step 11, "World content" (`docs/rendering/design.md`). The roadmap (`devlog/roadmap/render-engine.md`) and the status page of rendering (`devlog/status/rendering.md`) list them as not started. The *Materials* section of `docs/rendering/feature-matrix.md` has no row for them.

In the demo's levels (#795), a stone plinth stands in for the dirt at the base of the walls, and a tint of `base_color` gives each bay of a wall a slightly different plaster. Both are workarounds.

A decal that only adds a colour on top of the lit picture does not answer this. A stain or a crack changes how the surface takes light: its colour, its roughness, and the direction of its normal. It has to be lit, shadowed and reflected like the rest of the surface. So the decal changes the material of the surface, and the light comes after it.

Solid surfaces are drawn either deferred or forward (`RenderConfig::surface`, `Surface::Deferred` or `Surface::Forward`). A decal has to give the same picture with both.

## Acceptance criteria

**What a decal is**

1. A decal is an entity with a `Transform`. Its box is the cube of side 1 around the origin of the entity, placed, turned and scaled by the `Transform`. In the coordinates of the box, x, y and z each run from −0.5 to 0.5. The decal projects along −y, from the face at y = 0.5 towards the face at y = −0.5, so a decal that is not turned marks a floor below it.
2. A point of a surface in the box takes the texture coordinates u = x + 0.5 and v = z + 0.5. Seen from above the box along −y, with x to the right, the picture is not mirrored and its top row is at z = −0.5.
3. A decal has the textures and values of a material: a base colour with its alpha, a normal map, a roughness and a metallic value. As for a `Material`, the colour, the roughness and the metallic value are each the decal's factor times its texture, and roughness and metallic are read from the green and the blue channel of one texture. The normal map is read as that of a `Material` is: x and y from the texture, z rebuilt so that the length is 1, x and y scaled by the decal's `normal_scale`, and the result normalised.
4. The decal says, for each of the four channels (colour, normal, roughness, metallic), whether it changes it. A channel that it does not change keeps the surface's own value. So a puddle can change roughness alone, and a crack colour and normal alone.
5. The coverage at a point is the alpha of the base colour (factor times texture), times an opacity that the decal sets, times the fades of criteria 6 and 7. The alpha counts also when the decal does not change the colour: it is then the mask of the other channels. A decal without a colour texture has the factor's alpha everywhere. Each channel that the decal changes becomes the surface's value blended towards the decal's value by the coverage.

**Where it shows**

6. The coverage falls to zero at each of the six faces of the box. The decal sets two distances: one for the two faces along the axis, and one for the four faces across it. Within the distance of a face, the coverage falls steadily to zero at that face. Further inside it is full. A distance of zero leaves the edge to the alpha of the texture.
7. The coverage falls with the angle between the geometric normal of the surface (that of its triangle, not of its normal map) and +y of the box, the direction back towards the face where the projection starts. It is full up to an angle and zero from a second angle on, and the decal sets both. With the defaults, a wall at right angles to a floor decal gets nothing of it, and a surface that faces away from the decal, at more than 90°, never gets anything. No surface shows texels stretched along the axis.
8. Solid surfaces take decals, also those with holes (`alpha_cutoff`): a hole stays a hole and takes nothing. Blended surfaces take no decal. An entity with a mesh can be marked to take no decal, and its surfaces are then drawn as without any decal.
9. Where decals overlap, they are applied in the order of a value that each decal sets, and in a fixed order where the values are equal. Two still frames of the same view are equal. Decals with different values give the same picture in whichever order they were created.

**The picture, against a reference** (GPU)

The reference of a test is the same scene without the decal, in which each surface in the box has, in its own material, textures that the test writes: the surface's values with the decal blended into them by the rules of criteria 1 to 7. The pictures are compared with a mask: only the pixels whose surface point lies in the box. A pixel differs when any of its channels differs by more than 8 of 255. The light of these tests is the sun with its shadows, ambient occlusion on the screen, `IndirectLight::SkyOnly`, and an exposure that the camera fixes. Bloom is off.

10. On a flat surface at right angles to the axis, at most 1 % of the pixels in the mask differ. This holds with `Surface::Deferred` and with `Surface::Forward`, for every channel together and for each channel alone.
11. Where a surface in the box has a step in depth, for example a box that stands on a floor with a decal over both, the reference bakes the decal into the floor and into the top of the box. Of the pixels within one pixel of the edge of the step, at most 1 % differ, as in criterion 10. No line of another level of the texture's mipmaps, or of another part of the texture, shows along the step.
12. A floor of polished metal next to a wall with a decal mirrors the decal where the reference mirrors it. This is tested twice, each path alone: once with reflections on the screen and no reflection probe, and once with a reflection probe around the scene and reflections on the screen off. The region of each test is the pixels of the floor where it mirrors the inner half of the decal's footprint. The test fails if the region is empty. In each channel, the mean over the region differs from that of the reference by at most 10 % of the reference's mean. A channel whose mean in the reference is below 1 % of the largest channel's mean is compared in absolute terms instead: at most 1 % of the largest channel's mean. The decal's colour differs from the wall's own by more than these limits, so a path that does not show the decal fails. The captures of reflection probes show decals as the camera does (REQ-RND-060).
13. With temporal anti-aliasing on, the scene and its reference are drawn over the same path of the camera, frame by frame from the same first frame. In each frame, at most 1 % of the pixels in the mask differ.
14. A decal that is moved, turned, scaled or changed is drawn at its new place, or with its new values, in the next frame. The trail is measured on the trail fixture of the study (`devlog/research/study-decals.md`, Appendix C): 1920 × 1080, `Smoothing::Temporal`, a 2 × 2 m decal on a grey floor moved by 1 m, a dark and a light colour, the camera still and moving. Each of the 16 frames after the move is compared with the same frame of the same path without the decal. The pixels counted are those that the decal covered before the move and not after it, and that have no pixel it covers after the move in the 5 × 5 square around them; the pixels within that square are its anti-aliased edge. In each of the 16 frames, none of the counted pixels differs, by more than 8 of 255 in any channel, from the picture without the decal (the study, limit 5).

**Outside the box** (GPU)

15. With ambient occlusion, reflections on the screen, temporal anti-aliasing and bloom off, no reflection probe, `IndirectLight::SkyOnly` and a fixed exposure, every pixel whose surface point lies outside the box is equal, byte for byte, to the same pixel without the decal.
16. With `Surface::None`, no decal is drawn.

**Against the path tracer** (GPU)

17. For the fixtures of criteria 10 and 12, the picture with the decal and the picture of its reference (the decal baked into the textures) are each compared with the path-traced picture of the reference scene (REQ-RND-019), with the HDR-FLIP of `tools/reference` (the light part, with the exposures that the tool picks from the path-traced picture). Over the mask, the mean HDR-FLIP of the picture with the decal is at most 0.01 above that of the reference picture. The difference from the path tracer is recorded, not a pass mark (ADR-0007, decision 2); the limit only checks that the decal adds none of its own. The figure 0.01 is chosen, not measured (the study, limit 6).

## Verification

Picture tests on the GPU, named `req_rnd_087_*`, in a new file, `crates/vibe-engine/tests/render_features/decals.rs`, for criteria 5 to 16. Criterion 17 with the comparison of REQ-RND-019 (`tools/reference`). Each test writes the textures of its reference as criteria 10 to 13 describe them. The comparison with a mask and every channel is a new function of the tests: `changed_pixels` in `crates/vibe-engine/tests/render_features/common.rs` counts only the green channel and has no mask.

Unit tests without a GPU for criteria 1 to 5: the box, the texture coordinates, the reading of the textures and values, the channels that are changed, and the coverage at points of the box.

## Notes

**The technique is chosen by a study** first, as ADR-0005 and ADR-0007 ask for a core part of the renderer. The published ways include:

- decals that are drawn as boxes into the surface data after the solid objects (Persson, "Volume Decals", *GPU Pro 2*, 2011);
- decals that are read in the shader of the surfaces from the lists of the clusters that lights already use (Sousa and Geffroy, *Advances in Real-Time Rendering*, SIGGRAPH 2016).

The way a decal's normal is blended with that of the surface is part of the same study (Barré-Brisebois and Hill, "Blending in Detail", 2012). So are the lines along steps in depth that criterion 11 forbids (Wronski, "Fixing screen-space deferred decals", 2015).

**Limits from the study.** ADR-0007 asks that limits of quality, stability in motion, time and memory come from published work and shipped engines, before the code. The study of #818 (`devlog/research/study-decals.md`) proposes them: the trail of criterion 14, the difference from the path tracer of criterion 17, and the time and memory of REQ-RND-088. It proposes decals read in the surface shader from the lists of the blocks of the view, over boxes drawn after the surfaces; the decision record makes the choice. With every feature on, the forward pass already binds the 16 sampled textures that the device allows, so the proposed technique does not fit it yet; the study leaves that open. The requirements stay `Proposed`, and the code begins only when the maintainer has accepted them with the limits (ADR-0005, ADR-0007). The tolerance of criteria 10, 11 and 13 checks that the decal is painted into the material as stated. It is not a limit of quality, and the study does not loosen it.

**Indirect light.** The probes measure the bounced light with rays against the materials of the scene (REQ-RND-080), without decals. A large decal of another colour therefore does not change the bounced light. That is why the tests use `IndirectLight::SkyOnly`. Decals in the rays of the probes are not part of this requirement.

No glow: a decal has no emissive channel here. Glowing marks, and decals on blended surfaces, can be later requirements.

Decals that are written into the texture of one model ahead of time are not decals in this sense. They are part of the model's material.

Dependencies: REQ-RND-088 (cost), REQ-RND-089 (scenes and the editor). The textures of a decal load and fail as any texture does (REQ-ASSET-008).
