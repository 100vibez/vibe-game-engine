// Measures the light that arrives at probes, with rays through a simplified copy of the
// scene. `probes.wgsl` and `probe_common.wgsl` are added to
// the end.

const PI: f32 = 3.14159265359;
struct DirectionalLight {
    direction: vec4<f32>,
    color: vec4<f32>,
}

// A point or spot light. NOTE: This struct must match LampUniform in light_uniform.rs exactly!
struct Lamp {
    // Place (xyz) and range (w)
    position: vec4<f32>,
    direction: vec4<f32>,
    // Light (rgb), and the first layer of its shadow maps plus one (w), or 0
    color: vec4<f32>,
    // Cosines of the inner and outer angle, 1 for shadow maps in six directions, and the
    // number of the set of objects that it shines through plus one, or 0 for none
    cone: vec4<f32>,
}

// NOTE: This struct must match LightingUniform in light_uniform.rs exactly!
struct LightingUniform {
    ambient_color: vec4<f32>,
    directional_lights: array<DirectionalLight, 4>,
    num_directional: u32,
    num_lamps: u32,
    // The factor that all light was multiplied by, from the exposure of the camera
    exposure: f32,
    _padding: u32,
    // First distance, slices for each factor of e, and the distance of the last lamp
    clusters: vec4<f32>,
}

const MAX_LAMPS_PER_RAY: u32 = 64u;

@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read> probe_states: array<ProbeState>;
@group(0) @binding(2) var probe_light: texture_2d_array<f32>;
@group(0) @binding(3) var probe_depth: texture_2d_array<f32>;
@group(0) @binding(4) var probe_sampler: sampler;
@group(0) @binding(5) var<storage, read> probe_volumes: array<ProbeVolume>;
@group(1) @binding(0) var<storage, read> nodes: array<Node>;
@group(1) @binding(1) var<storage, read> triangles: array<Triangle>;
// Light that arrives, as the probes store it (rgb), and distance (a). The distance is negative for a back.
@group(1) @binding(2) var<storage, read_write> rays: array<vec4<f32>>;
@group(1) @binding(3) var<uniform> lighting: LightingUniform;
@group(1) @binding(4) var sky: texture_cube<f32>;
@group(1) @binding(5) var sky_sampler: sampler;
@group(1) @binding(6) var<storage, read> lamps: array<Lamp>;
// Words of a set, then the sets of objects that lamps shine through, one bit for each object.
@group(1) @binding(7) var<storage, read> skipped: array<u32>;

struct Hit {
    distance: f32,
    triangle: u32,
    // Whether the ray came from behind.
    is_back: bool,
}

// Every triangle is accepted, with an exclusive far end, but for the objects of the set
// `skip` - 1, which throw no shadow of a lamp (REQ-RND-090). The exact ray backend uses its
// own material/mask policy.
fn bvh_accept(triangle: u32, _barycentrics: vec2f, skip: u32) -> bool {
    if skip == 0u {
        return true;
    }
    let object = triangles[triangle].instance;
    let word = skipped[1u + (skip - 1u) * skipped[0] + object / 32u];
    return ((word >> (object % 32u)) & 1u) == 0u;
}

fn trace(origin: vec3<f32>, direction: vec3<f32>, limit: f32, any_hit: bool, skip: u32) -> Hit {
    let hit = walk_bvh(origin, direction, 0.0, limit, skip, any_hit, false);
    return Hit(hit.distance, hit.triangle, hit.is_back);
}

/// Numbers that look random (PCG, Jarzynski and Olano 2020).
fn random(seed: u32) -> f32 {
    let state = seed * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32((word >> 22u) ^ word) / 4294967296.0;
}

/// Weakening of a lamp with the distance, the same as in the picture.
fn lamp_falloff(distance: f32, range: f32) -> f32 {
    let ratio = distance / max(range, 1e-4);
    let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
    return window * window / (distance * distance + 0.0001);
}

fn sum_of(color: vec3<f32>) -> f32 {
    return color.r + color.g + color.b;
}

