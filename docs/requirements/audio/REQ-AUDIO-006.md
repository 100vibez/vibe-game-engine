# REQ-AUDIO-006: The file of a sound is an asset of the stores, loaded on the loading threads

| Field | Value |
|---|---|
| ID | REQ-AUDIO-006 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #578; decision 5 of `docs/decisions/ADR-0013-assets.md`; the addition of issue #578 to `docs/decisions/ADR-0027-sound.md`; tracker #558 |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

The file that an `AudioSource` names SHALL be an asset of the stores of ADR-0013, with a handle and a load state, read and decoded on the loading threads within the budget of a frame, one asset for all the sources that name it, removed when no source uses it, and read from an asset pack, as REQ-ASSET-003 to REQ-ASSET-013 state for every asset.

## Rationale

The first audio work (issue #574, ADR-0027) read sounds outside the stores. A sound that is not streamed was read and decoded on the main thread, in the frame in which its source appeared, and kept until the app ended; the engine had no handle and no state for it. The levels of the demo game (tracker #558) start many sounds at once, and a frame must not stop while they are read. ADR-0013 names sound as one of the kinds of asset that its stores hold.

## Acceptance criteria

1. An entity whose `AudioSource` names a file gets a handle component with the handle of the name: of a decoded sound when the source is not streamed, and of a streamed sound when it is. A source whose name is empty gets none.
2. The store of each kind answers for the handle with loading, loaded or failed. A loaded decoded sound holds the samples of the whole file; a loaded streamed sound holds the bytes of the file. The events `AssetLoaded` and `AssetFailed` and the marks `WaitingForAssets` and `FailedAssets` follow the state.
3. The file is read and decoded on a thread that is not the one of the frames. While its reader has not returned, frames go on and the sound is loading. With a budget of zero, finished sounds become loaded one in each frame.
4. Sources that name one file, in one spelling or in several, share one asset, and its file is read once. A file that one source names streamed and another not streamed is two assets, one in each store.
5. A file that is missing or is not a WAV or Ogg Vorbis file makes the sound failed, with the reason, once; the file is not read again, and its source does not play.
6. A sound that no source names, and that no hold of `AssetHolds` keeps, leaves its store after `AssetRemovalWait`. A source that names it later makes it read again, and plays it.
7. The build step finds the files that the `AudioSource` components of scenes name, and a game that is given the pack plays those sounds from it, streamed and not streamed.

## Verification

Tests named `req_audio_006_*` in `crates/vibe-engine/tests/audio_assets.rs` and `crates/vibe-engine/tests/audio_asset_uses.rs`, with an app without a window, an offline sound output and files in memory behind a reader that the test can make wait. They need no sound device.

| Criterion | Test |
|---|---|
| 1 | `req_audio_006_a_source_gets_the_handle_of_its_sound` |
| 2, 5 | `req_audio_006_the_stores_answer_with_the_state_and_the_data_of_a_sound` |
| 3 | `req_audio_006_frames_go_on_while_a_sound_is_read`, `req_audio_006_a_budget_of_zero_takes_one_sound_in_each_frame` |
| 4 | `req_audio_006_sources_that_name_one_file_share_one_sound` |
| 6 | `req_audio_006_a_sound_that_no_source_uses_is_removed_and_read_again`, `req_audio_006_a_held_sound_stays_and_plays_at_once` |
| 7 | `req_audio_006_the_sounds_of_scenes_go_into_a_pack_and_play_from_it`, `req_audio_006_a_source_with_fields_left_out_is_found_for_the_pack` |

## Notes

### As built (issue #578)

- **The stores** are `Assets<Sound>` for sounds that are decoded whole and `Assets<StreamedSound>` for the files of streamed sounds. Both types are in `vibe-audio`; `AssetPlugin` of `vibe-engine` adds the stores and loads them, as it does for models, pictures and fonts. The handle component is `AudioSourceAssets`, with `sound()` and `stream()`.
- **Streaming** stays as ADR-0027 made it: the whole file is read into memory on a loading thread, and decoded on the thread of the sound device while it plays. The loading thread opens a decoder on the bytes, so a file that is not a sound fails before it is played. The addition to ADR-0027 says why streaming does not read the file in parts.
- **Sharing.** A playing sound holds the data of its store without a copy. A sound that is removed from its store while a voice plays it stays in memory until the voice ends; the use of the source keeps it in the store before that anyway.
- **The log.** A sound that fails is written to the log once, by the loading code, as for every asset (REQ-ASSET-008): "Failed to load the sound '...'".
- **Fields left out.** `AudioSource` takes the default of each field that its data leaves out (`#[serde(default)]`), as `Material`, `Skybox`, `TextOnScreen` and `TextInWorld` do, so the build step reads a scene entry as the spawner does.
- **Holds.** `Sound` and `StreamedSound` are kinds of `HeldAsset`, so a game can load the sounds of the next level before their sources exist.
