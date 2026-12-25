// Mixes each frame with the ones before it (temporal anti-aliasing).
//
// The camera looks at another place inside of each pixel in every frame. Together, the
// frames therefore have many samples for each pixel. Works on light, before tone mapping,
// so that everything after it gets a steady picture.
//
// Sources: Karis 2014 (*High Quality Temporal Supersampling*) for the weights and the
// closest motion, Salvi 2016 (*An Excursion in Temporal Supersampling*) for the limits from
// the variance, Jimenez 2016 (*Filmic SMAA*) for reading the history sharply.

struct Params {
    size: vec2<f32>,
    inverse_size: vec2<f32>,
    // Where the samples of this frame are, from the middle of their pixel, in pixels.
    sample_place: vec2<f32>,
    // 0 if there is no frame before.
    has_history: u32,
    _padding: u32,
}

// Frames that a pixel remembers while nothing moves.
const MAX_FRAMES: f32 = 32.0;
// The same for a pixel that moves, whose history is less exact.
const MAX_MOVING_FRAMES: f32 = 6.0;
// Frames that the true brightness of a still pixel remembers. With 32, the glow beside a lamp of
// a pixel or two still jumps by 0.9 of 255 between two frames, with 64 by 0.4 (REQ-RND-103).
const BRIGHT_FRAMES: f32 = 64.0;
// How many times brighter than the picture and its history the light of one frame can count.
const MOST_GROWTH: f32 = 16.0;
// How fast samples lose weight with the square of their distance from the middle of the
// pixel, in pixels. Less makes the picture softer, more makes it flicker in motion. Measured in
// #290 and #297: 3.0 flickers less in motion than 5.0. The Blackman-Harris fit of Karis 2014
// (2.29) flickers even less, but is too soft for a still picture (REQ-RND-021).
const SAMPLE_FALLOFF: f32 = 3.0;

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var current: texture_2d<f32>;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var motion_texture: texture_2d<f32>;
// Light (rgb), and two 16-bit floats in the bits of one number (a), see `keep`. The light has
// 32-bit floats: 16-bit ones would lose a part of a step in every frame, so the history would get
// darker the more frames it keeps. The true brightness in the alpha has 16 bits, and is rounded.
@group(0) @binding(4) var history: texture_2d<f32>;
@group(0) @binding(5) var new_history: texture_storage_2d<rgba32float, write>;
// The picture for the passes after this one. Its alpha is the light for bloom that the picture
// itself does not have, see `store`.
@group(0) @binding(6) var result: texture_storage_2d<rgba16float, write>;

fn brightness(light: vec3<f32>) -> f32 {
    return max(light.r, max(light.g, light.b));
}

/// Squeezes light into the range below 1, so that a few very bright samples do not outweigh
/// all others.
fn squeeze(light: vec3<f32>) -> vec3<f32> {
    return light / (1.0 + brightness(light));
}

fn unsqueeze(color: vec3<f32>) -> vec3<f32> {
    return color / max(1.0 - max(color.r, max(color.g, color.b)), 1e-4);
}

/// Splits a colour into brightness and two differences, which vary independently.
fn to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn from_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

/// The true brightness of a pixel and the number of its frames, as one number of the history.
/// There is at least one frame, so the upper bits are never those of a number that is not one.
/// WebGPU leaves open how the packing rounds, so the brightness is rounded before it.
fn keep(bright: f32, frames: f32) -> f32 {
    let rounded = round_to_half(vec3<f32>(min(bright, 65504.0))).x;
    return bitcast<f32>(pack2x16float(vec2<f32>(rounded, frames)));
}

/// The true brightness (x) and the number of frames (y) that `keep` has put into one number.
fn kept(number: f32) -> vec2<f32> {
    return unpack2x16float(bitcast<u32>(number));
}

/// What the history has at a place.
struct Old {
    // The squeezed light (rgb) and the true brightness (a).
    light: vec4<f32>,
    // The most of the true brightnesses in the four nearest pixels.
    brightest: f32,
}

/// A pixel of the history: its squeezed light (rgb) and its true brightness (a).
fn old_at(place: vec2<i32>, last: vec2<i32>) -> vec4<f32> {
    let old = textureLoad(history, clamp(place, vec2<i32>(0), last), 0);
    return vec4<f32>(squeeze(old.rgb), kept(old.a).x);
}

