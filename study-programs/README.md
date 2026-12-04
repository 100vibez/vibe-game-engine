# Programs of the study on rays and indirect light

These programs made the measurements of `devlog/research/study-rays-and-indirect-light.md` (issue #178). They are not part of the engine and are not meant to be merged: they are written quickly, and they use an experimental feature of `wgpu`.

Each folder is its own crate. Run them from their folder, with a target directory outside of the repository:

```bash
cd study-programs/rtfacts  && cargo run --release -- <Sponza.gltf>
cd study-programs/rtprobe  && cargo run --release -- <Sponza.gltf> -7.84 1.8 -0.75
cd study-programs/swprobe  && cargo run --release -- <Sponza.gltf>
cd study-programs/rtstudy  && cargo run --release -- sponza-time <out folder> <Sponza.gltf>
```

| Program | What it answers |
|---|---|
| `rtfacts` | Do ray queries work on this device: structures that are built without waiting, and hits that the shader rejects |
| `rtprobe` | How fast are ray queries: first hit, shadow, one bounce, at 1920×1080. Checks 1,500 pixels against the CPU |
| `swprobe` | The same rays through the software tree of the engine |
| `rtstudy` | Ways to gather indirect light and denoisers, against many paths for each pixel. Tasks: `sponza-time`, `sponza-still`, `sponza-move`, `sponza-light`, `sponza-bias`, and the same with `room` (which needs no file) |

`<Sponza.gltf>` is the glTF file of the base scene of Intel Sponza.
