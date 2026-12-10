# room-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
192 triangles in 1 parts; BLAS builds 1 ms
TLAS build with wait 0.09 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: room
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 1.38 ms | -0.02 ms | 1.10 ms | -0.01 ms |
| rays, no denoiser | 2.13 ms | 0.73 ms | 1.31 ms | 0.19 ms |
| rays + average over time | 2.96 ms | 1.56 ms | 1.56 ms | 0.45 ms |
| rays + SVGF | 15.23 ms | 13.82 ms | 4.59 ms | 3.48 ms |
| ReSTIR GI, no denoiser | 4.08 ms | 2.67 ms | 2.02 ms | 0.91 ms |
| ReSTIR GI + SVGF | 17.08 ms | 15.67 ms | 4.90 ms | 3.78 ms |
| probes, settled | 1.99 ms | 0.58 ms | 1.29 ms | 0.17 ms |
