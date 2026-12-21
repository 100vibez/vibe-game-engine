# ADR-0158: Rain and wind take the latest game values at the start of a mix buffer

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1224) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | REQ-AUDIO-021, REQ-AUDIO-022, REQ-AUDIO-023, issue #978. Step 4 of [ADR-0124](ADR-0124-sounds-of-the-world-made-by-models.md) |

## Context

A shower may turn into a downpour while one buffer plays. A game may write several speeds and gustinesses in that time. The mixer needs the newest pair together. The game must also be able to remove the source without leaving a drop sounding or taking a slot from the next voice.

## Options considered

- A queue of commands can preserve every intermediate value. To find the newest one a voice must drain the queue, and a bounded queue can fill.
- Separate atomics for speed and gustiness can give a combination the game never wrote. A lock around them can delay the device thread.
- One atomic word per voice fits both values. It costs a single load to take them together, even if a game has written many times since the last buffer.

## Decision

Use the single word. Expose two components in `vibe-audio` and through the engine. A game sets `RainSound.drops_per_second`, or `WindSound.speed` in metres per second and `WindSound.gustiness` from zero to one. All three are floats and default to zero. Both components have an integer `priority` that defaults to zero. They play in Effects, in stereo without a listener or a position. They can share an entity. There is no new file format.

Each addition asks for one voice in the same admission as ordinary sources and hits. Use the existing priority and level order of REQ-AUDIO-012. A zero value keeps a silent voice ready for a change. Refusal and displacement leave the component in the game. To ask again, remove the component and add it again. A removal frees the slot immediately and fades the old sound over five milliseconds. A new play gets a new seed and starts at zero gain.

Publish the two float bit patterns together in one `AtomicU64`, with the second half unused for rain. Clamp finite values on the game side and keep the last valid value of each field separately, initially zero. Otherwise a final invalid write could hide a valid value written earlier in the same buffer. The word is the whole message, so a relaxed store and load suffice. Keep the seed, filters and glide state in the voice. Read once at each mixing boundary and keep that target for the buffer.

For offline output one call to `AudioOutput::render` is one buffer. For live output use mixer blocks of the configured frame count, with the platform default for a system-selected size. The source interface supplies samples and does not expose hardware callback boundaries. A driver can split or combine mixer blocks. This design makes no claim that a particular physical device changes values at the same instant as its callback.

When a target changes, take the current value as the new start. Approach the target with the cube of the remaining fraction over one twenty-fourth of a second, rounded up to whole samples. The largest step is at most three times the jump divided by the number of samples, within the five-millisecond bound. At 48 kHz a fall from 10,000 drops a second to silence spends about 15 ms below 500. The rumble can finish fading even as the size of its allowed step shrinks with the bed gain.

### Models

Keep the models private in `vibe-audio/src/synth/weather`. Use the existing seeded generator, noise, filters and arithmetic. Use one fixed gain per model across all its settings.

- For rain, integrate the drop rate against exponentially distributed intervals. At each arrival add the short stereo burst and any bubble into a preallocated ring. Its 25 ms cover the longest bubble including the two-millisecond delay. Occupied voices and storage stay constant as the rate rises. Work per sample varies with arrivals.
- For wind, drive both sides with the same random movement, delayed by 0.35 s on the right. Changes made by the game reach both sides together. The base strength is linear up to 20 m/s. Keep the cosine steps and smoothing of the study. A continuous voice cannot normalise against a future peak, so use the bounded random points directly.
- The broad band uses two stages at the study's centre and Q, compensating the second stage's gain at the centre. The whistle uses the unscaled band at Q 14, beyond the general filter's Q limit of ten. A second pair of filters on the leaves and a second low-pass on the buffet keep the energy in their specified bands. In the ten-second seed 1 checks, one stage gave 70% and 77% respectively against a minimum of 80%. The extra stages gave 86% and 90%.

## Consequences

There is no new dependency. Every voice pays for its own history. The delay stores 16,800 floats at 48 kHz, and the rain ring stores 1,204 stereo frames. The glide trades a short delay for a bounded change of the controls. The speed and depth of gusts remain open to later tuning by ear.

## Verification

Read layers, controls and gains in private tests. Count and inspect drop starts only in the drop test. Use half-overlapping Hann windows and average the two channels' powers when finding the broad and whistling peaks. Check the peak level of rain on the same samples as its energy at each rate. Compare the glides with their bounds at each sample and interrupt one after two milliseconds.

Exercise admission, removal and the timing of writes through the offline mixer. Check the values the voice took even when the sound is silent. Measure each model by the device-thread method in `cost.rs` and report the 32-voice cost in the sound guide.
