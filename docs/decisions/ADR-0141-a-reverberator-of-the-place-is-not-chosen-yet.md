# ADR-0141: A reverberator of the place is not chosen yet

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-20 |
| Serves | Issue #981, step 7 of [ADR-0124](ADR-0124-sounds-of-the-world-made-by-models.md). No requirement asks for a place yet; the choice bears on [REQ-AUDIO-002](../requirements/audio/REQ-AUDIO-002.md) (the volumes of music and effects), [REQ-AUDIO-003](../requirements/audio/REQ-AUDIO-003.md) (sound in the world), [REQ-AUDIO-008](../requirements/audio/REQ-AUDIO-008.md) (the buffer of the device), [REQ-AUDIO-009](../requirements/audio/REQ-AUDIO-009.md) (the same on every machine, without clicks) and [REQ-AUDIO-012](../requirements/audio/REQ-AUDIO-012.md) (the limit on sounds; music never gives way). Follows [ADR-0027](ADR-0027-sound.md), which left effects on a group for later, and [ADR-0118](ADR-0118-sounds-computed-from-a-description.md) |

## Context

The study of [ADR-0124](ADR-0124-sounds-of-the-world-made-by-models.md) found that the place, a room or echoes outdoors, makes much of the character of a sound. Step 7 asks for a reverberator of the place that every sound can hear. Before one is chosen, this study measured where such a reverberator could run, what it costs and whether it decays as it is set.

**What the engine does today.**
- Each voice is a rodio `Player` whose queue is added to one mixer (`crates/vibe-audio/src/output.rs`).
- In the mix, the groups `Effects` and `Music` are only gains (`volumes.rs`). The limit on sounds also reads the group, so that music keeps its voice (`limit.rs`). There is no bus and no submix, so an effect on a group needs a new point in the mix.
- `vibe-audio` has no reverberator. Nothing in this record changes the engine.

**What was studied.** The effect that was measured is the study's own. It is a port of the prototype `fdn_reverb` in `tools/sound-study/dsp.py`, with the two places of `blasts.py`:

| | Room | Outdoors |
|---|---|---|
| Early part | 7 reflections a side within 3–25 ms | 5 echoes a side at 0.14–1.25 s, each smeared by 24 taps over 50 ms and each darker (3 kHz down to 700 Hz) |
| Input of the late part | 90 Hz peak, +6 dB | 900 Hz low-pass |
| Late part | 8 delay lines, `size` 0.55, `rt60` 0.8 s, damping 6 kHz, after 12 ms at a gain of 0.5 | 8 delay lines, `size` 2.0, `rt60` 2.2 s, damping 700 Hz, after 60 ms at a gain of 0.35 |

It lived in a test-only module of `vibe-audio`'s `cost` tests. It was never committed. No figure here describes code that ships.

## Options considered

### Where the reverberation runs

| Option | What it is | To weigh |
|---|---|---|
| **G, shared** | One set of early echoes and one late network, on a submix of the group `Effects` | Needs a new mix point. Every effect is in the same place. The cheapest of the three in the room at N = 32, the only setting where all three were measured at that N; in the room at N = 1, V's paired median (0.0418 ms) was below G's (0.0544 ms) |
| **H, hybrid** | Early echoes for each voice; one shared late network, fed the dry submix | Needs the mix point too. The early echoes are paid for each voice |
| **V, per voice** | Early echoes and a late network for each voice | Needs no mix point in the engine. Each voice can be in a place of its own; the whole effect is paid for each voice. In this study V, too, ran through the study's submix (see below) |

Music is not sent in any option. Under protocol v4, *eligible* means passing the structure checks S1 to S4 and every quality check, at both places. *Affordable* was to be decided only for eligible options.

### How a game describes a place

| Option | What it is | To weigh |
|---|---|---|
| **P1, a global setting** | One place at a time: a resource that the game sets | The simplest. No place for each part of a level |
| **P2, zones** | Entities with a volume (a box or a sphere) and the settings of a place. The listener's zone chooses the place, and crossing a boundary crossfades over a time | Editing (#983, #943), scene files, and the priority of zones that overlap |
| **P3, a place for each source** | A source marked as being in another place, for example a sound outdoors heard from inside | Of the tested options only V supports it, because H and G share their late network. One shared late network for each place in use is another way to P3. It was not measured, and its cost grows with the number of places |
| **P4, from geometry** | Early reflections from rays traced against colliders | Later work. Noted, not studied |

In every option, a level without a place sounds dry, as today.

## How it was tested

