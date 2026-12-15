# ADR-0121: The sound device is asked for a buffer of 512 frames, and a game can choose its size

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-AUDIO-008. Issue #940, from the study of issue #930 ([ADR-0118](ADR-0118-sounds-computed-from-a-description.md), "Latency"). Adds to decision 6 of [ADR-0027](ADR-0027-sound.md), the output |

## Context

Checked on `develop` at 76ebccb3:

- `open_device` (`crates/vibe-audio/src/output.rs`) opened the device with `DeviceSinkBuilder::open_default_sink()`. Rodio then asks for 50 ms rounded to the nearest power of two (`from_device`): 2048 frames at 48 kHz and at 44.1 kHz. Its documentation suggests 1024 to 2048 frames for games, and says that the defaults of some systems are badly wrong, which is why it does not use them.
- `AudioSettings` had one field, `output`: the device, an offline mixer or none.
- The study of #930 measured on Linux about 154 ms from the request of a sound to the device with 2048 frames, and about 37 ms with 512. The driver keeps three buffers queued. This holds for sounds from files too.

What cpal 0.18, under rodio, does with a size of the buffer:

| System | What the size sets | Out of range |
|---|---|---|
| Linux, ALSA | The period of the device; the buffer is two periods. On a machine with PipeWire, the ALSA device `default` is PipeWire's, which adds about one period of its own | An error, from the range that the device reports |
| macOS, CoreAudio | The I/O buffer of the device (`kAudioDevicePropertyBufferFrameSize`). The system's own default is usually 512 frames | An error, from the range that the device reports |
| Windows, WASAPI in shared mode | Only the ring buffer. The device thread is called once per period of the device, usually 10 ms (480 frames at 48 kHz), whatever size is asked for | None: any size is taken |

The size that the system chooses (`BufferSize::Default` of cpal) was, on the machine measured, 512 frames per call.

## Measurement

One Linux machine: 8 cores, 15 GB, PipeWire 1.6.9 at 48 kHz (quantum 1024, from 32 to 2048), reached through cpal's ALSA host and PipeWire's ALSA plugin. `latency_of_each_device_buffer` in `crates/vibe-audio/tests/latency.rs` opens the device for each size as the engine does, and measures:

- **To the first pull**: from `Mixer::add`, which the engine calls in the frame in which a sound starts, to the first pull of the new sound by the device thread, for 40 requests at random times.
- **Call to device**: over 10 s of silence through cpal directly with the same size, the delay that the driver reports from each call of the device thread to the moment its samples are played.
- **Gaps and underruns**: the calls whose samples were due before the call came (from the times of play that the driver reports), and the underruns that the driver reports to cpal. A test with a pause of 60 ms forced into every hundredth call showed each such pause as a gap and as an underrun.

The machine was measured idle, with 8 and 16 busy threads in the program of the test (`VIBE_AUDIO_LOAD`, as many threads as cores and twice that), while the workspace was built with `cargo clippy --all-features` and the tests of another session ran, and with the build and 8 busy threads at once (load average 7 to 10).

| Buffer | Frames per call | To the first pull: median, 90 %, max | Call to device, median | Request to sound, median | Gaps (all runs) |
|---|---|---|---|---|---|
| The system's | 512 | 4.4, 8.9, 178 ms | 32 ms | 36 ms | 0 |
| 128 | 128 | 1.5, 2.3, 2.6 ms | 7.9 ms | 9 ms | 2 |
| 256 | 256 | 2.5, 4.3, 5.0 ms | 15.9 ms | 18 ms | 2 |
| **512** | 512 | 4.4, 8.4, 9.8 ms | 31.9 ms | **36 ms** | **0** |
| 1024 | 1024 | 13, 19, 20 ms | 63.9 ms | 77 ms | 1 |
| 2048, before | 2048 | 29, 39, 42 ms | 127.9 ms | 157 ms | 0 |

