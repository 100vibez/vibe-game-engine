// The grid of the viewport (REQ-EDITOR-071, REQ-EDITOR-180).
//
// One triangle covers the picture. Each pixel follows its ray to the plane of the grid and
// draws the lines there analytically, with a width in pixels taken from the screen-space
// derivatives of the plane's coordinates (Apodaca and Gritz 1999, "Advanced RenderMan",
// the filtered pulse train; Golus 2023, "The Best Darn Grid Shader (Yet)"). Lines closer
// together than a few pixels give way to lines ten times as far apart, with the fraction
// of the decade of the pixel's footprint as the weight (as a mip level is chosen, Williams
// 1983, "Pyramidal Parametrics"). Near the horizon, where a pixel spans more of the plane
// than its derivatives can tell, the lines turn into the average colour that they cover.
//
// Where the scene has a surface at the grid's height, the lines keep mostly to the surface's
// brightness: they multiply its light, so that their contrast is much the same on a dark
// floor as on a light one (Weber's law of contrast), and a part of their opacity is laid over
// it, so that they stay readable on a dark one. On a surface as bright as a reference the two
// together do what the lines do over empty space. The axes are laid over a surface in their
// colours, at a lower opacity. Over empty space, or a surface well below the plane, all is
// laid over the picture as it is. Between the two, the weight goes with the surface's
// distance below the plane, as soft particles fade where they meet the scene (Lorach 2007,
// "Soft Particles").

struct Grid {
    // The camera's view and projection.
    view_proj: mat4x4<f32>,
    // The inverse of the camera's own view and projection, for the rays.
    inverse: mat4x4<f32>,
    // The normal of the plane, and the two axes that it holds.
    normal: vec4<f32>,
    u_axis: vec4<f32>,
    v_axis: vec4<f32>,
    // The colours of the line where u = 0 and of that where v = 0, in linear light.
    u_zero: vec4<f32>,
    v_zero: vec4<f32>,
    minor: vec4<f32>,
    major: vec4<f32>,
    // In pixels: the widths of a minor line, a major line and an axis, and the spacing at
    // which minor lines start to give way.
    sizes: vec4<f32>,
    // In pixels above the horizon: where the lines have all turned into their average, and
    // where they are whole again.
    horizon: vec4<f32>,
    // The size of the picture in pixels, and how much nearer than it is the grid counts in
    // the depth, so that it is seen on a floor that lies in its plane: in the units of the
    // clip space's z, to be divided by w (z), and the least of it in the depth itself (w).
    frame: vec4<f32>,
    // In metres below the plane: down to where a surface counts wholly as lying in it, and
    // from where it counts as empty space; and the brightness, in linear light, of the
    // surface on which the lines look as they do over empty space; and the share of the
    // lines' opacity that is laid over a surface.
    surface: vec4<f32>,
    // The opacity of the axes on a surface, as a share of theirs over empty space.
    axes_on_surface: vec4<f32>,
}

@group(0) @binding(0) var<uniform> grid: Grid;
// The depth of the scene, which the pass also tests against without writing it.
@group(0) @binding(1) var scene_depth: texture_depth_2d;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> Corner {
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    var corner: Corner;
    corner.position = vec4<f32>(x, y, 0.0, 1.0);
    corner.ndc = vec2<f32>(x, y);
    return corner;
}

