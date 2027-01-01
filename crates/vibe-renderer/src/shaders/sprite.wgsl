// Draws sprites: pictures, or parts of pictures, in the world. `apply_fog` is in fog.wgsl.
//
// Each sprite is one quad. The pictures hold colours that are multiplied by their transparency,
// so a colour that is mixed with a transparent one stays the same colour.

// NOTE: This struct must match Views in pass/sprite_pass.rs exactly!
struct SpriteViews {
    // The lens with the movement of the samples in this frame, and the view
    projection: mat4x4<f32>,
    view: mat4x4<f32>,
    // Both without that movement
    now: mat4x4<f32>,
    before: mat4x4<f32>,
    camera_position: vec4<f32>,
    // Size of the target (xy)
    target_size: vec4<f32>,
    // Towards the camera along its view (xyz), and 1 for an orthographic camera (w)
    toward_viewer: vec4<f32>,
    // For sprites that face the camera: its right and its up, and a level right for those that
    // stand upright. Now (0) and in the frame before (1)
    facing: array<Facing, 2>,
    // The blur of the lens (sprite_lens.wgsl)
    lens: vec4<f32>,
}

// NOTE: This struct must match facing_of in pass/sprite_pass.rs exactly!
struct Facing {
    right: vec4<f32>,
    up: vec4<f32>,
    level_right: vec4<f32>,
}

// How far from their places the rows of the draw call are drawn (xyz), now and in the frame
// before. NOTE: This struct must match the shifts in pass/sprite_pass/shifts.rs!
struct Shift {
    now: vec4<f32>,
    before: vec4<f32>,
}

@group(0) @binding(0) var<uniform> views: SpriteViews;
@group(0) @binding(1) var<uniform> fog: FogParams;
@group(0) @binding(2) var<uniform> shift: Shift;
// The light of the sky on matt surfaces, which lights the fog; black without a sky.
@group(0) @binding(3) var sky_matt: texture_cube<f32>;
@group(0) @binding(4) var sky_sampler: sampler;
// The pictures of the draw call, and their samplers. A sprite names one by its place. NOTE: The
// number must match PICTURES_PER_DRAW in sprite/pictures.rs!
@group(1) @binding(0) var picture0: texture_2d<f32>;
@group(1) @binding(1) var picture1: texture_2d<f32>;
@group(1) @binding(2) var picture2: texture_2d<f32>;
@group(1) @binding(3) var picture3: texture_2d<f32>;
@group(1) @binding(4) var picture4: texture_2d<f32>;
@group(1) @binding(5) var picture5: texture_2d<f32>;
@group(1) @binding(6) var picture6: texture_2d<f32>;
@group(1) @binding(7) var picture7: texture_2d<f32>;
@group(1) @binding(8) var sampler0: sampler;
@group(1) @binding(9) var sampler1: sampler;
@group(1) @binding(10) var sampler2: sampler;
@group(1) @binding(11) var sampler3: sampler;
@group(1) @binding(12) var sampler4: sampler;
@group(1) @binding(13) var sampler5: sampler;
@group(1) @binding(14) var sampler6: sampler;
@group(1) @binding(15) var sampler7: sampler;

// The brightest light that the HDR picture can hold.
const MAX_LIGHT: f32 = 65504.0;
// How far a quad reaches out of its sprite for the motion around it, in pixels.
const MARGIN: f32 = 3.0;
// The pixels up to two away, the nearest first: where the motion is drawn around the sprite.
const AROUND: array<vec2<f32>, 24> = array<vec2<f32>, 24>(
    vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, -1.0), vec2<f32>(0.0, 1.0),
    vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 1.0),
    vec2<f32>(-2.0, 0.0), vec2<f32>(2.0, 0.0), vec2<f32>(0.0, -2.0), vec2<f32>(0.0, 2.0),
    vec2<f32>(-2.0, -1.0), vec2<f32>(2.0, -1.0), vec2<f32>(-2.0, 1.0), vec2<f32>(2.0, 1.0),
    vec2<f32>(-1.0, -2.0), vec2<f32>(1.0, -2.0), vec2<f32>(-1.0, 2.0), vec2<f32>(1.0, 2.0),
    vec2<f32>(-2.0, -2.0), vec2<f32>(2.0, -2.0), vec2<f32>(-2.0, 2.0), vec2<f32>(2.0, 2.0),
);
// A part of a smaller version below this is rounding.
const ROUNDING: f32 = 1.0 / 256.0;
// Where a sprite is turned to. NOTE: The numbers must match SpriteFacing in sprite/facing.rs!
const FACING_CAMERA: u32 = 1u;
const FACING_CAMERA_UPRIGHT: u32 = 2u;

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
    // Which picture of the draw call it shows (x), and where it is turned to (y)
    @location(6) kind: vec2<u32>,
}

