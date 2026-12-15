// Reflection probes (ADR-0095): boxes whose surroundings were drawn from their middle into a
// layer of a cube array, and filtered for the roughness of mirrors as the sky is. The file that
// joins this one declares `reflection_probes`, `reflection_maps` and `reflection_sampler`.

// The level of the maps for the roughest mirrors (`MIRRORED_LEVELS` - 1, `sky/maps.rs`).
const REFLECTION_LEVELS: f32 = 4.0;
// Probes that can be read at once (`MAX_PROBES`, `reflection_probes/mod.rs`).
const MAX_REFLECTION_PROBES: u32 = 16u;

// One probe (matches `ProbeUniform`)
struct ReflectionProbe {
    // The middle of the box, where the probe sees from (xyz), and its cube in the array (w)
    center: vec4<f32>,
    // Half the size of the box (xyz), and the width of the border outside it over which it
    // fades (w)
    extent: vec4<f32>,
}

// The probes that can be read, the smallest box first (matches `ProbesUniform`)
struct ReflectionProbes {
    // Their number (x)
    count: vec4<u32>,
    probes: array<ReflectionProbe, 16>,
}

/// What the probes around a place show in the mirror direction `reflected`, blurred for the
/// roughness (rgb), and the part of the mirrored light that they give (a). The rest is left to
/// the sky.
///
/// The boxes count from the smallest on: each with a weight of 1 inside it, which falls to 0
/// at the width of its border outside it, times what the smaller ones left open. A box can
/// then be the room itself, and its walls and floor get all of it.
fn light_from_reflection_probes(
    position: vec3<f32>,
    reflected: vec3<f32>,
    roughness: f32,
) -> vec4<f32> {
    var light = vec3<f32>(0.0);
    var open = 1.0;
    let count = min(reflection_probes.count.x, MAX_REFLECTION_PROBES);
    // A ray along an axis meets the faces across it far away, and never those along it.
    let ray = select(reflected, vec3<f32>(1e-6), abs(reflected) < vec3<f32>(1e-6));
    for (var i = 0u; i < count; i = i + 1u) {
        let probe = reflection_probes.probes[i];
        let local = position - probe.center.xyz;
        let outside = length(max(abs(local) - probe.extent.xyz, vec3<f32>(0.0)));
        let border = max(probe.extent.w, 1e-4);
        if outside >= border {
            continue;
        }
        let weight = (1.0 - smoothstep(0.0, border, outside)) * open;
        // Lagarde and Zanuttini 2012: the place where the reflected ray leaves the box, seen
        // from the middle, where the probe saw it from. A place in the border leaves from the
        // nearest place of the box.
        let start = clamp(local, -probe.extent.xyz, probe.extent.xyz);
        let leave = max((probe.extent.xyz - start) / ray, (-probe.extent.xyz - start) / ray);
        let distance = min(leave.x, min(leave.y, leave.z));
        let direction = start + reflected * distance;
        let layer = i32(probe.center.w);
        let level = roughness * REFLECTION_LEVELS;
        let seen = textureSampleLevel(reflection_maps, reflection_sampler, direction, layer, level);
        light += seen.rgb * weight;
        open -= weight;
        if open <= 0.001 {
            break;
        }
    }
    return vec4<f32>(light, 1.0 - open);
}
