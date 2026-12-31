override MOVING_SAMPLES: u32 = 1u;

@group(1) @binding(0) var<uniform> shadow_frame: ShadowFrame;
@group(1) @binding(1) var shadow_depth: texture_depth_2d;
@group(1) @binding(2) var shadow_normals: texture_2d<f32>;
@group(1) @binding(3) var shadow_noise: texture_2d_array<f32>;
@group(1) @binding(4) var<storage, read_write> samples: array<ShadowSample>;
@group(1) @binding(5) var<storage, read> previous_models: array<mat4x4f>;
@group(1) @binding(6) var<storage, read> previous_visibility: array<ShadowSample>;
@group(1) @binding(7) var trace_motion: texture_2d<f32>;

// Independent, tile-stable phase translations preserve temporal stratification. The mask
// itself is periodic and optimized in screen space and along each pixel's time axis.
fn emitter_sample(pixel: vec2u, frame: u32) -> vec2f {
    let tile = pixel / 32u;
    let phase = tile.x * 1664525u + tile.y * 1013904223u;
    let point = (pixel + vec2u(phase >> 10u, phase >> 19u)) % 32u;
    let time = (frame + (phase >> 4u)) % 16u;
    return (textureLoad(shadow_noise, vec2i(point), i32(time), 0).rg * 255.0 + 0.5) / 256.0;
}

// Minimum physical bias is 0.15 mm. Add the normal component of eight depth ULPs and
// world-position roundoff as distance grows, rather than a large constant near the lid.
fn receiver_bias(pixel: vec2u, depth: f32, view: vec3f, normal: vec3f, world: vec3f) -> f32 {
    let eight_ulps = bitcast<f32>(bitcast<u32>(depth) + 8u) - depth;
    // The raster clip transform subtracts the camera translation from world coordinates.
    // At large world coordinates its roundoff also perturbs z/w, especially in perspective.
    let camera_distance = length(shadow_frame.inverse_view[3].xyz);
    let clip_scale = select(max(abs(view.z), 0.01), max(abs(shadow_frame.inverse_projection[2].z), 0.01), shadow_frame.projection.y > 0.5);
    let clip_error = camera_distance * 2.0e-7 / clip_scale;
    let next_depth = min(depth + eight_ulps + clip_error, 1.0);
    let delta = view_at(shadow_frame, pixel, next_depth) - view;
    let roundoff = max(max(abs(world.x), abs(world.y)), abs(world.z)) * 4.8e-7 + length(view) * 2.0e-6;
    return max(0.00015, abs(dot(delta, normal)) + roundoff);
}

// Uniform solid-angle sample of a sphere as seen from outside it. Compute small cone
// angles without subtracting nearly equal floating point numbers (the closed lid case).
fn sample_sphere(center: vec3f, distance: f32, radius: f32, random: vec2f) -> vec4f {
    let axis = center / distance;
    let helper = select(vec3f(0.0, 0.0, 1.0), vec3f(0.0, 1.0, 0.0), abs(axis.z) > 0.99);
    let tangent = normalize(cross(helper, axis));
    let bitangent = cross(axis, tangent);
    let ratio = radius / distance;
    let delta = random.x * ratio * ratio / (1.0 + sqrt(max(0.0, 1.0 - ratio * ratio)));
    let sin2 = delta * (2.0 - delta);
    let cosine = 1.0 - delta;
    let angle = random.y * 6.28318530718;
    let direction = normalize(axis * cosine + sqrt(sin2) * (tangent * cos(angle) + bitangent * sin(angle)));
    let near = distance * cosine - sqrt(max(0.0, radius * radius - distance * distance * sin2));
    return vec4f(direction, near);
}

// The previous shadow location is found from the actual blocker motion and lamp motion.
// A moving lid and source together give the same translation at the receiver; a static
// blocker magnifies emitter motion by its ratio of distances. The ray's hit identity
// identifies the same local point in the preceding rigid instance.
fn shadow_velocity(hit: Hit, normal: vec3f, toward: vec3f, ratio: f32, scale: f32) -> vec2f {
    var blocker_delta = vec3f(0.0);
    if shadow_frame.history_parameters.y > 0.5 {
        let item = ray_instances[hit.instance];
        let a = ray_vertex(item, hit.primitive, 0u).position_normal_x.xyz;
        let b = ray_vertex(item, hit.primitive, 1u).position_normal_x.xyz;
        let c = ray_vertex(item, hit.primitive, 2u).position_normal_x.xyz;
        let local = a * (1.0 - hit.barycentrics.x - hit.barycentrics.y) + b * hit.barycentrics.x + c * hit.barycentrics.y;
        let world_delta = ((item.model - previous_models[hit.instance]) * vec4f(local, 1.0)).xyz;
        blocker_delta = (vec4f(world_delta, 0.0) * shadow_frame.inverse_view).xyz;
    }
    let delta = blocker_delta * (1.0 + ratio) - shadow_frame.lamp_motion.xyz * ratio;
    if !all(abs(delta) < vec3f(1e20)) { return vec2f(0.0); }
    let angle = dot(normal, toward);
    let plane = delta - toward * dot(normal, delta) / (select(-1.0, 1.0, angle >= 0.0) * max(abs(angle), 0.15));
    return clamp(vec2f(-plane.x, plane.y) * scale, vec2f(-128.0), vec2f(128.0));
}

