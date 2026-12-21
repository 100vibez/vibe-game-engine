struct Camera {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    eye: vec4<f32>,
    forward: vec4<f32>,
    // width, height, 1/width, 1/height
    screen: vec4<f32>,
    // first slice, slices per log, far, emissive factor (0)
    clusters: vec4<f32>,
    // direction to the sun (xyz)
    sun: vec4<f32>,
}

struct Decal {
    r0: vec4<f32>,
    r1: vec4<f32>,
    r2: vec4<f32>,
    ax: vec4<f32>,
    ay: vec4<f32>,
    az: vec4<f32>,
    color: vec4<f32>,
    params: vec4<f32>,
    misc: vec4<u32>,
}

var<private> FACE_N: array<vec3<f32>, 6> = array<vec3<f32>, 6>(
    vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0),
    vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, -1.0, 0.0),
    vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 0.0, -1.0),
);
var<private> FACE_U: array<vec3<f32>, 6> = array<vec3<f32>, 6>(
    vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 0.0, 1.0),
    vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(1.0, 0.0, 0.0),
    vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0),
);
var<private> CORNERS: array<vec2<f32>, 6> = array<vec2<f32>, 6>(
    vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
);

/// A corner of the cube from -1 to 1, counter-clockwise from outside, and its face.
fn cube_corner(vi: u32) -> vec4<f32> {
    let face = vi / 6u;
    let n = FACE_N[face];
    let u = FACE_U[face];
    let v = cross(n, u);
    let ab = CORNERS[vi % 6u];
    return vec4<f32>(n + u * ab.x + v * ab.y, f32(face));
}

fn oct_encode(direction: vec3<f32>) -> vec2<f32> {
    let v = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
    return select((1.0 - abs(v.yx)) * signs, v.xy, v.z >= 0.0);
}

fn oct_decode(e: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-v.z, 0.0);
    let signs = select(vec2<f32>(1.0), vec2<f32>(-1.0), v.xy >= vec2<f32>(0.0));
    v = vec3<f32>(v.xy + t * signs, v.z);
    return normalize(v);
}

fn to_view(d: vec3<f32>) -> vec3<f32> {
    return (cam.view * vec4<f32>(d, 0.0)).xyz;
}

fn from_view(d: vec3<f32>) -> vec3<f32> {
    // The view matrix is a rotation and a move: its inverse rotation is the transpose.
    return transpose(mat3x3<f32>(cam.view[0].xyz, cam.view[1].xyz, cam.view[2].xyz)) * d;
}

fn box_point(d: Decal, world: vec3<f32>) -> vec3<f32> {
    let p = vec4<f32>(world, 1.0);
    return vec3<f32>(dot(d.r0, p), dot(d.r1, p), dot(d.r2, p));
}

fn box_dir(d: Decal, v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(d.r0.xyz, v), dot(d.r1.xyz, v), dot(d.r2.xyz, v));
}

/// Coverage of a decal at a box point, without the alpha of its colour.
fn decal_fade(d: Decal, p: vec3<f32>, geo_normal: vec3<f32>) -> f32 {
    let cosang = dot(geo_normal, d.ay.xyz);
    let angle = clamp((cosang - d.ax.w) / max(d.ay.w - d.ax.w, 1e-4), 0.0, 1.0);
    let e = vec3<f32>(0.5) - abs(p);
    let along = clamp(e.y / max(d.params.x, 1e-5), 0.0, 1.0);
    let across = clamp(min(e.x, e.z) / max(d.params.y, 1e-5), 0.0, 1.0);
    return angle * along * across * d.az.w;
}

struct Surface {
    base: vec3<f32>,
    metallic: f32,
    roughness: f32,
    normal: vec3<f32>,
}

/// Blends the sampled channels of a decal into a surface by `cov`.
fn blend(s: ptr<function, Surface>, d: Decal, cov: f32, n_sample: vec2<f32>, mr: vec4<f32>, rgb: vec3<f32>) {
    let mask = d.misc.y;
    if (mask & 1u) != 0u {
        (*s).base = mix((*s).base, rgb, cov);
    }
    if (mask & 2u) != 0u {
        let m = (n_sample * 2.0 - 1.0) * d.params.z;
        let z = sqrt(max(1.0 - dot(m, m), 0.0));
        let nd = normalize(d.ax.xyz * m.x + d.az.xyz * m.y + d.ay.xyz * z);
        (*s).normal = normalize(mix((*s).normal, nd, cov));
    }
    if (mask & 4u) != 0u {
        (*s).roughness = mix((*s).roughness, mr.g * d.params.w, cov);
    }
    if (mask & 8u) != 0u {
        (*s).metallic = mix((*s).metallic, mr.b * bitcast<f32>(d.misc.w), cov);
    }
}