// Where the sprite was in the frame before. NOTE: It must match SpritePlace in sprite/row.rs!
struct SpriteBefore {
    @location(7) right: vec3<f32>,
    @location(8) down: vec3<f32>,
    @location(9) place: vec3<f32>,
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
    @location(5) @interpolate(flat) picture: u32,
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
    @location(8) @interpolate(flat) picture: u32,
}

struct MovingPixel {
    @location(0) light: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

/// The size of a version of a picture of the draw call.
fn picture_size(picture: u32, version: u32) -> vec2<u32> {
    switch picture {
        case 0u: { return textureDimensions(picture0, version); }
        case 1u: { return textureDimensions(picture1, version); }
        case 2u: { return textureDimensions(picture2, version); }
        case 3u: { return textureDimensions(picture3, version); }
        case 4u: { return textureDimensions(picture4, version); }
        case 5u: { return textureDimensions(picture5, version); }
        case 6u: { return textureDimensions(picture6, version); }
        default: { return textureDimensions(picture7, version); }
    }
}

/// How many versions a picture of the draw call has.
fn picture_versions(picture: u32) -> u32 {
    switch picture {
        case 0u: { return textureNumLevels(picture0); }
        case 1u: { return textureNumLevels(picture1); }
        case 2u: { return textureNumLevels(picture2); }
        case 3u: { return textureNumLevels(picture3); }
        case 4u: { return textureNumLevels(picture4); }
        case 5u: { return textureNumLevels(picture5); }
        case 6u: { return textureNumLevels(picture6); }
        default: { return textureNumLevels(picture7); }
    }
}

/// Reads a picture of the draw call with its sampler.
fn picture_read(picture: u32, place: vec2<f32>, version: f32) -> vec4<f32> {
    switch picture {
        case 0u: { return textureSampleLevel(picture0, sampler0, place, version); }
        case 1u: { return textureSampleLevel(picture1, sampler1, place, version); }
        case 2u: { return textureSampleLevel(picture2, sampler2, place, version); }
        case 3u: { return textureSampleLevel(picture3, sampler3, place, version); }
        case 4u: { return textureSampleLevel(picture4, sampler4, place, version); }
        case 5u: { return textureSampleLevel(picture5, sampler5, place, version); }
        case 6u: { return textureSampleLevel(picture6, sampler6, place, version); }
        default: { return textureSampleLevel(picture7, sampler7, place, version); }
    }
}

fn size_of(sprite: Sprite) -> vec2<f32> {
    return vec2<f32>(select(sprite.rect.zw, picture_size(sprite.kind.x, 0u), sprite.rect.z == 0u));
}

/// A side of a pixel of a sprite in the world, in the frame `when` (0 now, 1 before). That of a
/// sprite that faces the camera is in the plane that it faces: x to the right and y up.
fn in_world(side: vec3<f32>, facing: u32, when: u32) -> vec3<f32> {
    let axes = views.facing[when];
    switch facing {
        case FACING_CAMERA: { return axes.right.xyz * side.x + axes.up.xyz * side.y; }
        case FACING_CAMERA_UPRIGHT: {
            return axes.level_right.xyz * side.x + vec3<f32>(0.0, side.y, 0.0);
        }
        default: { return side; }
    }
}

/// The sides of a pixel of a sprite in the world now: to the right, and down.
fn sides_of(sprite: Sprite) -> array<vec3<f32>, 2> {
    let facing = sprite.kind.y;
    return array<vec3<f32>, 2>(in_world(sprite.right, facing, 0u), in_world(sprite.down, facing, 0u));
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

/// The corner of a quad. The vertices come in sixes: the number of the six has one bit for
/// each picture of the draw call, which is set for one that is read pixel by pixel.
fn corner_of(index: u32) -> vec2<f32> {
    var corners = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
    let quad = corners[index % 6u];
    return vec2<f32>(f32(quad & 1u), f32(quad >> 1u));
}

fn vertex_at(index: u32, sprite: Sprite, corner: vec2<f32>) -> SpriteVertex {
    let picture = sprite.kind.x;
    let size = picture_size(picture, 0u);
    let whole = sprite.rect.z == 0u;
    let first = select(sprite.rect.xy, vec2<u32>(0u), whole);
    // Outside the picture, the pixels at its edge go on.
    let start = min(first, size - 1u);
    let end = clamp(first + select(sprite.rect.zw, size, whole), start + 1u, size);
    let versions = min(
        min(smallest_version(start.x, end.x, size.x), smallest_version(start.y, end.y, size.y)),
        picture_versions(picture) - 1u,
    );
    let local = (corner - sprite.anchor) * size_of(sprite);
    let sides = sides_of(sprite);
    let world = shift.now.xyz + sprite.place + sides[0] * local.x + sides[1] * local.y;

    var out: SpriteVertex;
    out.clip_position = clip_of_place(views.projection, views.view, views.camera_position.xyz, world);
    out.texel = vec2<f32>(first) + corner * size_of(sprite);
    out.world_position = world;
    out.color = sprite.color;
    out.part = vec4<f32>(vec2<f32>(start), vec2<f32>(end));
    let nearest = ((index / 6u) >> picture) & 1u;
    out.reading = vec2<f32>(f32(versions), f32(nearest));
    out.picture = picture;
    return out;
}

@vertex
fn vs_sprite(@builtin(vertex_index) index: u32, sprite: Sprite) -> SpriteVertex {
    return vertex_at(index, sprite, corner_of(index));
}

/// How many pixels a point on the screen moves when it is moved by `axis` in the world.
fn pixels_along(clip: vec4<f32>, axis: vec3<f32>) -> f32 {
    let turned = views.view * vec4<f32>(axis, 0.0);
    let moved = views.projection * vec4<f32>(turned.xyz, 0.0);
    let by = (moved.xy * clip.w - clip.xy * moved.w) / (clip.w * clip.w);
    return length(by * 0.5 * views.target_size.xy);
}

/// The corner of a quad that is larger than the sprite by `margin` pixels on each side, but by
/// at most `most` times the size of the sprite: one that is seen from its side gets no endless
/// quad.
fn wide_corner(sprite: Sprite, corner: vec2<f32>, clip: vec4<f32>, margin: f32, most: f32) -> vec2<f32> {
    let size = size_of(sprite);
    let sides = sides_of(sprite);
    let pixels = vec2<f32>(
        pixels_along(clip, sides[0] * size.x),
        pixels_along(clip, sides[1] * size.y),
    );
    return corner + (corner * 2.0 - 1.0) * min(margin / max(pixels, vec2<f32>(1e-6)), vec2<f32>(most));
}

/// For a frame that mixes pictures over time: the quad is a little larger than the sprite, and
/// knows where the sprite was.
@vertex
fn vs_moving(
    @builtin(vertex_index) index: u32,
    sprite: Sprite,
    before: SpriteBefore,
) -> MovingVertex {
    var corner = corner_of(index);
    let clip = vertex_at(index, sprite, corner).clip_position;
    if clip.w > 1e-4 {
        corner = wide_corner(sprite, corner, clip, MARGIN, 8.0);
    }
    return moving_vertex(index, sprite, before, corner);
}

fn moving_vertex(index: u32, sprite: Sprite, before: SpriteBefore, corner: vec2<f32>) -> MovingVertex {
    let size = size_of(sprite);
    let drawn = vertex_at(index, sprite, corner);
    let local = (corner - sprite.anchor) * size;
    let facing = sprite.kind.y;
    let was = shift.before.xyz + before.place + in_world(before.right, facing, 1u) * local.x
        + in_world(before.down, facing, 1u) * local.y;

    var out: MovingVertex;
    out.clip_position = drawn.clip_position;
    out.texel = drawn.texel;
    out.world_position = drawn.world_position;
    out.color = drawn.color;
    out.part = drawn.part;
    out.reading = drawn.reading;
    out.picture = drawn.picture;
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

/// The colour at a place in one version of a picture. Only pixels of `part` are read.
fn color_in(picture: u32, version: f32, texel: vec2<f32>, part: vec4<f32>) -> vec4<f32> {
    let size = vec2<f32>(picture_size(picture, 0u));
    // Half a pixel of this version. Closer to an edge, the sampler mixes in what is beside it.
    let half_pixel = 0.5 * size / vec2<f32>(picture_size(picture, u32(version)));
    let margin = min(half_pixel, (part.zw - part.xy) * 0.5);
    let inside = min(max(texel, part.xy + margin), part.zw - margin);
    return picture_read(picture, inside / size, version);
}

/// The colour at a place in a picture, mixed from the two versions around `version`.
fn color_at(picture: u32, version: f32, texel: vec2<f32>, part: vec4<f32>) -> vec4<f32> {
    let larger = floor(version);
    let color = color_in(picture, larger, texel, part);
    let share = version - larger;
    if share < ROUNDING {
        return color;
    }
    return mix(color, color_in(picture, larger + 1.0, texel, part), share);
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

/// The average light of the sky around the fog (fog.wgsl): the mean of the light on a matt
/// surface that faces up and one that faces down.
fn fog_sky_light() -> vec3<f32> {
    let up = textureSampleLevel(sky_matt, sky_sampler, vec3<f32>(0.0, 1.0, 0.0), 0.0).rgb;
    let down = textureSampleLevel(sky_matt, sky_sampler, vec3<f32>(0.0, -1.0, 0.0), 0.0).rgb;
    return 0.5 * (up + down);
}

/// The light of a pixel, from the colour of the picture at it.
fn light_of(stored: vec4<f32>, color: vec4<f32>, world_position: vec3<f32>) -> vec4<f32> {
    let alpha = stored.a * color.a;
    // The colour without its transparency, for the fog.
    let own = stored.rgb / max(stored.a, 1e-6) * color.rgb;
    if views.target_size.z > 0.0 { return vec4<f32>(own * alpha, alpha); }
    var foggy = apply_fog(own, world_position, eye_of(world_position));
    foggy = max(foggy + light_in_air(world_position), vec3<f32>(0.0));
    return vec4<f32>(min(foggy, vec3<f32>(MAX_LIGHT)) * alpha, alpha);
}

@fragment
fn fs_sprite(in: SpriteVertex) -> @location(0) vec4<f32> {
    let version = version_of(dpdx(in.texel), dpdy(in.texel), in.reading);
    let stored = color_at(in.picture, version, in.texel, in.part);
    return light_of(stored, in.color, in.world_position);
}

/// Whether a place is in the sprite. `corner` is 0 to 1 there.
fn is_inside(corner: vec2<f32>) -> bool {
    return all(corner >= vec2<f32>(0.0)) && all(corner <= vec2<f32>(1.0));
}

/// A sprite without blur at a pixel: its colour there, and whether the sprite is seen there or
/// up to two pixels away.
struct Sharp {
    stored: vec4<f32>,
    seen: bool,
}

/// The motion is also drawn two pixels around what is seen of the sprite. Temporal
/// anti-aliasing takes the motion of one of the 3 × 3 pixels around each, and a pixel at the
/// edge of the sprite that it leaves uncovered in a frame keeps the light of the frames before
/// only with the sprite's motion (#898). Where the picture is transparent farther away, what is
/// behind the sprite keeps its own motion.
fn sharp_at(in: MovingVertex, right: vec2<f32>, down: vec2<f32>, corner_right: vec2<f32>, corner_down: vec2<f32>) -> Sharp {
    let version = version_of(right, down, in.reading);
    var stored = vec4<f32>(0.0);
    if is_inside(in.corner) {
        stored = color_at(in.picture, version, in.texel, in.part);
    }
    var seen = stored.a * in.color.a > 0.0;
    var around = AROUND;
    for (var i = 0; i < 24 && !seen; i++) {
        let step = around[i];
        if is_inside(in.corner + corner_right * step.x + corner_down * step.y) {
            let place = in.texel + right * step.x + down * step.y;
            let near = color_at(in.picture, version, place, in.part);
            seen = near.a * in.color.a > 0.0;
        }
    }
    return Sharp(stored, seen);
}

fn motion_of(in: MovingVertex) -> vec2<f32> {
    return (in.before.xy / in.before.z - in.now.xy / in.now.z) * vec2<f32>(0.5, -0.5);
}

@fragment
fn fs_moving(in: MovingVertex) -> MovingPixel {
    let sharp = sharp_at(in, dpdx(in.texel), dpdy(in.texel), dpdx(in.corner), dpdy(in.corner));
    if !sharp.seen {
        discard;
    }
    return MovingPixel(light_of(sharp.stored, in.color, in.world_position), motion_of(in));
}