/// Reads the history with a sharp filter (Catmull-Rom), at a place counted in pixels, whose
/// whole numbers are the middles of the pixels. The corners of its 4x4 pixels have little weight
/// and are left out. The result is squeezed. The pixels are squeezed before they are mixed: half
/// of a very bright one would still count as almost all of it, and bright lines would grow in
/// motion.
///
/// The filter goes past the values that it reads beside an edge. Squeezed light just below 1
/// would become many times brighter by that, so the result is at most the brightest pixel.
///
/// The true brightness is read as sharply. Mixed from the four nearest pixels alone, it would
/// spread in every frame of a motion, and a lamp would lose what gets more than a pixel away.
///
/// Each pixel is read once and by name. The same filter as a loop over five places between
/// pixels reads 20 times, and an array with an index that changes is slow on some GPUs
/// (ADR-0182).
fn read_history(place: vec2<f32>) -> Old {
    let last = vec2<i32>(params.size) - vec2<i32>(1);
    let at = vec2<i32>(floor(place));
    let f = place - floor(place);
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);

    // The first number is the column and the second the row.
    let p10 = old_at(at + vec2<i32>(0, -1), last);
    let p20 = old_at(at + vec2<i32>(1, -1), last);
    let p01 = old_at(at + vec2<i32>(-1, 0), last);
    let p11 = old_at(at, last);
    let p21 = old_at(at + vec2<i32>(1, 0), last);
    let p31 = old_at(at + vec2<i32>(2, 0), last);
    let p02 = old_at(at + vec2<i32>(-1, 1), last);
    let p12 = old_at(at + vec2<i32>(0, 1), last);
    let p22 = old_at(at + vec2<i32>(1, 1), last);
    let p32 = old_at(at + vec2<i32>(2, 1), last);
    let p13 = old_at(at + vec2<i32>(0, 2), last);
    let p23 = old_at(at + vec2<i32>(1, 2), last);
    let sum = (p10 * w1.x + p20 * w2.x) * w0.y
        + (p01 * w0.x + p11 * w1.x + p21 * w2.x + p31 * w3.x) * w1.y
        + (p02 * w0.x + p12 * w1.x + p22 * w2.x + p32 * w3.x) * w2.y
        + (p13 * w1.x + p23 * w2.x) * w3.y;
    let w12 = w1 + w2;
    let weights = w12.x * w12.y + w12.x * (w0.y + w3.y) + w12.y * (w0.x + w3.x);

    let inner = max(max(p11, p21), max(p12, p22));
    let above_below = max(max(p10.rgb, p20.rgb), max(p13.rgb, p23.rgb));
    let beside = max(max(p01.rgb, p31.rgb), max(p02.rgb, p32.rgb));
    let most = max(inner.rgb, max(above_below, beside));
    let light = max(sum / weights, vec4<f32>(0.0));
    // The limit for the true brightness is in `main`: the brightest light of this frame.
    return Old(vec4<f32>(min(light.rgb, most), light.a), inner.a);
}

/// The 16-bit floats that are closest to some light. WebGPU leaves open how a write into them
/// rounds, and some GPUs cut the rest off, which makes the picture darker.
fn round_to_half(light: vec3<f32>) -> vec3<f32> {
    // A 32-bit float has 13 bits more behind the point. The carry goes into the exponent.
    let rounded = bitcast<vec3<f32>>((bitcast<vec3<u32>>(light) + 0x1000u) & vec3<u32>(0xffffe000u));
    // Below 2^-14, the steps of 16-bit floats are all 2^-24.
    let small = round(light * 16777216.0) / 16777216.0;
    return select(rounded, small, light < vec3<f32>(0.00006103515625));
}

fn store(pixel: vec2<i32>, light: vec3<f32>, bright: f32, frames: f32) {
    textureStore(new_history, pixel, vec4<f32>(light, keep(bright, frames)));
    // What the true brightness has more than the picture. Below 2 % of it that is noise, and from
    // 4 % on all of it counts. Between them it grows without a step.
    let more = bright - brightness(light);
    let for_bloom = clamp(2.0 * (more - 0.02 * bright), 0.0, max(more, 0.0));
    textureStore(result, pixel, vec4<f32>(round_to_half(light), for_bloom));
}

/// What the pixels around a pixel show.
struct Around {
    // Sums of the squeezed colours: weighted by the distance of the samples, plain, and squared.
    now: vec3<f32>,
    weights: f32,
    sum: vec3<f32>,
    squares: vec3<f32>,
    // The brightness of the light itself: the weighted sum, and the most of one pixel.
    bright: f32,
    brightest: f32,
    closest: f32,
    closest_pixel: vec2<i32>,
}

