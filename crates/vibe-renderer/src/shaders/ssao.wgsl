// Ambient occlusion: the part of the surroundings that is free within a distance,
// weighted by the cosine.
//
// The hemisphere above a surface is cut into slices that contain the direction to
// the camera, as in GTAO (Jimenez et al. 2016). Along each slice, the depth of the
// picture is read in both directions. What a sample hides is marked in 32 bits,
// from its front to its assumed back, so that light can pass behind things
// (visibility bitmask, Therrien et al. 2023).
//
// The assumed thickness is used only for what stands alone. Samples that belong to
// one surface hide everything between them. Whether they do is known from their
// distance, and from the normal of the sample.
//
// The bits are not spread evenly over the angle. Each stands for the same part of
// the integral of GTAO, so counting them gives the integral without more weights.

// Larger than any distance, and small enough for a 16-bit float.
const SKY_DISTANCE: f32 = 65000.0;
const PI: f32 = 3.14159265359;
const HALF_PI: f32 = 1.57079632679;
const BITS: f32 = 32.0;
// Height above the surface that still belongs to it, as a part of the radius.
const SURFACE_BIAS: f32 = 0.001;
// Largest slope between two samples of one surface, seen from the camera.
const MAX_SLOPE: f32 = 2.0;
// Samples are closer together near the surface, where little things matter.
const SAMPLE_DISTRIBUTION: f32 = 1.5;

struct SsaoParams {
    // Distance in which surroundings count, in world units.
    radius: f32,
    // How thick things are assumed to be, in world units.
    thickness: f32,
    intensity: f32,
    slices: u32,
    // Samples in each of the two directions of a slice.
    steps: u32,
    // Pixels of the picture for one result, in both directions.
    scale: u32,
    // The most that the radius covers on the screen, as a part of its height.
    largest_reach: f32,
    _padding: u32,
}

struct CameraUniform {
    proj: mat4x4<f32>,
    inverse_proj: mat4x4<f32>,
    near: f32,
    far: f32,
    _padding: vec2<f32>,
}

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var normal_texture: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: SsaoParams;
@group(0) @binding(3) var<uniform> camera: CameraUniform;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

/// Folds a place on a square back to a direction (octahedral map).
fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}

/// Position of a pixel in view space.
fn view_position(pixel: vec2<i32>, depth: f32, size: vec2<f32>) -> vec3<f32> {
    let uv = (vec2<f32>(pixel) + 0.5) / size;
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = camera.inverse_proj * clip;
    return view.xyz / view.w;
}

/// Light that a slice gets between the direction to the camera and an angle, when
/// the normal is at `normal_angle`. Always positive.
fn arc(angle: f32, normal_angle: f32, cos_normal: f32, sin_normal: f32) -> f32 {
    return 0.25 * (cos_normal - cos(2.0 * angle - normal_angle) + 2.0 * angle * sin_normal);
}

/// Bits from one place in the slice to another, with both from 0 to 1.
fn bits_between(a: f32, b: f32) -> u32 {
    let first = u32(round(clamp(min(a, b), 0.0, 1.0) * BITS));
    let last = u32(round(clamp(max(a, b), 0.0, 1.0) * BITS));
    let count = last - first;
    if count == 0u {
        return 0u;
    }
    return extractBits(0xffffffffu, 0u, count) << first;
}

struct Slice {
    normal_angle: f32,
    cos_normal: f32,
    sin_normal: f32,
    lower: f32,
    whole: f32,
}

