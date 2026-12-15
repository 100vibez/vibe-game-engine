// Draws sprites: pictures, or parts of pictures, in the world. `apply_fog` is in fog.wgsl.
//
// Each sprite is one quad. The pictures hold colours that are multiplied by their transparency,
// so a colour that is mixed with a transparent one stays the same colour.

// NOTE: This struct must match Views in pass/sprite_pass.rs exactly!
struct SpriteViews {
    // With the movement of the samples in this frame
    drawn: mat4x4<f32>,
    // Without it
    now: mat4x4<f32>,
    before: mat4x4<f32>,
    camera_position: vec4<f32>,
    // Size of the target (xy)
    target_size: vec4<f32>,
    // Towards the camera along its view (xyz), and 1 for an orthographic camera (w)
    toward_viewer: vec4<f32>,
}

@group(0) @binding(0) var<uniform> views: SpriteViews;
@group(0) @binding(1) var<uniform> fog: FogParams;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

// The brightest light that the HDR picture can hold.
const MAX_LIGHT: f32 = 65504.0;
// How far a quad reaches out of its sprite for the motion around it, in pixels.
const MARGIN: f32 = 2.0;
// A part of a smaller version below this is rounding.
const ROUNDING: f32 = 1.0 / 256.0;

// NOTE: This struct must match SpriteRow in sprite/row.rs exactly!
struct Sprite {
    // From a pixel of the picture to the one on its right, and to the one below it
    @location(0) right: vec3<f32>,
    @location(1) down: vec3<f32>,
    @location(2) place: vec3<f32>,
    // The point that is at `place`, as parts of the width and the height
    @location(3) anchor: vec2<f32>,
    // Left, top, width and height in the picture. A width of 0 is the whole picture
    @location(4) rect: vec4<u32>,
    @location(5) color: vec4<f32>,
}

// Where the sprite was in the frame before. NOTE: It must match SpritePlace in sprite/row.rs!
struct SpriteBefore {
    @location(6) right: vec3<f32>,
    @location(7) down: vec3<f32>,
    @location(8) place: vec3<f32>,
}

struct SpriteVertex {
    @builtin(position) clip_position: vec4<f32>,
    // Place in the picture, in pixels
    @location(0) texel: vec2<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    // The part of the picture that may be read: left, top, right and bottom
    @location(3) @interpolate(flat) part: vec4<f32>,
    // The smallest version that may be read (x), and 1 to read pixel by pixel (y)
    @location(4) @interpolate(flat) reading: vec2<f32>,
}

struct MovingVertex {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) part: vec4<f32>,
    @location(4) @interpolate(flat) reading: vec2<f32>,
    // Place in the sprite: from 0 to 1 inside of it
    @location(5) corner: vec2<f32>,
    // Place on the screen now and in the frame before: x, y and w
    @location(6) now: vec3<f32>,
    @location(7) before: vec3<f32>,
}

