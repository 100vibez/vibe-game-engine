// Light for the pictures only (not timed): a sun with a GGX highlight and an ambient term.

@group(0) @binding(0) var<uniform> cam: Camera;
@group(0) @binding(1) var g_normals: texture_2d<f32>;
@group(0) @binding(2) var g_reflectance: texture_2d<f32>;
@group(0) @binding(3) var g_base: texture_2d<f32>;
@group(0) @binding(4) var g_emissive: texture_2d<f32>;
@group(0) @binding(5) var g_depth: texture_depth_2d;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let pix = vec2<i32>(frag.xy);
    let depth = textureLoad(g_depth, pix, 0);
    if depth >= 1.0 {
        return vec4<f32>(0.45, 0.55, 0.7, 1.0);
    }
    let ndc = vec2<f32>((f32(pix.x) + 0.5) * cam.screen.z * 2.0 - 1.0, 1.0 - (f32(pix.y) + 0.5) * cam.screen.w * 2.0);
    let h = cam.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
    let world = h.xyz / h.w;
    let nrm = from_view(oct_decode(textureLoad(g_normals, pix, 0).xy));
    let refl = textureLoad(g_reflectance, pix, 0);
    let base = textureLoad(g_base, pix, 0);
    let ao = textureLoad(g_emissive, pix, 0).a;
    let v = normalize(cam.eye.xyz - world);
    let l = normalize(cam.sun.xyz);
    let hv = normalize(v + l);
    let nl = max(dot(nrm, l), 0.0);
    let nv = max(dot(nrm, v), 1e-3);
    let nh = max(dot(nrm, hv), 0.0);
    let a = max(refl.x * refl.x, 1e-3);
    let a2 = a * a;
    let dd = nh * nh * (a2 - 1.0) + 1.0;
    let ggx = a2 / (3.14159 * dd * dd);
    let k = a * 0.5;
    let vis = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let f0 = refl.yzw;
    let fres = f0 + (1.0 - f0) * pow(1.0 - max(dot(v, hv), 0.0), 5.0);
    let diffuse = base.rgb * (1.0 - base.a) / 3.14159;
    let sun = 3.0;
    let light = (diffuse + ggx * vis * fres) * nl * sun + base.rgb * (1.0 - base.a) * 0.25 * ao;
    return vec4<f32>(light, 1.0);
}
