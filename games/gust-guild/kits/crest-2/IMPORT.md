# Whale Crest

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Road surface y=0 at the station centreline before lateral offset.

Apply #1596 section.json to the centre 4 m. Z maps to station 1414 + Z, Y follows bank normal, X left. Rise 0.42 over 4 m is a visual proposal. Keep both flanks open. Trigger +2.5 m/s relative to smooth deck at 1418 exactly once. Disable before first stripe crossing. Keep clear through 1433. sampleStripe marks timing only. Use grid-6 checks at 1440 once. Never collide with trim or duplicate the jump through mesh pitch.

