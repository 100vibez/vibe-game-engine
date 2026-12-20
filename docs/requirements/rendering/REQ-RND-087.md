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

1. A decal is an entity with a `Transform`. Its box is the cube of side 1 around the origin of the entity, placed, turned and scaled by the `Transform`. It projects along one axis of its box, which the documentation of the decal names.
2. A decal has the textures and values of a material: the base colour with its alpha, a normal map, and roughness with metallic. Each of these can be left out, and then the surface keeps its own value. The coverage of the decal at a point is the alpha of its colour times an opacity that the decal sets.
3. Take a flat surface whose face is at right angles to the axis of the decal. Compare it with the same surface whose own material has the decal already blended into its textures, over the footprint of the box. Use the same light: the sun with its shadows, ambient occlusion, reflections and the probes. Inside the footprint, at most 1 % of the pixels differ by more than 8 of 255 in any channel. This holds with `surface` set to `Deferred` and to `Forward`.
4. With the screen effects off, every pixel whose surface lies outside the box is equal, byte for byte, to the picture without the decal.
5. Along the axis, the coverage falls to zero at the two faces of the box, over a distance that the decal sets. Further inside the box it is full. Between the two it falls steadily.
6. The coverage falls with the angle between the face of the surface and the axis of the decal. It is full up to an angle and zero from a second angle on, and the decal sets both. With the defaults, a wall at right angles to a floor decal gets nothing of it, and no surface shows texels stretched along the axis.
7. Where a surface inside the box has a step in depth, for example the edge of a box that stands on a floor with a decal, the pixels next to the step differ from the reference of criterion 3 no more than the other pixels do. No line of another level of the texture's mipmaps, or of another part of the texture, shows along the step.
8. Where decals overlap, they are applied in the order of a value that each decal sets, and in a fixed order where the values are equal. Two still frames of the same view are equal. Decals with different values give the same picture in whichever order they were created.
9. An entity with a mesh can be marked to take no decal. Its surfaces are then drawn as without any decal. Blended surfaces take no decal.
10. With the camera moving and temporal anti-aliasing on, the decal stays on its place on the surface and leaves no trail. Each frame meets criterion 3 against its own reference.
11. A decal that is moved, turned, scaled or changed is drawn at its new place, or with its new values, in the next frame.
12. With `surface` set to `None`, no decal is drawn.

## Verification

Picture tests on the GPU, named `req_rnd_087_*`, in a new file, `crates/vibe-engine/tests/render_features/decals.rs`. Each test builds the scene of the decal and, for criteria 3, 7 and 10, its reference: the same surface with a texture that the test writes by blending the decal into the surface's own texture over the footprint of the box. The tests check:

- criteria 3 and 7 for `Deferred` and `Forward`, with every channel and with each channel alone;
- criterion 4 with `scripts/same_pictures.sh`-style byte equality on the pixels outside the box;
- coverage along a line through the faces of the box (criterion 5) and at a row of angles (criterion 6);
- two overlapping decals created in both orders (criterion 8);
- a marked entity and a blended one inside the box (criterion 9);
- a camera path of some frames (criterion 10), a decal that moves (criterion 11), and `surface: None` (criterion 12).

The limits of the study (Notes) are measured as the study states.

## Notes

**The technique is chosen by a study** first, as ADR-0005 and ADR-0007 ask for a core part of the renderer. The published ways include:

- decals that are drawn as boxes into the surface data after the solid objects (Persson, "Volume Decals", *GPU Pro 2*, 2011);
- decals that are read in the shader of the surfaces from the lists of the clusters that lights already use (Sousa and Geffroy, *Advances in Real-Time Rendering*, SIGGRAPH 2016).

The way a decal's normal is blended with that of the surface is part of the same study (Barré-Brisebois and Hill, "Blending in Detail", 2012). So are the lines along steps in depth that criterion 7 forbids (Wronski, "Fixing screen-space deferred decals", 2015). The study compares the candidates against criteria 3 to 10 and against shipped engines on the same machine. It proposes the limits of ADR-0007: the difference from the reference, the stability in motion, and the time of REQ-RND-088. They are added to these requirements before the code begins. The tolerance of criterion 3 is that of the existing picture tests (`changed_pixels` in `crates/vibe-engine/tests/render_features/common.rs`). It checks that the decal is painted into the material, and it is not a limit of quality.

The indirect light that the probes measure with rays comes from the colours of the materials of the scene (REQ-RND-080), without decals. A large decal of another colour therefore does not change the bounced light. This is not part of this requirement.

No glow: a decal has no emissive channel here. Glowing marks, and decals on blended surfaces, can be later requirements.

Decals that are written into the texture of one model ahead of time are not decals in this sense. They are part of the model's material.

Dependencies: REQ-RND-088 (cost), REQ-RND-089 (scenes and the editor). The textures of a decal load and fail as any texture does (REQ-ASSET-008).
