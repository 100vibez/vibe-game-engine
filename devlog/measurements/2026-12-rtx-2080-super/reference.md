# Comparison with a path tracer

| Scene | Brightness | Mean difference | Squared error | FLIP | Noise of the reference |
|---|---|---|---|---|---|
| furnace-metal | 99.9% | 0.3% | 0.0000 | 0.0029 | 0.20% |
| furnace-plastic | 100.0% | 0.1% | 0.0000 | 0.0019 | 0.08% |
| sun-metal | 101.5% | 3.2% | 0.0017 | 0.0717 | 0.01% |
| sun-plastic | 100.4% | 0.6% | 0.0000 | 0.0239 | 0.01% |
| point-light | 100.8% | 1.2% | 0.0021 | 0.0278 | 0.01% |
| occlusion-corner | 102.5% | 2.5% | 0.0043 | 0.0548 | 0.03% |
| occlusion-thin | 100.2% | 2.0% | 0.0018 | 0.0499 | 0.06% |
| occlusion-objects | 102.0% | 2.1% | 0.0388 | 0.0505 | 0.02% |

## furnace-metal

| Place | Known | Path tracer | Engine |
|---|---|---|---|
| [-4.8, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |
| [-2.4, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |
| [0.0, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.001 | 0.999 |
| [2.4, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |
| [4.8, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |

## furnace-plastic

| Place | Known | Path tracer | Engine |
|---|---|---|---|
| [-4.8, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |
| [-2.4, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |
| [0.0, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |
| [2.4, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |
| [4.8, 0.0, 0.0]: a white surface gives back all light | 1.000 | 1.000 | 0.999 |

## occlusion-corner

| Place | Known | Path tracer | Engine |
|---|---|---|---|
| [0.1, 0.0, 0.0]: the part of a circle that a wall cuts off | 0.626 | 0.629 | 0.656 |
| [0.2, 0.0, 0.0]: the part of a circle that a wall cuts off | 0.748 | 0.746 | 0.773 |
| [0.3, 0.0, 0.0]: the part of a circle that a wall cuts off | 0.858 | 0.857 | 0.880 |
| [0.4, 0.0, 0.0]: the part of a circle that a wall cuts off | 0.948 | 0.947 | 0.956 |
| [0.8, 0.0, 0.0]: the part of a circle that a wall cuts off | 1.000 | 1.000 | 1.000 |

## Check of the path tracer

```text
CHECK sun at 60 degrees              0.3183 expected   0.3183   -0.00%
CHECK point light                    0.2906 expected   0.2906   -0.00%
CHECK half of the sky                0.5004 expected   0.5000   +0.08%
CHECK occlusion 0.1 m from a wall    0.6251 expected   0.6265   -0.23%
CHECK occlusion 0.25 m from a wall   0.8027 expected   0.8045   -0.23%
CHECK occlusion 0.4 m from a wall    0.9459 expected   0.9480   -0.21%
CHECK white furnace, Lambert         0.9999 expected   1.0000   -0.01%
CHECK white furnace, plastic 0.1     0.9998 expected   1.0000   -0.02%
CHECK white furnace, plastic 0.5     0.9997 expected   1.0000   -0.03%
CHECK white furnace, plastic 1       0.9999 expected   1.0000   -0.01%
CHECK white furnace, metal 0.1       1.0000 expected   1.0000   +0.00%
CHECK white furnace, metal 0.5       1.0005 expected   1.0000   +0.05%
CHECK white furnace, metal 1         0.9998 expected   1.0000   -0.02%
CHECK OK: Blender 5.2.5 LTS
```