/// Light from the sun and from lamps that arrives at a place.
fn direct_light(position: vec3<f32>, normal: vec3<f32>, seed: u32) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    for (var i = 0u; i < min(lighting.num_directional, 4u); i = i + 1u) {
        let to_light = -normalize(lighting.directional_lights[i].direction.xyz);
        let facing = dot(normal, to_light);
        if facing > 0.0 && trace(position, to_light, FAR, true, 0u).distance >= FAR {
            light += lighting.directional_lights[i].color.rgb * facing;
        }
    }

    // One ray for all lamps. The lamp is chosen by chance, and bright ones more often, so
    // that the average over many rays is right (reservoir sampling).
    var chosen = vec3<f32>(0.0);
    var chosen_place = vec3<f32>(0.0);
    var chosen_skip = 0u;
    var total = 0.0;
    // With very many lamps, a part of them has to be enough for one ray.
    let asked = min(lighting.num_lamps, MAX_LAMPS_PER_RAY);
    let first = u32(random(seed) * f32(lighting.num_lamps));
    for (var i = 0u; i < asked; i = i + 1u) {
        let lamp = lamps[(first + i) % lighting.num_lamps];
        let place = lamp.position;
        let angle = dot(normalize(position - place.xyz), lamp.direction.xyz);
        let cone = clamp((angle - lamp.cone.y) / max(lamp.cone.x - lamp.cone.y, 1e-4), 0.0, 1.0);
        let color = lamp.color.rgb * cone * cone;
        let to_light = place.xyz - position;
        let distance = length(to_light);
        let facing = max(dot(normal, to_light / max(distance, 1e-4)), 0.0);
        let arrives = color * lamp_falloff(distance, place.w) * facing;
        let weight = sum_of(arrives);
        total += weight;
        if weight > 0.0 && random(seed + (i + 1u) * 7919u) * total <= weight {
            chosen = arrives / weight;
            chosen_place = place.xyz;
            chosen_skip = u32(lamp.cone.w);
        }
    }
    if total > 0.0 {
        let to_light = chosen_place - position;
        let distance = length(to_light);
        if trace(position, to_light / distance, distance * 0.99, true, chosen_skip).distance >= FAR {
            light += chosen * total * f32(lighting.num_lamps) / f32(asked);
        }
    }
    return light;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let total = probe_grids.now.update_count * probe_grids.now.rays;
    let slot = id.x;
    if slot >= total {
        return;
    }
    let ray = slot % probe_grids.now.rays;
    let order = (probe_grids.now.first_probe + slot / probe_grids.now.rays) % measured_probes();
    let index = probe_in_order(order);
    let place = probe_place(index);
    let state = probe_states[index];
    let offset = select(state.offset, vec3<f32>(0.0), begins_anew(state, index));
    let origin = probe_position(place, offset);
    // The number of this measurement of the probe chooses the turn of its rays and the lamps
    // that they look at, so that they do not depend on the frame in which it is made.
    let measured = measurement(index);

    let direction = ray_direction(ray, ray_turn(measured));
    let hit = trace(origin, direction, FAR, false, 0u);
    // The probes keep their light without the exposure of the camera (ADR-0140).
    let stored = 1.0 / (PROBE_LIGHT_UNIT * probe_grids.exposure);
    if hit.distance >= FAR {
        rays[slot] = vec4<f32>(textureSampleLevel(sky, sky_sampler, direction, 0.0).rgb * stored, FAR);
        return;
    }
    if hit.is_back {
        // The probe is inside of something, or sees the inside of it. A back at distance 0
        // keeps its sign.
        rays[slot] = vec4<f32>(0.0, 0.0, 0.0, -max(hit.distance, TOUCHING));
        return;
    }
    let t = triangles[hit.triangle];
    let normal = normalize(cross(t.edge1, t.edge2));
    let position = origin + direction * hit.distance + normal * 0.002 * place.spacing;
    let albedo = unpack4x8unorm(t.albedo).rgb;
    let seed = (index * probe_grids.now.rays + ray) * 31u + measured * 1013u;
    let direct = direct_light(position, normal, seed);
    // What the probes measured before brings light that has bounced more often.
    let bounced = light_from_probes(position, normal, -direction, normal, normal);
    let light = t.emissive * lighting.exposure + albedo * (direct / PI + bounced.first);
    // Not more than the probes can store.
    rays[slot] = vec4<f32>(min(light * stored, vec3<f32>(65504.0)), hit.distance);
}
