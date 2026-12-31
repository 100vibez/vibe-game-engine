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

## Decision

- **`Tint { color: Vec3 }` is a public component of `vibe-renderer`** (option 1), with `Tint::new` and `Tint::factor`. Scene files have it under the name `Tint`, and the editor shows a colour.
- **`ModelUniformPbr::tint` writes it into the row of an object**, after `set_light_through`: it multiplies the colour, and the share that a thin surface passes. The glow and the alpha stay.
- **Numbers above 1 are allowed, and the product with the picture ends at white** (option 2), for what is reflected and for what passes. The shaders do it after they have read the pictures. A colour that is cut before its picture is read would be darker than the tint says.
- **A flag of the row, `TextureFlags::ENDS_AT_WHITE`, says that a tint other than white is in it.** Such a row is cut, also when only the material is brighter than white and the tint darkens it. Without a tint, or with a white one, a row is drawn as before, to the byte, also one whose own colour is above 1.
- **A channel that is negative or not finite counts as 1, and is written as 1.** JSON has no word for such a number, and one channel would make the component unreadable.
- **What the surfaces send back is compared by entity and part** to find out whether a reflection probe has to be drawn again, with the light that passes. All levels of detail are compared, as a probe chooses its levels by itself. The order of the objects changes when an entity gets or loses a component, so it says nothing.

## Consequences

- The colour of the row has no room left for a meaning above 1. A row with a tint is not a material that sends back more than arrives.
- Bounced light has the mean colour of a picture times the tint, cut at white. Where a part of a picture is cut, its mean is a little brighter there than in the picture on the screen.
- `objects/changes.rs` compares places and shapes, and `objects/part_lights.rs` the light. A new kind of light of a surface has to be added to `light_of` there.
- A material whose own colour is above 1 gets darker in forward lighting as soon as it has a tint that is not white. In deferred lighting it ended at white already.
- Adding a white `Tint` draws no probe again. Before, it could, as the order of the objects changed.

## Evidence

`crates/vibe-renderer/src/tint.rs`, `pbr/through.rs`, `shaders/texture_mapping.wgsl` and `objects/part_lights.rs`; the tests that REQ-RND-172 names.
