# Vibe Game Engine — Full Review (2026-12-02)

> Historical review of `ae09342`. Use the [subsystem map](../architecture/README.md) to check each finding against the revision under review.

Scope: whole repository at `develop` @ `ae09342` — 10 crates, 20 examples, ~114k lines of Rust, ~5.5k lines of WGSL, all documentation.

Status since this review: the build failure (glyphon pin, `Cargo.lock`), the clippy failures in CI and the Nightly Quality workflow were fixed in PRs #3, #4 and #5. Other findings describe `ae09342`. Their status may have changed since this review.

Method: every crate was read in full by a dedicated reviewer (core runtime, renderer architecture, renderer effects/shaders, assets, UI, editor, docs). The headline findings of each were then re-checked against the source by hand. `cargo fmt`, `clippy`, `test` and `doc` were run on the current stable toolchain (1.100.1). Nothing was rendered: no example or editor was launched, so visual consequences are derived from the code and marked as such where it matters. Items marked *suspected* were not fully confirmed.

Paths are relative to the repo root. `R/` = `crates/vibe-renderer/src/`, `EN/` = `crates/vibe-engine/src/`, `ED/` = `crates/vibe-editor/src/`, `UI/` = `crates/vibe-ui/src/`, `A/` = `crates/vibe-assets/src/`.

---

## 1. Verdict

The project is a broad, well-commented prototype whose documentation describes a much more finished engine than the code implements.

- **It does not build today.** A fresh checkout fails in `vibe-ui`, which takes the editor, the umbrella crate and all 20 examples with it (section 2).
- **The runtime renders only primitives.** Cube, sphere and plane are drawable; glTF meshes are not (`EN/render/state.rs:285`). Textures are bound but never sampled. Camera rotation and parent transforms are ignored by the renderer.
- **Most post-processing has no effect on the image.** The tonemap shader is a passthrough, bloom and SSAO are computed and discarded, fog is never uploaded, SSR's hit test is inverted, and TAA accumulates about 5%.
- **The "GPU-driven" renderer is dead code.** About 8–9k lines (GPU scene, GPU culling, indirect PBR, legacy post-process chain) have no caller, hidden by crate-wide `#![allow(dead_code)]`.
- **The editor does not edit the engine.** It edits a JSON document, draws every entity as a flat cube with its own renderer, and "play mode" is a snapshot/restore flag. Meshes and materials it writes do not match the runtime's schema.
- **Physics, audio and the asset pack system are not integrated.** `PhysicsPlugin` registers no systems, `vibe-audio` is a 34-line stub, and the pack/index/store stack has no caller outside its own crate.
- **The foundations are sound.** Crate split, ECS choice, uniform layout discipline, the render-graph skeleton, the BRDF core, the scene document model and the command/undo skeleton are all good starting points. There is one `unsafe` block in the whole workspace and very little panicking code.

The single most valuable change in direction: stop adding features and make one vertical slice true end to end — load a glTF, see it in the editor through the engine renderer, press play, have physics move it, save, reload.

---

