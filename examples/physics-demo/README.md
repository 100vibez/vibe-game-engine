# Falling bodies, footsteps and weather

Wooden cubes and metal spheres fall onto a stone platform. A character walks
along a path of gravel and wood beyond the platform. Rain and wind are
controlled by keys. Every sound is computed while the demo runs, from the
surfaces, the contacts, the steps and the weather settings. The demo uses no
recordings ([Audio](../../docs/systems/audio.md)).

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download. The surfaces are read from
`assets/surfaces/`.

```bash
cargo run --release -p physics-demo
```

## Keys

| Key | What it does |
|---|---|
| Space | Drops a wooden cube |
| S | Drops a metal sphere |
| R | Removes every dropped body, the five cubes of the start included |
| Right (hold) | Walks the character towards the wood end |
| Left (hold) | Walks the character towards the gravel end |
| X / Z | Raises or lowers rain one step: 0, 70, 300 and 2,200 drops per second |
| V / C | Raises or lowers wind one step: 0, 5, 10 and 20 m/s |
| Up / Down | Adds or subtracts 1 m/s² of vertical gravity |
| G | Restores vertical gravity to −9.81 m/s² |

Each press of a drop or weather key acts once; holding it does nothing more.
At either end of a weather control, another press has no effect. Pressing
both keys of one control together leaves it unchanged. The character
stops when you release its key, when you hold both keys or when it reaches
an end of the path. R leaves the platform, the path, the character, the
listener, gravity and the weather as they were.

The window title shows the number of bodies (every entity with
`RigidBodyType`: the platform, the two halves of the path, the character
and the dropped bodies), the vertical gravity, the rain in drops per
second and the wind in metres per second.

## At the start

Five wooden cubes fall onto the stone platform. The character stands at the
gravel end of the path. Rain and wind are at zero. Gravity is −9.81 m/s². One
listener stands still between the platform and the path, so each sound comes
from its place: right of the middle sounds from the right.

## Listening to each sound alone

1. **Hits.** Wait for the five cubes to land. Each landing sounds the wood
   of the cube and the stone of the platform. Press R. Press Space for one
   wooden cube, then S for one metal sphere. Press R between drops to hear
   each landing alone. Pressing a drop key makes no sound by itself: a
   lone drop is heard when it lands. Bodies that collide in the air also
   sound.
2. **Footsteps.** Press R so that nothing else sounds. Hold Right: the character
   walks 5 m on gravel, crosses the join and walks 5 m on wood. Listen for the
   change at the join. Hold Left to walk back. Release the key to stop.
3. **Rain alone.** Press X up to three times and listen at each step, then Z
   to return to zero.
4. **Wind alone.** Press V up to three times, then C to return to zero.
5. **Rain and wind together.** Raise both, for example X twice and V twice.
   Changing one leaves the other playing at its setting.

## What you hear

**Materials.** The platform is stone, every cube is wood and every sphere is
metal. The path is gravel on the left half and wood on the right half. Wood
sounds both when a cube is hit and when the character steps on a board, so
you can compare a hit with a step on the same material. Stone and metal have
no steps, and gravel has no hits. Each file in `assets/surfaces/` describes
how its surface sounds.

**Hits.** Cubes and spheres report a contact whose impulse is above
0.5 N·s. A body resting on the platform therefore stays silent. Each
reported contact gives one voice for each surface of the pair. The speed of
the hit is the impulse times the sum of the inverse masses of the dynamic
bodies; a static body, such as the platform, adds nothing. A harder
hit is louder and brighter. A heavier body needs a larger impulse for the
same speed. A larger body sounds lower: twice as large is an octave lower.
The platform sounds at the reference size of stone.

**Steps.** The character takes a step each time it walks 0.7 m (its stride)
on the ground. The first step comes after half a stride. The ground under
the character selects the sound, so the sound changes at the join. It walks
at 1.4 m/s. A faster walk would step harder. Standing still, or pushing
against the end of the path, gives no steps.

**Weather.** Rain is a number of drops per second: 70 is scattered drops,
2,200 a downpour. Wind is a speed in metres per second, from silence at 0 to
full strength at 20. Gustiness sets how much the wind swings, from 0
(steady) to 1. The demo keeps it at 0 so that the speeds are easy to
compare. Rain and wind each keep one voice from the start, even at zero, and
the keys change only their settings.

**Silence or no output.** A quiet scene and missing sound output are
different. When nothing falls, walks or blows, the demo is silent but still
plays. When there is no sound output, as on a machine without a sound
device, the log says once: "No sound is played: there is no sound output".
If a surface file is missing or cannot be read, the log names it. That
surface is then silent, and every other surface still sounds.

See [Physics](../../docs/systems/physics.md) and [Audio](../../docs/systems/audio.md).
