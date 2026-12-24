// The entry points that draw text in the world: lit by the scene (`fs_lit`), and shining on its
// own (`fs_shining`). `light_of` and `apply_fog` are in shared.wgsl.
//
// A glyph is one quad. The atlas holds how far each texel around it is from its edge, so the
// edge is found at every size. Where a pixel covers more than a texel or two, it takes several
// samples, so that small text does not flicker.

// Where a text is. NOTE: This struct must match PlaceRow in text/world.rs exactly!
struct TextPlace {
    to_world: mat4x4<f32>,
    // The same in the frame before
    before: mat4x4<f32>,
    // Strength of the light of its own (x), and 1 if objects in front do not hide it (y)
    params: vec4<f32>,
}

// NOTE: This struct must match Views in pass/world_text_pass.rs exactly!
struct TextViews {
    // Without the movement of the samples
    now: mat4x4<f32>,
    before: mat4x4<f32>,
    // Size of the picture (xy), and 1 if the motion of the text is drawn (z)
    picture: vec4<f32>,
    /// x: the depth that the lens is focused at.
    focus: vec4<f32>,
}

@group(2) @binding(0) var<uniform> text_views: TextViews;
@group(2) @binding(1) var<storage, read> text_places: array<TextPlace>;
@group(2) @binding(2) var glyph_fields: texture_2d<f32>;
@group(2) @binding(3) var glyph_sampler: sampler;

// FIELD_REACH of vibe-text: the distance in texels that the atlas holds as 0 and 1
const FIELD_REACH: f32 = 12.0;
// How far a quad reaches out of its glyph, in pixels: for the soft edge, and for the motion of
// the text around it. And the same in texels, at most, for a text seen from its side.
const MARGIN: f32 = 2.5;
const WIDEST_MARGIN: f32 = 1024.0;
// The motion of a text is drawn as far as this from its edge, in pixels. Temporal anti-aliasing
// takes the motion of one of the pixels around each.
const MOTION_MARGIN: f32 = 1.5;
// A sample stands for at most so many texels. Thinner strokes than this are rare.
const SAMPLE_TEXELS: f32 = 2.0;

struct Glyph {
    // Top left corner and size of its field, in the lengths of the text
    @location(0) rect: vec4<f32>,
    // Top left corner of the field in the atlas
    @location(1) atlas_origin: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) outline_color: vec4<f32>,
    @location(4) outline: f32,
    @location(5) row: u32,
}

struct GlyphVertex {
    @builtin(position) clip_position: vec4<f32>,
    // Place in the field, in texels
    @location(0) local: vec2<f32>,
    @location(1) world_position: vec3<f32>,
    // Place on the screen now and in the frame before: x, y and w
    @location(2) now: vec3<f32>,
    @location(3) before: vec3<f32>,
    @location(4) @interpolate(flat) field: vec4<f32>,
    @location(5) @interpolate(flat) color: vec4<f32>,
    @location(6) @interpolate(flat) outline_color: vec4<f32>,
    @location(7) @interpolate(flat) outline: f32,
    @location(8) @interpolate(flat) row: u32,
}

