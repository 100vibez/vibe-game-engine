# ADR-0235: Layers of ground are mixed in the G-buffer pass alone, near the camera

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-30 |
| Serves | [REQ-RND-167](../requirements/rendering/REQ-RND-167.md), issue #1305 |
| Rests on | [ADR-0192](ADR-0192-a-material-hides-the-repeats-of-its-textures.md) |

## Context

- A bank beside a road has one baked picture for its colour. Over 120 m it has 34 pixels for each metre, and the eye of a driver is 3 m away.
- Scans of ground have 320 to 640 pixels for each metre, over 1.6 to 3.2 m. Baked into a unique picture of a whole route they would need hundreds of times the memory.
- The terrain (#1620) needs the same mixing, and it must meet the meshes beside it without a seam.

## Options considered

1. **More pixels in the baked picture.** Four times the density is sixteen times the memory, and still a fraction of what a scan has.
2. **Layers in every pass that draws a surface**: the G-buffer, forward lighting, reflection probes, bounced light, rays, the mirrored view. Each needs a version of its shader and the textures bound.
3. **Layers in the G-buffer pass alone, and the baked maps everywhere else.** The others draw small, blurred or far pictures, for which the baked maps are dense enough.

## Decision

Option 3.

- **The baked maps stay.** They are what is seen far away, at the level Low and in every other pass. A file with layers is drawn right by a program that does not know them.
- **A set is one object on the GPU**: two arrays of textures, the colour with the height in its alpha, and the detail with X and Y of the normal, the roughness and the occlusion. It is found by its pictures and metres, so meshes that name the same ones share it. The arrays are filled by copies from the single textures, which the importer has compressed and made smaller already.
- **The detail is a kind of texture of its own** (`GroundDetail`). In its smaller sizes the length that the mean of the normals loses goes into the roughness, as ADR-0098 does for the maps of a material.
- **One function mixes**, `ground_look` in `shaders/ground_layers.wgsl`. It takes shares, layers, a place in metres and how the place changes across a pixel. It gives colour, roughness, occlusion and the lean of the normal, and knows no mesh.
- **Shares and heights decide together.** The top of a layer is its share plus its height. The height counts from the mean of its own scan, or the scan that lies highest in its range would cover more than its share. In a flat model of the first set, with the mean shares of its mask, one took 67 % of the ground for 31 %, and 37 % with this rule. What lies more than 0.05 below the highest is not seen, so nearly every pixel shows one scan. With 0.2 the scans blurred into each other and no single leaf was left. The weight has the share in it once more, so that a layer whose share goes to zero ends with nothing.
- **The tone comes from the bake.** The colour is divided by the mean of the mixture there, which the shares give, and multiplied by the baked colour three sizes down. Divided by the mean of the layer that is on top, moss and earth would both get the brown of the bake. A scan has one tone everywhere, and the bake knows where the ground is wet, dark or worn. Without it a bank with layers was clearly paler than the baked bank beside it. The material says how much of it to take.
- **The shader has a version with layers and one without.** Materials without layers do not pay, and the pipelines with layers are made when the first such object is drawn. The reach and the number of layers are constants of the pipeline.

## Consequences

- A mirror, a puddle and a reflection probe show the baked maps, also of ground that is close.
- The single textures of the layers stay on the GPU beside the arrays, so a set takes its memory twice.
- `DrawObject` has a second group of textures, and a batch ends where it changes.
- The place in metres is the second set of coordinates. If the baked maps repeat over it with a transform, the engine takes that transform back for the layers.

## Cost

Measured on 30 December 2026 on an Apple M5 at 1920 × 1080, release build, a wooded road where 50 m of one bank have a set of five layers. The same scene with and without the layers in turns, three rounds at High and two at Medium. Medians of the time of the G-buffer pass on the GPU:

| Eye | Baked, High | Layers, High | Baked, Medium | Layers, Medium |
|---|---|---|---|---|
| In the seat of a car: the bank is a sliver | 3.31 ms | 3.45 ms | 3.26 ms | 3.35 ms |
| Behind the car | 3.42 ms | 3.59 ms | 3.50 ms | 3.57 ms |
| Low over the verge | 2.49 ms | 3.00 ms | 2.53 ms | 2.93 ms |

- From the low eye the layers cost 0.5 ms at High and 0.4 ms at Medium, where they change about a sixth of the picture. Ground that fills more of it costs more, which is not measured.
- Whole frames differ by 0.1 to 0.3 ms from the seat and from behind the car at High. From the low eye the frames of one version differ by 0.7 ms among themselves, so they say nothing there.
- The arrays of five layers of 1024 pixels are 14 MB by their size in blocks, and the single textures beside them the same again. This is calculated.

## Evidence

`crates/vibe-renderer/src/ground_layers.rs`, `crates/vibe-renderer/src/shaders/ground_layers.wgsl`, `gbuffer_ground.wgsl`, `crates/vibe-engine/tests/render_features/ground_layers.rs`.
