# Timing line · corrected sheet 01

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Road surface y=0 at the station centreline before lateral offset.

Bind to the #1596 frame at main 0 = 1440. X is left, Y up, Z forward. The gantry is rigid. Apply each root pivot once. Four lens placements numbered 0 to 3 from driver’s right to left, at y5.84. Switch their material intensity in the game. All four appear in the colour proof. Start dark, add red 0/1/2 at −3/−2/−1 s. Green alone at 0 enables drive and goes dark at +1. No moving meshes or collision. The scoring plane is invisible and runs through the beam.

Treat part grid as longitudinal decal coordinates. Map each vertex (x,y,s) with r=−x through the banked frame at s mod 1440 with 4 mm draw bias only. No physical step. U marks open forward, rows −15/−11/−7/−3, r ±2.1, two 0.50 check rows about zero. Clip across width if needed. Centres ±8.60, outside 18.80, clear 15.60. Beam length 16.4. Rail posts r ±7.60 at s ±1.20. The rope clears both feet.

Centre the 2.40 rail bay at zero then resume 2 m. Separate pile-4 instances in support-section.json at the two feet. Each pair is 4.25 m long under the 0.75 build-up. Rounded 5.60 × 0.36 × 2.30 lamp case with 0.14 gold border. Domes Ø1.064 project 0.18. Twelve folded pleats per fan, alternating ±0.10 from their plane. Slots in both caps. Top y11.30, overall 18.80 × 1.60. Low front checks only. 1572/1600 at 512, 5036/6000 at 1024. White studio against finish, 48.3 pixels per metre. The painted feet sit higher in perspective. Lamp bank scaled by coordinator decision, centres at ±0.645 and ±1.935.

grid post (90, 384) (97, 384) [[193, 21, 25], [194, 34, 34], [193, 34, 34]]

grid cream (202, 272) (195, 280) [[252, 212, 168], [251, 212, 168], [251, 212, 169]]

grid dark (249, 273) (250, 280) [[42, 35, 74], [42, 35, 74], [42, 35, 74]]

lit gold target lit half [252. 199.   2.]

lit gold mid lit half [255. 198.  32.]

lit gold low lit half [255. 198.  32.]

turquoise target lit half [ 16. 195. 196.]

turquoise mid lit half [ 30. 195. 195.]

turquoise low lit half [ 30. 195. 195.]

Use support-section.json on the #1596 sweep with vertical pile instances. Use pile-4-shared.zip.
