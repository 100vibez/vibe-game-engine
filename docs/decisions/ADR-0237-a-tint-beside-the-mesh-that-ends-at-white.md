# ADR-0237: A tint is a component beside the mesh, and its product ends at white

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-31 |
| Serves | [REQ-RND-172](../requirements/rendering/REQ-RND-172.md), issue #1749 |
| Rests on | [ADR-0225](ADR-0225-light-through-thin-surfaces-in-the-place-of-the-emission.md) |

## Context

A wood is a few tree models that are placed hundreds of times, and each placement shows that it is a copy. A placement needs a colour of its own, and the placements still have to be drawn together.

## Options considered

Where the colour lives:

1. **A component of its own, `Tint`, on the entity with the mesh.** It multiplies the colours of every part. It goes into the values of an object, which the draw reads by its row, so placements with different tints stay in one draw.
2. **A field of `Material`.** A `Material` on an entity replaces every material of its model, and with them the bark and the leaves. A material is also a part of what decides which objects are drawn together.
3. **A field of `Mesh`.** The mesh says which triangles are shown and is compared to find out whether they changed. Every scene file with a mesh would get a field that few need.
4. **A model file for each colour.** Works today. Nothing is shared: memory, and a draw for each tree.

What happens above 1:

1. **Refuse numbers above 1.** One rule for both ways to light. A material that is too dark for a placement could then not be made brighter.
2. **Allow them, and end the product at white in both ways to light.** A surface sends back no more light than arrives.
3. **Allow them without an end.** The surface data of deferred lighting has eight bits for each colour, from 0 to 1. Forward and deferred lighting would show two pictures.

Which colours end at white. Deferred lighting ends them all there already, as its surface data holds no more:

1. **Those with a tint that is not white.** A material above white then gets darker in one step as soon as its tint is a little off white.
2. **Those with a number above 1 in the tint.** The same step, on the other side of white.
3. **All of them.** No step, and both ways to light give a surface the same colour. A material above white changes in forward lighting, also without a tint.
4. **None above the brighter of white and the colour of the material.** No step, and nothing changes without a tint. The two ways to light stay different for such a material, and the row needs room for its colour beside the product.

## Decision

Which colours end at white was decided by the coordinator on 1 January 2027, on the word of the maintainer to do as they think best. The maintainer judges what it looks like.

- **`Tint { color: Vec3 }` is a public component of `vibe-renderer`** (option 1), with `Tint::new` and `Tint::factor`. Scene files have it under the name `Tint`, and the editor shows a colour.
- **`ModelUniformPbr::tint` writes it into the row of an object**, after `set_light_through`: it multiplies the colour, and the share that a thin surface passes. The glow and the alpha stay.
- **Numbers above 1 are allowed, and the product with the picture ends at white** (option 2), for what is reflected and for what passes. The shaders do it after they have read the pictures. A colour that is cut before its picture is read would be darker than the tint says.
- **Every colour of a surface ends at white, with a tint or without** (option 3 of the last list), in the same way in deferred and in forward lighting, in the view without light, for what is seen through, for the water of `LevelWater`, and for a text that the scene lights. `light_of` in `shaders/surface/shared.wgsl` does it for every surface that is lit with it. White is the linear colour 1, before any light.
- **A channel that is negative or not finite counts as 1, and is written as 1.** JSON has no word for such a number, and one channel would make the component unreadable.
- **What the surfaces send back is compared by entity and part** to find out whether a reflection probe has to be drawn again, with the light that passes. All levels of detail are compared, as a probe chooses its levels by itself. The order of the objects changes when an entity gets or loses a component, so it says nothing.

### Where a colour ends at white

**The rule for the next surface:** light it through `light_of` in `shaders/surface/shared.wgsl`, or ask `at_most_white` there for its colour yourself.

| Shader that reads a base colour | Where it ends |
|---|---|
| `surface/forward.wgsl`, `surface/deferred.wgsl`, `surface/text.wgsl` for a text that the scene lights, and level water without a mirrored view | `light_of` |
| `surface/level_water.wgsl`, which also lights itself | `at_most_white`, at its vertices |
| `surface/text.wgsl`, for the same text in the debug views without light and with wires, which return before `light_of` | `at_most_white`. Before this decision they had no end either |
| `gbuffer.wgsl`, before the share for reflections is mixed; `glow_beside.wgsl`, for a pane in front of a glow; `material_debug.wgsl`, the view without light | `up_to_white` in `texture_mapping.wgsl` |
| Reflections of the screen | They read the colour that `gbuffer.wgsl` has ended |
| Bounced light and the open sky | The colour is packed into 8 bits from 0 to 1 (`gi/bvh.rs`) |
| Shadows, motion, depth, overdraw and wireframe | They read only places and the alpha |
| Sprites, a text that shines, the unlit pipeline | Not lit by the scene: their colour is their light |

Not covered: the small pictures of models in the editor (`mesh_thumbnail.wgsl` of `vibe-editor`). They are a preview with lamps of their own and a soft end, and not a lit surface of a game.

## Consequences

- The colour of the row has no room left for a meaning above 1. A row with a tint is not a material that sends back more than arrives.
- Bounced light has the mean colour of a picture times the tint, cut at white. Where a part of a picture is cut, its mean is a little brighter there than in the picture on the screen.
- `objects/changes.rs` compares places and shapes, and `objects/part_lights.rs` the light. A new kind of light of a surface has to be added to `light_of` there.
- A material whose own colour is above 1 gets darker in forward lighting than before, also without a tint, and so does one that is seen through in a deferred scene. A part of a metal above 1 mirrors less in deferred lighting, where the mirrored share was mixed from the colour before its end. The pattern of a ground that is almost white loses its brightest grains in forward lighting. Level water above 1, and a lit text above 1, get darker in both ways of lighting. What should shine has an emission.
- Adding a white `Tint` draws no probe again. Before, it could, as the order of the objects changed.

## Evidence

`crates/vibe-renderer/src/tint.rs`, `pbr/through.rs`, `shaders/texture_mapping.wgsl`, `shaders/surface/level_water.wgsl` and `objects/part_lights.rs`; the tests that REQ-RND-172 names.
