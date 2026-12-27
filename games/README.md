# Files of games

This folder holds files that belong to a game and not to the engine: its models and their
pictures. Nothing under `crates/` reads it, and no test may depend on it.

```text
games/<game>/kits/<kit>-<version>/
    IMPORT.md          what the kit is and how it is put together
    SHA256SUMS         the checksum of every file of the kit
    mid/parts.json     the parts of one tier: parent, pivot and axis of each
    mid/<part>.glb     one model for each part
    mid/*.png          the pictures that the models share
    low/...            the same kit with fewer triangles
```

## A version is frozen

A kit is committed as its maker froze it, with its checksums, and is not edited afterwards.
A change is a new version in a new folder (`grid-5` after `grid-4`). Only the newest
version of a kit is kept here.

## The large files are in Git LFS

The models (`.glb`), their pictures (`.png`) and the tables of texture coordinates (`.uv0`)
under `games/*/kits/` are kept by [Git LFS](https://git-lfs.com/): git itself holds a
pointer of three lines for each, and the file comes from the LFS storage. `.gitattributes`
in the root says which files.

Install Git LFS once, before you clone or pull:

```sh
git lfs install
```

Without it a checkout has the pointers in the place of the files. Nothing breaks: a program
that draws a kit finds no model and draws its plain fallback, and the tests do not read
this folder. To get the files later, run `git lfs pull`.

Install it before you **add** a kit. Without Git LFS, `git add` puts the whole file into
git, where it stays in the history for good. `python3 scripts/check_kit_files.py` fails on
such a file, and runs on every pull request.

CI does not fetch the files of Git LFS.
