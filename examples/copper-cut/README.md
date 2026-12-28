# The Copper Cut

A copper two-seater on the first 420 m of a mountain road, to be driven.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).

```bash
cargo run --release -p copper-cut
```

## Driving

The program starts in the driver's seat, with the car at rest in the right lane, 2.5 m along
the road. It stands until the throttle is pressed.

| Key | What it does |
|---|---|
| `W` or up | Throttle |
| `S` or down | Brake. At a standstill it drives backwards |
| `A` `D` or left, right | Steering |
| `C` | Changes between the driver's seat and the camera behind the car |
| `R` | Puts the car back on the road, 8 m before where it is |
| Backspace | Takes the car back to the start |
| `P` | Lets a driver that follows the right lane drive the proof run of the design |
| `H` | Takes the speed and the gear off the screen, and puts them back |
| `N` | A line of numbers: station, place across the road, turns of the engine |
| `1` `2` `3` | The fixed eyes A, C and B of the design, with the car standing at each |

A car that falls off the mountain is put back on the road by itself.

## The road and the car

The road is the survey `assets/copper-data-1`: a row every 0.5 m of its centre line. The
survey is a plan from above with +X to the right. The world of this example has +X to the
left and the road leaving along +Z, as the models have it, so the sign of X is turned once,
in `road::to_world`. A station is a length along the points of the survey. The curve of the
engine through them is a little longer, so `Course::at` and `Course::surveyed` change one
into the other.

The wheels ride on the triangles of `assets/copper-cut-420-contacts` on the first 420 m:
the pavement with the bed of the gutter, which only goes down from the grade, and its 15
pools, at most 27 mm deep.
`COPPER_CONTACTS` names another folder of them. Beside the asphalt, and on the straight
after 420 m, the ground is swept from the survey with the section of the road sheet. The
wall at the right from 278 m to 312 m is from `walls.csv`.

The car has the numbers of its build sheet as data (`car.rs`, `driving.rs`, `gearbox.rs`):
1,425 kg with 43% on the front wheels, rear drive, at most 7.2 m/s² of drive and 10.5 m/s²
of braking, seven gears with 90 ms without drive in a change. The gearbox changes up at
4,800 turns with the pedal released and at 8,000 with the pedal down, and in between by the
pedal.

## Films

| Variable | What it does |
|---|---|
| `COPPER_FILM=<folder>` | The proof run is driven and written as pictures, 30 for a second |
| `COPPER_FILM_SEAT=1` | The film is from the driver's seat, not from behind the car |
| `COPPER_FILM_END=<station>` | The film ends at this station of the survey |
| `COPPER_CHECKS=<folder>` | Writes `A.png`, `C.png` and `B.png` from the three fixed eyes |
| `COPPER_ARCHES=<folder>` | Pictures of the wheels in their arches: at full lock, and dropped onto the springs |
| `COPPER_NUMBERS=1` | The line of numbers is on from the start |
| `COPPER_FILM_SMOOTHING=fast` or `none` | Another smoothing of edges than that of the look |
| `COPPER_PACE=1` | The proof run with the clock of the machine: logs the times between frames |

## The sound

The sound of the car is computed while it drives; there is no sound file. `sound.rs` tells it
in each step what the car does, and `sound/` makes the samples: the pulses of the eight
cylinders from the same turns as the dial, the iron grate under each axle at 118 m, the
return of the engine from the slate at the left, and the tyres on the wet road.

`cargo run --release -p copper-cut --bin listen -- <file.wav>` writes the sound of the proof
run to a file, heard from behind the car, or with `seat` after the file from the seat.

## Measured drives

| Command | What it does |
|---|---|
| `cargo run --release -p copper-cut --bin stills -- drive` | Draws the first 420 m without a window, from the seat and from behind, at the medium and the high level, and says how long the frames took |
| `COPPER_PROOF=<folder> cargo run --release -p copper-cut` | Drives them twice in the window without a sound, presses the keys for the view and the restart, writes the three fixed eyes, says how long the frames took, and ends within two minutes |

`COPPER_LEVEL` chooses `low`, `medium` or `high`.

## The models

The models of the road and of the car are not in the repository. Without them the road is
plain and the car is a box on four wheels. With the archives of the kits in a folder, this
unpacks them once:

```bash
python3 examples/copper-cut/unpack-kits.py <folder of the archives>
```

They go to `examples/copper-cut/kits`, which git ignores. Two variables of the environment
change what is used:

| Variable | What it does |
|---|---|
| `COPPER_KITS` | Another folder of unpacked kits |
| `COPPER_TIER` | `mid`, or `low` for a slower computer |

## Pictures from the fixed eyes

```bash
cargo run --release -p copper-cut --bin stills -- <folder for the pictures>
```

This opens no window. It writes one picture for each of the three eyes of the kits and prints
the time and the number of triangles of a frame.
