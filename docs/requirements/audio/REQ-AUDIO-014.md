# REQ-AUDIO-014: Things that collide are heard, each by its surface, once per hit, within the limit on sounds

| Field | Value |
|---|---|
| ID | REQ-AUDIO-014 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #977; [ADR-0124](../../decisions/ADR-0124-sounds-of-the-world-made-by-models.md), step 3 (study #973), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/977#issuecomment-7897072561) |
| Crates | `vibe-engine`, `vibe-audio` |

## Requirement

The engine SHALL play an impact for the `ContactImpact` events that the physics sends (REQ-PHYS-032), in 3D and in 2D.
- **One hit per pair.** The contacts of one pair within 30 ms of simulated time SHALL be one hit. The hit SHALL be played once, as its loudest contact, when its window closes.
- **Voices.** Each of the two entities that has a `Surface` whose file is loaded SHALL sound as the hit of REQ-AUDIO-010 on its surface, through the voice of a computed sound (REQ-AUDIO-011). An entity without one SHALL be silent, and so SHALL both entities of a pair that the game voices itself.
- **Speed.** The speed of the hit SHALL be the impulse through the masses of the bodies that move.
- **Size.** The size SHALL be that of the entity's collider, except that a static pool uses the striking collider's size. The size SHALL stay within the range of the sounding surface.
- **Place.** The voice SHALL be placed at the point of the contact, and heard as a placed sound of the group `Effects`.
- **Quiet hits.** A hit far quieter than the loudest hit released in the same physics step SHALL not be played.
- **The limit.** The voices of impacts SHALL obey the limit on sounds (REQ-AUDIO-012) at a priority below the default of a source, with a level that counts the strength of each voice.
- **Repeatable.** The physics steps SHALL determine which contacts form each hit, the winner, the release step, the seed and the quiet hits dropped. The voice limit of REQ-AUDIO-012 SHALL still apply per frame.

## Rationale

