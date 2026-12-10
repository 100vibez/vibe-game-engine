# room-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
192 triangles in 1 parts; BLAS builds 1 ms
TLAS build with wait 0.18 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: room
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 1.34 ms | 0.02 ms | 1.06 ms | -0.01 ms |
| rays, no denoiser | 2.07 ms | 0.76 ms | 1.25 ms | 0.18 ms |
| rays + average over time | 2.91 ms | 1.60 ms | 1.51 ms | 0.44 ms |
| rays + SVGF | 15.08 ms | 13.76 ms | 4.51 ms | 3.43 ms |
| ReSTIR GI, no denoiser | 3.88 ms | 2.57 ms | 1.49 ms | 0.42 ms |
| ReSTIR GI + SVGF | 17.22 ms | 15.91 ms | 4.75 ms | 3.68 ms |
| probes, settled | 1.95 ms | 0.64 ms | 1.28 ms | 0.20 ms |
