# REQ-EDITOR-088: The Inspector shows the unit of a field next to it

| Field | Value |
|---|---|
| ID | REQ-EDITOR-088 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #658; `docs/decisions/ADR-0040-light-in-physical-units.md` |
| Crates | `vibe-editor`, `vibe-scene` |

## Requirement

The Inspector SHALL show, next to the field of a component, the unit that the description of the component type gives for it.

## Rationale

The fields of light have physical units (REQ-RND-044): 100,000 means lux for a sun and candela for a lamp. Without the unit next to the field, a person has to look it up.

## Acceptance criteria

1. A description of a component type can give a unit for a field by its path, and the file of component types keeps it.
2. The built-in types give: `DirectionalLight` `intensity` in lux and `shadow_distance` in m; `PointLight` and `SpotLight` `intensity` in cd and `range` in m; `SpotLight` angles in rad; `Material` `emissive_intensity` in cd/m²; `Skybox` `intensity` and `rotation`; `CameraExposure` `ev100` in EV100.
3. The Inspector shows the unit after the field of a component whose type gives one.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_editor_088_built_in_types_give_the_units_of_light` in `crates/vibe-scene/src/registry/described.rs` |
| 3 | `req_editor_088_the_inspector_shows_the_unit_next_to_the_field` in `crates/vibe-editor/tests/inspector_components.rs` |
