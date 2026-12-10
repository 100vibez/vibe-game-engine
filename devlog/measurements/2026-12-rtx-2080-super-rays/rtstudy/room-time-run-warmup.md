# room-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
192 triangles in 1 parts; BLAS builds 1 ms
TLAS build with wait 0.11 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: room
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 1.37 ms | 0.01 ms | 1.10 ms | 0.01 ms |
| rays, no denoiser | 2.11 ms | 0.76 ms | 1.29 ms | 0.20 ms |
| rays + average over time | 2.94 ms | 1.59 ms | 1.54 ms | 0.45 ms |
| rays + SVGF | 15.04 ms | 13.69 ms | 4.49 ms | 3.40 ms |
| ReSTIR GI, no denoiser | 3.86 ms | 2.51 ms | 1.62 ms | 0.53 ms |
| ReSTIR GI + SVGF | 16.91 ms | 15.55 ms | 4.70 ms | 3.61 ms |
| probes, settled | 1.93 ms | 0.57 ms | 1.23 ms | 0.14 ms |
