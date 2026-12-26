// The true brightness of a pixel beside its smoothed picture, for bloom (ADR-0182, ADR-0206).
//
// Squeezed samples and the limits of the history take light from a small lamp, so its brightness is
// averaged on its own, with other rules. Part of `temporal.wgsl`.

// Frames that the true brightness of a still pixel remembers. With 32, the glow beside a lamp of
// a pixel or two still jumps by 0.9 of 255 between two frames, with 64 by 0.4 (REQ-RND-103).
const BRIGHT_FRAMES: f32 = 64.0;
// The same for a pixel that moves. With 6 frames, the glow of a lamp 5 pixels wide changes by up to
// 4 % in a frame while the camera turns, with this by about 1 % (#1496).
const BRIGHT_MOVING_FRAMES: f32 = 15.0;
// How many times brighter than the picture and its history the light of one frame can count.
const MOST_GROWTH: f32 = 16.0;

// What a pixel remembers about how its light is seen (ADR-0206), in six bits. A lamp smaller than
// a pixel lies between the samples of some frames. A light that came back after some frames may be
// missed for as long again; one that was never missed is off with its first miss.
// Bits 0 to 3: for how long the light has been missed now, up to `MOST_MISSED`. It grows with the
// first frame and then with every second one. From 8 on, the light is there, and these are the
// frames since the last miss in which more than one sample had it.
// Bits 4 and 5: for how long it may be missed, in steps of two of these.
const MOST_MISSED: u32 = 6u;
// Light is missed when the frame has less than this part of it around the pixel, and is back when
// the frame is so many times brighter than what is left.
const MISSED_BELOW: f32 = 0.5;
const BACK_ABOVE: f32 = 4.0;
// The samples of a frame are a pixel apart, so only one of the nine around a pixel can hit a lamp
// smaller than that. With more light than so many times the brightest of them, it is no such lamp.
const ONE_SAMPLE: f32 = 2.0;
// Light below this is dark, and what was learnt about it is forgotten.
const DARK: f32 = 0.05;
// What a lamp that is missed for too long keeps in each frame. Cut at once, it would make the glow
// jump, and it may only be a rare one.
const FADE: f32 = 0.8;
// The number of frames is kept in parts like this one, in ten bits. The 33 frames of a pixel that
// rests need less than `MOVED` of them. One that moves has at most 7 frames, so there is room for
// the age of its true brightness. A mean over its own age has no more of the first frames than of
// the later ones, also where it was cut.
const FRAME_PARTS: f32 = 7.0;
const MOVED: u32 = 240u;
const AGE: u32 = 50u;
// After so many frames in which more than one sample has a light, it may be missed for less long.
const WIDE_FRAMES: u32 = 7u;
// The least brightness that is kept, 2^-17: as the upper half of a 32-bit float, its bits are the
// lowest one of the exponent.
const LEAST: f32 = 0.00000762939453125;

/// The true brightness of a pixel (16 bits), how its light is seen (6) and the number of its frames
/// (10), as one number of the history. The brightness is in the upper bits, so the brightest of some
/// pixels has the largest number. It is never below `LEAST`: a dark pixel would have a number that a
/// GPU may take for 0.
/// WebGPU leaves open how the packing rounds, so the brightness is rounded before it.
fn keep(bright: f32, frames: u32, sight: u32) -> f32 {
    let rounded = round_to_half(vec3<f32>(clamp(bright, LEAST, 65504.0))).x;
    let upper = pack2x16float(vec2<f32>(rounded, 0.0));
    return bitcast<f32>((upper << 16u) | (sight << 10u) | frames);
}

/// The true brightness that `keep` has put into a number.
fn bright_of(number: f32) -> f32 {
    return unpack2x16float(bitcast<u32>(number) >> 16u).x;
}

/// How the light is seen, from a number of `keep`.
fn sight_of(number: f32) -> u32 {
    return (bitcast<u32>(number) >> 10u) & 63u;
}

/// The frames of a pixel that rests, for `keep`.
fn still_frames(frames: f32) -> u32 {
    return min(u32(frames * FRAME_PARTS + 0.5), MOVED - 1u);
}

/// The frames of a pixel that moves or is new, with the `age` of its true brightness, from 1 to 15
/// frames.
fn with_age(frames: f32, age: f32) -> u32 {
    return MOVED + AGE * u32(age - 0.5) + min(u32(frames * FRAME_PARTS + 0.5), AGE - 1u);
}

