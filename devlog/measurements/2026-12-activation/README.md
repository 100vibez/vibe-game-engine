# Suspending half the lamps

[REQ-CORE-028](../../../docs/requirements/core/REQ-CORE-028.md), criterion 4.

## Apple M5

21 December 2026, Apple M5, Metal, system driver, rustc 1.100.1, release.
Base `18e2a5c60d55cfa0b93954a816b50e514e7d6209`, staged export tree
`7b434a9f39bb4a7b43ba0b810c2593b047c65801` before adding the result files.
The fixture and counters below were applied to that tree.

Each row covers 900 steady frames. Counts were constant within a case.
The last column is CPU collection in microseconds, median [minimum, maximum].

| Case | Visits | Lamp uploads | Cluster entries | Shadow candidates | Layers | Draws | CPU collection |
|---|---:|---:|---:|---:|---:|---:|---|
| all | 1,024 | 0 | 15,772 | 1,024 | 24 | 24 | 19.541 [18.458, 32.667] |
| half | 512 | 0 | 7,886 | 512 | 24 | 24 | 14.167 [13.459, 30.792] |
| only | 512 | 0 | 7,886 | 512 | 24 | 24 | 12.125 [11.250, 23.750] |

The two 512-light cases had identical packed records, shading lists,
shadow candidates and draws per layer. Moving the suspended lamp left
them unchanged in each repetition. Both sets filled the shadow budget.
The CPU medians differ by 2.042 µs. Equal work counts do not guarantee
equal wall time.

Metal returned zero nanoseconds for every timestamp interval in all seven
passes. The raw rows retain these invalid times. Use the RTX run below for
GPU timings.

## RTX 2080 SUPER

21 December 2026, NVIDIA GeForce RTX 2080 SUPER, Vulkan, NVIDIA 615.78.08,
Linux, rustc 1.100.1, release. The run used an export of
`9129007aebfe5ecc6227dfca039bbdc76fac8607` with the same fixture and counters.

All 2,700 [frame counts](rtx-2080-super/frames.csv) match the M5 rows.
The [per-lamp records](rtx-2080-super/lamps.csv) are byte-identical to
[the M5 records](lamps.csv). In each of the three orders, moving an inactive
lamp left the active shadow maps unchanged. The two 512-light cases had the
same active lights and work counts throughout. No inactive lamp entered the
lists. The all-on control visited all 1,024 lamps. These checks meet criterion 4.

Each cell gives the median [minimum, maximum] in microseconds across 900
steady frames. The first row measures CPU collection. The other rows use
GPU timestamps for each pass.

| Stage | All | Half | Only |
|---|---:|---:|---:|
| CPU collection | 67.585 [49.035, 81.891] | 53.766 [37.824, 496.340] | 43.542 [41.912, 54.658] |
| `local_shadows` | 49.696 [45.056, 71.296] | 49.696 [45.056, 75.776] | 50.016 [45.280, 69.984] |
| `air_volume` | 28.672 [27.232, 45.664] | 28.672 [27.200, 47.104] | 28.672 [27.232, 44.192] |
| `gbuffer` | 69.792 [59.680, 81.920] | 69.632 [61.856, 78.432] | 69.632 [68.160, 79.872] |
| `skybox` | 23.136 [22.528, 32.768] | 23.008 [22.528, 30.432] | 23.040 [22.528, 30.784] |
| `opaque` | 1153.888 [1122.464, 1241.920] | 622.736 [606.208, 678.112] | 622.880 [604.416, 661.408] |
| `transparent` | 0.848 [0.000, 2.048] | 0.832 [0.000, 8.128] | 0.768 [0.000, 8.192] |
| `tonemap` | 30.720 [29.248, 42.336] | 30.688 [28.960, 44.896] | 30.720 [29.152, 49.696] |

The opaque pass took about 1.85 times as long with all lights on as with
half on. The two 512-light medians differed by 0.144 µs. Both filled all
24 shadow layers. The transparent pass recorded zero in 58, 81 and 67
frames respectively. Those samples are included and do not establish zero cost.

CPU collection took 10.224 µs longer at the median with the other half
suspended than with those lamps absent. The largest reading, 496.340 µs,
occurred once (order 0, frame 242). The counters establish which lights
contributed work. They do not explain this timing difference.

## Reproduce

From the repository root, export the revision to test to an
empty directory. Apply the counters only in that copy. The test makes no
window and reads no pictures back.

```sh
out=$(mktemp -d)
git archive 9129007aebfe5ecc6227dfca039bbdc76fac8607 | tar -xf - -C "$out"
cd "$out"
d=devlog/measurements/2026-12-activation
git apply "$d/counters.patch"
cp "$d/lamp_work.rs" crates/vibe-engine/src/render/lamp_work.rs
CARGO_INCREMENTAL=0 cargo test --locked --release -j4 -p vibe-engine --lib \
  render::lamp_work::req_core_028_lamp_work -- --exact --ignored --nocapture >lamp.log
python3 "$d/report.py" lamp.log
```

The test puts 32 × 16 pairs of point and spot lights in front of one wall.
The camera looks down −Z from the origin. Each pair is at z = −11, with
centres 0.46 m apart. The receiver is a scaled cube centred at z = −12.
Each light reaches 1.4 m and asks for a shadow. The spots face the wall.
A fixed sun is present. Use 1920 × 1080 with the default settings except
for local shadows at Low. Each case creates its own renderer.

* **all** has all 512 pairs.
* **half** turns off every odd pair before the first frame.
* **only** never spawns the odd pairs.

Run all–half–only, half–only–all and only–all–half. Discard 120 warmup
frames, including the initial switch. Record 300 consecutive frames each
time. Move a suspended point light to the camera after each half run and
check the next frame separately. No capture, power or display changes.

## How to read the files

[frames.csv](frames.csv) records the first visit to each local lamp during
extraction, records uploaded on a changed lamp buffer, total memberships
in the cluster lists supplied to shading, shadow candidates before assignment
(including rejections), allocated layers and counted draws across those layers.
The read column times scene extraction including the visit counter. Times
are nanoseconds. The last columns pair CPU recording with the time of each
pass. The report joins delayed GPU timestamps by frame number when supported.
On a device without timestamps the serial columns include recording, submit
and waiting for the GPU after each pass. These are elapsed times, with overhead.

[lamps.csv](lamps.csv) stores the two distinct sets of per-lamp counts once.
Lamp 2i is the point and 2i+1 the spot at grid position i. Each listed lamp
has one visit, one candidacy and zero steady uploads. Zero in first_plus_one
means a rejected shadow candidate. The remaining fields give cluster list
entries, layer count and draw calls. The half rows apply unchanged to only.
The test checks the actual entity set, every packed byte, every list index,
the ordered candidates and draws per layer against the first frame of the
same set on every measured frame. Thus an off lamp cannot be substituted
for a lamp that should be on. These are the lists the shader receives, not
counts of fragments that ultimately use a light.
