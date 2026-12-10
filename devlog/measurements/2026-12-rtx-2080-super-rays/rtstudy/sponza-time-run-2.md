# sponza-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
3747018 triangles in 115 parts; BLAS builds 52 ms
TLAS build with wait 0.36 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-a
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 3.93 ms | 0.00 ms | 2.82 ms | 0.01 ms |
| rays, no denoiser | 8.14 ms | 4.22 ms | 4.01 ms | 1.19 ms |
| rays + average over time | 8.93 ms | 5.01 ms | 4.12 ms | 1.30 ms |
| rays + SVGF | 21.37 ms | 17.44 ms | 7.16 ms | 4.35 ms |
| ReSTIR GI, no denoiser | 10.83 ms | 6.90 ms | 4.72 ms | 1.91 ms |
| ReSTIR GI + SVGF | 24.10 ms | 20.18 ms | 7.87 ms | 5.06 ms |
| probes, settled | 4.64 ms | 0.71 ms | 3.24 ms | 0.42 ms |

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-b
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 4.17 ms | 0.02 ms | 3.09 ms | -0.52 ms |
| rays, no denoiser | 7.78 ms | 3.64 ms | 4.13 ms | 0.53 ms |
| rays + average over time | 8.59 ms | 4.44 ms | 4.30 ms | 0.70 ms |
| rays + SVGF | 20.98 ms | 16.84 ms | 7.39 ms | 3.79 ms |
| ReSTIR GI, no denoiser | 10.47 ms | 6.32 ms | 4.60 ms | 1.00 ms |
| ReSTIR GI + SVGF | 23.62 ms | 19.47 ms | 7.84 ms | 4.24 ms |
| probes, settled | 4.66 ms | 0.51 ms | 3.30 ms | -0.31 ms |
