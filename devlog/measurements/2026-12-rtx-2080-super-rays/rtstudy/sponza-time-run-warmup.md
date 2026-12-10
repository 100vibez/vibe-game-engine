# sponza-time
NVIDIA GeForce RTX 2080 SUPER Vulkan 615.78.08
3747018 triangles in 115 parts; BLAS builds 54 ms
TLAS build with wait 0.24 ms

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-a
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 4.25 ms | -0.14 ms | 3.00 ms | -0.19 ms |
| rays, no denoiser | 8.46 ms | 4.06 ms | 4.03 ms | 0.84 ms |
| rays + average over time | 9.07 ms | 4.67 ms | 4.21 ms | 1.02 ms |
| rays + SVGF | 21.48 ms | 17.09 ms | 7.32 ms | 4.13 ms |
| ReSTIR GI, no denoiser | 10.96 ms | 6.57 ms | 4.45 ms | 1.27 ms |
| ReSTIR GI + SVGF | 23.97 ms | 19.58 ms | 7.79 ms | 4.60 ms |
| probes, settled | 4.57 ms | 0.18 ms | 3.00 ms | -0.18 ms |

## Time of a frame by the clock, 240 frames sent without a pause, 1920 x 1080, paths of one bounce: sponza-b
| candidate | full size | above the frame without it | half size | above the frame without it |
|---|---|---|---|---|
| no indirect light | 4.25 ms | 0.12 ms | 3.23 ms | 0.08 ms |
| rays, no denoiser | 7.85 ms | 3.72 ms | 4.10 ms | 0.95 ms |
| rays + average over time | 8.76 ms | 4.63 ms | 4.60 ms | 1.46 ms |
| rays + SVGF | 21.48 ms | 17.35 ms | 7.38 ms | 4.23 ms |
| ReSTIR GI, no denoiser | 10.49 ms | 6.36 ms | 4.62 ms | 1.47 ms |
| ReSTIR GI + SVGF | 23.87 ms | 19.74 ms | 8.05 ms | 4.90 ms |
| probes, settled | 4.86 ms | 0.73 ms | 3.48 ms | 0.33 ms |
