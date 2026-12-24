// Sprites with the blur of their own distance, for a camera with a lens (REQ-RND-100, ADR-0179).
// This text comes after sprite.wgsl.
//
// A sprite is drawn after the lens, over the finished blur of the solid things. A pixel gets
// the mean of the sprite over the disc of its blur, so a flake near the camera gets large and
// thin, and keeps its light. `views.lens` has the radius infinitely far away in pixels (x), the
// focus in metres (y) and the largest radius in pixels (z).

// Less blur than this, in pixels, is none.
const SHARP: f32 = 0.5;
// A sprite whose blur leaves it less cover than this is a veil, and has no motion of its own: what
// is behind it is seen. That is told from its size, not from the pixel: between the thin lines of a
// large sprite there is little cover too, and only the sprite can tell how they move.
const VEIL: f32 = 0.2;
// Less cover than this is not seen.
const SEEN: f32 = 0.02;
// The motion is drawn this many pixels around what is seen.
const AROUND_BLUR: f32 = 2.0;

/// The place of a pixel in the sprite, and how that changes from pixel to pixel.
struct Footprint {
    right: vec2<f32>,
    down: vec2<f32>,
    corner_right: vec2<f32>,
    corner_down: vec2<f32>,
}

/// The radius of the blur at a distance, in pixels.
fn blur_at(distance: f32) -> f32 {
    return min(abs(views.lens.x * (distance - views.lens.y) / distance), views.lens.z);
}

/// A corner of the quad, larger than the sprite by its blur and by `margin` pixels.
fn soft_corner(index: u32, sprite: Sprite, margin: f32) -> vec2<f32> {
    let corner = corner_of(index);
    let clip = vertex_at(index, sprite, corner).clip_position;
    if clip.w <= 1e-4 { return corner; }
    let radius = blur_at(clip.w);
    // The soft edge of the disc is a pixel wide.
    let blur = select(0.0, radius + 1.0, radius > SHARP);
    return wide_corner(sprite, corner, clip, blur + margin, 1024.0);
}

@vertex
fn vs_lens(@builtin(vertex_index) index: u32, sprite: Sprite) -> MovingVertex {
    let still = SpriteBefore(sprite.right, sprite.down, sprite.place);
    return moving_vertex(index, sprite, still, soft_corner(index, sprite, 0.0));
}

/// The motion alone. A veil gets no pixels here.
@vertex
fn vs_lens_moving(@builtin(vertex_index) index: u32, sprite: Sprite, before: SpriteBefore) -> MovingVertex {
    var out = moving_vertex(index, sprite, before, soft_corner(index, sprite, MARGIN));
    if most_cover(sprite, index) * out.color.a < VEIL {
        out.clip_position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    }
    return out;
}

/// The most that a sprite can cover of a pixel: its area as a part of that of its blur.
fn most_cover(sprite: Sprite, index: u32) -> f32 {
    let clip = vertex_at(index, sprite, vec2<f32>(0.5)).clip_position;
    if clip.w <= 1e-4 { return 1.0; }
    let radius = blur_at(clip.w);
    if radius <= SHARP { return 1.0; }
    let size = size_of(sprite);
    let sides = sides_of(sprite);
    let area = pixels_along(clip, sides[0] * size.x) * pixels_along(clip, sides[1] * size.y);
    return min(area / (3.1416 * radius * radius), 1.0);
}

/// How much of the square from `at - half` to `at + half` is in the sprite.
fn part_inside(at: vec2<f32>, half: vec2<f32>) -> f32 {
    let part = saturate(at + half) - saturate(at - half);
    return part.x * part.y / max(4.0 * half.x * half.y, 1e-12);
}

/// How a blurred sprite reads its picture: as color_at, but the sizes are asked for once for all
/// reads of a pixel. They were a third of the time of the pass.
struct SoftReading {
    picture: u32,
    larger: f32,
    // The share of the next smaller version
    share: f32,
    size: vec2<f32>,
    part: vec4<f32>,
    // Half a pixel of the two versions, where the sampler mixes in what is beside the part
    margin: vec2<f32>,
    smaller_margin: vec2<f32>,
}

fn soft_reading(in: MovingVertex, right: vec2<f32>, down: vec2<f32>) -> SoftReading {
    let version = version_of(right, down, in.reading);
    var out: SoftReading;
    out.picture = in.picture;
    out.larger = floor(version);
    out.share = version - out.larger;
    if out.share < ROUNDING { out.share = 0.0; }
    out.size = vec2<f32>(picture_size(in.picture, 0u));
    out.part = in.part;
    let most = (in.part.zw - in.part.xy) * 0.5;
    out.margin = min(vec2<f32>(0.5), most);
    if out.larger > 0.0 { out.margin = margin_in(out, out.larger, most); }
    if out.share > 0.0 { out.smaller_margin = margin_in(out, out.larger + 1.0, most); }
    return out;
}

fn margin_in(reading: SoftReading, version: f32, most: vec2<f32>) -> vec2<f32> {
    let size = vec2<f32>(picture_size(reading.picture, u32(version)));
    return min(0.5 * reading.size / size, most);
}

