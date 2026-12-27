# Tide Clock 12

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Drum base y=0 at world −1.2306. Sea local −2.2694.

Horizontal tangent frame at 954, X left Y up Z travel. Set housing at r −12.20, forward +5.20, world Y −1.2306. Use pile-4 under drum. Fixed bracket and face. Pivot hand at (0,3.68,−5.20) relative to housing. Rotate about local Y by +θ. Sleeve underside world Y 1.8994. Verify it clears the low rope. Share 512² low (1748 triangles) or 1024² mid (6788).

Phase seconds t from green modulo 5. Park upstream θ=0. Amber through 2, red [2,3.2), mint from 3.2. During red θ=45° × (1−cos(2π(t−2)/1.2)). Full reach at 2.60. Each point d along hand relative to spindle moves to X=−d sin θ and Z=−d cos θ. No full turn. Sign 894 points right. Drain six bars per phase, faster warning ticks and one whoosh each way.

Use #1596 section.json to project phase ticks on bank, no collision on artwork. During red sweep capsule of radius .55 along d=0…10.65 continuously against loaded footprints in left 5 m, velocity ×.60 once per cycle. Keep standard ropes and right 7 m clear. No push. Studio fit uses oblique hand. Sleeve diameter 1.10. Raised spindle 0.20. Preserve the 0.11 clearance.

clock dial (566, 398) (548, 427) [[35, 160, 159], [35, 159, 156], [34, 158, 155]]

clock sleeve (967, 659) (961, 645) [[250, 54, 62], [239, 53, 60], [238, 53, 60]]

clock crest (630, 345) (604, 345) [[253, 234, 199], [254, 233, 198], [254, 233, 198]]

clock tip (1329, 681) (1322, 663) [[253, 197, 6], [248, 197, 34], [248, 197, 34]]

Use support-section.json on the #1596 sweep with vertical pile instances. Use pile-4-shared.zip.
