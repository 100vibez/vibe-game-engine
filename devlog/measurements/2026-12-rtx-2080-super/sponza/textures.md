# Compressed textures

## block_compression

| What | Average | Worst | Limits | |
|---|---|---|---|---|
| Colours, PSNR in dB, 25 textures | 47.98 | 40.13 (`roof_tiles_01_BaseColor`) | 45, 37 | met |
| Normals, average angle in degrees, 23 textures | 1.68 | 3.51 (`stone_01_tile_Normal`) | 2, 4 | met |
| Roughness, PSNR in dB, 24 textures | 42.25 | 38.34 (`brickwall_01_Roughnessbrickwall_01_Metalness`) | 42, 38 | met |

| Picture | Brightness | Mean difference | FLIP | Limits | |
|---|---|---|---|---|---|
| sponza-full | 100.07% | 0.80% | 0.0186 | 1%, 0.02 | met |
| from the unseen place | 100.07% | 1.01% | 0.0201 | 1%, 0.02 | **not met** |

## texture-compressor

| What | Average | Worst | Limits | |
|---|---|---|---|---|
| Colours, PSNR in dB, 25 textures | 48.05 | 39.46 (`roof_tiles_01_BaseColor`) | 45, 37 | met |
| Normals, average angle in degrees, 23 textures | 1.56 | 3.24 (`stone_01_tile_Normal`) | 2, 4 | met |
| Roughness, PSNR in dB, 24 textures | 43.09 | 39.14 (`brickwall_01_Roughnessbrickwall_01_Metalness`) | 42, 38 | met |

| Picture | Brightness | Mean difference | FLIP | Limits | |
|---|---|---|---|---|---|
| sponza-full | 99.90% | 0.78% | 0.0185 | 1%, 0.02 | met |
| from the unseen place | 99.87% | 0.97% | 0.0199 | 1%, 0.02 | met |