/// The frames (x) of a pixel and the age of its true brightness (y), from a number of `keep`.
fn frames_and_age(number: f32) -> vec2<f32> {
    let both = bitcast<u32>(number) & 1023u;
    if both < MOVED {
        return vec2<f32>(f32(both) / FRAME_PARTS, BRIGHT_MOVING_FRAMES);
    }
    let age = (both - MOVED) / AGE;
    return vec2<f32>(f32(both - MOVED - AGE * age) / FRAME_PARTS, f32(age + 1u));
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

/// How the light of a pixel is seen: six bits of the history.
struct Sight {
    // For how long it has been missed now, and for how long it may be: the first frame, and then
    // every second one.
    missed: u32,
    may_miss: u32,
    // In how many frames since then more than one sample had it.
    wide: u32,
}

fn unpacked(bits: u32) -> Sight {
    let is_there = (bits & 8u) != 0u;
    let count = bits & 7u;
    return Sight(select(count, 0u, is_there), bits >> 4u, select(0u, count, is_there));
}

fn packed(sight: Sight) -> u32 {
    let count = select(sight.missed, 8u + sight.wide, sight.wide > 0u);
    return (sight.may_miss << 4u) | count;
}

/// Whether the samples of the frame miss the light of a pixel that is seen like this.
fn is_missed(sight: u32) -> bool {
    return unpacked(sight).missed > 0u;
}

/// What is kept of the true brightness of a pixel, how many frames it counts, its age, and how its
/// light is seen from now on.
struct Kept {
    bright: f32,
    frames: f32,
    age: f32,
    sight: u32,
}

/// Whether the light of a pixel is one that the samples of some frames miss, or is missed now. All
/// other pixels, which are almost all, need nothing of what is below.
fn can_be_small(was: Old, brightest: f32) -> bool {
    // A dark pixel has `LEAST`, and no light that could be missed.
    return sight_of(was.near) != 0u || max(brightest, LEAST) < MISSED_BELOW * was.light.a;
}

/// Looks whether the frame has the light `was` of a pixel, and learns for how long it can be missed.
fn look(before: Sight, was: f32, brightest: f32, may_miss: u32, is_one: bool) -> Sight {
    let is_back = brightest > BACK_ABOVE * max(was, DARK);
    let is_there = max(brightest, LEAST) >= MISSED_BELOW * was;
    if select(is_back, is_there, before.missed <= may_miss) {
        if is_one {
            let learnt = max(before.may_miss, (before.missed + 1u) / 2u);
            return Sight(0u, learnt, select(before.wide, 0u, before.missed > 0u));
        }
        // A lamp of about a pixel is seen by two samples in some frames and missed in others. What
        // is learnt is therefore forgotten in steps, and not with the first such frame: the glow
        // would jump with the next one that misses it.
        let is_step = before.wide == WIDE_FRAMES;
        let left = before.may_miss - u32(is_step && before.may_miss > 0u);
        return Sight(0u, left, select(before.wide + 1u, 0u, is_step || left == 0u));
    }
    let is_later = before.missed == 0u || params.place % 2u == 0u;
    let missed = min(before.missed + u32(is_later), MOST_MISSED);
    if was < DARK && missed == MOST_MISSED {
        return Sight(0u, 0u, 0u);
    }
    return Sight(missed, before.may_miss, 0u);
}

/// What is kept of a light that can be one under a pixel. `is_one` is whether a single sample of the
/// nine has almost all light. Beside another lamp no pixel waits: its rim is seen only sometimes
/// too, and would trail behind it.
fn keep_small_lamp(
    was: Old,
    brightest: f32,
    other: Kept,
    is_one: bool,
    moves: bool,
) -> Kept {
    let around = unpacked(sight_of(was.around)).may_miss;
    let is_small = around > 0u;
    let before = unpacked(sight_of(was.near));
    let may_miss = select(0u, 2u * max(before.may_miss, around), is_small);
    let seen = look(before, was.light.a, brightest, may_miss, is_one);
    // One that is missed now and then waits, and then fades.
    let waits = seen.missed > 0u && seen.missed < MOST_MISSED && seen.missed <= may_miss;
    let fades = select(0.0, FADE, is_small) * was.light.a;
    let bright = select(max(other.bright, fades), was.light.a, waits);
    // In motion, a lamp that is seen in fewer frames needs more of them: 8, 16 or 32.
    let frames = select(other.frames, f32(4u << around), moves && is_small);
    let age = other.age * bright / other.bright;
    return Kept(bright, frames, age, packed(seen));
}