Steps 1 and 2 of ADR-0124 are on `develop`:
- The physics sends a `ContactImpact` for a contact that starts with force (#975, REQ-PHYS-032).
- `vibe-audio` computes the hit on a surface from a `.vsurface` file, a speed, a size and a seed (#976, REQ-AUDIO-010).
- A computed sound plays through the same voice as a file (#938, REQ-AUDIO-011).
- The output has a limit on sounds (#941, REQ-AUDIO-012).

Nothing joins them yet, so a game with physics is silent when things collide. Step 3 joins them as ADR-0124 decides (its decision, point 4).

The choices that this step has to make, and why:
- **One hit, held to the end of its window.** A box that lands on its edge and then on its face makes two events (REQ-PHYS-032, criterion 4), and a contact can chatter in the next steps. ADR-0124 makes the contacts of a pair within about 30 ms one hit, the loudest.
  - **Holding the hit until its window closes** plays one attack, that of the loudest contact. It adds the steps of the window after the first contact: one step of 16.7 ms at the default of 1/60 s, and three of 8.3 ms (25 ms) at 1/120 s; never 30 ms.
  - **Starting the first contact at once** and replacing it by a louder one would avoid that delay. But the louder one, up to 30 ms later, is a second attack that the fade of REQ-AUDIO-012 cannot hide, so the pair is heard twice. That is against the one hit of ADR-0124 and issue #977, so it would need the owner's decision.
  - For scale: from a request to the sound, the default buffer takes 36 ms on Linux, the only system measured (`docs/systems/audio.md`, "The buffer of the device").
- **Steps and frames.** A frame runs zero to eight steps (`FixedTime::max_steps`).
  - **In steps.** The window, the winner, the release and the seed are counted in steps of the physics. In frames, they would change with the rate of the display.
  - **Cutoff by step.** Compare hits released in the same physics step. Changing how many steps run in a frame cannot change this comparison. The limit on voices still applies in each frame (criteria 9–10).
- **Seeds of their own.** The output draws a seed only for a sound that it admits (`AudioOutput::start`), so seeds drawn from it would change with every admission. A hit's seed is made from the seed of the output, its step and its pair instead. It is then the same whatever is admitted around it.
- **The impulse is the measure** (ADR-0124, "What drives each model", and the maintainer's answer 2). Divided through the masses that move, it becomes the speed that the model takes. A heavy box and a light one at the same speed then sound at the same speed. They do not sound the same, because each sounds at its own size.
- **A floor sounds at the reference size of its surface.** A static collider does not move as a whole when it is struck, and its extent (a floor of 100 m) says nothing about what rings. A static pool instead sounds at the size of the object striking it (REQ-AUDIO-027). Each size is kept between a quarter and four times the reference size of its surface. That is the range in which REQ-AUDIO-010, criterion 4, keeps the shipped surfaces below −1 dBFS.
- **A priority below the default.** A pile of boxes makes tens of hits in a second (ADR-0124, "Measurements"). At a priority below the default, the hits use the free voices and give way to every sound of the game that keeps the default priority, music included. They never take a voice from such a sound. Of the hits themselves, the quietest gives way first, as ADR-0124 asks.
- **The strength counts.** The limit ranks a sound by the gains with which it is heard (`level_of` in `crates/vibe-audio/src/limit.rs`). Both voices of one hit, and two hits at one place, would then tie. The level of a voice of an impact therefore counts its strength.

## Acceptance criteria

The floor is a static box with its top at y = 0, gravity 9.81 m/s², steps of 1/60 s and restitution 0, unless a criterion says otherwise.
- **Masses.** Each body has the density that gives the mass stated: a box of 0.4 m and 1 kg has a density of 15.625 kg/m³. At the default density of 1 kg/m³, a box of 0.4 m dropped from 1 m pushes with about 0.29 N·s, below the threshold, and is not heard.
- **Asking.** "Asks" means `impact_events` with a threshold of 0.5 N·s (REQ-PHYS-032).
- **Timing.** The tests drive the fixed step and the frames themselves, and listen through the offline output, without a sound device.
- **Levels.** The **strength** of a voice is the peak of the samples that REQ-AUDIO-010 or REQ-AUDIO-027 computes for its surface, speed, size and seed, or an estimate within 1 dB of it. Its **level** is its strength times the gain with which it is heard (`level_of`). The level of a hit is the largest level of its voices.

1. **Which entities sound.**
   - A wood box of 0.4 m and 1 kg that asks, dropped from 1 m onto a floor with the stone surface, gives one hit with two voices: one of the wood surface and one of the stone surface, at the same speed and point.
   - A box without a `Surface` gives only the floor's voice. A floor without one gives only the box's voice. Neither gives no hit.
   - A `Surface` whose file is still loading, missing or wrong is silent for that hit, and the hit is not delayed: the other entity still sounds.
   - A `Surface` does not turn on the events of the physics. A pair for which the physics sends no `ContactImpact` is silent.
2. **A pair that the game voices.** An entity that the game marks as voiced by its own sounds silences every pair that it is part of. Neither entity of such a pair sounds, also when the other has a `Surface`. A recorded box on a floor with the stone surface gives no voice for the box and none for the floor. The same floor still sounds under an unmarked box.
3. **The speed.** The speed of a hit is the impulse times the sum of 1/mass of the bodies of the pair that are dynamic, kept to the range of REQ-AUDIO-010.
   - A box of 0.4 m and 1 kg that lands flat on the floor from 2 m gives a speed within 2 % of √(2·g·h) + g·dt.
   - A box of 0.4 m and 10 kg from the same height gives the same speed within 2 %.
   - Two balls of 1 kg that meet head on at 2 m/s each, without gravity, give a speed within 2 % of 4 m/s.
4. **The size.** The size of the voice of an entity:
   - for a collider that is dynamic or kinematic, the largest extent of its shape along its own axes, with the scale of the entity: a ball of radius 0.5 m gives 1 m, and a box of 0.4 m with a scale of 2 gives 0.8 m;
   - for a static collider, the reference size of its surface, whatever its extent, except that a static pool uses the striking collider's size under REQ-AUDIO-027 criterion 4.

   Each size is kept between a quarter and four times the reference size of its surface. Of two boxes of one surface, of 0.2 and 0.4 m, the larger rings an octave lower (REQ-AUDIO-010, criterion 6).
5. **The place.** The voices of a hit are placed at the point of its loudest contact and heard from the `AudioListener`, as an `AudioSource` with `spatial`, the default rolloff and distances, in the group `Effects`.
   - A hit 4 m to the left of the listener is louder in the left channel.
   - Its amplitude is a quarter of that of the same hit 1 m away in the same direction, within 1 %.
   - A hit beyond 500 m starts no voice.

   In 2D, the point (x, y) is placed at (x, y, 0).
6. **The window.** Each test sets the step, sends the events of one pair itself, and reads the first sample of each voice in the offline output.
   - **The window** of a hit opens at the step of its first contact and holds the steps that start less than 30 ms of simulated time after it. At steps of 1 ms:
     - contacts 29 ms apart are one hit, and 30 ms apart two;
     - contacts 29 ms apart that come as (a, b) and then as (b, a) are one hit.
   - **The winner** is the contact with the highest level, and of equal levels the first.
     - The hit plays once, as the winner, from its point.
     - A later, louder contact replaces an earlier one before anything is heard, so the output holds one attack per hit.
   - **The release.** The hit starts in the frame that runs the last step of its window, whichever frame ran its first contact:
     - at steps of 1/60 s, the hit starts one step (16.7 ms) after its first contact;
     - at 1/120 s, three steps (25 ms) after it.

     Its first sample is mixed with the samples of an `AudioSource` that a system starts in that frame.
   - A box that lands on its edge and then falls flat, as in REQ-PHYS-032, criterion 4, gives two hits, because the two events are more than 30 ms apart.
7. **Once per landing, louder from higher.**
   - A box of 0.4 m and 1 kg dropped onto the floor gives one hit per landing.
   - Dropped from 2 m, the median of its peaks over nine seeds is at least 1.5 times that of the same box dropped from 0.5 m. *Amended at G3 (#977): the accepted text compared one drop from each height. The seed of a hit changes how its modes ring: over nine seeds, one drop from 0.5 m peaks from 0.023 to 0.045, so one drop from each height can compare a loud seed with a quiet one.*
   - With restitution 0.5, it gives one hit for each bounce whose impulse goes above the threshold, each quieter than the one before.
   - Two boxes that land on the same floor in the same step give two hits, and the floor sounds in each. The same holds for a ball of the 2D physics.
8. **Quiet hits.** A hit whose level is more than 40 dB below that of the loudest hit released in the same physics step starts no voice.
   - Of two hits released in one step at 1 m and at 200 m from the listener, with the same surfaces and speed, only the near one starts.
   - With ample voices, release the hits in adjacent steps. Both start whether the steps run in one frame or two.
9. **The limit on sounds.**
   - The voices of impacts count in `AudioSettings::max_voices`. They have a priority below the default priority of an `AudioSource` (0), by default −1. Their rank uses their level: of two voices of unequal level, the lower gives way first. The level follows the strength, which depends on the surface, the size and the seed as well as the speed, and stops growing above 15 m/s (REQ-AUDIO-010, criterion 3). Voices of equal rank are treated as in REQ-AUDIO-012.
   - Of the two voices of one hit, the louder takes a voice first. With one voice free, only the louder plays.
   - The voices are given to the limit in the order of criterion 10.
   - Which voices start follows REQ-AUDIO-012 in each frame, so it can depend on how steps fall into frames. With one voice and two equal hits released in adjacent steps:
     - in one frame, the first keeps the voice, because a sound that starts in a frame never takes the voice of another that starts in it;
     - in two frames, the second takes it, because of two equal sounds the older gives way.
10. **The order, and what repeats.**
    - The hits released in one frame are ordered by the step of their release, then by their pair. A pair is ordered by its lower entity, then the other, each by the order of `Entity` (the number of times its place in the world was used before, then the place). The voice of the pair's lower entity comes first. *Amended at G3 (#977): the accepted text ordered each entity by index and then generation; `vibe_core::ecs` gives neither, only the order of `Entity`, and the two agree while no place of an entity was used again ([ADR-0156](../../decisions/ADR-0156-impacts-heard-from-the-contacts-of-the-physics.md)).*
    - The seed of each voice is made from the seed of the output, the step of the hit's first contact, the pair and the entity, and from nothing else. It does not depend on what the limit admits.
    - Two runs of the same scene, with the same frames, give the same samples.
    - **What stays the same at other frames.** Two runs with the same steps, with the listener still and only impacts playing, one at frames of 1/30 s and one at frames of 1/60 s, give the same hits: the same pairs, contacts, winners, steps of release, levels, points and seeds.
      - With the output not full and no hit below the cutoff of criterion 8, each voice gives the same samples from its own first sample on.
      - Each voice starts in the frame that runs the step of its release.
    - **What can change.** Which frame runs a step, when a voice starts in the mix and which voices the limit admits can change. Criterion 8 drops the same hits in either run. The whole mix is the same only with the same frames.
11. **A pile of 50 boxes.** 50 wood boxes of 0.3 m and 1 kg that ask fall from heights of 1 to 3 m into a pile on the stone floor, with `max_voices` 32. One looped `AudioSource` of the default priority, and one of the group `Music`, play throughout.
    - The output is full: `AudioOutput::voices` reaches 32, and at least one voice of an impact is refused or gives way.
    - `AudioOutput::voices` never exceeds 32.
    - Neither source loses its voice.
    - In each frame in which a voice of an impact is refused or gives way, no voice of an impact that keeps playing has a lower level.
    - No pair is heard twice within 30 ms of simulated time.

## Verification

Integration tests through the offline output, without a sound device, in `crates/vibe-engine/tests/`: `impact_sounds.rs` (criteria 1–6), `impact_landings.rs` (criterion 7, with the 2D case behind the feature `physics-2d`) and `impact_limits.rs` (criteria 8–11), with their shared parts in `impact_common/mod.rs`. They run for each pull request. They drive the fixed step and the frames themselves. They read the hits that the engine releases from the event `ImpactHit`, the voices of hits that play from `AudioOutput::impacts`, and the samples that the output mixes ([ADR-0156](../../decisions/ADR-0156-impacts-heard-from-the-contacts-of-the-physics.md)).

| Criterion | Test |
|---|---|
| 1 | `req_audio_014_each_entity_with_a_surface_sounds`, `req_audio_014_an_entity_without_a_loaded_surface_is_silent` |
| 2 | `req_audio_014_a_pair_that_the_game_voices_is_silent_on_both_sides` |
| 3 | `req_audio_014_the_speed_is_the_impulse_through_the_masses`, `req_audio_014_a_faster_hit_is_kept_to_the_range_of_the_surface` |
| 4 | `req_audio_014_the_size_is_that_of_the_collider_and_a_floor_sounds_at_its_reference`; the octave between two sizes is REQ-AUDIO-010, criterion 6 |
| 5 | `req_audio_014_a_hit_is_heard_from_its_point` |
| 6 | `req_audio_014_contacts_of_a_pair_within_30_ms_are_one_hit`, `req_audio_014_a_hit_starts_when_its_window_closes`, `req_audio_014_a_box_on_its_edge_and_then_flat_is_two_hits`; the window in steps, the winner and the cutoff also in the unit tests of `crates/vibe-engine/src/impact_sounds/hits.rs` |
| 7 | `req_audio_014_a_box_is_heard_once_per_landing_and_louder_from_higher`, `req_audio_014_two_boxes_on_one_floor_are_two_hits`, `req_audio_014_a_2d_ball_is_heard_once_per_landing` |
| 8 | `req_audio_014_a_hit_far_below_the_loudest_of_its_step_is_not_played`, `req_audio_014_the_cutoff_hears_the_hits_from_where_the_listener_is_at_the_release` |
| 9 | `req_audio_014_impacts_give_way_before_the_sounds_of_the_game_and_the_quietest_first`, `req_audio_014_equal_hits_in_one_frame_and_in_two`; the strength in `req_audio_014_the_strength_is_the_peak_of_the_hit` in `crates/vibe-audio/src/impacts.rs` |
| 10 | `req_audio_014_the_hits_and_their_seeds_do_not_depend_on_the_frames`, `req_audio_014_pairs_follow_the_order_of_entities_with_a_place_used_again` |
| 11 | `req_audio_014_a_pile_of_50_boxes_fills_the_output_and_stays_within_the_limit`: it checks the decisions of the limit in each frame, and mixes nothing between frames |

Criterion 10 rests on a physics that repeats: that a step does not depend on where the ECS keeps an entity is [REQ-PHYS-035](../physics/REQ-PHYS-035.md). The test of the frames failed now and then before that held (issue #1347).

Criterion 9's equal hits are given to the output by the test: two hits of other pairs or steps have other seeds, so their levels are never equal. Criterion 7 compares the medians of nine drops from each height, each after a different number of empty entities so that its hit has other seeds, as amended at G3. Criterion 10 orders pairs by the order of `Entity`, as amended at G3.

The ignored test `req_audio_014_a_box_and_a_pile_are_written_as_wav_files` in `impact_landings.rs` writes the box of criterion 7 and the pile of criterion 11 to `target/impacts/` for listening. It needs no device. The demo's use of impacts is step 8 of ADR-0124 (#982), not this requirement.

## Notes

- **Left to G3:**
  - the names and the place of the system;
  - the mark of criterion 2;
  - how a game changes the priority, the group, the volume and the distances of impacts;
  - how the strength is computed or estimated;
  - how tests read the hits.

  ADR-0124 names the public parts of the earlier steps, and its "Public names" leaves the others to the pull request of their step.

  [ADR-0156](../../decisions/ADR-0156-impacts-heard-from-the-contacts-of-the-physics.md) decides them.
- **Decision.** Hold each hit to the end of its 30 ms window for a single attack. Compare levels at the release step so the cutoff is independent of frame rate.
- **The demo.** #910 (pull request #1144) proposes recorded cues for the demo's box hits, with its own rule for the window, which also holds each hit until its window closes. Criterion 2 lets the demo voice a pair itself: neither collider of a recorded pair is then computed, also a floor with a `Surface`. A box and floor that should sound computed carry no mark.
- **Footsteps** of a character are #979 (step 5), from `CharacterState`, not from the contacts of the physics. #979 decides whether a character's collider also asks for impacts, and can use the mark of criterion 2.
- REQ-PHYS-032 sends contacts of one pair close in time as separate events. Its Notes leave merging them to the sound, which criterion 6 does.
