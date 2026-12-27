# Spindle Fair harbour

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

World frame, still sea y=−3.50.

Use parts.json once for 403 village placements and 20 stationary unlit clouds. The layout file is survey evidence only. Preserve unlit sky and water separately from lit terrain. Cloud speeds 0 m/s.

Metres, Y up. Place sky, coast and water once at parts.json pivots. No collision or shadows on sky and water. Keep world coordinates fixed. Use KHR_materials_unlit on both even if importer needs an override. Share the three maps per tier. Far clip ≥1000 m. The 600 m sky faces inward.

## Sea

800 m square at (100,-3.50,100). One tile is 80 × 80 m. UV0 U runs +Z, V +X. For time t seconds sample the same web twice. First drift (+0.18 X,+0.09 Z) m/s at 78%, second (−0.08 X,+0.14 Z) m/s at 22%. Subtract each velocity in UV order times t/80 from (UV0−0.016)/0.468, wrap with fract, then remap into 0.016..0.484. Blend in linear space. Use unwrapped derivatives. Static base is the low fallback. No displacement needed. The engine adds pier reflections over the moving web. No reflections baked in.

## Hills

## Twenty cloud cut-outs
