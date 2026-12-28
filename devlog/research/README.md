# Research and historical specifications

A study describes a question at the revision and on the equipment it names.
To find what was adopted, check the linked decision's state, the current
[requirements](../../docs/requirements/README.md) and the [implementation map](../architecture/README.md).

## Follow a study

- [ECS](study-ecs.md) → [library boundary](../../docs/decisions/ADR-0012-ecs-border.md).
- [File formats](study-file-formats.md) → [format choices](../../docs/decisions/ADR-0017-file-formats.md).
- [Rendering survey](rendering-survey-2026-12-03.md) → [selection process](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md)
  and [renderer plan](../roadmap/render-engine.md).
- [Rays and indirect light](study-rays-and-indirect-light.md) → [measurements](../measurements/2026-12-rtx-2080-super-rays/README.md)
  and [remaining questions](../roadmap/rendering-backlog.md).
- [Bounced light that changes](study-changing-bounced-light.md) continues it: what a change of
  the light costs, and levels for the hardware (issue #1580).
- [Levels of hardware](study-levels-of-hardware.md): what each area of the engine has today, and a
  proposal of three levels (issue #1585). It waits for the maintainer.
- [Texture repeats](study-texture-repeats.md) and [decals](study-decals.md) →
  [review against the state of the art](review-texture-repeats-and-decals.md).
- [Generated sound and music](review-generated-sound-and-music.md) → [computed sounds](../../docs/decisions/ADR-0118-sounds-computed-from-a-description.md)
  and [models of the world](../../docs/decisions/ADR-0124-sounds-of-the-world-made-by-models.md).
  Its measurement plan waits for acceptance; nothing in it was measured.

## Earlier designs

The [project draft](vibe-project-spec.md), [editor project plan](editor-project-system-spec.md),
[asset architecture](asset-pack-architecture-v1.md), [packing proposal](vibe_asset_pack_spec_v1.md),
[index draft](vibe-pack-index-spec-v1.md) and [implementation plan](asset-pack-implementation-roadmap.md)
preserve the development of the original design. A status such as “complete” refers to the work
described then. For example, the fixed project filename in the drafts was replaced by
[a project-specific name ending in .vproject](../../docs/requirements/assets/REQ-ASSET-015.md).
Use [current readers, writers and tests](../architecture/README.md#from-a-project-to-a-running-game)
before changing a file format.

## Dated assessments

The [engine review](engine-review-2026-12-02.md), [renderer assessment](renderer-assessment-2026-12-03.md)
and [text assessment](text-rendering-2026-12-03.md) retain their original scope, measurements
and attribution. Reproduce a finding on the current revision and check [open issues](https://github.com/100vibez/vibe-game-engine/issues)
before scheduling work.
