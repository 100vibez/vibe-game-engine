# ADR-0097: A surface takes its indirect light from all eight probes of its cell, weighted as in DDGI

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#834) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-063, REQ-RND-020. Issue #832, found in #763 (pull request #830) |

## Context

Checked on `develop` at 88f4228d:

- The probes lie in a grid at whole multiples of the spacing (`ProbeGrid::for_scene`, `gi/grid.rs`): one layer always lies at height 0, where most floors are. A probe that sees more than a quarter of its rays end on the back of a surface counts as inside and is moved out through that surface, at most 0.45 of the spacing; when that is not enough, it is not used (`update_state` in `probe_update.wgsl`). A probe in the top of a floor slab 1 m thick with probes 2.18 m apart is not used.
- `light_from_probes` (`probes.wgsl`) read four of the eight probes around a place: the corners of the one of the six tetrahedra of the cell that holds the place. Each was weighted by its barycentric part, by whether it lies in front of the surface, and by the Chebyshev test of its depths; then small weights were made smaller, and the sum was divided by the sum of the weights. The part of the tetrahedron was taken in before small weights were made smaller.
- [ADR-0006](ADR-0006-light-and-frame.md), section 3, says that surfaces take their indirect light from the eight probes around them.

In the room of the demo (#827), the floor along the foot of the wall with the window showed a sharp line of sky light. A view of the weights showed why: along the foot of the wall, every probe of the tetrahedron that was in use failed the Chebyshev test. One was in the floor and not used; the others stood on the street side of the wall, saw the sky, and did not see the floor. Divided by their sum, their tiny weights became a whole one, and the floor got the light of the sky outside. The probe of the same cell that stands in the room above the floor was not one of the four. The line ended where the cell ended, a fixed distance from the wall, so its edge was sharp. The same happened in the brightness of the mirrored sky, which is read from the same probes.

## Research

Sources read:

- Majercik, Guertin, Nowrouzezahrai, McGuire 2019, "Dynamic Diffuse Global Illumination with Ray-Traced Irradiance Fields", JCGT 8(2), section 5.2 and figures 6 and 7: the shading point reads "each probe in the eight-probe cage". Each probe is weighted by a soft backface test, by a weighting that reduces very low weights (light leaks), by the Chebyshev test of variance shadow maps against its mean depth and the square of it, with the point offset along the normal and towards the viewer; "we then perform a standard trilinear interpolation" with those weights. Each term is bound away from zero so that the normalisation stays defined. Figure 7 shows each term removing a part of the leaks of a closed room.
- Majercik, Marrs, Spjut, McGuire 2021, "Scaling Probe-Based Real-Time Dynamic Global Illumination for Production", JCGT 10(2): probes inside geometry are moved out (relocation) or switched off (classification, by the share of rays that hit back faces). The engine has both. Neither helps here: the probe in the floor cannot be moved out within its cell, and switching it off is right.
- The usual remedies for the leak at an inner corner: a larger offset along the normal, which moves the point away from the floor but not to the other side of the wall; probes switched off by their share of back faces, which is what took the probe in the floor out; and walls at least as thick as the spacing, which is the limit `docs/rendering/ibl.md` names and which the demo's slab is not.

## Options considered

1. **All eight probes of the cell, as DDGI.** The probe above the floor on the room's side is always one of them; it sees the place, and a probe that sees the place outweighs every one that does not. Twice the reads of probes per pixel.
2. **Four probes, and the other four when none of them sees the place.** Cheaper where the four suffice, and the same picture as option 1 only where it falls back: elsewhere it keeps the edges of the tetrahedra (the floor of the demo showed them as straight steps of brightness). A branch that differs between neighbouring pixels.
3. **A larger offset of the point.** It moves the point into the room, but the probes behind the wall still do not see it: the line only gets narrower, and the shadows of indirect light move away from what casts them. It makes the visibility less exact to hide a defect of the weights.
4. **A grid shifted by half a cell in height**, so that no layer lies in a floor at height 0. Any other floor height brings the same case back.
5. **Light from the sky where no probe sees the place.** Wrong in the other direction: a closed room would then be lit wherever the weights fail.

## Decision

Option 1, with the order of DDGI:

- `light_from_probes` reads the eight probes of the cell. `probe_visibility` gives each one its weight from the backface test and the Chebyshev test, bound to at least 10⁻⁶, and makes weights below 0.2 smaller (by their cube over 0.04).
- Then the trilinear weight of the corner multiplies it, bound to at least 0.001 on each axis. Closeness no longer enters the step that makes small weights smaller, so a close probe that does not see the place cannot outweigh a farther one that does.
- The offset of the point (0.2 of the normal and 0.8 towards the viewer, times 0.225 of the spacing), the backface test, the Chebyshev test, the probes' relocation and classification are unchanged.
- For speed, a probe that is not used gets the weight 0 in place of a branch around it, so that the reads of the eight probes can wait for memory together; and the cell of each corner is wrapped into the grid from the first corner, in place of two integer divisions on each axis for each probe. Both give the same result. On an Apple M5 at 2560 × 1440 in the demo's room, a first version of the eight probes with the branch and the divisions cost 2.0 ms more than the four; this one costs 0.85 ms more.

## Consequences

- The line along the foot of the wall is gone in the demo's room, with the sky on, the floor slab 1 m thick and the probes 2.18 m apart. The straight steps of brightness that the edges of the tetrahedra drew across the floor are gone too: the light of the probes is continuous over the cell.
- Each lit pixel reads eight probes in place of four: eight states, eight depths and eight or sixteen lights. Measured on an Apple M5 at 2560 × 1440, whole frames by the clock, with two renderers of the same scene drawing frame by frame in turn, one with four probes and one with eight, at rest; the median of 600 frames each, eight rounds:

  | Scene | Four probes | Eight probes | Difference |
  |---|---|---|---|
  | The demo's room (#827), its settings, the view of issue #832 | 17.9 to 19.2 ms | 18.7 to 20.0 ms | 0.82 to 0.87 ms (median 0.85) |
  | Intel Sponza, the viewer's settings, a still camera | 20.0 to 22.1 ms | 20.7 to 22.9 ms | 0.75 to 0.82 ms (median 0.76) |

  One round of the room, in which every frame took twice as long from other work on the machine, measured 1.32 ms and is left out of the ranges, not of the median.

- Against the path tracer (`vibe-reference -- sponza-full`), Intel Sponza with sun, sky and light that bounces: brightness 108.2 % of the reference (106.8 % with four probes), mean difference 18.2 % (18.6 %), FLIP 0.281 (0.288). REQ-RND-020 allows 10 % in brightness.
- The rays of the probes read the probes too, for the light that bounces more than once; that costs only while probes are measured, not when they rest.
- Where none of the eight probes sees a place, the light of those that do not see it still comes through, as in DDGI. A wall or floor that is much thinner than the spacing and has no probe of its cell on its inside still lets light through, as `docs/rendering/ibl.md` says.
