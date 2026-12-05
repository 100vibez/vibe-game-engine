# ADR-0005: Rendering techniques are chosen from published work and compared with a reference

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Serves | All requirements of the area `RND`; REQ-RND-019 (pictures are compared with a path-traced reference) |

## Context

The techniques of the renderer define the quality of every game made with it, and they are expensive to change. So far they were chosen partly from tutorials and partly by the judgement of whoever wrote the code, without a comparison. The renderer design names no sources. Ambient occlusion was made faster before anyone asked whether the algorithm is the right one.

The [survey of 2026-12-03](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/rendering-survey-2026-12-03.md) shows two things. Published work and shipped engines have good answers for most topics. And the teams behind them do not trust their eyes: Lagarde and de Rousiers (2014) compared with a path tracer and with a reference mode in the engine, and XeGTAO tunes its constants against a ray tracer.

## Options considered

### 1. Continue as before, with more care

No extra work at first. Nothing would show that a choice is wrong, and the past shows that care is not enough.

### 2. Adopt the techniques of one engine as they are

Little research is needed. No engine has our limits (`wgpu`, every platform at the base level, shared-memory GPUs), the code often cannot be used, and we would never get further than the model.

### 3. A study for each topic, with sources, candidates and a comparison

The choice rests on evidence, and the comparison stays in the repository for the next technique. It takes longer before code appears. It needs a ground truth first.

## Decision

Option 3. A technique that defines a part of the picture or of the frame is introduced in this order:

1. **Sources.** Papers, talks of shipped engines and open implementations, read and not only found. The study says for each what was read, the conditions of its numbers, and the limits that its authors name.
2. **Candidates.** At least two, one of them the best-documented baseline. Each is checked against our limits: `wgpu`, the base level, the license.
3. **Criteria, before the code.** What counts, in numbers: the difference from the reference, the time on named machines, memory, stability in motion, and the cases that are known to be hard.
4. **Comparison.** Small versions of the candidates on the same scenes, against the reference. A baseline has to show the behaviour that its paper describes before it is used for comparing.
5. **Decision record.** With the sources, the results, and what was rejected and why.
6. **Implementation,** with a requirement and tests. The code names the source of each formula and constant, and marks where it departs from it.

**Our own research** comes after step 4 and not in place of it. An idea starts from the best published candidate and has to beat it in the same comparison, in at least one criterion and without a loss in another that matters more. A negative result is written down too.

**Where the rule applies:** geometry and shading architecture, shadows, occlusion and indirect light, reflections, anti-aliasing and upscaling, materials, light units and exposure, volumes, streaming. **Where it does not:** repairs, and changes that keep the algorithm and the picture. Such a change still asks first whether the algorithm is going to stay.

## Consequences

- A ground truth is needed first: REQ-RND-019.
- No code for the sun's shadows or a new ambient occlusion before their studies. REQ-RND-018 stays valid, because it describes behaviour. Whether it is enough is decided in its study.
- The renderer design marks which of its choices are confirmed by the survey and which are open.
- Studies are kept in `devlog/research/`, decisions in `docs/decisions/`.
- The first visible progress on a topic comes later than before. In return, a part does not have to be built twice.
