# Sail Loft 13 · #1596

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Road datum y=0 on the plank centreline. Bed extends to −0.40.

Use section.json repeats and corrected profile.csv. GLBs are local sections only. Map X across and Z along local station. Board and bed span the sampled paint width, not the runoff. Clip each end, never stretch board pitch. Mirror edge by rotating π around Y and placing at the end of each left interval. Use deck-4 on the main dock. No double surface. Weld paint vertices and outside supports. Remove internal ropes across joins. Place nose pieces flush and clip all overlaps.

At each vertex project to nearest main centre segment in XZ. Extend bank plane. Blend to raw plank Y by weight in section.json. From 72 to 106 smooth projected heights with ±10 triangular filter (11−|i|)/121 mixed by smoothstep(0,4,g) × min(1,(s−72)/8,(106−s)/8), g outside main paint. Resolve exactly on the common seam. Use profile.csv as corrected samples. No step, boost or trigger at either seam. Lock route by local 32 or main 1237.11 and require local 56 or main 1265 before 1330.

Use pile-4 narrow hardware including upper 1.60 within total length. Gate and its pile caps independent at 45. Use sign kit paint. Fit is a straight 20 m sample excluding rail, gate and piles. Those are independent kits.

Art revision 2 supersedes the pitch on 13. Repeat board at 1.00 with 0.97 solid, a dark 30 mm joint and a 9.5 mm crown. Flat driving collision. Edge beam repeats every 5.00 with four 1.25 × 0.35 scallops and two bolts. The bed stays on 2 m. All widths, gate and seam coordinates unchanged. Low 320 triangles per set and mid 718. The 20 m sample has more boards than the display painting. Masked outlines infer hidden deck beneath gate, rope and paint.

plank paint (878, 471) (878, 471) [[251, 92, 84], [237, 77, 72], [237, 77, 72]]

plank trim (1148, 427) (1017, 363) [[253, 230, 205], [237, 230, 204], [238, 230, 204]]

Use support-section.json on the #1596 sweep with vertical pile instances. Use pile-4-shared.zip.
