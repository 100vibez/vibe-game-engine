"""Path traces the pillar of thin_floor.rs in Blender (Cycles) and prints the table of path_traced.rs.

blender -b -P path_traced.py -- <picture.exr>

The scene: a floor of 2000 x 0.1 x 2000 m with its top at 0 and an albedo of 0.3, a pillar of
4 x 6 x 4 m on it with 0.6, both perfectly matt; a sun of 100,000 lux, 0.53 degrees wide; an even
sky of 5,000 cd/m2. 960 x 540 pixels, 8,192 samples, 16 bounces, nothing clamped or denoised.
"""

import math
import os
import sys

import bpy
import numpy as np
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector

WIDTH, HEIGHT = 960, 540
HEIGHTS = (0.03, 0.06, 0.1, 0.15, 0.2)
MIDDLE = 0.6


def place(x, y, z):
    """A place of the engine, where y is up, in Blender, where z is up."""
    return Vector((x, -z, y))


def cube(middle, size, albedo):
    material = bpy.data.materials.new("matt")
    material.use_nodes = True
    tree = material.node_tree
    matt = tree.nodes.new("ShaderNodeBsdfDiffuse")
    matt.inputs["Color"].default_value = (albedo, albedo, albedo, 1)
    matt.inputs["Roughness"].default_value = 0
    output = next(node for node in tree.nodes if node.type == "OUTPUT_MATERIAL")
    tree.links.new(matt.outputs[0], output.inputs["Surface"])
    bpy.ops.mesh.primitive_cube_add(size=1, location=place(*middle))
    body = bpy.context.object
    body.scale = (size[0], size[2], size[1])
    body.data.materials.append(material)


def turned(name, data, direction):
    body = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(body)
    body.rotation_mode = "QUATERNION"
    body.rotation_quaternion = direction.to_track_quat("-Z", "Y")
    return body


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    cube((0, -0.05, 0), (2000, 0.1, 2000), 0.3)
    cube((0, 3, 0), (4, 6, 4), 0.6)
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle = 100_000, math.radians(0.53)
    turned("sun", sun, place(-0.536, -0.742, 0.402))
    sky = bpy.data.worlds.new("sky")
    scene.world, sky.use_nodes = sky, True
    sky.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
    sky.node_tree.nodes["Background"].inputs[1].default_value = 5000
    lens = bpy.data.cameras.new("camera")
    lens.sensor_fit, lens.angle_y = "VERTICAL", math.radians(60)
    eye = place(2, 1, 6)
    scene.camera = turned("camera", lens, place(0, 0.4, 2) - eye)
    scene.camera.location = eye
    return scene


def render(scene, path):
    scene.render.engine = "CYCLES"
    cycles = scene.cycles
    preferences = bpy.context.preferences.addons["cycles"].preferences
    if sys.platform == "darwin":
        preferences.compute_device_type = "METAL"
        preferences.get_devices()
        for device in preferences.devices:
            device.use = device.type == "METAL"
        cycles.device = "GPU"
    cycles.samples, cycles.max_bounces, cycles.diffuse_bounces = 8192, 16, 16
    cycles.use_denoising = cycles.use_adaptive_sampling = cycles.use_fast_gi = False
    cycles.sample_clamp_direct = cycles.sample_clamp_indirect = 0
    scene.render.resolution_x, scene.render.resolution_y = WIDTH, HEIGHT
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_depth = "32"
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    path = os.path.abspath(sys.argv[-1])
    scene = build()
    render(scene, path)
    picture = bpy.data.images.load(path)
    pixels = np.empty(WIDTH * HEIGHT * picture.channels, np.float32)
    picture.pixels.foreach_get(pixels)
    light = pixels.reshape(HEIGHT, WIDTH, -1)[:, :, 1]
    bpy.context.view_layer.update()

    def at(x, y):
        spot = world_to_camera_view(scene, scene.camera, place(x, y, 2.0))
        column = int(spot.x * WIDTH)
        return light[int(spot.y * HEIGHT), column - 2 : column + 3].mean()

    for height in HEIGHTS:
        shares = [at(x, height) / at(x, MIDDLE) for x in np.arange(13) * 0.25 - 1.5]
        print("SHARES [" + ", ".join("%.3f" % share for share in shares) + "],")


main()
