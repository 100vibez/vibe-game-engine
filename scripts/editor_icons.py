#!/usr/bin/env python3
"""Writes the icon constants of the editor from the official mapping of its icon font.

    python3 scripts/editor_icons.py                    download the package, write icons.rs
    python3 scripts/editor_icons.py --package FILE     use a package already downloaded
    python3 scripts/editor_icons.py --check            only check that icons.rs is up to date

The editor's icons are the fonts of Phosphor 2.1.2, regular and fill (MIT), bundled in
`crates/vibe-editor/assets/icons/` (ADR-0037). The editor names an icon by what it means
(`PLAY`, `MESH`); the table `ICONS` below gives the official name of the icon for each meaning.
No code point is typed by hand: they come from `selection.json`, the mapping that ships with
each font in the release package `@phosphor-icons/web` on npm.

The script downloads that package (about 12 MB) and refuses it unless its SHA-512 is the one
npm publishes for the version. It reads the package in memory and unpacks nothing. Before it
writes, it checks that:

- the bundled fonts are byte for byte the fonts of the package;
- every official name of the table is in the mapping of both weights, at the same code point.

It then writes `crates/vibe-editor/src/shell/icons.rs`. With `--check` it writes nothing and
fails when the file differs from what it would write.

After a change of the table, run the tests of the editor: one fails when the font lacks a glyph,
and the contact sheet of every icon (`tests/snapshots/icon_contact_sheet.png`) changes and is
checked by eye against the official catalogue at <https://phosphoricons.com>.

Needs only the Python standard library.
"""

import argparse
import base64
import hashlib
import io
import json
import sys
import tarfile
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "crates" / "vibe-editor" / "src" / "shell" / "icons.rs"
FONTS = ROOT / "crates" / "vibe-editor" / "assets" / "icons"

PACKAGE = "@phosphor-icons/web"
VERSION = "2.1.2"
URL = f"https://registry.npmjs.org/{PACKAGE}/-/web-{VERSION}.tgz"
# The `dist.integrity` of the version, as the npm registry publishes it.
INTEGRITY = (
    "sha512-rPAR9o/bEcp4Cw4DEeZHXf+nlGCMNGkNDRizYHM47NLxz9vvEHp/Tt6FMK1NcWadzw/pFDPnRBGi/ofRya958A=="
)
# Refuses a download larger than this, in bytes.
MAX_SIZE = 32 << 20

# The two weights: the bundled file, its path in the package, and the suffix that the
# mapping of the weight adds to each official name.
WEIGHTS = [
    ("Phosphor.ttf", "package/src/regular/Phosphor.ttf", "package/src/regular/selection.json", ""),
    (
        "Phosphor-Fill.ttf",
        "package/src/fill/Phosphor-Fill.ttf",
        "package/src/fill/selection.json",
        "-fill",
    ),
]

