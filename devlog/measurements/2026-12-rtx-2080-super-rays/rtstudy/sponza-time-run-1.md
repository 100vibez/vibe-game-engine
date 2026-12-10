# sponza-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
3747018 triangles in 115 parts; BLAS builds 73 ms
TLAS build with wait 0.22 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-a
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 4.12 ms | 0.04 ms | 3.29 ms | 0.39 ms |
| rays, no denoiser | 8.21 ms | 4.13 ms | 3.96 ms | 1.07 ms |
| rays + average over time | 8.92 ms | 4.84 ms | 4.13 ms | 1.23 ms |
| rays + SVGF | 21.29 ms | 17.21 ms | 7.14 ms | 4.24 ms |
| ReSTIR GI, no denoiser | 10.83 ms | 6.75 ms | 4.43 ms | 1.53 ms |
| ReSTIR GI + SVGF | 23.95 ms | 19.87 ms | 7.67 ms | 4.77 ms |
| probes, settled | 4.53 ms | 0.45 ms | 3.01 ms | 0.11 ms |

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-b
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 4.13 ms | 0.04 ms | 4.90 ms | 1.82 ms |
| rays, no denoiser | 7.83 ms | 3.74 ms | 4.21 ms | 1.14 ms |
| rays + average over time | 8.67 ms | 4.58 ms | 4.30 ms | 1.23 ms |
| rays + SVGF | 20.98 ms | 16.89 ms | 7.34 ms | 4.26 ms |
| ReSTIR GI, no denoiser | 10.46 ms | 6.37 ms | 4.61 ms | 1.54 ms |
| ReSTIR GI + SVGF | 23.62 ms | 19.54 ms | 7.85 ms | 4.77 ms |
| probes, settled | 4.66 ms | 0.58 ms | 3.31 ms | 0.24 ms |
