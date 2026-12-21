# ADR-0127: The scene's environment is a pane beside the Inspector that edits the entities and settings where they are

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-16: the pull request that added this record (#994) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | Issue #970; REQ-EDITOR-270, REQ-EDITOR-271; [Editor Interface Design](../editor/design.md), "Layout" and "Environment" |

## Context

What lights a scene is spread over its entities (checked on `develop` at 7ff85747):

- The sky is a `Skybox` on an entity ("Sky" in a new scene), the sun a `DirectionalLight` on another ("Sun"), whose `direction` is a vector in the space of its entity.
- The exposure is a `CameraExposure` on the camera.
- The ambient light and the fog are settings of the scene (`SCENE_SETTINGS` in `vibe-scene`): components of an entity in the file, which the game makes resources of its world, from the first spawned entity that has each. Since #968 a change of them reaches a game that plays in the Viewport (`SceneEdit::settings`, ADR-0120).

The Inspector shows one of these at a time, and only once its entity is selected. It cannot add a setting to a scene that has none: the settings are not components and are not in Add Component. It shows the settings by their raw values, as the registry describes no type for them: a colour as three numbers, the fog's falloff as text. The project's render settings are a different thing, edited in Edit > Project Settings > Rendering, and stay there.

How shipped editors present a scene's environment was looked at in their documentation (the comparison that names them is kept outside this repository):

- **A dedicated, dockable panel** is the rule. One opens it from the Window menu and docks it as a tab, usually beside the inspector of the selection. It lists the sky, the sun's light, the sky's light, the atmosphere, the fog and the clouds, edits the objects of the scene in place, and offers a "Create …" button for each one that the scene lacks.
- Another keeps per-scene environment settings (sky, sun, ambient light, fog) in a lighting window that is always there for every scene; its sun is a link to a directional light of the scene, or the brightest one when none is set.
- A third keeps the settings on a node of the scene, edited in the inspector, and adds a popover in the viewport with the sun's angles (its altitude and its azimuth) and buttons that add a sun and an environment to the scene.
- A creative tool shows the world of the scene in a tab of its properties editor, always there, with a New button when the scene has none.

## Options

**Where the pane lives.**

1. **A pane, as a tab beside the Inspector.** In the default layout and in every preset, in the Window menu like every pane; it can be dragged out beside the Inspector.
2. **A window opened from the Window menu**, as Project Settings is. It floats over the Viewport, which is what the user wants to watch while the light changes, and it is not in the docked layout that the editor saves.
3. **The Inspector with nothing selected.** No new place, but the environment disappears as soon as anything is selected, the empty state that the design page asks for ("Nothing selected") is lost, and editing the light means clearing the selection first.
4. **A popover in the Viewport's toolbar.** Close to the picture, but too small for the sky's picture, the fog and the exposure, and the toolbar is already full at a narrow width.

**How it relates to the entities.**

- (a) It edits the components of the entities and the settings where they are, and names the entity of each section, a click on the name selecting it.
- (b) It keeps an environment of its own in the scene file and links to entities, as a lighting window that names its sun. A second place for the same values, and a change of the scene format.

**Where an added setting goes.** Onto the entity that carries the other setting, or else onto a new entity "Environment" at the root; or always onto one entity of a fixed name; or onto the selected entity.

## Decision

Option 1, with (a).

- `Pane::Environment`, titled "Environment" with the icon `globe-hemisphere-west`, is a tab after the Inspector in the Standard, Wide Viewport and Debug layouts; the Inspector stays the open tab.
- **A saved layout.** A layout saved before this pane has five panes, which `check_panes` refuses, and the user would lose the arrangement. `Pane::ADDED_LATER` lists the panes that came after the saved form; a saved layout without one of them gets it as the last tab of the Inspector's tab group, or in a new tab group with the Inspector. The version of the saved form stays 1.
- **Its sections**, in this order: Sky, Sun, Ambient Light, Fog, Exposure. Each is a section of the Inspector, drawn by the Inspector's code (`shell/inspector/environment/`), with its rows, fields, units and actions. A change is therefore the Inspector's change: one undo step, a drag one step, and sent to a game in the Viewport.
- **Which entity.** As the game reads the scene: of the spawned entities in the order of the document, the first directional light that casts shadows (the sun of the renderer), or else the first one; the first `Skybox`; the active camera; for each setting the first entity that has it.
- **The sun's direction** is shown as the elevation and the azimuth, in degrees, of where the sun stands in the world: the azimuth from -Z, the middle of a sky's picture, towards +X. A change writes the direction back in the space of the entity.
- **A missing part** has a line that says what the scene does without it and a button: Add Sky and Add Sun add the entities that File > New Scene makes, beside the other of the two when it is in a group; Add Ambient Light adds the engine's default ambient light, which the scene had without one; Add Fog adds fog that is on, with an exponential falloff of 0.01 per metre (the engine's default, 0.01 with the falloff squared, hides 4% of what is 20 m away and looks as if nothing was added); each goes to the entity that carries the other setting, else to a new root entity "Environment"; Add Exposure adds a `CameraExposure` of a sunny day to the active camera. Each is one undo step.
- **The settings are described.** `vibe-scene` describes `AmbientLight` and `FogSettings` for the editor (colours, the falloff as a choice, the units cd/m², /m and m), and `ComponentRegistry::component_types` includes the described settings. The Inspector then shows them with the same fields. They stay out of Add Component, which would put a second fog on another entity that the game ignores.

## Consequences

- Every scene shows its environment in one place, whatever is selected; a scene that lacks a part says so and adds it with one click.
- Snapshots of the whole editor show one more tab.
- A preferences file with a saved layout keeps it, with the new tab.
- The file of component types that a game writes lists the two settings too. An editor older than this change reads them as components of the game and offers them in Add Component; this editor does not.
- The sun's vector is no longer the only way to aim it; the Inspector still shows the vector.

## Not decided here

- Moving the sun by dragging in the Viewport, and a preview of the sun or sky for a scene that has none.
- Several suns or skies: the pane shows the one that the renderer uses; the others are edited in the Inspector.
- The project's render settings, which stay in Project Settings.
