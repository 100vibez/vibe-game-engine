# REQ-AUDIO-023: The values of a sound of the world that the game changes reach its voice while it plays and move without a click

| Field | Value |
|---|---|
| ID | REQ-AUDIO-023 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #978; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), decision, point 6 (study #973), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/978#issuecomment-7897072885) |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

A game SHALL be able to change the values of the rain (REQ-AUDIO-021) and of the wind (REQ-AUDIO-022) in any frame while their voices play.
- **Reaching the voice.** At the start of each buffer that the output mixes, the voice SHALL take the values of the latest frame written before that buffer, all from that same frame. Values that a later frame overwrote before the buffer SHALL not be used. The thread of the sound device SHALL read the values without waiting for the game.
- **The glide.** Each value SHALL glide from where it is to its new value, at a bounded rate, so that a jump is not heard as a click.
- **Starting and stopping.** A voice SHALL start from silence. It SHALL fade out when its component is removed, as a sound that gives way does (REQ-AUDIO-012, criterion 4).
- **The limit.** The voice SHALL be subject to the limit on sounds (REQ-AUDIO-012) as any other.
- **Repeatable.** The same values written in the same frames, with the same frames between the buffers and the same seeds, SHALL give the same samples.

## Rationale

ADR-0124 decides that rain, wind, flowing water and fire are components with a few numbers that the game sets, and that "their voices read them through atomics" (decision, point 6). Their values are the state of the game, not a design ("How a game describes them"), so they change while the voice plays. Issue #978 asks that they "move smoothly (no step is heard)".

**What the output does today.**
- **Gains.** The engine writes the gains of a voice in the frame, and the device thread reads them for each sample and moves to them by a step of 1/(`GAIN_TIME` × rate) of the distance left, with `GAIN_TIME` = 5 ms (`crates/vibe-audio/src/voice.rs`).
- **Frames and buffers.** The game and the device do not keep step. At 120 frames a second and buffers of 512 frames at 48 kHz (10.7 ms), one buffer can follow one or two frames. So the voice takes the values that are current when its buffer starts, and the values of one frame are taken together, so that a speed and a gustiness written together are never split.

A level or the centre of a filter that jumps from one sample to the next is a click. REQ-AUDIO-009, criterion 3, bounds envelopes for that reason, and REQ-AUDIO-012, criterion 4, does the same for a sound that gives way.

**Why the tests read the glided values.** The samples of rain and wind are noise, and from one sample to the next, noise moves by as much as a click would. A click is therefore found in the values as the voice glides them. The fade is found in the gain of the voice, which the tests of REQ-AUDIO-012 also read with a sound of a constant level (`crates/vibe-audio/tests/voice_limit.rs`). The gusts of the wind move on their own while a value glides, so the glide is checked apart from them.