struct Drawn {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

fn unproject(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    let point = grid.inverse * vec4<f32>(ndc, depth, 1.0);
    return point.xyz / point.w;
}

// A colour with its alpha times `coverage`, premultiplied.
fn layer(colour: vec4<f32>, coverage: f32) -> vec4<f32> {
    let alpha = colour.a * coverage;
    return vec4<f32>(colour.rgb * alpha, alpha);
}

fn over(top: vec4<f32>, below: vec4<f32>) -> vec4<f32> {
    return top + below * (1.0 - top.a);
}

// How much of a pixel the line nearest to it covers, of the lines `cell` apart across
// which `x` changes: a box filter one pixel wide over a line `width` pixels wide.
// `footprint` is how much `x` changes over a pixel.
fn lines(x: f32, footprint: f32, cell: f32, width: f32) -> f32 {
    let to_line = abs(x - cell * round(x / cell)) / footprint;
    return clamp(0.5 + 0.5 * width - to_line, 0.0, 1.0);
}

// The share of a pixel that lines `spacing` pixels apart cover on average.
fn average(spacing: f32, width: f32) -> f32 {
    return min(width / spacing, 1.0);
}

// The lines along which `x` is constant, premultiplied: in three steps of ten, the finest
// fading out as it gets denser, so that no step is drawn denser than a few pixels.
// `whole` is 1 where the lines are drawn and 0 where only their average colour is.
fn family(x: f32, footprint: f32, whole: f32) -> vec4<f32> {
    let sizes = grid.sizes;
    let decade = log2(footprint * sizes.w) * 0.30103;
    let step = max(floor(decade), 0.0);
    let part = select(decade - floor(decade), 0.0, decade < 0.0);
    let cell = pow(10.0, step);
    // Lines of the finest step fade out over the decade, with their average colour going
    // down as the coarser lines' goes up.
    let fine = (pow(10.0, -part) - 0.1) / 0.9;
    let middle_width = mix(sizes.y, sizes.x, part);
    let middle = mix(grid.major, grid.minor, part);

    var drawn = layer(grid.minor, fine * lines(x, footprint, cell, sizes.x));
    drawn = over(layer(middle, lines(x, footprint, cell * 10.0, middle_width)), drawn);
    drawn = over(layer(grid.major, lines(x, footprint, cell * 100.0, sizes.y)), drawn);

    let spacing = cell / footprint;
    var mean = layer(grid.minor, fine * average(spacing, sizes.x));
    mean += layer(middle, average(spacing * 10.0, middle_width));
    mean += layer(grid.major, average(spacing * 100.0, sizes.y));

    return mix(mean, drawn, whole);
}

// The line through the origin along `direction`, in its colour. Its distance from the pixel
// is measured on the screen, where the line is a straight line, so that it stays as wide
// up to the horizon.
fn axis(pixel: vec2<f32>, direction: vec3<f32>, colour: vec4<f32>) -> vec4<f32> {
    let size = grid.frame.xy;
    let to_pixels = mat3x3<f32>(
        vec3<f32>(0.5 * size.x, 0.0, 0.0),
        vec3<f32>(0.0, -0.5 * size.y, 0.0),
        vec3<f32>(0.5 * size.x, 0.5 * size.y, 1.0),
    );
    let origin = grid.view_proj * vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let ahead = grid.view_proj * vec4<f32>(direction, 1.0);
    let line = cross(to_pixels * origin.xyw, to_pixels * ahead.xyw);
    let scale = length(line.xy);
    if scale < 1e-12 {
        return vec4<f32>(0.0);
    }
    let distance = abs(dot(line, vec3<f32>(pixel, 1.0))) / scale;
    return layer(colour, clamp(0.5 + 0.5 * grid.sizes.z - distance, 0.0, 1.0));
}

// How much the surface that the pixel shows counts as lying in the plane of the grid: 1 for
// one at the plane's height, 0 for none or one well below the plane, seen from the camera's
// side. `across` is how the ray crosses the plane.
fn on_surface(pixel: vec2<f32>, ndc: vec2<f32>, across: f32) -> f32 {
    let depth = textureLoad(scene_depth, vec2<i32>(pixel), 0);
    if depth >= 1.0 {
        return 0.0;
    }
    let below = dot(unproject(ndc, depth), grid.normal.xyz) * sign(across);
    return 1.0 - smoothstep(grid.surface.x, grid.surface.y, below);
}

// The grid at the pixel of `corner`. With `multiply`, only on a surface at its height: the
// factor by which the lines multiply its light, halved, for the blending that doubles it.
// Without, everywhere: the colour laid over the picture, premultiplied.
fn draw(corner: Corner, multiply: bool) -> Drawn {
    let near = unproject(corner.ndc, 0.0);
    let ray = unproject(corner.ndc, 1.0) - near;
    let normal = grid.normal.xyz;
    let across = dot(ray, normal);
    let along = -dot(near, normal) / across;
    let point = near + ray * along;
    let u = dot(point, grid.u_axis.xyz);
    let v = dot(point, grid.v_axis.xyz);
    // Derivatives before any pixel is discarded.
    let u_footprint = max(length(vec2<f32>(dpdxFine(u), dpdyFine(u))), 1e-9);
    let v_footprint = max(length(vec2<f32>(dpdxFine(v), dpdyFine(v))), 1e-9);
    let direction = normalize(ray);
    let turn = length(vec2<f32>(length(dpdxFine(direction)), length(dpdyFine(direction))));
    if !(along > 0.0) {
        discard;
    }
    let pixel = corner.position.xy;
    let weight = on_surface(pixel, corner.ndc, across);
    if multiply && weight <= 0.0 {
        discard;
    }

    // How many pixels above the horizon the ray meets the plane: none in orthographic
    // projection, where every ray has the same direction.
    let above_horizon = abs(dot(direction, normal)) / max(turn, 1e-12);
    let whole = smoothstep(grid.horizon.x, grid.horizon.y, above_horizon);
    let lines = over(family(v, v_footprint, whole), family(u, u_footprint, whole));
    // The line where u = 0 follows the v axis, and the other way round.
    let u_zero = axis(pixel, grid.v_axis.xyz, grid.u_zero);
    let v_zero = axis(pixel, grid.u_axis.xyz, grid.v_zero);
    let axes = over(v_zero, u_zero);
    let colour = over(axes, lines);
    if colour.a < 1.0 / 1024.0 {
        discard;
    }
    // The lines where no axis covers them.
    let uncovered = lines * (1.0 - axes.a);
    let laid = grid.surface.w;

    let clip = grid.view_proj * vec4<f32>(point, 1.0);
    var drawn: Drawn;
    if multiply {
        // With the share `laid` laid over it afterwards, what the lines do to a surface of the
        // reference brightness, as a factor.
        let kept = vec3<f32>(1.0 - uncovered.a) + (1.0 - laid) * uncovered.rgb / grid.surface.z;
        let factor = kept / (1.0 - laid * uncovered.a);
        drawn.colour = vec4<f32>(0.5 * mix(vec3<f32>(1.0), factor, weight), 1.0);
    } else {
        let on_surface = over(axes * grid.axes_on_surface.x, uncovered * laid);
        drawn.colour = mix(colour, on_surface, weight);
    }
    // Beyond the far plane the grid still lies in front of the sky.
    let lift = max(grid.frame.z / clip.w, grid.frame.w);
    drawn.depth = clamp(clip.z / clip.w - lift, 0.0, 0.9999999);
    return drawn;
}

// The grid laid over the picture: all of it over empty space, and on a surface at its
// height the axes and a part of the lines' opacity.
@fragment
fn fs_over(corner: Corner) -> Drawn {
    return draw(corner, false);
}

// The grid on a surface at its height, multiplying its light. Drawn first.
@fragment
fn fs_multiply(corner: Corner) -> Drawn {
    return draw(corner, true);
}