fn soft_read(reading: SoftReading, texel: vec2<f32>) -> vec4<f32> {
    let color = soft_read_in(reading, texel, reading.larger, reading.margin);
    if reading.share == 0.0 { return color; }
    let smaller = soft_read_in(reading, texel, reading.larger + 1.0, reading.smaller_margin);
    return mix(color, smaller, reading.share);
}

fn soft_read_in(reading: SoftReading, texel: vec2<f32>, version: f32, margin: vec2<f32>) -> vec4<f32> {
    let inside = min(max(texel, reading.part.xy + margin), reading.part.zw - margin);
    return picture_read(reading.picture, inside / reading.size, version);
}

/// The mean over the disc, by samples of the disc: for a sprite larger than its blur.
fn over_disc(in: MovingVertex, radius: f32, by: Footprint) -> vec4<f32> {
    let count = select(select(24, 12, radius < 8.0), 8, radius < 3.0);
    // Each sample stands for a square of this half side.
    let half = max(radius * sqrt(3.1416 / f32(count)) * 0.5, 0.5);
    let reading = soft_reading(in, by.right * 2.0 * half, by.down * 2.0 * half);
    let half_corner = (abs(by.corner_right) + abs(by.corner_down)) * half;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < count; i++) {
        let turn = f32(i) * 2.399963;
        let step = vec2<f32>(cos(turn), sin(turn)) * radius * sqrt((f32(i) + 0.5) / f32(count));
        let part = part_inside(in.corner + by.corner_right * step.x + by.corner_down * step.y, half_corner);
        if part > 0.0 {
            sum += soft_read(reading, in.texel + by.right * step.x + by.down * step.y) * part;
        }
    }
    return sum / f32(count);
}

/// The same by samples of the sprite, whose sides on the screen are `wide` and `high`: for a
/// sprite smaller than its blur. A small one needs a single sample.
fn over_sprite(in: MovingVertex, radius: f32, by: Footprint, wide: vec2<f32>, high: vec2<f32>) -> vec4<f32> {
    let sides = vec2<f32>(length(wide), length(high));
    let count = vec2<i32>(clamp(ceil(sides * 1.5 / radius), vec2<f32>(1.0), vec2<f32>(3.0)));
    let cell = 1.0 / vec2<f32>(count);
    // The edge of the disc is as soft as a cell is wide.
    let soft = max(max(sides.x * cell.x, sides.y * cell.y), 1.0);
    let across = (by.right * wide.x + by.down * wide.y) * cell.x;
    let along = (by.right * high.x + by.down * high.y) * cell.y;
    let reading = soft_reading(in, across, along);
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < count.y; y++) {
        for (var x = 0; x < count.x; x++) {
            let away = (vec2<f32>(vec2<i32>(x, y)) + 0.5) * cell - in.corner;
            let step = wide * away.x + high * away.y;
            let part = saturate((radius - length(step)) / soft + 0.5);
            if part > 0.0 {
                sum += soft_read(reading, in.texel + by.right * step.x + by.down * step.y) * part;
            }
        }
    }
    let area = abs(wide.x * high.y - wide.y * high.x) * cell.x * cell.y;
    return sum * area / (3.1416 * (radius * radius + soft * soft / 12.0));
}

fn soft_color(in: MovingVertex, radius: f32, by: Footprint) -> vec4<f32> {
    let turned = by.corner_right.x * by.corner_down.y - by.corner_right.y * by.corner_down.x;
    if abs(turned) > 1e-12 {
        // The sides of the sprite in pixels of the screen.
        let wide = vec2<f32>(by.corner_down.y, -by.corner_right.y) / turned;
        let high = vec2<f32>(-by.corner_down.x, by.corner_right.x) / turned;
        if max(length(wide), length(high)) <= 2.0 * radius {
            return over_sprite(in, radius, by, wide, high);
        }
    }
    return over_disc(in, radius, by);
}

fn footprint_of(in: MovingVertex) -> Footprint {
    return Footprint(dpdx(in.texel), dpdy(in.texel), dpdx(in.corner), dpdy(in.corner));
}

@fragment
fn fs_lens(in: MovingVertex) -> @location(0) vec4<f32> {
    let by = footprint_of(in);
    let radius = blur_at(in.now.z);
    var stored = vec4<f32>(0.0);
    if radius > SHARP {
        stored = soft_color(in, radius, by);
    } else if is_inside(in.corner) {
        stored = color_at(in.picture, version_of(by.right, by.down, in.reading), in.texel, in.part);
    }
    if stored.a <= 0.0 { discard; }
    return light_of(stored, in.color, in.world_position);
}

@fragment
fn fs_lens_moving(in: MovingVertex) -> @location(1) vec2<f32> {
    let by = footprint_of(in);
    let radius = blur_at(in.now.z);
    var seen = false;
    if radius > SHARP {
        // Also around what is seen, for the reason that fs_moving has.
        seen = soft_color(in, radius + AROUND_BLUR, by).a * in.color.a >= SEEN;
    } else {
        seen = sharp_at(in, by.right, by.down, by.corner_right, by.corner_down).seen;
    }
    if !seen { discard; }
    return motion_of(in);
}
