// The surface pass, written as the engine's gbuffer.wgsl writes its four targets.
// MODE: 0 no decal code, 1 decals from the lists of the blocks (candidate B),
// 2 the reference: decal 0 read with ordinary derivatives in uniform control flow,
// 3 as 1 but writes counts, 4 as 2 but writes the mask and the view depth.
const MODE: u32 = 0u;

@group(0) @binding(0) var<uniform> cam: Camera;
@group(0) @binding(1) var<storage, read> boxes: array<vec4<f32>>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var base_color_texture: texture_2d<f32>;
@group(0) @binding(4) var metallic_roughness_texture: texture_2d<f32>;
@group(0) @binding(5) var normal_texture: texture_2d<f32>;
@group(0) @binding(6) var emissive_texture: texture_2d<f32>;
@group(0) @binding(7) var occlusion_texture: texture_2d<f32>;

@group(1) @binding(0) var<storage, read> decals: array<Decal>;
@group(1) @binding(1) var<storage, read> lists: array<u32>;
@group(1) @binding(2) var decal_color: texture_2d_array<f32>;
@group(1) @binding(3) var decal_normal: texture_2d_array<f32>;
@group(1) @binding(4) var decal_mr: texture_2d_array<f32>;
@group(1) @binding(5) var decal_sampler: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) face: u32,
}

struct GOut {
    @location(0) normals: vec4<f32>,
    @location(1) reflectance: vec4<f32>,
    @location(2) base_color: vec4<f32>,
    @location(3) emissive: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    let c = cube_corner(vi);
    let center = boxes[2u * ii].xyz;
    let half = boxes[2u * ii + 1u].xyz;
    let world = center + c.xyz * half;
    var out: VOut;
    out.clip = cam.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.face = u32(c.w);
    return out;
}

fn cluster_of(frag: vec2<f32>, depth: f32) -> u32 {
    let col = min(u32(frag.x * cam.screen.z * 16.0), 15u);
    let row = min(u32(frag.y * cam.screen.w * 9.0), 8u);
    var slice = 0u;
    if depth >= cam.clusters.x {
        slice = min(1u + u32(log(depth / cam.clusters.x) * cam.clusters.y), 23u);
    }
    return (slice * 9u + row) * 16u + col;
}

@fragment
fn fs_main(in: VOut) -> GOut {
    let n = FACE_N[in.face];
    let t = FACE_U[in.face];
    let w = in.world;
    let uv = 0.5 * select(select(w.xy, w.zy, abs(n.x) > 0.5), w.xz, abs(n.y) > 0.5);
    let color_sample = textureSample(base_color_texture, samp, uv);
    let surface_sample = textureSample(metallic_roughness_texture, samp, uv);
    let normal_sample = textureSample(normal_texture, samp, uv).xy;
    let emissive_sample = textureSample(emissive_texture, samp, uv).rgb;
    let occlusion_sample = textureSample(occlusion_texture, samp, uv).r;

    var s: Surface;
    s.base = color_sample.rgb;
    s.roughness = surface_sample.g;
    s.metallic = surface_sample.b;
    let tb = cross(n, t);
    let m = normal_sample * 2.0 - 1.0;
    let z = sqrt(max(1.0 - dot(m, m), 0.0));
    s.normal = normalize(t * m.x + tb * m.y + n * z);
    var emissive = emissive_sample * cam.clusters.w;
    let occlusion = occlusion_sample;

    // Derivatives of the world position, taken in uniform control flow.
    let dpx = dpdx(w);
    let dpy = dpdy(w);
    if MODE == 1u || MODE == 3u {
        let depth = dot(w - cam.eye.xyz, cam.forward.xyz);
        let cluster = cluster_of(in.clip.xy, depth);
        let first = lists[2u * cluster];
        let count = lists[2u * cluster + 1u];
        var hits = 0.0;
        for (var i = 0u; i < count; i++) {
            let d = decals[lists[first + i]];
            let p = box_point(d, w);
            if any(abs(p) > vec3<f32>(0.5)) {
                continue;
            }
            let fade = decal_fade(d, p, n);
            if fade <= 0.0 {
                continue;
            }
            let duv = vec2<f32>(p.x + 0.5, p.z + 0.5);
            let gx = box_dir(d, dpx).xz;
            let gy = box_dir(d, dpy).xz;
            let layer = d.misc.x;
            let c = textureSampleGrad(decal_color, decal_sampler, duv, layer, gx, gy) * d.color;
            let cov = c.a * fade;
            if cov <= 0.0 {
                continue;
            }
            hits += 1.0;
            var ns = vec2<f32>(0.5);
            if (d.misc.y & 2u) != 0u {
                ns = textureSampleGrad(decal_normal, decal_sampler, duv, layer, gx, gy).xy;
            }
            var mr = vec4<f32>(0.0);
            if (d.misc.y & 12u) != 0u {
                mr = textureSampleGrad(decal_mr, decal_sampler, duv, layer, gx, gy);
            }
            blend(&s, d, cov, ns, mr, c.rgb);
        }
        if MODE == 3u {
            emissive = vec3<f32>(hits, f32(count), 0.0);
        }
    }
    if MODE == 2u || MODE == 4u {
        let d = decals[0];
        let p = box_point(d, w);
        let duv = vec2<f32>(p.x + 0.5, p.z + 0.5);
        let layer = d.misc.x;
        let c = textureSample(decal_color, decal_sampler, duv, layer) * d.color;
        let ns = textureSample(decal_normal, decal_sampler, duv, layer).xy;
        let mr = textureSample(decal_mr, decal_sampler, duv, layer);
        let inside = all(abs(p) <= vec3<f32>(0.5));
        let cov = select(0.0, c.a * decal_fade(d, p, n), inside);
        blend(&s, d, cov, ns, mr, c.rgb);
        if MODE == 4u {
            emissive = vec3<f32>(select(0.0, 1.0, inside), dot(w - cam.eye.xyz, cam.forward.xyz), 0.0);
        }
    }

    var out: GOut;
    out.normals = vec4<f32>(oct_encode(to_view(s.normal)), oct_encode(to_view(n)));
    out.reflectance = vec4<f32>(s.roughness, mix(vec3<f32>(0.04), s.base, s.metallic));
    out.base_color = vec4<f32>(s.base, s.metallic);
    out.emissive = vec4<f32>(emissive, occlusion);
    return out;
}
