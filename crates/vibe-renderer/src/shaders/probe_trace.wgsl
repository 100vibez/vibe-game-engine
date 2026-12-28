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
@group(0) @binding(5) var<storage, read> probe_tables: ProbeTables;
@group(1) @binding(0) var<storage, read> nodes: array<Node>;
@group(1) @binding(1) var<storage, read> triangles: array<Triangle>;
// The list of the probes that are measured (`probe_turns.wgsl`), and after it the rays: light that
// arrives, as the probes store it (rgb), and distance (a). The distance is negative for a back.
@group(1) @binding(2) var<storage, read_write> rays: array<vec4<f32>>;
@group(1) @binding(3) var<uniform> lighting: LightingUniform;
@group(1) @binding(4) var sky: texture_cube<f32>;
@group(1) @binding(5) var sky_sampler: sampler;
@group(1) @binding(6) var<storage, read> lamps: array<Lamp>;
// Words of a set, then the sets of objects that lamps shine through, one bit for each object.
@group(1) @binding(7) var<storage, read> skipped: array<u32>;

// The tree of the glowing triangles (`glow_table`, gi/glow.rs).
@group(1) @binding(8) var<storage, read> glows: array<vec4<u32>>;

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

/// What a ray hits in the scene whose first box is `scene`.
fn trace(scene: u32, origin: vec3<f32>, direction: vec3<f32>, limit: f32, any_hit: bool, skip: u32) -> Hit {
    let hit = walk_bvh_from(scene, origin, direction, 0.0, limit, skip, any_hit, false);
    return Hit(hit.distance, hit.triangle, hit.is_back);
}

