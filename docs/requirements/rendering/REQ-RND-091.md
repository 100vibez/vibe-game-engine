# REQ-RND-091: Sized lamps cast shadows from geometry close to the source

| Field | Value |
|---|---|
| ID | REQ-RND-091 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1274 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The shadow maps of a point or spot lamp with a positive emitting radius SHALL adapt their near plane to the radius, range, field of view and map resolution so that small sources can cast shadows from nearby geometry while retaining depth precision at the far plane.

## Rationale

A small ember in a holder can be only millimetres from opaque geometry. A fixed five-centimetre near plane clips this geometry, letting light leak through it. A smaller near plane can capture the geometry, but must preserve enough depth precision at long ranges and avoid shadowing a bulb that occupies the emitting sphere.

## Acceptance criteria

1. A point or spot lamp of radius 0.25 mm, range 6 m, with 1024-pixel maps casts shadows from blockers 1, 3, 10 and 30 mm from its centre. A 0.75 mm aperture 30 mm away projects light onto a receiver, with the surrounding material in shadow.
2. A coarse or fine opaque spherical bulb centred on a point or spot lamp of radius 20 mm, with that same radius, leaves the floor's picture equal to that with no bulb. Also check a matching 25 mm bulb at (1000, 0.5, -1000) m, including the shadow map face pointing sideways at the receiver. A lamp of zero radius retains its former projection bit for bit. A bulb of radius 30 mm keeps the same floor picture.
3. For sized lamps, the near plane is at least the minimum of 5 cm and the emitting radius plus the greater of 0.1% of the radius and four single-precision steps of the largest absolute world coordinate of the lamp, subject to a valid projection. With forward-Z 32-bit floating-point depth, the far-plane depth step is bounded by half the width of one texel at the far plane for supported map sizes and fields of view. A lamp of range 115 m still casts a distant shadow, and an unoccluded floor lit at a grazing angle does not shadow itself.
4. Per-lamp shadow exclusions continue to work and layer assignment continues to select the same lights.

## Verification

The `req_rnd_091_*` tests in `crates/vibe-renderer/src/local_shadows.rs` check the projection, near-plane clipping, and far-plane depth precision at 512, 1024 and 2048 pixels. The picture tests in `crates/vibe-engine/tests/render_features/sized_lamp_maps.rs` render with ordinary shadow maps and compare lit and shadowed pixels and floor pictures. Existing tests for REQ-RND-090 and local shadow layer selection cover criterion 4.

## Notes

The point lamp uses six slightly widened cube faces. The near plane clips in each face's axial depth, so geometry at a radial distance between the emitting radius and approximately sqrt(3) times the near distance towards a cube corner can still be missed. The precision bound may require a larger near distance at long ranges. Bulbs larger than the five-centimetre cap may need an explicit exclusion (REQ-RND-090).
