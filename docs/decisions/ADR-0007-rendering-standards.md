# ADR-0007: The renderer has standards, which are set before the code and not lowered after it

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Serves | All requirements of the area `RND`. Adds to ADR-0005 |

## Context

ADR-0005 says in which order a technique is introduced: sources, candidates, criteria, comparison, decision, code. ADR-0006 then held six techniques for which the code came first. It also listed two limits that were missed, and the first reaction was to propose a higher limit. Both are ways around our own standards.

The maintainer accepted ADR-0006 as the present state, and decided that core features of the renderer follow the plan from now on.

## Options considered

1. **ADR-0005 as it is.** It has no answer to what happens when a limit is missed, and does not say who can allow an exception.
2. **Limits that are checked by machine only.** They cannot be gamed. Times need real GPUs, which CI does not have, and the limits for quality are not known before a study.
3. **Standards from research, which only the maintainer changes.** They need more work before the code.

## Decision

Option 3, for everything to which ADR-0005 applies.

1. **The standard comes first.** The study of a topic says what the best published techniques and shipped engines reach, with sources. From that, it proposes limits for our engine: the difference from the reference, the time on named machines, memory, and stability in motion. They are written as a requirement. The code begins when the maintainer has accepted it.
2. **Two kinds of reference.** The path tracer shows what is right. No real-time engine reaches it, so the distance from it is what we make smaller and not a pass mark. Other engines, with the same scene on the same machine, show what is possible in real time.
3. **Tuning comes after the code,** with the automatic comparisons. Some scenes are never used for tuning, and show whether a setting only fits the others.
4. **A missed limit stays.** The requirement is not `Verified`, the status page names the miss, and it is open work. A limit is never changed because the result misses it.
5. **Only the maintainer changes a limit or allows another order,** before the work and not after it. When nobody can be asked, the work stops at the study, and goes on with another topic.
6. **Facts about platforms are tested.** A statement about what a GPU or `wgpu` can do comes from asking a real device, not from a comment or a page alone.

## Consequences

- A topic takes longer until there is a picture.
- The status page can show open limits for a long time. That is intended.
- The topics of ADR-0006 get their studies after the fact. Casting rays and indirect light come first, since they have the largest difference from the reference.
- Results of other engines are kept outside of this repository (REQ-RND-015). Their terms of use are read before they are measured.
