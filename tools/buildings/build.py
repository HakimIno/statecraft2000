"""Build the client's building models and textures with Blender's Python module.

    python build.py                    every model and texture
    python build.py japan_row office   some models, also a spare one
    python build.py --preview DIR      also render each one to DIR
    python build.py --blend DIR        also save editable .blend files

See assets/README.md for setup. Models are independent, so they are built in
parallel processes.
"""
import argparse
import math
import multiprocessing
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/runtime/buildings"
# The client draws 16-bit indices and places each model on a 16 m lot.
MAX_VERTICES = 65_535
LOT = 16.0


def designs(spare=False):
    """The game's designs by name, or those that it does not use."""
    import blocks
    import china
    import homes
    import japan
    import korea
    import singapore
    import works

    modules = (china, japan, korea, singapore, homes, blocks, works)
    return {f.__name__: f for m in modules for f in (getattr(m, "SPARE", []) if spare else m.DESIGNS)}


def shade_corners(bpy, thing):
    """Bake how open each corner is to the sky around it into the alpha of its
    colour. The client multiplies its light by it."""
    scene = bpy.context.scene
    mesh = thing.data
    colours = mesh.color_attributes
    bake = colours.new("Open", "FLOAT_COLOR", "CORNER")
    colours.active_color = bake
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 48
    scene.world.light_settings.distance = 2.2
    bpy.ops.object.select_all(action="DESELECT")
    thing.select_set(True)
    bpy.context.view_layer.objects.active = thing
    bpy.ops.object.bake(type="AO", target="VERTEX_COLORS")
    import numpy as np

    count = len(mesh.loops) * 4
    own, open_ = np.empty(count, np.float32), np.empty(count, np.float32)
    colours["Colour"].data.foreach_get("color", own)
    colours["Open"].data.foreach_get("color", open_)
    own[3::4] = 0.32 + 0.68 * np.clip(open_[0::4], 0, 1) ** 0.8
    colours["Colour"].data.foreach_set("color", own)
    colours.remove(colours["Open"])
    colours.active_color = colours["Colour"]
    colours.render_color_index = 0


def photograph(bpy, thing, path, size=440):
    """A quick picture from the front right, much as the client frames it."""
    from mathutils import Vector

    scene = bpy.context.scene
    size_ = thing.dimensions
    middle = Vector((0, 0, size_.z * 0.48))
    reach = max(size_.z * 1.12, 1.25 * max(size_.x, size_.y))
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-900, -900, 0), (900, -900, 0), (900, 900, 0), (-900, 900, 0)], [], [(0, 1, 2, 3)])
    ground.materials.append(bpy.data.materials.new("ground"))
    ground.materials[0].diffuse_color = (0.3, 0.32, 0.25, 1)
    floor = bpy.data.objects.new("ground", ground)
    for o in (camera, sun, floor):
        scene.collection.objects.link(o)
    way = Vector((0.62, -1.0, 0.62)).normalized()
    camera.data.angle = math.radians(24)
    camera.location = middle + way * reach / (2 * math.tan(math.radians(12))) * 1.12
    camera.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
    sun.data.energy, sun.data.angle = 3.6, math.radians(1.5)
    sun.data.color = (1, 0.94, 0.84)
    sun.rotation_euler = Vector((0.75, 0.62, -0.95)).to_track_quat("-Z", "Y").to_euler()
    scene.world.use_nodes = True
    sky = scene.world.node_tree.nodes["Background"]
    sky.inputs["Color"].default_value = (0.55, 0.68, 0.85, 1)
    sky.inputs["Strength"].default_value = 0.75
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising = 12, True
    scene.cycles.max_bounces = 3
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def make(job):
    name, options = job
    import bpy

    import kit

    # Blender reports every step on stdout. Keep only our own summary.
    quiet = os.open(os.devnull, os.O_WRONLY)
    loud = os.dup(1)
    os.dup2(quiet, 1)
    try:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        for addon in ("cycles", "io_scene_gltf2"):
            bpy.ops.preferences.addon_enable(module=addon)
        scene = bpy.context.scene
        scene.world = bpy.data.worlds.new("sky")
        scene.render.threads_mode, scene.render.threads = "FIXED", options.threads
        kit.TEXTURES = OUT / "textures"
        model = kit.Model(name)
        (designs() | designs(spare=True))[name](model)
        thing = model.object()
        shade_corners(bpy, thing)
        path = OUT / f"{name}.glb"
        far = model.blocks()
        for block in far:
            block.select_set(True)
        bpy.ops.export_scene.gltf(
            filepath=str(path),
            export_format="GLB",
            use_selection=True,
            export_image_format="NONE",
            export_vertex_color="ACTIVE",
            export_all_vertex_colors=False,
            export_animations=False,
            export_yup=True,
        )
        for block in far:
            bpy.data.objects.remove(block)
        size = thing.dimensions.copy()
        thing.data.calc_loop_triangles()
        triangles = len(thing.data.loop_triangles)
        if options.blend:
            bpy.ops.wm.save_as_mainfile(filepath=str(Path(options.blend).resolve() / f"{name}.blend"))
        if options.preview:
            photograph(bpy, thing, Path(options.preview).resolve() / f"{name}.png")
    finally:
        os.dup2(loud, 1)
        os.close(quiet)
        os.close(loud)
    vertices = glb_vertices(path)
    note = ""
    if vertices > MAX_VERTICES:
        note = "  TOO MANY VERTICES"
    if max(size.x, size.y) > LOT + 1e-3:
        note += "  LEAVES ITS LOT"
    line = f"{name:<15} {size.x:5.1f} x {size.y:4.1f} x {size.z:4.1f} m {triangles:6} triangles {vertices:6} vertices {path.stat().st_size >> 10:5} KiB{note}"
    return line, not note


