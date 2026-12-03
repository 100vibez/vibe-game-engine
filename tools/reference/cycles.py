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
    # Each pixel is the average of its area, as in the engine's picture.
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


def metallic_roughness(base_color, metallic, roughness):
    material = bpy.data.materials.new("Surface")
    material.use_nodes = True
    surface = material.node_tree.nodes["Principled BSDF"]
    # Gives back the light that is reflected more than once between facets.
    surface.distribution = "MULTI_GGX"
    surface.inputs["Base Color"].default_value = (*base_color, 1)
    surface.inputs["Metallic"].default_value = metallic
    surface.inputs["Roughness"].default_value = roughness
    surface.inputs["IOR"].default_value = 1.5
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
            surface["base_color"], surface["metallic"], surface["roughness"]
        )
    )
    add("Object", mesh)


def draw(scene_path, output_path):
    with open(scene_path, encoding="utf-8") as file:
        description = json.load(file)
    # Two pictures show how much noise is left.
    samples = max(1, description["samples"] // 2)
    start(description["size"], samples, description["bounces"], description["sky"])
    for thing in description["objects"]:
        add_object(thing)
    camera = description["camera"]
    add_camera(place(camera["eye"]), place(camera["target"]), camera["fov_degrees"])
    if description["sun"]:
        sun = description["sun"]
        add_sun(place(sun["direction"]), sun["irradiance"])
    for point in description["points"]:
        add_point(place(point["position"]), point["intensity"])
    pictures = np.concatenate([render(seed) for seed in (1, 2)])
    pictures.astype("<f4").tofile(output_path)


def check():
    """Compares Cycles with scenes that can be calculated by hand."""
    results = []

    def compare(name, expected, half_width=8):
        picture = render()
        height, width, _ = picture.shape
        middle = picture[
            height // 2 - half_width : height // 2 + half_width,
            width // 2 - half_width : width // 2 + half_width,
            :3,
        ]
        results.append((name, float(middle.mean()), expected))

    def plane(size, material, **arguments):
        bpy.ops.mesh.primitive_plane_add(size=size, **arguments)
        bpy.context.object.data.materials.append(material)

    # The sun at 60 degrees: half of its light arrives, and a Lambert surface
    # spreads it over pi.
    start((64, 64), 64, 0, 0)
    plane(10, lambert(0.5))
    add_camera(Vector((0, 0, 5)), Vector((0, 0, 0)), 5)
    add_sun(Vector((0, math.sin(math.radians(60)), -0.5)), 4)
    compare("sun at 60 degrees", 0.5 / math.pi * 4 * 0.5)

    # A point light: inverse square of the distance, and the cosine.
    start((64, 64), 64, 0, 0)
    plane(10, lambert(0.5))
    add_camera(Vector((0, 0, 5)), Vector((0, 0, 0)), 1)
    add_point(Vector((0.5, 0, 2)), 8)
    distance = math.sqrt(0.5**2 + 2**2)
    compare("point light", 0.5 / math.pi * 8 / distance**2 * 2 / distance)

    # White surfaces in a white world.
    furnaces = [("Lambert", lambda: lambert(1))]
    for metallic in (0, 1):
        for roughness in (0.1, 0.5, 1):
            name = f"{'metal' if metallic else 'plastic'}, roughness {roughness}"
            furnaces.append(
                (name, lambda m=metallic, r=roughness: metallic_roughness((1, 1, 1), m, r))
            )
    for name, material in furnaces:
        start((64, 64), 1024, 8, 1)
        bpy.ops.mesh.primitive_uv_sphere_add(segments=128, ring_count=64)
        bpy.ops.object.shade_smooth()
        bpy.context.object.data.materials.append(material())
        add_camera(Vector((0, -4, 0)), Vector((0, 0, 0)), 40)
        compare(f"white furnace, {name}", 1)

    # A floor next to an endless black wall sees half of the sky.
    start((64, 64), 4096, 0, 1)
    plane(2000, lambert(1))
    plane(2000, lambert(0), location=(-1, 0, 1000), rotation=(0, math.radians(90), 0))
    add_camera(Vector((0, 0, 5)), Vector((0, 0, 0)), 1)
    compare("half of the sky", 0.5, 24)

    wrong = False
    for name, found, expected in results:
        error = found / expected - 1
        wrong |= abs(error) > TOLERANCE
        print(f"CHECK {name:<34} {found:8.4f} expected {expected:8.4f} {error:+8.2%}")
    if wrong:
        sys.exit("CHECK FAILED: the path tracer does not give the known answers")
    print(f"CHECK OK: Blender {bpy.app.version_string}")


if __name__ == "__main__":
    command, *arguments = sys.argv[sys.argv.index("--") + 1 :]
    {"check": check, "draw": draw}[command](*arguments)
