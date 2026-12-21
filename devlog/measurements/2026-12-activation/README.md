# Suspending half the lamps

[REQ-CORE-028](../../../docs/requirements/core/REQ-CORE-028.md), criterion 4.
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

**GPU timing remains open.** Each of the seven passes on Metal returned
zero nanoseconds for every timestamp interval (median and both endpoints
zero). These invalid intervals remain in the raw rows. They give no evidence
of GPU cost. Repeat on the RTX with usable timestamps before verification.
Keep the M5 files and generate the new CSVs in a separate directory.

## Reproduce

From the repository root, export the revision containing this record to an
empty directory. Apply the counters only in that copy. The test makes no
window and reads no pictures back.

```sh
out=$(mktemp -d)
git archive HEAD | tar -xf - -C "$out"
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
