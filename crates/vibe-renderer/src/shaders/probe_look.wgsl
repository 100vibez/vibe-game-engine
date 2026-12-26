// Finds the surfaces around the camera, in all directions, with rays through the scene of the rays
// of the probes (ADR-0191). `gi/probes/look.rs` reads the places back. Joined with rays/bvh.wgsl.

struct Look {
    eye: vec3<f32>,
    rays: u32,
    // How the rays are turned: each look has other directions.
    turn: vec3<f32>,
    unused_1: u32,
}

struct Found {
    place: vec3<f32>,
    // The normal, unfolded, or `NOTHING`.
    normal: u32,
}

// No normal is stored as this (`pack2x16snorm` gives no -32768).
const NOTHING: u32 = 0x80008000u;

@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var<storage, read> nodes: array<Node>;
@group(0) @binding(2) var<storage, read> triangles: array<Triangle>;
@group(0) @binding(3) var<storage, read_write> found: array<Found>;

fn bvh_accept(_triangle: u32, _barycentrics: vec2f, _mask: u32) -> bool {
    return true;
}

/// Direction of a ray. All directions are equally dense (spherical Fibonacci), and turned around
/// all axes from look to look.
fn direction_of(ray: u32) -> vec3<f32> {
    let around = 6.28318530718 * fract(f32(ray) * 0.61803398875 + look.turn.x);
    let z = 1.0 - 2.0 * (f32(ray) + look.turn.y) / f32(look.rays);
    let flat = sqrt(clamp(1.0 - z * z, 0.0, 1.0));
    return vec3<f32>(cos(around) * flat, z, sin(around) * flat);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= look.rays {
        return;
    }
    let direction = direction_of(id.x);
    let hit = walk_bvh(look.eye, direction, 0.0, FAR, 0u, false, false);
    if hit.distance >= FAR {
        found[id.x] = Found(vec3<f32>(0.0), NOTHING);
        return;
    }
    let t = triangles[hit.triangle];
    let normal = normalize(cross(t.edge1, t.edge2));
    let toward = select(normal, -normal, dot(normal, direction) > 0.0);
    found[id.x] = Found(look.eye + direction * hit.distance, pack2x16snorm(oct_encode(toward)));
}
