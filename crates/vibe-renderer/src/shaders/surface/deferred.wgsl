// Lights all solid objects at once, from the pictures that the G-buffer pass has drawn.
// The entry points of deferred lighting; `light_of` is in shared.wgsl.

// Normals with and without the normal map, unfolded, in view space
@group(2) @binding(2) var gbuffer_normals: texture_2d<f32>;
// Roughness (x), and the clear coat (yz) in a frame that has one
@group(2) @binding(3) var gbuffer_reflectance: texture_2d<f32>;
// Base colour (rgb) and metallic (a)
@group(2) @binding(4) var gbuffer_base_color: texture_2d<f32>;
// Light that the surface sends out (rgb), and occlusion of the material with the row of its
// look (a). For a thin surface the share of the light that it passes (rgb), and a minus sign
// on the other number (REQ-RND-154).
@group(2) @binding(5) var gbuffer_emissive: texture_2d<f32>;
@group(2) @binding(6) var gbuffer_depth: texture_depth_2d;

@vertex
fn vs_deferred(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

/// Turns a direction from view space into the world. The view only turns and moves.
fn to_world(direction: vec3<f32>) -> vec3<f32> {
    return normalize((vec4<f32>(direction, 0.0) * camera.view).xyz);
}

/// The place in the world of a depth at a place of the picture, which goes from -1 to 1.
///
/// It is counted from the camera and not from the origin of the world. The inverse of the whole
/// matrix loses centimetres in 32 bits where the camera is hundreds of metres from the origin.
fn place_of_depth(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    // Local only: VIBE_PLACE=old is the way of before.
    if camera.exposure.w > 0.5 {
        let world = camera.inverse_view_proj * vec4<f32>(ndc, depth, 1.0);
        return world.xyz / world.w;
    }
    let lens = camera.projection;
    let z = (lens[3].z - depth * lens[3].w) / (depth * lens[2].w - lens[2].z);
    let clip = ndc * (lens[2].w * z + lens[3].w);
    let across = (clip - lens[2].xy * z - lens[3].xy) / vec2<f32>(lens[0].x, lens[1].y);
    return camera.camera_position.xyz + (vec4<f32>(across, z, 0.0) * camera.view).xyz;
}

@fragment
fn fs_deferred(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let depth = textureLoad(gbuffer_depth, pixel, 0);
    if depth >= 1.0 {
        // The sky is there already.
        discard;
    }
    let emissive = textureLoad(gbuffer_emissive, pixel, 0);
    if emissive.a < -16.5 {
        // Level water, which its own pass lights: a mark beyond every row of a look.
        discard;
    }
    let uv = position.xy / vec2<f32>(textureDimensions(gbuffer_depth));
    let normals = textureLoad(gbuffer_normals, pixel, 0);
    let base_color = textureLoad(gbuffer_base_color, pixel, 0);

    var surface: Surface;
    surface.position = place_of_depth(vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0), depth);
    surface.viewer = toward_viewer(surface.position);
    surface.normal = to_world(oct_decode(normals.xy));
    surface.flat_normal = to_world(oct_decode(normals.zw));
    surface.albedo = base_color.rgb;
    surface.metallic = base_color.a;
    let reflectance = textureLoad(gbuffer_reflectance, pixel, 0);
    surface.roughness = reflectance.r;
    surface.coat = coat_of(reflectance);
    // A thin surface sends out no light of its own.
    let is_thin = emissive.a < 0.0;
    let packed = abs(emissive.a);
    surface.emissive = select(emissive.rgb, vec3<f32>(0.0), is_thin);
    surface.through = select(vec3<f32>(0.0), emissive.rgb, is_thin);
    surface.occlusion = occlusion_of(packed);
    surface.pixel = pixel;
    surface.look = look_of(packed);
    surface.turn_across = turn_across_of(surface.normal);
    surface.turn_down = turn_down_of(surface.normal);
    let light = light_of(surface);
    return vec4<f32>(light, mirrored_light);
}
