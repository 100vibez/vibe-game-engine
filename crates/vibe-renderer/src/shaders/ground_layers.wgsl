// Layers of scanned ground that repeat (REQ-RND-167, ADR-0235): what up to four layers of a set
// show at a place, mixed by their shares and their heights. Meshes and terrain call the same
// function, so that one ground meets the other alike.

// The most layers of a set: `LAYERS_OF_A_SET`.
const LAYERS_OF_A_SET: u32 = 16u;
// A share that is too small to be seen is not read.
const LEAST_SHARE: f32 = 0.006;

// NOTE: This struct must match SetUniform in ground_layers.rs exactly!
struct GroundSet {
    // How many repeats of each layer lie in a metre, four layers to a row.
    repeats: array<vec4<f32>, 4>,
    // The mean colour of each layer (xyz) and its mean height (w).
    means: array<vec4<f32>, LAYERS_OF_A_SET>,
    // The width of the band of heights in which layers mix (x).
    band: vec4<f32>,
}

@group(3) @binding(0) var ground_colours: texture_2d_array<f32>;
@group(3) @binding(1) var ground_details: texture_2d_array<f32>;
@group(3) @binding(2) var ground_sampler: sampler;
@group(3) @binding(3) var<uniform> ground_set: GroundSet;

struct GroundLook {
    colour: vec3<f32>,
    // The colour that this mixture of layers has on average, by their shares and not by which of
    // them is on top here: over it, moss stays greener than the earth beside it.
    mean: vec3<f32>,
    roughness: f32,
    // X and Y of the normal: how it leans along the first and the second coordinate of the place.
    lean: vec2<f32>,
    occlusion: f32,
}

/// The look of the ground at `place`, which is in metres. `shares` and `layers` say how much there
/// is of which layer of the set. `across` and `down` are how the place changes from one pixel to the
/// next, with the bias of the smaller sizes in them.
///
/// The higher layer lies on the lower one and hides it: of layers with equal shares the one that is
/// higher at this place is seen, with its colour, normal and occlusion. Only within a narrow band
/// of heights are both. Mixed over more, a leaf and the moss beside it become one brown.
fn ground_look(
    shares: vec4<f32>,
    layers: vec4<u32>,
    place: vec2<f32>,
    across: vec2<f32>,
    down: vec2<f32>,
) -> GroundLook {
    var colours: array<vec4<f32>, 4>;
    var tops = vec4<f32>(-2.0);
    var mean = vec3<f32>(0.0);
    let sum = max(dot(shares, vec4<f32>(1.0)), 1e-4);
    let part = shares / sum;
    for (var i = 0u; i < 4u; i++) {
        if part[i] > LEAST_SHARE {
            let layer = layers[i];
            let repeats = ground_set.repeats[layer / 4u][layer % 4u];
            colours[i] = textureSampleGrad(
                ground_colours,
                ground_sampler,
                place * repeats,
                layer,
                across * repeats,
                down * repeats,
            );
            mean += part[i] * ground_set.means[layer].rgb;
            // Counted from the mean height of the layer. Otherwise a scan that lies high in its own
            // range covers more of the ground than its share.
            tops[i] = part[i] + colours[i].a - ground_set.means[layer].w;
        }
    }
    let highest = max(max(tops.x, tops.y), max(tops.z, tops.w));
    // The share is in it once more, so that a layer ends with nothing and leaves no line.
    var counts = max(tops - vec4<f32>(highest - ground_set.band.x), vec4<f32>(0.0)) * part;
    counts /= dot(counts, vec4<f32>(1.0));

    var colour = vec3<f32>(0.0);
    var detail = vec2<f32>(0.0);
    var slope = vec2<f32>(0.0);
    for (var i = 0u; i < 4u; i++) {
        if counts[i] > 0.0 {
            let layer = layers[i];
            let repeats = ground_set.repeats[layer / 4u][layer % 4u];
            let read = textureSampleGrad(
                ground_details,
                ground_sampler,
                place * repeats,
                layer,
                across * repeats,
                down * repeats,
            );
            let normal = read.xy * 2.0 - 1.0;
            let up = sqrt(max(1.0 - dot(normal, normal), 0.01));
            colour += counts[i] * colours[i].rgb;
            detail += counts[i] * read.zw;
            slope += counts[i] * normal / up;
        }
    }
    let lean = slope / sqrt(1.0 + dot(slope, slope));
    // Green points up in the picture, against the second coordinate.
    return GroundLook(colour, mean, detail.x, vec2<f32>(lean.x, -lean.y), detail.y);
}
