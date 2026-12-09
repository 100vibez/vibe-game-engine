#!/usr/bin/env python3
"""Lists build output that no build uses any more, and removes it with `--remove`.

Usage:
    python3 scripts/stale_build_output.py            list what would be removed, with sizes
    python3 scripts/stale_build_output.py --remove   remove it

Two kinds of build output are found:

1. The `target` directory of a worktree that no longer exists: a directory beside the main
   working directory named `<main>-*`, or one in `<main>/.claude/worktrees/`, that git no
   longer lists as a worktree but that still holds a `target` directory. Only `target` is
   removed; the rest of such a directory is left alone.
2. Output of toolchains that are no longer installed, in the `target` directory of every
   worktree that exists. The output of one compiled unit (`build/<package>/<hash>`, or an
   entry of `deps`, `build`, `.fingerprint`, `incremental` or `examples`) whose newest file
   is older than the installation of every installed rustup toolchain cannot have been
   built by any of them. When the installation time of a
   toolchain is unknown, this part finds nothing.

Without `--remove` nothing is changed. A directory counts as build output only if it holds
the `CACHEDIR.TAG` or the `.rustc_info.json` that cargo writes. Worktrees with another target directory
(`CARGO_TARGET_DIR`, `build.target-dir`) are not looked at.
"""

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UNIT_DIRS = ("deps", "build", ".fingerprint", "incremental", "examples")


def git(*args):
    """The output of a git command run in the repository of this script."""
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True
    ).stdout


def worktrees():
    """The paths of the worktrees git lists, the main working directory first."""
    paths = []
    for line in git("worktree", "list", "--porcelain").splitlines():
        if line.startswith("worktree "):
            paths.append(Path(line[len("worktree ") :]).resolve())
    return paths


def is_build_output(path):
    """Whether `path` is a target directory written by cargo."""
    if path.is_symlink() or not path.is_dir():
        return False
    return (path / "CACHEDIR.TAG").is_file() or (path / ".rustc_info.json").is_file()


def leftover_targets(main, live):
    """Target directories of worktree directories that git no longer lists."""
    candidates = list(main.parent.glob(f"{main.name}-*"))
    claude = main / ".claude" / "worktrees"
    if claude.is_dir():
        candidates += list(claude.iterdir())
    found = []
    for directory in sorted(candidates):
        target = directory / "target"
        if directory.resolve() not in live and is_build_output(target):
            found.append(target)
    return found


def install_cutoff():
    """The installation time of the oldest installed toolchain, or None if unknown."""
    home = Path(os.environ.get("RUSTUP_HOME", Path.home() / ".rustup"))
    toolchains = home / "toolchains"
    if not toolchains.is_dir():
        return None
    times = []
    for toolchain in toolchains.iterdir():
        # Written when the compiler of the toolchain is installed or updated; adding a
        # component later does not change it.
        manifests = list((toolchain / "lib" / "rustlib").glob("manifest-rustc-*"))
        if not manifests:
            return None
        times.append(min(m.stat().st_mtime for m in manifests))
    return min(times) if times else None


def walk(path):
    """Every file and directory below `path`, `path` included, without following links."""
    yield path
    if path.is_dir() and not path.is_symlink():
        for root, dirs, files in os.walk(path):
            for name in dirs + files:
                yield Path(root) / name


def size_of(path):
    """The disk space that removing `path` gives back.

    A file with hard links outside `path`, such as a test program that cargo also links into
    the profile directory, keeps its space and is not counted.
    """
    links = {}
    for item in walk(path):
        info = item.lstat()
        key = (info.st_dev, info.st_ino)
        seen, _, _ = links.get(key, (0, 0, 0))
        links[key] = (seen + 1, info.st_nlink, info.st_blocks * 512)
    return sum(size for seen, nlink, size in links.values() if seen >= nlink)


def newest_change(path):
    """The newest modification time of `path` and everything below it."""
    return max(item.lstat().st_mtime for item in walk(path))


def is_profile_dir(path):
    """Whether `path` holds the output of one profile, such as `target/debug`."""
    return (path / ".cargo-lock").is_file() or (path / ".fingerprint").is_dir()


def profile_dirs(target, depth=3):
    """The directories in `target` that hold the output of one profile and target.

    They are `debug`, `<triple>/debug`, `llvm-cov-target/<triple>/debug` and the like.
    """
    found = []
    for child in sorted(target.iterdir()):
        if not child.is_dir() or child.is_symlink():
            continue
        if is_profile_dir(child):
            found.append(child)
        elif depth > 1:
            found += profile_dirs(child, depth - 1)
    return found


def is_package_dir(path):
    """Whether `path` is `build/<package>` of cargo's layout with one folder per unit."""
    if not path.is_dir() or path.is_symlink():
        return False
    return any((child / "fingerprint").is_dir() for child in path.iterdir())


def units(profile):
    """The entries of a profile directory that belong to one compiled unit each."""
    for name in UNIT_DIRS:
        folder = profile / name
        if not folder.is_dir():
            continue
        for entry in sorted(folder.iterdir()):
            if name == "build" and is_package_dir(entry):
                yield from sorted(entry.iterdir())
            else:
                yield entry


def old_toolchain_output(target, cutoff):
    """Units in `target` older than the installation of every installed toolchain."""
    found = []
    for profile in profile_dirs(target):
        found += [unit for unit in units(profile) if newest_change(unit) < cutoff]
    return found


def human(size):
    """A size in bytes as a short text."""
    if size < 1024**2:
        return f"{size / 1024:.1f} KB"
    if size < 1024**3:
        return f"{size / 1024**2:.1f} MB"
    return f"{size / 1024**3:.1f} GB"


def report(title, paths):
    """Prints `paths` with their sizes and returns the total size."""
    sizes = [(path, size_of(path)) for path in paths]
    total = sum(size for _, size in sizes)
    print(f"{title}: {len(sizes)} entries, {human(total)}")
    for path, size in sizes:
        print(f"  {human(size):>9}  {path}")
    return total


def remove(path):
    """Removes a file or a directory tree, and its folder in `build` if that is now empty."""
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink()
    if path.parent.parent.name == "build" and not any(path.parent.iterdir()):
        path.parent.rmdir()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--remove", action="store_true", help="remove what is listed")
    args = parser.parse_args()

    live = worktrees()
    main_dir = live[0]
    leftovers = leftover_targets(main_dir, set(live))
    cutoff = install_cutoff()
    old = []
    if cutoff is None:
        print("Installation time of the toolchains unknown: old toolchain output not looked for.")
    else:
        for tree in live:
            if is_build_output(tree / "target"):
                old += old_toolchain_output(tree / "target", cutoff)

    total = report("Target directories of removed worktrees", leftovers)
    total += report("Output of toolchains no longer installed", old)
    if not args.remove:
        print(f"Would remove {human(total)}. Run with --remove to remove it.")
        return 0
    for path in leftovers + old:
        remove(path)
    print(f"Removed {human(total)}.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
