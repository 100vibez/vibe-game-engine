# Kart track

A grey kart on a grey track. The track is a line of 1,440 m with banks and widths, read
from [a table](assets/main.csv) and swept into a road; the kart is one body of 190 kg on
four wheels that are not bodies. There is nothing else: no other karts, no jumps, no
scenery. It is here to judge how the kart drives.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).

```bash
cargo run --release -p kart-track
```

## Controls

| Key | What it does |
|---|---|
| Up or W | Throttle |
| Down or S | Brake |
| Left and Right, or A and D | Steering |
| Space | Drift: hold it while you steer into a bend at more than 8 m/s; let go, brake or steer the other way to end it |
| R | Back to the start |
| P | A driver that follows the middle of the track takes over, and gives the kart back |
| O | That driver drifts in two bends (stations 195 to 240 and 340 to 390) |

The clock starts when the kart crosses the line and a lap counts when it has passed all
eight gates in their order.

## The numbers on the screen

- **Speed** in m/s and km/h. The kart reaches 22 m/s (79 km/h) and no more.
- **Lap** and **last**: the lap that runs and the one before it.
- **Station**: how far along the middle line the kart is, in metres from the start line.
- **Steering**: -1 is all the way to the right, +1 all the way to the left.
- **Body slip**: the angle between where the nose points and where the kart goes. By grip
  it stays near zero. In a drift the nose is shown turned into the bend by 12 to 24
  degrees; the kart itself goes around the bend on all four wheels.
- **Grip in use**: how much of what the front and the rear tyres can hold is in use.
- **Bend 195-265** and **bend 340-430**: the seconds between these stations, to compare a
  bend by grip with the same bend in a drift.

## A film without a person

With `KART_FILM=<folder>` the driver that follows the middle of the track drives one lap
and every second frame is written to the folder as a picture, 30 for a second of driving,
whatever the machine needs for a frame. `KART_FILM_END=<station>` ends the film after a
station of the first lap, and `KART_FILM_DRIFT=1` lets the driver drift in the two bends.

## Explore the program

See [the track](src/track.rs), [the kart](src/kart.rs), [the rules of the driver](src/driver.rs)
and the manual on [roads](../../docs/systems/roads.md) and on
[vehicles](../../docs/systems/physics.md#vehicles). Run the tests without a window with
`cargo test -p kart-track`.