/// Adds the neighbour of `pixel` at `x`, `y`.
fn add(around: ptr<function, Around>, pixel: vec2<i32>, last: vec2<i32>, x: i32, y: i32) {
    let place = clamp(pixel + vec2<i32>(x, y), vec2<i32>(0), last);
    // One pixel that is too bright for the picture must not spoil its history.
    let light = min(textureLoad(current, place, 0).rgb, vec3<f32>(65504.0));
    let color = to_ycocg(squeeze(light));
    (*around).sum += color;
    (*around).squares += color * color;
    let away = vec2<f32>(f32(x), f32(y)) + params.sample_place;
    let weight = exp(-SAMPLE_FALLOFF * dot(away, away));
    (*around).now += color * weight;
    (*around).weights += weight;
    (*around).bright += brightness(light) * weight;
    (*around).brightest = max((*around).brightest, brightness(light));
    // At an edge, the pixel moves with what is in front.
    let depth = textureLoad(depth_texture, place, 0);
    if depth < (*around).closest {
        (*around).closest = depth;
        (*around).closest_pixel = place;
    }
}

/// The nine pixels around `pixel`, with itself. Written out: a loop costs more here than what is
/// in it (ADR-0182).
fn look_around(pixel: vec2<i32>, last: vec2<i32>) -> Around {
    var around: Around;
    around.closest = 2.0;
    around.closest_pixel = pixel;
    add(&around, pixel, last, -1, -1);
    add(&around, pixel, last, 0, -1);
    add(&around, pixel, last, 1, -1);
    add(&around, pixel, last, -1, 0);
    add(&around, pixel, last, 0, 0);
    add(&around, pixel, last, 1, 0);
    add(&around, pixel, last, -1, 1);
    add(&around, pixel, last, 0, 1);
    add(&around, pixel, last, 1, 1);
    return around;
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = vec2<i32>(id.xy);
    let last = vec2<i32>(params.size) - vec2<i32>(1);
    if any(pixel > last) {
        return;
    }

    // The samples around the pixel: what it shows now, and between which limits the
    // history can be.
    let around = look_around(pixel, last);
    let now = around.now / around.weights;
    // The limit changes nothing, as a mean is never above it. It is here for the time: an Apple M5
    // takes 1.92 ms instead of 1.59 if the brightest is only used below the history (ADR-0182).
    let bright = min(around.bright / around.weights, around.brightest);
    let mean = around.sum / 9.0;
    let spread = sqrt(max(around.squares / 9.0 - mean * mean, vec3<f32>(0.0)));

    let motion = textureLoad(motion_texture, around.closest_pixel, 0).xy;
    let uv = (vec2<f32>(pixel) + 0.5) * params.inverse_size;
    let before = uv + motion;
    let is_inside = all(before >= vec2<f32>(0.0)) && all(before <= vec2<f32>(1.0));
    if params.has_history == 0u || !is_inside {
        let light = unsqueeze(from_ycocg(now));
        // In motion, the edge of the picture has such pixels in every frame. They glow as the
        // picture shows them, so that a single sparkle does not glow there either, and the next
        // frames let more in. In the first frame of a picture, all light counts at once.
        store(pixel, light, select(brightness(light), bright, params.has_history == 0u), 1.0);
        return;
    }

    let speed = length(motion * params.size);
    let moves = speed > 0.05;
    let old_pixel = clamp(vec2<i32>(before * params.size), vec2<i32>(0), last);
    var frames = kept(textureLoad(history, old_pixel, 0).a).y;
    frames = min(frames, select(MAX_FRAMES, MAX_MOVING_FRAMES, moves));

    // A colour that does not occur around the pixel comes from something that is gone. It
    // is brought back to the limits on a straight line.
    let was = read_history(vec2<f32>(pixel) + motion * params.size);
    var old = to_ycocg(was.light.rgb);
    let limit = spread * select(1.5, 1.0, moves) + 1e-4;
    let distance = abs(old - mean) / limit;
    let farthest = max(distance.x, max(distance.y, distance.z));
    if farthest > 1.0 {
        old = mean + (old - mean) / farthest;
        // What is left of the history is worth less.
        frames = min(frames, MAX_FRAMES / farthest);
    }
    let mixed = mix(old, now, 1.0 / (frames + 1.0));
    let light = unsqueeze(max(from_ycocg(mixed), vec3<f32>(0.0)));

    // Squeezed samples and the limits above take light from a small lamp. Its true brightness is
    // therefore kept beside the picture, for bloom.
    // It is never above the brightest light around: a lamp that is off, or behind something, is
    // gone with this frame.
    let old_bright = min(was.light.a, around.brightest);
    // A single sparkle does not glow: what was not bright before is let in step by step.
    let let_in = min(bright, MOST_GROWTH * max(was.brightest, brightness(light)));
    let part = 1.0 / (select(BRIGHT_FRAMES, frames, moves) + 1.0);
    // A lamp that has just been turned on glows at least as the picture shows it.
    let new_bright = max(mix(old_bright, let_in, part), brightness(light));
    store(pixel, light, new_bright, frames + 1.0);
}
