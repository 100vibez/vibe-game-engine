// The volumes of probes and the probes at surfaces, for the version of `light_from_probes` that reads them
// (`probes_volumes.wgsl`, ADR-0119).

@group(6) @binding(15) var<storage, read> probe_tables: ProbeTables;
