// A ray and its result, shared by both query implementations (REQ-RND-027).
struct Ray {
    origin: vec3f,
    minimum: f32,
    direction: vec3f,
    maximum: f32,
    mask: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

struct Hit {
    distance: f32,
    instance: u32,
    primitive: u32,
    material: u32,
    barycentrics: vec2f,
    front_face: u32,
    _pad: u32,
}

const NO_HIT: u32 = 0xffffffffu;

// The 48 bytes of the renderer's Vertex, with the packed normal across two vec4s.
struct RayVertex {
    position_normal_x: vec4f,
    normal_yz_uv: vec4f,
    tangent: vec4f,
}

struct RayInstance {
    model: mat4x4f,
    first_vertex: u32,
    first_index: u32,
    material: u32,
    mask: u32,
}

@group(RAY_SCENE_GROUP) @binding(0) var<storage, read> ray_instances: array<RayInstance>;
@group(RAY_SCENE_GROUP) @binding(1) var<storage, read> ray_vertices: array<RayVertex>;
@group(RAY_SCENE_GROUP) @binding(2) var<storage, read> ray_indices: array<u32>;
@group(RAY_SCENE_GROUP) @binding(3) var<storage, read> ray_materials: array<u32>;

fn miss(ray: Ray) -> Hit {
    return Hit(ray.maximum, NO_HIT, NO_HIT, NO_HIT, vec2f(0.0), 0u, 0u);
}

fn ray_vertex(item: RayInstance, primitive: u32, corner: u32) -> RayVertex {
    let index = ray_indices[item.first_index + primitive * 3u + corner];
    return ray_vertices[item.first_vertex + index];
}

fn world_position(item: RayInstance, primitive: u32, corner: u32) -> vec3f {
    let vertex = ray_vertex(item, primitive, corner);
    return (item.model * vec4f(vertex.position_normal_x.xyz, 1.0)).xyz;
}

// Compute the same world-space winding for both backends, including mirrored instances.
fn make_hit(ray: Ray, instance: u32, primitive: u32, distance: f32, barycentrics: vec2f) -> Hit {
    let item = ray_instances[instance];
    let a = world_position(item, primitive, 0u);
    let b = world_position(item, primitive, 1u);
    let c = world_position(item, primitive, 2u);
    let front = dot(cross(b - a, c - a), ray.direction) < 0.0;
    return Hit(distance, instance, primitive, item.material, barycentrics, u32(front), 0u);
}

// Each material record has nine words; after them, four alpha texels fit in a word.
const MATERIAL_WORDS: u32 = 9u;
const NO_COVERAGE: u32 = 0xffffffffu;

fn mapped_ray_uv(item: RayInstance, primitive: u32, corner: u32, mapping: vec4f) -> vec2f {
    let v = ray_vertex(item, primitive, corner);
    let normal = vec3f(v.position_normal_x.w, v.normal_yz_uv.xy);
    return map_vertex(v.position_normal_x.xyz, normal, v.normal_yz_uv.zw, v.tangent, item.model, mapping).uv;
}

// Apply the same edge addressing as the material sampler, before reading a packed alpha texel.
fn edge_index(i: i32, size: i32, edges: u32) -> u32 {
    if edges == 1u {
        return u32(clamp(i, 0, size - 1));
    }
    let period = select(size, 2 * size, edges == 2u);
    let wrapped = ((i % period) + period) % period;
    return u32(select(wrapped, period - 1 - wrapped, wrapped >= size));
}

fn alpha_at(offset: u32, size: vec2u, coord: vec2i, edges: u32) -> f32 {
    let x = edge_index(coord.x, i32(size.x), edges);
    let y = edge_index(coord.y, i32(size.y), edges);
    let texel = y * size.x + x;
    let word = ray_materials[offset + texel / 4u];
    return f32((word >> ((texel % 4u) * 8u)) & 255u) / 255.0;
}

// Ray queries have no screen derivatives. Both backends use an explicit LOD 0 sample
// with the source material's edge addressing and nearest/linear filter.
fn alpha_sample(offset: u32, size: vec2u, uv: vec2f, flags: u32) -> f32 {
    let edges = flags & 3u;
    // Keep integer texel addresses bounded even with large repeating UV coordinates.
    var bounded = fract(uv);
    if edges == 1u {
        bounded = clamp(uv, vec2f(0.0), vec2f(1.0));
    } else if edges == 2u {
        bounded = 1.0 - abs(fract(uv * 0.5) * 2.0 - 1.0);
    }
    let at = bounded * vec2f(size);
    if (flags & 4u) == 0u {
        return alpha_at(offset, size, vec2i(floor(at)), edges);
    }
    let pixel = at - 0.5;
    let lo = vec2i(floor(pixel));
    let weight = fract(pixel);
    let a = mix(alpha_at(offset, size, lo, edges), alpha_at(offset, size, lo + vec2i(1, 0), edges), weight.x);
    let b = mix(alpha_at(offset, size, lo + vec2i(0, 1), edges), alpha_at(offset, size, lo + vec2i(1, 1), edges), weight.x);
    return mix(a, b, weight.y);
}

fn accepts(instance: u32, primitive: u32, bary: vec2f) -> bool {
    let item = ray_instances[instance];
    let record = item.material * MATERIAL_WORDS;
    let cutoff = bitcast<f32>(ray_materials[record + 1u]);
    if cutoff <= 0.0 {
        return true;
    }
    var alpha = bitcast<f32>(ray_materials[record]);
    let offset = ray_materials[record + 2u];
    if offset != NO_COVERAGE {
        let mapping = vec4f(bitcast<f32>(ray_materials[record + 6u]), bitcast<f32>(ray_materials[record + 7u]), bitcast<f32>(ray_materials[record + 8u]), 0.0);
        let uv = mapped_ray_uv(item, primitive, 0u, mapping) * (1.0 - bary.x - bary.y)
            + mapped_ray_uv(item, primitive, 1u, mapping) * bary.x
            + mapped_ray_uv(item, primitive, 2u, mapping) * bary.y;
        let size = vec2u(ray_materials[record + 3u], ray_materials[record + 4u]);
        alpha *= alpha_sample(offset, size, uv, ray_materials[record + 5u]);
    }
    return alpha >= cutoff;
}
