# ADR-0152: How a sound ended, and despawning its entity

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1209) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-AUDIO-013](../requirements/audio/REQ-AUDIO-013.md), issue #948 |

## Context

REQ-AUDIO-013 asks for two things: a game reads how the play of an `AudioSource` ended, and a source can opt into having its entity despawned one full update after the end. The requirement leaves three questions open, which its notes give to a design decision: the public interface, the setting on the source, and how a scene writes it.

`AudioOutput` already answers `is_playing` and `is_waiting` for an entity. The engine processes the requests of a source in `start_sources`, in the phase `Derive`, after the systems of the game. Criterion 6 asks that a component re-inserted without removal keep the current play, its end and its pending cleanup. It also asks that a source removed and added again be a new one.

## Options considered

1. **The end on `AudioOutput`, by entity.** `AudioOutput::ended(entity) -> Option<SoundEnd>` sits next to `is_playing` and `is_waiting`. The engine keeps the ends in the resource. A re-inserted component does not touch them, and the engine can forget them when the source goes.
2. **A component that the engine inserts.** For example `SoundEnded(SoundEnd)`, which a game could query with `Added`. The engine would insert and remove it through commands, so it is there only after the next sync. A re-inserted `AudioSource` would not affect it, but a replacement would have to remove it, and a game could insert or remove it itself.
3. **A field of `AudioSource`.** Writing it marks the component changed, which wakes the systems that watch it. A re-insert through the registry would overwrite it, contrary to criterion 6.

## Decision

Option 1.

- `pub enum SoundEnd { Finished, NoOutput, Failed, Refused, Displaced, LoopRanOut, Stopped }`, in `vibe-audio` and in the prelude of `vibe-engine`. `Failed` covers a load or decoding failure, a blank name, and a name that nothing loads.
- `AudioOutput::ended(&self, entity: Entity) -> Option<SoundEnd>`. The end stays until the next play, or until the source is removed or replaced.
- `AudioSource::despawned_when_ended: bool`, default `false`, with the builder `despawning_when_ended()`. A scene writes it as a field of `AudioSource`, as it writes the others. A scene that leaves it out keeps the entity.
- Each play takes the setting when `play` or autoplay is processed. The engine keeps it in the resource with the play.
- A new system, `despawn_ended`, runs in `AudioSystems` after `start_sources`. It despawns, with commands, the entities whose play ended in an earlier run of the sound systems and that asked for it. A play requested in that frame is processed first and forgets the end, so it keeps the entity. After its despawns are applied, a second system, `forget_sourceless`, stops the sounds and forgets the waits and ends of the entities that no longer have a source, a child taken with its ancestor too. It runs before the new sounds ask for voices, so a sound without a source holds no voice and gets no end. A replacement is a source that `start_sources` finds added. It stops the old play and forgets the end before it follows its own request or autoplay.

## Consequences

- A game reads the end of a sound with the same resource that tells whether it plays. A temporary effect no longer needs a timer of the game.
- The end of a sound that the game stops is `Stopped`, not `Finished`. A game that waits for `Finished` does not advance on a stop or a failure.
- The decoders that the engine uses report errors only when they start. A file that is cut short mid-stream ends as `Finished`.
- Whether the end covers a whole piece of music is settled with #939. Runtime deactivation (#908) and the platformer's use of the setting are later work.
