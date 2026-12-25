"""Build the client's building models and textures with Blender's Python module.

    python build.py                    every model and texture
    python build.py japan_row office   some models, also a spare one
    python build.py --preview DIR      also render each one to DIR
    python build.py --blend DIR        also save editable .blend files

See assets/README.md for setup. Models are independent, so they are built in
parallel processes.
"""
import argparse
import contextlib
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
    import construction
    import grounds
    import harbour
    import homes
    import japan
    import korea
    import quayside
    import ships
    import singapore
    import skyline
    import streets
    import viaduct
    import works

    modules = (china, japan, korea, singapore, homes, blocks, skyline, works, grounds, harbour, quayside, ships, construction, streets, viaduct)
    return {f.__name__: f for m in modules for f in (getattr(m, "SPARE", []) if spare else [*m.DESIGNS, *stacks(m)])}


def stacks(module):
    return getattr(module, "STACKS", [])


def is_stack(design):
    return design in stacks(sys.modules[design.__module__])


def assemble(bpy, stack):
    """Put the pieces on each other and shade each between its neighbours."""
    things = []
    for piece, z in zip(stack.pieces, stack.rises()):
        things.append(piece.object())
        things[-1].location.z = z
    floors = things[1:-1]
    for i, thing in enumerate(things):
        # A floor may stand anywhere, so floors lie above and below it.
        around = []
        if i:
            z = thing.location.z
            around.append((floors[(i - 2) % len(floors)], z - stack.floor))
        if i < len(things) - 1:
            z = thing.location.z + (stack.floor if i else stack.ground)
            around.append((floors[i % len(floors)], z))
        ghosts = []
        for other, z in around:
            ghosts.append(bpy.data.objects.new("ghost", other.data.copy()))
            ghosts[-1].location.z = z
            bpy.context.scene.collection.objects.link(ghosts[-1])
        for other in things:
            other.hide_render = other is not thing
        shade_corners(bpy, thing)
        for ghost in ghosts:
            bpy.data.objects.remove(ghost)
    for thing in things:
        thing.hide_render = False
    return things


@contextlib.contextmanager
def beside(bpy, thing, long):
    """Put a copy at both ends of a piece that repeats along Y, while it is shaded."""
    ghosts = []
    for y in (-long, long) if long else ():
        ghosts.append(bpy.data.objects.new("ghost", thing.data.copy()))
        ghosts[-1].location.y = y
        bpy.context.scene.collection.objects.link(ghosts[-1])
    yield
    for ghost in ghosts:
        bpy.data.objects.remove(ghost)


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


def pile(bpy, stack, things, floors):
    """Preview a stack at another height, much as the client piles it."""
    base, *versions, top = things
    out = []
    for k in range(len(versions), floors):
        out.append(bpy.data.objects.new(f"more {k}", versions[(k + k // len(versions)) % len(versions)].data))
        out[-1].location.z = stack.ground + k * stack.floor
        bpy.context.scene.collection.objects.link(out[-1])
    top.location.z = stack.ground + max(floors, len(versions)) * stack.floor
    return [*out, top]


def photograph(bpy, size_, path, size=440):
    """A quick picture from the front right, much as the client frames it."""
    from mathutils import Vector

    scene = bpy.context.scene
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
    from mathutils import Vector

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
        design = (designs() | designs(spare=True))[name]
        flora = next((c for c in kit.SHRUBS if c in (design.__module__, name.split("_")[0])), "china")
        if is_stack(design):
            model = kit.Stack(name)
            model.flora = flora
            design(model)
            things = assemble(bpy, model)
            pieces, rises = model.pieces, model.rises()
        else:
            model = kit.Model(name)
            model.flora = flora
            design(model)
            things, pieces, rises = [model.object()], [model], [0.0]
            with beside(bpy, things[0], getattr(design, "repeats", 0.0)):
                shade_corners(bpy, things[0])
        path = OUT / f"{name}.glb"
        far = []
        for piece, rise in zip(pieces, rises):
            for block in piece.blocks():
                block.location.z = rise
                far.append(block)
            far += piece.places()
        bpy.context.view_layer.update()
        for o in [*things, *far]:
            o.select_set(True)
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
        corners = [t.matrix_world @ v.co for t in things for v in t.data.vertices]
        low, high = (Vector([f(c[a] for c in corners) for a in range(3)]) for f in (min, max))
        size = high - low
        triangles = []
        for t in things:
            t.data.calc_loop_triangles()
            triangles.append(len(t.data.loop_triangles))
        if options.blend:
            bpy.ops.wm.save_as_mainfile(filepath=str(Path(options.blend).resolve() / f"{name}.blend"))
        if options.preview:
            if is_stack(design) and options.floors:
                things += pile(bpy, model, things, options.floors)
                high.z = low.z + max(t.location.z for t in things) + things[-1].dimensions.z
            photograph(bpy, high - low, Path(options.preview).resolve() / f"{name}.png")
    finally:
        os.dup2(loud, 1)
        os.close(quiet)
        os.close(loud)
    vertices = glb_vertices(path)
    note = ""
    if vertices > MAX_VERTICES:
        note = "  TOO MANY VERTICES"
    room = getattr(design, "size", (LOT, LOT))
    if any(max(-low[a], high[a]) > room[a] / 2 + 1e-3 for a in range(2)):
        note += "  LEAVES ITS LOT"
    # The client puts the middle of a model's bounds on its place.
    if room != (LOT, LOT) and any(abs(low[a] + high[a]) > 0.02 for a in range(2)):
        note += f"  OFF ITS MIDDLE BY {(low.x + high.x) / 2:.2f} {(low.y + high.y) / 2:.2f}"
    count = "+".join(map(str, triangles))
    line = f"{name:<18} {size.x:5.1f} x {size.y:4.1f} x {size.z:4.1f} m {count:>26} triangles {vertices:6} vertices {path.stat().st_size >> 10:5} KiB{note}"
    return line, not note


def glb_vertices(path):
    import json
    import struct

    data = path.read_bytes()
    (length,) = struct.unpack_from("<I", data, 12)
    doc = json.loads(data[20 : 20 + length])
    # The client loads each piece as a mesh of its own.
    return max(sum(doc["accessors"][p["attributes"]["POSITION"]]["count"] for p in m["primitives"]) for m in doc["meshes"] if not m["name"].startswith("far "))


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
    parser.add_argument("--floors", type=int, default=0, help="floors in the preview of a building in pieces")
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