# Group heading, then (constant, official name, what it means in the editor).
ICONS = [
    "Kinds of entity and of component",
    ("MESH", "cube", "An entity with a mesh; a model file"),
    ("DIRECTIONAL_LIGHT", "sun", "A directional light"),
    ("POINT_LIGHT", "lightbulb", "A point light"),
    ("SPOT_LIGHT", "flashlight", "A spot light"),
    ("CAMERA", "video-camera", "A camera"),
    ("SKY", "cloud-sun", "A sky; an environment map"),
    ("AMBIENT_LIGHT", "sun-dim", "Ambient light, which comes from everywhere"),
    ("FOG", "cloud-fog", "Fog"),
    ("EXPOSURE", "aperture", "The exposure of a camera"),
    ("COLLIDER", "bounding-box", "A collider"),
    ("RIGID_BODY", "atom", "A rigid body"),
    ("AUDIO_SOURCE", "speaker-high", "A source of sound"),
    ("REFLECTION_PROBE", "sphere", "A reflection probe"),
    ("CHARACTER", "person-simple-run", "A character"),
    ("DOOR", "door", "A door or a trigger"),
    ("EMPTY", "crosshair-simple", "An entity with no visible component"),
    ("TRANSFORM", "arrows-out-cardinal", "The transform of an entity"),
    ("SCRIPT", "file-code", "Code of the game"),
    ("TAG", "tag", "A tag"),
    ("TILE_LAYER", "grid-nine", "A layer of tiles"),
    "Kinds that a game names for its components (ADR-0094)",
    ("GAME_COMPONENT", "puzzle-piece", "A component of the game that names no kind of its own"),
    ("DOOR_OPEN", "door-open", "A door that opens"),
    ("KEY", "key", "A key"),
    ("COIN", "coin", "A coin; something to collect"),
    ("STAR", "star", "A star; something to collect"),
    ("GIFT", "gift", "Something to pick up"),
    ("HAND_GRABBING", "hand-grabbing", "Something to carry"),
    ("PRESS", "arrow-line-down", "Something pressed: a plate, a button"),
    ("SWITCH", "toggle-left", "A switch"),
    ("POWER", "lightning", "Power; something that powers another"),
    ("FLAG", "flag", "A flag; a checkpoint"),
    ("FINISH", "flag-checkered", "The end of a level"),
    ("EXIT", "sign-out", "An exit"),
    ("PLACE", "map-pin", "A place: a spawn point, a waypoint"),
    ("PATH", "footprints", "A path"),
    ("TARGET", "target", "A target"),
    ("HEALTH", "heart", "Health"),
    ("WEAPON", "sword", "A weapon"),
    ("PROTECTION", "shield", "Protection"),
    ("DANGER", "skull", "Danger; an enemy"),
    ("REWARD", "trophy", "A reward"),
    ("FIRE", "fire", "Fire; damage"),
    ("WATER", "drop", "Water; a liquid"),
    ("TIMER", "timer", "A timer"),
    ("DIALOGUE", "chat-circle-dots", "Dialogue"),
    ("MUSIC", "music-note", "Music"),
    ("CONTROLLER", "game-controller", "Input; what a player controls"),
    "Files",
    ("FOLDER", "folder", "A folder"),
    ("FOLDER_OPEN", "folder-open", "An open folder"),
    ("FILE", "file", "A file of another kind"),
    ("TEXTURE", "image", "A texture or an image"),
    ("SCENE", "mountains", "A scene"),
    ("MATERIAL", "palette", "A material"),
    ("SOUND", "waveform", "A sound"),
    ("PROJECT", "package", "A project"),
    "Play",
    ("PLAY", "play", "Play"),
    ("PAUSE", "pause", "Pause"),
    ("STEP", "skip-forward", "Step one frame"),
    ("STOP", "stop", "Stop"),
    ("RESTART", "arrow-counter-clockwise", "Restart the scene of the game"),
    "Viewport",
    ("SELECT_TOOL", "cursor", "The select tool"),
    ("MOVE_TOOL", "arrows-out-cardinal", "The move tool"),
    ("ROTATE_TOOL", "arrow-clockwise", "The rotate tool"),
    ("SCALE_TOOL", "arrows-out", "The scale tool"),
    ("WORLD_SPACE", "globe-simple", "Tools act in world space"),
    ("LOCAL_SPACE", "cube-transparent", "Tools act in the entity's own space"),
    ("SNAP", "magnet", "Snapping"),
    ("GRID", "grid-four", "The grid"),
    ("PERSPECTIVE", "perspective", "The projection of the view"),
    ("CAMERA_SPEED", "gauge", "The speed of the camera"),
    ("STATISTICS", "chart-bar", "Statistics of the frame"),
    ("LIT", "sun-dim", "The view mode"),
    ("FOCUS", "crosshair", "Frame the selection"),
    ("MARKERS", "shapes", "The markers of what draws nothing: the Gizmos menu"),
    "Rows and fields",
    ("VISIBLE", "eye", "Visible"),
    ("HIDDEN", "eye-closed", "Hidden"),
    ("LOCKED", "lock-simple", "Cannot be selected in the viewport"),
    ("UNLOCKED", "lock-simple-open", "Can be selected in the viewport"),
    ("EXPAND", "caret-right", "A closed branch or section"),
    ("COLLAPSE", "caret-down", "An open branch or section; a drop-down"),
    ("MORE", "dots-three-vertical", "More commands"),
    ("RESET", "arrow-counter-clockwise", "Back to the default value"),
    "Commands",
    ("SEARCH", "magnifying-glass", "Search"),
    ("FILTER", "funnel-simple", "Filter"),
    ("ADD", "plus", "Add or create"),
    ("CLOSE", "x", "Close"),
    ("SETTINGS", "gear-six", "Settings"),
    ("SAVE", "floppy-disk", "Save"),
    ("BUILD", "hammer", "Build"),
    ("IMPORT", "download-simple", "Import"),
    ("REFRESH", "arrows-clockwise", "Refresh"),
    ("LIST_VIEW", "list", "Show as a list"),
    ("GRID_VIEW", "squares-four", "Show as a grid"),
    ("UNDO", "arrow-u-up-left", "Undo"),
    ("REDO", "arrow-u-up-right", "Redo"),
    "Messages",
    ("INFO", "info", "Information"),
    ("WARNING", "warning", "A warning"),
    ("ERROR", "x-circle", "An error"),
    ("SUCCESS", "check-circle", "Done"),
    ("NOTIFICATIONS", "bell-simple", "Notifications"),
    ("BUSY", "circle-notch", "Work in progress"),
    "Panes",
    ("HIERARCHY", "tree-structure", "The Hierarchy pane"),
    ("VIEWPORT", "cube-focus", "The Viewport pane"),
    ("INSPECTOR", "sliders-horizontal", "The Inspector pane"),
    ("ENVIRONMENT", "globe-hemisphere-west", "The Environment pane: sky, sun, light and fog"),
    ("ASSETS", "folders", "The Assets pane"),
    ("CONSOLE", "terminal-window", "The Console pane"),
    ("SELECT_HINT", "cursor-click", "Select something to see it"),
]


