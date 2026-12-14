// How a material places its textures on a vertex (REQ-RND-043, ADR-0038). The shaders that
// read the textures of materials begin with this file (`shader::create_material_shader`).

// The texture coordinates of a vertex, and the direction in the space of the object in which
// they grow across (xyz) with the sign of the bitangent (w), as a mesh gives its tangents.
struct MappedVertex {
    uv: vec2<f32>,
    tangent: vec4<f32>,
}

// Places the textures on a vertex. `mapping` is `texture_mapping` of the row of the object:
// how many times the textures repeat across and down (xy), and 1 in z for box mapping.
fn map_vertex(
    position: vec3<f32>,
    normal: vec3<f32>,
    uv: vec2<f32>,
    tangent: vec4<f32>,
    model: mat4x4<f32>,
    mapping: vec4<f32>,
) -> MappedVertex {
    var mapped = MappedVertex(uv, tangent);
    if mapping.z > 0.5 {
        mapped = box_vertex(position, normal, model);
    }
    mapped.uv *= mapping.xy;
    return mapped;
}

// Box mapping: the position in metres along the two axes of the object that lie nearest to
// the face, which the normal of the vertex gives. Across and up are those of the faces of the
// cube of `MeshData::cube`: on the sides, up is the Y axis of the object.
fn box_vertex(position: vec3<f32>, normal: vec3<f32>, model: mat4x4<f32>) -> MappedVertex {
    // The scale of the object is the length of each axis of its matrix.
    let scale = vec3<f32>(length(model[0].xyz), length(model[1].xyz), length(model[2].xyz));
    let metres = position * scale;
    let facing = abs(normal);
    var across = vec3<f32>(select(-1.0, 1.0, normal.z >= 0.0), 0.0, 0.0);
    var up = vec3<f32>(0.0, 1.0, 0.0);
    if facing.x >= facing.y && facing.x >= facing.z {
        across = vec3<f32>(0.0, 0.0, select(1.0, -1.0, normal.x >= 0.0));
    } else if facing.y >= facing.z {
        across = vec3<f32>(1.0, 0.0, 0.0);
        up = vec3<f32>(0.0, 0.0, select(1.0, -1.0, normal.y >= 0.0));
    }
    // Texture coordinates grow downwards in the picture.
    let uv = vec2<f32>(dot(metres, across), -dot(metres, up));
    return MappedVertex(uv, vec4<f32>(across, 1.0));
}
