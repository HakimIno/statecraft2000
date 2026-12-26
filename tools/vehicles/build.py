"""Build the client's vehicle models with Blender's Python module.

    python build.py                     every vehicle
    python build.py kei double_decker   some of them
    python build.py --preview DIR       also render each one to DIR
    python build.py --blend DIR         also save editable .blend files

It uses the environment of tools/buildings. See assets/README.md. Vehicles
are independent, so they are built in parallel processes.
"""
import argparse
import json
import math
import multiprocessing
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/runtime/vehicles"
# A lane is 3.9 m wide, and the client draws 16-bit indices.
WIDEST, LONGEST = 2.95, 12.5
# It hangs over the road.
HANGS = {"crane_trolley", "crane_saddle", "crane_flat", "crane_luffer", "crane_boom", "crane_line", "crane_hook", "site_hatch_wide"}
MAX_TRIANGLES = (12000, 950)


def designs():
    import bikes
    import cars
    import cranes
    import services
    import trucks

    return {f.__name__: f for m in (cars, trucks, services, bikes, cranes) for f in m.DESIGNS}


def photograph(bpy, things, path, size):
    """From the front left and, below it, from the back right."""
    from mathutils import Vector

    scene = bpy.context.scene
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-99, -99, 0), (99, -99, 0), (99, 99, 0), (-99, 99, 0)], [], [(0, 1, 2, 3)])
    ground.materials.append(bpy.data.materials.new("ground"))
    ground.materials[0].diffuse_color = (0.16, 0.17, 0.18, 1)
    ground.materials[0].use_nodes = True
    ground.materials[0].node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.16, 0.17, 0.18, 1)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    for o in (camera, sun, bpy.data.objects.new("ground", ground)):
        scene.collection.objects.link(o)
    sun.data.energy, sun.data.angle = 3.4, math.radians(1.5)
    sun.data.color = (1, 0.94, 0.84)
    sun.rotation_euler = Vector((-0.75, 0.62, -0.95)).to_track_quat("-Z", "Y").to_euler()
    scene.world.use_nodes = True
    sky = scene.world.node_tree.nodes["Background"]
    sky.inputs["Color"].default_value = (0.55, 0.68, 0.85, 1)
    sky.inputs["Strength"].default_value = 0.8
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising = 10, True
    scene.cycles.max_bounces = 3
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x, scene.render.resolution_y = size, round(size * 0.72)
    corners = [Vector(c) for t in things for c in t.bound_box]
    reach = max(c.length for c in corners) * 1.62
    camera.data.angle = math.radians(24)
    for name, way in (("front", Vector((0.75, -1.0, 0.42))), ("back", Vector((-0.75, 1.0, 0.5)))):
        way.normalize()
        middle = Vector((0, 0, max(c.z for c in corners) * 0.45))
        camera.location = middle + way * reach / (2 * math.tan(math.radians(12))) * 1.02
        camera.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(path / f"{things[0].name}-{name}.png")
        bpy.ops.render.render(write_still=True)


def part_scenes(path):
    """Leave only the near model in the scene that a viewer opens, and put the plain
    one in a second scene. Drawn together, they lie in each other. The client finds
    both by their names."""
    data = path.read_bytes()
    size = int.from_bytes(data[12:16], "little")
    document = json.loads(data[20 : 20 + size])
    document["scenes"] = [{"name": node["name"], "nodes": [k]} for k, node in enumerate(document["nodes"])]
    document["scene"] = next(k for k, s in enumerate(document["scenes"]) if s["name"] == "near")
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    rest = data[20 + size :]
    head = data[:8] + (20 + len(text) + len(rest)).to_bytes(4, "little")
    path.write_bytes(head + len(text).to_bytes(4, "little") + data[16:20] + text + rest)


def make(job):
    name, options = job
    import bpy

    import shell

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
        design = designs()[name]
        things, triangles = [], []
        for label, fine in (("near", True), ("far", False)):
            model = shell.Model(name, fine)
            design(model)
            thing = model.object(label)
            thing.data.calc_loop_triangles()
            triangles.append(len(thing.data.loop_triangles))
            things.append(thing)
        bpy.context.view_layer.update()
        for o in things:
            o.select_set(True)
        path = OUT / f"{name}.glb"
        bpy.ops.export_scene.gltf(
            filepath=str(path),
            export_format="GLB",
            use_selection=True,
            export_image_format="NONE",
            export_texcoords=False,
            export_vertex_color="ACTIVE",
            export_all_vertex_colors=False,
            export_animations=False,
            export_yup=True,
        )
        part_scenes(path)
        size = things[0].dimensions.copy()
        low = min(v.co.z for v in things[0].data.vertices)
        if options.blend:
            bpy.ops.wm.save_as_mainfile(filepath=str(Path(options.blend).resolve() / f"{name}.blend"))
        if options.preview:
            show, hide = things if not options.far else things[::-1]
            bpy.data.objects.remove(hide)
            show.name = name
            photograph(bpy, [show], Path(options.preview).resolve(), options.size)
    finally:
        os.dup2(loud, 1)
        os.close(quiet)
        os.close(loud)
    note = ""
    if name not in HANGS and (size.x > WIDEST or size.y > LONGEST):
        note += "  TOO BIG"
    if name not in HANGS and low < -0.01:
        note += "  UNDER THE ROAD"
    if any(t > most for t, most in zip(triangles, MAX_TRIANGLES)):
        note += "  TOO MANY TRIANGLES"
    line = f"{name:<16} {size.y:5.2f} x {size.x:4.2f} x {size.z:4.2f} m {triangles[0]:6} and {triangles[1]:4} triangles {path.stat().st_size >> 10:5} KiB{note}"
    return line, not note


def fresh(path):
    # Importing bpy adds Blender's script folders to the path. A worker that
    # inherits them would find its inner package first and fail.
    sys.path[:] = path


def main():
    path = list(sys.path)
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--preview", metavar="DIR")
    parser.add_argument("--far", action="store_true", help="preview the plain models for the distance")
    parser.add_argument("--size", type=int, default=420, help="pixels across a preview")
    parser.add_argument("--blend", metavar="DIR")
    parser.add_argument("--jobs", type=int, default=max(1, min(5, (os.cpu_count() or 2) // 2)))
    options = parser.parse_args()
    known = designs()
    unknown = [n for n in options.names if n not in known]
    if unknown:
        parser.error(f"unknown: {', '.join(unknown)}. Vehicles: {', '.join(known)}")
    for folder in filter(None, (options.preview, options.blend, OUT)):
        Path(folder).mkdir(parents=True, exist_ok=True)
    wanted = options.names or list(known)
    options.jobs = max(1, min(options.jobs, len(wanted)))
    options.threads = max(1, (os.cpu_count() or 2) // options.jobs)
    good = True
    with multiprocessing.get_context("spawn").Pool(options.jobs, fresh, (path,)) as pool:
        for line, fits in pool.imap_unordered(make, [(n, options) for n in wanted], chunksize=1):
            print(line, flush=True)
            good &= fits
    sys.exit(not good)


if __name__ == "__main__":
    main()
