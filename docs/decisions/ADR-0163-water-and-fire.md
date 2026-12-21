# ADR-0163: Water and fire through the shared sound limit

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | Issue #980, [REQ-AUDIO-027](../requirements/audio/REQ-AUDIO-027.md), [REQ-AUDIO-028](../requirements/audio/REQ-AUDIO-028.md), [REQ-AUDIO-029](../requirements/audio/REQ-AUDIO-029.md); step 6 of [ADR-0124](ADR-0124-sounds-of-the-world-made-by-models.md) |

## Context

The sounds of a water impact, drips, a stream, water poured into a vessel and a fire follow the study. Impacts already share a contact window, an admission decision and a seed. Rain and wind already have a source that reads a pair of controls together between buffers, glides to them, and keeps or loses a voice under the sound limit.

## Decision

- A water impact uses `[impact]` with `modes = "water"`, a reference `size` and `volume`. Solid fields are invalid in a TOML water surface, and the parser reports the field's line. Direct JSON deserialization accepts solid fields and water playback ignores them. Serializing a water description writes those three fields. The existing `ImpactDescription` and `ImpactVoice` give a splash with a noise attack and four overlapping rising bubbles instead of the solid bank. The first 50 ms of the splash are measured at 48 kHz to estimate its peak for ranking each candidate hit. The device computes the admitted sound from the same description, seed, speed and size. A static water collider takes the striking collider's size. Moving water uses its own size.
- `DripSound { drops_per_second }`, `StreamSound { flow }`, `PourSound { flow, fill }` and `FireSound { size }` each request one voice. Their priority and placement use the defaults of a spatial Effects source. The existing weather entries retain refused sounds until removal, and use the same voice limit, holds, buffer controls and fades. Both fields of a pour travel in the same atomic word. The existing spatial voice mixes the fields to mono.
- The device computes the continuous models sample by sample. Bubbles have the study's frequency, decay and pitch rise, and a short attack. A field uses a preallocated bank of at most 256 bubbles. Fire uses independent sides with one shared cluster curve and a bank of at most 32 clicks per side. These limits prevent allocation in the mixer. When a bank is full, a new event is missed. Rates, intervals, pitch and envelope are tested independently of playback. The controls retain their last valid targets; changing one does not restart a model.
- The first renders use fixed seeds and gains; listening changes belong to a later tuning pass. The cost test reports time averaged over buffers. The peak time of a buffer is a separate measurement.

## Options considered

- Start a separate entity and voice for each bubble, drip or crackle. This would count the parts of a sound against the limit, and the game thread would have to schedule every event.
- Make the continuous sounds by concatenating short recordings. Changes of flow and fill would need a different interpolation and scheduling path; the study's events could not be reproduced bit for bit from their own seeds.
- Keep a separate admission path for water and fire. This would duplicate the lifecycle already used by weather sounds, including the edge cases for removed and suspended entities.

## Consequences

The water impact's strength costs time on the game thread for each contact candidate. The continuous voices cost time on the device thread in proportion to the rings and clicks that are active. The first measured mean for 32 full streams is 10.14 ms per 10.7 ms buffer; for 32 full pours it is 9.20 ms. Peak buffer time was not measured. Games with many such emitters can set a lower voice limit. See [the audio guide](../systems/audio.md#how-many-sounds-play-at-once). Fire and the stream have two independent fields even though placement uses their mono average. No new dependency.
