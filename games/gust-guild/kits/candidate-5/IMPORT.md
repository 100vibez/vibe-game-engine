# Bobbin + Pip · candidate 5 · import check

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Tyres touch y=0 at road level. Root midway between axles.

Field racers ship complete with paint and UV0 baked.

1. **Verify** with `shasum -a 256 -c SHA256SUMS` in the extracted ZIP. Use one tier at a time. Load the 13 pivot-local GLBs named in parts.json by file path with adjacent shared PNGs intact. Local scale 1, identity rest rotation, translate by pivot XYZ in metres.

2. **Axes and bounds.** Root on road halfway between axles. Y up, nose +Z. Positive X appears at screen left in the supplied rear view. Confirm orientation by the bag and fans. Solid rest bounds excluding silk 1.920 long × 1.600 wide × 1.410 high. Loaded chassis mass 190 kg, centre (0,0.27,0). Tyres touch y=0. Confirm full bump steering clearance.

3. **Materials.** No whole-entity override. Mid 35,818 triangles, two opaque materials, two 1024 sets. Low 9,994, one opaque material and one 512 set. Each set has sRGB colour, linear +Y normal and linear ORM (R occlusion, G roughness, B metal). UV0 only. No alpha test on hair. Check for texture duplication across files and eight racers. Slots are not draw counts.

|Part|Root pivot XYZ|Motion check|
|---|---|---|
|shell, bracket1, bracket-1|(0,0,0)|Fixed. Both red brackets stay put.|
|wheel1_1, wheel-1_1|(±0.61,0.30,0.60)|Steer about Y before local X spin. Maximum inner lock 33.4° each way. Width 0.28.|
|wheel1_-1, wheel-1_-1|(±0.63,0.30,−0.60)|Spin only. Width 0.34. All wheels travel −0.035 to +0.065 along Y. Roll +1 rad per 0.30 m forward, no sliding.|
|fan1|(−0.049,0.505,−0.927)|Z rotation −55° parked to 0° charged.|
|fan-1|(−0.358,0.549,−0.927)|Z rotation +55° parked to 0° charged. Test separately and together. Both pivots are negative X.|
|Pip|(0.024,0.526,−0.164)|Z lean from hips. Hold 0° for import. Diagnostic ±3° only, check grips and seat.|
|head|(0.059,0.963,−0.064)|Parent Pip. Follow hip transform, then Y yaw. Rest 0°, diagnostic ±10°. Eyes clear of wheel.|
|silk1, silk-1|(±0.63,0.252,−0.892)|Two opposed faces per tail, twisted for front and side visibility. Fixed speed poses, no spin or collision. Hide at rest. No motion trail simulation in GLB.|

4. **Return evidence.** Compare both tiers from rear, side and chase. Check the sunlit peach sidewalls, intact fur tips, seated hips, unobstructed flower and fan sweep. Record duplicate images, actual calls, missing parts, flicker or seams. No skeletal animation required.

All pivots use absolute rest coordinates in the kart frame. For a local hierarchy subtract the Pip pivot from the head pivot once, giving (0.035,0.437,0.100) before rotation. Both bezels are fixed with bracket1.
