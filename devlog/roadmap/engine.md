# Engine Roadmap

Future development phases for the Vibe Game Engine.

---

## Rendering

See [render-engine.md](render-engine.md) for the steps and their state, and [rendering-backlog.md](rendering-backlog.md) for what is open. The phases R.1 to R.5 that were listed here are history: see `devlog/archive/`.

---

## Audio (Phase 5)

| Task | Description | Status |
|------|-------------|--------|
| Audio backend | rodio (native), Web Audio (wasm) | Not started |
| Sound playback | Play/pause/stop/volume | Not started |
| Spatial audio | 3D positioned sounds | Not started |
| Music streaming | Background music with crossfade | Not started |
| Audio bus/mixer | Channel mixing and effects | Not started |

---

## Scripting (Phase 6)

| Task | Description | Status |
|------|-------------|--------|
| Scripting language | Lua or WASM-based | Not started |
| Hot reload | Reload scripts without restart | Not started |
| API bindings | ECS, input, physics access | Not started |
| Editor integration | Script component in inspector | Not started |

---

## Networking (Phase 7)

| Task | Description | Status |
|------|-------------|--------|
| Transport layer | WebSocket + WebRTC | Not started |
| State synchronization | Entity replication | Not started |
| Client prediction | Input prediction + rollback | Not started |
| Lobby system | Room creation/joining | Not started |

---

## Platform Support (Phase 8)

| Platform | Status |
|----------|--------|
| Windows | ✅ Supported (wgpu) |
| macOS | ✅ Supported (wgpu/Metal) |
| Linux | ✅ Supported (wgpu/Vulkan) |
| Web (WASM) | Planned |
| iOS | Future |
| Android | Future |

### WASM Support Tasks

| Task | Description | Status |
|------|-------------|--------|
| wasm-bindgen setup | JS interop | Not started |
| Async asset loading | Fetch API | Not started |
| Input mapping | Touch/keyboard events | Not started |
| Audio backend | Web Audio API | Not started |
| WebGPU target | Browser WebGPU | Not started |

---

## Performance (Phase 9)

| Task | Description | Status |
|------|-------------|--------|
| Profiling integration | Tracy or custom | Not started |
| Memory tracking | Allocation monitoring | Not started |
| GPU profiling | Frame timing | Not started |
| LOD system | Level of detail | Not started |
| Occlusion culling | Visibility determination | Not started |
| Async asset streaming | Background loading | Not started |

---

## Polish (Phase 10)

| Task | Description | Status |
|------|-------------|--------|
| Error recovery | Graceful failure handling | Not started |
| Logging improvements | Structured logging | Not started |
| Configuration system | Runtime settings | Not started |
| Localization | Multi-language support | Not started |
| Accessibility | Screen reader, colorblind modes | Not started |

---

*Last Updated: January 2026*
