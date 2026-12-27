# Spindle Fair · rail 3 · import check

Format 2. Metres, +Y up, +Z forward, +X driver’s left as seen from behind. Survey r increases right, so x = −Δr from the chosen anchor. Preserve surveyed world sites. Every pivot is relative to the kit root even for children. Load parts.json → parts by file, placing repeated references independently. Texture names and factors match the GLB. An absent normal means [0,0,1] in tangent space. Low maps are at most 512².

Rail base y=0 at the edge station.

Four posts and ties at z = 0, 2, 4, 6. Orient Z along the tangent bisector and Y along bank normal. Map a span to edge(s + z × bayLength/2) + x left + y normal at each vertex. Transform tangents and normals. Share one post and tie per joint. Adjust closure evenly.

|Tier|Cap per 2 m|Shared set|Interior bay actual|Three spans with ends / cap|
|---|---:|---|---:|---:|
|Low|320 triangles|1 × 512²|260|952 / 960|
|Mid|1,200 triangles|1 × 1024²|1,030|3,518 / 3,600|

**Shared endpoint.** post3 of A is post0 of B. Emit it once with one interior tie1, omitting both terminal ties. Use tie0 only at a free start, tie3 only at a free finish. Repeat post1, tie1 and span0 for interior bays using local meshes without the original test translations. A closed run uses all interior ties. Free ends cost extra, so budget short runs separately. Stop dividers before route centres come within 10 m. Return close and chase frames of a banked join, checking rope gaps, doubled caps, collision alignment and texture residency.

Use rail-section.json on the #1596 sweep.

At the arch, board 01 overrides the usual pitch. Centre a 2.40 m bay on s0 at |r|7.60. Posts at −1.20 and +1.20. Stretch only the free rope between attachments and resume 2 m outward.
