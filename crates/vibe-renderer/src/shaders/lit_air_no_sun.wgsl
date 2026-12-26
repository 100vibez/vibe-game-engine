// The sun without shadows reaches every place. For lit_air.wgsl.

struct SunWay {
    start: vec3<f32>,
}

fn sun_way(begin: vec3<f32>, end: vec3<f32>) -> SunWay {
    return SunWay(begin);
}

fn sun_reaches(way: SunWay, part: f32) -> f32 {
    return 1.0;
}
