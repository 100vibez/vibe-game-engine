# ADR-0041: A material places its textures at their size in metres on a scaled box

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#679) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-046. Issue #660 |

## Context

The levels of the demo are built from cubes that are scaled: the floor of the courtyard is 17 by 31 metres and 1 metre high, its walls are 0.5 metres thick and 4 metres high. The fetched materials of the demo (#612) are photographs of a few metres of concrete, metal and planks, made to repeat.

A material reads its textures at the texture coordinates of the mesh. The cube of `MeshData::cube` has coordinates from 0 to 1 on each face, so one picture is stretched over the whole floor, and over a wall 17 metres wide and over its end 0.5 metres wide alike. A material had no way to change that.

What a solution has to give:

- The same size of the picture on every face of one box, although its three axes have different scales. A floor seen from the player is mostly its top, but its edges and the ends of walls are seen too.
- No value to set again when the box is scaled in the editor.
- Textures that stay on a box that moves, such as a door or a crate.
- Normal maps that light the right side of a bump, and holes of masked materials that are the same in the picture, in shadows and in the motion of the picture.
- Nothing changes for a material that does not ask for it.

## Options considered

1. **A scale and an offset of the texture coordinates in the material**, as the glTF extension `KHR_texture_transform` has. Simple, and right for a model whose coordinates are laid out by hand. But it cannot give one size to faces of different sizes: one value for the floor fits its top or its edges, never both. And the value depends on the scale of the entity, so it would have to be set again with each change of the scale.
2. **A mesh for each scaled box, with coordinates in metres.** The meshes of primitives are shared by all entities and the scale is in the transform. A mesh for each scale would end the sharing and the batching of the cubes of a level, and each drag of the scale in the editor would make a new mesh.
3. **A planar projection in world space**, by the axis nearest to the normal. Neighbouring boxes would join without a seam. But the textures of a box that moves would slide over it.
4. **A box projection in the space of the object, in metres, for each vertex.** The vertex shader takes the position of the vertex in the object, multiplies it by the scale of the object (the length of each axis of its matrix), and keeps the two axes nearest to the normal of the vertex. The tangent is the axis across. For the flat faces of boxes and planes this is exact; for a face whose corners point different ways, the texture is stretched between them.
5. **Triplanar mapping**, which reads each texture three times, once along each axis, and blends by the normal for each pixel (Geiss, "Generating Complex Procedural Terrains Using the GPU", GPU Gems 3, 2007, chapter 1). Right for round shapes such as rocks and terrain. On a box it gives what option 4 gives, at three times the reads of five textures, and normal maps need a blend of three tangent frames.

## Decision

Option 4, with the scale of option 1 for both: a material gets two fields.

- **`texture_mapping`**: `Mesh` (the default, as before) or `Box`.
- **`uv_scale`**: how many times the textures repeat over one unit of their coordinates, across and down. With `Mesh` the unit is the coordinates of the mesh from 0 to 1, with `Box` one metre. Default 1 and 1.

The faces of `Box` are oriented as those of the cube of `MeshData::cube`: on the four sides up in the picture is +Y of the object, across goes around the box; on the top and the bottom across is +X. The coordinates are 0 at the centre of the object.

The vertex shaders that read the textures of materials (the G-buffer, forward lighting, the depth of shadows and the motion of masked objects) call one function, `map_vertex` in `shaders/texture_mapping.wgsl`, which `shader::create_material_shader` puts before them. So the holes of a masked material are the same in the picture, in its shadow and in its motion.

The row of an object on the GPU (`ModelUniformPbr`) gets a fifth vector, `texture_mapping`: the scale across and down, and the mapping. The row grows from 256 to 272 bytes. The two free numbers in the row (`emissive_color.w` and `texture_params.w`) would have held the scale, with the mapping as a sixth bit of the flags, without growing it; the setting would then be spread over two vectors that mean other things, and the next setting of a material would find no room. 16 bytes for each object are sent when the object changes. Of the counts of `tools/benchmark/counts.json`, only the bytes sent in the first frame change, by exactly that: 40,016 bytes for the 2,501 objects of each generated scene.

The names are for the maintainer to choose: `TextureMapping` with `Mesh` and `Box`, and the fields `texture_mapping` and `uv_scale` of `Material`, all in `vibe-renderer`.

## Consequences

- A level of scaled boxes shows its materials at their size, and a box can be scaled in the editor without another change.
- The editor offers the mapping as a choice and the scale as two numbers in the Inspector, from the description of `Material` (ADR-0028).
- Scenes without the fields read the defaults, and draw as before.
- A material of a model can use the scale too; models are drawn with the materials of their file (`ModelPart`), so this needs a way to change those, which does not exist yet.

## Not decided here

- Triplanar mapping, for round meshes, as a third value of `texture_mapping`.
- Mapping in world space, for boxes that are joined without a seam.
- An offset and a turn of the texture coordinates.
