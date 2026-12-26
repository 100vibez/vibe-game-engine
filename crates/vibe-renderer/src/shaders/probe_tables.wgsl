// The volumes of probes and the probes at the surfaces around the camera (ADR-0191), as all shaders
// with probes read them. They are one buffer, because the rays of the probes read as many buffers
// as a browser allows already. Joined with probe_common.wgsl. The shader declares
// `var<storage, read> probe_tables: ProbeTables`.

// Probes at surfaces at most, and rows of the table of their cells (`gi/surfaces/tables.rs`).
const SURFACE_PROBES: u32 = 7744u;
const SURFACE_ROWS: u32 = 16384u;
// In a row without a cell.
const NO_CELL: u32 = 0xffffffffu;
// The width of a cell of level 0, in metres (`FIRST_SPACING`, `gi/surfaces.rs`).
const FIRST_SPACING: f32 = 1.0;
// Where the corners of the cells begin, in metres (`LATTICE_AT`, `gi/surfaces.rs`).
const LATTICE_AT: vec3<f32> = vec3<f32>(0.37, 0.41, 0.33);
// The bits of a level, in a row and in the place of a probe.
const LEVEL_BITS: u32 = 4u;
// The bits of the place of a probe in the order of measuring.
const ORDER_BITS: u32 = 13u;

// A cell with probes at its eight corners.
struct SurfaceRow {
    at: vec3<i32>,
    // Its level, whether it comes or goes, and since when (`surface_share`).
    state: u32,
    // The probes of its corners, two in each number.
    probes: vec4<u32>,
}

struct ProbeTables {
    // Those of the probes being measured, then those of the copy (ADR-0140).
    volumes: array<ProbeVolume, 16>,
    // Where the camera is: the level of a place follows from its distance.
    eye: vec3<f32>,
    // The probes at surfaces that are there.
    surface_probes: u32,
    // Goes on while cells come and go, by 1024 for a whole share.
    clock: u32,
    unused_1: u32,
    unused_2: u32,
    unused_3: u32,
    // For each probe its corner, in widths of a cell of its level; and its level, its place in the
    // order of measuring, and the probe beside it that it starts from.
    places: array<vec4<i32>, SURFACE_PROBES>,
    // The probes in the order of measuring.
    order: array<u32, SURFACE_PROBES>,
    rows: array<SurfaceRow, SURFACE_ROWS>,
}

/// The probes at surfaces that are there.
fn surface_probes() -> u32 {
    return probe_tables.surface_probes;
}

fn surface_spacing(level: u32) -> f32 {
    return FIRST_SPACING * f32(1u << level);
}

/// The name of a corner in the state of its probe. It holds the level, so that a probe is never
/// taken for one of another level at the same numbers, or for one of the grid.
fn surface_name(level: u32, at: vec3<i32>) -> vec3<i32> {
    return vec3<i32>(at.x, at.y ^ i32((level + 1u) << 24u), at.z);
}

/// Where the probe number `slot` of those after the grid stands.
fn surface_place(slot: u32) -> ProbePlace {
    let place = probe_tables.places[slot];
    let level = u32(place.w) & ((1u << LEVEL_BITS) - 1u);
    return ProbePlace(LATTICE_AT, surface_spacing(level), place.xyz, surface_name(level, place.xyz));
}

fn surface_in_order(order: u32) -> u32 {
    return probe_tables.order[order];
}

fn order_of_surface(slot: u32) -> u32 {
    return (u32(probe_tables.places[slot].w) >> LEVEL_BITS) & ((1u << ORDER_BITS) - 1u);
}

/// The probe beside one, from whose light it starts, or a number that no probe has.
fn surface_beside(slot: u32) -> u32 {
    return u32(probe_tables.places[slot].w) >> (LEVEL_BITS + ORDER_BITS);
}
