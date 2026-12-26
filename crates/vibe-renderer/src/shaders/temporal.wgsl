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
    // Which of the `PLACES` sample places this frame has.
    place: u32,
    // How much a still pixel holds of the things that the samples miss: 1, or less while that is
    // turned off, down to 0, where it remembers nothing.
    holds: f32,
}

// Frames that a pixel remembers while nothing moves.
const MAX_FRAMES: f32 = 32.0;
// The same for a pixel that moves, whose history is less exact.
const MAX_MOVING_FRAMES: f32 = 6.0;
// Frames that the true brightness of a still pixel remembers. With 32, the glow beside a lamp of
// a pixel or two still jumps by 0.9 of 255 between two frames, with 64 by 0.4 (REQ-RND-103).
const BRIGHT_FRAMES: f32 = 64.0;
// The same for a pixel that moves. With 6 frames, the glow of a lamp 5 pixels wide changes by up to
// 4 % in a frame while the camera turns, with this by about 1 % (#1496).
const BRIGHT_MOVING_FRAMES: f32 = 15.0;
// How many times brighter than the picture and its history the light of one frame can count.
const MOST_GROWTH: f32 = 16.0;
// How fast samples lose weight with the square of their distance from the middle of the
// pixel, in pixels. Less makes the picture softer, more makes it flicker in motion. Measured in
// #290 and #297: 3.0 flickers less in motion than 5.0. The Blackman-Harris fit of Karis 2014
// (2.29) flickers even less, but is too soft for a still picture (REQ-RND-021).
const SAMPLE_FALLOFF: f32 = 3.0;

// What a still pixel remembers about the limits that keep old light out of the history
// (ADR-0186). One bit for each sample place says whether the history was past the limits when that
// place was last sampled. The four bits above count for how many frames these marks have foretold
// what came, up to `PROVEN`. The three highest bits say how much of the history is held (ADR-0205).
// The number of places is `SAMPLE_PLACES` in `taa/jitter.rs`.
const PLACES: u32 = 16u;
const ALL_PLACES: u32 = (1u << PLACES) - 1u;
const PROVEN: u32 = 15u;
const PROOF_BITS: u32 = 15u;
// The marks are trusted from this proof on. A mark that is wrong by a little takes away
// `SMALL_ERROR`: in a slow drift the marks change one by one. One that is wrong by more than
// `FAR_PAST` takes away everything, as the light has changed.
const TRUSTED: u32 = 10u;
const SMALL_ERROR: u32 = 5u;
const FAR_PAST: f32 = 12.0;
// How much of the history is held grows and shrinks by one of these equal steps at every second
// place, so that a thin thing does not become bright at once (ADR-0205). With every fourth, wires at
// rest change by 1.14 of 255 in a frame, with every second by 0.87. Steps that halve what is lost
// lose twice as many flashes of light.
const HOLD_PLACE: u32 = 20u;
const MOST_HOLD: u32 = 7u;
const HOLD_PACE: u32 = 2u;
// With more marks than this, the light itself changes.
const MOST_MARKS: u32 = PLACES - 2u;
// A place gets a mark only if the history is farther past the limits than this, in parts of them.
// The middle of a still lamp of about a pixel only touches them: with 1.0 it changes by 1.2 of 255 in a
// frame, with 1.25 by 0.5, as without marks. 2.0 is no better for lamps, and changed light reaches
// thin things later: 64 frames after it they are up to 4.1 of 255 off, with 1.25 up to 3.5.
const MARKED_PAST: f32 = 1.25;
// A mark is wrong if the history is farther past the limits than this without one, or closer to
// their middle than this with one, in parts of the limits.
const CLEARLY_PAST: f32 = 3.0;
const CLEARLY_INSIDE: f32 = 0.4;
// What the samples miss differs from the history by at least this part of the brighter of the two.
// Where light rises or falls on a wall, the history trails by a few percent.
const CLEAR_DIFFERENCE: f32 = 0.15;
// After a cut, the history is like the frame that cut it. For so many frames, its being inside the
// limits says nothing about a place.
const LEARNING_FRAMES: f32 = 8.0;
// Frames that a pixel with marks remembers. More follow a change of the light too slowly.
const MAX_MARKED_FRAMES: f32 = 12.0;
// The memory is in the last eight bits of red and blue and the last seven of green in the history.
const MEMORY_BITS: vec3<u32> = vec3<u32>(255u, 127u, 255u);
const MEMORY_PLACES: vec3<u32> = vec3<u32>(0u, 8u, 15u);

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

// A pixel that moves has at most 7 frames, and one that rests at most 33. So the number of frames
// of a moving pixel has room for the age of its true brightness. A mean over its own age has no
// more of the first frames than of the later ones, also where it was cut.
const MOVED: f32 = 64.0;
const AGE: f32 = 8.0;

