// The line, drawn over the tiles of list B only (REQ-EDITOR-240): the colour of the
// selection, as much as `tiles.wgsl` worked out that it covers each pixel. A tile is 8 by 8
// cells of `factor` by `factor` pixels.

@group(0) @binding(6) var<storage, read> flags: array<vec4<u32>>;
@group(0) @binding(15) var<storage, read> tiles_b: array<u32>;
// How much the line covers each pixel of the tiles of list B.
@group(0) @binding(13) var line: texture_2d<f32>;

// The corners of the two triangles of a tile.
const CORNERS = array<vec2<i32>, 6>(
    vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1),
    vec2<i32>(1, 0), vec2<i32>(1, 1), vec2<i32>(0, 1),
);

@vertex
fn vs_tile(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> @builtin(position) vec4<f32> {
    let across = u32(tiles_across().x);
    let index = tiles_b[1u + instance];
    let tile = vec2<i32>(i32(index % across), i32(index / across));
    let size = vec2<i32>(textureDimensions(line));
    let at = min((tile + CORNERS[vertex]) * TILE * factor(), size);
    let ndc = vec2<f32>(at) / vec2<f32>(size) * 2.0 - 1.0;
    return vec4<f32>(ndc.x, -ndc.y, 0.0, 1.0);
}

// The line, premultiplied.
@fragment
fn fs_line(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let alpha = textureLoad(line, vec2<i32>(position.xy), 0).x;
    if alpha <= 0.0 {
        discard;
    }
    return vec4<f32>(outline.colour.rgb * alpha, alpha);
}
