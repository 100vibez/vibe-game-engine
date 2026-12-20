# REQ-RND-024 criterion 4 · M5 lamp timing · 20 December 2026

[Protocol declared before timing](https://github.com/100vibez/vibe-game-engine/issues/482#issuecomment-7880003532).

**In the primary session, the median of the six path means increased by 0.736 ms per frame** on this M5.
Nine of 300 views exceeded 1 ms when compared individually. The result applies to
the path average. It gives no per-view guarantee.

The limit is 1.0 ms per frame for 1,024 point lights reaching six objects each at 1920×1080.
The 4 December observation of 137 and 119 FPS (about 1.1 ms) remains in the historical
rendering table and ADR-0006. At `7e714a48`, the stock `lights-1024` reaches three objects
for 512 lamps and four for 512. The measurements below use a different placement and range.
The two observations do not measure a speedup.

## Replay or check the record

From the repository root, recompute the table and excursions from [raw frame times](frames.csv).
Each column after the zero-based frame number contains nanoseconds from one process,
in execution order. The first digit identifies the pair.

```sh
python3 tools/benchmark/lamp_budget.py analyse devlog/measurements/2026-12-m5-lamps/frames.csv
```

For a new run, reserve a quiet M5 Mac and let it cool after building. Use a new directory.
Keep the power source fixed. Check each JSON file for nominal thermal state and low-power
mode off (`0,false`), battery and load before and after each process. Keep all results.

```sh
cargo test --locked -p vibe-benchmark req_rnd_024_
cargo build --locked --release -p vibe-benchmark
python3 tools/benchmark/lamp_budget.py run target/m5-replay
python3 tools/benchmark/lamp_budget.py analyse target/m5-replay/frames.csv
```

The [driver](../../../tools/benchmark/lamp_budget.py) calls
`target/release/vibe-benchmark lamp-budget 0` or `lamp-budget 1024` with
`WGPU_BACKEND=metal`. This [fixture](../../../tools/benchmark/src/scenes/lamp_budget.rs)
is opt-in and separate from the stock scenes. The original measurements used a temporary
release harness on `7e714a4800ef9f53d08963861cadbad728b6912f` with the benchmark's
measurement loop and saved scene documents. The replay regenerates the same geometry
with deterministic IDs in memory. Both cases share the field IDs.

## Geometry

A is `objects(2_500)` in `tools/benchmark/src/scenes.rs`. Keep the camera, directional sun,
floor at y = −0.5 m and 50 × 50 field at (2u − 50, 0, 2v − 50) for u,v from 0 to 49.
Even columns hold unit cubes and odd columns hold spheres of diameter 1 m.
A contains zero point or spot lights. B adds 1,024 unshadowed point lights with
RGB (1, 0.8, 0.6), intensity 20 cd and range 3.375 m. For i,j from 0 to 31 place them at
`(-46 + 3*i - i%2, 3, -47 + 3*j + j%2)` metres.

Check that removing the last 1,024 entities gives A exactly. These point lights cast no
shadows. For each lamp, check all 2,500 meshes. Count a hit when a vertex is strictly
inside range. Use the eight cube corners and the sphere mesh's 16 rings and 32 segments.
Prove every miss by a minimum distance greater than the range to the
enclosing box of each mesh in the replay test. Reject an ambiguous case. Each lamp reaches exactly the six objects at
horizontal offsets (−2, 0, 2) × (−1, 1) m. The floor is 3.5 m below each lamp.
The smallest clearance from the cutoff was 0.125 m. Reach is geometric, independent of
camera visibility. Both cases drew 9,555 calls and 204,258,530 triangles per 300 frames.

## Primary timing

Apple M5, macOS 27.3 arm64, Rust 1.100.1, Metal, on battery from 80% to 79%.
All 28 before/after samples reported nominal thermal state and low-power mode off.
One-minute load ranged from 1.99 to 2.62. This was one reserved session of about
97 seconds. The result covers deferred rendering with point lights on this path.
Spot lights, forward rendering, other GPUs and other power modes remain unmeasured.

Use a fresh headless process per case with the same settings throughout.
Follow `measure` in `tools/benchmark/src/main.rs`. Exclude loading and 450 still frames.
Move the camera for 300 frames at path fractions i/299, timing the move and draw through
the GPU wait. Exclude the following 20 pass timings. Discard pair 0. Run the other pairs
in the order shown without deliberate pauses. Divide each total by 300,000,000 to obtain
ms per frame. Subtract the median of A from the median of B. Keep all six pairs.

| Pair | Order | A total (ns) | B total (ns) | B − A (ms/frame) |
|---|---|---:|---:|---:|
| 0 | AB | 2430350875 | 2665318747 | 0.783226240 |
| 1 | AB | 2436260948 | 2661820626 | 0.751865593 |
| 2 | BA | 2441713206 | 2664635003 | 0.743072657 |
| 3 | AB | 2443698166 | 2666883673 | 0.743951690 |
| 4 | BA | 2443759545 | 2669285135 | 0.751751967 |
| 5 | AB | 2449993131 | 2662163242 | 0.707233703 |
| 6 | BA | 2439970292 | 2662127508 | 0.740524053 |

Median run means were 8.142352 ms (A) and 8.877997 ms (B), a difference of 0.735645 ms.
The paired differences ranged from 0.707234 to 0.751866 ms and had median 0.743512 ms, mean 0.739733 ms, sample variance
0.00027549 ms² and sample standard deviation 0.016598 ms. Mean differences by order
were 0.734350 ms (AB) and 0.745116 ms (BA).

## Where the path is expensive

At each frame, subtract the median of the six A times from the median of the six B times.
Nine frames exceeded 1 ms (49, 254, 255, 258, 264, 272, 276, 279 and 280).
The peak was **1.153334 ms at 255**. Sliding averages of these differences peaked at
0.983383 ms over 10 frames (271–280) and 0.965224 ms over 30 (251–280).

Pairing first answers a different question. At each frame take the median of the six
within-pair differences. Five frames exceeded 1 ms, with a peak of **1.138792 ms at 272**.
Neither view statistic is the declared path metric.

## Primary pass diagnostics

These are medians of the six separate pass measurements per case, in milliseconds.
The renderer measures passes individually after timing the path. Their differences
do not add up to the frame cost. Differences use unrounded inputs.

| Pass | A | B | B − A |
|---|---:|---:|---:|
| shadows | 1.28028 | 1.27594 | -0.00434 |
| local_shadows | 0.02277 | 0.02255 | -0.00022 |
| indirect_light | 1.51179 | 1.73463 | 0.22283 |
| air_volume | 0.22724 | 0.23055 | 0.00331 |
| gbuffer | 0.66075 | 0.66586 | 0.00511 |
| motion_vectors | 0.28259 | 0.28553 | 0.00294 |
| hiz_generate | 0.67518 | 0.6804 | 0.00522 |
| ssao | 0.85769 | 0.85893 | 0.00124 |
| skybox | 0.24857 | 0.24997 | 0.0014 |
| opaque | 2.09742 | 2.42172 | 0.3243 |
| ssr | 1.23205 | 1.24177 | 0.00972 |
| transparent | 0.02383 | 0.02391 | 8e-05 |
| taa | 1.49484 | 1.49895 | 0.00411 |
| exposure | 0.24431 | 0.2454 | 0.00108 |
| bloom | 0.48236 | 0.48234 | -3e-05 |
| tonemap | 0.29127 | 0.29468 | 0.00341 |

## Secondary replay under load

The opt-in command ran the same schedule on the same M5 after the build, with desktop
activity. The one-minute load had reached 19.44 during cooldown and ranged from 2.50
to 3.40 during replay. Battery fell from 73% to 71%. Thermal state remained nominal
and low-power mode stayed off. Draw and triangle counts matched the primary session.
Use this run to check functionality and sensitivity to conditions. Keep it separate
from the declared primary result. The harness and IDs also changed, so the effect of
load alone cannot be isolated.

```sh
python3 tools/benchmark/lamp_budget.py analyse devlog/measurements/2026-12-m5-lamps/secondary.csv
```

The median path means were 8.835206 and 9.483088 ms, a difference of **0.647882 ms**.
The A mean drifted from 8.304 ms in pair 1 to 9.077 ms in pair 2. The six differences
were 0.811369, 0.115476, 0.840907, **1.054014**, 0.595034 and 0.687207 ms.
Pair 4 exceeded the limit. The paired median was 0.749288 ms and the sample standard
deviation was 0.319029 ms, about 19 times the primary deviation.

Subtracting per-view medians gave 95 of 300 views over 1 ms, peaking at 2.180521 ms
at frame 144. The largest 10-frame mean was 1.562448 ms (281–290). Taking the median
of paired differences instead gave 63 views over 1 ms, peaking at 1.918104 ms at 287.
A quiet replay with the opt-in command remains unverified.

## Evidence integrity

[Condition samples](conditions.csv) cover both sessions before and after each run.
The SHA-256 values below identify the committed timing data and the original local
evidence manifests. The manifests include the separate raw reports and checks.

| Evidence | SHA-256 |
|---|---|
| [Primary](frames.csv) | `5e6a7e26d1868f501ff32c9e09cae0b8af1e68dab912d0c365d85b660a957db1` |
| [Secondary](secondary.csv) | `533af7e7179da85e651e9537a48eb40520d90fb580f3d09fd44635085ece2999` |
| Primary SHA256SUMS | `f916b72667d4a453a54ed7beabf7a1e1b773f7018c78cd0643f03950b996c0f5` |
| Secondary secondary.sha256 | `237cf411c716f530f9b6e7ba84989366a8a164ecfbec90ce19b4d848aefa86cc` |