def glb_vertices(path):
    import json
    import struct

    data = path.read_bytes()
    (length,) = struct.unpack_from("<I", data, 12)
    doc = json.loads(data[20 : 20 + length])
    return sum(doc["accessors"][p["attributes"]["POSITION"]]["count"] for m in doc["meshes"] for p in m["primitives"] if not m["name"].startswith("far "))


def texture(name):
    import textures

    textures.save(name, OUT / "textures")
    return name


def fresh(path):
    # Importing bpy adds Blender's script folders to the path. A worker that
    # inherits them would find its inner package first and fail.
    sys.path[:] = path


def main():
    path = list(sys.path)
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--preview", metavar="DIR")
    parser.add_argument("--blend", metavar="DIR")
    parser.add_argument("--jobs", type=int, default=max(1, min(5, (os.cpu_count() or 2) // 2)))
    options = parser.parse_args()
    from textures import METRES

    known = designs()
    every = known | designs(spare=True)
    unknown = [n for n in options.names if n not in every and n != "textures"]
    if unknown:
        parser.error(f"unknown: {', '.join(unknown)}. Models: {', '.join(every)}")
    for folder in filter(None, (options.preview, options.blend, OUT / "textures")):
        Path(folder).mkdir(parents=True, exist_ok=True)
    missing = [n for n in METRES if not (OUT / f"textures/{n}_color.png").exists()]
    paint = list(METRES) if not options.names or "textures" in options.names else missing
    wanted = [n for n in options.names if n != "textures"] or ([] if options.names else list(known))
    good = True
    options.jobs = max(1, min(options.jobs, max(len(wanted), len(paint))))
    options.threads = max(1, (os.cpu_count() or 2) // max(1, min(options.jobs, len(wanted))))
    with multiprocessing.get_context("spawn").Pool(options.jobs, fresh, (path,)) as pool:
        for name in pool.imap_unordered(texture, paint):
            print(f"texture {name}", flush=True)
        for line, fits in pool.imap_unordered(make, [(n, options) for n in wanted], chunksize=1):
            print(line, flush=True)
            good &= fits
    sys.exit(not good)


if __name__ == "__main__":
    main()
