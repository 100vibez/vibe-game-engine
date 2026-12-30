// The ground of a mesh whose material has layers, for the G-buffer (REQ-RND-167).

// NOTE: This struct must match GroundUniform in ground_layers.rs exactly!
struct MeshGround {
    // The layer of the set that each channel of the mask is.
    layers: vec4<u32>,
    // Turns the second coordinate, which the baked maps may repeat and turn, back into metres.
    metres: vec4<f32>,
    // The metres where that coordinate is zero (xy), and how much of the broad tone of the baked
    // colour the layers take (z).
    start: vec4<f32>,
}

// How far from the camera the layers end, in metres. They fade over the last quarter of it.
override ground_reach: f32 = 80.0;
// The most layers that a pixel mixes.
override ground_mixed: u32 = 4u;

@group(3) @binding(4) var ground_mask: texture_2d<f32>;
@group(3) @binding(5) var ground_mask_sampler: sampler;
@group(3) @binding(6) var<uniform> mesh_ground: MeshGround;

// The baked colour is read this many sizes down for its tone, so that the detail of the bake does
// not lie over that of the layers. A texel there is 8 of the full size.
const TONE_LEVEL: f32 = 3.0;

/// The colour of the layers with the broad tone of the baked colour: what the bake knows of the
/// place, as how wet it is, and what a layer has on average elsewhere, are not the same. So the
/// layers end without a step, also beside another mesh that is made to fit to the bake.
/// `step` is how much of the bake a pixel covers, across or down.
fn toned(look: GroundLook, uv: vec2<f32>, step: f32, tint: vec3<f32>) -> vec3<f32> {
    let texels = step * f32(textureDimensions(base_color_texture).x);
    let level = max(TONE_LEVEL, log2(max(texels, 1.0)));
    let tone = textureSampleLevel(base_color_texture, base_color_sampler, uv, level).rgb * tint;
    let own = clamp(tone / max(look.mean, vec3<f32>(0.004)), vec3<f32>(0.0), vec3<f32>(4.0));
    return look.colour * mix(vec3<f32>(1.0), own, mesh_ground.start.z);
}

/// The shares without the smallest ones, if a pixel mixes only two layers.
fn strongest(shares: vec4<f32>) -> vec4<f32> {
    if ground_mixed > 2u {
        return shares;
    }
    let high = max(shares.xy, shares.zw);
    let low = min(shares.xy, shares.zw);
    let second = max(min(high.x, high.y), max(low.x, low.y));
    return select(vec4<f32>(0.0), shares, shares >= vec4<f32>(second));
}

/// Lays the layers over the baked maps, near the camera.
fn on_ground(baked: Ground, in: VertexOutput, flat_normal: vec3<f32>, tint: vec3<f32>) -> Ground {
    // Taken before anything branches.
    let bias = exp2(camera.camera_position.w);
    let turned = mat2x2<f32>(mesh_ground.metres.xy, mesh_ground.metres.zw);
    let place = turned * in.uv1 + mesh_ground.start.xy;
    let across = dpdx(place);
    let down = dpdy(place);
    let step = max(length(dpdx(in.uv)), length(dpdy(in.uv)));
    let place_across = dpdx(in.world_position);
    let place_down = dpdy(in.world_position);

    let far = length(camera.camera_position.xyz - in.world_position);
    let near = 1.0 - smoothstep(0.75 * ground_reach, ground_reach, far);
    if near <= 0.0 {
        return baked;
    }
    let shares = strongest(textureSampleLevel(ground_mask, ground_mask_sampler, in.uv, 0.0));
    let look = ground_look(shares, mesh_ground.layers, place, across * bias, down * bias);

    // The directions on the surface in which the two coordinates grow (Mikkelsen 2010, without a
    // stored tangent). Their sign follows from which way round the pixels see the triangle.
    let up = cross(place_down, flat_normal);
    let side = cross(flat_normal, place_across);
    let turn = select(-1.0, 1.0, dot(place_across, up) >= 0.0);
    let first = turn * (up * across.x + side * down.x);
    let second = turn * (up * across.y + side * down.y);
    let longest = max(dot(first, first), dot(second, second));
    let scale = inverseSqrt(max(longest, 1e-20));
    let height = sqrt(max(1.0 - dot(look.lean, look.lean), 0.0));
    let leaning = (first * look.lean.x + second * look.lean.y) * scale + flat_normal * height;

    return Ground(
        mix(baked.colour, toned(look, in.uv, step, tint), near),
        mix(baked.roughness, look.roughness, near),
        normalize(mix(baked.normal, normalize(leaning), near)),
        mix(baked.occlusion, look.occlusion, near),
    );
}
