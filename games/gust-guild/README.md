# Gust Guild

The files of the kart game Gust Guild (tracker #1590): the kits of models that its track,
its racers and its scenery are put together from. The layout of a kit, and how the large
files are kept, is in [the page of this folder's parent](../README.md).

Nothing under `crates/` reads this folder, and no test depends on it.

## The kits

Each folder under `kits/` is one kit as its maker froze it, with `IMPORT.md` (what it is
and how it is put together), `SHA256SUMS` (the checksum of every file) and one folder for
each tier, `mid` and `low`. `field-2` holds eight racers, each a kit of its own.

[`kits/PARTS-FORMAT-2.md`](kits/PARTS-FORMAT-2.md) is the maker's note on `parts.json`, the
list of the parts of a tier: metres, +Y up, +Z forward, +X at the driver's left seen from
behind; every pivot from the root of the kit; a role for each part.

To check a kit after a checkout with Git LFS:

```sh
cd games/gust-guild/kits/candidate-5 && sha256sum -c SHA256SUMS
```

## Where they come from

Each kit was unpacked from one archive of the maker and nothing in it was changed. The
checksum is that of the archive.

| Kit | Files | MiB | SHA-256 of the archive |
|---|---|---|---|
| `candidate-5` | 39 | 9.1 | `886f674ae8586b188014c45e66cf6c182037f65b8138e9ba4f679c8a34bbba11` |
| `clack-3` | 52 | 2.5 | `0746753b09ddc2401525c85e04e34d0d0b6a997aa00b94c80fa5783074925634` |
| `clock-3` | 18 | 2.2 | `72b63272908d8203df388f0332d82459ecdc3d726e4223c7bd56d25218badfe9` |
| `crest-2` | 13 | 2.5 | `2156a37df9fe466b693fd33dab566cd700bd0a4bdbe2932690beaa0128b1fdee` |
| `deck-4` | 12 | 2.8 | `d6400ae3dc18c295f871a64d49dca6e29631aca91007c99c2eef8baab231a9bf` |
| `dye-3` | 20 | 2.3 | `8cc903a0e1fdf6b7ef2f8ea5eecb69a46ba4f5e5b640959c397b400d81d6583d` |
| `factory-4` | 17 | 2.6 | `6487720c5d17ea8340b827b7d9c33e82abdfcf0ad6adeea567fa78531aed6bc0` |
| `field-2` | 399 | 33.4 | `9cfd3c308b775508c06725c45322638fa47ea2788daff6f152e5b078335321d5` |
| `gate-3` | 29 | 2.6 | `6fdb35477f5d97bf4c6aafd2f576ad116c63ad4482e83c5a0b144d8f464000ab` |
| `glider-3` | 20 | 2.7 | `770204def08ed80935d0be89fbf55f6c0193f34582fdf18e136629bc6b55699b` |
| `grid-6` | 22 | 2.5 | `33ae49d5fab8cb5b7319969605afabaaa85e7a90d2ffbea65b2a2236d7dcd8ec` |
| `harbour-2` | 41 | 3.3 | `30784085f5051083d15c28056b0cfe808acdb8d76d2f2d7a323ab32e1541097c` |
| `mill-2` | 19 | 2.0 | `2885a439510b08d5e9a0c3eebea83255d7ce5456c5f967650f675dd1541f58a2` |
| `mint-2` | 54 | 2.7 | `a8e2415717ff12d1e7d884ea554b636a6adb015925c79a14fb34b5f42123aca5` |
| `pad-2` | 12 | 0.4 | `1ea67c0b2623314b8c13b075a44dec76e166cc36dc5b3e0ee7c35ea99a7b335a` |
| `pile-4` | 26 | 3.6 | `7f3bb449877754108c3f82c9b34098447e105611f0d135919c58d8c9121b85b5` |
| `pinwheel-3` | 19 | 2.2 | `10b9281669a3b1b3746bc842caa4f1d76dafe196c6624894fddccedc76851509` |
| `plank-3` | 21 | 2.8 | `e83d13e86dc046be2b92b5ec1d19dadbade612e08b951d70fe1c81dea0f71f9b` |
| `press-3` | 19 | 2.0 | `3c4c011ce9c2e941d4193bfbd8bd5e6b8435e8d7caecd70fd999bc40aff49be4` |
| `racks-4` | 13 | 2.0 | `9dcf3506c22cefb7fa3bd6148af4fe4d3d7976a0734f9c856ec7eebdf535152b` |
| `rail-3` | 21 | 5.1 | `8668efc45873725f4d1b09f3cf3de07d3d3bbc5e2451559abf8297b4207e8354` |
| `signal-6` | 55 | 1.2 | `ce3d9c854b34bc9f3ce9cdd2a0caceb1820611f62865f27ee3bac7f40c130276` |
| `spool-3` | 15 | 2.9 | `20f3af147143e232fb9cad5de27487d06b79fe87a2a0df3c1bfe7fa028a5fa84` |
| `tools-4` | 22 | 2.5 | `f7d39ab9675186190045d88982a1c7d449d4f8d666dea3c5e141b654f8b13ed9` |
| `vats-3` | 13 | 1.7 | `8cdc5d4a8dbaab09eeb7164630ffcd9338c5777090de06a013ebc132b640592a` |
| `whale-2` | 23 | 1.9 | `0a3ecb277d18f5344f3ed2e9b4fff22a24b93c00b8e658ae83dda0a686a01084` |

26 kits, 1,014 files, 101.4 MiB. Of these, 849 models and pictures (99.8 MiB) are in Git LFS, and the lists, tables and notes are in git itself.
