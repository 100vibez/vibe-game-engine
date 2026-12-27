#!/usr/bin/env python3
"""Check that the large files of a game are pointers of Git LFS in git itself.

`.gitattributes` gives the models and the pictures under `games/*/kits/` to Git LFS. A
contributor who adds such a file without Git LFS installed commits the whole file: git
runs no filter that it does not have, and says nothing. The file then stays in the
history for good. This check reads every file of the index that has the attribute
`filter=lfs` and fails when one is not a pointer.

It needs git only, not Git LFS, and reads no file of the LFS storage.

Usage: python3 scripts/check_kit_files.py
Exits 1 and lists every file that is not a pointer.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FIRST_LINE = b"version https://git-lfs.github.com/spec/v1\n"
# A pointer has three short lines. The specification allows up to 1024 bytes.
LARGEST_POINTER = 1024


def git(*arguments: str, text: bytes | None = None) -> bytes:
    """The output of a git command in the repository."""
    result = subprocess.run(
        ["git", *arguments], cwd=REPO, input=text, capture_output=True, check=True
    )
    return result.stdout


def files_of_lfs() -> list[str]:
    """The files of the index that `.gitattributes` gives to Git LFS."""
    tracked = git("ls-files", "-z")
    if not tracked:
        return []
    # The output is: path NUL attribute NUL value NUL, for each path.
    fields = git("check-attr", "-z", "--stdin", "filter", text=tracked)
    parts = fields.split(b"\0")
    triples = zip(parts[0::3], parts[1::3], parts[2::3])
    return [path.decode() for path, _, value in triples if value == b"lfs"]


def is_pointer(path: str) -> bool:
    """Whether the file is a pointer of Git LFS in the index."""
    size = int(git("cat-file", "-s", f":{path}"))
    if size > LARGEST_POINTER:
        return False
    return git("cat-file", "blob", f":{path}").startswith(FIRST_LINE)


def main() -> int:
    files = files_of_lfs()
    whole = [path for path in files if not is_pointer(path)]
    for path in whole:
        print(f"{path}: the whole file is in git, not a pointer of Git LFS")
    if whole:
        print(
            f"\n{len(whole)} of {len(files)} files. Install Git LFS (`git lfs install`), "
            "take the files out of the commit and add them again. See games/README.md."
        )
        return 1
    print(f"{len(files)} files of Git LFS, all pointers")
    return 0


if __name__ == "__main__":
    sys.exit(main())
