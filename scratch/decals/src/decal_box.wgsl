// Candidate A: each decal draws the back faces of its box after the surfaces, finds the surface
// point from the depth, and writes the blended normals, reflectance and base colour. It reads
// copies of these targets taken before the pass: the normals are octahedral and the F0 depends
// on the base colour and the metallic value, so fixed-function blending cannot do it.
// FIXED: false takes the derivatives of the box point across the 2x2 quad (they jump at steps
// in depth); true takes, for each axis, the smaller difference to the two neighbours' points.
const FIXED: bool = false;

@group(0) @binding(0) var<uniform> cam: Camera;
@group(0) @binding(1) var<storage, read> decals: array<Decal>;
@group(0) @binding(2) var<storage, read> to_world: array<vec4<f32>>;
@group(0) @binding(3) var depth_texture: texture_depth_2d;
@group(0) @binding(4) var copy_normals: texture_2d<f32>;
@group(0) @binding(5) var copy_reflectance: texture_2d<f32>;
@group(0) @binding(6) var copy_base: texture_2d<f32>;
@group(0) @binding(7) var decal_color: texture_2d_array<f32>;
@group(0) @binding(8) var decal_normal: texture_2d_array<f32>;
@group(0) @binding(9) var decal_mr: texture_2d_array<f32>;
@group(0) @binding(10) var decal_sampler: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) index: u32,
}

struct AOut {
    @location(0) normals: vec4<f32>,
    @location(1) reflectance: vec4<f32>,
    @location(2) base_color: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    let c = vec4<f32>(cube_corner(vi).xyz * 0.5, 1.0);
    let world = vec3<f32>(dot(to_world[3u * ii], c), dot(to_world[3u * ii + 1u], c), dot(to_world[3u * ii + 2u], c));
    var out: VOut;
    out.clip = cam.view_proj * vec4<f32>(world, 1.0);
    out.index = ii;
    return out;
}

fn world_at(pix: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(depth_texture));
    let q = clamp(pix, vec2<i32>(0), size - 1);
    let depth = textureLoad(depth_texture, q, 0);
    let ndc = vec2<f32>((f32(q.x) + 0.5) * cam.screen.z * 2.0 - 1.0, 1.0 - (f32(q.y) + 0.5) * cam.screen.w * 2.0);
    let h = cam.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
    return h.xyz / h.w;
}

fn shorter(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return select(b, a, dot(a, a) < dot(b, b));
}

@fragment
fn fs_main(in: VOut) -> AOut {
    let d = decals[in.index];
    let pix = vec2<i32>(in.clip.xy);
    let depth = textureLoad(depth_texture, pix, 0);
    let w = world_at(pix);
    let p = box_point(d, w);
    var dpx = dpdx(p);
    var dpy = dpdy(p);
    if FIXED {
        let l = w - world_at(pix - vec2<i32>(1, 0));
        let r = world_at(pix + vec2<i32>(1, 0)) - w;
        let u = w - world_at(pix - vec2<i32>(0, 1));
        let b = world_at(pix + vec2<i32>(0, 1)) - w;
        dpx = box_dir(d, shorter(l, r));
        dpy = box_dir(d, shorter(u, b));
    }
    if depth >= 1.0 || any(abs(p) > vec3<f32>(0.5)) {
        discard;
    }
    let normals = textureLoad(copy_normals, pix, 0);
    let reflectance = textureLoad(copy_reflectance, pix, 0);
    let base = textureLoad(copy_base, pix, 0);
    let geo = from_view(oct_decode(normals.zw));
    let fade = decal_fade(d, p, geo);
    let duv = vec2<f32>(p.x + 0.5, p.z + 0.5);
    let layer = d.misc.x;
    let c = textureSampleGrad(decal_color, decal_sampler, duv, layer, dpx.xz, dpy.xz) * d.color;
    let cov = c.a * fade;
    if cov <= 0.0 {
        discard;
    }
    var s: Surface;
    s.base = base.rgb;
    s.metallic = base.a;
    s.roughness = reflectance.x;
    s.normal = from_view(oct_decode(normals.xy));
    var ns = vec2<f32>(0.5);
    if (d.misc.y & 2u) != 0u {
        ns = textureSampleGrad(decal_normal, decal_sampler, duv, layer, dpx.xz, dpy.xz).xy;
    }
    var mr = vec4<f32>(0.0);
    if (d.misc.y & 12u) != 0u {
        mr = textureSampleGrad(decal_mr, decal_sampler, duv, layer, dpx.xz, dpy.xz);
    }
    blend(&s, d, cov, ns, mr, c.rgb);
    var out: AOut;
    out.normals = vec4<f32>(oct_encode(to_view(s.normal)), normals.zw);
    out.reflectance = vec4<f32>(s.roughness, mix(vec3<f32>(0.04), s.base, s.metallic));
    out.base_color = vec4<f32>(s.base, s.metallic);
    return out;
}
