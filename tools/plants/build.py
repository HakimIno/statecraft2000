"""Build the client's plants with Blender's Python module.

    python build.py                    every plant and the pictures of their leaves
    python build.py cherry pine        some plants
    python build.py leaves             the pictures alone
    python build.py --preview DIR      also render each plant to DIR

It uses the environment of tools/buildings. See assets/README.md. Plants are
independent, so they are made in parallel processes.
"""
import argparse
import math
import multiprocessing
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/runtime/plants"
# Beside the other materials, since the client holds them all in one place.
PICTURES = ROOT / "assets/runtime/buildings/textures"
# In detail, with fewer cards, and for the distance.
MAX_TRIANGLES = (3300, 960, 280)
LEVELS = ("near", "mid", "far")
# What a preview paints leaves and petals with.
LEAF, PETAL = 0x5E8038, 0xE39AB2


def thing_of(bpy, plant, label):
    """The plant as a mesh with a normal, a colour and a picture per corner."""
    opens = plant.shade()
    mesh = bpy.data.meshes.new(label)
    faces = [(f, name) for name, own in sorted(plant.faces.items()) for f in own]
    mesh.from_pydata([tuple(p) for p in plant.points], [], [f for f, _ in faces])
    names = sorted(plant.faces)
    for name in names:
        mesh.materials.append(material(bpy, name))
    mesh.polygons.foreach_set("material_index", [names.index(name) for _, name in faces])
    mesh.polygons.foreach_set("use_smooth", [True] * len(faces))
    corners = [k for f, _ in faces for k in f]
    # The exporter turns v over again.
    mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", [c for k in corners for c in (plant.uvs[k][0], 1 - plant.uvs[k][1])])
    tint = mesh.color_attributes.new("Colour", "FLOAT_COLOR", "CORNER")
    tint.data.foreach_set("color", [c for k in corners for c in (*plant.tints[k], opens[k])])
    mesh.normals_split_custom_set([tuple(plant.normals[k]) for k in corners])
    thing = bpy.data.objects.new(label, mesh)
    bpy.context.scene.collection.objects.link(thing)
    mesh.calc_loop_triangles()
    return thing, len(mesh.loop_triangles)


def material(bpy, name):
    """What a preview shows, much as the client does."""
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    from grow import linear

    out = bpy.data.materials.new(name)
    out.use_nodes = True
    nodes, links = out.node_tree.nodes, out.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.7
    tint = nodes.new("ShaderNodeVertexColor")
    tint.layer_name = "Colour"

    def math_(kind, a, b):
        node = nodes.new("ShaderNodeVectorMath")
        node.operation = kind
        for value, socket in zip((a, b), node.inputs):
            if isinstance(value, tuple):
                socket.default_value = value
            else:
                links.new(value, socket)
        return node.outputs[0]

    def split(value):
        node = nodes.new("ShaderNodeSeparateColor")
        links.new(value, node.inputs[0])
        return node.outputs

    base = name.split(" ")[0]
    if base in ("bark", "pot"):
        colour = tint.outputs["Color"]
    elif base == "rock":
        colour = math_("MULTIPLY", split(tint.outputs["Color"])[0], (0.39, 0.36, 0.31))
    else:
        own = split(tint.outputs["Color"])
        bright = math_("MULTIPLY", own[0], (2, 2, 2))
        leaf, petal, wood = linear(LEAF), linear(PETAL), (0.45, 0.30, 0.12)
        image = {}
        for part in ("color", "surface"):
            node = nodes.new("ShaderNodeTexImage")
            node.image = bpy.data.images.load(str(PICTURES / f"{name.split(' ')[1]}_{part}.png"), check_existing=True)
            node.image.alpha_mode = "CHANNEL_PACKED"
            node.image.colorspace_settings.name = "sRGB" if part == "color" else "Non-Color"
            image[part] = node
        parts = split(image["color"].outputs["Color"])
        total = None
        for part, paint in zip(parts, (leaf, petal, wood)):
            one = math_("MULTIPLY", part, tuple(2 * c for c in paint))
            total = one if total is None else math_("ADD", total, one)
        colour = math_("MULTIPLY", total, bright)
        if base == "leaf":
            links.new(image["surface"].outputs["Alpha"], shader.inputs["Alpha"])
    open_ = nodes.new("ShaderNodeVectorMath")
    open_.operation = "SCALE"
    links.new(colour, open_.inputs[0])
    links.new(tint.outputs["Alpha"], open_.inputs["Scale"])
    links.new(open_.outputs[0], shader.inputs["Base Color"])
    return out


