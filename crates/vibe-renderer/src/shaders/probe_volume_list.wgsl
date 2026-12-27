// The volumes of probes, read from their buffer where they are asked for. Joined with
// probe_tables.wgsl.

/// Volume number `v`: those of the probes being measured, then those of the copy (ADR-0140).
fn volume_at(v: u32) -> ProbeVolume {
    return probe_tables.volumes[v];
}
