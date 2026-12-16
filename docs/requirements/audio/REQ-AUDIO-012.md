# REQ-AUDIO-012: At most a set number of sounds play at once, and the weakest gives way without a click

| Field | Value |
|---|---|
| ID | REQ-AUDIO-012 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #941: a gap of `docs/decisions/ADR-0027-sound.md`, made more needed by `docs/decisions/ADR-0118-sounds-computed-from-a-description.md` and `docs/decisions/ADR-0124-sounds-of-the-world-made-by-models.md` |
| Crates | `vibe-audio` |

## Requirement

The sound output SHALL play at most `AudioSettings::max_voices` sounds at once, paused ones included, with a default chosen by measuring the time that the thread of the sound device takes for one voice. When a sound is to start and every voice is taken, the sound that plays and is weakest SHALL give way: the lowest priority of its source, then the quietest as heard (its volume, its group, the master volume and its distance), then the oldest. A sound of the group `Music` SHALL never give way. A new sound that would be weaker than every sound that may give way SHALL not start. A sound that gives way SHALL fade out within a few milliseconds, without a step in the samples.

## Rationale

The output mixed every sound that a game started. Each voice costs the device thread time for each second of sound: a file about 0.9 ms through the library's path, a computed sound 1.4 to 3.3 ms (ADR-0118), the start of a hit on metal more (ADR-0124). A burst of pick-ups, or a pile of boxes that falls and makes tens of hits in a second (issue #977), could make the device thread miss a buffer, which is a gap in all the sound. A limit bounds that time. Which sound gives way decides what the player still hears: music and sounds that the game marks as important stay, and of the effects the one that is hardly heard goes first. Cutting a sound in the middle is a click, so it fades.

## Acceptance criteria

1. With `max_voices` 4, twelve sounds (files and `.vsound` files) started in one frame give 4 voices: the 4 loudest play, the others neither play nor wait. `AudioOutput::voices` never exceeds the limit. The default is `DEFAULT_MAX_VOICES`, and the default priority 0.
2. A sound of the group `Music` keeps its voice against effects of any priority and level, and takes the voice of an effect when it starts.
3. With the output full, a new sound takes the voice of the sound that is quietest as heard, with distance and volume counted; a new sound quieter than all does not start; a higher priority keeps its voice against a louder sound of a lower one; of equal sounds, the oldest gives way.
4. A sound that gives way fades out within 5 ms: no change from one sample to the next is larger than about a fiftieth of its level.
5. A sound that was refused does not start later by itself, and one that gave way, looped or not, does not play on: the entity neither plays nor waits, and the output is silent. `play` starts it again.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_audio_012_the_limit_holds_with_three_times_more_starts_in_one_frame`, `req_audio_012_the_default_limit_is_in_the_settings` in `crates/vibe-audio/tests/voice_limit.rs`; `free_voices_are_taken_and_then_the_loudest_new_sounds_start`, `sounds_of_one_frame_do_not_take_each_others_voices` in `crates/vibe-audio/src/limit.rs` |
| 2 | `req_audio_012_music_never_gives_way`; `music_never_gives_way_and_takes_the_voice_of_an_effect` in `crates/vibe-audio/src/limit.rs` |
| 3 | `req_audio_012_the_quietest_as_heard_gives_way_and_a_quieter_new_sound_does_not_start`; `of_equal_sounds_the_oldest_gives_way`, `a_higher_priority_wins_over_a_louder_sound` in `crates/vibe-audio/src/limit.rs` |
| 4 | `req_audio_012_a_sound_that_gives_way_fades_out_without_a_click`; `a_voice_that_fades_out_goes_down_in_a_straight_line_and_ends` in `crates/vibe-audio/src/voice.rs` |
| 5 | `req_audio_012_a_sound_that_was_refused_or_gave_way_does_not_play_on` |

## Notes

The cost of a voice is measured by `processor_time_of_a_voice_on_the_device_thread` in `crates/vibe-audio/src/cost.rs`, ignored by default; the numbers and the choice of the default are in `docs/systems/audio.md`, "How many sounds play at once".

The impacts of issue #977 start through the same path, so the limit applies to them: of a burst of hits, the quietest do not start. A sound that gave way does not come back when a voice is free; a looped sound that must not stop gets a higher priority.
