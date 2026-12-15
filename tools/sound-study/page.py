"""The page to listen to the sounds: every WAV with a player, grouped by family, with one
line on its model and parameters, its checks and its pictures. No external resources."""

import html
import os

FAMILY_TITLES = {
    "impacts": "Impacts (modal synthesis)",
    "steps": "Footsteps",
    "water": "Water",
    "rain": "Rain",
    "air": "Wind and fire",
    "blasts": "Shots and an explosion",
}

STYLE = """
body { font: 15px/1.45 system-ui, sans-serif; margin: 2em auto; max-width: 980px;
       color: #1d1d1f; background: #fafafa; padding: 0 1em; }
h1 { font-size: 1.5em; } h2 { margin-top: 2em; border-bottom: 1px solid #ccc; }
.sound { background: #fff; border: 1px solid #ddd; border-radius: 6px; padding: .7em 1em;
         margin: .8em 0; }
.name { font-weight: 600; font-family: ui-monospace, monospace; }
.model { color: #333; margin: .2em 0 .4em; }
.checks { color: #666; font-size: .85em; }
audio { width: 100%; margin: .3em 0; }
details img { display: block; max-width: 100%; margin: .3em 0; }
.bad { color: #b00; font-weight: 600; }
"""

INTRO = """
<p>Sounds made by models, for issue #973. Each is computed from a seed by the Python
prototype in <code>tools/sound-study/</code>; the decision record is ADR-0124. Listen with
headphones or good speakers, at one volume for the whole page.</p>
<p>Levels: the files of one group share one gain, so that their levels compare: the three
forces of one material (soft is quieter than hard, as it would be in a game), the light and
the heavy rain, the shot outdoors and in a room. Every other file is scaled on its own to a
peak of -1.5 dBFS, or lower for the steady sounds (stream, wind, fire). Nothing here is a
recording.</p>
<p>What to judge: does it sound like the thing, would it pass in a game beside recordings,
do the three versions in one file differ enough, and which family is worth building.</p>
"""


def sound_block(item, check):
    name = item["name"]
    status = ""
    if check is not None:
        flag = "" if check["ok"] else ' <span class="bad">FAILED</span>'
        status = (f'{check["seconds"]} s, {"stereo" if check["channels"] == 2 else "mono"}, '
                  f'peak {check["peak_db"]} dBFS{flag}')
    return f"""
<div class="sound">
  <div class="name">{html.escape(name)}.wav</div>
  <div class="model">{html.escape(item["about"])}</div>
  <audio controls preload="none" src="{html.escape(name)}.wav"></audio>
  <div class="checks">{status}</div>
  <details><summary>Spectrogram and waveform</summary>
    <img src="{html.escape(name)}.spectrum.png" alt="spectrogram of {html.escape(name)}">
    <img src="{html.escape(name)}.wave.png" alt="waveform of {html.escape(name)}">
  </details>
</div>"""


def write_page(out_dir, sounds, checks):
    parts = ["<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">",
             "<title>Sounds of the world made by models</title>",
             f"<style>{STYLE}</style></head><body>",
             "<h1>Sounds of the world made by models</h1>", INTRO]
    for family, title in FAMILY_TITLES.items():
        entries = [e for e in sounds if e["family"] == family]
        if not entries:
            continue
        parts.append(f"<h2>{html.escape(title)}</h2>")
        for entry in entries:
            if entry.get("about"):
                parts.append(f'<p class="model">{html.escape(entry["about"])}</p>')
            for item in entry["items"]:
                parts.append(sound_block(item, checks.get(item["name"])))
    parts.append("</body></html>\n")
    with open(os.path.join(out_dir, "index.html"), "w", encoding="utf-8") as file:
        file.write("\n".join(parts))
