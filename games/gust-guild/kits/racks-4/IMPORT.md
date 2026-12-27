# Sail Loft drying pier

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Pier deck y=0 at world 3.00. Sea local −6.50.

Place the single rigid pier at plank station 56, XYZ (109.7345,3,−91.3421), local +Z forward yaw −102.648° from +Z towards +X. X = −u, Y upright. No trigger, contact, sail motion or road connection. The gate is separate. Use local sites in support-section.json with pile-4, head 2.25, length 7.25. Review supports are cropped proxies. All vertices pass the seven footprint half-plane checks, max u −3.85. The gate corner corridor starts at −2.653, leaving 1.197 m lateral spare.

The sail at each of −5.80, −2.50, +0.80 and +4.10 has two sides. The print order is petal, diagonal, turquoise waves, plain. Ties use the specified −0.09 offset, maximum extra bow 0.228 upstream. Last crosspiece narrowed in depth at its left limit to fit the taper. One 512 or 1024 colour, +Y normal and ORM set. Mask partitions by visible projected outlines, including cropped pile stand-ins.

Revision 2 uses 0.456 m timbers with triple-turn material on the raised bindings, a 0.122 m swag rope and gold caps. The low tier uses flat cap tops and simplifies the lashings. Mid 2487, low 723 triangles. Keep the 1.197 m clearance to the gate sight corridor.

Sheet across is positive right. Convert once to local X = −across, local Z = v. The files and local pile offsets already include this conversion. Keep survey coordinates unchanged. Island is to driver left with positive local X.
