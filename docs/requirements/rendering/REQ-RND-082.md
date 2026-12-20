# REQ-RND-082: The Unlit view shows the colour of each material, without light

| Field | Value |
|---|---|
| ID | REQ-RND-082 |
| Area | Rendering |
| Priority | Low |
| Status | Proposed |
| Source | Issue #705, found in #668; `docs/editor/design.md`, "Viewport"; REQ-EDITOR-145 |
| Crates | `vibe-renderer` |

## Requirement

The renderer SHALL have a view, Unlit, that shows each surface that the frame draws with the colour of its material as stored, without light, in place of the picture.

## Rationale

When a surface looks wrong, the first question is whether its material or its light is wrong. The views that the renderer has (`DebugVisualization`: depth, its pyramid, the shadow cascades and maps, overdraw) show neither the colours of the materials nor a picture without light. The design of the editor names Unlit for this.

## Acceptance criteria

1. **The colour.** Each pixel of a solid surface has the base colour of its material:
   - **The reference.** The linear product of the material's base colour and the colour that its base colour texture gives at that pixel. The texture is decoded from sRGB to linear, sampled, filtered and decompressed as the picture samples it, and placed on the surface as in the picture (REQ-RND-046). The product is encoded as sRGB for the view.
   - **The tolerance.** At a render size equal to the display's, the view has the bytes of the reference within 1 per channel. With another render size or a fixed view, the scaled output is checked only for place (criterion 4).
   - **What does not change it:** lights, shadows, the sky and its light, indirect light, ambient occlusion, reflections and fog; exposure, bloom and the tone curve; and the glow of the material, which is not added.
2. **Holes and transparency.** The view draws what the frame draws, with the kind of each surface (opaque, with holes, or transparent):
   - A surface with holes (an alpha cutoff) has them at the same pixels as in the picture. What is behind a hole is seen.
   - With transparent objects drawn (`Transparent::SortedBlended`), each transparent surface is blended with its base colour and its alpha over what is behind it, in the order of the picture, also where several overlap. With `Transparent::None`, the setting of a 2D frame (`RenderConfig::for_2d`), they are not drawn, as in the picture.
   - Glass that lets light through (REQ-RND-081, if accepted) keeps its coverage as REQ-RND-011 and REQ-RND-081, criterion 2, give it: its holes pass what is behind, and a blended pane is blended with its base colour and alpha as any transparent surface. Only the light that passes through the pane by transmission is left out, as that is light.
   - Sprites show the colours of their pictures (REQ-RND-044, criterion 1), and texts in the world their colour, in the order and with the depth test of the picture.
3. **Where nothing is drawn.** Where no surface is drawn, the view shows one flat colour, the same in every scene and with every setting. The colour is chosen at G3.
4. **The same places.** What is shown is at the same place of the screen as in the picture (REQ-RND-007), with perspective and orthographic cameras, at every render size, and with the fixed view of a game (ADR-0077; for pixel art, ADR-0043). The same objects are drawn as in the picture.
5. **A frame without 3D objects.** With the surface "none" (REQ-RND-043), the view has no solid objects. Sprites, texts, and transparent surfaces when they are drawn, are drawn as in criterion 2, over the colour of criterion 3.
6. **Only when chosen.**
   - A frame without the view has no pass, shader or pipeline of it.
   - While the view is shown, a frame of a scene that does not change creates no GPU objects (REQ-RND-035).
   - The default configuration, its pictures and the counts of its work stay as they were.

## Verification

Pictures are tested in `crates/vibe-engine/tests/render_features/debug_views.rs`, and the passes of the frame in `crates/vibe-renderer/src/pipeline_builder.rs`.

| Criterion | How |
|---|---|
| 1 | Surfaces with base colours and uncompressed textures of known values, sampled at magnification, under a strong coloured light, in shadow, with fog, bloom and a glow: at the display's size each pixel has the sRGB bytes of the linear product, within 1. A compressed texture is compared with its decoded values |
| 2 | A material with an alpha cutoff: the holes at the pixels of the picture's holes, with the surface behind seen. Two overlapping transparent surfaces over a solid one: the blend in sorted order. The same with `Transparent::None`: no transparent surface. A sprite and a text in the world: their colours, hidden behind a nearer solid surface. If REQ-RND-081 is accepted: over a background of a contrasting colour, a blended pane of partial alpha shows the blend of its base colour with the background, a cutout pane shows the background through its holes, and a pane of full coverage with transmission 1 shows its base colour and not the background |
| 3 | Two scenes with different skies and backgrounds: the same colour where nothing is drawn |
| 4 | An object at the same pixels as in the picture, with perspective and orthographic cameras, at two render sizes and with a fixed view |
| 5 | `RenderConfig::for_2d` with a solid object, a transparent object and a sprite: only the sprite is drawn. The surface "none" with transparent objects drawn: the transparent object and the sprite |
| 6 | The test `only_the_chosen_debug_view_is_in_the_frame` with the view; the counts of a frame of a still scene with the view; `scripts/same_pictures.sh` and `vibe-benchmark counts --check tools/benchmark/counts.json` for the default configuration |

## Notes

The view serves the editor's view mode, REQ-EDITOR-298. The edges of the triangles over this picture are REQ-RND-083.

Left to G3:
- how the view is drawn: from the surface data of a deferred frame, or by drawing the surfaces again;
- whether `DebugVisualization` gets a new value, which is a change of public API and needs an accepted decision record;
- whether the view is a technique under ADR-0005. It does not define a part of the picture of a game.

Questions for the maintainer:
- Should the glow of a material be added, so that a lamp's shade shows its colour? Criterion 1 leaves it out, as it is light.
- Should the background of criterion 3 be the background of a frame without a surface, which a game chooses? Criterion 3 keeps it the same in every scene, so that colours compare across scenes.
