# ADR-0032: The engine makes the buffers from which textures are filled

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#603) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-RND-026, criterion 4. Issue #593 |

## Context

The engine leaves out a texture that does not fit into the memory of the GPU, reports it and goes on drawing (REQ-RND-026). It did so only when the memory was not enough for the texture itself.

The contents of a texture go to the GPU through a second piece of memory of the same size. `Queue::write_texture` takes a buffer for it that `wgpu` makes itself. In `wgpu` 31, a lack of memory there is an error from which the device does not come back (`StagingBuffer::new` calls `Device::handle_hal_error`, which marks the device as lost). For `Device::create_texture` and `Device::create_buffer` it is an error that the program can handle. The engine got the same error in both cases and reported a texture that does not fit, but in the first case nothing was drawn any more.

It happens when the memory is nearly full, mostly where the GPU and the processor share one memory. It was seen with a limit for the memory that `wgpu` offers (`MemoryBudgetThresholds`): on an RTX 2080 Super, a texture of 256×256 pixels was enough to lose the GPU.

## Options considered

1. **Wait for a change in `wgpu`.** No code of our own. When it comes is not known, and until then an editor can lose its picture because of one texture.
2. **Ask how much memory is free before sending.** WebGPU has no such question, and the answer could be wrong a moment later.
3. **Make a new device when the old one is lost.** It would help against every reason for a lost device, and `design.md` asks for it ("Robustness"). Everything on the GPU has to be made again, with the same lack of memory. It is a larger work of its own and does not replace this one.
4. **A buffer of the engine for all textures, used again and again.** No memory is needed when a texture is added. A buffer has to be mapped again after each use, and it holds its memory for as long as the program runs.
5. **Buffers of the engine for one use, without a limit.** The engine makes them with `Device::create_buffer`, so a lack of memory is an error that it can handle. It needs as much memory as `write_texture` does. This was tried first, and loading became much slower (see below).
6. **Buffers of the engine for one use, with a limit for what is on its way.** As 5, but the engine waits for the GPU before it sends more. Sending takes less memory than before.

### What was measured

Sponza has 1,678 MB of compressed textures, or 4,340 MB without compression. Time for its textures with the benchmark on an RTX 2080 Super with Vulkan, 2026-12-13 (two to five runs each, in turns with `write_texture`; the ranges are the runs):

| Textures | `write_texture` | Option 5 | Option 6 |
|---|---|---|---|
| Compressed before, read from the disk | 0.40 to 0.42 s | 14.8 to 23.3 s | 0.58 to 0.59 s |
| Compressed now | 34.9 to 35.2 s | 44.8 to 45.3 s | 35.2 to 35.6 s |
| Not compressed | 18.5 to 20.3 s | 22.8 to 23.4 s | 5.3 to 5.5 s |

With option 5, `wgpu` took a second block of memory for the buffers when much was on its way. From some place in that block on, the processor wrote about 60 MB a second, not 7 GB. The block is in the part of the memory of the GPU that the processor can write to, which has 256 MB on this GPU. Why a part of it is slow is not known; a small program that takes the same blocks did not show it. With a limit, the first block is enough.

## Decision

Option 6.

- **`CountedDevice::make_upload_buffer`** in `vibe_renderer::work` makes a buffer that is mapped from the start, with the usages `MAP_WRITE` and `COPY_SRC`. `MAP_WRITE` matters: without it, `wgpu` maps another buffer that it makes itself, and the device is lost as before. This is the only new public name.
- **A buffer has at most 16 MB.** Large levels are divided between rows, and small ones share a buffer. Each buffer is sent with a submission of its own.
- **At most 32 MB are on their way.** Before more are sent, the engine waits until the GPU has read the oldest.
- **If a buffer does not fit**, the texture is dropped, with what was already sent of it, and the caller gets the error.
- **Two places use it** (`crates/vibe-engine/src/render/texture_upload.rs`): the textures of materials, and the pictures that the GPU compresses. When the second does not fit, the processor compresses the picture, as for every other error there.

Everything else is sent as before: the rows of objects, uniforms, glyphs and the small default textures. They are small, and the engine cannot draw without most of them, so there is nothing to leave out. A lack of memory there still loses the device.

## Consequences

- The counts of a frame (`FrameCounts`) in which a texture is loaded have the buffers for it, which `wgpu` made uncounted before, and the bytes as they are sent. A row in a buffer has a multiple of 256 bytes, which adds most for small textures. The first frame of `materials-64` in `tools/benchmark/counts.json` has 192 textures of materials: 192 buffers more, and 53.0 MB sent in place of 49.5 MB. Every frame without loading has the same counts as before.
- A texture of more than 32 MB, or several that are added one after the other, can wait for the GPU, also in a running game. One of 4096×4096 pixels has 22 MB when it is compressed and does not wait if it is the only one in its frame.
- When `wgpu` treats a lack of memory in `write_texture` as an error that a program can handle, this can be taken back.
- A lost device is still not made again (option 3).
