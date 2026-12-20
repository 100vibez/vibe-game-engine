# REQ-AUDIO-008: The sound device gets a small buffer by default, and a game can choose its size

| Field | Value |
|---|---|
| ID | REQ-AUDIO-008 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #940, from the study of issue #930 (`docs/decisions/ADR-0118-sounds-computed-from-a-description.md`, "Latency"); `docs/decisions/ADR-0122-the-buffer-of-the-sound-device.md` |
| Crates | `vibe-audio` |

## Requirement

The sound output SHALL ask the device for a buffer small enough that a sound is heard within about 40 ms of the frame that asks for it, where this was measured, without gaps in the sound while the machine is busy. A game SHALL be able to choose another number of frames, or the size that the system chooses. A size that the device does not take SHALL give the size that the system chooses, with one line in the log, and the sounds SHALL play.

## Rationale

The engine asked for the buffer that rodio chooses, 50 ms rounded to a power of two: 2048 frames at 48 kHz. The driver keeps about three buffers queued, so a sound was heard about 154 ms after its request, some 9 frames at 60 frames a second: a jump is heard after the character has left the ground. A smaller buffer leaves the device thread less time when the machine is busy, so the size is chosen by measurement, and a game that needs more margin, or less latency, chooses its own.

## Acceptance criteria

1. With the default settings, the device is asked for `DEFAULT_DEVICE_BUFFER` frames: 512 on Linux and macOS, 1024 on Windows and other systems.
2. `AudioSettings::device_buffer` reaches the device: `DeviceBuffer::Frames(n)` asks for `n` frames, `DeviceBuffer::System` and `Frames(0)` for the size that the system chooses.
3. With a size that the device does not take, the output is the device, the sounds play, and the log says so once.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_audio_008_the_device_buffer_of_the_settings_reaches_the_stream` in `crates/vibe-audio/src/output.rs` |
| 3 | `req_audio_008_a_buffer_that_the_device_does_not_take_gives_the_size_of_the_system` in `crates/vibe-audio/tests/device_buffer.rs` |

## Notes

The test of criterion 3 opens the device of the machine that runs it, with sounds of volume 0, and asks for 2^24 frames. Without a device, as in CI, it checks nothing more; on Windows, which takes any size, it does not look for the line in the log.

The latency and the gaps are measured by `latency_of_each_device_buffer` in `crates/vibe-audio/tests/latency.rs`, which is ignored by default: it needs a sound device and takes about two minutes. The numbers of Linux, and of one Mac (issue #954), are in ADR-0122 and in `docs/systems/audio.md`, "The output". The default of Windows is not measured yet (issue #954).
