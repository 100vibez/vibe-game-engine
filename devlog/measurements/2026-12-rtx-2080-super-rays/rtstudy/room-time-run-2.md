# room-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
192 triangles in 1 parts; BLAS builds 1 ms
TLAS build with wait 0.12 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: room
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 1.37 ms | 0.00 ms | 1.09 ms | -0.01 ms |
| rays, no denoiser | 2.12 ms | 0.75 ms | 1.31 ms | 0.21 ms |
| rays + average over time | 2.97 ms | 1.60 ms | 1.55 ms | 0.45 ms |
| rays + SVGF | 15.19 ms | 13.82 ms | 4.52 ms | 3.42 ms |
| ReSTIR GI, no denoiser | 3.88 ms | 2.51 ms | 1.48 ms | 0.38 ms |
| ReSTIR GI + SVGF | 17.25 ms | 15.88 ms | 4.81 ms | 3.71 ms |
| probes, settled | 1.99 ms | 0.62 ms | 1.32 ms | 0.22 ms |