This requirement is the part that rain and wind share, and that water and fire (#980) will share, so that each of them does not say it again.

## Acceptance criteria

The tests render through the offline output, at 48 kHz in buffers of 512 frames, without a sound device. They choose which frames run before each buffer, and the seeds. "The glided value" is a value of the game as the voice glides it, as the voice reports it to a test. Thresholds marked (proposed) are chosen by this proposal, not taken from the study.

1. **The latest values of the frame, whole.**
   - With three frames before one buffer, writing a speed of 5, then 10, then 15 m/s, the glided speed in that buffer moves toward 15 m/s, and never toward 10.
   - A speed and a gustiness written in one frame reach the voice in the same buffer.
   - A value written after a buffer started reaches the next buffer, not that one.
   - The tests check this on what the voice receives, not only on the samples: a change that is not heard, such as the gustiness of wind at 0 m/s, still arrives.
2. **The glide of a value, bounded.**
   - The bound applies to the value as the voice glides it: the drops a second, the speed, the gustiness. It does not apply to what the model adds on top, such as the gusts of the wind, which REQ-AUDIO-022 bounds.
   - After a jump from a to b, the glided value changes by at most |b − a| / (0.005 × the sample rate in Hz) from one sample to the next. That is the step of the gains of a voice, so a jump takes at least 5 ms.
   - A layer that the model turns on at a threshold of a value does not step when the glided value crosses it. That is REQ-AUDIO-021, criterion 2, for the rumble of the rain, and REQ-AUDIO-022, criterion 4, for the leaves of the wind.
   - The jumps tested:
     - the rain from 0 to 10,000 drops a second and back;
     - the wind from 0 to 20 m/s and back;
     - the gustiness from 0 to 1 and back, at 10 m/s.
3. **The glide arrives, and starts again from where it is.**
   - If the new value is held, the glided value is within 1 % of |b − a| of b 50 ms after the buffer that took the jump. This holds when b is 0.
   - A jump that comes while a glide runs starts a new glide from the glided value of that moment, not from the old target. The test jumps from 0 to 20 m/s and, 2 ms later, back to 0. This is a unit test of the glide: it gives the values at chosen samples, not through frames and buffers of 512 frames (10.7 ms at 48 kHz), in which the two writes would reach the voice in different buffers. The glided speed never goes above the value it had when the second jump arrived, and it then falls to 0 as in this criterion.
   - Values written in one frame glide together, from the same buffer.
4. **Nothing changes, nothing moves.** With the same seeds and frames, a render in which the game writes, in every frame, the values that the voice already has gives the same samples as a render in which the game writes nothing.
5. **Reading without waiting.**
   - **Inspection.** The device thread reads the values without a lock that the game thread holds, as it reads the gains of a voice.
   - **Test.** Writing new values in every frame for 10 s gives finite samples, and glided values that keep criteria 2 and 3.
6. **Start and stop.** These are checked on the gain of the voice, as the test of REQ-AUDIO-012, criterion 4, does with a sound of a constant level.
   - **Start.** The gain of a new voice starts at 0 and rises as the gains of a voice do.
   - **Removal.** When the component is removed while the voice plays, the voice fades out as a sound that gives way does (REQ-AUDIO-012, criterion 4).
     - Its gain falls to 0 within 5 ms, with no change from one sample to the next larger than about a fiftieth of its level.
     - The fade starts in the first buffer after the frame of the removal (criterion 1), so it is heard up to one buffer later.
     - Removing a source today stops its sound at once (`AudioOutput::stop`). For rain and wind, removal fades instead.
   - **The voice is freed at once.** From the frame of its removal, the voice no longer counts in `AudioOutput::voices` or in `AudioSettings::max_voices`. A fading voice counts in neither, as a sound that gives way does (`AudioOutput::give_way`).
   - **Removed before any buffer.** A component that is removed before the voice mixed any buffer gives no sample and leaves no voice.
   - **Added again while fading.** A component added again to the entity while the old voice fades asks for a new voice, which the limit admits as any new sound (REQ-AUDIO-012). If admitted, it starts from 0, with a new seed (REQ-AUDIO-011, criterion 3), and the old one ends its fade. With `max_voices` 1 and no other sound, the new voice is admitted in the frame in which the component is added again. `AudioOutput::voices` is then 1 while the old one fades.
7. **The limit on sounds.** A voice of rain or wind ranks and gives way as any source of its group and priority.
   - **Refused.** A voice that the limit refuses does not start.
   - **Given way.** A voice that gives way fades out as in criterion 6, and its slot is free in that frame.
   - **No restart.** In neither case does the voice start again by itself while its component stays (REQ-AUDIO-012, criterion 5). The component keeps its values. Starting it again is what REQ-AUDIO-012 lets a game do for any source, and how is chosen at G3.
8. **The same schedule, the same samples.** Two runs give the same samples when they have:
   - the same seeds;
   - the same values written in the same frames;
   - the same frames run before each buffer.

## Verification

The unit tests in `crates/vibe-audio/src/weather/samples/tests.rs` also read the stereo source directly. They check a silent gustiness change, writes inside a buffer, repeated interruptions, the gain from the first sample through removal, and the rumble and leaves crossing their thresholds. The device reads one atomic word at each block boundary. The filters and glides belong to the voice.

- **Unit tests of the glide,** in `crates/vibe-audio/src/`. They run for each pull request (`cargo nextest run --all-features --profile pr --lib --test editor` in `.github/workflows/ci.yml`), and alone with `cargo test -p vibe-audio --lib req_audio_023`.
- **Integration tests through the offline output,** in `crates/vibe-audio/tests/rain_and_wind.rs`. Pull requests do not run them: the workflow "Full tests" does (`cargo nextest run --all-features` in `.github/workflows/full-tests.yml`), and alone `cargo test -p vibe-audio --test rain_and_wind`.

| Criterion | Test | Where |
|---|---|---|
| 1 | `req_audio_023_the_voice_takes_the_latest_whole_values_at_each_buffer` | offline output |
| 2 | `req_audio_023_a_jump_of_a_value_glides_no_faster_than_the_gains` | unit |
| 3 | `req_audio_023_a_glide_arrives_and_starts_again_from_where_it_is` | unit |
| 4 | `req_audio_023_values_that_do_not_change_change_nothing` | offline output |
| 5 | The inspection, and `req_audio_023_values_written_in_every_frame_stay_smooth` | offline output |
| 6 | `req_audio_023_a_voice_starts_from_silence_and_fades_out_when_removed`, `req_audio_023_a_component_removed_before_its_first_buffer_leaves_nothing`, `req_audio_023_a_component_added_again_while_fading_is_admitted_as_a_new_sound` | offline output |
| 7 | `req_audio_023_rain_and_wind_follow_the_limit_on_sounds` | offline output |
| 8 | `req_audio_023_the_same_schedule_gives_the_same_samples` | offline output |

## Notes

- **Design.** [ADR-0158](../../decisions/ADR-0158-rain-and-wind-voices.md) describes the components, the voice and its checks.
- **Scope.** This requirement covers rain and wind. Water and fire (#980) share its voice rules under REQ-AUDIO-028 and REQ-AUDIO-029. Music has its own controls (#939).
