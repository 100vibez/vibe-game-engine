# REQ-RND-027: Rays are cast through one interface, by the hardware where it is there

| Field | Value |
|---|---|
| ID | REQ-RND-027 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Issue #178; `devlog/research/study-rays-and-indirect-light.md`; `docs/decisions/ADR-0009-rays-and-indirect-light.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The renderer SHALL find what a ray hits through one interface, which uses the ray queries of the device where they work, and compute shaders everywhere else, with the same answers.

## Rationale

Indirect light, reflections and the shadows of many lights all need rays. On an Apple M5 the hardware casts them 4.5 to 5.5 times as fast as our compute shaders, and can move objects. It is experimental in `wgpu` and missing on the web, so nothing may depend on it.

## Acceptance criteria

Answers:

1. For a fixed set of rays in Sponza, each back end finds the same nearest hit as a search over all triangles on the CPU, for at least 99.9% of the rays.
2. A ray passes through the holes of a material that is cut out.
3. With ray queries, an object that moved is hit at its new place in the same frame.

Choice:

4. Ray queries are used only when the device reports them and a check at the start finds a known triangle. Otherwise the compute shaders are used, and the log says why.
5. A setting forces either back end. Forcing ray queries on a device without them is an error that names the reason.
6. Only one module names the types of `wgpu` for ray tracing, and it holds the only `unsafe` for them.

Time, at 1920×1080 in Sponza with ray queries (RTX 2080 Super limits proposed in ADR-0170):

7. One ray in a random direction from each pixel takes at most 4 ms on the Apple M5 and, proposed, at most 3.5 ms on the RTX 2080 Super.
8. The structures of the scene are built in at most 0.2 s on the M5 and, proposed, at most 0.1 s on the RTX 2080 Super.
9. Moving the 115 objects of the measured scene costs at most 1 ms in a frame on the M5 and, proposed, at most 0.5 ms on the RTX 2080 Super.

Base level:

10. The back end of compute shaders stays within the limits of the base level, and is not slower than the rays of the probes are today.

## Verification

Measured with the study programs on an Apple M5 before building the engine interface:

| Criterion | Measured |
|---|---|
| 1 | Ray queries: 0 of 1,500 rays differ |
| 2 | Hits that the shader rejects are not hits: correct in a test of four cases |
| 4 | The fault of Metal makes all rays miss when structures are built in two submissions (0 of 20 runs right). A check at the start would see it |
| 7 | 3.9 ms |
| 8 | 0.11 to 0.17 s |
| 9 | 0.5 ms for the list of 115 objects |

The other criteria get tests with the code. The RTX proposals use the [measurements for issue #184](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/measurements/2026-12-rtx-2080-super-rays/README.md): 3.09 ms, 49–54 ms and 0.25 ms for rebuilding the instance list. The standalone foundation in ADR-0170 has synthetic verification; the full Sponza, raster integration, M5 and base probe measurements follow in later PRs.

## Notes

Skinned meshes are left out: `wgpu` 31 does not yet support incremental acceleration structure updates in this interface, so each would be built again in every frame.