def entries():
    return [entry for entry in ICONS if isinstance(entry, tuple)]


def download():
    print(f"Downloading {URL}", file=sys.stderr)
    request = urllib.request.Request(URL, headers={"User-Agent": "editor_icons"})
    with urllib.request.urlopen(request, timeout=60) as response:
        data = response.read(MAX_SIZE + 1)
    if len(data) > MAX_SIZE:
        sys.exit(f"{URL} is larger than {MAX_SIZE} bytes; refused.")
    return data


def check_integrity(data):
    algorithm, _, expected = INTEGRITY.partition("-")
    digest = base64.b64encode(hashlib.new(algorithm, data).digest()).decode()
    if digest != expected:
        sys.exit(f"The package is not {PACKAGE} {VERSION}: its {algorithm} differs from npm's.")


def package_files(data):
    """The members of the package that the script reads, by their path in the archive."""
    wanted = {path for _, font, mapping, _ in WEIGHTS for path in (font, mapping)}
    files = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for member in archive.getmembers():
            if member.name in wanted and member.isfile():
                files[member.name] = archive.extractfile(member).read()
    missing = sorted(wanted - files.keys())
    if missing:
        sys.exit(f"Not in the package: {', '.join(missing)}")
    return files


def code_points(selection):
    """Official name -> code point. A name may list aliases after a comma."""
    points = {}
    for icon in json.loads(selection)["icons"]:
        properties = icon["properties"]
        for name in properties["name"].split(","):
            points[name.strip()] = properties["code"]
    return points


def check_fonts(files):
    for bundled, font, _, _ in WEIGHTS:
        path = FONTS / bundled
        if not path.is_file():
            sys.exit(f"{path} is missing; copy it from {font} of the package.")
        if path.read_bytes() != files[font]:
            sys.exit(f"{path} is not the font of the package ({font}).")


def resolve(files):
    """Constant -> code point, checked against the mapping of both weights."""
    mappings = [(code_points(files[mapping]), suffix) for _, _, mapping, suffix in WEIGHTS]
    resolved = {}
    errors = []
    for constant, name, _ in entries():
        points = {mapping.get(name + suffix) for mapping, suffix in mappings}
        if None in points:
            errors.append(f"{constant}: `{name}` is not in the mapping of every weight")
        elif len(points) > 1:
            errors.append(f"{constant}: `{name}` has other code points in the two weights")
        else:
            resolved[constant] = points.pop()
    if errors:
        sys.exit("\n".join(errors))
    return resolved


def render(resolved):
    out = [
        "//! The icons of the editor: code points of the Phosphor icon font (MIT), the same in its",
        "//! regular and fill weights (ADR-0037).",
        "//!",
        f"//! Generated by `scripts/editor_icons.py` from `selection.json` of {PACKAGE} {VERSION}.",
        "//! Do not edit: change the table of the script and run it again.",
        "//!",
        "//! An icon is drawn in the font family [`super::theme::icons`] or",
        "//! [`super::theme::icons_fill`], never in a family of text.",
    ]
    for entry in ICONS:
        if isinstance(entry, str):
            out += ["", f"// {entry}", ""]
            continue
        constant, name, meaning = entry
        out.append(f"/// {meaning}: `{name}`.")
        out.append(f"pub const {constant}: char = '\\u{{{resolved[constant]:x}}}';")
    out += [
        "",
        "/// Every icon: the name of its constant, its official name, and its code point.",
        f"pub const ALL: [(&str, &str, char); {len(entries())}] = [",
    ]
    out += [f'    ("{constant}", "{name}", {constant}),' for constant, name, _ in entries()]
    out.append("];")
    return "\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--package", type=Path, help="the package, already downloaded (.tgz)")
    parser.add_argument("--check", action="store_true", help="only check that icons.rs is up to date")
    args = parser.parse_args()
    data = args.package.read_bytes() if args.package else download()
    check_integrity(data)
    files = package_files(data)
    check_fonts(files)
    text = render(resolve(files))
    if args.check:
        if not OUTPUT.is_file() or OUTPUT.read_text(encoding="utf-8") != text:
            sys.exit(f"{OUTPUT.relative_to(ROOT)} is not what the script writes; run it again.")
        print(f"{OUTPUT.relative_to(ROOT)} is up to date ({len(entries())} icons).")
        return
    OUTPUT.write_text(text, encoding="utf-8")
    print(f"Wrote {OUTPUT.relative_to(ROOT)} ({len(entries())} icons).")


if __name__ == "__main__":
    main()
