// The light of the probes, which the pass `volume_light` has found for each pixel
// (`volume_light.wgsl`, ADR-0119). One version of `light_from_probes`, for the deferred
// lighting of a scene with volumes of probes: it reads no probe itself. Joined with
// rgb9e5.wgsl.

// The same as `VolumeLight` of `volume_light.wgsl`.
struct VolumeLight {
    width: u32,
    words: array<u32>,
}

@group(6) @binding(16) var<storage, read> volume_light: VolumeLight;

/// Light from around two directions, as `probes.wgsl` names it.
struct ProbeLight {
    first: vec3<f32>,
    second: vec3<f32>,
    trust: f32,
}

/// The light of the probes at the pixel of the surface. The arguments are those that the pass
/// used for the same pixel.
fn light_from_probes(
    position: vec3<f32>,
    normal: vec3<f32>,
    to_viewer: vec3<f32>,
    first: vec3<f32>,
    second: vec3<f32>,
) -> ProbeLight {
    let pixel = vec2<u32>(surface_pixel);
    let word = (pixel.y * volume_light.width + pixel.x) * 3u;
    let trust = unpack2x16float(volume_light.words[word + 2u]).x;
    if trust <= 0.0 {
        return ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    }
    // The pass keeps each light times its share; the shares add up to the trust.
    let first_light = unpack_rgb9e5(volume_light.words[word]) / trust;
    let second_light = unpack_rgb9e5(volume_light.words[word + 1u]) / trust;
    return ProbeLight(first_light, second_light, trust);
}