- Eight runs of every size: idle twice, 8 threads, 16 threads twice, the build, and the build with 8 threads twice; the first three over 5 s of silence, the others over 10 s. The table gives the medians of an idle run; under load they moved by less than 1 ms.
- The first request after the device opens waited up to 178 ms for its first pull with the system's size; with a fixed size it did not.
- The delay to the device is three buffers at every size, as the study found.
- The gaps of 128 and 256 frames were each one call of 8 to 10 ms, with an underrun that the driver reported, under load. The one gap with 1024 frames (21 ms) had no underrun with it; 512 frames had none in any run.
- The test plays silence: the device thread of the engine also mixes the sounds and decodes the streamed ones, which takes it longer than here. That is the margin that 512 frames keep over 256.

## Options considered

| Option | Request to sound (Linux) | Gaps measured | Against it |
|---|---|---|---|
| A. Keep rodio's 2048 frames | 157 ms | 0 | A sound is heard 9 frames late |
| B. 1024 frames | 77 ms | 1 | Still 4 to 5 frames late |
| **C. 512 frames, and a game chooses another size** | **36 ms** | **0** | Less margin for a slow machine or many streamed sounds; a game that has gaps chooses 1024 |
| D. 256 frames | 18 ms | 2 | Gaps under load, with silence alone |
| E. The size that the system chooses | 36 ms here | 0 | It is what each system and each setting of PipeWire says, which rodio found badly wrong on some systems; the first sound waited 178 ms |

### The names of the setting

| Option | How a game writes it | For | Against |
|---|---|---|---|
| **1. A field of `AudioSettings`: `device_buffer: DeviceBuffer`, with `DeviceBuffer::Frames(u32)` and `DeviceBuffer::System`** | `AudioSettings { device_buffer: DeviceBuffer::Frames(1024), ..AudioSettings::default() }` | The settings can grow without changing what a game wrote; a game that only changes the output writes `..AudioSettings::default()` | Every literal of `AudioSettings` gets `..AudioSettings::default()` |
| 2. A field of the variant: `AudioOutputKind::Device { buffer: DeviceBuffer }` | `AudioSettings { output: AudioOutputKind::Device { buffer: DeviceBuffer::Frames(1024) } }` | The size is only where it means something | Every `AudioOutputKind::Device` changes; the default variant has a field |
| 3. A number: `device_buffer: Option<u32>`, `None` for the system's | `device_buffer: Some(1024)` | No new type | `None` does not say what it means |
| 4. A time: `DeviceBuffer::Millis(10)` | | Independent of the rate | Devices and drivers count frames, and the measurements are in frames |

## Decision

1. **The device is asked for 512 frames by default on Linux and macOS, and for 1024 on Windows and other systems** (`DEFAULT_DEVICE_BUFFER`, option C).
   - Linux by the measurement above: 36 ms from the request to the sound instead of 157 ms, and no gap in any run.
   - macOS: not measured. 512 frames is the usual default of the system itself.
   - Windows: not measured. The device thread is called once per period of 10 ms whatever the size, and the size is the ring buffer: 512 frames would be about one period, with no margin; 1024 frames are two. Issue #954 measures both systems.
2. **A game chooses the size** with `AudioSettings::device_buffer` (option 1): `DeviceBuffer::Frames(n)` or `DeviceBuffer::System`, the size that the system chooses. `Frames(0)` is the system's size.
3. **A size that the device does not take** gives the size that the system chooses, and the log says once: "The sound device does not take a buffer of N frames (the reason); it gets the size that the system chooses". When that fails too, the engine opens the device as before, with rodio's choice of size and devices.
4. `latency_of_each_device_buffer`, ignored by default, measures the sizes again on any machine.

## Consequences

- A sound from a file, or computed (ADR-0118), is heard about 36 ms after the frame that asks for it on the Linux machine measured, two frames at 60 frames a second, instead of 9.
- The device thread is called four times as often, every 10.7 ms. On a slow machine, or with many streamed sounds, the sound may have gaps; the game then sets 1024 frames, and the log shows the underruns (rodio writes each to the standard error).
- `AudioSettings` has a second field: code that writes the struct whole adds `..AudioSettings::default()`.
- macOS and Windows keep defaults that were not measured until issue #954 is done.

## Not decided here

- A setting in the menu of a game, or a size chosen by the engine from the underruns it sees.
- The output device to use, when the system has more than one.
- The rate and the channels of the device: the engine takes those of the device.
