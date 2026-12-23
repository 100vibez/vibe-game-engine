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
// How fast samples lose weight with the square of their distance from the middle of the
// pixel, in pixels. Less makes the picture softer, more makes it flicker in motion. Measured in
// #290 and #297: 3.0 flickers less in motion than 5.0. The Blackman-Harris fit of Karis 2014
// (2.29) flickers even less, but is too soft for a still picture (REQ-RND-021).
const SAMPLE_FALLOFF: f32 = 3.0;

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var current: texture_2d<f32>;
@group(0) @binding(2) var depth_texture: texture_depth_2d;
@group(0) @binding(3) var motion_texture: texture_2d<f32>;
// Light (rgb), and the number of frames in it (a). In 32-bit floats: 16-bit ones would lose
// a part of a step in every frame, so the history would get darker the more frames it keeps.
@group(0) @binding(4) var history: texture_2d<f32>;
@group(0) @binding(5) var new_history: texture_storage_2d<rgba32float, write>;
// The picture for the passes after this one.
@group(0) @binding(6) var result: texture_storage_2d<rgba16float, write>;

/// Squeezes light into the range below 1, so that a few very bright samples do not outweigh
/// all others.
fn squeeze(light: vec3<f32>) -> vec3<f32> {
    return light / (1.0 + max(light.r, max(light.g, light.b)));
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

/// Reads the history with a sharp filter (Catmull-Rom). The corners of its 4x4 pixels have
/// little weight and are left out, so that five samples are enough. The result is squeezed.
///
/// The filter goes past the values that it reads beside an edge. Squeezed light just below 1
/// would become many times brighter by that, so the result is at most the brightest pixel.
fn read_history(uv: vec2<f32>) -> vec3<f32> {
    let place = uv * params.size;
    let middle = floor(place - 0.5) + 0.5;
    let f = place - middle;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let before = (middle - 1.0) * params.inverse_size;
    let between = (middle + w2 / w12) * params.inverse_size;
    let after = (middle + 2.0) * params.inverse_size;
    let places = array<vec3<f32>, 5>(
        vec3<f32>(between.x, before.y, w12.x * w0.y),
        vec3<f32>(before.x, between.y, w0.x * w12.y),
        vec3<f32>(between.x, between.y, w12.x * w12.y),
        vec3<f32>(after.x, between.y, w3.x * w12.y),
        vec3<f32>(between.x, after.y, w12.x * w3.y),
    );
    var sum = vec3<f32>(0.0);
    var weights = 0.0;
    var brightest = vec3<f32>(0.0);
    for (var i = 0; i < 5; i = i + 1) {
        let part = read_between(places[i].xy);
        sum += part.light * places[i].z;
        weights += places[i].z;
        brightest = max(brightest, part.brightest);
    }
    return clamp(sum / weights, vec3<f32>(0.0), brightest);
}

/// Squeezed light between four pixels, and the most that one of them has.
struct Between {
    light: vec3<f32>,
    brightest: vec3<f32>,
}

/// Reads the squeezed history between pixels, from the four nearest ones. They are squeezed
/// before they are mixed: half of a very bright pixel would still count as almost all of it,
/// and bright lines would grow in motion. 32-bit floats cannot be read through a filtering
/// sampler on every device.
fn read_between(uv: vec2<f32>) -> Between {
    let place = uv * params.size - 0.5;
    let corner = floor(place);
    let f = place - corner;
    let last = vec2<i32>(params.size) - vec2<i32>(1);
    let at = vec2<i32>(corner);
    let a = squeeze(textureLoad(history, clamp(at, vec2<i32>(0), last), 0).rgb);
    let b = squeeze(textureLoad(history, clamp(at + vec2<i32>(1, 0), vec2<i32>(0), last), 0).rgb);
    let c = squeeze(textureLoad(history, clamp(at + vec2<i32>(0, 1), vec2<i32>(0), last), 0).rgb);
    let d = squeeze(textureLoad(history, clamp(at + vec2<i32>(1, 1), vec2<i32>(0), last), 0).rgb);
    return Between(mix(mix(a, b, f.x), mix(c, d, f.x), f.y), max(max(a, b), max(c, d)));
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

fn store(pixel: vec2<i32>, value: vec4<f32>) {
    textureStore(new_history, pixel, value);
    textureStore(result, pixel, vec4<f32>(round_to_half(value.rgb), value.a));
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
    var now = vec3<f32>(0.0);
    var weights = 0.0;
    var mean = vec3<f32>(0.0);
    var squares = vec3<f32>(0.0);
    var closest = 2.0;
    var closest_pixel = pixel;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let place = clamp(pixel + vec2<i32>(x, y), vec2<i32>(0), last);
            // One pixel that is too bright for the picture must not spoil its history.
            let light = min(textureLoad(current, place, 0).rgb, vec3<f32>(65504.0));
            let color = to_ycocg(squeeze(light));
            mean += color;
            squares += color * color;
            let away = vec2<f32>(f32(x), f32(y)) + params.sample_place;
            let weight = exp(-SAMPLE_FALLOFF * dot(away, away));
            now += color * weight;
            weights += weight;
            // At an edge, the pixel moves with what is in front.
            let depth = textureLoad(depth_texture, place, 0);
            if depth < closest {
                closest = depth;
                closest_pixel = place;
            }
        }
    }
    now /= weights;
    mean /= 9.0;
    let spread = sqrt(max(squares / 9.0 - mean * mean, vec3<f32>(0.0)));

    let motion = textureLoad(motion_texture, closest_pixel, 0).xy;
    let uv = (vec2<f32>(pixel) + 0.5) * params.inverse_size;
    let before = uv + motion;
    let is_inside = all(before >= vec2<f32>(0.0)) && all(before <= vec2<f32>(1.0));
    if params.has_history == 0u || !is_inside {
        store(pixel, vec4<f32>(unsqueeze(from_ycocg(now)), 1.0));
        return;
    }

    let speed = length(motion * params.size);
    let moves = speed > 0.05;
    let old_pixel = clamp(vec2<i32>(before * params.size), vec2<i32>(0), last);
    var frames = textureLoad(history, old_pixel, 0).a;
    frames = min(frames, select(MAX_FRAMES, MAX_MOVING_FRAMES, moves));

    // A colour that does not occur around the pixel comes from something that is gone. It
    // is brought back to the limits on a straight line.
    var old = to_ycocg(read_history(before));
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
    store(pixel, vec4<f32>(light, frames + 1.0));
}