def photograph(bpy, thing, path, size=380):
    from mathutils import Vector

    scene = bpy.context.scene
    corners = [Vector(c) for c in thing.bound_box]
    low, high = (Vector([f(c[a] for c in corners) for a in range(3)]) for f in (min, max))
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-99, -99, 0), (99, -99, 0), (99, 99, 0), (-99, 99, 0)], [], [(0, 1, 2, 3)])
    ground.materials.append(bpy.data.materials.new("ground"))
    ground.materials[0].use_nodes = True
    ground.materials[0].node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.17, 0.22, 0.08, 1)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    for o in (camera, sun, bpy.data.objects.new("ground", ground)):
        scene.collection.objects.link(o)
    sun.data.energy, sun.data.angle, sun.data.color = 4.2, math.radians(1), (1, 0.94, 0.84)
    sun.rotation_euler = Vector((0.65, 0.75, -0.95)).to_track_quat("-Z", "Y").to_euler()
    scene.world.use_nodes = True
    sky = scene.world.node_tree.nodes["Background"]
    sky.inputs["Color"].default_value, sky.inputs["Strength"].default_value = (0.58, 0.69, 0.84, 1), 0.9
    middle, reach = (low + high) / 2, max((high - low).z * 1.12, (high - low).x * 1.12, (high - low).y * 1.12)
    way = Vector((0.45, -1.0, 0.32)).normalized()
    camera.data.angle = math.radians(20)
    camera.location = middle + way * reach / (2 * math.tan(math.radians(10)))
    camera.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = 14, True, 3
    scene.cycles.transparent_max_bounces = 24
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def make(job):
    name, options = job
    import bpy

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
        import leaves

        if name in leaves.LAYERS:
            leaves.save(name, PICTURES)
            return f"leaves {name}", True
        import grow
        import plants

        design = {f.__name__: f for f in plants.DESIGNS}[name]
        things, triangles = [], []
        for level, label in enumerate(LEVELS):
            plant = grow.Plant(name, level)
            design(plant)
            thing, count = thing_of(bpy, plant, label)
            things.append(thing)
            triangles.append(count)
        bpy.context.view_layer.update()
        for o in things:
            o.select_set(True)
        path = OUT / f"{name}.glb"
        bpy.ops.export_scene.gltf(
            filepath=str(path), export_format="GLB", use_selection=True, export_image_format="NONE",
            export_texcoords=True, export_normals=True, export_vertex_color="ACTIVE", export_all_vertex_colors=False,
            export_animations=False, export_yup=True,
        )
        size = things[0].dimensions.copy()
        if options.preview:
            show = things.pop(LEVELS.index(options.level))
            for o in things:
                bpy.data.objects.remove(o)
            photograph(bpy, show, Path(options.preview).resolve() / f"{name}.png")
    finally:
        os.dup2(loud, 1)
        os.close(quiet)
        os.close(loud)
    good = all(t <= most for t, most in zip(triangles, MAX_TRIANGLES))
    line = f"{name:<15} {max(size.x, size.y):5.2f} m wide {size.z:5.2f} m high {triangles[0]:5} {triangles[1]:4} {triangles[2]:4} triangles {path.stat().st_size >> 10:4} KiB"
    return line + ("" if good else "  TOO MANY TRIANGLES"), good


def fresh(path):
    # Importing bpy adds Blender's script folders to the path. A worker that
    # inherits them would find its inner package first and fail.
    sys.path[:] = path


def main():
    path = list(sys.path)
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--preview", metavar="DIR")
    parser.add_argument("--level", choices=LEVELS, default="near", help="which of the three a preview shows")
    parser.add_argument("--jobs", type=int, default=max(1, min(5, (os.cpu_count() or 2) // 2)))
    options = parser.parse_args()
    import leaves
    import plants

    known = [f.__name__ for f in plants.DESIGNS]
    unknown = [n for n in options.names if n not in (*known, "leaves")]
    if unknown:
        parser.error(f"unknown: {', '.join(unknown)}. Plants: {', '.join(known)}")
    for folder in filter(None, (options.preview, OUT)):
        Path(folder).mkdir(parents=True, exist_ok=True)
    pictures = list(leaves.LAYERS) if not options.names or "leaves" in options.names else []
    wanted = [n for n in options.names if n != "leaves"] or ([] if options.names else known)
    options.jobs = max(1, min(options.jobs, max(len(wanted), len(pictures))))
    options.threads = max(1, (os.cpu_count() or 2) // options.jobs)
    good = True
    with multiprocessing.get_context("spawn").Pool(options.jobs, fresh, (path,)) as pool:
        # Previews show the pictures, so those come first.
        for names in (pictures, wanted):
            for line, fits in pool.imap_unordered(make, [(n, options) for n in names], chunksize=1):
                print(line, flush=True)
                good &= fits
    sys.exit(not good)


if __name__ == "__main__":
    main()
