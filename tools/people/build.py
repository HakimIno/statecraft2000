"""Build the client's people with Blender's Python module.

    python build.py                     everyone
    python build.py clerk schoolgirl    some of them
    python build.py --preview DIR       also render each one to DIR
    python build.py --moves             only make anew how they move, in seconds

It uses the environment of tools/buildings. See assets/README.md. People are
independent, so they are made in parallel processes.
"""
import argparse
import math
import multiprocessing
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/runtime/people"
# In detail, plainer, and for the distance.
MAX_TRIANGLES = (11500, 3000, 1000)


def photograph(bpy, thing, path, size, face):
    """From the front left and from the back right, side by side."""
    from mathutils import Vector

    scene = bpy.context.scene
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-99, -99, 0), (99, -99, 0), (99, 99, 0), (-99, 99, 0)], [], [(0, 1, 2, 3)])
    ground.materials.append(bpy.data.materials.new("ground"))
    ground.materials[0].use_nodes = True
    ground.materials[0].node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.30, 0.30, 0.29, 1)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    for o in (camera, sun, bpy.data.objects.new("ground", ground)):
        scene.collection.objects.link(o)
    sun.data.energy, sun.data.angle, sun.data.color = 3.2, math.radians(2), (1, 0.94, 0.84)
    sun.rotation_euler = Vector((-0.55, 0.75, -0.95)).to_track_quat("-Z", "Y").to_euler()
    scene.world.use_nodes = True
    sky = scene.world.node_tree.nodes["Background"]
    sky.inputs["Color"].default_value = (0.58, 0.69, 0.84, 1)
    sky.inputs["Strength"].default_value = 0.8
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = 10, True, 2
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x, scene.render.resolution_y = (size, size) if face else (size // 2, size)
    camera.data.angle = math.radians(20)
    top = max(c[2] for c in thing.bound_box)
    middle, reach = (Vector((0, 0, top * 0.905)), 0.40) if face else (Vector((0, 0, top * 0.5)), top * 1.12)
    for name, way in (("front", Vector((0.55, -1.0, 0.16))), ("back", Vector((-0.75, 1.0, 0.28)))):
        way.normalize()
        camera.location = middle + way * reach / (2 * math.tan(math.radians(10)))
        camera.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(path / f"{thing.name}-{name}.png")
        bpy.ops.render.render(write_still=True)


def shown(bpy, name, parts):
    """A net in Blender, painted about as the client does it."""
    import numpy as np

    from flesh import CLASSES, material

    starts = np.cumsum([0] + [len(q[1]) for q in parts])
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(np.concatenate([q[1] for q in parts]).tolist(), [], np.concatenate([q[2] + s for q, s in zip(parts, starts)]).tolist())
    for k in CLASSES:
        mesh.materials.append(material(k))
    mesh.polygons.foreach_set("material_index", np.concatenate([np.full(len(q[2]), CLASSES.index(q[0])) for q in parts]))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    mesh.normals_split_custom_set_from_vertices(np.concatenate([q[3] for q in parts]).tolist())
    colours = np.concatenate([q[4] for q in parts]).astype(np.float32)
    mesh.color_attributes.new("Colour", "FLOAT_COLOR", "POINT").data.foreach_set("color", colours.ravel())
    out = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(out)
    return out


def make(job):
    name, options = job
    import bpy
    import numpy as np

    import bodies
    import glb
    import motion
    import people
    import tailor

    # Blender reports every step on stdout. Keep only our own summary.
    quiet = os.open(os.devnull, os.O_WRONLY)
    loud = os.dup(1)
    os.dup2(quiet, 1)
    try:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.preferences.addon_enable(module="cycles")
        scene = bpy.context.scene
        scene.world = bpy.data.worlds.new("sky")
        scene.render.threads_mode, scene.render.threads = "FIXED", options.threads
        design = {f.__name__: f for f in people.DESIGNS}[name]
        path = OUT / f"{name}.glb"
        if options.moves:

            class Measured(Exception):
                pass

            def measure(**shape):
                raise Measured(bodies.Body(**shape))

            try:
                design(measure)
            except Measured as e:
                body, levels = e.args[0], glb.nets(path)
        else:
            person = design(lambda **shape: tailor.Person(name, **shape))
            body, levels = person.body, person.levels()
        clips, strides = motion.clips(name, body)
        joints = np.vstack([body.joints, motion.Body(body).palm["r"]])
        glb.write(path, name, levels, joints, clips, strides)
        triangles = [sum(len(q[2]) for q in parts) for parts in levels]
        low = min(q[1][:, 2].min() for q in levels[0])
        tall = max(q[1][:, 2].max() for q in levels[0])
        if options.preview:
            photograph(bpy, shown(bpy, name, levels[options.level]), Path(options.preview).resolve(), options.size, options.face)
    finally:
        os.dup2(loud, 1)
        os.close(quiet)
        os.close(loud)
    note = ""
    if not -0.01 < low < 0.01:
        note += f"  STANDS AT {low:.3f}"
    if any(t > most for t, most in zip(triangles, MAX_TRIANGLES)):
        note += "  TOO MANY TRIANGLES"
    counts = ", ".join(str(t) for t in triangles)
    line = f"{name:<12} {tall:4.2f} m, {counts} triangles, {path.stat().st_size >> 10} KiB{note}"
    return line, not note


def tried(job):
    """One that fails does not stop the others."""
    try:
        return make(job)
    except Exception:
        import traceback

        return f"{job[0]:<12} FAILED\n{traceback.format_exc()}", False


def fresh(path):
    # Importing bpy adds Blender's script folders to the path. A worker that
    # inherits them would find its inner package first and fail.
    sys.path[:] = path


def main():
    path = list(sys.path)
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--preview", metavar="DIR")
    parser.add_argument("--face", action="store_true", help="preview the head from close by")
    parser.add_argument("--level", type=int, default=0, help="preview 0 in detail, 1 plainer or 2 for the distance")
    parser.add_argument("--moves", action="store_true", help="keep the models and make only how they move")
    parser.add_argument("--size", type=int, default=640, help="pixels up a preview")
    parser.add_argument("--jobs", type=int, default=max(1, min(5, (os.cpu_count() or 2) // 2)))
    options = parser.parse_args()
    import people

    known = [f.__name__ for f in people.DESIGNS]
    unknown = [n for n in options.names if n not in known]
    if unknown:
        parser.error(f"unknown: {', '.join(unknown)}. People: {', '.join(known)}")
    for folder in filter(None, (options.preview, OUT)):
        Path(folder).mkdir(parents=True, exist_ok=True)
    wanted = options.names or known
    options.jobs = max(1, min(options.jobs, len(wanted)))
    options.threads = max(1, (os.cpu_count() or 2) // options.jobs)
    if not options.names:
        import glb
        import things

        nets = {f.__name__: things.joined(f()) for f in things.THINGS}
        glb.things(OUT / "things.glb", nets)
        print("things      ", ", ".join(f"{k} {len(n[1])}" for k, n in nets.items()), "triangles", flush=True)
    good = True
    with multiprocessing.get_context("spawn").Pool(options.jobs, fresh, (path,)) as pool:
        for line, fits in pool.imap_unordered(tried, [(n, options) for n in wanted], chunksize=1):
            print(line, flush=True)
            good &= fits
    sys.exit(not good)


if __name__ == "__main__":
    main()
