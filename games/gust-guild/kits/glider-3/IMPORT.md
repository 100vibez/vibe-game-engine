# Glider Roofs · board 10

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Approach y=0 at s570 r−4. Recess tiles extend to y=−0.55.

Portal pivot x=+0.50. Bypass on −X. Sweep infill and piles are external.

Metres, +X left, +Y deck normal, +Z travel. Use section.json on the #1596 main sweep. Origin s570 r−4. Warp ramp and tiles vertices by (570+z, −4−x, y), including normals and tangents. Use the actual swept deck in place of roadPreview. Atlas cells numbered from zero in rows of four on a 4×4 UV grid, padding 4% inside each cell. Use deck-4 on the bypass and shelf. Extend divider tiles until the merge. Close the remaining 0.52 strip with the rounded edge guide and trim. Place portal rigid at s580 r−4.5 on the bank, feet on the lip plane, with deck support under each foot outside the 5 m lane. Crown has relief both ways. Clear opening 6 × 4. Portal has no trigger.

Use continuous station height for contact. At approach rise and derivative are zero. Lip slope 3/28 gives +3 at 28 m/s. Use wheel motion alone without any added impulse. Preserve curved station flight, yaw test 10°, reward 0.4 s and cloth token. Roof contact or missed edge recovers to clear left shelf s585 at 8 m/s. No impact at far wall. Recovery tiles fill the left extension and launch recess. Shelf at lip height until 598, cubic return through 610. Keep divider closed until matched. Begin painted gore and rounded guide before 570. Bypass follows original grade.

Use the revised sheet 10 and section.json. Feet ±3.25 about portal centre on two independent piles per support-section.json. Add the pad-2 socket at 568, r −4 and a full 5 m flush entry stripe. No tool. Use sheet 10 recovery thrust. Flare the outside to −10 and ease back by 616. The straight ramp template excludes the swept infill and trigger.

Use support-section.json on the #1596 sweep with vertical pile instances. Use pile-4-shared.zip.
