# Engine Roadmap

Future development phases for the Vibe Game Engine.

---

## Rendering (Phase R Continuation)

### Phase R.4: Environment & IBL

| Task | Description |
|------|-------------|
| Skybox rendering | Cube map or procedural sky |
| HDR environment loading | .hdr file support via vibe-assets |
| Irradiance convolution | Diffuse IBL pre-computation |
| Pre-filtered environment maps | Specular IBL mip chain |
| BRDF LUT generation | Pre-computed split-sum lookup |

### Phase R.5: Post-Processing

| Task | Description |
|------|-------------|
| HDR framebuffer | RGBA16Float render target |
| Bloom effect | Threshold + blur + composite |
| Tone mapping | ACES filmic curve |
| FXAA anti-aliasing | Fast approximate AA |
| SSAO | Screen-space ambient occlusion |

### Future Rendering

| Feature | Description |
|---------|-------------|
| Deferred rendering | G-buffer based lighting |
| Screen-space reflections | SSR for glossy surfaces |
| Volumetric lighting | God rays, fog |
| GPU particles | Compute shader particles |
| Instanced rendering | Batch similar objects |

---

## Audio (Phase 5)

| Task | Description |
|------|-------------|
| Audio backend | rodio (native), Web Audio (wasm) |
| Sound playback | Play/pause/stop/volume |
| Spatial audio | 3D positioned sounds |
| Music streaming | Background music with crossfade |
| Audio bus/mixer | Channel mixing and effects |

---

## Scripting (Phase 6)

| Task | Description |
|------|-------------|
| Scripting language | Lua or WASM-based |
| Hot reload | Reload scripts without restart |
| API bindings | ECS, input, physics access |
| Editor integration | Script component in inspector |

---

## Networking (Phase 7)

| Task | Description |
|------|-------------|
| Transport layer | WebSocket + WebRTC |
| State synchronization | Entity replication |
| Client prediction | Input prediction + rollback |
| Lobby system | Room creation/joining |

---

## Platform Support (Phase 8)

| Platform | Status |
|----------|--------|
| Windows | Supported (wgpu) |
| macOS | Supported (wgpu/Metal) |
| Linux | Supported (wgpu/Vulkan) |
| Web (WASM) | Planned |
| iOS | Future |
| Android | Future |

### WASM Support Tasks

| Task | Description |
|------|-------------|
| wasm-bindgen setup | JS interop |
| Async asset loading | Fetch API |
| Input mapping | Touch/keyboard events |
| Audio backend | Web Audio API |
| WebGPU target | Browser WebGPU |

---

## Performance (Phase 9)

| Task | Description |
|------|-------------|
| Profiling integration | Tracy or custom |
| Memory tracking | Allocation monitoring |
| GPU profiling | Frame timing |
| LOD system | Level of detail |
| Occlusion culling | Visibility determination |
| Async asset streaming | Background loading |

---

## Polish (Phase 10)

| Task | Description |
|------|-------------|
| Error recovery | Graceful failure handling |
| Logging improvements | Structured logging |
| Configuration system | Runtime settings |
| Localization | Multi-language support |
| Accessibility | Screen reader, colorblind modes |

---

*Last Updated: January 2026*
