// How a material places its textures on a vertex (REQ-RND-046, ADR-0041). The shaders that
// read the textures of materials begin with this file (`shader::create_material_shader`).

// The texture coordinates of a vertex, and the direction in the space of the object in which
// they grow across (xyz) with the sign of the bitangent (w), as a mesh gives its tangents.
struct MappedVertex {
    uv: vec2<f32>,
    tangent: vec4<f32>,
}

// Places the textures on a vertex. `mapping` is `texture_mapping` of the row of the object:
// how many times the textures repeat across and down (xy), and 1 or 2 in z for box coordinates.
fn map_vertex(
    position: vec3<f32>,
    normal: vec3<f32>,
    uv: vec2<f32>,
    tangent: vec4<f32>,
    model: mat4x4<f32>,
    mapping: vec4<f32>,
) -> MappedVertex {
    if mapping.z > 0.5 {
        let mapped = box_vertex(position, normal, model);
        return MappedVertex(mapped.uv * mapping.xy, mapped.tangent);
    }
    return MappedVertex(uv * mapping.xy, tangent);
}

// The maps of a material that are read at the second texture coordinate of a vertex, in the
// flags of the object above its look (REQ-ASSET-044). A map without its bit is read at the first.
const SECOND_METALLIC_ROUGHNESS: u32 = 4096u;
const SECOND_NORMAL: u32 = 8192u;
const SECOND_EMISSIVE: u32 = 16384u;
const SECOND_OCCLUSION: u32 = 32768u;

// The second texture coordinate of a vertex as the material places it: repeated as the first
// one, and the first one itself where the box gives the coordinates.
fn map_second(mapped: MappedVertex, second: vec2<f32>, mapping: vec4<f32>) -> vec2<f32> {
    if mapping.z > 0.5 {
        return mapped.uv;
    }
    return second * mapping.xy;
}

// The coordinate at which a map is read: the second one if `flags` have the bit `map`.
fn coordinate_of(first: vec2<f32>, second: vec2<f32>, flags: u32, map: u32) -> vec2<f32> {
    return select(first, second, (flags & map) != 0u);
}

// Box mapping: the position in metres along the two axes of the object that lie nearest to
// the face, which the normal of the vertex gives. Across and up are those of the faces of the
// cube of `MeshData::cube`: on the sides, up is the Y axis of the object.
fn box_vertex(position: vec3<f32>, normal: vec3<f32>, model: mat4x4<f32>) -> MappedVertex {
    // The scale of the object is the length of each axis of its matrix.
    let scale = vec3<f32>(length(model[0].xyz), length(model[1].xyz), length(model[2].xyz));
    let metres = position * scale;
    let facing = abs(normal);
    var across = vec3<f32>(select(-1.0, 1.0, normal.z >= 0.0), 0.0, 0.0);
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if facing.x >= facing.y && facing.x >= facing.z {
        across = vec3<f32>(0.0, 0.0, select(1.0, -1.0, normal.x >= 0.0));
    } else if facing.y >= facing.z {
        across = vec3<f32>(1.0, 0.0, 0.0);
        up = vec3<f32>(0.0, 0.0, select(1.0, -1.0, normal.y >= 0.0));
    }
    // Texture coordinates grow downwards in the picture.
    let uv = vec2<f32>(dot(metres, across), -dot(metres, up));
    return MappedVertex(uv, vec4<f32>(across, 1.0));
}

// A repeatable grey offset at each lattice corner, with no repeating tile.
fn grain(cell: vec2<i32>) -> f32 {
    let p = bitcast<vec2<u32>>(cell);
    var h = (p.x * 0x9e3779b9u) ^ (p.y * 0x85ebca6bu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32(h >> 8u) / 8388608.0 - 1.0;
}

// REQ-EDITOR-289: blend neighbouring samples, fading to their mean before the
// footprint of a pixel spans a cell. In particular this removes shimmer at grazing angles.
fn ground_weight(uv: vec2<f32>) -> f32 {
    let at = uv * 5.0;
    let footprint = max(length(dpdx(at)), length(dpdy(at)));
    return 1.0 - smoothstep(0.13, 0.42, footprint);
}

fn ground_colour(base: vec4<f32>, uv: vec2<f32>, mode: f32, weight: f32) -> vec4<f32> {
    if mode < 1.5 || weight == 0.0 {
        return base;
    }
    let at = uv * 5.0;
    let cell = vec2<i32>(floor(at));
    let t = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(at));
    let a = mix(grain(cell), grain(cell + vec2<i32>(1, 0)), t.x);
    let b = mix(grain(cell + vec2<i32>(0, 1)), grain(cell + vec2<i32>(1, 1)), t.x);
    // The brightest grain of the largest number would be infinite, and that times black is no number.
    let colour = min(base.rgb, vec3<f32>(3.2e38));
    return vec4<f32>(colour * (1.0 + 0.05 * weight * mix(a, b, t.y)), base.a);
}

// The normal map that is bound holds X and Y with a sign, from -1 to 1, and not from 0 to 1:
// bit 5 of the texture flags of the object (`TextureFlags::NORMAL_HAS_SIGN`). Floats of 16
// bits hold a direction so, because their finest steps are around zero, which is a level
// surface (REQ-ASSET-031, criterion 8).
const NORMAL_HAS_SIGN: u32 = 32u;

// X and Y of the direction that a normal map stores at a place, from -1 to 1. `stored` is what
// the texture gives there, and `flags` are the texture flags of the object.
fn normal_xy(stored: vec2<f32>, flags: u32) -> vec2<f32> {
    if (flags & NORMAL_HAS_SIGN) != 0u {
        return stored;
    }
    return stored * 2.0 - 1.0;
}

// The light that a thin surface passes to its far side (REQ-RND-154). It takes the place of
// the light that a surface sends out: in the row of the object, whose strength of emission is
// then zero, and in the slot of the emissive texture. The bits are those of `TextureFlags`.
const IS_THIN: u32 = 128u;
const THROUGH_HAS_COLOUR: u32 = 65536u;
const THROUGH_HAS_SHARE: u32 = 131072u;

/// The share of the light that a thin surface passes, by colour: that of the row, times the
/// colour of the picture, its alpha, or both, as the flags say. Zero for another surface.
fn light_through(row: vec3<f32>, picture: vec4<f32>, flags: u32) -> vec3<f32> {
    if (flags & IS_THIN) == 0u {
        return vec3<f32>(0.0);
    }
    let colour = select(vec3<f32>(1.0), picture.rgb, (flags & THROUGH_HAS_COLOUR) != 0u);
    let share = select(1.0, picture.a, (flags & THROUGH_HAS_SHARE) != 0u);
    // Above 1 is only the share of a row with a tint. A surface passes no more than all light.
    return min(row * colour * share, vec3<f32>(1.0));
}

/// The colour of a surface with its picture (rgb) and its alpha: at most white, however it is lit
/// (REQ-RND-172). A surface sends back no more light than arrives, and the surface data of deferred
/// lighting holds no more.
fn up_to_white(colour: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(min(colour.rgb, vec3<f32>(1.0)), colour.a);
}