/// Bits that a straight line between two places in the slice hides.
fn hidden_by(start: vec2<f32>, end: vec2<f32>, slice: Slice) -> u32 {
    // Only the part within the radius counts.
    let line = end - start;
    let a = dot(line, line);
    let b = dot(start, line);
    let c = dot(start, start) - params.radius * params.radius;
    let root = b * b - a * c;
    if a < 1e-12 || root <= 0.0 {
        return 0u;
    }
    var first = max((-b - sqrt(root)) / a, 0.0);
    var last = min((-b + sqrt(root)) / a, 1.0);

    // Only the part above the surface counts, with a little room for rounding.
    let up = vec2<f32>(slice.sin_normal, slice.cos_normal);
    let height = dot(start, up) - SURFACE_BIAS * params.radius;
    let rise = dot(line, up);
    if rise > 0.0 {
        first = max(first, -height / rise);
    } else if rise < 0.0 {
        last = min(last, -height / rise);
    } else if height <= 0.0 {
        return 0u;
    }
    if first >= last {
        return 0u;
    }
    let p = start + line * first;
    let q = start + line * last;
    return bits_between(place_of(normalize(p), slice), place_of(normalize(q), slice));
}

/// Place of a direction in the light of the slice, from 0 to 1.
fn place_of(direction: vec2<f32>, slice: Slice) -> f32 {
    // Sine and cosine of twice the angle come from the direction itself.
    let twice = vec2<f32>(2.0 * direction.x * direction.y, direction.y * direction.y - direction.x * direction.x);
    let turned = twice.y * slice.cos_normal + twice.x * slice.sin_normal;
    let angle = angle_of(direction);
    let light = 0.25 * (slice.cos_normal - turned + 2.0 * angle * slice.sin_normal);
    return (slice.lower + sign(direction.x) * light) / slice.whole;
}

/// Angle of a direction to the camera, with an error below 0.0007.
fn angle_of(direction: vec2<f32>) -> f32 {
    let x = abs(direction.y);
    let near = (((-0.0187293 * x + 0.0742610) * x - 0.2121144) * x + HALF_PI) * sqrt(max(1.0 - x, 0.0));
    return sign(direction.x) * select(near, PI - near, direction.y < 0.0);
}

