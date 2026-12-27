# Spool Square · deck 5

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

On both edges the 0.35 m scallop strip runs from U .125 inward tips to U .250 straight at runoff. The atlas already has that coverage. Use the same outward order on both sides. The worked GLB is already left-positive. Never negate its vertices on import.

Road surface at main s65, y=0. Edge drops 0.40 m.

Use section.json and rail-section.json as design data for [#1596](https://github.com/100vibez/vibe-game-engine/issues/1596). No engine parser assumed. The GLB is a 10 m worked sweep at main 65–75, in the s65 tangent frame. Do not repeat this example bend.

Use main.csv, cloth.csv and plank.csv. Station is 3D arc length. Use the banked left vector X and up Y. Positive bank lifts the right edge. Emit centre − r X + height Y. Use one flat deck across bank. Scallops occupy the inside 0.35 m and share deck grip. Runoff 0.60, outer binding drops 0.40. One repeating atlas, wrap V by station / 10. U per section.json. Use 1 m rows low, 0.25 m mid, refine from the collision samples at joins. Seven strips give 140/560 triangles per 10 m, caps 240/800, one 512²/1024² set. Close 1440 to 0 with continuous UV phase. One collision surface per kind, smooth joins, no paint steps.

Weld the union of main and branch across each overlap. Blend height and bank, omit buried trim, never draw coplanar sheets. Run dividing rails only beyond the 10 m separation limit and clear merge gates. See rail-section.json for the companion to the already frozen rail-3-shared.zip. Sweep its invisible rounded collider, instance the visible parts by edge arc length at 2 m. Share the end post and interior tie. Keep 0.60 m runoff free. At the start ease the visible rail axis to ±7.60 at s −1.20 and +1.20. One rope crosses zero clear of both feet. Keep collision on the runoff boundary.

Historical colour calibration. Standard sRGB white studio test of the actual matte material, unchanged specular IOR. Fit resized to 516 × 370. Median 10 × 8 pixels at deck (465,179), runoff (284,147), trim (328,153). Target → mid → low.

- Deck 85/57/141 → 86/55.5/140 → 85/55/139

- Runoff 79/53/132 → 80/54/131 → 80.5/54/131

- Trim 252/214/211 → 251/214/211 → 251/214/211

The low atlas is deliberately calibrated for grazing angles. Check from above as well. The starting rail axis override is in rail-section.json.

At the arch, board 01 overrides the usual pitch. Centre a 2.40 m bay on s0 at |r|7.60. Posts at −1.20 and +1.20. Stretch only the free rope between attachments and resume 2 m outward.
