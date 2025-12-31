// UI rendering shader for vibe-ui
// Supports solid rectangles, rounded rectangles, and basic shapes

struct Globals {
    screen_size: vec2<f32>,
    _padding: vec2<f32>,
}

@group(0) @binding(0)
var<uniform> globals: Globals;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) rect_pos: vec2<f32>,      // Rectangle top-left position
    @location(4) rect_size: vec2<f32>,     // Rectangle size
    @location(5) corner_radius: f32,       // Corner radius for rounded rects
    @location(6) border_width: f32,        // Border width (0 = filled)
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) local_pos: vec2<f32>,     // Position within the rect (0-1)
    @location(3) rect_size: vec2<f32>,     // Size for SDF calculation
    @location(4) corner_radius: f32,
    @location(5) border_width: f32,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // Convert from screen space (0,0 top-left) to clip space (-1,-1 to 1,1)
    let normalized = in.position / globals.screen_size;
    let clip_pos = vec2<f32>(
        normalized.x * 2.0 - 1.0,
        1.0 - normalized.y * 2.0  // Flip Y
    );

    out.clip_position = vec4<f32>(clip_pos, 0.0, 1.0);
    out.color = in.color;
    out.uv = in.uv;

    // Calculate local position within the rectangle (for SDF)
    out.local_pos = (in.position - in.rect_pos) / max(in.rect_size, vec2<f32>(1.0));
    out.rect_size = in.rect_size;
    out.corner_radius = in.corner_radius;
    out.border_width = in.border_width;

    return out;
}

// Signed distance function for a rounded rectangle
fn sd_rounded_rect(p: vec2<f32>, size: vec2<f32>, radius: f32) -> f32 {
    let half_size = size * 0.5;
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p - half_size) - half_size + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // For simple rectangles (no corner radius), just return the color
    if in.corner_radius <= 0.0 && in.border_width <= 0.0 {
        return in.color;
    }

    // Calculate SDF for rounded rectangle
    let local_pixel = in.local_pos * in.rect_size;
    let dist = sd_rounded_rect(local_pixel, in.rect_size, in.corner_radius);

    // Anti-aliasing: smooth edge over ~1 pixel
    let aa = 1.0;

    if in.border_width > 0.0 {
        // Border mode: only draw the outline
        let inner_dist = dist + in.border_width;
        let outer_alpha = 1.0 - smoothstep(-aa, aa, dist);
        let inner_alpha = smoothstep(-aa, aa, inner_dist);
        let alpha = outer_alpha * inner_alpha;
        return vec4<f32>(in.color.rgb, in.color.a * alpha);
    } else {
        // Filled mode
        let alpha = 1.0 - smoothstep(-aa, aa, dist);
        return vec4<f32>(in.color.rgb, in.color.a * alpha);
    }
}
