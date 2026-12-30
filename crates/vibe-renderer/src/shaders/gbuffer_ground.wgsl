// The ground of a mesh whose material has layers, for the G-buffer (REQ-RND-167).

// NOTE: This struct must match GroundUniform in ground_layers.rs exactly!
struct MeshGround {
    // The layer of the set that each channel of the mask is.
    layers: vec4<u32>,
    // How far from the camera the layers begin to fade (x) and end (y), in metres.
    reach: vec4<f32>,
    // Turns the second coordinate, which the baked maps may repeat and turn, back into metres.
    metres: vec4<f32>,
    // The metres where that coordinate is zero (xy).
    start: vec4<f32>,
}

@group(3) @binding(4) var ground_mask: texture_2d<f32>;
@group(3) @binding(5) var ground_mask_sampler: sampler;
@group(3) @binding(6) var<uniform> mesh_ground: MeshGround;

/// Lays the layers over the baked maps, near the camera.
fn on_ground(baked: Ground, in: VertexOutput, flat_normal: vec3<f32>) -> Ground {
    // Taken before anything branches.
    let bias = exp2(camera.camera_position.w);
    let turned = mat2x2<f32>(mesh_ground.metres.xy, mesh_ground.metres.zw);
    let place = turned * in.uv1 + mesh_ground.start.xy;
    let across = dpdx(place);
    let down = dpdy(place);
    let place_across = dpdx(in.world_position);
    let place_down = dpdy(in.world_position);

    let far = length(camera.camera_position.xyz - in.world_position);
    let near = 1.0 - smoothstep(mesh_ground.reach.x, mesh_ground.reach.y, far);
    if near <= 0.0 {
        return baked;
    }
    let shares = textureSampleLevel(ground_mask, ground_mask_sampler, in.uv, 0.0);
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
        mix(baked.colour, look.colour, near),
        mix(baked.roughness, look.roughness, near),
        normalize(mix(baked.normal, normalize(leaning), near)),
        mix(baked.occlusion, look.occlusion, near),
    );
}