## 2. Build and test status

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --workspace --all-targets` | **fails**: `vibe-ui` does not compile (9 errors) |
| `cargo test --workspace` | **fails** for the same reason |
| `cargo doc --workspace --no-deps` | **fails** for the same reason |
| clippy on the 8 crates not depending on `vibe-ui` | passes, with warnings that CI's `-D warnings` would reject (unused dependencies, `sort_by_key`, `assert!` on emptiness) |
| tests on those 8 crates | 786 unit/integration tests pass, 62 doctests pass, 146 doctests `ignore`d (140 in `vibe-renderer`) |

**Why the build is broken.** `glyphon` is pinned to `branch = "main"` (`Cargo.toml:68`) and `Cargo.lock` is gitignored (`.gitignore:7`). glyphon's main branch now targets wgpu 30 and a newer cosmic-text API, while the workspace is on wgpu 28. The errors are all in `UI/render/text.rs` (`expected wgpu::api::device::Device, found wgpu::Device`, plus two changed `Buffer` method signatures). Fix: pin glyphon to a `rev` or a released version that matches wgpu 28, and commit `Cargo.lock` — the workspace ships binaries.

Note: my build run generated a local `Cargo.lock` and `target/`; both are gitignored and nothing in the repository was modified apart from this report file.

**Tests never run for**: `vibe-ui` (169 compiled tests), `vibe-editor` (274), `vibe-engine` (14) — they could not be built.

---

## 3. What is actually implemented

| Crate | Lines | Real status |
|---|---|---|
| `vibe-core` | 1.7k | Real but minimal: `World` + one `Schedule` + render callback, winit 0.30 loop, `Time`, transforms with full-tree propagation. No fixed timestep, stages, startup schedule or events, despite the docs. |
| `vibe-input` | 1.5k | Keyboard, mouse, touch are real. No gamepad code. 69 keys mapped; every unmapped key becomes `Escape`. |
| `vibe-audio` | 34 | Stub: one unit struct. `rodio` declared and unused. |
| `vibe-physics` | 2.0k | Rapier 3D wrapper with working creation/step/read-back systems, but the plugin registers none of them. Collision events are never emitted. The 2D path has never been compiled. |
| `vibe-scene` | 1.9k | JSON `SceneDocument` is real. Spawning is one-way and hard-coded to 7 renderer components. `ComponentRegistry` exists and is used by nothing. No world→scene save, no format version. |
| `vibe-assets` | 11k | Pack/index/store/packer/registry/vmeta/guid/uri are implemented and tested in isolation; only the registry, GUIDs and the project descriptor are used (by the editor). The engine uses only `TextureLoader`. No importer, cooker, async loading, hot reload or typed refcounted handles. |
| `vibe-renderer` | 42k + 5.4k WGSL | Render graph is the single live frame path. Forward PBR, CSM, IBL, SSR, TAA, FXAA, skybox are wired; many are incorrect (section 5). GPU-driven stack is dead. |
| `vibe-ui` | 17k | Retained-mode widget tree on taffy + glyphon (the README and CLAUDE.md call it immediate-mode). Core routing, clipping and text measurement have serious gaps. |
| `vibe-engine` | 3.0k | Real glue: `Game` builder, extraction, `RenderState`. |
| `vibe-editor` | 26k | UI shell over `SceneDocument` with its own cube renderer. Not connected to the ECS, the engine renderer or physics. |
| `integration-tests` | 355 | 7 tests, all against `vibe-assets`. |

**No WebAssembly support exists anywhere**: zero `cfg(target_arch = "wasm32")` in source, blocking `pollster`/`std::fs`/`Instant` throughout, 7–8 bind groups in the PBR pipeline (WebGPU default limit is 4), and shaders that violate WGSL derivative-uniformity rules that browsers enforce.

---

## 4. Architecture: how a frame actually works

1. `App::run` creates a winit loop in `ControlFlow::Poll` (`crates/vibe-core/src/app.rs:192`).
2. Window events write straight into the `Keyboard`/`Mouse`/`Touches` resources.
3. On `RedrawRequested`: update `Time` with wall-clock delta → run the single schedule → call the render callback → clear per-frame input state → request another redraw.
4. The render callback (`EN/render/setup.rs`) clones every `(Transform, Mesh, Material)` out of the world, creates fresh GPU uniform buffers (five global ones plus one per entity), builds a `Vec<DrawCall>`, copies everything into an `Arc<Mutex<PassResources>>` blackboard, and executes the compiled render graph with one encoder and one submit.
5. Pass order as declared (`R/pipeline_builder.rs:261-751`): shadows → gbuffer/depth prepass → motion vectors → HiZ → skybox → opaque → transparent → SSAO → SSR → bloom → AA → debug passes → tonemap.

There is no render world, no visibility or culling stage, no batching or instancing, and no persistent GPU-side scene.

**Crate layering problems**

- `vibe-core` depends on `vibe-input` and `winit`, so the ECS/transform/time crate cannot be used headless.
- `vibe-scene` depends on `vibe-renderer` (and therefore wgpu) only to name component types.
- `vibe-renderer` depends on `vibe-core` for `Plugin`, but its `RenderPlugin` does nothing useful; real rendering is wired in `vibe-engine`.
- `vibe-ui` declares `vibe-renderer` and `vibe-input` and uses neither.
- `vibe-editor` does not depend on `vibe-engine`, `vibe-physics` or the ECS library.

---

## 5. Findings by area

Severity: **C** critical (wrong output, data loss, or feature non-functional), **H** high, **M** medium. Only the most important are listed; lower-severity items are summarised at the end of each area.

### 5.1 Core runtime, input, physics, scene

| # | Sev | Finding | Where | Fix |
|---|---|---|---|---|
| 1 | C | Camera rotation is ignored; every camera looks at the world origin | `EN/render/extraction.rs:185` | Build the view matrix from the inverse of `GlobalTransform` |
| 2 | C | Renderer uses local `Transform`, so parenting has no visual effect; `GlobalTransform` is computed every frame and read by nothing | `EN/render/extraction.rs:232` | Extract `GlobalTransform`; schedule propagation after gameplay/physics |
| 3 | C | `PhysicsPlugin` registers no systems; scene-authored `RigidBody`/`Collider` are dropped at spawn; the scene builder's physics schema differs from `vibe_physics` | `crates/vibe-physics/src/plugin.rs:42`, `crates/vibe-scene/src/spawner.rs:242` | Register a chained system set; spawn through `ComponentRegistry` |
| 4 | C | `ExternalForce` compounds every frame (rapier's `add_force` accumulates) and keeps bodies awake | `crates/vibe-physics/src/systems.rs:306` | `reset_forces` before adding; wake only when non-zero |
| 5 | C | A failed scene load retries every frame; a scene with one dangling parent spawns all entities again every frame | `EN/game.rs:188-249`, `spawner.rs:102` | Validate before spawning; add a real startup schedule |
| 6 | H | No fixed timestep: one physics step of 1/60 s per rendered frame, so simulation speed follows refresh rate | `crates/vibe-physics/src/systems.rs:394` | Accumulator + `FixedUpdate` schedule + interpolation |
| 7 | H | ECS→rapier sync is creation-only: initial velocity ignored, kinematic bodies cannot be driven, `Transform` edits are overwritten | `systems.rs:23-101,512-536` | `Changed<>` write-back systems |
| 8 | H | Collider-only entities are created at the origin; collider/body attachment depends on unspecified system order; scale ignored | `systems.rs:104-230` | One chained create system; bake scale |
| 9 | H | Rapier world pose is written into the local `Transform` — wrong for any parented body | `systems.rs:477-509` | Convert through the parent's inverse global transform |
| 10 | H | Unmapped keys become `Escape` | `crates/vibe-input/src/keyboard.rs:255` | `Option<KeyCode>` or an `Unknown` variant |
| 11 | H | Mouse delta keeps only the last event per frame; first event jumps from (0,0); no raw motion for a grabbed cursor | `crates/vibe-input/src/mouse.rs:117` | Accumulate; handle `DeviceEvent::MouseMotion` |
| 12 | H | No focus-loss handling, so held keys stick after alt-tab | `crates/vibe-core/src/app.rs:284-381` | Release everything on `Focused(false)` |
| 13 | H | A press and release inside one frame is lost | `keyboard.rs:153`, `mouse.rs:131` | Don't clear `just_pressed` on release |
| 14 | H | Hierarchy integrity is unmanaged: `Parent` and `Children` are independent; a cyclic `Children` list overflows the stack | `crates/vibe-core/src/systems/transform.rs` | Maintain both sides via commands; add a depth guard |
| 15 | H | The 2D physics path is never compiled (CI uses `--all-features`, where 3D wins) | `crates/vibe-physics/Cargo.toml` | Separate CI job or separate crates |

Also: unclamped delta time; `WindowConfig.vsync` ignored; lost/outdated surface never reconfigured; renderer init failure retried every frame; `ray_cast` is O(n) and always returns a zero normal; `GlobalTransform::rotation()` is wrong under scale; `SceneDocument::save` is non-atomic; no scene format version.

### 5.2 Renderer architecture

| # | Sev | Finding | Where | Fix |
|---|---|---|---|---|
| 16 | C | Textured materials are bound but never sampled: the live uniform hardcodes `texture_params = [0, 1, 0, 0]`, and the shader gates every sample on those flags | `R/pbr/uniforms.rs:171` | Build the uniform from `Material` including flags |
| 17 | C | The GPU-driven stack is dead: `GpuScene`, merged mesh buffer, GPU culling, indirect PBR have no call site. As written it could not be assembled (two incompatible `ObjectData` structs, mismatched bind-group layouts, wrong instance mapping) | `R/scene/`, `R/culling/`, `R/pbr/indirect.rs` | Wire it in or delete it |
| 18 | C | In FXAA/TAA mode `aa` is declared before `tonemap` and reads what `tonemap` writes; the compiler turns that into "aa runs first", so AA operates on the previous frame's LDR image. Derived statically; not observed at runtime | `R/pipeline_builder.rs:608` vs `:716`, `R/graph/compiler.rs:331-390` | Declare tonemap first; move to versioned resources |
| 19 | H | The graph is a declaration-order sequencer, not a frame graph: no versioning, no pass culling, cycle detection unreachable, ordering forced by nine dummy 4-byte GPU buffers, declared attachments are metadata only | `R/graph/compiler.rs`, `pipeline_builder.rs:239-259` | Versioned handles; cull from outputs; graph-owned render passes |
| 20 | H | Transient aliasing is claimed but not implemented (`graph/aliasing.rs` is never called); unreferenced history textures are still allocated | `R/graph/executor.rs:279-288` | Delete or wire |
| 21 | H | Per-frame GPU object churn: a uniform buffer per entity, a bind group per draw per pass (and per cascade), five global buffers. The material bind-group cache is never read or written | `EN/render/state.rs:511-712`, `R/pass/*` | Persistent buffers + `write_buffer`; instance buffer; cache by key |
| 22 | H | Every resize rebuilds the graph, drops every pass, recompiles every shader and regenerates IBL | `EN/render/state.rs:246-260,401` | Keep nodes; output-relative sizes; call `on_resize` |
| 23 | H | Only cube/sphere/plane render; `MeshSource::Asset` returns `None`; capsule/cylinder skipped silently | `EN/render/state.rs:42-50,285` | Mesh upload path from assets |
| 24 | H | No frustum culling on the live path (the frustum code is used only by its tests) | `EN/render/state.rs:565-630` | CPU cull before draw-call build |
| 25 | H | No surface-loss, device-loss or uncaptured-error handling anywhere | `EN/render/setup.rs:107` | Reconfigure on Lost/Outdated; install handlers |
| 26 | H | Pass failures are logged every frame and the frame is submitted anyway | `R/pipeline_builder.rs:809` | Propagate `Result` |
| 27 | M | `PassResources` is a string-keyed blackboard behind `Arc<Mutex>` with fields hand-copied each frame; 27 of 32 non-test `expect` calls are lock-poisoning | `R/pass/node.rs:89-147` | Typed handles; `&mut self` passes |
| 28 | M | Five overlapping settings layers, most fields unread (`QualityPreset`, vsync, `gpu_culling`, `max_lights`…) | `R/settings.rs`, `R/pipeline_config.rs` | Collapse to one |
| 29 | M | No shader system: 29 `include_str!` sites, no includes/defines/permutations, no pipeline cache, all pipelines created inside the first frame | — | `naga_oil` or a concat step; async pipeline creation |
| 30 | M | One `unsafe` block creates the surface from a borrowed window with `unwrap`; soundness depends on struct field drop order | `R/context.rs:70` | `instance.create_surface(Arc<Window>)` |

Also: double render-scale on runtime config change; present mode hardcoded; no MSAA; no reversed-Z; synchronous texture IO in the render path with no mipmaps and per-frame retry on failure; shadow frustum is a fixed box at the origin on the legacy path; HiZ dispatch covers 4× the needed area.

### 5.3 Lighting, shading and effects

| # | Sev | Finding | Where | Fix |
|---|---|---|---|---|
| 31 | C | Tonemap shader is a passthrough: no operator, exposure or bloom composite. HDR is hard-clipped by the sRGB surface | `R/shaders/tonemapping.wgsl:199-204` | Restore `hdr + bloom → exposure → operator` |
| 32 | C | SSR hit test is inverted for standard-Z (logic ported from a reversed-Z engine); almost every ray "hits" at step 1 | `R/shaders/ssr_raymarch.wgsl:156-166` | Compare linear view depth |
| 33 | C | HiZ stores depth in `Rgba16Float` — roughly 0.5 m quantisation at 10 m with a 0.1 near plane; SSR and contact shadows read it | `R/depth_prepass/mod.rs:26` | `R32Float` |
| 34 | C | TAA history depth is bound but never written, so the depth-confidence test always fails and feedback is pinned at the 5% minimum while the camera is still jittered | `R/taa/pipeline.rs:378-385`, `shaders/taa.wgsl:329-336` | Write history depth/normals each frame |
| 35 | C | Contact shadows remap depth GL-style (`ndc.z * 0.5 + 0.5`) directly under a comment saying z is already [0,1]; darkens most pixels beyond ~0.5 m when enabled | `R/shaders/pbr_forward.wgsl:726` | Use `ndc.z` |
| 36 | C | Bloom rewrites one params buffer per mip inside one encoder, so every pass sees the last write; threshold never applies | `R/bloom.rs:549,613` | One buffer per pass |
| 37 | H | SSAO is computed and discarded (`let _ao_view = …`) and runs after shading anyway | `R/pass/ssao_pass.rs:200` | Run before opaque; bind into ambient |
| 38 | H | Diffuse IBL is divided by π twice (irradiance map already stores the cosine-weighted average) — ambient diffuse 3.14× too dark | `R/irradiance.rs:352-360`, `pbr_forward.wgsl:884` | Drop the shader `/ PI` |
| 39 | H | Prefilter map has 5 mips (0–4) but shaders use `MAX_PREFILTER_MIP = 5.0` | `pbr_forward.wgsl:312`, `R/prefilter.rs:58` | 4.0, passed as a uniform |
| 40 | H | IBL cannot use an environment map: the source cubemap argument is ignored; baked sky colours differ from the visible skybox | `R/prefilter.rs:102` | HDRI pipeline |
| 41 | H | CSM stabilisation is a no-op (snaps in a light space that is re-centred every frame); a vertical sun produces NaN; `cascade_count > 4` panics | `R/csm/cascade.rs:240-301` | Bounding-sphere fit, fixed basis, world-space texel snap |
| 42 | H | SSR resolve is not physically based: fixed view direction, replaces lit colour with no Fresnel weighting | `R/shaders/ssr_resolve.wgsl:147-156` | Composite as specular IBL replacement |
| 43 | H | Lighting is a per-pixel loop over all 4 + 64 + 32 lights; no clustering despite the "ForwardPlus" name. Only the first directional light casts shadows | `pbr_forward.wgsl:1144-1247` | Clustered culling |
| 44 | H | Transparency is non-functional end to end: alpha forced to 1.0, `is_transparent` never set, no alpha mask/`discard`, no double-sided | `EN/render/state.rs:583-606` | Alpha mode on `Material`; filter passes |
| 45 | H | Fog is never uploaded (always the default disabled buffer); emissive and occlusion textures have flags but no bindings | `R/pass/opaque_pass.rs`, `pbr_forward.wgsl:79-80` | Wire or remove from docs |
| 46 | H | TAA runs on the tonemapped 8-bit LDR target; motion vectors are camera-only | `R/pass/aa_pass.rs` | Resolve in HDR before bloom; object velocity |
| 47 | M | Tangents transformed by the normal matrix; specular IBL applies Fresnel twice; constant ambient added on top of IBL without `(1 − metallic)` | `pbr_forward.wgsl:212,858-862,1395` | — |
| 48 | M | ~600 lines duplicated between `pbr_forward.wgsl` and `pbr_indirect.wgsl`, already drifting; procedural sky copied in six places with different colours | — | Shader includes |

**Status of the SSR bug in `devlog/ssr_debug/`:** the root cause all three earlier analyses identified (GL-style depth remap) is fixed in SSR, but the rewrite introduced the inverted hit test (#32), which none of them covers. The HiZ format issue the first analysis flagged is still open (#33). The same depth-remap bug survives in contact shadows (#35).

**What was verified as correct:** every Rust↔WGSL uniform layout checked by hand matches (15 structs); NDC-y flips are right in every screen-space shader; the GGX/Smith/Schlick core, glTF metallic-roughness channel packing, BRDF LUT integration and light attenuation are textbook-correct.

### 5.4 Assets

| # | Sev | Finding | Where | Fix |
|---|---|---|---|---|
| 49 | C | Chunk reads allocate from header-declared sizes with no bound, and decompression is uncapped (decompression bombs) | `A/pack/reader.rs:148`, `A/pack/codec.rs:129` | Bound by file length and a max asset size |
| 50 | C | Packer compresses every asset twice, ignores `compression_level`, and writes index sizes that disagree with the chunk when level ≠ 3 | `A/packer.rs:213-221` | Compress once |
| 51 | C | Content hashes are never verified on read, and the index hash field is always written as 0 | `A/pack/reader.rs:144`, `A/index/writer.rs:97` | Set and verify |
| 52 | H | `bytemuck::from_bytes` on byte buffers of alignment 1 for structs containing `u64` — works by allocator luck, panics otherwise | `A/pack/reader.rs:65,107` | `pod_read_unaligned` |
| 53 | H | "Deterministic builds" is false: `build_id` is a fresh random UUID per build; the test compares only counts and sizes | `A/packer.rs:192` | Derive from content |
| 54 | H | `.gltf` (JSON) loading passes an empty buffer list, so any mesh fails; GLB decoding decodes all images and discards them; node transforms, hierarchy, tangents, vertex colours, most material fields, skins and animations are dropped | `A/gltf_loader.rs:164-204` | `gltf::import`; widen the loader |
| 55 | H | No path sanitisation: `asset://path/..%2F..` and absolute paths escape the project; project roots are joined unvalidated | `A/path.rs:28`, `A/uri.rs:144` | Reject `..`, absolute paths, prefixes |
| 56 | H | Registry scan writes absolute machine paths into committed `.vmeta` files, never prunes deleted assets, and zeroes entry data on every rescan | `A/registry.rs:354-415` | Relative paths; prune; preserve |
| 57 | M | One corrupt `.vmeta` aborts the whole scan; duplicate GUIDs silently overwrite; outputs are not flushed or atomic; native endianness where the spec says little-endian; assets ≥ 4 GiB truncate silently | — | — |

A test in the crate depends on a file under `/Users/gpan/Documents/…` and silently passes when it is absent (`A/gltf_loader.rs:499-505`).

### 5.5 UI toolkit

| # | Sev | Finding | Where | Fix |
|---|---|---|---|---|
| 58 | H | No event bubbling: an event goes to the deepest hit widget and `Ignored` is discarded (docs describe capture/bubble) | `UI/context.rs:350-472` | Walk parents on `Ignored` |
| 59 | H | `Widget::measure` is never called, so leaf widgets without explicit size are 0×0 and text does not take part in layout | `UI/context.rs:239-268` | `compute_layout_with_measure` with real glyph metrics |
| 60 | H | Quad scissor ignores DPI scale and is not clamped to the target (a wgpu validation error when a pane extends past the window) | `UI/render/pipeline.rs:429-435` | Scale and clamp |
| 61 | H | Nested clips are broken: `PopClip` resets the scissor to none instead of restoring the parent | `UI/render/pipeline.rs:355` | Keep a stack |
| 62 | H | All text draws over all quads in a draw list; no overlay layer in the context, so dropdowns/popups can neither be hit nor cover text | `UI/render/pipeline.rs:320`, `UI/context.rs:483` | Layers; overlay roots |
| 63 | H | Fixed 65,536-vertex buffer with no overflow check | `UI/render/pipeline.rs:18-21` | Grow |
| 64 | H | Text is re-shaped from scratch for every label every frame; `expect` on atlas-full | `UI/render/text.rs:144-247` | Cache buffers; return `Result` |
| 65 | H | `TextBox` uses byte offsets as cursor positions and can slice inside a multi-byte character (panic); it also inserts each character twice given how the editor sends events. `PropertyGrid` truncation has the same slicing panic | `UI/widgets/textbox.rs`, `propertygrid.rs:783` | Char-boundary-safe indices |
| 66 | H | Theme colours are sent to an sRGB target without sRGB→linear conversion (*visual effect suspected, not run*) | `UI/theme.rs:85`, `ui.wgsl:68` | Convert |
| 67 | H | Docking is a static split tree: drag-to-dock is dead fields only, stack tabs cannot be clicked, all stacked panels get the same rect | `UI/widgets/dock_container/` | — |
| 68 | M | `list_view.rs` (1,206 lines, 15 tests) is not declared in `widgets/mod.rs` and is never compiled; `dock_panel.rs` (1,005 lines) is a half-working duplicate of `DockContainer` | — | Delete or wire |

Also: `ScrollView` does not scroll or clip its children; `TabControl` overflow is broken; hover sticks on `Button`/`TextBox`; no keyboard focus traversal, clipboard, IME or accessibility; taffy styles are re-pushed for every widget every frame.

**On the custom-toolkit decision:** for the editor it is weakly justified. About 17k lines reproduce a subset of egui + egui_dock, with the hard parts (text input, overlays, scrolling, docking drag-and-drop, text measurement) still missing, and the editor already works around the gaps. Either adopt egui for the editor and keep `DrawList` + `TextRenderer` as a small HUD layer, or commit to `vibe-ui` and fix findings 58–64 before adding any widget.

### 5.6 Editor

| # | Sev | Finding | Where | Fix |
|---|---|---|---|---|
| 69 | C | Exit with "Don't Save" can never complete: the dirty flag is not cleared, so the dialog re-opens forever. New untitled scenes start dirty | `ED/app/mod.rs:1241-1249,1314-1327` | Track pending scene indices |
| 70 | C | Editor writes `Mesh: {"path": …}` and `Material: {"color": …}`; the runtime expects `source` and `base_color`, so editor-authored content loads as default cubes | `ED/commands/asset.rs:103-114` | Build components from the real types |
| 71 | C | The viewport is not the engine renderer (flat cubes, hierarchy ignored, silent 256-entity cap) and play mode runs nothing | `ED/entity_renderer.rs`, `ED/app/playmode.rs` | Depend on `vibe-engine`; spawn into a `World` |
| 72 | H | Stop restores the play snapshot into whichever tab is active and marks it clean — overwrites another scene without a prompt | `ED/app/playmode.rs:176-181` | Restore by tab id; lock tabs during play |
| 73 | H | Global shortcuts ignore text focus: Backspace in the asset search box deletes the selected entities | `ED/app/window_events.rs:351-459` | Let the UI consume first |
| 74 | H | Inspector transform edits bypass undo; the inspector never refreshes after gizmo drags/undo and then writes stale values back | `ED/app/panel_sync/inspector.rs:40-45,295-361` | Commands + document revision counter |
| 75 | H | Consecutive transform commands on one entity always merge, so ten separate drags are one undo step; redo of "create entity" generates a new UUID and breaks later redos | `ED/commands/transform.rs:190`, `entity.rs:59` | Merge only within a drag; store the entity |
| 76 | H | Scene save, preferences and autosave are non-atomic `fs::write` over the only copy; autosave overwrites the real file | `ED/scene/open_scene.rs:133` | Temp file + rename; side-file autosave |
| 77 | H | One mouse-wheel notch drives zoom distance negative and clamps to minimum | `ED/viewport.rs:292`, `window_events.rs:325` | Multiplicative zoom |
| 78 | H | Viewport picking fires under menus, dialogs and the tab bar | `ED/app/window_events.rs:298-309` | Run only when no layer consumed the click |
| 79 | H | Failed thumbnails are retried every frame; mesh thumbnails block the main thread; the whole pipeline's output is reduced to one average-colour square | `ED/thumbnails.rs`, `mesh_thumbnails.rs` | Negative cache; worker thread; draw the texture |
| 80 | M | `ED/state/` (921 lines) is not compiled; `panels/inspector.rs` (389 lines) is wired to nothing; ~80 `allow(dead_code)` attributes | — | Delete |

Also: continuous redraw at vsync when idle with a full document clone per frame; menu shortcuts that are unbound or bound to the wrong action; "Open Recent" labels go stale; console is not a `log` sink; component values look editable but edits are dropped; a byte-slice panic when dragging an asset with a non-ASCII name; possible NaN written to transforms when the gizmo axis is parallel to the view (*suspected*).

---

## 6. Documentation audit

**Overall: the documentation is not up to date and in several places is misleading.** Git history runs from 2025-12-31 to 2026-01-19 (153 commits); most docs were last touched in the first week and describe either an earlier design or an intended one.

### 6.1 Verdict per document

| Document | Verdict | Main problem |
|---|---|---|
| `README.md` | misleading | Wrong MSRV; audio/gamepad/cross-platform implied; unbacked benchmark table; roadmap lists SSR/CSM as not done and omits the render graph and asset system |
| `CHANGELOG.md` | mostly accurate for Jan 2026 | Oct–Dec 2025 sections predate the first commit; "GPU-driven rendering complete" is unwired library code; stale line counts |
| `CONTRIBUTING.md` | misleading | Contains pasted chatbot text (`:458-460`); template crate names; most stated gates are not enforced |
| `GIT_WORKFLOW.md` | stale | Describes a `main` branch that does not exist |
| `CLAUDE.md` | mostly accurate | Calls `vibe-ui` immediate-mode; its rules are widely violated |
| `docs/introduction.md` | misleading | Eight broken links; describes a directory layout that does not exist |
| `docs/getting-started/quick-start.md` | misleading | No code sample compiles; wrong clone URL; tells the reader to run the editor with `npm run tauri dev` |
| `docs/getting-started/features.md` | mostly accurate | Honest about gamepad/web; fixed-timestep and collision-event claims are false |
| `docs/getting-started/specs.md` | stale | Wrong dependency versions; seven broken links; WASM build instructions for code that cannot target it |
| `docs/architecture/*.md` | stale to misleading | Fictional `Stage` system; scene-format JSON for Camera and Material does not match the serde structs |
| `docs/reference/api.md` | stale | Physics marked "planned" |
| `docs/rendering/*.md` | stale to misleading | Pre-render-graph pipeline; settings types and preset tables that do not exist; `materials.md` documents a largely fictional `Material` |
| `docs/systems/physics.md` | misleading | A pre-implementation design doc with every task "Not Started" |
| `docs/systems/ui.md` | misleading | About 20 API mismatches; claims capture/bubble and a flat arena |
| `docs/editor/*.md` | misleading | Ten documented shortcuts are unbound; play mode, undo coverage and gizmo handles overstated |
| `devlog/README.md` | stale | "Editor ✅ Complete", "UI ✅ Complete", "Rendering ✅ AAA Foundation"; references two files that do not exist |
| `devlog/code-health.md` | stale | Every metric is off |
| `devlog/status/rendering.md` | misleading | Self-contradictory; "production-ready AAA foundation"; lists CSM/SSR as not implemented and GPU-driven as complete |
| `devlog/status/assets.md` | mostly accurate | "Complete (v1)" overstates; per-module test table does not match the code |
| `devlog/roadmap/render-engine.md` | mostly accurate | The only roadmap that matches the code, but nothing links to it |
| 10 crate READMEs | 5 misleading | Never updated since the first commit; `vibe-physics` README says "Planned, custom implementation" |

### 6.2 API in the docs that does not exist

`add_startup_system`, the `Stage` enum and `add_system(Stage::X, f)`, `Time::delta_seconds()` (real: `delta_secs()`), `Transform::looking_at`, `KeyCode::KeyW` (real: `KeyCode::W`), three-argument `Camera::perspective`, `Assets::load(path)`, `Game::with_quality`, `AutoRenderState`, `enable_gpu_rendering()`, `UiContext::new(device, queue, format)`, `ui.render(...)`.

The chain `App::new().add_plugin(..).run()` shown in the quick-start, crate READMEs and rustdoc cannot compile: the builder methods return `&mut Self` and `run` takes `self`.

### 6.3 Claims contradicted by the code

| Claim | Where | Reality |
|---|---|---|
| Rust 1.75+ / 1.77+ | README, specs, quick-start | wgpu 28 requires 1.92 |
| "Up to 100 lights" | README, status | Fixed caps of 4 directional, 64 point, 32 spot |
| Audio via rodio / Web Audio | README | 34-line stub |
| Gamepad input | README, specs, `vibe-input` rustdoc | No code |
| Cross-platform incl. Web | README, specs | Desktop only; CI is Linux only |
| Emissive/AO textures, alpha cutoff | README, status, rendering docs | Not in any shader |
| Tonemapping operators | README | Shader is a passthrough |
| Performance table (RTX 3060) | README, status | No benchmark code exists |
| "97% faster IBL startup" | CHANGELOG | Unbacked |
| "291 tests passing" (asset pack) | CHANGELOG, status | 292 in the crate, but ~85 belong to older modules |
| GPU-driven rendering complete | CHANGELOG, status | No call site |
| Fixed-timestep game loop | features, `vibe-core` rustdoc | Variable delta |
| Editor / UI "✅ Complete" | devlog README | See 5.5, 5.6 |
| Licence | 8 crates MIT | 3 crates say "MIT OR Apache-2.0"; no Apache licence file |

### 6.4 Process rules versus the repository

| Rule (CONTRIBUTING / CLAUDE.md) | Measured |
|---|---|
| Files < 500 lines | 84 files over 500, 15 over 1,000 |
| Functions < 50 lines | ~278 over 50, ~95 over 100; longest 652 (`R/pipeline_builder.rs:111`) |
| No bare `.unwrap()` in library code | 46 (30 are constant hex colours in `UI/theme.rs`) |
| No dead code | ~111 `allow(dead_code)`, 23 module- or crate-wide; three uncompiled files |
| No unused dependencies | `rodio`, `tokio`, `glam`/`log`/`serde` in `vibe-input`, `vibe-renderer` and `vibe-input` in `vibe-ui`, others |
| No AI attribution in commits | 28 commit messages carry it |
| No merge to `develop` without a PR | 2 PRs in 153 commits; 5 direct merges |
| `#![forbid(unsafe_code)]` in all crates | 0 of 10 |
| Fuzz targets for parsers; property tests; 80% coverage | none exist |

### 6.5 CI and tooling

- CI triggers on pull requests and pushes to `main`. `main` does not exist and `develop` is the default branch, so direct pushes are never checked.
- `.cargo/config.toml` enables `clippy::pedantic` and then allows 81 lints, including default correctness lints (`approx_constant`, `if_same_then_else`, `nonminimal_bool`) and `unused_must_use` globally. The net result is weaker than stock clippy.
- Lints are set through `rustflags`, duplicated with `[workspace.lints]`; any `RUSTFLAGS` environment variable silently discards them.
- `[profile.release]` is defined in both `Cargo.toml` and `.cargo/config.toml`. The config file wins, so release builds use `opt-level = "z"` with symbols stripped — a size-optimised build for a native renderer.
- CI never runs doctests, never builds the mdBook, has no MSRV, Windows, macOS or wasm job, and with `--all-features` never compiles the 2D physics path.
- `rust-toolchain.toml` floats on `stable` and installs a wasm target nothing uses.
- `deny.toml` sets `unknown-git = "allow"`, which contradicts CONTRIBUTING.

### 6.6 Missing documentation

A getting-started that compiles and is tested in CI; a platform support matrix; an MSRV statement; a description of the renderer as built; a scene-format reference generated from the serde types; user docs for the asset pack system, physics and input that match the code; an examples index; architecture decision records; a single rule for which document is the source of truth for status.

---

## 7. Compared with state-of-the-art engines

### 7.1 Strengths

- **Sensible technology choices**: an ECS library, wgpu, winit 0.30, rapier, glam, taffy — the same stack mature Rust engines use.
- **Clean crate split with small public surfaces** and a deliberate prelude with an `advanced` escape hatch.
- **Memory safety and panic hygiene**: one `unsafe` block in ~114k lines; almost no `unwrap`/`panic` in library code; errors mostly via `thiserror`.
- **Uniform layout discipline**: every Rust↔WGSL struct checked matches; authors consistently avoid bare `vec3` fields.
- **Render graph as the single frame path**, with typed generational handles, a compiled graph cached across frames, a persistent transient pool, and good compile-time error types.
- **Correct shading core**: GGX/Smith/Schlick, glTF channel packing, BRDF LUT, windowed inverse-square attenuation, linear HDR discipline with sRGB left to the surface format.
- **Well-designed TAA and bloom shaders** that need missing inputs wired, not a rewrite.
- **Scene document model** with UUID identity, cycle-checked reparenting and good serde hygiene.
- **Editor state model**: per-scene document/selection/history bundle, a correct command-pattern skeleton, one command per gizmo drag.
- **Asset identity design**: GUIDs, sidecar metadata, pack/index pairing by build id, readers generic over `Read + Seek`.
- **UI draw-list IR** that is renderer-agnostic and already reused by the engine's debug overlay.
- **Consistent doc comments and `#[must_use]`** on the public API (about 96% of public items documented).

### 7.2 Weaknesses and gaps

| Area | State of the art | Vibe |
|---|---|---|
| Frame structure | Fixed-timestep simulation, ordered schedules/stages, startup phase, events | One schedule, variable delta, no ordering contract |
| Main/render separation | Render world with extract → prepare → queue; retained GPU assets | Per-frame clone of all components and rebuild of all GPU state |
| Visibility | Frustum + occlusion culling, per-view visible lists, sorted phases, batching/instancing | None on the live path |
| Frame graph | Versioned resources, culling from outputs, graph-owned passes, aliasing, history resources | Declaration-order sequencer with dummy ordering buffers |
| Lighting | Clustered/tiled culling, local-light shadow atlas, stable CSM | Brute-force loop, one shadowed light, unstable CSM |
| Global illumination | Probes, lightmaps, SSGI/DDGI, reflection probes | Procedural-sky IBL only |
| Materials & shaders | Material assets, permutations/specialisation, pipeline cache, shader includes | String texture paths, no permutations, copy-pasted WGSL |
| Geometry | Skinning, morphs, LODs, instancing | Three primitives |
| Post | Working tonemap/exposure, colour grading, DoF, motion blur, HDR TAA, upscalers | Passthrough tonemap; effects computed and discarded |
| Assets | Typed refcounted handles, async loading, hot reload, import/cook pipeline, GPU texture compression, mipmaps | Blocking loads, no mipmaps, unintegrated pack format |
| Editor | Edits live typed objects; reflection-driven inspector; engine-rendered viewport; play-in-editor; prefabs; plugins | JSON editor with a cube preview |
| Reflection | Type registry driving serialisation and inspector | Hard-coded `match` on component names |
| Audio, animation, scripting, networking | Present | Absent |
| Platforms | Desktop, web, mobile, consoles | Linux evidenced; Windows/macOS untested; web blocked |
| Testing | GPU tests on software adapters, golden images, fuzzing | 1,265 unit tests, mostly defaults, constants and struct sizes; no GPU, golden-image, fuzz or cross-crate integration tests |

### 7.3 Structural design issues that will cost the most later

1. **No extraction boundary.** Everything the renderer needs is cloned and re-uploaded each frame, so cost grows linearly in entities with no place to add culling, batching or caching.
2. **Two data models.** The editor's `SceneDocument` and the runtime's ECS world are connected by a one-way, hard-coded spawner. Without a component registry with reflection, every new component must be hand-added in three places and the editor can never show game-defined types.
3. **Blackboard passes.** String-keyed resources behind a mutex make pass dependencies invisible to the graph and are the reason ordering is faked.
4. **Inverted crate dependencies** (`core → input → winit`, `scene → renderer`) prevent headless use and server builds.
5. **Feature breadth before integration.** Many subsystems exist in two versions (legacy and "new"), with the new one unwired — GPU scene, pack store, component registry, `DockPanel`/`DockContainer`, `ListView`, two bloom settings types, two tonemapping enums.

---

## 8. Rust code quality summary

| Metric | Value |
|---|---|
| Rust lines (crates + examples) | ~114k |
| `#[test]` functions | 1,265 |
| `unsafe` blocks | 1 |
| `panic!` / `todo!` / `unimplemented!` in library code | 0 |
| Bare `.unwrap()` in non-test code | 46 |
| `.expect(` in non-test code | 61 (27 are lock poisoning in the renderer) |
| `allow(dead_code)` | ~111 |
| Files over 500 lines | 84 |
| Functions over 100 lines | ~95 |
| Doctests ignored | ~66% |

**Recurring patterns worth fixing**

- **Crate-wide `#![allow(dead_code)]`** in `vibe-renderer` and `vibe-engine` hides thousands of unreachable lines. Remove it and delete what the compiler then reports.
- **`Result<_, String>`** at the engine, scene, registry and editor boundaries loses error chains; commands return `bool`.
- **Clone to satisfy the borrow checker**: full `SceneDocument` clones per frame in the editor; `children.clone()` per widget per frame in the UI; per-entity `Material` clones in extraction. Most are disjoint-field borrows that can be split.
- **`Arc<Mutex<…>>` around single-threaded state** in the render graph, with `&self` passes needing interior mutability.
- **God objects**: `EditorApp` (~60 fields, ~7,000 lines of `impl` across 14 files), `RenderState` (987 lines), `build_forward_plus_pipeline` (652 lines).
- **Byte-index string slicing** on user-visible text in four places (three confirmed panics on non-ASCII input).
- **Float edge cases**: `f32::clamp` with possible `min > max` in dock and dialog code; `normalize()` before the zero-length check in gizmo drag; unguarded divisions in fog and contact-shadow settings.
- **Non-additive Cargo features** (`2d`/`3d`) in `vibe-physics`.
- **Tests assert trivia**: e.g. `assert_eq!("opaque", "opaque")`, struct sizes, default values. None of the critical findings above is covered. `vibe-physics` has no test that steps a world; `UiContext` and `EditorApp` have none at all.

---

## 9. Recommended order of work

**First — make it build and tell the truth (days)**

1. Pin glyphon; commit `Cargo.lock`; make CI trigger on `develop`.
2. Remove the crate-wide dead-code allows; delete the uncompiled and unwired code (or move it to a branch).
3. Rewrite the README and `devlog/README.md` status tables to match section 3; delete the benchmark table; fix the quick-start so it compiles and add it to CI as a doctest or example.

**Second — make the picture correct (1–2 weeks)**

4. Camera from `GlobalTransform`; extract `GlobalTransform` for meshes and lights (#1, #2).
5. Texture flags (#16), tonemap shader (#31), contact-shadow depth (#35), IBL π and mip constant (#38, #39), bloom buffers (#36).
6. Declare tonemap before AA (#18); TAA history depth (#34); SSR hit test and R32F HiZ (#32, #33).
7. Add a software-adapter (lavapipe/WARP) render test that produces a golden image, so these cannot regress silently.

**Third — one true vertical slice (weeks)**

8. Mesh upload from `vibe-assets` so glTF renders; mipmaps; persistent per-entity buffers and cached bind groups.
9. Schedules: `Startup`, `Update`, `FixedUpdate`, `PostUpdate`; physics plugin registers its systems with a fixed step.
10. `ComponentRegistry` (ideally with reflection) as the single path for scene spawn and save; physics components registered through it.
11. Editor viewport renders through the engine into an offscreen target; play mode spawns into a `World` and ticks it.
12. Fix the editor data-loss bugs (#69, #72, #76) regardless of the above.

**Then — architecture**

13. Decide on the UI toolkit (section 5.5) before investing further in widgets.
14. Persistent render-side scene with culling and instancing; versioned frame-graph resources; shader includes.
15. Harden the pack reader (#49–#52) before any pack file is loaded from an untrusted source.
