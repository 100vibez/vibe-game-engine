# REQ-RND-090: An object can be left out of one lamp’s shadow map

| Field | Value |
|---|---|
| ID | REQ-RND-090 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1276, open bowl and pedestal in Hold the Sun |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

A scene or running game SHALL be able to exclude an entity and its descendants from the shadow map of one point or spot light.

## Rationale

The open bowl holds its own lamp. The rim and pedestal would shadow the paving that the player needs to see. When the lid closes, its holes must cast their shadows again.

## Acceptance criteria

1. An excluded object still receives the lamp’s light and casts shadows from other lamps and the directional sun. Other instances of the same mesh continue to cast shadows from every lamp.
2. Adding, changing or removing the exclusion takes effect on the next drawn frame with stationary objects and previously allocated maps. The choice follows the lamp when its layer assignment changes.
3. Each mark covers its root and current descendants. Nested marks add up. Reparenting, disabling and re-enabling a branch use its current membership.
4. The editor offers an entity picker for the lamp. A scene stores the UUID and resolves it at spawn, including a lamp inside the marked subtree. An unresolved scene UUID gives one load warning. An empty mark, a target without lamp shadows or a despawned target has no effect.

## Verification

The `req_rnd_090_*` CPU tests in `crates/vibe-engine/src/render/lamp_shadow/tests.rs` check scene references, editor metadata and hierarchy changes. The GPU test in `crates/vibe-engine/tests/render_features/lamp_exclusions.rs` measures light on two identical meshes and their shadows as the mark changes. The query tests in `crates/vibe-renderer/src/rays/tests/exclusion.rs` exercise runtime mask changes on both backends. The sized-lamp test in `crates/vibe-engine/src/render/state/shadow_tests/exclusion.rs` compares map and ray visibility after toggling the bowl exclusion and checks that no new BLAS builds occur. The tests in `crates/vibe-engine/tests/render_features/lamp_bodies.rs` compare the bounced light of a lamp inside an excluded body with a path tracer, and follow an exclusion that is removed and set again.

## Notes

Sized-lamp ray shadows honour the same exclusion. Without ray hardware the ordinary maps are used. The rays with which the probes of `IndirectLight::Probes` look at a lamp honour it too (issue #1306): what a lamp lights in the picture also sends its light on. Bounced light still meets an excluded object. Choosing which objects receive a lamp’s light is separate work in issue #1276.