/// The frames of a pixel that moves or is new, with the `age` of its true brightness, in frames.
fn with_age(frames: f32, age: f32) -> f32 {
    return MOVED + AGE * round(age) + frames;
}

/// The frames (x) of a pixel and the age of its true brightness (y).
fn frames_and_age(number: f32) -> vec2<f32> {
    let both = kept(number).y;
    if both < MOVED {
        return vec2<f32>(both, BRIGHT_MOVING_FRAMES);
    }
    let age = floor((both - MOVED) / AGE);
    return vec2<f32>(both - MOVED - AGE * age, age);
}

/// Light with the memory of its pixel in the last bits. At least 15 of the 23 bits of each
/// colour behind the point are left, where a 16-bit float has 10, and they are rounded. A colour
/// without light is stored as very little: a GPU may take a number that has nothing but these bits
/// for 0.
fn with_memory(light: vec3<f32>, memory: u32) -> vec3<f32> {
    let parts = (vec3<u32>(memory) >> MEMORY_PLACES) & MEMORY_BITS;
    let some = max(light, vec3<f32>(1e-30));
    let rounded = bitcast<vec3<u32>>(some) + (MEMORY_BITS + 1u) / 2u;
    return bitcast<vec3<f32>>((rounded & ~MEMORY_BITS) | parts);
}

fn memory_of(light: vec3<f32>) -> u32 {
    let parts = (bitcast<vec3<u32>>(light) & MEMORY_BITS) << MEMORY_PLACES;
    return parts.x | parts.y | parts.z;
}

/// What the history has at a place.
struct Old {
    // The squeezed light (rgb) and the true brightness (a).
    light: vec4<f32>,
    // The most of the true brightnesses in the four nearest pixels.
    brightest: f32,
    // The nearest pixel as it is stored. Only it has a memory that can be read: the light that
    // is mixed from several pixels has none.
    nearest: vec4<f32>,
}

fn stored_at(place: vec2<i32>, last: vec2<i32>) -> vec4<f32> {
    return textureLoad(history, clamp(place, vec2<i32>(0), last), 0);
}

/// A stored pixel of the history as its squeezed light (rgb) and its true brightness (a).
fn squeezed(old: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(squeeze(old.rgb), kept(old.a).x);
}

