// Finds the surfaces around the camera, in all directions, with rays through the scene of the rays
// of the probes (ADR-0191). `gi/probes/look.rs` reads the places back. Joined with probe_cells.wgsl
// and rays/bvh.wgsl.

struct Look {
    eye: vec3<f32>,
    rays: u32,
    // How the rays are turned: each look has other directions.
    turn: vec3<f32>,
    // Cells in `aims`.
    aims: u32,
}

struct Found {
    place: vec3<f32>,
    // The normal, unfolded, or `NOTHING`.
    normal: u32,
    // The width of the room before it under a roof, and `FAR` in the open.
    width: f32,
    // Which corners of a cell around it the place sees, a bit for each, and from bit 8 on the
    // level of this cell.
    sight: u32,
}

// No normal is stored as this (`pack2x16snorm` gives no -32768).
const NOTHING: u32 = 0x80008000u;

@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var<storage, read> nodes: array<Node>;
@group(0) @binding(2) var<storage, read> triangles: array<Triangle>;
@group(0) @binding(3) var<storage, read_write> found: array<Found>;
// Cells that rays are aimed into: the lower corner, and the width.
@group(0) @binding(4) var<storage, read> aims: array<vec4<f32>>;

fn bvh_accept(_triangle: u32, _barycentrics: vec2f, _mask: u32) -> bool {
    return true;
}

/// Direction of a ray. Every second one goes to a place in one of the cells in `aims`, as many to
/// each cell. The others are equally dense in all directions (spherical Fibonacci), and turned
/// from look to look.
fn direction_of(ray: u32) -> vec3<f32> {
    if look.aims > 0u && (ray & 1u) == 1u {
        let cell = aims[(ray >> 1u) % look.aims];
        // Evenly spread over the cell (Roberts 2018, for three numbers).
        let part = fract(f32(ray) * vec3<f32>(0.8191725, 0.6710436, 0.5497005) + look.turn.xyx * vec3<f32>(1.0, 1.0, 7.0));
        return normalize(cell.xyz + part * cell.w - look.eye);
    }
    let around = 6.28318530718 * fract(f32(ray) * 0.61803398875 + look.turn.x);
    let z = 1.0 - 2.0 * (f32(ray) + look.turn.y) / f32(look.rays);
    let flat = sqrt(clamp(1.0 - z * z, 0.0, 1.0));
    return vec3<f32>(cos(around) * flat, z, sin(around) * flat);
}

/// How far it is from a place to the next surface.
fn free_way(place: vec3<f32>, direction: vec3<f32>) -> f32 {
    return walk_bvh(place, direction, 0.0, FAR, 0u, false, false).distance;
}

/// The width of the room before a surface that has a roof above it: the least of its extents along
/// the normal and along two directions in the surface. The wall at the end of a corridor has the
/// width of the corridor, and not its length. In the open, the light behind a wall is that before
/// it, and the cells need not be narrower than for their distance.
fn width_under_roof(place: vec3<f32>, normal: vec3<f32>, away: f32) -> f32 {
    let from_here = place + normal * 1e-3 * max(away, 1.0);
    let roof = walk_bvh(from_here, vec3<f32>(0.0, 1.0, 0.0), 0.0, FAR, 0u, true, false);
    if roof.distance >= FAR {
        return FAR;
    }
    let flat = abs(normal.y) > 0.9;
    let along = normalize(cross(select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), flat), normal));
    let across = cross(normal, along);
    let first = free_way(from_here, along) + free_way(from_here, -along);
    let second = free_way(from_here, across) + free_way(from_here, -across);
    return min(free_way(from_here, normal), min(first, second));
}

/// Which corners of the cell of `level` around a place it sees, a bit for each. The cell is the one
/// that the picture reads there (`READ_FROM`, `gi/surfaces/gather.rs`).
fn corners_in_sight(place: vec3<f32>, normal: vec3<f32>, away: f32, level: u32) -> u32 {
    let wide = surface_spacing(level);
    let to_eye = (look.eye - place) / max(away, 1e-6);
    let cell = floor((place + (to_eye * 0.18 + normal * 0.045) * wide - LATTICE_AT) / wide);
    let from_here = place + normal * 1e-3 * max(away, 1.0);
    var seen = 0u;
    for (var i = 0u; i < 8u; i = i + 1u) {
        let corner = LATTICE_AT + (cell + vec3<f32>(vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u))) * wide;
        let way = corner - from_here;
        let far = length(way);
        let hit = walk_bvh(from_here, way / far, 0.0, far, 0u, true, false);
        if hit.distance >= far {
            seen |= 1u << i;
        }
    }
    return seen;
}

/// The level of the cell whose corners a ray looks for: the narrowest one for every second ray, and
/// for the others the one for the distance or the next.
fn level_to_look_at(ray: u32, away: f32, width: f32) -> u32 {
    let level = level_of_distance(away);
    let of_room = u32(max(floor(log2(max(width * PART_OF_WIDTH / FIRST_SPACING, 1.0))), 0.0));
    let wider = min(level + ((ray >> 2u) & 1u), LAST_LEVEL);
    return select(min(level, of_room), wider, ((ray >> 1u) & 1u) == 1u);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= look.rays {
        return;
    }
    let direction = direction_of(id.x);
    let hit = walk_bvh(look.eye, direction, 0.0, FAR, 0u, false, false);
    if hit.distance >= FAR {
        found[id.x] = Found(vec3<f32>(0.0), NOTHING, FAR, 0u);
        return;
    }
    let t = triangles[hit.triangle];
    let normal = normalize(cross(t.edge1, t.edge2));
    let toward = select(normal, -normal, dot(normal, direction) > 0.0);
    let place = look.eye + direction * hit.distance;
    let width = width_under_roof(place, toward, hit.distance);
    let level = level_to_look_at(id.x, hit.distance, width);
    let sight = corners_in_sight(place, toward, hit.distance, level) | (level << 8u);
    found[id.x] = Found(place, pack2x16snorm(oct_encode(toward)), width, sight);
}
