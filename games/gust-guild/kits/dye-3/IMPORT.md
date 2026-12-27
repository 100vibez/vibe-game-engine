# Dye Fork

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Road surface y=0 at the station centreline before lateral offset.

Use section.json with #1596 main.csv and cloth.csv, metres. UV template from part cloth, local z maps to 32 + z on the branch, +X left, Y normal. Replace, never stack, the yellow travel surface. Folds have 2 m pitch and 6 cm peaks, smooth collision at 0. A stored charge or active drift flattens the visual Y. Otherwise 10 m/s over folds. Turquoise sampleYard covers main from 744 to 873, stretch width to main.csv and retain scallop margins. Use section data to generate seams, blend once across the union and suppress dividers below 10 m separation. Main 808 or branch 55, then common return.

Two approach markers, mount beyond the runoff at 684 and before 744, facing approach. Ignore proof placement. Instance samplePost twice, select sampleState0 for taut or sampleState1 for loose cloth at y1.9. The 2 × 1 face is provisional. No pickups. The fitted view isolates only the 44 m pleated ribbon in 5.png. Far and near split at source row 394. UV sign samples and straight branch are local templates. Test the final sightlines on the joined road. Limits 3000/10000, one 512/1024 set.

Use support-section.json on the #1596 sweep with vertical pile instances. Use pile-4-shared.zip.
