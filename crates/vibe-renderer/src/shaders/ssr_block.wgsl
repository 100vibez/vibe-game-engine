// Which pixel of a block a ray of the reflections left from, when there is one ray for several.
// The search writes its number beside the place that the ray hit (the fourth number of that
// picture), and everything that reads a ray finds the pixel with it. Joined to all of them.

/// The pixel with a number in the block of a ray. The numbers go row by row.
fn pixel_in_block(ray: vec2<i32>, block: vec2<i32>, number: i32) -> vec2<i32> {
    return ray * block + vec2<i32>(number % block.x, number / block.x);
}
