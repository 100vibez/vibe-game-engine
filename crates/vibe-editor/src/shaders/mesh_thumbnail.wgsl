// The picture of a model in the Assets pane (REQ-EDITOR-222): the colours of its material,
// lit by a studio light of three lamps and the light of a grey room, written into an sRGB
// target over a mid-grey background.

struct Uniforms {
    view_proj: mat4x4<f32>,
    // The base colour factor of the material, linear.
    base_color: vec4<f32>,
    // Each lamp: xyz the direction towards it, w its strength.
    key: vec4<f32>,
    fill: vec4<f32>,
    rim: vec4<f32>,
    // x: 1 when the material has a base colour texture; y: the alpha below which the surface
    // has a hole, 0 for none; z, w: unused.
    flags: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

@group(1) @binding(0)
var base_texture: texture_2d<f32>;
@group(1) @binding(1)
var base_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

// The light of the room from above and from below, as a sky and a floor of grey.
const ROOM_ABOVE: vec3<f32> = vec3<f32>(0.26, 0.26, 0.27);
const ROOM_BELOW: vec3<f32> = vec3<f32>(0.10, 0.10, 0.10);
// Where the shoulder of the curve begins, which keeps a white surface under white.
const SHOULDER: f32 = 0.8;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = uniforms.view_proj * vec4<f32>(in.position, 1.0);
    out.world_normal = in.normal;
    out.uv = in.uv;
    return out;
}

fn lamp(normal: vec3<f32>, lamp: vec4<f32>) -> f32 {
    return max(dot(normal, normalize(lamp.xyz)), 0.0) * lamp.w;
}

// Linear below the shoulder, then towards 1 without reaching it.
fn shoulder(value: f32) -> f32 {
    if (value <= SHOULDER) {
        return value;
    }
    let room = 1.0 - SHOULDER;
    return SHOULDER + room * (1.0 - exp(-(value - SHOULDER) / room));
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var albedo = uniforms.base_color;
    if (uniforms.flags.x > 0.5) {
        albedo = albedo * textureSample(base_texture, base_sampler, in.uv);
    }
    if (albedo.a < uniforms.flags.y) {
        discard;
    }
    // The back of a surface that is drawn from behind faces the other way.
    var normal = normalize(in.world_normal);
    if (!front) {
        normal = -normal;
    }
    let room = mix(ROOM_BELOW, ROOM_ABOVE, normal.y * 0.5 + 0.5);
    let lamps = lamp(normal, uniforms.key) + lamp(normal, uniforms.fill) + lamp(normal, uniforms.rim);
    let light = albedo.rgb * (room + vec3<f32>(lamps));
    let shown = vec3<f32>(shoulder(light.r), shoulder(light.g), shoulder(light.b));
    return vec4<f32>(shown, 1.0);
}
