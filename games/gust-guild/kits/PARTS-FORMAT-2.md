# Gust Guild parts format 2

Load one tier from its own directory. A racer in field-2 has its own directory and needs no other archive. Every parts.json has this shape.

```json
{"format":2,"kit":"deck","tier":"low","parts":{"section":{"parent":"root","file":"deck-low-section.glb","role":"section","pivot":[0,0,0],"axis":[0,0,0],"triangles":140,"colour":"deck-low-0-colour.png","roughness":1,"metal":0}}}
```

* One unique, case-sensitive ASCII key per placement. Resolve lowercase file and image names beside this JSON, without traversal. Cache meshes by resolved file path. Equal placements can share files and batch when material state agrees. Keep their IDs independent. Triangles count one use of the file. Sweep templates and display offsets are identified in IMPORT.md.
* Use metres, +Y up, +Z travel, +X driver's left looking forward from behind. A racer’s root sits on the road halfway between axles. Station frames start at centreline surface before the specified route offset. Positive survey r is driver’s right, so local x = −Δr. Keep surveyed world sites intact. A model faces its approaching viewer along −Z when presenting a sign.
* Pivot is the absolute rest location from the kit root even for a child. Parent is root or another key. Rest rotation is an optional unit quaternion [x,y,z,w] in the kit frame, default identity. Optional scale is positive local XYZ, default ones. Apply scale then rotation then pivot. Compose each animated parent with the child's relative bind matrix (inverse parent bind times child bind). Never mirror. Transform normals with the inverse transpose.
* Axis is a kit-frame unit vector or [0,0,0] for fixed parts. Turn and slide are ordered endpoint pairs in degrees and metres, relative to bind. Turn follows the right-hand rule. Use slideAxis if different. Front steering uses steer and steerAxis before local spin. Wheel roles are wheel-front-left, wheel-front-right, wheel-rear-left, wheel-rear-right. Other roles include body, driver, head, fan, trail, post, lamp, hood and timer. Low rigid folding fans with visibility charged switch as a whole. Signs use independent lamp state. Consult IMPORT.md for timings and contacts.
* The GLB material is authoritative. Each entry repeats colour (sRGB), optional normal (linear +Y, absent means tangent-space vector [0,0,1]) and either linear orm (R occlusion, G roughness, B metal) or scalar roughness and metal with occlusion 1. No replacement paint or UV stream. Kit and tier prefix each material and image. ORM images with two to five values use 64². Low images are at most 512².
* Verify SHA256SUMS at archive root. The game manifest records the ZIP hashes, including earlier formats for provenance. Use the refreeze list for the current versions.
