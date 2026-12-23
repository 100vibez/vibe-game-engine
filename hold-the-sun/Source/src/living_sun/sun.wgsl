// The living sun, drawn by calculation: a ray for each pixel meets a ball, and what it meets is
// the surface of granules, or beside the ball a tongue or the glow. All lengths on the ball are
// in its radius, so the sun looks the same at every size.

struct Sun {
    to_clip: mat4x4<f32>,
    to_world: mat4x4<f32>,
    camera: vec3<f32>,
    time: f32,
    centre: vec3<f32>,
    radius: f32,
    // Brightness in the exposed picture of a surface of heat 1.
    luminance: f32,
    // 0 for the closed ember, 1 for the open sun.
    life: f32,
    // The width of a pixel at a distance of 1.
    pixel: f32,
    // Brightness of the glow and the tongues beside the ball, as `luminance`.
    glow: f32,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var<uniform> sun: Sun;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn hash3(p: vec3<f32>) -> vec3<f32> {
    var q = vec3<u32>(vec3<i32>(p)) * vec3<u32>(1597334673u, 3812015801u, 2798796415u);
    let n = (q.x ^ q.y ^ q.z) * vec3<u32>(1597334673u, 3812015801u, 2798796415u);
    return vec3<f32>(n ^ (n >> vec3<u32>(15u))) / 4294967295.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let x00 = mix(hash3(i).x, hash3(i + vec3(1.0, 0.0, 0.0)).x, u.x);
    let x10 = mix(hash3(i + vec3(0.0, 1.0, 0.0)).x, hash3(i + vec3(1.0, 1.0, 0.0)).x, u.x);
    let x01 = mix(hash3(i + vec3(0.0, 0.0, 1.0)).x, hash3(i + vec3(1.0, 0.0, 1.0)).x, u.x);
    let x11 = mix(hash3(i + vec3(0.0, 1.0, 1.0)).x, hash3(i + vec3(1.0, 1.0, 1.0)).x, u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

// Cells whose middles wander: x is how far the point is inside its cell, from 0 in the seam,
// y the brightness of the cell, which comes and goes.
fn cells(p: vec3<f32>, time: f32) -> vec2<f32> {
    let base = floor(p);
    var first = 9.0;
    var second = 9.0;
    var tone = 0.0;
    for (var i = 0; i < 27; i++) {
        let at = base + vec3<f32>(vec3<i32>(i % 3, (i / 3) % 3, i / 9) - 1);
        let h = hash3(at);
        let middle = at + 0.5 + 0.38 * sin(time * (0.6 + 0.8 * h.zxy) + h * 6.283);
        let away = distance(p, middle);
        if away < first {
            second = first;
            first = away;
            tone = 0.5 + 0.5 * sin(time * (0.5 + h.y) + h.x * 6.283);
        } else if away < second {
            second = away;
        }
    }
    return vec2<f32>(second - first, tone);
}

// The colour of a heat from 0 to about 1.5: deep orange, gold, white-gold.
fn fire(heat: f32) -> vec3<f32> {
    let h = max(heat, 0.0);
    let green = 0.40 * pow(h, 2.25);
    // Blue stays below green, or the hottest places turn blue-white on the display.
    return vec3<f32>(1.45 * h, green, min(0.085 * pow(h, 5.0), 0.42 * green));
}

// The heat of the surface at a direction from the middle. `facing` is 1 where it looks at the
// camera, `width` the width of a pixel on it.
fn surface(n: vec3<f32>, facing: f32, width: f32) -> f32 {
    let turn = sun.time * 0.035;
    let p = vec3<f32>(n.x * cos(turn) - n.z * sin(turn), n.y, n.x * sin(turn) + n.z * cos(turn));
    let flow = vec3<f32>(noise(p * 3.0 + sun.time * 0.09), noise(p * 3.0 + 17.0), noise(p * 3.0 - sun.time * 0.07 + 31.0)) - 0.5;
    let fray = vec3<f32>(noise(p * 21.0), noise(p * 21.0 + 7.0), noise(p * 21.0 + 13.0)) - 0.5;
    let q = p + flow * 0.22 + fray * 0.045;
    let speed = mix(0.35, 1.0, sun.life);
    let coarse = cells(q * 12.5, sun.time * 0.55 * speed);
    let fine = cells(q * 34.0 + 5.0, sun.time * speed);
    // Where a cell is narrower than some pixels, its mean is shown.
    let far_coarse = smoothstep(0.035, 0.10, width);
    let far_fine = smoothstep(0.015, 0.045, width);
    let large = mix(smoothstep(-0.10, 0.60, coarse.x) * (0.35 + 0.85 * coarse.y), 0.45, far_coarse);
    let small = mix(smoothstep(-0.12, 0.62, fine.x) * (0.30 + 0.90 * fine.y), 0.45, far_fine);
    let patches = noise(p * 3.6 + 3.0 + sun.time * 0.05);
    let grain = 0.22 + 0.46 * large + 0.60 * small + 0.55 * (patches - 0.5);
    let limb = 0.62 + 0.40 * pow(facing, 0.8) + 0.35 * pow(facing, 14.0) + 1.05 * pow(facing, 60.0);
    return grain * limb;
}

// The tongues at the edge: thin loops that stand on the ball, so that they turn with it. Each
// of the places below makes one tongue after another, with a pause between them, and every
// tongue has a direction, a size and a life of its own. Those far from the edge, seen from the
// camera, are not drawn, so that three or four show at a time. `side` is the direction from
// the middle to the pixel across the view, `away` its distance.
fn tongues(side: vec3<f32>, view: vec3<f32>, away: f32, width: f32) -> f32 {
    var sum = 0.0;
    for (var i = 0; i < 32; i++) {
        let k = f32(i);
        let own = hash3(vec3<f32>(k, 3.0, 11.0));
        let period = 5.0 + 5.0 * own.x;
        let clock = sun.time / period + own.y;
        let h = hash3(vec3<f32>(k, floor(clock), 29.0));
        let g = hash3(vec3<f32>(k, floor(clock), 71.0));
        // From 0 to 1 in the 2 to 6 seconds that it lives.
        let age = fract(clock) * period / (2.0 + 4.0 * g.x);
        if age >= 1.0 {
            continue;
        }
        let up = 2.0 * h.x - 1.0;
        let turn = h.y * 6.283 + sun.time * 0.035;
        let at = vec3<f32>(sqrt(1.0 - up * up) * cos(turn), up, sqrt(1.0 - up * up) * sin(turn));
        let toward = dot(at, view);
        let seen = 1.0 - smoothstep(0.16, 0.40, abs(toward));
        if seen <= 0.0 {
            continue;
        }
        let foot = normalize(at - view * toward);
        if dot(side, foot) < 0.7 {
            continue;
        }
        // Most are low; one now and then is as high as half the radius.
        let size = 0.10 + 0.40 * pow(h.z, 3.5);
        let tall = size * (0.30 + 0.70 * smoothstep(0.0, 0.55, age));
        let wide = 0.035 + size * (0.22 + 0.30 * g.y);
        let alive = smoothstep(0.0, 0.18, age) * (1.0 - smoothstep(0.60, 1.0, age));
        let across = dot(cross(foot, side), view);
        let high = away - 1.0;
        // Threads of one tongue, each a loop that leans and drifts in its own way.
        var light = 0.0;
        for (var j = 0; j < 3; j++) {
            let l = f32(j);
            let wave = vec3<f32>(across * 9.0 + l * 5.0, high * 9.0 - sun.time * 0.5, k + l * 3.7);
            let drift = (vec2<f32>(noise(wave), noise(wave + 40.0)) - 0.5) * (0.02 + 0.45 * high);
            let part = 1.0 - 0.13 * l;
            let lean = (g.z - 0.5 + 0.25 * (l - 1.0)) * 1.6 * high;
            let loop_at = vec2<f32>((across - lean + drift.x) / (wide * part), (high + drift.y) / (tall * part));
            let off = abs(length(loop_at) - 1.0) * min(wide, tall) * part;
            // Never thinner than the pixels can show.
            let thin = max(0.0050 - 0.0006 * l, 0.65 * width);
            light += (exp(-off * off / (thin * thin)) + 0.14 * exp(-off / 0.014)) * (1.0 - 0.25 * l);
        }
        let height = high / tall;
        light *= (0.65 + 0.7 * exp(-height * 3.0)) * (1.0 - smoothstep(1.0, 1.6, height)) * (1.0 - smoothstep(1.4, 2.4, abs(across) / wide));
        sum += seen * alive * light;
    }
    return sum;
}

fn is_seen(place: vec3<f32>, pixel: vec2<i32>) -> bool {
    let clip = sun.to_clip * vec4<f32>(place, 1.0);
    return clip.z / clip.w <= textureLoad(depth, pixel, 0) + 1e-6;
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(at.xy);
    let behind = textureLoad(picture, pixel, 0);
    let size = vec2<f32>(textureDimensions(picture));
    let ndc = vec2<f32>(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0);
    let far = sun.to_world * vec4<f32>(ndc, 0.5, 1.0);
    let ray = normalize(far.xyz / far.w - sun.camera);
    let to_sun = sun.centre - sun.camera;
    let along = dot(to_sun, ray);
    let nearest = ray * along - to_sun;
    let away = length(nearest) / sun.radius;
    if along <= 0.0 || away > 3.2 {
        return behind;
    }
    let width = along * sun.pixel / sun.radius;
    // How much of the pixel the ball covers.
    let cover = clamp((1.0 - away) / width + 0.5, 0.0, 1.0);
    var colour = behind.rgb;
    if cover < 1.0 && is_seen(sun.camera + ray * along, pixel) {
        let high = max(away - 1.0, 0.0);
        let side = nearest / max(length(nearest), 1e-9);
        let glow = 0.105 * exp(-high * 24.0) + 0.013 * exp(-high * 3.5);
        let fade = 1.0 - smoothstep(2.0, 3.2, away);
        var light = vec3<f32>(1.0, 0.32, 0.045) * glow * fade;
        if sun.life > 0.02 && away < 1.95 {
            light += fire(0.70) * tongues(side, ray, away, width) * sun.life * 2.6;
        }
        colour += light * sun.glow;
    }
    if cover > 0.0 {
        let inside = sqrt(max(1.0 - away * away, 0.0));
        let place = sun.camera + ray * (along - inside * sun.radius);
        if is_seen(place, pixel) {
            let n = normalize(place - sun.centre);
            let heat = surface(n, inside, width / max(inside, 0.15)) + 0.22 * exp(-(1.0 - away) * 60.0) + 0.30 * exp(-(1.0 - away) * 13.0);
            // The ember is darker and redder, and breathes.
            let breath = 1.0 + 0.10 * (1.0 - sun.life) * sin(sun.time * 0.9);
            colour = mix(colour, fire(heat * mix(0.62, 1.0, sun.life) * breath) * sun.luminance, cover);
        }
    }
    return vec4<f32>(colour, behind.a);
}
