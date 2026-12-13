# ADR-0032: The engine makes the buffers from which textures are filled

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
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
4. **A buffer of the engine for all textures, used again and again.** It needs the least memory, and none when a texture is added. A thread has to wait until the GPU has read the buffer before it can be used again, and it holds its memory for as long as the program runs.
5. **A buffer of the engine for each texture, for one use.** The engine makes it with `Device::create_buffer`, so a lack of memory is an error that it can handle. It needs as much memory as `write_texture` does.

## Decision

Option 5.

- **`CountedDevice::make_upload_buffer`** in `vibe_renderer::work` makes a buffer that is mapped from the start, with the usages `MAP_WRITE` and `COPY_SRC`. `MAP_WRITE` matters: without it, `wgpu` maps another buffer that it makes itself, and the device is lost as before. This is the only new public name.
- **All levels of a texture** are sent together with one submission. Every buffer is made before the first byte is written. If one of them does not fit, nothing is sent, the texture is dropped and the caller gets the error.
- **A buffer has at most 32 MB.** A texture of 8192×8192 pixels without compression has 358 MB with all its levels, and the largest buffer that WebGPU guarantees has 256 MB. So large levels are divided between rows.
- **Two places use it** (`crates/vibe-engine/src/render/texture_upload.rs`): the textures of materials, and the pictures that the GPU compresses. When the second does not fit, the processor compresses the picture, as for every other error there.

Everything else is sent as before: the rows of objects, uniforms, glyphs and the small default textures. They are small, and the engine cannot draw without most of them, so there is nothing to leave out. A lack of memory there still loses the device.

## Consequences

- The counts of a frame (`FrameCounts`) in which a texture is loaded have the buffers for it, and the bytes as they are sent. A row in a buffer has a multiple of 256 bytes, so these are a few more than the texture has. A frame without loading has the same counts as before.
- Each texture has a submission of its own. Before, its contents went with the next frame.
- When `wgpu` treats a lack of memory in `write_texture` as an error that a program can handle, this can be taken back.
- A lost device is still not made again (option 3).