struct MovingPixel {
    @location(0) light: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

fn size_of(sprite: Sprite) -> vec2<f32> {
    return vec2<f32>(select(sprite.rect.zw, textureDimensions(picture), sprite.rect.z == 0u));
}

/// The smallest version of the picture in which no pixel holds something of both sides of an
/// edge, along one side of the picture. All versions are used for the whole side.
fn smallest_version(first: u32, end: u32, size: u32) -> u32 {
    if first == 0u && end == size {
        return 31u;
    }
    // A pixel of version n is made of 2^n pixels, counted from 0.
    return countTrailingZeros(first | end | size);
}

/// The corner of a quad. The first six vertices are for pictures whose colours are mixed, and
/// the next six for those that are read pixel by pixel.
fn corner_of(index: u32) -> vec2<f32> {
    var corners = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
    let quad = corners[index % 6u];
    return vec2<f32>(f32(quad & 1u), f32(quad >> 1u));
}

fn vertex_at(index: u32, sprite: Sprite, corner: vec2<f32>) -> SpriteVertex {
    let size = textureDimensions(picture);
    let whole = sprite.rect.z == 0u;
    let first = select(sprite.rect.xy, vec2<u32>(0u), whole);
    // Outside the picture, the pixels at its edge go on.
    let start = min(first, size - 1u);
    let end = clamp(first + select(sprite.rect.zw, size, whole), start + 1u, size);
    let versions = min(
        min(smallest_version(start.x, end.x, size.x), smallest_version(start.y, end.y, size.y)),
        textureNumLevels(picture) - 1u,
    );
    let local = (corner - sprite.anchor) * size_of(sprite);
    let world = sprite.place + sprite.right * local.x + sprite.down * local.y;

    var out: SpriteVertex;
    out.clip_position = views.drawn * vec4<f32>(world, 1.0);
    out.texel = vec2<f32>(first) + corner * size_of(sprite);
    out.world_position = world;
    out.color = sprite.color;
    out.part = vec4<f32>(vec2<f32>(start), vec2<f32>(end));
    out.reading = vec2<f32>(f32(versions), select(0.0, 1.0, index >= 6u));
    return out;
}

@vertex
fn vs_sprite(@builtin(vertex_index) index: u32, sprite: Sprite) -> SpriteVertex {
    return vertex_at(index, sprite, corner_of(index));
}

/// How many pixels a point on the screen moves when it is moved by `axis` in the world.
fn pixels_along(clip: vec4<f32>, axis: vec3<f32>) -> f32 {
    let moved = views.drawn * vec4<f32>(axis, 0.0);
    let by = (moved.xy * clip.w - clip.xy * moved.w) / (clip.w * clip.w);
    return length(by * 0.5 * views.target_size.xy);
}

/// For a frame that mixes pictures over time: the quad is a little larger than the sprite, and
/// knows where the sprite was.
@vertex
fn vs_moving(
    @builtin(vertex_index) index: u32,
    sprite: Sprite,
    before: SpriteBefore,
) -> MovingVertex {
    let size = size_of(sprite);
    var corner = corner_of(index);
    let clip = vertex_at(index, sprite, corner).clip_position;
    if clip.w > 1e-4 {
        let pixels = vec2<f32>(
            pixels_along(clip, sprite.right * size.x),
            pixels_along(clip, sprite.down * size.y),
        );
        // A sprite that is seen from its side gets no endless quad.
        corner += (corner * 2.0 - 1.0) * min(MARGIN / max(pixels, vec2<f32>(1e-6)), vec2<f32>(8.0));
    }
    let drawn = vertex_at(index, sprite, corner);
    let local = (corner - sprite.anchor) * size;
    let was = before.place + before.right * local.x + before.down * local.y;

    var out: MovingVertex;
    out.clip_position = drawn.clip_position;
    out.texel = drawn.texel;
    out.world_position = drawn.world_position;
    out.color = drawn.color;
    out.part = drawn.part;
    out.reading = drawn.reading;
    out.corner = corner;
    out.now = (views.now * vec4<f32>(drawn.world_position, 1.0)).xyw;
    out.before = (views.before * vec4<f32>(was, 1.0)).xyw;
    return out;
}

/// The version of the picture whose pixels are as large as those of the screen. `right` and
/// `down` are the sides of a pixel of the screen, in pixels of the picture.
fn version_of(right: vec2<f32>, down: vec2<f32>, reading: vec2<f32>) -> f32 {
    let longer = sqrt(max(dot(right, right), dot(down, down)));
    let version = min(log2(max(longer, 1.0)), reading.x);
    return select(version, floor(version + 0.5), reading.y > 0.0);
}

/// The colour at a place in one version of the picture. Only pixels of `part` are read.
fn color_in(version: f32, texel: vec2<f32>, part: vec4<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    // Half a pixel of this version. Closer to an edge, the sampler mixes in what is beside it.
    let half_pixel = 0.5 * size / vec2<f32>(textureDimensions(picture, u32(version)));
    let margin = min(half_pixel, (part.zw - part.xy) * 0.5);
    let inside = min(max(texel, part.xy + margin), part.zw - margin);
    return textureSampleLevel(picture, picture_sampler, inside / size, version);
}

/// The colour at a place in the picture, mixed from the two versions around `version`.
fn color_at(version: f32, texel: vec2<f32>, part: vec4<f32>) -> vec4<f32> {
    let larger = floor(version);
    let color = color_in(larger, texel, part);
    let share = version - larger;
    if share < ROUNDING {
        return color;
    }
    return mix(color, color_in(larger + 1.0, texel, part), share);
}

/// Where the ray of the camera that sees a place starts: the camera's position in perspective,
/// and the point of the plane of an orthographic camera behind the place (REQ-RND-058).
fn eye_of(place: vec3<f32>) -> vec3<f32> {
    let eye = views.camera_position.xyz;
    if views.toward_viewer.w == 0.0 {
        return eye;
    }
    let back = views.toward_viewer.xyz;
    return place + back * dot(eye - place, back);
}

/// The light of a pixel, from the colour of the picture at it.
fn light_of(stored: vec4<f32>, color: vec4<f32>, world_position: vec3<f32>) -> vec4<f32> {
    let alpha = stored.a * color.a;
    // The colour without its transparency, for the fog.
    let own = stored.rgb / max(stored.a, 1e-6) * color.rgb;
    let foggy = apply_fog(own, world_position, eye_of(world_position));
    return vec4<f32>(min(foggy, vec3<f32>(MAX_LIGHT)) * alpha, alpha);
}

@fragment
fn fs_sprite(in: SpriteVertex) -> @location(0) vec4<f32> {
    let version = version_of(dpdx(in.texel), dpdy(in.texel), in.reading);
    return light_of(color_at(version, in.texel, in.part), in.color, in.world_position);
}

/// Whether a place is in the sprite. `corner` is 0 to 1 there.
fn is_inside(corner: vec2<f32>) -> bool {
    return all(corner >= vec2<f32>(0.0)) && all(corner <= vec2<f32>(1.0));
}

/// The motion is also drawn one pixel around what is seen of the sprite, since temporal
/// anti-aliasing takes the motion of one of the pixels around each. Where the picture is
/// transparent, what is behind the sprite keeps its own motion.
@fragment
fn fs_moving(in: MovingVertex) -> MovingPixel {
    let right = dpdx(in.texel);
    let down = dpdy(in.texel);
    let corner_right = dpdx(in.corner);
    let corner_down = dpdy(in.corner);
    let version = version_of(right, down, in.reading);
    var stored = vec4<f32>(0.0);
    if is_inside(in.corner) {
        stored = color_at(version, in.texel, in.part);
    }
    var seen = stored.a * in.color.a > 0.0;
    for (var i = 0; i < 9 && !seen; i++) {
        let step = vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
        if is_inside(in.corner + corner_right * step.x + corner_down * step.y) {
            let near = color_at(version, in.texel + right * step.x + down * step.y, in.part);
            seen = near.a * in.color.a > 0.0;
        }
    }
    if !seen {
        discard;
    }
    let motion = in.before.xy / in.before.z - in.now.xy / in.now.z;
    var out: MovingPixel;
    out.light = light_of(stored, in.color, in.world_position);
    out.motion = motion * vec2<f32>(0.5, -0.5);
    return out;
}