// A preceding fractional visibility or a disagreement with the first current ray marks a
// potential moving penumbra. Pixels that agree on full illumination or full shadow need no
// additional rays. Use the actual blocker motion where the first ray found one.
fn refine(pixel: vec2u, first: ShadowSample) -> bool {
    if MOVING_SAMPLES <= 1u || shadow_frame.size.w == 0u {
        return false;
    }
    if shadow_frame.history_parameters.x == 0.0 && all(shadow_frame.lamp_motion == vec4f(0.0)) {
        return false;
    }
    let size = vec2f(shadow_frame.size.xy);
    let before = (vec2f(pixel) + 0.5 + unpack2x16float(first.motion)) / size + textureLoad(trace_motion, vec2i(pixel), 0).xy + shadow_frame.history_parameters.zw;
    if !all(before >= vec2f(0.0)) || !all(before < vec2f(1.0)) {
        return false;
    }
    let p = vec2u(before * size);
    let old = previous_visibility[p.y * shadow_frame.size.x + p.x];
    let old_visibility = sample_values(old).x;
    return guide_matches(first, old, 1.0) && ((old_visibility > 0.02 && old_visibility < 0.98) || abs(old_visibility - sample_values(first).x) > 0.05);
}

struct Receiver {
    origin: vec3f,
    from_origin: vec3f,
    normal: vec3f,
    toward: vec3f,
    scale: f32,
}

fn one_sample(receiver: Receiver, random: vec2f, guide: ShadowSample) -> ShadowSample {
    var result = guide;
    let distance = length(receiver.from_origin);
    let radius = shadow_frame.lamp.w;
    let emitter = sample_sphere(receiver.from_origin, distance, radius, random);
    let maximum = emitter.w - 0.000025;
    if maximum <= 0.000025 {
        return result;
    }
    // Bit 0 matches LAMP_SHADOW_MASK. Other consumers retain the other instance mask bits.
    let ray = Ray(receiver.origin, 0.000025, emitter.xyz, maximum, 1u, 0u, 0u, 0u);
    let hit = cast_ray(ray, true);
    if hit.instance != NO_HIT {
        let ratio = hit.distance / max(0.000025, distance - hit.distance);
        let penumbra = radius * ratio;
        result.values = pack2x16float(vec2f(0.0, min(penumbra * receiver.scale, 64.0)));
        if shadow_frame.size.w != 0u {
            result.motion = pack2x16float(shadow_velocity(hit, receiver.normal, receiver.toward, ratio, receiver.scale));
        }
    }
    return result;
}

fn trace_receiver(pixel: vec2u, depth: f32) -> ShadowSample {
    let view = view_at(shadow_frame, pixel, depth);
    let normal = oct_decode(flat_part(textureLoad(shadow_normals, vec2i(pixel), 0).zw));
    let world = (shadow_frame.inverse_view * vec4f(view, 1.0)).xyz;
    let world_normal = normalize((shadow_frame.inverse_view * vec4f(normal, 0.0)).xyz);
    let guide = ShadowSample(pack2x16float(vec2f(1.0, 0.0)), -view.z, pack2x16snorm(oct_encode(world_normal)), 0u);
    let center = shadow_frame.lamp.xyz - world;
    let radius = shadow_frame.lamp.w;
    let distance = length(center);
    if distance <= radius || distance > shadow_frame.projection.z {
        return guide;
    }
    let bias = receiver_bias(pixel, depth, view, normal, world);
    let sign = select(-1.0, 1.0, dot(world_normal, center) >= 0.0);
    let origin = world + world_normal * (bias * sign);
    let from_origin = shadow_frame.lamp.xyz - origin;
    if length(from_origin) <= radius {
        return guide;
    }
    let scale = shadow_frame.projection.x / select(max(-view.z, 0.001), 1.0, shadow_frame.projection.y > 0.5);
    let toward = normalize((vec4f(center, 0.0) * shadow_frame.inverse_view).xyz);
    let receiver = Receiver(origin, from_origin, normal, toward, scale);
    var result = one_sample(receiver, emitter_sample(pixel, shadow_frame.size.z), guide);
    if !refine(pixel, result) {
        return result;
    }
    var values = sample_values(result);
    let count = MOVING_SAMPLES;
    for (var i = 1u; i < count; i++) {
        let sample = one_sample(receiver, emitter_sample(pixel, shadow_frame.size.z + i * 5u), guide);
        let next = sample_values(sample);
        values.x += next.x;
        if next.y > values.y {
            values.y = next.y;
            result.motion = sample.motion;
        }
    }
    values.x /= f32(count);
    return sample_with(result, values);
}

@compute @workgroup_size(8, 8)
fn trace_shadow(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= shadow_frame.size.xy) {
        return;
    }
    let index = id.y * shadow_frame.size.x + id.x;
    let depth = textureLoad(shadow_depth, vec2i(id.xy), 0);
    if depth >= 1.0 {
        samples[index] = ShadowSample(pack2x16float(vec2f(1.0, 0.0)), 0.0, 0u, 0u);
        return;
    }
    samples[index] = trace_receiver(id.xy, depth);
}
