// Sprites in the small picture of what glows beside the picture (REQ-RND-111, ADR-0193). It follows
// fog.wgsl, sprite.wgsl, glow_beside_seen.wgsl and glow_beside_wide.wgsl. `views.projection` is the lens of the small picture,
// `views.now` and `views.before` that without the shift of the frame and that of the frame before,
// `views.target_size` the size of it, and `views.lens` the border and how far the hand-over goes
// inside (xy), and the most light that bloom reads (z).

@group(2) @binding(0) var<uniform> camera: CameraUniform;
// The nearest of the solid bodies.
@group(2) @binding(1) var hiding: texture_depth_multisampled_2d;
// Factor for the light from the automatic exposure (x)
@group(2) @binding(2) var<uniform> exposure: vec4<f32>;

// How wide a sprite is drawn at least, in pixels of the small picture. NOTE: It must match
// LEAST_WIDTH in bloom/beside.rs!
const LEAST_WIDTH: f32 = 6.0;

struct GlowVertex {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) part: vec4<f32>,
    @location(4) @interpolate(flat) reading: vec2<f32>,
    @location(5) @interpolate(flat) picture: u32,
    // The part of its light that a point of a sprite has that is drawn wider.
    @location(6) @interpolate(flat) spread: f32,
    // Where that point is, in the clip space of the small picture.
    @location(7) @interpolate(perspective, centroid) own: vec4<f32>,
    // The same without the shift of the frame, and where it was in the frame before.
    @location(8) @interpolate(perspective, centroid) now: vec4<f32>,
    @location(9) @interpolate(perspective, centroid) before: vec4<f32>,
}

struct Over {
    @location(0) light: vec4<f32>,
    @location(1) brightness: vec4<f32>,
    @location(2) place: vec4<f32>,
}

// Without a smoothing over time nothing asks where it was.
@vertex
fn vs_glow(@builtin(vertex_index) index: u32, sprite: Sprite) -> GlowVertex {
    return glow_vertex(index, sprite);
}

@vertex
fn vs_glow_moving(
    @builtin(vertex_index) index: u32, sprite: Sprite, before: SpriteBefore
) -> GlowVertex {
    var out = glow_vertex(index, sprite);
    let was = moving_vertex(index, sprite, before, corner_of(index)).before;
    out.before = vec4<f32>(was.xy, 0.0, was.z);
    return out;
}

fn glow_vertex(index: u32, sprite: Sprite) -> GlowVertex {
    let corner = corner_of(index);
    let middle = vertex_at(index, sprite, vec2<f32>(0.5)).clip_position;
    let own = vertex_at(index, sprite, corner);

    var out: GlowVertex;
    out.clip_position = own.clip_position;
    out.texel = own.texel;
    out.world_position = own.world_position;
    out.color = own.color;
    out.part = own.part;
    out.reading = own.reading;
    out.picture = own.picture;
    out.spread = 1.0;
    out.own = own.clip_position;
    out.now = views.now * vec4<f32>(own.world_position, 1.0);
    out.before = out.now;
    if middle.w > 0.0001 {
        let size = size_of(sprite);
        let sides = sides_of(sprite);
        let pixels = vec2<f32>(
            pixels_along(middle, sides[0] * size.x),
            pixels_along(middle, sides[1] * size.y),
        );
        // One that is seen from its side gets no endless light.
        let wider = clamp(LEAST_WIDTH / max(pixels, vec2<f32>(1e-6)), vec2<f32>(1.0), vec2<f32>(1000.0));
        if any(wider > vec2<f32>(1.0)) {
            out.clip_position = vertex_at(index, sprite, 0.5 + (corner - 0.5) * wider).clip_position;
            // Nothing hides it where it is drawn, as `part_seen` finds that where it is.
            out.clip_position.z = 0.0;
            out.spread = 1.0 / (wider.x * wider.y);
        }
    }
    return out;
}

// The light that the sprite itself sends to the camera, without that of the fog before it.
@fragment
fn fs_glow(in: GlowVertex) -> Over {
    let version = version_of(dpdx(in.texel), dpdy(in.texel), in.reading);
    let stored = color_at(in.picture, version, in.texel, in.part);
    let cover = stored.a * in.color.a;
    let fogged = fog_between(in.world_position, eye_of(in.world_position)).through;
    let own = stored.rgb / max(stored.a, 1e-6) * in.color.rgb * fogged;
    let light = as_bloom_reads(own * cover, views.lens.z, exposure.x);
    var seen = 1.0;
    if in.spread < 1.0 {
        seen = part_seen(hiding, in.own, in.own.z / in.own.w, true);
    }
    let most = max(light.r, max(light.g, light.b));
    let covered = cover * in.spread * seen;
    let border = views.lens.x;
    let canvas = vec4<f32>(views.target_size.xy * 2.0 - 2.0 * border, border, views.lens.y);
    let sent = most * in.spread * seen;
    let place = place_of_light(in.now, vec2<f32>(0.0), in.before, sent, canvas);
    return Over(
        vec4<f32>(light * in.spread * seen, covered), vec4<f32>(most * seen, 0.0, 0.0, covered), place
    );
}
