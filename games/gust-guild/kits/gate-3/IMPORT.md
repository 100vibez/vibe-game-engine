# Sail gate 05

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Road surface y=0 at the station centreline before lateral offset.

Game metres X left Y up Z travel. Gate, gateLamp0–5, roll, batten and sail at plank 45. Root at paint centre. Independent supports at ±2.38 per support-section.json. Terminate ropes on outer faces. Opening 3.80 × 4.00. Paint from 43 to 47 using signal-6. Offset forecast and forecastLamp0–5 by −4 X from preview pivots, place together at each main site in support-section.json. Keep clear of the main camera's sight to split. Shared single set 512 low or 1024 mid.

From green modulo seven use amber until 2, red until 3.5, mint through 7. Lower batten by 4 over first .15 s of red, raise it over last .15. Roll about X at height 4.35 by travel/.23 radians. Sail is authored fully down. Translate by 4 minus downward travel, clip above 4.12 in local Y, hide when parked. Six seams at .59 pitch. No solid shutter. During red cap at 4 m/s for .8 seconds once per passage, bots single file. Keep left dock open.

Gate lamps show current phase. Repeater uses time plus (1200−s+45)/max(4,speed). Illuminate independently in sixths of remaining phase. Swap forecast crown graphic per arrival state (clear sail, diagonal, cross). Preview displays all six amber lights.

For predicted amber or closed overlay diagonal or cross respectively at the forecast root with the same −4 X reset. No overlay for mint. Use board 13 placement XYZ (120.4115, 3.4124, −88.7348) yaw −104.51° for the gate. Terminate ropes at both feet, no posts through feet.

Use support-section.json on the #1596 sweep with vertical pile instances. Use pile-4-shared.zip.
