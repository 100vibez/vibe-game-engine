"""Draws scenes with Blender Cycles.

    blender -b --factory-startup --python-exit-code 1 -P cycles.py -- check
    blender -b --factory-startup --python-exit-code 1 -P cycles.py -- draw scene.json out.raw

`check` draws scenes whose answer can be calculated by hand. `draw` writes the
picture twice, with different random numbers, as 32-bit floats: red, green, blue
and coverage, from the top left corner.
"""

import json
import math
import os
import sys
import tempfile

import bmesh
import bpy
import numpy as np
from mathutils import Vector

# The largest error of the path tracer in the scenes that are known.
TOLERANCE = 0.005


def start(size, samples, bounces, sky):
    """An empty scene that Cycles draws without tricks that change the result."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    cycles = scene.cycles
    cycles.samples = samples
    cycles.use_adaptive_sampling = False
    cycles.use_denoising = False
    cycles.sample_clamp_direct = 0
    cycles.sample_clamp_indirect = 0
    cycles.blur_glossy = 0
    cycles.caustics_reflective = True
    cycles.caustics_refractive = True
    cycles.max_bounces = bounces
    cycles.diffuse_bounces = bounces
    cycles.glossy_bounces = bounces
    cycles.transparent_max_bounces = 64
    # Each pixel is the average of its area. A filter that looks only at the
    # middle of a pixel is not possible: the narrow ones give 6% too little light.
    cycles.pixel_filter_type = "BOX"

    world = bpy.data.worlds.new("Sky")
    scene.world = world
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (1, 1, 1, 1)
    background.inputs["Strength"].default_value = sky
    return scene


def render(seed=0):
    """Renders and returns the linear picture, from the top left corner."""
    scene = bpy.context.scene
    scene.cycles.seed = seed
    settings = scene.render.image_settings
    settings.file_format = "OPEN_EXR"
    settings.color_mode = "RGBA"
    settings.color_depth = "32"
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "picture.exr")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(path)
        image.colorspace_settings.name = "Non-Color"
        width, height = image.size
        pixels = np.empty(width * height * 4, dtype=np.float32)
        image.pixels.foreach_get(pixels)
        bpy.data.images.remove(image)
    return pixels.reshape(height, width, 4)[::-1]


def place(vector):
    """The engine has Y up, and Blender has Z up."""
    x, y, z = vector
    return Vector((x, -z, y))


def add(name, data):
    thing = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(thing)
    return thing


def add_camera(eye, target, fov_degrees):
    camera = bpy.data.cameras.new("Camera")
    camera.sensor_fit = "VERTICAL"
    camera.angle = math.radians(fov_degrees)
    camera.clip_start = 0.1
    camera.clip_end = 1000
    thing = add("Camera", camera)
    thing.location = eye
    thing.rotation_euler = (target - eye).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.camera = thing


def add_sun(direction, irradiance):
    sun = bpy.data.lights.new("Sun", "SUN")
    sun.energy = irradiance
    sun.angle = 0
    add("Sun", sun).rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()


def add_point(position, intensity):
    point = bpy.data.lights.new("Point", "POINT")
    # Blender wants the power of the light in all directions.
    point.energy = intensity * 4 * math.pi
    point.shadow_soft_size = 0
    add("Point", point).location = position


def metallic_roughness(base_color, metallic, roughness, coat=None):
    material = bpy.data.materials.new("Surface")
    material.use_nodes = True
    surface = material.node_tree.nodes["Principled BSDF"]
    # Gives back the light that is reflected more than once between facets.
    surface.distribution = "MULTI_GGX"
    surface.inputs["Base Color"].default_value = (*base_color, 1)
    surface.inputs["Metallic"].default_value = metallic
    surface.inputs["Roughness"].default_value = roughness
    surface.inputs["IOR"].default_value = 1.5
    if coat:
        surface.inputs["Coat Weight"].default_value = coat["amount"]
        surface.inputs["Coat Roughness"].default_value = coat["roughness"]
        surface.inputs["Coat IOR"].default_value = 1.5
    return material


def lambert(albedo):
    material = bpy.data.materials.new("Lambert")
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    surface = tree.nodes.new("ShaderNodeBsdfDiffuse")
    surface.inputs["Color"].default_value = (albedo, albedo, albedo, 1)
    output = tree.nodes.new("ShaderNodeOutputMaterial")
    tree.links.new(surface.outputs["BSDF"], output.inputs["Surface"])
    return material


def add_object(description):
    position, scale = description["position"], description["scale"]
    shape = description["shape"]
    if "model" in shape:
        if position != [0, 0, 0] or scale != [1, 1, 1]:
            raise ValueError("models cannot be moved or scaled yet")
        bpy.ops.import_scene.gltf(filepath=shape["model"])
        # The scene has its own camera and lights, and they are added later.
        for thing in list(bpy.data.objects):
            if thing.type in {"CAMERA", "LIGHT"}:
                bpy.data.objects.remove(thing)
        return
    data = shape["mesh"]
    mesh = bpy.data.meshes.new("Mesh")
    corners = [
        place([p * s + o for p, s, o in zip(corner, scale, position)])
        for corner in data["positions"]
    ]
    indices = data["indices"]
    triangles = [indices[i : i + 3] for i in range(0, len(indices), 3)]
    mesh.from_pydata(corners, [], triangles)
    normals = [
        place([n / s for n, s in zip(normal, scale)]).normalized()
        for normal in data["normals"]
    ]
    mesh.normals_split_custom_set_from_vertices(normals)
    surface = description["material"]
    mesh.materials.append(
        metallic_roughness(
            surface["base_color"],
            surface["metallic"],
            surface["roughness"],
            surface.get("coat"),
        )
    )
    add("Object", mesh)


def show_occlusion(radius):
    """Makes every surface show which part of its surroundings is free."""
    for material in bpy.data.materials:
        if not material.use_nodes:
            continue
        tree = material.node_tree
        surface = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
        occlusion = tree.nodes.new("ShaderNodeAmbientOcclusion")
        occlusion.samples = 8
        occlusion.inputs["Distance"].default_value = radius
        # The engine looks along the normals of the normal map, too.
        for link in surface.inputs["Normal"].links:
            tree.links.new(link.from_socket, occlusion.inputs["Normal"])
        light = tree.nodes.new("ShaderNodeEmission")
        tree.links.new(occlusion.outputs["AO"], light.inputs["Strength"])
        output = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL")
        tree.links.new(light.outputs["Emission"], output.inputs["Surface"])


def remove_see_through():
    """Removes surfaces that are blended, because they close nothing."""
    for mesh in {t.data for t in bpy.data.objects if t.type == "MESH"}:
        blended = {
            index
            for index, material in enumerate(mesh.materials)
            if material is not None and material.surface_render_method == "BLENDED"
        }
        shape = bmesh.new()
        shape.from_mesh(mesh)
        faces = [face for face in shape.faces if face.material_index in blended]
        if faces:
            names = {mesh.materials[index].name for index in blended}
            print(f"LEFT OUT {len(faces)} of {len(shape.faces)} faces: {names}")
            bmesh.ops.delete(shape, geom=faces, context="FACES")
            shape.to_mesh(mesh)
        shape.free()


def draw(scene_path, output_path):
    with open(scene_path, encoding="utf-8") as file:
        description = json.load(file)
    # Two pictures show how much noise is left.
    samples = max(1, description["samples"] // 2)
    part = description["part"]
    alone = part != "light"
    size, bounces, sky = (description[key] for key in ("size", "bounces", "sky"))
    start(size, samples, bounces, sky)
    for thing in description["objects"]:
        add_object(thing)
    if alone:
        remove_see_through()
        show_occlusion(part["occlusion"]["radius"])
    camera = description["camera"]
    add_camera(place(camera["eye"]), place(camera["target"]), camera["fov_degrees"])
    if description["sun"]:
        sun = description["sun"]
        add_sun(place(sun["direction"]), sun["irradiance"])
    for point in description["points"]:
        add_point(place(point["position"]), point["intensity"])
    pictures = np.concatenate([render(seed) for seed in (1, 2)])
    pictures.astype("<f4").tofile(output_path)


def add_plane(size, material, **arguments):
    bpy.ops.mesh.primitive_plane_add(size=size, **arguments)
    bpy.context.object.data.materials.append(material)


def middle(half_width=8):
    """Renders, and returns the average light in the middle of the picture."""
    picture = render()
    height, width, _ = picture.shape
    rows = slice(height // 2 - half_width, height // 2 + half_width)
    columns = slice(width // 2 - half_width, width // 2 + half_width)
    return float(picture[rows, columns, :3].mean())


def known_lights():
    """Yields name, found and expected light of scenes with one light."""
    # The sun at 60 degrees: half of its light arrives, and a Lambert surface
    # spreads it over pi.
    start((64, 64), 64, 0, 0)
    add_plane(10, lambert(0.5))
    add_camera(Vector((0, 0, 5)), Vector((0, 0, 0)), 5)
    add_sun(Vector((0, math.sin(math.radians(60)), -0.5)), 4)
    yield "sun at 60 degrees", middle(), 0.5 / math.pi * 4 * 0.5

    # A point light: inverse square of the distance, and the cosine.
    start((64, 64), 64, 0, 0)
    add_plane(10, lambert(0.5))
    add_camera(Vector((0, 0, 5)), Vector((0, 0, 0)), 1)
    add_point(Vector((0.5, 0, 2)), 8)
    distance = math.sqrt(0.5**2 + 2**2)
    yield "point light", middle(), 0.5 / math.pi * 8 / distance**2 * 2 / distance

    # A floor next to an endless black wall sees half of the sky.
    start((64, 64), 4096, 0, 1)
    add_plane(2000, lambert(1))
    wall = {"location": (-1, 0, 1000), "rotation": (0, math.radians(90), 0)}
    add_plane(2000, lambert(0), **wall)
    add_camera(Vector((0, 0, 5)), Vector((0, 0, 0)), 1)
    yield "half of the sky", middle(24), 0.5


def known_occlusion():
    """Yields name, found and expected occlusion of a floor beside a wall."""
    radius = 0.5
    for distance in (0.1, 0.25, 0.4):
        start((64, 64), 1024, 0, 0)
        surface = metallic_roughness((1, 1, 1), 0, 1)
        add_plane(20, surface)
        wall = {"location": (-distance, 0, 10), "rotation": (0, math.radians(90), 0)}
        add_plane(20, surface, **wall)
        show_occlusion(radius)
        add_camera(Vector((0, 0, 5)), Vector((0, 0, 0)), 0.1)
        # The part of a circle that a straight line cuts off.
        h = distance / radius
        expected = 1 - (math.acos(h) - h * math.sqrt(1 - h * h)) / math.pi
        yield f"occlusion {distance} m from a wall", middle(), expected


def white_furnaces():
    """Yields name, found and expected light of white spheres in a white world."""
    surfaces = [(None, None)]
    surfaces += [(metallic, rough) for metallic in (0, 1) for rough in (0.1, 0.5, 1)]
    for metallic, roughness in surfaces:
        start((64, 64), 1024, 8, 1)
        if metallic is None:
            name, material = "Lambert", lambert(1)
        else:
            name = f"{'metal' if metallic else 'plastic'} {roughness}"
            material = metallic_roughness((1, 1, 1), metallic, roughness)
        bpy.ops.mesh.primitive_uv_sphere_add(segments=128, ring_count=64)
        bpy.ops.object.shade_smooth()
        bpy.context.object.data.materials.append(material)
        add_camera(Vector((0, -4, 0)), Vector((0, 0, 0)), 40)
        yield f"white furnace, {name}", middle(), 1


def check():
    """Compares Cycles with scenes that can be calculated by hand."""
    wrong = False
    for name, found, expected in [*known_lights(), *known_occlusion(), *white_furnaces()]:
        error = found / expected - 1
        # Also true when the result is not a number.
        wrong |= not abs(error) <= TOLERANCE
        print(f"CHECK {name:<28} {found:8.4f} expected {expected:8.4f} {error:+8.2%}")
    if wrong:
        sys.exit("CHECK FAILED: the path tracer does not give the known answers")
    print(f"CHECK OK: Blender {bpy.app.version_string}")


if __name__ == "__main__":
    command, *arguments = sys.argv[sys.argv.index("--") + 1 :]
    {"check": check, "draw": draw}[command](*arguments)
