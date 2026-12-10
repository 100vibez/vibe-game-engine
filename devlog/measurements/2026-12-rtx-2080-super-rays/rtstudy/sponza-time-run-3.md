# sponza-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
3747018 triangles in 115 parts; BLAS builds 52 ms
TLAS build with wait 0.45 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-a
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 3.92 ms | 0.00 ms | 2.82 ms | 0.00 ms |
| rays, no denoiser | 8.09 ms | 4.18 ms | 3.89 ms | 1.08 ms |
| rays + average over time | 8.93 ms | 5.02 ms | 4.13 ms | 1.32 ms |
| rays + SVGF | 21.29 ms | 17.37 ms | 7.16 ms | 4.35 ms |
| ReSTIR GI, no denoiser | 10.84 ms | 6.92 ms | 4.43 ms | 1.62 ms |
| ReSTIR GI + SVGF | 24.11 ms | 20.19 ms | 7.67 ms | 4.86 ms |
| probes, settled | 4.53 ms | 0.61 ms | 3.01 ms | 0.19 ms |

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-b
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 4.15 ms | 0.06 ms | 4.94 ms | 1.86 ms |
| rays, no denoiser | 7.99 ms | 3.90 ms | 4.15 ms | 1.07 ms |
| rays + average over time | 8.64 ms | 4.55 ms | 4.31 ms | 1.22 ms |
| rays + SVGF | 21.00 ms | 16.91 ms | 7.36 ms | 4.27 ms |
| ReSTIR GI, no denoiser | 10.51 ms | 6.42 ms | 4.63 ms | 1.54 ms |
| ReSTIR GI + SVGF | 23.96 ms | 19.87 ms | 7.86 ms | 4.78 ms |
| probes, settled | 4.67 ms | 0.58 ms | 3.30 ms | 0.22 ms |
