# REQ-DEMO-007: The demo keeps the right sounds playing across changes of scene

| Field | Value |
|---|---|
| ID | REQ-DEMO-007 |
| Area | Demo |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #910, demo roadmap M3 |
| Crates | `vibe-demo`, `vibe-audio` |

## Requirement

The demo SHALL play its credited recordings according to the current scene and menu state, with one non-spatial background for the main menu or playable level.

## Rationale

The proposed main menu looks over the Courtyard. Music should distinguish it from playing there. In the dark Archive the room sound should stay in place as the player turns towards a lamp.

## Acceptance criteria

1. Entering the main menu starts repeating music in Music, without Courtyard ambience. Leaving stops it. Returning starts one copy. Direct level starts skip the music.
2. In Effects, play outdoor ambience throughout the Courtyard, indoor ambience throughout the Archive and wind throughout the Tower, including the summit. With output, ready content, audible settings and available voices, each background repeats beyond its duration. Position and orientation of the listener change neither channel.
3. Opening pause keeps the background playing at its current position. Let world effects already playing finish at their frozen locations. Cancel pending world cues and start none during pause. Resume without replay or catch-up. Menu feedback works throughout pause.
4. During loading, failure and retry keep the outgoing background, including a load still pending for it. Apply the same world effect rule as in pause. The destination is silent until handover. On failure discard destination audio and late results. Retry does not restart the outgoing loop.
5. On successful handover stop all outgoing world sounds and the background, cancel their pending starts and ignore late completions even on restart with identical entity IDs. Start the new background once ready. A menu effect already playing can finish across a screen change. Discard pending feedback on leaving its screen. An accepted selection with a ready sound starts before the switch. End keeps no outgoing background. Quit cancels all other audio and follows REQ-DEMO-006. For forced stops with an active output (blocked on the engine work below), allow only a fade to silence within 5 ms after cancellation. Do not cut a nonzero signal abruptly.
6. Respect REQ-AUDIO-012. Music keeps its protection. Rank level ambience above gameplay one-shots and below menu feedback. A burst of box hits cannot evict ambience. A refused or displaced one-shot never retries. Once a voice is free again, restore a refused or displaced current background once from its start, without reviving a departed one. Muting alone never stops a loop. Recovery after eviction may leave a gap and restarts the recording.
7. For this delivery use recordings for all cues and backgrounds. Every recording, including actions and music, must come through `scripts/fetch_demo_content.py` with its CC0 source and checksum in `scripts/fetch_demo_content.json` and source, author, licence and additional credits in `demo/project/CREDITS.md`.
8. Without a device or with missing or damaged audio, continue silently for unavailable sounds. Report missing output once (REQ-AUDIO-005) and a failed asset once per path per run. Never wait for audio to advance gameplay, hand over or retry a level. The same recorded inputs give the same gameplay milestones and final poses at equal gameplay steps.

## Verification

Plan `req_demo_007_*` tests under `demo/game/tests`.

- For 1–5 drive #909 entry, direct start, pause, Resume, Restart, return, exit and each change of level. Use distinct short recordings, count starts and voices and compare offline samples across two boundaries, listener poses and pause. Stall and fail a change, retry, return to Menu and quit separately. Hold loads across each boundary including a same-ID restart. Distinguish menu feedback, outgoing effects and late loads in the samples. Use a steady nonzero test signal. Force a stop by explicit cancellation, by despawning the outgoing entity during handover and by Quit in separate runs. Check both channels of the outgoing voice in isolation, including same-ID replacement. Check silence within 5 ms and no adjacent sample step larger than 2% of its level at 48 kHz. Listen for clicks on actual stops.
- For 6–8, with four voices, burst 20 hits over ambience and check the loop continues with at most three hits. Repeat over title music. With one voice force ambience displacement and refusal with higher priority feedback. Free a slot before and after handover in separate runs. Check recovery without duplicates. Replay `demo/game/tests/playthrough.rs` with normal offline output, no device, delayed loads, missing and corrupt files. Compare gameplay, count warnings and check that working sounds still play with a failed file.
- Run routine tests with controlled fixtures. Separately run `python3 scripts/fetch_demo_content.py`, compare each selected path, checksum and credit, and repeat the offline cue and background checks with actual content in unpacked and standalone games. Allow up to 30 seconds for loading in tests while advancing frames. Fail on timeout, missing cues or silence at audible settings.
- The fixture handoff of REQ-DEMO-006 and isolated volume tests can precede #911 and #912. Repeat against their real levels and the menus of #909. With #913, a person plays all three levels with sound once, including menu actions, both volume controls and End. Record revision, device, route, cues heard and issues for each missing, misplaced, distorted or poorly balanced sound or audible seam on #910. Keep verification open until the real route and listening checks are complete.

## Notes

**Engine dependency for criterion 5.** The forced-stop fade is blocked until a separate engine requirement for cancellation and despawn is accepted, the G3 design is approved and the engine support is implemented and tested. Today stop and despawn cut the voice (`docs/systems/audio.md`, `crates/vibe-audio/src/output.rs`). REQ-AUDIO-012 fades displaced voices only. Ordinary gain smoothing in `crates/vibe-audio/src/voice.rs` leaves about 37% after 5 ms. Neither path meets the forced-stop requirement. This dependency also applies to the cancellation of other sounds on Quit. It is separate from synthesis.

**Decision for G2.** Issue #910 asks for fetched sounds. The Sound row of #1092 keeps new synthesis off the demo's critical path. We propose credited recordings for this delivery. This costs downloads, loop editing and more variants to avoid repetition. It lets levels proceed without #977, #978 or #979.

The study #930 led to ADR-0118. ADR-0124 allows files for steps in a `.vsurface` description. Its final verdict prefers models first for impacts and steps (even on wood and grass) and models for wind. The engine tracker #803 is closed. The physics example #982 is separate. The alternative at G2 is to wait for model playback, gaining more variation at the cost of those dependencies and an amendment to #910's source rule. A later approved change could substitute them without changing the action, placement or level rules. It would need to record the model source, author, licence and settings and repeat the sound checks. This demo choice awaits acceptance.

Of the 28 Ogg files listed at `7e714a48`, 17 are by Kenney and nine by rubberduck (REQ-DEMO-006). The other two are in `Sounds/Ambient` under `Content/Fetched`. The manifest assigns the Courtyard `birds_and_wind.ogg` by Spring Spring with birds by isaiah658, syncopika and pauliuw. It assigns the Archive `dungeon_ambience.ogg` by JaggedStone. The manifest has no dedicated Tower wind or main menu music. Source and credit both before verifying the game. The Room is a temporary destination, not evidence for the Archive.