/// Numbers that look random (PCG, Jarzynski and Olano 2020).
fn random_bits(seed: u32) -> u32 {
    let state = seed * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn random(seed: u32) -> f32 {
    return f32(random_bits(seed)) / 4294967296.0;
}

/// Number `turn` of a row that fills the space from 0 to 1 evenly, in steps of `step` 2^-32. The
/// row starts anywhere, by `seed`. In whole numbers it stays exact however large `turn` is.
fn evenly(seed: u32, turn: u32, step: u32) -> f32 {
    return f32((random_bits(seed) + turn * step) >> 8u) / 16777216.0;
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

/// Whose light a ray brings: that at rest, or that of a layer.
struct Whose {
    // Its lights in the list: the first, how many, and how many suns, which come first.
    lights: vec3<u32>,
    // The first box of its scene of the rays.
    scene: u32,
    // Which light the probes give that the ray finds (`rays_read`), and which one besides, or -1.
    read: i32,
    also: i32,
    // Whether the sky and what glows belong to it.
    is_rest: bool,
}

fn at_rest() -> Whose {
    return Whose(probe_grids.lights_of[0].xyz, probe_grids.older_scene, LAST_LAYER, -1, true);
}

fn of_layer(layer: u32) -> Whose {
    return Whose(probe_grids.lights_of[1u + layer].xyz, 0u, LAST_LAYER + 1 + i32(layer), -1, false);
}

/// The light at rest and that of layer 0 together: all light but that of newer changes, in the scene
/// as it is now.
fn with_the_change() -> Whose {
    return Whose(probe_grids.lights_of[1u + LAYERS].xyz, 0u, LAST_LAYER, LAST_LAYER + 1, true);
}

/// Light from suns and lamps that arrives at a place. That of a layer can be less than nothing.
fn direct_light(whose: Whose, position: vec3<f32>, normal: vec3<f32>, seed: u32) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    let first_lamp = whose.lights.x + whose.lights.z;
    let count = whose.lights.y - whose.lights.z;
    for (var i = whose.lights.x; i < first_lamp; i = i + 1u) {
        let to_light = -normalize(lamps[i].direction.xyz);
        let facing = dot(normal, to_light);
        if facing > 0.0 && trace(whose.scene, position, to_light, FAR, true, 0u).distance >= FAR {
            light += lamps[i].color.rgb * facing;
        }
    }
    if count == 0u {
        return light * lighting.exposure;
    }

    // One ray for all lamps. The lamp is chosen by chance, and bright ones more often, so
    // that the average over many rays is right (reservoir sampling).
    var chosen = vec3<f32>(0.0);
    var chosen_place = vec3<f32>(0.0);
    var chosen_skip = 0u;
    var total = 0.0;
    // With very many lamps, a part of them has to be enough for one ray.
    let asked = min(count, MAX_LAMPS_PER_RAY);
    let first = u32(random(seed) * f32(count));
    for (var i = 0u; i < asked; i = i + 1u) {
        let lamp = lamps[first_lamp + (first + i) % count];
        let place = lamp.position;
        let angle = dot(normalize(position - place.xyz), lamp.direction.xyz);
        let cone = clamp((angle - lamp.cone.y) / max(lamp.cone.x - lamp.cone.y, 1e-4), 0.0, 1.0);
        let color = lamp.color.rgb * cone * cone;
        let to_light = place.xyz - position;
        let distance = length(to_light);
        let facing = max(dot(normal, to_light / max(distance, 1e-4)), 0.0);
        let arrives = color * lamp_falloff(distance, place.w) * facing;
        let weight = sum_of(abs(arrives));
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
        if trace(whose.scene, position, to_light / distance, distance * 0.99, true, chosen_skip).distance >= FAR {
            light += chosen * total * f32(count) / f32(asked);
        }
    }
    return light * lighting.exposure;
}

/// What the probes measured last brings light that has bounced more often.
fn bounced_light(whose: Whose, position: vec3<f32>, normal: vec3<f32>, direction: vec3<f32>) -> ProbeLight {
    rays_read = whose.read;
    var light = light_from_probes(position, normal, -direction, normal, normal);
    if whose.also >= 0 {
        rays_read = whose.also;
        light.first += light_from_probes(position, normal, -direction, normal, normal).first;
    }
    return light;
}

/// How often a ray goes on where no probes are.
const STEPS_BEYOND: u32 = 3u;

/// A direction away from a surface, more often along its normal, as a matt surface takes light.
fn matt_direction(normal: vec3<f32>, seed: u32) -> vec3<f32> {
    let z = 1.0 - 2.0 * random(seed);
    let around = 2.0 * PI * random(seed + 15485863u);
    let flat = sqrt(max(1.0 - z * z, 0.0));
    let away = normal + vec3<f32>(cos(around) * flat, sin(around) * flat, z);
    return select(normalize(away), normal, dot(away, away) < 1e-6);
}

/// Light that arrives at a place that no probes cover: the ray goes on by chance until it finds
/// the sky or a place that probes cover. A closed room is dark there, and open ground is lit.
fn light_beyond_probes(whose: Whose, from_place: vec3<f32>, from_normal: vec3<f32>, spacing: f32, seed: u32) -> vec3<f32> {
    var position = from_place;
    var normal = from_normal;
    var light = vec3<f32>(0.0);
    var left = vec3<f32>(1.0);
    for (var i = 0u; i < STEPS_BEYOND; i = i + 1u) {
        let turn = seed + (i + 1u) * 104729u;
        let direction = matt_direction(normal, turn);
        let hit = trace(whose.scene, position, direction, FAR, false, 0u);
        if hit.distance >= FAR {
            if whose.is_rest {
                light += left * textureSampleLevel(sky, sky_sampler, direction, 0.0).rgb;
            }
            return light;
        }
        if hit.is_back {
            return light;
        }
        let t = triangles[hit.triangle];
        normal = normalize(cross(t.edge1, t.edge2));
        position += direction * hit.distance + normal * 0.002 * spacing;
        left *= unpack4x8unorm(t.albedo).rgb;
        let probes = bounced_light(whose, position, normal, direction);
        light += left * (direct_light(whose, position, normal, turn + 1299709u) / PI + probes.first * probes.trust);
        left *= 1.0 - probes.trust;
        if probes.trust >= 1.0 {
            return light;
        }
    }
    return light;
}

/// Rays of a probe for each unit of solid angle.
fn by_chance() -> f32 {
    return f32(probe_grids.now.rays) / (4.0 * PI);
}

/// How much a node of the tree of glowing triangles counts in the choice: about the light
/// that it sends to a place.
fn glow_weight(place: vec3<f32>, node: u32) -> f32 {
    let about = bitcast<vec4<f32>>(glows[2u * node]);
    let away = about.xyz - place;
    return about.w / (dot(away, away) + bitcast<f32>(glows[2u * node + 1u].x));
}

/// The chance that the choice falls on a leaf.
fn glow_chance(place: vec3<f32>, leaf: u32) -> f32 {
    var chance = 1.0;
    for (var node = leaf; node > 1u; node = glows[2u * node + 1u].w) {
        let weight = glow_weight(place, node);
        chance *= weight / (weight + glow_weight(place, node ^ 1u));
    }
    return chance;
}

/// One ray to a point of a glowing body. The rays that go anywhere find such bodies too:
/// both count with weights that add up to one (balance heuristic, Veach 1995).
fn look_at_glow(slot: u32) {
    let probe = slot / GLOW_RAYS;
    if probe >= chosen_probes() {
        return;
    }
    let row = glows_of_slot(probe) + 2u * (slot % GLOW_RAYS);
    rays[row] = vec4<f32>(0.0);
    rays[row + 1u] = vec4<f32>(0.0);
    if glows[0].x == 0u {
        return;
    }
    let index = probe_in_slot(probe);
    let state = probe_states[index];
    if valid_samples(state, index) >= probe_grids.rounds || probe_grids.older_scene != 0u {
        // What glows belongs to the light at rest, and that is known. These rays do not know what
        // glows in an older scene; the others find it there.
        return;
    }
    let offset = select(state.offset, vec3<f32>(0.0), begins_anew(state, index));
    let origin = probe_position(probe_place(index), offset);
    // Numbers that fill the space evenly from one measurement to the next (R3, Roberts 2018).
    let turn = measurement(index) * GLOW_RAYS + slot % GLOW_RAYS;
    let u = vec3<f32>(
        evenly(index * 3u, turn, 3518319097u),
        evenly(index * 3u + 1u, turn, 2882110316u),
        evenly(index * 3u + 2u, turn, 2360945670u),
    );

    // Down the tree. What is left of the number after a choice chooses again.
    var left = u.x;
    var node = 1u;
    var chosen = 1.0;
    loop {
        let half = glows[2u * node + 1u].y;
        if half == 0u {
            break;
        }
        let first = glow_weight(origin, half);
        let part = first / (first + glow_weight(origin, half + 1u));
        if left < part {
            left = left / part;
            node = half;
            chosen *= part;
        } else {
            left = min((left - part) / (1.0 - part), 0.99999);
            node = half + 1u;
            chosen *= 1.0 - part;
        }
    }
    let t = triangles[glows[2u * node + 1u].z];
    let across = cross(t.edge1, t.edge2);
    let area = 0.5 * length(across);
    let side = sqrt(u.y);
    let point = t.corner + t.edge1 * side * (1.0 - u.z) + t.edge2 * side * u.z;
    let away = point - origin;
    let distance = length(away);
    let direction = away / max(distance, 1e-6);
    let facing = -dot(direction, normalize(across));
    // Also false for a number that is none.
    if !(facing > 0.0) || trace(0u, origin, direction, distance * 0.999, true, 0u).distance < FAR {
        return;
    }
    let chance = chosen / area * distance * distance / max(facing, 1e-4);
    let light = t.emissive * lighting.exposure / (by_chance() + f32(GLOW_RAYS) * chance);
    let stored = 1.0 / (PROBE_LIGHT_UNIT * probe_grids.exposure);
    // Not more than the probes can store.
    rays[row] = vec4<f32>(min(light * stored, vec3<f32>(65504.0)), 0.0);
    rays[row + 1u] = vec4<f32>(direction, 0.0);
}

/// The light that the place that a ray found sends back along it.
fn light_of(whose: Whose, hit: Hit, origin: vec3<f32>, direction: vec3<f32>, spacing: f32, seed: u32) -> vec3<f32> {
    if hit.distance >= FAR {
        if whose.is_rest {
            return textureSampleLevel(sky, sky_sampler, direction, 0.0).rgb;
        }
        return vec3<f32>(0.0);
    }
    if hit.is_back {
        return vec3<f32>(0.0);
    }
    let t = triangles[hit.triangle];
    let normal = normalize(cross(t.edge1, t.edge2));
    let position = origin + direction * hit.distance + normal * 0.002 * spacing;
    let albedo = unpack4x8unorm(t.albedo).rgb;
    let direct = direct_light(whose, position, normal, seed);
    let bounced = bounced_light(whose, position, normal, direction);
    var arrives = bounced.first * bounced.trust;
    if bounced.trust < 1.0 {
        arrives += (1.0 - bounced.trust) * light_beyond_probes(whose, position, normal, spacing, seed);
    }
    let light = albedo * (direct / PI + arrives);
    if whose.is_rest {
        return light + glow_of(hit, origin, direction, normal);
    }
    return light;
}

/// The light of the glowing body that a ray of a probe found.
fn glow_of(hit: Hit, origin: vec3<f32>, direction: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let t = triangles[hit.triangle];
    let glow = t.emissive * lighting.exposure;
    if t.glow == 0u {
        return glow;
    }
    if glows[2u * t.glow].w == 0u {
        // The body of a lamp that is lit: the lamp is counted.
        return vec3<f32>(0.0);
    }
    if probe_grids.older_scene != 0u {
        return glow;
    }
    let area = 0.5 * length(cross(t.edge1, t.edge2));
    let facing = max(-dot(direction, normal), 1e-4);
    let chance = glow_chance(origin, t.glow) / area * hit.distance * hit.distance / facing;
    return glow * by_chance() / (by_chance() + f32(GLOW_RAYS) * chance);
}

/// Whether a ray finds the same surface in two scenes.
fn is_alike(now: Hit, before: Hit) -> bool {
    if now.is_back != before.is_back || abs(now.distance - before.distance) > 1e-4 * now.distance {
        return false;
    }
    if now.is_back || now.distance >= FAR {
        return true;
    }
    let a = triangles[now.triangle];
    let b = triangles[before.triangle];
    return a.albedo == b.albedo && all(a.emissive == b.emissive);
}

/// The change that another scene of the rays makes, together with the lights of layer 0. Where a ray
/// finds the same surface in both, only what falls onto it is compared: by the same choice of a
/// lamp, so that what did not change brings no noise.
fn light_of_scenes(now: Hit, before: Hit, origin: vec3<f32>, direction: vec3<f32>, spacing: f32, seed: u32) -> vec3<f32> {
    if !is_alike(now, before) {
        return light_of(with_the_change(), now, origin, direction, spacing, seed)
            - light_of(at_rest(), before, origin, direction, spacing, seed);
    }
    if now.is_back || now.distance >= FAR {
        return vec3<f32>(0.0);
    }
    let t = triangles[now.triangle];
    let normal = normalize(cross(t.edge1, t.edge2));
    let position = origin + direction * now.distance + normal * 0.002 * spacing;
    let direct = direct_light(with_the_change(), position, normal, seed)
        - direct_light(at_rest(), position, normal, seed);
    let bounced = bounced_light(of_layer(0u), position, normal, direction);
    return unpack4x8unorm(t.albedo).rgb * (direct / PI + bounced.first * bounced.trust);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let total = probe_grids.now.update_count * probe_grids.now.rays;
    let slot = id.x;
    if slot >= total {
        look_at_glow(slot - total);
        return;
    }
    let ray = slot % probe_grids.now.rays;
    let chosen = slot / probe_grids.now.rays;
    if chosen >= chosen_probes() {
        return;
    }
    let index = probe_in_slot(chosen);
    let place = probe_place(index);
    let state = probe_states[index];
    let offset = select(state.offset, vec3<f32>(0.0), begins_anew(state, index));
    let origin = probe_position(place, offset);
    // The number of this measurement of the probe chooses the lamps that its rays look at, so
    // that they do not depend on the frame in which it is made.
    let seed = (index * probe_grids.now.rays + ray) * 31u + measurement(index) * 1013u;

    let direction = ray_direction(ray, turn_of_probe(index));
    let hit = trace(0u, origin, direction, FAR, false, 0u);
    let spans = probe_grids.older_scene != 0u;
    var before = hit;
    if spans {
        before = trace(probe_grids.older_scene, origin, direction, FAR, false, 0u);
    }
    // The probes keep their light without the exposure of the camera (ADR-0140), and not more
    // than they can store.
    let stored = 1.0 / (PROBE_LIGHT_UNIT * probe_grids.exposure);
    let most = vec3<f32>(65504.0);
    var light = vec3<f32>(0.0);
    if valid_samples(state, index) < probe_grids.rounds {
        light = light_of(at_rest(), before, origin, direction, place.spacing, seed);
    }
    // The distance is negative when the probe is inside of something, or sees the inside of it. A
    // back at distance 0 keeps its sign.
    let distance = select(hit.distance, -max(hit.distance, TOUCHING), hit.is_back);
    rays[rays_of_slot(chosen) + ray] = vec4<f32>(min(light * stored, most), distance);
    for (var layer = 0u; layer < LAYERS; layer = layer + 1u) {
        if is_measured(layer) {
            var change: vec3<f32>;
            if layer == 0u && spans {
                change = light_of_scenes(hit, before, origin, direction, place.spacing, seed);
            } else {
                change = light_of(of_layer(layer), hit, origin, direction, place.spacing, seed);
            }
            rays[rays_of_layer(layer, chosen) + ray] = vec4<f32>(clamp(change * stored, -most, most), 0.0);
        }
    }
}
