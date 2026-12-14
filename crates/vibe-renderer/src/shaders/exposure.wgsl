// Finds how bright the picture is, and chooses the exposure from that.
//
// The brightness of many pixels is counted in a histogram. The darkest and the brightest
// ones do not count, so that a small lamp or a black corner does not change the rest of the
// picture. Lagarde and de Rousiers do the same (2014, section 5.1).

struct Params {
    // Pixels of the picture
    size: vec2<u32>,
    // Smallest and largest exposure, in stops
    lowest: f32,
    highest: f32,
    // Part of the way to the right exposure in this frame, towards darker and brighter pictures
    to_darker: f32,
    to_brighter: f32,
    // 1 if there is no exposure yet
    is_first: u32,
    _padding: u32,
}

const BINS: u32 = 128u;
// Brightness of the first and the last bin, in stops
const DARKEST: f32 = -14.0;
const BRIGHTEST: f32 = 14.0;
// Every how many pixels one counts, in both directions
const STEP: u32 = 4u;
// The parts of all pixels that are too dark and too bright to count
const IGNORED_DARK: f32 = 0.1;
const IGNORED_BRIGHT: f32 = 0.1;
// What the average brightness becomes. A light meter (K = 12.5, ISO 100) shows the EV100 at
// which a luminance is 2^EV100 * 12.5 / 100, and `CameraExposure` multiplies the light by
// 1 / (1.2 * 2^EV100). So this is the picture of a camera that is set as the meter says.
const AVERAGE: f32 = 12.5 / 100.0 / 1.2;

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> bins: array<atomic<u32>, BINS>;
// Factor for the light (x), and the same in stops (y)
@group(0) @binding(3) var<storage, read_write> exposure: vec4<f32>;

@compute @workgroup_size(8, 8)
fn count(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = id.xy * STEP + STEP / 2u;
    if any(pixel >= params.size) {
        return;
    }
    let light = textureLoad(picture, vec2<i32>(pixel), 0).rgb;
    let brightness = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    // Black has no brightness in stops. A black background says nothing about the scene.
    if !(brightness > exp2(DARKEST)) {
        return;
    }
    let place = (log2(brightness) - DARKEST) / (BRIGHTEST - DARKEST);
    let bin = u32(clamp(place, 0.0, 1.0) * f32(BINS - 1u) + 0.5);
    atomicAdd(&bins[bin], 1u);
}

@compute @workgroup_size(1)
fn choose() {
    var counts: array<f32, BINS>;
    var total = 0.0;
    for (var i = 0u; i < BINS; i = i + 1u) {
        counts[i] = f32(atomicExchange(&bins[i], 0u));
        total += counts[i];
    }
    var wanted = clamp(0.0, params.lowest, params.highest);
    if total > 0.0 {
        var dark = total * IGNORED_DARK;
        var left = total * (1.0 - IGNORED_DARK - IGNORED_BRIGHT);
        let all = left;
        var sum = 0.0;
        for (var i = 0u; i < BINS; i = i + 1u) {
            let skipped = min(counts[i], dark);
            dark -= skipped;
            let counted = min(counts[i] - skipped, left);
            left -= counted;
            sum += counted * f32(i);
        }
        let stops = DARKEST + sum / all / f32(BINS - 1u) * (BRIGHTEST - DARKEST);
        wanted = clamp(log2(AVERAGE) - stops, params.lowest, params.highest);
    }
    let part = select(params.to_darker, params.to_brighter, wanted > exposure.y);
    let stops = select(mix(exposure.y, wanted, part), wanted, params.is_first == 1u);
    exposure = vec4<f32>(exp2(stops), stops, 0.0, 0.0);
}
