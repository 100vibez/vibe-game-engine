# Harbour 14 · shared support parts

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Unit log head y=0 at H−0.75. Toe world −5, sea world −3.50 or local −3.50−(H−0.75) metres before rescaling.

Metres. Read section.json and supports.csv. These are instances. Never draw the unplaced overlapping assembly. X across, Z tangent projected to horizontal, Y world up. Repeat at 8 m on main, 4 m on cuts, interpolate both rows and use actual welded H including corrected plank profile. No duplicates at splits, merges or 1440. Use the base height at jumps and lower cap tops below recovery tiles by at least 0.40. Freestanding kit support-section.json overrides station, r and H.

At each row place two vertical logs at Z ±0.36. Head H−0.75. Dry and wet are Ø0.72, local Y 0 down to −1. Scale X,Z by 0.52/0.72 on narrow plank. Dry origin at head, scale Y by max(0,head+3.02). Place transition at −3.02 scale Y 0.30 for the graded wet boundary. Wet origin min(head,−3.32), scale Y by wet origin +5. Skip zero spans. Split long dry spans into repeated lengths for consistent grain. Bottom always −5. Sea −3.50. Include plank stubs within length. Single band per pair, centred between logs. Band origin at head −1.48. For narrow plank preserve ±0.36 centres, remap each semicircular end of band about its own centre by 0.52/0.72 horizontally. Keep axial dimensions fixed.

Cap local 1 × 0.35 × 1.44 starts at head. Stretch X across rows to width including runoff minus 0.04, shear vertically for bank. A fore-aft side bearer can reuse it rotated. Knee starts at log centre at head, runs +X, duplicate rotated 180° for opposite side. Cross local X length 1, pivot centre. Orient and stretch between adjacent shafts both ways every 6 m down for visible runs over 8 m. Stop bottom diagonals above peak sea. No collision.

328/800 unique triangles at 512/1024, shared set. White comparison shows one exposed pair down to still water with a side bearer. Fit on head, band and waterline in finish crop (728,425)–(1104,765). Painted logs are wider. Mask excludes background bents. Samples follow.

Coordinator override for standard supports. Touching Ø0.72 logs on unchanged 0.72 centres. The plank retains the specific Ø0.52 dimension from 13. Reduce roughness continuously through transition. Common band is unscaled vertically.

pile wood (165, 134) (168, 132) [[108, 59, 55], [91, 49, 36], [91, 48, 36]]

pile boot (163, 264) (165, 270) [[50, 31, 35], [63, 45, 42], [66, 47, 44]]

pile cap (197, 60) (201, 60) [[204, 87, 72], [164, 76, 42], [166, 78, 42]]

target log side (116, 92, 203, 169) [86. 48. 50.]

mid log side (123, 92, 183, 169) [95. 51. 37.]

low log side (123, 92, 183, 169) [95. 51. 37.]