struct GlyphPixel {
    // Light times the part of the pixel that is covered (rgb), and that part (a)
    @location(0) light: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

/// How many pixels a point on the screen moves when the text is moved by one texel along `axis`.
fn pixels_of_a_texel(clip: vec4<f32>, axis: vec4<f32>) -> f32 {
    let moved = camera.view_proj * axis;
    let by = (moved.xy * clip.w - clip.xy * moved.w) / (clip.w * clip.w);
    return length(by * 0.5 * text_views.picture.xy);
}

@vertex
fn vs_text(@builtin(vertex_index) index: u32, glyph: Glyph) -> GlyphVertex {
    var corners = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
    let quad = corners[index];
    let corner = vec2<f32>(f32(quad & 1u), f32(quad >> 1u));
    let place = text_places[glyph.row];
    var local = corner * glyph.rect.zw;
    let clip = camera.view_proj * place.to_world * vec4<f32>(glyph.rect.xy + local, 0.0, 1.0);
    if clip.w > 1e-4 {
        let pixels = vec2<f32>(
            pixels_of_a_texel(clip, place.to_world[0]),
            pixels_of_a_texel(clip, place.to_world[1]),
        );
        let margin = min(MARGIN / max(pixels, vec2<f32>(1e-6)), vec2<f32>(WIDEST_MARGIN));
        local += (corner * 2.0 - 1.0) * margin;
    }
    let flat_place = vec4<f32>(glyph.rect.xy + local, 0.0, 1.0);
    let world = place.to_world * flat_place;

    var out: GlyphVertex;
    out.clip_position = camera.view_proj * world;
    if place.params.y > 0.0 {
        // In front of everything
        out.clip_position.z = 0.0;
    }
    out.local = local;
    out.world_position = world.xyz;
    out.now = (text_views.now * world).xyw;
    out.before = (text_views.before * place.before * flat_place).xyw;
    out.field = vec4<f32>(glyph.atlas_origin, glyph.rect.zw);
    out.color = glyph.color;
    out.outline_color = glyph.outline_color;
    out.outline = glyph.outline;
    out.row = glyph.row;
    return out;
}

/// How far a place is inside of the glyph, in texels; less than 0 outside of it.
fn inside_by(field: vec4<f32>, local: vec2<f32>) -> f32 {
    let near = clamp(local, vec2<f32>(0.5), field.zw - 0.5);
    // The four texels around the place are mixed here, and not by the sampler: some drivers give
    // a mixed value back in 8 bits. That is a tenth of a texel, which is most of a pixel for a
    // text that is seen from near, and its edges become twice as wide.
    let place = field.xy + near - 0.5;
    let first = floor(place);
    let part = place - first;
    let uv = (first + 1.0) / vec2<f32>(textureDimensions(glyph_fields));
    let texels = textureGather(0, glyph_fields, glyph_sampler, uv);
    let above = mix(texels.w, texels.z, part.x);
    let below = mix(texels.x, texels.y, part.x);
    let stored = mix(above, below, part.y);
    return (stored * 2.0 - 1.0) * FIELD_REACH - length(local - near);
}

/// The part of a pixel that the glyph covers (x), and the part that it covers with its outline
/// (y). `right` and `down` are the sides of the pixel in texels.
fn covered(in: GlyphVertex, right: vec2<f32>, down: vec2<f32>) -> vec2<f32> {
    let sides = max(vec2<f32>(length(right), length(down)), vec2<f32>(1e-6));
    let shorter = min(sides.x, sides.y);
    // More samples along the longer side, for a text that is seen from its side.
    let most = select(8.0, 4.0, shorter > SAMPLE_TEXELS);
    let count = clamp(round(sides / min(shorter, SAMPLE_TEXELS)), vec2<f32>(1.0), vec2<f32>(most));
    let width = min(max(sides.x / count.x, sides.y / count.y), 2.0 * FIELD_REACH);
    var sum = vec2<f32>(0.0);
    for (var y = 0.5; y < count.y; y += 1.0) {
        for (var x = 0.5; x < count.x; x += 1.0) {
            let place = in.local + right * (x / count.x - 0.5) + down * (y / count.y - 0.5);
            let inside = inside_by(in.field, place);
            sum += clamp(vec2<f32>(inside, inside + in.outline) / width + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
        }
    }
    return sum / (count.x * count.y);
}

/// The colour of a glyph at a pixel (rgb), and how much of the pixel it covers (a).
fn glyph_color(in: GlyphVertex) -> vec4<f32> {
    let right = dpdx(in.local);
    let down = dpdy(in.local);
    let cover = covered(in, right, down);
    let glyph = in.color.a * cover.x;
    var outline = 0.0;
    if in.outline > 0.0 {
        outline = in.outline_color.a * cover.y * (1.0 - glyph);
    }
    let alpha = glyph + outline;

    let margin = MOTION_MARGIN * max(length(right), length(down));
    let draws_motion = text_views.picture.z > 0.0
        && inside_by(in.field, in.local) + in.outline + margin > 0.0;
    if alpha <= 0.0 && !draws_motion {
        discard;
    }
    let color = (in.color.rgb * glyph + in.outline_color.rgb * outline) / max(alpha, 1e-6);
    return vec4<f32>(color, alpha);
}

fn glyph_pixel(in: GlyphVertex, light: vec3<f32>, alpha: f32) -> GlyphPixel {
    let motion = in.before.xy / in.before.z - in.now.xy / in.now.z;
    var out: GlyphPixel;
    out.light = vec4<f32>(light * alpha, alpha);
    out.motion = motion * vec2<f32>(0.5, -0.5);
    return out;
}

/// For text that the scene lights, as a matt surface whose front is where the camera is.
@fragment
fn fs_lit(in: GlyphVertex) -> GlyphPixel {
    let color = glyph_color(in);
    if text_views.picture.w > 0.0 { return glyph_pixel(in, color.rgb, color.a); }
    let place = text_places[in.row].to_world;
    var surface: Surface;
    surface.position = in.world_position;
    surface.viewer = toward_viewer(in.world_position);
    let normal = normalize(cross(place[0].xyz, place[1].xyz));
    surface.normal = select(-normal, normal, dot(normal, surface.viewer) > 0.0);
    surface.flat_normal = surface.normal;
    surface.albedo = color.rgb;
    surface.metallic = 0.0;
    surface.roughness = 1.0;
    surface.emissive = vec3<f32>(0.0);
    surface.occlusion = 1.0;
    surface.pixel = vec2<i32>(in.clip_position.xy);
    return glyph_pixel(in, light_of(surface), color.a);
}

/// For text that shines on its own.
@fragment
fn fs_shining(in: GlyphVertex) -> GlyphPixel {
    let color = glyph_color(in);
    if text_views.picture.w > 0.0 { return glyph_pixel(in, color.rgb, color.a); }
    // A luminance, as the glow of a material, so the exposure of the camera applies to it.
    let light = color.rgb * text_places[in.row].params.x * lighting.exposure;
    let seen = through_air(light, air_between(in.world_position));
    var foggy = apply_fog(seen, in.world_position, eye_of(in.world_position));
    foggy = max(foggy + light_in_air(in.world_position), vec3<f32>(0.0));
    return glyph_pixel(in, min(foggy, vec3<f32>(MAX_LIGHT)), color.a);
}

/// How far a text is, for the lens of the camera: where it covers a tenth of a pixel or more, so
/// that the soft edge of a letter is not mixed with the blur behind it.
@fragment
fn fs_depth(in: GlyphVertex) {
    if text_places[in.row].params.y > 0.0 || glyph_color(in).a < 0.1 { discard; }
}

/// The same for a text in front of everything, which has no distance of its own. It gets that of
/// the focus, so it is always sharp.
@fragment
fn fs_depth_in_front(in: GlyphVertex) -> @builtin(frag_depth) f32 {
    if text_places[in.row].params.y <= 0.0 || glyph_color(in).a < 0.1 { discard; }
    return text_views.focus.x;
}
