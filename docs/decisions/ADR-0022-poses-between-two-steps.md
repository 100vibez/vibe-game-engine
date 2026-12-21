# ADR-0022: `Transform` is the pose of the simulation, and the renderer draws between the last two steps

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-12: the pull request that added this record (#530) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-12 |
| Serves | REQ-PHYS-003, criterion 2. Issue #322 |

## Context

Physics runs in the fixed step, 60 times in a second by default. A display with 144 pictures in a second gets a new pose of a body in 60 of them. A body with a constant velocity stands still in 84 pictures and jumps in the others.

The usual answer is to draw a mix of the last two poses, by how far the frame is into the next step (`FixedTime::interpolation`). The picture is then up to one step behind the simulation, and moves evenly. The engine has to say who keeps the two poses, who mixes them, and what a game reads.

## Options considered

### Who mixes

1. **The code that reads the world for the renderer.** `Transform` stays the pose after the last step. Game logic, ray casts and the next step agree on where a body is. The renderer has to move what is under a body too.
2. **Physics, into `Transform`.** Children follow through the world transforms, and the renderer does not change. But the `Transform` is then up to one step old: game logic reads a pose that the simulation has left, and physics has to tell its own mixed values from changes by the game. It is against rule 2 of [ADR-0012](ADR-0012-ecs-border.md), the world is the truth.

### Where the poses are

1. **A component on each body.** A query finds it. Each body at rest has it too, or the component comes and goes with the motion, which rule 6 of ADR-0012 advises against.
2. **A resource with one entry for each body that the last step moved.** A body at rest costs nothing, an app without physics does not have the resource, and an entity that loses its physics needs no clean-up. It is one more place to look for the state of an entity.

### What is drawn when the game changes the `Transform` of a body

1. **The same mix, always.** A body that is put 100 m away slides there through the scene during one step.
2. **No mix beyond a distance.** The distance depends on the game, and a fast body looks like one that was put elsewhere.
3. **By when the change was made.** A change in the fixed step is part of the simulation. A change outside it puts the body at its new place at once.

## Decision

Option 1 for who mixes, option 2 for the place of the poses, option 3 for changes by the game.

- **`StepPoses`** is a resource in `vibe-core`, which both physics and the renderer see. `PhysicsPlugin` adds it. In each step, physics records for each body that moved its poses in the world before and after the step, and the `Transform` it wrote. A pose in the world, and not under the parent, because the simulation knows only that one. **`Pose`** is a position and a rotation.
- **The renderer** mixes the two when it reads the world (`crates/vibe-engine/src/render/extraction/between_steps.rs`). It moves the world matrix of the body, and of everything under it, from the pose after the step to the mixed one. So meshes, lights and cameras under a body go with its picture, and the scale stays as it is. Another body under the body has poses of its own. Motion vectors follow, because the renderer compares the places that it drew in two frames.
- **A body that is put elsewhere** is never drawn on the way. Physics reads the pose before the step after it has applied the changes by the game. For the frames before that step, the app keeps the `Transform` of each recorded body at the end of the phase `FixedStep`. A `Transform` with another pose was changed after it, and is drawn as it is.
- **A body that is kinematic by position** does not jump in the simulation: it goes to its `Transform` in the next step and pushes what is in its way. When the game sets the `Transform` in the fixed step, this is motion, and it is drawn on the way, also when the system of the game runs after physics and the `Transform` is ahead of the body. When the game sets it outside the fixed step, the body is drawn there at once, and it does not go back in the next step. The app keeps the poses at the beginning and at the end of the phase to tell the two apart, because the order of the systems of a game and of physics is not stated.
- **The first step** goes from the place where the body was made, which is where it was drawn before. A body that no step has seen, and one whose physics is removed, are drawn at their `Transform`.
- **A body that has not moved** in the last step has no entry, or one with two equal poses, which gives its world matrix with the same bits. So it uploads nothing and draws no shadow map. A step of a paused simulation moves nothing, so a pause ends the motion in the picture within one step.
- **A game** that moves a camera after a body reads `StepPoses::drawn`, the same function that the renderer uses.

The public names are for the maintainer to choose: `StepPoses` with `drawn`, `after`, `record`, `clear`, `contains`, `entities` and `moved_between_steps`, and `Pose` with `of` and `mix`. None of them has a type of the ECS library in its signature.

## Consequences

- What is drawn is up to one step, 17 ms, behind the simulation. Sound and effects that a game starts at a contact are that much early.
- A moving body gives the GPU work in every frame, and not only in those with a step: its row of the object table and its shadow. That is the price of even motion.
- A system that copies the `Transform` of a body to a camera in `Update` was as uneven as the body until now, so the body stood still in the picture. Now the body shakes in that picture, until the system reads `StepPoses::drawn` or the camera is put under the body. `docs/systems/physics.md` says so.
- A platform that the game moves in `Update` is drawn at its `Transform`, and a body on it one step behind that. Platforms belong in the fixed step.
- A kinematic body cannot be put elsewhere within the fixed step without a picture on the way. It can in `Update`.
- `SceneRenderer` and `HeadlessRenderer` have no fixed step and draw as before.
- The cost of a frame follows what moves. Finding the drawn places took 7 to 10 µs for 100 moving bodies among 10,000 objects, and 0.9 to 1.5 ms for 10,000 moving bodies, where reading a still world of 10,000 objects took 0.8 to 1.5 ms (release build, on a machine that had other work). Without physics it is one search for the resource.
- A simulation that is not physics can record its poses in the same resource, but there is one `clear` for all. Two simulations in one app need more than this.

## Not decided here

- Showing the pose ahead of the last step, by the velocity. It has no delay, and is wrong at each contact.
- The same for values that a game computes in the fixed step without physics.
