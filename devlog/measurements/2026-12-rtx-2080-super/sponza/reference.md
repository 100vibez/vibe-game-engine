# Comparison with a path tracer

| Scene | Brightness | Mean difference | Squared error | FLIP | Noise of the reference |
|---|---|---|---|---|---|
| sponza-sun | 100.7% | 5.7% | 0.0005 | 0.0185 | 0.02% |
| sponza-full | 106.7% | 16.3% | 0.0023 | 0.2849 | 0.28% |
| occlusion-sponza | 103.9% | 5.6% | 0.0476 | 0.1187 | 0.13% |
| occlusion-unseen | 104.8% | 6.0% | 0.0289 | 0.1255 | 0.14% |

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
