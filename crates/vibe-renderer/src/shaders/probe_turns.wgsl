// The probes that a frame measures, and what each of them keeps about its measurements. Added to
// the shaders that measure, with `probe_common.wgsl`. They declare `probe_states` and `rays`.
//
// `rays` begins with the list that `probe_choose.wgsl` makes: how many probes the frame measures,
// which ones, and how many of each block are due. The rays of the frame come after it. The list has
// no buffer of its own, because the rays read as many as a browser allows already.

// Probes that a frame measures at most (`PROBES_PER_FRAME`, `gi/grid.rs`).
const MOST_CHOSEN: u32 = 1024u;
// Probes are chosen in blocks, in the order of measuring.
const BLOCK: u32 = 64u;
const MOST_BLOCKS: u32 = 256u;
const LIST_AT: u32 = 1u;
const BLOCKS_AT: u32 = LIST_AT + MOST_CHOSEN;
/// The row of the first ray (`RAYS_AT`, `gi/probes/choose.rs`).
const RAYS_AT: u32 = BLOCKS_AT + MOST_BLOCKS;

/// The probes that this frame measures.
fn chosen_probes() -> u32 {
    return u32(rays[0].x);
}

fn probe_in_slot(slot: u32) -> u32 {
    return u32(rays[LIST_AT + slot].x);
}

/// The row of the first ray of the probe in `slot`.
fn rays_of_slot(slot: u32) -> u32 {
    return RAYS_AT + slot * probe_grids.now.rays;
}

/// The first of the rows for the rays of the probe in `slot` towards glowing bodies, two for each.
fn glows_of_slot(slot: u32) -> u32 {
    return RAYS_AT + probe_grids.now.update_count * probe_grids.now.rays + slot * 2u * GLOW_RAYS;
}

/// Where a probe keeps how often it was measured: in the flags of a state after those of the three
/// sets. The state after the last one holds the block that the next choice begins with.
fn turns_at(index: u32) -> u32 {
    return 3u * probe_grids.old_states + index;
}

/// How often a probe was measured since it began anew, before this frame. A change of the light
/// does not begin it again, so its rays do not take the same directions once more.
fn measurement(index: u32) -> u32 {
    return select(probe_states[turns_at(index)].flags, 0u, begins_anew(probe_states[index], index));
}

/// The turn of the rays of a probe in this measurement. Each probe has turns of its own. With the
/// same one for all, they would be wrong in the same way at the same time, and would hand that
/// on to each other instead of evening it out.
fn turn_of_probe(index: u32) -> mat3x3<f32> {
    return ray_turn(measurement(index) + index * 7919u);
}
