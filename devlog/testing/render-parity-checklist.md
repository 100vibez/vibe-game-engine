# Render Graph Parity Checklist

Baseline capture checklist for the render graph overhaul.

## Capture Workflow

1. Run the example with capture enabled:
   - `VIBE_RENDER_CAPTURE_PATH=devlog/testing/parity/<example>.png`
   - Optional: `VIBE_RENDER_CAPTURE_FRAME=0` (default)
2. Verify the output visually or compare hashes.
3. Update the status in the table below.

Note: Capture requires a working windowing environment. The current CLI
environment cannot open a window, so capture runs are blocked here.

## Example Baselines

| Example | Command | Baseline | Status |
| --- | --- | --- | --- |
| simple-scene | `cargo run -p simple-scene` | `devlog/testing/parity/simple-scene.png` | Blocked (no windowing) |
| post-processing-demo | `cargo run -p post-processing-demo` | `devlog/testing/parity/post-processing-demo.png` | Pending |
| ssr-demo | `cargo run -p ssr-demo` | `devlog/testing/parity/ssr-demo.png` | Pending |
| taa-demo | `cargo run -p taa-demo` | `devlog/testing/parity/taa-demo.png` | Pending |
| lighting-demo | `cargo run -p lighting-demo` | `devlog/testing/parity/lighting-demo.png` | Pending |
| ibl-demo | `cargo run -p ibl-demo` | `devlog/testing/parity/ibl-demo.png` | Pending |
| physics-demo | `cargo run -p physics-demo` | `devlog/testing/parity/physics-demo.png` | Pending |
| game-from-scene | `cargo run -p game-from-scene` | `devlog/testing/parity/game-from-scene.png` | Pending |
| material-showcase | `cargo run -p material-showcase` | `devlog/testing/parity/material-showcase.png` | Pending |
| stress-test | `cargo run -p stress-test` | `devlog/testing/parity/stress-test.png` | Pending |
| skybox-demo | `cargo run -p skybox-demo` | `devlog/testing/parity/skybox-demo.png` | Pending |
| normal-mapping-demo | `cargo run -p normal-mapping-demo` | `devlog/testing/parity/normal-mapping-demo.png` | Pending |
| emissive-demo | `cargo run -p emissive-demo` | `devlog/testing/parity/emissive-demo.png` | Pending |
| multi-light-demo | `cargo run -p multi-light-demo` | `devlog/testing/parity/multi-light-demo.png` | Pending |
| scene-test | `cargo run -p scene-test` | `devlog/testing/parity/scene-test.png` | Pending |
| all-features-demo | `cargo run -p all-features-demo` | `devlog/testing/parity/all-features-demo.png` | Pending |
| shadow-demo | `cargo run -p shadow-demo` | `devlog/testing/parity/shadow-demo.png` | Pending |
| fog-demo | `cargo run -p fog-demo` | `devlog/testing/parity/fog-demo.png` | Pending |
| contact-shadows-demo | `cargo run -p contact-shadows-demo` | `devlog/testing/parity/contact-shadows-demo.png` | Pending |
| csm-demo | `cargo run -p csm-demo` | `devlog/testing/parity/csm-demo.png` | Pending |
