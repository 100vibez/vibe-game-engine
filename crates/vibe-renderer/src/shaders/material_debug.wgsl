// With gbuffer.wgsl so the mesh position, UV mapping and texture bias agree.
@fragment
fn fs_color(in: VertexOutput) -> @location(0) vec4<f32> {
    let model = objects[in.row];
    let texel = textureSampleBias(base_color_texture, base_color_sampler, in.uv, camera.camera_position.w);
    let flags = u32(model.texture_params.x);
    let textured = (flags & HAS_BASE_COLOR_TEXTURE) != 0u;
    let color = with_tint(model.base_color * select(vec4<f32>(1.0), texel, textured), flags);
    if color.a < model.texture_params.z {
        discard;
    }
    return color;
}
