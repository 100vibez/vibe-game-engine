# ADR-0122: The sound device is asked for a buffer of 512 frames, and a game can choose its size

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#958) was merged, which this record named as the maintainer's acceptance |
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

### macOS (issue #954)

**The machine.** One Mac: Apple M5, 10 cores, 32 GB, macOS 27.3, through cpal's CoreAudio host.
- The default output was the built-in speakers: 44.1 kHz, 2 channels, f32.
- The device reports a range of 14 to 4096 frames.
- In a program of its own, the size that the system chooses gave 512 frames per call. It did so before and after the runs.

**A change to the test.** The new sound of each request now plays at the rate of the device that was opened.
- At 48 kHz into a 44.1 kHz device, rodio converts the sound. Its converter reads the first samples in `Mixer::add` itself, on the thread that asks. So the first pull said nothing about the device thread: a first run on this Mac gave 0.0 ms at every size, and it is not used.
- On the Linux machine above, the device ran at 48 kHz, so its numbers are not affected.
- A first pull counts only when it is made off the asking thread. That excludes the asker, but it does not prove which thread pulled.
- The test now fails when any of these happens:
  - a first pull is made on the asking thread;
  - a request is not pulled within 1 s;
  - the device thread is called four times or fewer;
  - the stream reports an error other than an underrun;
  - the stream and the sink run at different rates;
  - no size is measured.
- A size that the device does not open is reported as unavailable. Every size opened on this Mac.
- In every run below, every size had 40 of 40 first pulls off the asking thread.

**The runs.** Four runs of every size, 10 s of silence each:
- idle, twice;
- loaded, twice. The load was 8 busy threads in the program (`VIBE_AUDIO_LOAD=8`) and a release build of the workspace with 4 jobs at once. The build started 20 s before the run and still ran at its end: each sample, taken every second through the run, counted 2 to 4 compilers running.

The two conditions are given apart, as the range over their two runs.

| Buffer | Frames per call | First pull off the asking thread, median (max), idle | The same, loaded | Call to device, computed by cpal | Request to sound, estimate: sum of the medians, idle / loaded | Gaps and underruns |
|---|---|---|---|---|---|---|
| The system's | 512 | 5.5-5.7 (11.2) ms | 5.3-6.3 (11.3) ms | 14.0 ms | 19-20 / 19-20 ms | 0 |
| 128 | 128 | 0.9-1.7 (2.9) ms | 1.4-1.6 (2.9) ms | 5.3 ms | 6-7 / 7 ms | 0 |
| 256 | 256 | 2.3-3.0 (5.8) ms | 2.9-3.1 (5.7) ms | 8.2 ms | 10-11 / 11 ms | 0 |
| **512** | 512 | 6.5 (11.4) ms | 5.7-6.3 (11.5) ms | 14.0 ms | **20 / 20 ms** | **0** |
| 1024 | 1024 | 14.3 (22.7) ms | 11.5-13.0 (22.4) ms | 25.6 ms | 40 / 37-39 ms | 0 |
| 2048 | 2048 | 33.6-34.3 (46.1) ms | 32.5-35.7 (45.5) ms | 48.8 ms | 82-83 / 81-85 ms | 0 |

- **The first pull.** It waited about half a buffer at the median and at most one buffer, which is 11.6 ms at 512 frames and 44.1 kHz. That is what a thread called once per buffer gives. At 512 frames, the medians of the four runs were 5.7 to 6.5 ms, against 14.0 ms computed by cpal.
- **"Call to device"** is computed by cpal, not measured. On CoreAudio, cpal 0.18 gives each call a time of play: the host time of the call, plus a fixed sum of the buffer's duration, the latency and the safety offset that the device reports. The median and the minimum shown are therefore that sum, about one buffer and 2.4 ms here. They say nothing about how much audio is actually queued, or when it leaves the speakers.
- **"Request to sound"** adds the medians of the two measurements, which come from different streams. It is an estimate. Neither the time at which the sound leaves the speakers nor the frame on screen is measured.
- **Gaps and underruns.** A gap is a call whose time of play, as cpal reports it, comes more than 1 ms after the end of the call before. Since cpal adds a fixed delay on CoreAudio, this checks the spacing of the host times of the calls. There was none, and the driver reported no underrun, at any size, in any run. This was with silence only: the engine's device thread also mixes and decodes, and that work is not in these runs.
- **128 and 256 frames against 512.** On this Mac they had no gap, where on Linux both had gaps under load. They would bring the estimate down from about 20 ms to 10-11 ms (256) or 6-7 ms (128). But they leave the device thread 5.8 ms or 2.9 ms for each call, against 11.6 ms at 512, and the engine's mixing in that time is not measured. This is one Mac and one device, with silence. So the default stays 512 frames, which is also the size the system chooses there.
- **The system's size can change within one program.** After a stream with a fixed size, a stream with the system's size got that size: 2048 frames after the stream of 2048, in a diagnostic run. The test opens the system's size first.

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
   - macOS: measured on one Mac with its built-in speakers (above). There was no gap at any size from 128 to 2048 frames, idle or loaded, with silence. The default stays 512 frames, the size that the system chooses there: a smaller one needs measurements with the engine's sounds and on other devices.
   - Windows: not measured. The device thread is called once per period of 10 ms whatever the size, and the size is the ring buffer: 512 frames would be about one period, with no margin; 1024 frames are two. It is measured when a Windows machine is there (#1373; issue #954 measured macOS and is closed).
2. **A game chooses the size** with `AudioSettings::device_buffer` (option 1): `DeviceBuffer::Frames(n)` or `DeviceBuffer::System`, the size that the system chooses. `Frames(0)` is the system's size.
3. **A size that the device does not take** gives the size that the system chooses, and the log says once: "The sound device does not take a buffer of N frames (the reason); it gets the size that the system chooses". When that fails too, the engine opens the device as before, with rodio's choice of size and devices.
4. `latency_of_each_device_buffer`, ignored by default, measures the sizes again on any machine.

## Consequences

- A sound from a file, or computed (ADR-0118), is heard about 36 ms after the frame that asks for it on the Linux machine measured, two frames at 60 frames a second, instead of 9.
- The device thread is called four times as often, every 10.7 ms. On a slow machine, or with many streamed sounds, the sound may have gaps; the game then sets 1024 frames, and the log shows the underruns (rodio writes each to the standard error).
- `AudioSettings` has a second field: code that writes the struct whole adds `..AudioSettings::default()`.
- Windows keeps a default that was not measured until #1373 measures it. macOS is measured on one Mac only.

## Not decided here

- A setting in the menu of a game, or a size chosen by the engine from the underruns it sees.
- The output device to use, when the system has more than one.
- The rate and the channels of the device: the engine takes those of the device.