**Offline mixer pulls only.**
- No device was opened and no sound was played, recorded or listened to.
- Each chain is built as `AudioOutput::start` builds one: a `Voice` in a rodio `Player`, whose queue goes into a mixer.
- The mixer is pulled straight into a buffer made before the run. `AudioOutput::start`, which always uses the output's own mixer, and `AudioOutput::render`, which allocates on each call, were not used.

**Configurations.**

| Name | What it is |
|---|---|
| D | The dry path: the voices straight to the study's main mixer |
| C0 | The same voices through the study's submix, with no effect. The matched control |
| L | The late part alone, shared: input filter, pre-delay and network |
| Lc | The network alone, shared, with no input filter and no pre-delay (N = 32 only) |
| G, H, V | The options above |
| T | G crossing from the room to outdoors over 0.5 s, at N = 32 |

The voices are the looped WAV voice of `cost.rs`, 1 or 32 at a time. Every configuration but D ran through the study's submix, V included. The paired figures subtract C0, which has the same submix, so the submix's own cost is left out of them. A V with no submix was not measured.

**The host.**
- One Linux machine: x86_64, 8 cores, an Intel i7-9700K.
- The governor was `powersave`, and the load average was 5.36 before the build.
- rustc 1.100.1, a release build of the test-only module against `7e714a48`.
- Idle was sampled four times before the tests, and there was no monitoring while they ran.
- Before the study, the unchanged `processor_time_of_a_voice_on_the_device_thread` ran three times on the same machine. It gave 1,729 to 1,803 µs per WAV voice and second, within the range that [the audio guide](../systems/audio.md#how-many-sounds-play-at-once) publishes.

**Timing.**
- 48 kHz, buffers of 512 frames (a period of 10.667 ms), state in f32.
- Five repeats per cell. Each repeat rebuilds its chains from the same seeds, warms up for 2 s, then times 960 buffers.
- Each option is pulled buffer by buffer in turn with its own C0. The **paired** figure is the option's buffer time minus C0's.
- A cell is **valid** only if its output checksum is the same in all five repeats and the cell ends within 60 s of wall time. A cell that is not valid is reported as not measured.
- The thresholds below were filters proposed for the study, fixed before the run.

**Quality.**
- Each check renders an impulse offline, at 48 kHz in f32, with every one of the 33 effect seeds that the N = 32 chains use.
- T20 and T30 come from Schroeder's backward integration, truncated by Lundeby's method. EDT and echo density are reported but not judged.

## Controls

Each control must fail or differ on purpose; all of them did.

| Control | What it shows |
|---|---|
| A submix made one buffer late | S1 and S3 find the 512 frames it adds |
| A Music voice sent through G's effect | S2 tells it from the dry voice; sent through C0, it is unchanged |
| C0, and early echoes with no late part | S4 finds no tail in either, at both places |
| Silence, and a response cut at 50 ms | The quality checks fail them |
| A wrong seed, a tap one sample late, a wrong cutoff | The comparison of echoes with an independent reference catches each |
| Another seed | Gives other bits; the same seed gives the same bits |
| C0 against C0 | The noise of a paired figure: median / p99 / max 0.0000 / 0.0185 / 0.1680 ms at N = 1, 0.0030 / 0.0831 / 0.2718 ms at N = 32 |

## Results

### Structure

| Check | What ran | Result |
|---|---|---|
| S1 | C0 against D, room, N = 32, 20 buffers | 0 frames added: pass |
| S2 | One Music voice and no effect voices, outdoors, 20 buffers, beside L, Lc, G, H and V in turn, against D | The same samples beside each: pass |
| S3 | C0 against D, room, one voice added after three buffers | 0 frames added: pass |
| S4, room | L, Lc, G, H, V, N = 1: energy 0.128–0.533 s after the stop, against the 0.501 s before it | −24.6 to −36.7 dB: pass |
| S4, outdoors | The same, 1.525–1.931 s after the stop | L −86.1, Lc −87.8, G −85.8, H −86.7, V −82.1 dB, below the study's floor of −80 dB: **fail** |

S1 and S3 checked only C0, the submix without an effect; they say nothing of each option. The outdoor result says only that the energy in that window is below the floor. The cause was not determined. The tail run below observed nonzero state outdoors at 35.008 s.

### Quality, 33 seeds at each place

| Check | Room | Outdoors |
|---|---|---|
| Late T20 **and** T30 within ±10 % of the set `rt60` | **fail, 33 of 33** | **fail, 33 of 33** |
| T20 (set 0.8 s / 2.2 s) | 0.673–0.690 s, 84.1–86.2 % of the set time | 1.876–1.948 s, 85.3–88.5 % |
| T30 | 0.703–0.712 s, 87.9–89.0 % | 1.943–1.995 s, 88.3–90.7 %. 6 seeds are clearly within 10 %, and 2 are at 1.980 s, the limit at the printed precision |
| EDT (reported) | 0.446–0.482 s | 1.436–1.599 s |
| Octave bands 250 Hz – 4 kHz fall with frequency | pass, 33 of 33 | **fail, 33 of 33**: 4 kHz above 2 kHz, for example 1.249 and 1.290 s |
| Bounded decay | pass, 33 of 33 | pass, 33 of 33 |
| The two sides: IACC below 0.5, within 3 dB | pass: IACC at most 0.091, at most 0.76 dB apart | pass: at most 0.168, at most 1.59 dB apart |
| Each echo against an independent reference | pass, 66 of 66 | pass, 330 of 330 |
| Echo density reaches 1 (reported) | 106–198 ms | 161–402 ms |

So every T20 is short of the set time, by 13.8–15.9 % in the room and by 11.5–14.7 % outdoors. Between 6 and 8 outdoor seeds have a T30 within 10 %; none has both.

**Limits of the fits.**
- Lundeby's iteration did not converge for 20 room seeds and 25 outdoor seeds. Over all seeds, truncation fell at 3.68–3.70 s in the room and at 4.7–9.2 s outdoors, at the numerical floor of a run with no noise.
- Every T20 and T30 fit ends by 0.379 s in the room and by 1.093 s outdoors, before those points. The effect on the fitted times was not quantified.
- Convergence in the bands is not reported.

**Changes while playing, values out of range.**
- The coefficients and the wet level glide within their computed bounds, from one extreme setting to the other and back.
- Values out of range are clamped. Values that are not finite are *ignored*, and the last value kept. The protocol had said that they are clamped.

### Cost

These figures are descriptive. They come from one machine under `powersave`, with no monitoring during the runs. The 22 primary cells are at 48 kHz and 512 frames; 20 are valid.

**The dry path, the submix and the late part, paired against C0, in ms (median / p99 / max):**

| | N = 1 | N = 32 |
|---|---|---|
| D (dry, no submix) | −0.0128 / −0.0086 / 0.0692 | −0.0308 / 0.0656 / 0.2231 |
| L, room | 0.0212 / 0.0470 / 0.0764 | 0.0356 / 0.1381 / 0.2703 |
| L, outdoors | 0.0285 / 0.0375 / 0.1155 | 0.0363 / 0.1199 / 0.2612 |
| Lc, room | — | 0.0324 / 0.1356 / 0.2580 |
| Lc, outdoors | — | 0.0352 / 0.1168 / 0.2162 |

The submix costs C0 about 0.03 ms a buffer at N = 32. At its median, the whole late part costs 0.02–0.04 ms a buffer, under 0.4 % of the period. At N = 32 its p99 is within 0.06 ms of the C0 null's, and its maximum is no higher than the null's.

**The options at N = 32, paired against C0** (the filters were p99 ≤ 1.0667 ms and max ≤ 2.6667 ms, with no buffer over 100 %), in ms:

| | Median | p99 | Max | Buffers over 100 % |
|---|---|---|---|---|
| G, room | 0.0620 | 0.1578 | 0.3068 | 0 |
| H, room | 1.1244 | 1.1970 | 1.4275 | 0 |
| V, room | 2.4558 | 2.6683 | 2.8371 | 0 |
| G, outdoors | 0.4982 | 0.5751 | 0.8064 | 0 |
| H, outdoors | not measured: over the 60 s limit | | | |
| V, outdoors | not measured: over the 60 s limit | | | |

At N = 1, every option's own buffers stay at or below 4.5 % of the period at p99. Outdoors at N = 1, G, H and V each cost about 0.43 ms a buffer at the median against C0, against 0.03 ms for L.

**Spot checks, outdoors, N = 32** (flagged, not judged):

| Spot check | Paired median / p99 / max (ms) |
|---|---|
| G, metal impacts | 0.4924 / 0.8123 / 1.5982; no buffer over 50 % |
| G, 44.1 kHz | 0.4818 / 0.5467 / 0.9804 (period 11.61 ms) |
| G, 1024 frames | 0.9730 / 1.2152 / 1.5325 (period 21.33 ms) |
| V with metal impacts, V with f64 state | not measured: over the 60 s limit |

**T, room to outdoors:**
- The paired median is 0.5677 ms during the crossfade and 0.4701 ms after it, with a maximum of 0.8197 ms over the whole run.
- No buffer is over 50 %, and the five repeats have the same checksum.

**Memory of the effects' state at N = 32 (an estimate from the sizes of the state, not a measurement):**

| | G | H | V (f32) | V (f64) |
|---|---|---|---|---|
| Room | 53.9 kB | 322.9 kB | 1.73 MB | 3.45 MB |
| Outdoors | 1.44 MB | 40.98 MB | 46.18 MB | 92.35 MB |

**Allocations** were not measured. Counting them would need a global allocator, which is unsafe code, or a new dependency.

### The tail after a stop, G at N = 1

Both places still held nonzero state at 35.008 s, when the run ended.

| | Room | Outdoors |
|---|---|---|
| The part with the most subnormal values at once | the late network's lines: 10,728 | the early echoes' lines: 141,228 |
| G's buffer time after the stop, median / max | 0.7865 / 1.1845 ms | 3.1046 / 4.1639 ms |
| C0's buffer time after the stop, median / max | 0.0339 / 0.0804 ms | 0.0251 / 0.0660 ms |
| Slowest buffer with subnormal values, against the comparator's median, with 0 / 1 / 2 buffers after the stop left out | 12.47 / 12.47 / 13.66 | 12.16 / 8.90 / 8.90 |

**The comparators.** The comparator is the clean buffers after the stop, before the first subnormal value. Where there are none, the comparator falls back to the clean buffers before the stop, while the voice still plays.
- Room: the fallback with 0 or 1 buffers left out, 71 clean buffers with 2.
- Outdoors: a single clean buffer with 0 left out, the fallback with 1 or 2.

**What this does and does not show.**
- The slow buffers are associated with subnormal values in the state. The study does not show that the values cause them. Running with flush to zero was not measured.
- Noise from the host was not ruled out.

## Decision

**No option is chosen.**
- G, H and V each fail S4 outdoors.
- The late part fails its decay time at every seed, in both places.
- Outdoors, its bands do not fall with frequency.

So none is eligible, and no threshold, window or floor is changed after the fact. Affordability is not decided. Of the tested options, only V supports P3, and it does not qualify. The places P1 to P4 are not chosen.

Under the study's rule, a revised model comes next, measured under the same rule. Its first questions are these:
- Is the `rt60` that a place sets a broadband target, or a target in one band? With the damping, the bands are meant to fall with frequency.
- Why does the 4 kHz band outdoors decay more slowly than 2 kHz?
- Why is the outdoor tail below the S4 floor? Any change to S4's window or floor must be argued before a run, not after.

The tail after a stop is a second question of its own: the effect needs a defined end, and its subnormal values need handling.

**Mac.** The study measures the Mac only when a Linux figure is within ±20 % of a threshold, or when a finding is specific to the architecture, and then after #382's release. H room's p99 (+12 %) and V room's maximum (+6 %) are within 20 %. The handling of subnormal values can differ between architectures, so the study of the tail may need the Mac. No Mac run is proposed now: no option is eligible, whatever its time.

## Consequences

- **The engine does not change.** Sounds stay dry. There is no submix, no place component and no reverberator in `vibe-audio`.
- **#980, the drops of water.** [ADR-0124](ADR-0124-sounds-of-the-world-made-by-models.md) gives the drips a small tiled room with eight delay lines. That room waits for a revised model. Whether the drips ship dry until then is the owner's choice.
- **#910, the demo's sounds of places.** These have no reverberator until a model is accepted.
- **#948, a sound that has ended.** A source can end while an effect it fed still sounds, so the end of a source need not be the end of a tail. If a later model is accepted, it states how its tail ends: for example, below a level at which its state is cleared.
- **What becomes harder.** Shots and explosions, which the place changes most (ADR-0124), stay dry for now. And the next measurement must repeat this method to be compared with these figures.
- **What becomes easier.** These results show the dominant costs: the outdoor early echoes, and anything paid for each voice. H and V outdoors at N = 32 did not finish within the limit, and need about 41–46 MB of state. G needs 1.44 MB.

## Questions for the owner

1. Should music stay dry by default?
2. Is a place a zone (P2) or a single setting (P1)?
3. Is a place for each source (P3) needed? Of the tested options, only V would give it.

## Evidence

The test-only patch is SHA-256 `24610ed0870f2cf90067604843032ff9da97ceb2decff62b56290536ae94bf8b`, against `7e714a4800ef9f53d08963861cadbad728b6912f`. It was reviewed before it ran and was not committed.

The protocol (v4) and the analysis checklist were fixed and reviewed before the run. The logs are kept with the study's evidence and named by their SHA-256:

| Log | SHA-256 (first 16 digits) |
|---|---|
| Structure | `1a731fde5f35bc2f` |
| Quality | `bf97aeaaef9dae4d` |
| Inspection | `77f086bb6bc258d9` |
| Primary cost | `574bf64bf01f4f9a` |
| Spot checks | `999dec5693399aa1` |
| Transition | `73a1714b2e6a8c93` |
| Tail | `724d827e8aee4991` |