/// How far the surface of a sample continues towards the sample before.
///
/// Its plane is known from its normal. Where the plane is behind the sample before,
/// it may continue unseen. Where it would be in front of that sample, it would be
/// seen there, so it ends in between.
fn continued(front: vec2<f32>, facing: vec2<f32>, before: vec2<f32>, eye: vec2<f32>) -> vec2<f32> {
    let ray = before - eye;
    let towards = dot(facing, ray);
    let height = dot(facing, front - eye);
    let along = height / select(towards, 1e-6, abs(towards) < 1e-6);
    if along <= 0.0 {
        // The line of sight never meets the plane, which goes on into the distance.
        let direction = vec2<f32>(-facing.y, facing.x);
        let away = select(-direction, direction, dot(direction, front - eye) > 0.0);
        return front + normalize(away) * 2.0 * params.radius;
    }
    if along < 1.0 {
        return front + normalize(front - eye) * params.thickness;
    }
    return eye + ray * min(along, 1.0 + 4.0 * params.radius / length(ray));
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec2<f32> {
    let last_pixel = vec2<i32>(textureDimensions(depth_texture)) - vec2<i32>(1);
    let size = vec2<f32>(last_pixel + vec2<i32>(1));

    // Every result stands for one pixel of the picture, not for the average of four.
    let cell = vec2<i32>(position.xy);
    let pixel = min(cell * i32(params.scale), last_pixel);
    let depth = textureLoad(depth_texture, pixel, 0);
    if depth >= 1.0 {
        return vec2<f32>(1.0, SKY_DISTANCE);
    }
    let origin = view_position(pixel, depth, size);
    let normal = oct_decode(textureLoad(normal_texture, pixel, 0).xy);

    // With an orthographic camera, it is in the same direction everywhere.
    let perspective = camera.proj[3].w == 0.0;
    let to_camera = select(vec3<f32>(0.0, 0.0, 1.0), normalize(-origin), perspective);

    // Pixels that the radius covers, and no more than the settings allow (REQ-RND-177).
    let distance = select(1.0, -origin.z, perspective);
    let covered = params.radius * camera.proj[1].y * 0.5 * size.y / distance;
    let reach = min(covered, params.largest_reach * size.y);

    // Every pixel of a 4x4 block looks in another direction, and at other distances.
    let turn = f32((((cell.x + cell.y) & 3) << 2u) + (cell.x & 3)) / 16.0 + 0.5 / 16.0;
    let shift = f32((cell.y - cell.x) & 3) / 4.0 + 0.125;

    var open = 0.0;
    var total = 0.0;
    for (var slice = 0u; slice < params.slices; slice = slice + 1u) {
        let phi = (f32(slice) + turn) * PI / f32(params.slices);
        let along = vec3<f32>(cos(phi), sin(phi), 0.0);
        let tangent = normalize(along - to_camera * dot(along, to_camera));
        let across = cross(tangent, to_camera);

        // The normal, as far as it lies in the slice.
        let normal_across = dot(normal, across);
        let in_slice = normal - across * normal_across;
        let normal_length = length(in_slice);
        // Samples are at the middle of a pixel, a little beside the slice. They are
        // moved into it in parallel to the surface. Their height above it stays,
        // so that a flat surface never hides itself.
        let beside = across - in_slice * normal_across / max(normal_length * normal_length, 1e-4);
        let to_tangent = tangent - across * dot(beside, tangent);
        let to_view = to_camera - across * dot(beside, to_camera);
        // Normal maps can point away from the camera.
        let turned = atan2(dot(in_slice, tangent), dot(in_slice, to_camera));
        let normal_angle = clamp(turned, 0.01 - HALF_PI, HALF_PI - 0.01);
        let cos_normal = cos(normal_angle);
        let sin_normal = sin(normal_angle);
        let lower = arc(normal_angle - HALF_PI, normal_angle, cos_normal, sin_normal);
        let upper = arc(normal_angle + HALF_PI, normal_angle, cos_normal, sin_normal);
        let whole = lower + upper;

        let view = Slice(normal_angle, cos_normal, sin_normal, lower, lower + upper);
        // The camera, as a place in the slice.
        let camera_place = vec2<f32>(0.0, select(1000.0 * params.radius, length(origin), perspective));
        var hidden = 0u;
        for (var side = -1.0; side < 2.0; side = side + 2.0) {
            // The sample before. The first one is the surface itself.
            var before = vec2<f32>(0.0);
            for (var step = 0u; step < params.steps; step = step + 1u) {
                let part = pow((f32(step) + shift) / f32(params.steps), SAMPLE_DISTRIBUTION);
                let offset = vec2<f32>(along.x, -along.y) * max(part * reach, f32(step) + 1.0);
                let place = pixel + vec2<i32>(round(offset * side));
                if any(place < vec2<i32>(0)) || any(place > last_pixel) {
                    break;
                }
                let sample_depth = textureLoad(depth_texture, place, 0);
                if sample_depth >= 1.0 {
                    break;
                }
                let to_front = view_position(place, sample_depth, size) - origin;
                let front = vec2<f32>(dot(to_front, to_tangent), dot(to_front, to_view));
                if front.y > params.radius {
                    // Something far in front. What is behind it goes on.
                    continue;
                }

                // The first sample is connected with the surface itself, and hides all
                // that is below it.
                let up = vec2<f32>(sin_normal, cos_normal);
                var end = select(before, front - up * dot(front, up), all(before == vec2<f32>(0.0)));
                let change = abs(front - before);
                if change.y >= change.x * MAX_SLOPE {
                    let sample_normal = oct_decode(textureLoad(normal_texture, place, 0).xy);
                    let facing = vec2<f32>(dot(sample_normal, tangent), dot(sample_normal, to_camera));
                    end = continued(front, facing, before, camera_place);
                }
                hidden |= hidden_by(front, end, view);
                before = front;
            }
        }
        let weight = normal_length * whole;
        open += weight * (1.0 - f32(countOneBits(hidden)) / BITS);
        total += weight;
    }

    let visible = 1.0 - (1.0 - open / max(total, 1e-5)) * params.intensity;
    return vec2<f32>(clamp(visible, 0.0, 1.0), min(-origin.z, SKY_DISTANCE));
}
