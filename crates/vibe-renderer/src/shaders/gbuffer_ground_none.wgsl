// A material without layers of ground: the baked maps are what is seen.

fn on_ground(baked: Ground, in: VertexOutput, flat_normal: vec3<f32>, tint: vec3<f32>) -> Ground {
    return baked;
}
