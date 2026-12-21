# REQ-EDITOR-287: The sun of a scene and the sun in the picture of its sky can be lined up, in either direction

| Field | Value |
|---|---|
| ID | REQ-EDITOR-287 |
| Area | Editor |
| Priority | Medium |
| Status | Accepted |
| Source | [Issue #675](https://github.com/100vibez/vibe-game-engine/issues/675), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/675#issuecomment-7897066752) |
| Crates | `vibe-editor`, `vibe-renderer` |

## Requirement

For a scene whose sky is an HDR picture with a sun, the editor SHALL offer two actions, each one step of undo:
- **Set Sun from Sky** points the scene's sun to where the sun of the picture stands, as the sky is turned.
- **Turn Sky to Sun** turns the sky about the vertical axis so that the sun of the picture stands at the azimuth from which the scene's sun comes, and says by how much their elevations still differ.

Where no single sun of the picture, scene's sun or scene's sky can be named, the editor SHALL disable both actions and say why.

## Rationale

The fetched skies of the demo have their sun in the picture, and the scene's `DirectionalLight` is set apart from it. To make the shadows fall away from the sun that the player sees, the levels of the demo were lined up by hand (issue #675):
1. a script outside the editor found the brightest pixel of the picture;
2. `Skybox::rotation` was typed so that this pixel stood where the light came from;
3. the elevation of the light was typed, near that of the pixel.

The two levels that use `qwantani_late_afternoon_puresky_2k.hdr` agree on the azimuth of the picture's sun:
- the Courtyard: a light from 216.87 degrees, with a rotation of 179.17;
- the Room: a light from 230.0 degrees, with a rotation of 166.05.

Both put the sun about 36.05 degrees to the right of the middle of the picture. Their elevations differ, 24.0 and 19.2 degrees, while the picture's sun stands at 19 degrees (`docs/rendering/light-units.md`). The Courtyard's light is set 5 degrees higher on purpose, for shorter shadows. A difference of elevation is one that no rotation of the sky can remove, so a user has to see it.

Facts of `develop` that the actions must respect:
- **How the picture is turned.** A direction with the azimuth φ, from -Z towards +X as the Environment pane counts it (REQ-EDITOR-270, criterion 3), reads the picture at the column u = (φ + r) / 360° + 0.5, where r is `Skybox::rotation` in degrees (`crates/vibe-renderer/src/shaders/sky_maps.wgsl`, `fs_sky`).
  - The row is acos(y) / 180°, from the top.
  - The column wraps (`AddressMode::Repeat`).
  - A point of the picture at the azimuth a to the right of its middle is therefore seen at φ = a − r. A larger rotation turns the picture to the left, as the doc comment of `Skybox::rotation` says.
- **The sky's own transform does nothing.** The rotation turns about the world's vertical axis. The renderer reads the `Skybox` alone, and no transform of its entity (`get_skybox` in `crates/vibe-engine/src/render/extraction/sky.rs`).
- **The light's direction is local.** A `DirectionalLight` keeps its direction in the space of its entity, and its direction in the world goes through the rotations of the entity and its parents. The Environment pane already writes it back that way (REQ-EDITOR-270, criterion 3).
- **The picture's sun is clipped.** With an `illuminance` above 0, the renderer cuts off the texels of the picture's sun, those above 64 times the median above the horizon (REQ-RND-049). The picture that is drawn and lights the scene then has no bright sun left to find. The sun has to be taken from the picture as loaded.
- **Which sky and which sun.** The game uses the first `Skybox` that its query finds, and as its sun the first directional light that casts shadows, or else the first one. The Environment pane takes them in the order of the document (ADR-0127), and the actions act on the two that the pane shows.

## Acceptance criteria

1. **Where the actions are.**
   - Both actions are buttons in the Sky and the Sun sections of the Environment pane (REQ-EDITOR-270).
   - They are also in the Inspector of the entity that holds the scene's sky, and of the entity that holds the scene's sun.
   - In the Inspector of another `Skybox` or `DirectionalLight` they are disabled. They say that the scene uses the sky or the sun of the entity that they name.
2. **The sun of the picture** is one direction: an azimuth a from the middle of the picture towards its right, and an elevation e above the horizon, in the picture's own coordinates. Where it comes from is decided at G3 (see Notes). It comes from one of these, or both:
   - the editor finds it in the picture;
   - the sky names it, as a direction kept with the sky.

   Where both are supported, a named direction wins: the editor looks for the sun only in the picture of a sky that names none, and a named direction is used even where the picture shows a sun elsewhere, or several.

   Whatever G3 decides, the sun of a picture has one of three outcomes, and the actions use only the first:
   - **A direction.**
     - A direction that the sky names is used exactly, within 0.01 degrees.
     - A sun that the editor finds is taken from the picture as loaded, before any clipping of REQ-RND-049, so it is the same with and without `illuminance`. For a picture with one small sun disc at a known direction, it is within 0.5 degrees of the disc.
   - **Missing:** the sky names no direction, and the editor finds none.
   - **Ambiguous:** the editor finds more than one candidate, by the rule of G3. This outcome exists only where the editor finds the sun.
3. **Set Sun from Sky.** The scene's sun then comes from the azimuth a − r and the elevation e, in the world.
   - Its direction is written in the space of its entity, so that the result holds whatever the rotations of the entity and its parents. The world direction is checked within 0.01 degrees after the write.
   - Only the direction of that light changes: its illuminance, its colour, its shadows and every other entity keep their values.
4. **Turn Sky to Sun.** For a scene's sun that comes from the azimuth φ, the sky's rotation becomes a − φ, given between -180 and 180 degrees, so that the picture's sun is seen at φ within 0.01 degrees.
   - **Across the seam.** It is right across the seam of the picture: for a = 170 degrees and φ = -170 degrees, the rotation is -20 degrees, not 340.
   - **Elevation.** Turning the sky cannot change the elevation of the picture's sun. After the turn, the action says by how much, and which way, the elevation of the picture's sun differs from that of the scene's sun, to 0.1 degree. It changes nothing to remove the difference.
   - **Nothing else changes.** Only the rotation of that sky changes. Its picture, intensity and illuminance keep their values, whatever the transform of its entity.
5. **Undo and selection.** Each action is one step of undo, named after the action, and Undo brings back the value before it exactly.
   - An action whose result is already in place, within 0.01 degrees, makes no step.
   - Neither action changes the selection or the active tab.
6. **When the actions can be used.** Both actions require all of the following. If any condition fails, both are disabled, and the first reason that applies is shown:
   - **The scene can be changed.** The scene must allow edits through the Environment pane (REQ-EDITOR-270, criterion 3; REQ-EDITOR-261).
   - **It has a sky and a sun.** "Add Sky" and "Add Sun" stay where REQ-EDITOR-271 puts them.
   - **The sky has a picture.** The sky without a picture is issue #1031's.
   - **The picture loaded** (REQ-RND-022, criterion 6).
   - **The picture's sun has a direction** (criterion 2). The line says whether it is missing or ambiguous.

   **Play.** While a game plays in the Viewport, an action's change reaches the game as a change of the field does (REQ-EDITOR-261, criterion 1), and so do its Undo and its Redo (REQ-EDITOR-261, criterion 2).
7. **When one action cannot be done.** After criterion 6 passes, these exclusions are checked independently for each action. Each action that an exclusion affects is disabled, and the reason is shown. An action that no exclusion affects is enabled and works as criteria 3 and 4 say.
   - **Set Sun from Sky** is disabled when the picture's sun stands below the horizon (e < 0). A scene's sun that comes from straight above or below does not disable it: the light is aimed at the picture's sun as for any other light.
   - **Turn Sky to Sun** is disabled when either sun has no bearing to turn to: when it stands within 0.01 degrees of straight above or below. That holds for the scene's sun (a light from straight above or below) and for the picture's sun at its zenith. A picture's sun at its nadir is also below the horizon, so both actions are then disabled.

   No disabled action changes the scene or adds a step of undo.
8. **The user's work is kept.** Neither action changes a file until the scene is saved. Neither action turns or moves any other entity or changes any other setting.

## Verification

Planned tests are named `req_editor_287_*`. Except the test of the fetched sky, they use a windowless `EditorSession`, and pictures that the tests write themselves:
- small equirectangular HDR pictures in a temporary folder;
- each with a sky of constant brightness;
- one with a sun disc of 0.5 degrees and a brightness 10,000 times that of the sky, at a known direction.

Scenes are made in the test or copied to a temporary folder, so no file of the demo is written.

| Criterion | Planned test |
|---|---|
| 1 | `the_actions_are_where_the_scene_sun_and_sky_are`: the pane, both Inspectors, and the disabled buttons of a second sky and a second light. |
| 2 | `the_sun_of_the_picture_has_its_direction`: discs at (a, e) of (0, 30), (36, 24), (170, 10), (-170, 60) and (90, 85), with and without `illuminance`.<br>- Where the editor finds the sun, it is found within 0.5 degrees of each disc.<br>- Where the sky names it, each fixture also sets the named direction to the disc's, and the actions use it within 0.01 degrees.<br>`the_sun_of_the_picture_can_be_missing_or_ambiguous`: a picture without a disc and no direction named; and, where the editor finds the sun, two discs 90 degrees apart.<br>Where both are supported, `a_named_sun_wins_over_a_found_one`:<br>- a direction named 40 degrees away from the one visible disc is used;<br>- a direction named for a picture with two discs is used, and no ambiguity is reported. |
| 3 | `set_sun_from_sky_points_the_light_at_the_picture_sun`: rotations of 0, 179.17 and -92.7; a light under a parent turned 90 degrees about Y and 30 degrees about X; all other fields compared. |
| 4 | `turn_sky_to_sun_puts_the_picture_sun_at_the_light`, including the seam case. `the_turn_reports_the_elevation_left`. Also a sky entity under a turned parent. |
| 5 | `each_action_is_one_step_and_undo_restores_it`; `an_action_already_in_place_makes_no_step`; `the_selection_stays`. |
| 6 | `the_actions_follow_the_fields`: one test for each reason, which checks the line and that both actions are disabled.<br>`the_actions_reach_a_game_in_the_viewport`: with a game in the Viewport as in the tests of REQ-EDITOR-261, each action, then its Undo, then its Redo, each reaching the game. |
| 7 | `each_action_says_why_it_alone_cannot_be_done`:<br>- a picture's sun at e = -10 and at its nadir (-90);<br>- a picture's sun at its zenith (+90);<br>- a light from straight above, and one from straight below.<br>Each checks which action is disabled, and that the other one, where it is enabled, gives its result. |
| 8 | `the_actions_change_nothing_else`: compare every entity and component before and after; the scene's file is unchanged until Save. |

One test reads the fetched sky of the demo. It is ignored by default, because it needs `python3 scripts/fetch_demo_content.py`, as the picture tests of `demo/game/tests/pictures.rs` do. It works on a copy of the Courtyard, whose sun comes from an azimuth of 216.87 and an elevation of 24.0 degrees under a sky turned by 179.17 degrees.

The expected values:
- **The azimuth.** The picture's sun stands 36.05 degrees to the right of the middle of `qwantani_late_afternoon_puresky_2k.hdr`. The Courtyard and the Room both imply it, within 0.01 degree of each other.
- **The elevation.** It stands 19 degrees above the horizon, as `docs/rendering/light-units.md` says, where the Courtyard's 24 degrees are chosen for shorter shadows.

The tolerances follow from these sources:
- **Azimuth: 0.5 degrees,** the tolerance of criterion 2.
- **Elevation: 1.0 degree.** The page gives the elevation to a whole degree, which adds 0.5 to the 0.5 of criterion 2.

The test then:
1. **Moves the light away first.** It sets the light to an azimuth of 276.87 and an elevation of 40, so that a direction left in place cannot pass for a result. Set Sun from Sky must then give 216.87 and 19, within those tolerances.
2. **Turns the sky away first.** It sets the sky's rotation to -90.83, 90 degrees away, with the light at 216.87 and 24.0. Turn Sky to Sun must then give 179.17 within 0.5 degrees. It must report the picture's sun as 5 degrees lower than the light, within 1.0: a signed residual of -5.

Where G3 chooses a sky that names its sun, without finding it, the test first sets the named direction to (36.05, 19), and checks only the actions.

An inspection of the running editor checks both actions on that copy. It takes a screenshot before and after each action, with the sun of the sky and the shadows of the courtyard in view.

## Notes

- **The G3 decision.** It chooses where the sun of a picture comes from: found, named, or both; and, for a named sun, where it is kept. Issue #675 asks for a decision record on how the sun of a picture is known. Section 4.3 of `devlog/process/sdlc.md` requires one, as a field would change the file format of `Skybox`. The record weighs these options; this requirement chooses none:
  - **The editor finds the sun.** It needs no work from the author and works for every picture that has a sun. It has to read the picture as loaded, before the clipping of REQ-RND-049, and it needs a rule for what counts as one sun: the brightest texel, or the centre of the texels above the limit of REQ-RND-049. Partial cloud, a sun cut by the horizon, overcast pictures and two bright spots make the rule matter.
  - **A field of the sky names it.** The direction of the sun in the picture's coordinates is exact and chosen by the author, and works for any picture. It changes the format of the scene, needs a default and a way to set it, and is wrong when the picture is swapped and the field is not.
  - **Both.** A field that the editor can fill by finding the sun has the costs of both, and the field can drift from the picture. If G3 chooses both, a named direction wins over a found one (criterion 2).
- **One action, not a link.** These are actions done once. Keeping the light linked to the sky, so that turning one moves the other, would make a change of one field change another entity. It would need a place in the scene to keep the link, and it would surprise a user who turns the sky to frame a view. It is not part of this requirement.
- **Issue #1031** owns the sky without a picture, its sun disc and the starting scene. This requirement covers skies with a picture only, and changes no default.
- **Related requirements.** REQ-RND-022 (the picture as the sky), REQ-RND-049 (the clipped sun), REQ-EDITOR-270 and REQ-EDITOR-271 (the Environment pane) and ADR-0127 are not changed by this requirement.
