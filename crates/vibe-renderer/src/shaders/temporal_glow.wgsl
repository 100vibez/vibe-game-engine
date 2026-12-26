// The true brightness of a pixel beside its smoothed picture, for bloom (ADR-0182, ADR-0206).
//
// Squeezed samples and the limits of the history take light from a small lamp, so its brightness is
// averaged on its own, with other rules. Part of `temporal.wgsl`.

// Frames that the true brightness of a still pixel remembers. With 32, the glow beside a lamp of
// a pixel or two still jumps by 0.9 of 255 between two frames, with 64 by 0.4 (REQ-RND-103).
const BRIGHT_FRAMES: f32 = 64.0;
// How many times brighter than the picture and its history the light of one frame can count.
const MOST_GROWTH: f32 = 16.0;

// What a pixel remembers about how its light is seen (ADR-0206), in five bits. A lamp smaller than
// a pixel lies between the samples of some frames. A light that came back after some frames may be
// missed for as long again; one that was never missed is off with its first miss.
// Bits 0 to 2: for how long the light has been missed now, up to `MOST_MISSED`. It grows with the
// first frame and then with every second one.
// Bits 3 and 4: for how long it may be missed, in steps of two of these.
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
// The number of frames is kept in parts like this one: 33 frames fit into eight bits.
const FRAME_PARTS: f32 = 7.0;
// The least brightness that is kept, 2^-17: as the upper half of a 32-bit float, its bits are the
// lowest one of the exponent.
const LEAST: f32 = 0.00000762939453125;

/// The true brightness of a pixel (16 bits), how its light is seen (5) and the number of its frames
/// (8), as one number of the history. The brightness is in the upper bits, so the brightest of some
/// pixels has the largest number. It is never below `LEAST`: a dark pixel would have a number that a
/// GPU may take for 0.
/// WebGPU leaves open how the packing rounds, so the brightness is rounded before it.
fn keep(bright: f32, frames: f32, sight: u32) -> f32 {
    let rounded = round_to_half(vec3<f32>(clamp(bright, LEAST, 65504.0))).x;
    let upper = pack2x16float(vec2<f32>(rounded, 0.0));
    let parts = u32(clamp(frames * FRAME_PARTS + 0.5, 0.0, 255.0));
    return bitcast<f32>((upper << 16u) | (sight << 8u) | parts);
}

/// The true brightness that `keep` has put into a number.
fn bright_of(number: f32) -> f32 {
    return unpack2x16float(bitcast<u32>(number) >> 16u).x;
}

/// The number of frames that `keep` has put into a number.
fn frames_of(number: f32) -> f32 {
    return f32(bitcast<u32>(number) & 255u) / FRAME_PARTS;
}

/// How the light is seen, from a number of `keep`.
fn sight_of(number: f32) -> u32 {
    return (bitcast<u32>(number) >> 8u) & 31u;
}

/// For how long a light has been missed, and for how long it may be.
struct Sight {
    missed: u32,
    may_miss: u32,
}

/// Looks whether the frame has the light `was` of a pixel, and learns for how long it can be missed.
fn look(sight: u32, was: f32, now: Around, may_miss: u32) -> Sight {
    let missed = sight & 7u;
    let is_back = now.brightest > BACK_ABOVE * max(was, DARK);
    // A dark pixel has `LEAST`, and no light that could be missed.
    let is_there = max(now.brightest, LEAST) >= MISSED_BELOW * was;
    if select(is_back, is_there, missed <= may_miss) {
        let is_one = now.total < ONE_SAMPLE * now.brightest;
        return Sight(0u, select(0u, max(sight >> 3u, (missed + 1u) / 2u), is_one));
    }
    let is_later = missed == 0u || params.place % 2u == 0u;
    let longer = min(missed + u32(is_later), MOST_MISSED);
    if was < DARK && longer == MOST_MISSED {
        return Sight(0u, 0u);
    }
    return Sight(longer, sight >> 3u);
}

/// The true brightness of a pixel after this frame, and how its light is seen from now on.
struct Glow {
    bright: f32,
    sight: u32,
}

/// Averages the true brightness. `bright` is what this frame has, `now` its nine pixels, and `shown`
/// what the picture shows. `frames` is the number of its frames.
fn glow(was: Old, now: Around, bright: f32, shown: f32, frames: f32, moves: bool) -> Glow {
    // A single sparkle does not glow: what was not bright before is let in step by step.
    let let_in = min(bright, MOST_GROWTH * max(bright_of(was.near), shown));
    // It is never above the brightest light around: a lamp that is off, or behind something, is
    // gone with this frame.
    let cut = min(was.light.a, now.brightest);

    // Whether the brightest light around is one that is missed now and then. Beside another lamp no
    // pixel waits: its rim is seen only sometimes too, and would trail behind it.
    let around = sight_of(was.around) >> 3u;
    let is_small = around > 0u;
    let sight = sight_of(was.near);
    let may_miss = select(0u, 2u * max(sight >> 3u, around), is_small);
    let seen = look(sight, was.light.a, now, may_miss);
    // One that is missed now and then waits, and then fades.
    let waits = seen.missed > 0u && seen.missed < MOST_MISSED && seen.missed <= may_miss;
    let fades = select(0.0, FADE, is_small) * was.light.a;
    let old = select(max(cut, fades), was.light.a, waits);

    // In motion, a lamp that is seen in fewer frames needs more of them: 8, 16 or 32.
    let moving = select(frames, f32(4u << around), is_small);
    let count = select(BRIGHT_FRAMES, moving, moves);
    // A lamp that has just been turned on glows at least as the picture shows it.
    let mixed = max(mix(old, let_in, 1.0 / (count + 1.0)), shown);
    return Glow(mixed, (seen.may_miss << 3u) | seen.missed);
}
