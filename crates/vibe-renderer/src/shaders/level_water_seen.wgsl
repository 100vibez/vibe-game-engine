// The box over level water that the pass asks the depth about (issue #1728).

struct Asked {
    // The lens, the view and the place (xyz) of the camera
    projection: mat4x4f,
    view: mat4x4f,
    eye: vec4f,
    low: vec4f,
    high: vec4f,
}
@group(0) @binding(0) var<uniform> asked: Asked;

// The corners of the twelve triangles: bit 0 is x, bit 1 is y and bit 2 is z.
const CORNERS = array<u32, 36>(
    0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5,
    0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6,
    0, 2, 6, 0, 6, 4, 1, 5, 7, 1, 7, 3,
);

@vertex
fn box_corner(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    var corners = CORNERS;
    let corner = vec3u(corners[index]) >> vec3u(0u, 1u, 2u) & vec3u(1u);
    let place = mix(asked.low.xyz, asked.high.xyz, vec3f(corner));
    return clip_of_place(asked.projection, asked.view, asked.eye.xyz, place);
}

@fragment
fn no_colour() {
}
