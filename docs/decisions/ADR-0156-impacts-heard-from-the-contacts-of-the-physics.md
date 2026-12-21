# ADR-0156: Impacts heard from the contacts of the physics

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1215) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | Issue #977, [REQ-AUDIO-014](../requirements/audio/REQ-AUDIO-014.md); step 3 of [ADR-0124](ADR-0124-sounds-of-the-world-made-by-models.md). Builds on REQ-PHYS-032 (`ContactImpact`), REQ-AUDIO-010 (the hit on a surface), REQ-AUDIO-011 (a computed sound through the voice of a file) and REQ-AUDIO-012 (the limit on sounds) |

## Context

REQ-AUDIO-014 says what is heard when things collide: one hit per pair within 30 ms of simulated time, held to the end of its window and played as its loudest contact, a voice for each side with a loaded `Surface`, at a speed from the impulse and a size from the collider, placed at the contact, cut when it is 40 dB below the loudest hit of its step, under the limit on sounds at a priority below the default, the same at any frame rate. Its Notes leave five things to this record: the names and the place of the system, the mark of criterion 2, how a game changes the priority, group, volume and distances of impacts, how the strength is found, and how tests read the hits.

## Decision

1. **The place.** `ImpactSoundsPlugin` in `vibe-engine` (`src/impact_sounds.rs`), part of `DefaultPlugins`. Its systems run in the fixed step, after the physics of both dimensions (`PhysicsSystems::Dim3` and `Dim2`), one after the other: a counter of steps, the contacts of the 3D physics, the contacts of the 2D physics (feature `physics-2d`), and the release. The engine crate holds them because they read both the physics and the loaded surfaces; `vibe-audio` does not depend on the physics.
2. **The window, in steps.** A contact opens the window of its pair, which holds the steps that start less than 30 ms after its first: `(30 ms − 1 ns) / step` more steps. Each contact of the pair in the window is compared by its level as it is heard when the contact comes; the first of the loudest wins. The hit is released in the last step of the window. The hits released in a step are ordered by their pair. The levels of their winners are taken again as the listener hears them at the release, and those more than 40 dB below the loudest of them are dropped, so a listener that moved during the window is heard from where it is.
3. **The voices.** A released hit gives `vibe-audio` an `ImpactSound` for each side that sounds: the `ImpactDescription` of its surface, the `Hit` and the point. `ImpactVoices`, a resource, carries them to the systems of sound, which admit them with the sources of the frame under the limit, after the sources, and open the output for the first hit as for the first source. A voice of a hit is a computed sound (`Computed`, ADR-0118) on a `Voice` of its own, not an entity: it is placed as a spatial `AudioSource::default()` of the group `Effects` at the point and is not moved after.
4. **Size and speed.** `PhysicsWorld::collider_body` gives whether a collider moves, one over the mass of its body when the body is dynamic, and its size: the largest extent of its shape's box, with the scale. Speed is the impulse times the sum of one over the masses, kept from 0 to `Hit::FASTEST` (15 m/s), the range of REQ-AUDIO-010, in the hit and its event. A collider that does not move sounds at the reference size of its surface.
5. **The strength** of a voice is the peak of the first 50 ms of its samples at 48 kHz (`ImpactDescription::strength`), computed once when the contact is heard. For the four shipped surfaces it is within 1 dB of the peak of the whole hit (unit test `req_audio_014_the_strength_is_the_peak_of_the_hit` in `crates/vibe-audio/src/impacts.rs`). Its level is the strength times `level_of` its gains.
6. **The limit.** A voice of a hit has the rank `{kept: false, priority: IMPACT_PRIORITY (−1), level}`. `admit` of REQ-AUDIO-012 is made generic over what names a sound, so sources and hits share one decision.
7. **Seeds.** `impact_seed(first step, pair, entity)` mixes them with the seed of the output through the synth's generator, eight bytes at a time. The hasher of the standard library is not used because it does not promise the same numbers in another release.
8. **The mark of criterion 2** is the component `ImpactsByGame`. A pair with it on either side is not heard.
9. **Settings.** In this step, a game does not change the priority, group, volume or distances of impacts: they are those of the criteria. A game that wants others marks the pair and plays its own sounds. The volume of `Effects` applies to them.
10. **What tests read.** The event `ImpactHit` says what was released: the pair, the first step, the step of release, the number of contacts, the point, the speed, and for each voice the entity, its `ImpactSound` and its level. `AudioOutput::impacts` gives the hits whose voices play.

## Options not taken

- **A component per hit**, an entity with an `AudioSource` for each voice. It would reuse the code of sources, but spawn and despawn an entity for each of tens of hits a second, and the voice of a hit has no state that the game reads.
- **Systems in `vibe-audio`.** It would have to depend on both physics crates.
- **Settings for impacts** (a resource with priority, group, volume, distances). The criteria do not ask for them; they can be added when a game needs them.

## Consequences

- A game with `DefaultPlugins`, a collider that asks for impact events and a `Surface` hears its collisions without more code.
- Each heard contact computes up to two strengths on the thread of the game: at most 2,400 samples a voice (50 ms at 48 kHz), 4,800 a contact. The contacts are few, as the threshold of REQ-PHYS-032 keeps them.
- **The order of a pair is that of `Entity`: generation, then index.** Criterion 10 originally said index, then generation, and the two agree while no place of an entity has been used again. The engine cannot follow the criterion exactly through `vibe_core::ecs`: `Entity` gives neither its index nor its generation, only its order, and its text (`Debug`, `Display`) is that of the library of the ECS, which the border does not promise to keep. Reading them would need a new public method on `Entity` in `vibe-ecs`, the border to the library ([ADR-0012](ADR-0012-ecs-border.md)), which this step does not change. The order is still the same in every run of the same input, which is what criterion 10 is for. This pull request amends criterion 10 to the order of `Entity`.

## Public names

Choices for the owner; alternatives in brackets.

- `ImpactSoundsPlugin` (`ImpactsPlugin`, `CollisionSoundsPlugin`).
- `ImpactHit` and `ImpactHitVoice` (`HitReleased`, `ImpactPlayed`).
- `ImpactsByGame` (`VoicedByGame`, `NoComputedImpacts`).
- `ImpactSound`, `ImpactVoices`, `IMPACT_PRIORITY`, `impact_seed`, `AudioOutput::impacts`, `ImpactDescription::strength`.
- `PhysicsWorld::collider_body` and `ColliderBody` (`collider_mass`, `ColliderMotion`).
