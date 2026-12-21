# ADR-0154: Blend thin glass one colour channel at a time

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1212) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-RND-081](../requirements/rendering/REQ-RND-081.md), REQ-RND-011, REQ-RND-040, REQ-RND-059, issue #820 |

## Context

A lamp can have a bright bulb behind a fully covered pane. The pane tints the light behind it differently in red, green and blue. A single alpha cannot express those three factors. Making the whole pane fainter would also dim its own glow. A forward surface can already use all sixteen sampled textures available on the default device.

## Options considered

- Blend two outputs from the fragment shader. This needs an optional device feature.
- Read a copy of the picture behind each part. This adds an image and copies between draws. Within one draw, overlapping triangles would see the same background.
- Write one channel per draw. Each sees the previous value of that channel, even within a draw. This costs three draws and repeats shading, but only on the affected parts.

## Decision

Use the third option for a model drawn with its own materials. Add `transmission: f32` and `transmission_texture_index: Option<usize>` to `GltfMaterial`, with defaults zero and absent. Existing exhaustive literals need those values. An entity's own `Material` still replaces the whole file material. No scene fields or file versions change.

A positive factor selects the ordinary back-to-front list, including its tie rule, even for an opaque or masked material. Test the depth of solid objects without writing depth. A mask still discards holes. Other covered samples use coverage C of one except on a blended part, which uses the base alpha product.

Keep the existing surface reflection and emission. Multiply diffuse light by one minus transmission T. For each channel let K be the linear base colour and D the fraction entering the dielectric from the existing lookup for this viewing angle and roughness. The through fraction is `q = T × (1 − metallic) × D × K`. Metals transmit nothing. Roughness changes the energy split but does not blur the background.

Write only that colour channel, with premultiplied light `C × light` and source alpha `C × (1 − q)`. The blend adds the source to the destination times one minus source alpha. The destination already contains the light scattered between the eye and the pane. Multiply that part of the pane's air and fog light by `1 − q` before blending. Its total weight becomes `C × (1 − q) + 1 − C × (1 − q) = 1`. Leave the target alpha untouched. Create these three pipelines together on their first use. Solid surfaces and ordinary blended draws need none of them.

A mapped part uses the linear alpha of the emissive texture for the red channel of the transmission picture. Neither picture needs an alpha channel of its own. The worker combines them before mip generation and compression, with white RGB when emission has no picture. Cache the pair by both picture identities. Use the transmission picture's sampling settings. An unusable transmission picture leaves the factor alone. The fourth component of the object's emission row stores the factor, negated for a combined picture. The fourth mapping component marks full coverage after the cutoff. The row size and binding layout stay the same.

## Consequences

The extra draws make large panes more expensive. A combined picture requires another import when the source images change. The transmission map is filtered to the dimensions of the emissive picture when both are present. A small emission map can therefore lose transmission detail. With no emission picture the original map size is kept.

The list sorts centres, so intersecting triangles remain a limitation. At a black texel the pane transmits nothing, but still uses the sorted path. This includes `OPAQUE` and `MASK` parts with positive transmission. The pass draws both faces and `Transparent::None` hides these parts entirely. They cast no shadows and contribute neither geometry nor emission to indirect lighting or reflection probes. There is no refraction, volume absorption or transmitted shadow.

## Verification

The generated models in `render_features/models/glass.rs` check linear light, coverage, order, texture channels and packs. The inspection in REQ-RND-081 uses the original three lamp models. Keep the demo's separate glow shapes and lights and its picture baselines until a separate review.