/// The pixel of the history at a place.
fn old_at(place: vec2<i32>, last: vec2<i32>) -> vec4<f32> {
    return squeezed(stored_at(place, last));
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
    let s11 = stored_at(at, last);
    let p11 = squeezed(s11);
    let s21 = stored_at(at + vec2<i32>(1, 0), last);
    let p21 = squeezed(s21);
    let p31 = old_at(at + vec2<i32>(2, 0), last);
    let p02 = old_at(at + vec2<i32>(-1, 1), last);
    let s12 = stored_at(at + vec2<i32>(0, 1), last);
    let p12 = squeezed(s12);
    let s22 = stored_at(at + vec2<i32>(1, 1), last);
    let p22 = squeezed(s22);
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
    let above = select(s11, s21, f.x >= 0.5);
    let below = select(s12, s22, f.x >= 0.5);
    // The limit for the true brightness is in `main`: the brightest light of this frame.
    return Old(
        vec4<f32>(min(light.rgb, most), light.a),
        inner.a,
        select(above, below, f.y >= 0.5),
    );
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

fn store(pixel: vec2<i32>, light: vec3<f32>, bright: f32, frames: f32, memory: u32) {
    textureStore(new_history, pixel, vec4<f32>(with_memory(light, memory), keep(bright, frames)));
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

/// The brightest of the 16 pixels that are two away from `pixel` and move as it does. One that moves
/// by a quarter of a pixel more or less in a frame does not count: what the history has here is not
/// its light. Without this, a lamp that passes a wall leaves light on it.
fn brightest_two_away(pixel: vec2<i32>, last: vec2<i32>, motion: vec2<f32>) -> f32 {
    var most = 0.0;
    for (var i = 0; i < 16; i++) {
        let along = i % 4 - 2;
        var at = vec2<i32>(along, -2);
        switch i / 4 {
            case 1: { at = vec2<i32>(2, along); }
            case 2: { at = vec2<i32>(-along, 2); }
            case 3: { at = vec2<i32>(-2, -along); }
            default: {}
        }
        let place = clamp(pixel + at, vec2<i32>(0), last);
        let light = min(brightness(textureLoad(current, place, 0).rgb), 65504.0);
        let other = textureLoad(motion_texture, place, 0).xy - motion;
        most = max(most, light * clamp(1.0 - 4.0 * length(other * params.size), 0.0, 1.0));
    }
    return most;
}

/// What the pixel remembers from now on, and how much of the history stays although it is past the
/// limits, from 0 to 1.
struct Judged {
    memory: u32,
    stays: f32,
}

/// Tells a thing that the samples of some places miss from light that has changed. The places have
/// another order in each round, so only what the samples miss comes back at the same places.
/// `past` says how far the history is past the limits, in parts of them, and `frames` how many it
/// has. `is_clear` says whether it differs clearly from what the frame shows around the pixel.
fn judge(memory: u32, past: f32, frames: f32, is_clear: bool) -> Judged {
    let here = 1u << params.place;
    let marks = memory & ALL_PLACES;
    let is_marked = (marks & here) != 0u;
    let is_past = past > 1.0;
    if !is_past && frames < LEARNING_FRAMES {
        return Judged(memory, 0.0);
    }
    let is_wrong = select(past > CLEARLY_PAST, past < CLEARLY_INSIDE, is_marked);
    let had = (memory >> PLACES) & PROOF_BITS;
    let less = select(max(had, SMALL_ERROR) - SMALL_ERROR, 0u, past > FAR_PAST);
    let proof = select(min(had + 1u, PROVEN), less, is_wrong);
    let is_trusted = proof >= TRUSTED;
    let step = u32(params.place % HOLD_PACE == 0u);
    let held = memory >> HOLD_PLACE;
    let hold = select(max(held, step) - step, min(held + step, MOST_HOLD), is_trusted);
    let is_missed = is_marked && is_trusted && countOneBits(marks) <= MOST_MARKS;
    let new_marks = select(marks & ~here, marks | here, past > MARKED_PAST);
    return Judged(
        (hold << HOLD_PLACE) | (proof << PLACES) | new_marks,
        select(0.0, f32(hold) / f32(MOST_HOLD), is_past && is_missed && is_clear),
    );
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
        store(pixel, light, select(brightness(light), bright, params.has_history == 0u), with_age(1.0, 1.0), 0u);
        return;
    }

    let speed = length(motion * params.size);
    let moves = speed > 0.05;
    let was = read_history(vec2<f32>(pixel) + motion * params.size);
    let kept_frames = frames_and_age(was.nearest.a);
    var frames = kept_frames.x;
    frames = min(frames, select(MAX_FRAMES, MAX_MOVING_FRAMES, moves));

    // A colour that does not occur around the pixel comes from something that is gone. It
    // is brought back to the limits on a straight line.
    var old = to_ycocg(was.light.rgb);
    let limit = spread * select(1.5, 1.0, moves) + 1e-4;
    let distance = abs(old - mean) / limit;
    let farthest = max(distance.x, max(distance.y, distance.z));
    // A still pixel that a thin bright thing covers in part keeps its light in the frames whose
    // samples miss the thing. Light above white is cut in any case: bloom has its true brightness.
    var memory = 0u;
    var stays = 0.0;
    if !moves && params.holds > 0.0 {
        let judged = judge(
            memory_of(was.nearest.rgb),
            farthest,
            kept_frames.x,
            abs(old.x - mean.x) > CLEAR_DIFFERENCE * max(old.x, mean.x),
        );
        memory = judged.memory;
        stays = select(0.0, params.holds * judged.stays, brightness(was.light.rgb) < 0.5);
        frames = min(frames, select(MAX_FRAMES, MAX_MARKED_FRAMES, (memory & ALL_PLACES) != 0u));
    }
    if farthest > 1.0 {
        old = mix(mean + (old - mean) / farthest, old, stays);
        // What is left of the history is worth less.
        frames = mix(min(frames, MAX_FRAMES / farthest), frames, stays);
    }
    let mixed = mix(old, now, 1.0 / (frames + 1.0));
    let light = unsqueeze(max(from_ycocg(mixed), vec3<f32>(0.0)));

    // Squeezed samples and the limits above take light from a small lamp. Its true brightness is
    // therefore kept beside the picture, for bloom.
    // It is never above the brightest light around: a lamp that is off, or behind something, is
    // gone with this frame.
    // The samples of a frame can miss the rim of a lamp that is two pixels away. Without a look
    // there, its light would go and come back.
    var limit_bright = around.brightest;
    if was.light.a > 1.02 * limit_bright {
        limit_bright = max(limit_bright, brightest_two_away(pixel, last, motion));
    }
    let old_bright = min(was.light.a, limit_bright);
    // What was cut begins again.
    let age = kept_frames.y * old_bright / max(was.light.a, 1e-6);
    let has_none = was.light.a <= 1e-6;
    let bright_age = select(age, kept_frames.y, has_none);
    // A single sparkle does not glow: what was not bright before is let in step by step.
    let let_in = min(bright, MOST_GROWTH * max(was.brightest, brightness(light)));
    let part = 1.0 / (select(BRIGHT_FRAMES, bright_age, moves) + 1.0);
    // A lamp that has just been turned on glows at least as the picture shows it.
    let new_bright = max(mix(old_bright, let_in, part), brightness(light));
    let new_age = min(bright_age + 1.0, BRIGHT_MOVING_FRAMES);
    let new_frames = select(frames + 1.0, with_age(frames + 1.0, new_age), moves);
    store(pixel, light, new_bright, new_frames, memory);
}
