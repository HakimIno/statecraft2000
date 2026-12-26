"""Still lifes for the posters of the city, made with Blender's Python module.

    python still.py DIR                every picture, as DIR/NAME.png
    python still.py DIR phone burger   some of them

Each shows one thing that no company sells, on nothing, so that `posters.py` can lay
it on any ground. Needs the environment of `tools/buildings`, see assets/README.md.
"""
import math
import random
import sys
from pathlib import Path

import bpy
import bmesh
from mathutils import Matrix, Vector

SIZE = (640, 640)
SAMPLES = 56


def linear(colour):
    parts = [(colour >> s & 255) / 255 for s in (16, 8, 0)]
    return [((v + 0.055) / 1.055) ** 2.4 if v > 0.04045 else v / 12.92 for v in parts]


def stuff(colour, rough=0.4, metal=0.0, clear=0.0, glow=0.0, coat=0.0, density=None, ior=1.45, soft=0.0):
    """A material of one colour. `clear` lets light through."""
    m = bpy.data.materials.new("stuff")
    m.use_nodes = True
    n = m.node_tree.nodes["Principled BSDF"]
    n.inputs["Base Color"].default_value = (*linear(colour), 1)
    n.inputs["Roughness"].default_value = rough
    n.inputs["Metallic"].default_value = metal
    n.inputs["Transmission Weight"].default_value = clear
    n.inputs["IOR"].default_value = ior
    n.inputs["Coat Weight"].default_value = coat
    n.inputs["Coat Roughness"].default_value = 0.08
    n.inputs["Subsurface Weight"].default_value = soft
    n.inputs["Subsurface Radius"].default_value = (0.3, 0.15, 0.08)
    if glow:
        n.inputs["Emission Color"].default_value = (*linear(colour), 1)
        n.inputs["Emission Strength"].default_value = glow
    return m


def painted(function, rough=0.25, glow=0.0, size=256):
    """A material that shows a picture: `function(u, v)` gives a colour, 0 to 1 each."""
    image = bpy.data.images.new("picture", size, size)
    pixels = []
    for y in range(size):
        for x in range(size):
            pixels.extend((*function((x + 0.5) / size, (y + 0.5) / size), 1.0))
    image.pixels = pixels
    m = stuff(0xFFFFFF, rough)
    nodes, links = m.node_tree.nodes, m.node_tree.links
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = image
    own = nodes["Principled BSDF"]
    links.new(tex.outputs["Color"], own.inputs["Base Color"])
    if glow:
        links.new(tex.outputs["Color"], own.inputs["Emission Color"])
        own.inputs["Emission Strength"].default_value = glow
        own.inputs["Base Color"].default_value = (0, 0, 0, 1)
    return m


def put(mesh, material, at=(0, 0, 0), turn=(0, 0, 0), smooth=True, parent=None):
    o = bpy.data.objects.new("thing", mesh)
    bpy.context.collection.objects.link(o)
    o.data.materials.append(material)
    o.location = at
    o.rotation_euler = [math.radians(t) for t in turn]
    if smooth:
        for p in mesh.polygons:
            p.use_smooth = True
    o.parent = parent
    return o


def box(size, material, at=(0, 0, 0), turn=(0, 0, 0), edge=0.02, steps=4, parent=None):
    """A box whose edges are rounded."""
    b = bmesh.new()
    bmesh.ops.create_cube(b, size=1.0)
    bmesh.ops.scale(b, vec=size, verts=b.verts)
    if edge:
        bmesh.ops.bevel(b, geom=b.edges[:], offset=edge, segments=steps, profile=0.5, affect="EDGES")
    mesh = bpy.data.meshes.new("box")
    b.to_mesh(mesh)
    return put(mesh, material, at, turn, True, parent)


def slab(size, radius, material, at=(0, 0, 0), turn=(0, 0, 0), edge=0.02, parent=None):
    """A flat plate in X and Z with round corners, as a phone has them."""
    w, t, h = size
    b = bmesh.new()
    ring = []
    for cx, cz, start in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for k in range(9):
            a = math.radians(start + 90 * k / 8)
            ring.append((cx * (w / 2 - radius) + radius * math.cos(a), cz * (h / 2 - radius) + radius * math.sin(a)))
    front = [b.verts.new((x, -t / 2, z)) for x, z in ring]
    face = b.faces.new(front)
    out = bmesh.ops.extrude_face_region(b, geom=[face])
    bmesh.ops.translate(b, vec=(0, t, 0), verts=[v for v in out["geom"] if isinstance(v, bmesh.types.BMVert)])
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    if edge:
        rims = [e for e in b.edges if abs(e.verts[0].co.y - e.verts[1].co.y) < 1e-6]
        bmesh.ops.bevel(b, geom=rims, offset=edge, segments=3, profile=0.5, affect="EDGES")
    mesh = bpy.data.meshes.new("slab")
    b.to_mesh(mesh)
    o = put(mesh, material, at, turn, True, parent)
    m = o.modifiers.new("n", "WEIGHTED_NORMAL")
    m.keep_sharp = True
    return o


def plate(w, h, material, at=(0, 0, 0), turn=(0, 0, 0), radius=0.0, parent=None):
    """A flat picture in X and Z that looks toward -Y."""
    b = bmesh.new()
    uv = b.loops.layers.uv.new()
    ring = []
    if radius:
        for cx, cz, start in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
            for k in range(9):
                a = math.radians(start + 90 * k / 8)
                ring.append((cx * (w / 2 - radius) + radius * math.cos(a), cz * (h / 2 - radius) + radius * math.sin(a)))
    else:
        ring = [(w / 2, h / 2), (-w / 2, h / 2), (-w / 2, -h / 2), (w / 2, -h / 2)]
    face = b.faces.new([b.verts.new((x, 0, z)) for x, z in ring])
    for loop in face.loops:
        x, _, z = loop.vert.co
        loop[uv].uv = (x / w + 0.5, z / h + 0.5)
    mesh = bpy.data.meshes.new("plate")
    b.to_mesh(mesh)
    return put(mesh, material, at, turn, False, parent)


def turned(profile, material, at=(0, 0, 0), turn=(0, 0, 0), sides=72, parent=None, close=False):
    """A body turned about Z from radii and heights."""
    b = bmesh.new()
    uv = b.loops.layers.uv.new()
    rings = []
    long = [0.0]
    for (r0, z0), (r1, z1) in zip(profile, profile[1:]):
        long.append(long[-1] + math.hypot(r1 - r0, z1 - z0))
    for r, z in profile:
        rings.append([b.verts.new((r * math.cos(2 * math.pi * k / sides), r * math.sin(2 * math.pi * k / sides), z)) for k in range(sides)])
    for j, (low, high) in enumerate(zip(rings, rings[1:])):
        for k in range(sides):
            n = (k + 1) % sides
            f = b.faces.new((low[k], low[n], high[n], high[k]))
            for loop, (u, v) in zip(f.loops, ((k, j), (k + 1, j), (k + 1, j + 1), (k, j + 1))):
                loop[uv].uv = (u / sides, long[v] / max(long[-1], 1e-6))
    bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-5)
    mesh = bpy.data.meshes.new("turned")
    b.to_mesh(mesh)
    return put(mesh, material, at, turn, True, parent)


def ball(radius, material, at=(0, 0, 0), scale=(1, 1, 1), turn=(0, 0, 0), parent=None):
    b = bmesh.new()
    bmesh.ops.create_uvsphere(b, u_segments=48, v_segments=28, radius=radius)
    bmesh.ops.scale(b, vec=scale, verts=b.verts)
    mesh = bpy.data.meshes.new("ball")
    b.to_mesh(mesh)
    return put(mesh, material, at, turn, True, parent)


def rod(points, wide, material, parent=None, round_=True, closed=False):
    """A round wire through some places."""
    curve = bpy.data.curves.new("rod", "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = wide
    curve.bevel_resolution = 5
    curve.use_fill_caps = True
    line = curve.splines.new("NURBS" if round_ else "POLY")
    line.points.add(len(points) - 1)
    for p, at in zip(line.points, points):
        p.co = (*at, 1)
    if round_:
        line.order_u = 4
        line.use_endpoint_u = not closed
        line.use_cyclic_u = closed
        line.resolution_u = 10
    o = bpy.data.objects.new("rod", curve)
    bpy.context.collection.objects.link(o)
    o.data.materials.append(material)
    o.parent = parent
    return o


def group(at=(0, 0, 0), turn=(0, 0, 0), scale=1.0):
    o = bpy.data.objects.new("group", None)
    bpy.context.collection.objects.link(o)
    o.location, o.scale = at, (scale,) * 3
    o.rotation_euler = [math.radians(t) for t in turn]
    return o


def mix(a, b, t):
    t = min(max(t, 0.0), 1.0)
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def blobs(tones, seed):
    """Soft colours that flow into each other, as wallpapers have them."""
    luck = random.Random(seed)
    spots = [(luck.random(), luck.random(), luck.uniform(0.25, 0.6), linear(luck.choice(tones[1:]))) for _ in range(7)]
    ground = linear(tones[0])

    def at(u, v):
        c = tuple(ground)
        for x, y, r, tone in spots:
            d = math.hypot(u - x, v - y) / r
            c = mix(c, tone, max(0.0, 1 - d * d) ** 1.5)
        return c

    return at


# Every function builds one thing around the middle, about two units large.


def phone(tones=(0x0B1E6B, 0x2E6BFF, 0xFF4F9A, 0xFFB45A), back=0x2C3E63, seed=3):
    body = stuff(0x1A1C20, 0.25, 0.9)
    glass = stuff(back, 0.16, 0.35, coat=1.0)
    lens = stuff(0x06070A, 0.05, 0.0, coat=1.0)
    ring = stuff(0xB9C0C8, 0.22, 1.0)
    front = group((-0.38, -0.25, 0.0), (0, 9, -20))
    slab((0.98, 0.10, 2.02), 0.15, body, edge=0.03, parent=front)
    plate(0.92, 1.96, painted(blobs(tones, seed), 0.12, 1.15), (0, -0.0525, 0), radius=0.125, parent=front)
    slab((0.24, 0.012, 0.06), 0.03, stuff(0x020203, 0.2), (0, -0.056, 0.86), edge=0.0, parent=front)
    rear = group((0.50, 0.30, 0.08), (0, 14, 24))
    slab((0.98, 0.10, 2.02), 0.15, glass, edge=0.03, parent=rear)
    slab((0.46, 0.05, 0.50), 0.12, stuff(back, 0.3, 0.6, coat=0.6), (-0.20, -0.06, 0.70), edge=0.015, parent=rear)
    for x, z in ((-0.31, 0.82), (-0.09, 0.82), (-0.20, 0.60)):
        turned([(0.0, 0.02), (0.085, 0.02), (0.10, 0.0), (0.105, -0.03)], ring, (x, -0.105, z), (90, 0, 0), parent=rear)
        turned([(0.0, 0.028), (0.072, 0.022)], lens, (x, -0.105, z), (90, 0, 0), parent=rear)


def laptop(tones=(0x120B3A, 0x7A3CFF, 0xFF5E8A, 0x35C6FF)):
    metal = stuff(0xBFC4CB, 0.28, 0.95)
    keys = stuff(0x1B1D21, 0.5)
    whole = group((0, 0, -0.45), (14, 0, 26), 1.05)
    box((2.0, 1.36, 0.07), metal, (0, 0, 0), edge=0.03, parent=whole)
    box((1.70, 0.62, 0.012), stuff(0x9BA1A9, 0.35, 0.9), (0, 0.24, 0.036), edge=0.0, parent=whole)
    for row in range(5):
        for k in range(13):
            box((0.112, 0.098, 0.02), keys, (-0.77 + 0.128 * k, 0.49 - 0.122 * row, 0.046), edge=0.008, steps=2, parent=whole)
    box((0.62, 0.38, 0.008), stuff(0xAEB4BC, 0.3, 0.9), (0, -0.36, 0.036), edge=0.0, parent=whole)
    lid = group((0, 0.67, 0.05), (-17, 0, 0))
    lid.parent = whole
    slab((2.0, 0.05, 1.30), 0.06, metal, (0, 0, 0.66), edge=0.015, parent=lid)
    plate(1.90, 1.20, painted(blobs(tones, 11), 0.15, 1.2), (0, -0.027, 0.66), radius=0.03, parent=lid)


def camera():
    skin = stuff(0x17181A, 0.62)
    metal = stuff(0x2A2C2F, 0.35, 0.7)
    silver = stuff(0xC9CCD0, 0.25, 1.0)
    whole = group((0, 0, -0.05), (10, 0, 28))
    box((1.95, 0.62, 1.05), skin, edge=0.09, parent=whole)
    box((1.95, 0.60, 0.26), metal, (0, 0, 0.58), edge=0.07, parent=whole)
    box((0.62, 0.66, 0.30), metal, (0, 0, 0.80), edge=0.10, parent=whole)
    box((0.34, 0.30, 1.02), skin, (-0.86, -0.26, 0.0), edge=0.12, parent=whole)
    for x, r in ((0.62, 0.17), (-0.62, 0.13)):
        turned([(0.0, 0.16), (r, 0.16), (r + 0.015, 0.13), (r + 0.015, 0.0)], silver if r > 0.15 else metal, (x, 0, 0.70), parent=whole)
    barrel = [(0.52, 0.0), (0.55, 0.05), (0.55, 0.30), (0.50, 0.32), (0.50, 0.62), (0.53, 0.64), (0.53, 0.88), (0.46, 0.90), (0.42, 0.86), (0.40, 0.62)]
    turned(barrel, metal, (0.10, -0.30, -0.02), (90, 0, 0), parent=whole)
    turned([(0.505, 0.36), (0.512, 0.37), (0.512, 0.41), (0.505, 0.42)], stuff(0xC2412E, 0.4), (0.10, -0.30, -0.02), (90, 0, 0), parent=whole)
    for k in range(40):
        a = 2 * math.pi * k / 40
        at = (0.10 + 0.505 * math.cos(a), -0.30 - 0.52, -0.02 + 0.505 * math.sin(a))
        box((0.03, 0.17, 0.03), skin, at, (0, -math.degrees(a), 0), edge=0.0, parent=whole)
    turned([(0.0, 0.76), (0.16, 0.75), (0.30, 0.70), (0.41, 0.60)], stuff(0x1A0F3A, 0.03, 0.2, coat=1.0), (0.10, -0.30, -0.02), (90, 0, 0), parent=whole)
    turned([(0.0, 0.775), (0.10, 0.77), (0.13, 0.755)], stuff(0x3C1F78, 0.02, 0.3, coat=1.0), (0.10, -0.30, -0.02), (90, 0, 0), parent=whole)


def drops(parent, radius, low, high, count, seed):
    luck = random.Random(seed)
    water = stuff(0xF4FAFF, 0.02, 0.0, clear=1.0, ior=1.33)
    for _ in range(count):
        a, z = luck.uniform(0, 2 * math.pi), luck.uniform(low, high)
        r = luck.choice((0.012, 0.016, 0.022, 0.03))
        ball(r, water, (radius * math.cos(a), radius * math.sin(a), z), (0.9, 0.9, 1.25), parent=parent)


def can(tone=0xC5161D, stripe=0xF5F1E6, seed=1):
    base, line = linear(tone), linear(stripe)

    def skin(u, v):
        # A wave runs around it between two thin ones.
        mid = 0.50 + 0.10 * math.sin(2 * math.pi * (2 * u + 0.1))
        d = abs(v - mid)
        c = mix(line, base, (d - 0.075) / 0.008)
        thin = abs(d - 0.12)
        return mix(line, c, (thin - 0.010) / 0.006)

    whole = group((0, 0, -0.06), (12, 14, 0))
    turned([(0.50, -0.86), (0.60, -0.76), (0.60, 0.72), (0.52, 0.88)], painted(skin, 0.22, size=512), parent=whole, sides=96)
    o = whole.children[-1]
    o.data.materials[0].node_tree.nodes["Principled BSDF"].inputs["Metallic"].default_value = 0.55
    tin = stuff(0xD5D8DB, 0.2, 1.0)
    turned([(0.0, 0.86), (0.44, 0.86), (0.47, 0.93), (0.52, 0.93), (0.53, 0.88)], tin, parent=whole)
    turned([(0.50, -0.86), (0.46, -0.92), (0.40, -0.88), (0.0, -0.84)], tin, parent=whole)
    box((0.13, 0.26, 0.02), tin, (0, -0.10, 0.90), edge=0.008, parent=whole)
    drops(whole, 0.603, -0.7, 0.7, 170, seed)
    luck = random.Random(seed)
    ice = stuff(0xEAF6FF, 0.06, 0.0, clear=0.96, ior=1.31)
    for x, y, z, s in ((-0.78, -0.10, -0.78, 0.44), (0.72, -0.26, -0.80, 0.40), (0.98, 0.24, -0.84, 0.34), (-0.42, -0.66, -0.86, 0.32), (0.26, -0.72, -0.88, 0.28)):
        box((s, s, s), ice, (x, y, z), [luck.uniform(-30, 30) for _ in range(3)], edge=0.05)


def perfume(liquid=0xE9A24A, cap=0xD9B46A):
    glass = stuff(0xFFFFFF, 0.02, 0.0, clear=1.0, ior=1.45)
    juice = stuff(liquid, 0.03, 0.0, clear=0.82, ior=1.36)
    gold = stuff(cap, 0.18, 1.0)
    whole = group((0, 0, -0.18), (8, 0, 24))
    box((1.18, 0.56, 1.30), glass, (0, 0, -0.18), edge=0.10, steps=6, parent=whole)
    box((1.00, 0.40, 1.00), juice, (0, 0, -0.27), edge=0.05, parent=whole)
    turned([(0.0, 0.0), (0.21, 0.0), (0.21, 0.13), (0.0, 0.13)], gold, (0, 0, 0.47), parent=whole)
    box((0.56, 0.42, 0.46), gold, (0, 0, 0.82), edge=0.04, parent=whole)
    rod([(0, 0, 0.45), (0.02, 0, 0.0), (0.05, 0, -0.6)], 0.016, stuff(0xFFFFFF, 0.1, clear=0.8), whole)
    box((0.62, 0.012, 0.34), stuff(0xF7F2E8, 0.5), (0, -0.287, -0.24), edge=0.0, parent=whole)
    box((0.40, 0.014, 0.03), gold, (0, -0.292, -0.20), edge=0.0, parent=whole)
    box((0.26, 0.014, 0.018), gold, (0, -0.292, -0.30), edge=0.0, parent=whole)


def watch(face=0x14233F, metal=0xC8CCD2):
    steel = stuff(metal, 0.2, 1.0)
    dark = stuff(face, 0.25, 0.4, coat=1.0)
    white = stuff(0xF4F4F0, 0.3)
    whole = group((0, 0, 0), (-8, 10, -24))
    turned([(0.0, -0.10), (0.66, -0.10), (0.74, -0.04), (0.74, 0.08), (0.68, 0.14), (0.60, 0.12)], steel, (0, 0, 0), (90, 0, 0), parent=whole)
    turned([(0.0, 0.085), (0.61, 0.085)], dark, (0, 0, 0), (90, 0, 0), parent=whole)
    turned([(0.60, 0.095), (0.61, 0.12), (0.67, 0.145), (0.70, 0.13)], stuff(face, 0.3, 0.8), (0, 0, 0), (90, 0, 0), parent=whole)
    for k in range(12):
        a = math.radians(30 * k)
        long = 0.13 if k % 3 == 0 else 0.08
        r = 0.55 - long / 2
        box((0.035 if k % 3 == 0 else 0.022, 0.012, long), white, (r * math.sin(a), -0.092, r * math.cos(a)), (0, 30 * k, 0), edge=0.0, parent=whole)
    for turn, long, wide in ((-55, 0.32, 0.045), (62, 0.46, 0.034)):
        a = math.radians(turn)
        box((wide, 0.012, long), white, (long / 2 * math.sin(a), -0.102, long / 2 * math.cos(a)), (0, turn, 0), edge=0.0, parent=whole)
    a = math.radians(168)
    box((0.012, 0.01, 0.52), stuff(0xD2392B, 0.4), (0.20 * math.sin(a), -0.110, 0.20 * math.cos(a)), (0, 168, 0), edge=0.0, parent=whole)
    turned([(0.0, 0.03), (0.035, 0.03), (0.035, 0.0)], steel, (0, -0.095, 0), (90, 0, 0), parent=whole)
    turned([(0.0, 0.12), (0.08, 0.12), (0.09, 0.0)], steel, (0.74, 0, 0), (0, 90, 0), parent=whole)
    for side in (1, -1):
        for k in range(7):
            a = 0.62 + 0.245 * k
            z, y = side * (0.72 + 0.245 * k * (1 - 0.035 * k)), 0.03 + 0.028 * k * k
            lean = side * (4 + 8.5 * k)
            box((0.62 - 0.012 * k, 0.085, 0.225), steel, (0, y, z), (lean, 0, 0), edge=0.03, parent=whole)
            box((0.24, 0.10, 0.215), stuff(metal, 0.08, 1.0), (0, y - 0.004, z), (lean, 0, 0), edge=0.035, parent=whole)


def headphones(tone=0xEDE7DB, inner=0x2A2B2E):
    shell = stuff(tone, 0.35, coat=0.4)
    pad = stuff(inner, 0.7)
    steel = stuff(0xC9CCD0, 0.22, 1.0)
    whole = group((0, 0, 0), (6, 0, 34))
    arc = [(0.86 * math.sin(math.radians(a)), 0, 0.10 + 0.92 * math.cos(math.radians(a))) for a in range(-88, 89, 11)]
    rod(arc, 0.085, shell, whole)
    rod([(x * 0.93, 0, z * 0.93) for x, _, z in arc[2:-2]], 0.075, pad, whole)
    for s in (-1, 1):
        rod([(s * 0.86, 0, 0.12), (s * 0.885, 0, -0.12), (s * 0.89, 0, -0.30)], 0.045, steel, whole, False)
        cup = group((s * 0.80, 0, -0.46), (0, s * 7, 0))
        cup.parent = whole
        turned([(0.0, 0.20), (0.36, 0.20), (0.46, 0.13), (0.48, 0.0), (0.44, -0.05)], shell, (0, 0, 0), (0, 90 * s, 0), parent=cup)
        turned([(0.0, 0.215), (0.24, 0.215), (0.25, 0.20)], steel, (0, 0, 0), (0, 90 * s, 0), parent=cup)
        turned([(0.44, -0.04), (0.47, -0.12), (0.44, -0.22), (0.34, -0.26), (0.24, -0.20), (0.22, -0.08), (0.0, -0.06)], pad, (0, 0, 0), (0, 90 * s, 0), parent=cup)


def bag(tone=0x9E3B2C, metal=0xD8B568):
    hide = stuff(tone, 0.42, coat=0.25)
    dark = stuff(tone & 0xFEFEFE, 0.5)
    gold = stuff(metal, 0.2, 1.0)
    whole = group((0, 0, -0.28), (6, 0, 26))
    b = bmesh.new()
    bmesh.ops.create_cube(b, size=1.0)
    for v in b.verts:
        top = v.co.z > 0
        v.co = Vector((v.co.x * (1.66 if top else 1.94), v.co.y * (0.34 if top else 0.74), v.co.z * 1.18))
    bmesh.ops.bevel(b, geom=b.edges[:], offset=0.09, segments=5, profile=0.5, affect="EDGES")
    mesh = bpy.data.meshes.new("bag")
    b.to_mesh(mesh)
    put(mesh, hide, parent=whole)
    box((1.60, 0.10, 0.52), dark, (0, -0.245, 0.34), (-9.5, 0, 0), edge=0.045, parent=whole)
    box((0.26, 0.06, 0.18), gold, (0, -0.335, 0.12), (-9.5, 0, 0), edge=0.03, parent=whole)
    for y in (-0.15, 0.15):
        arc = [(0.50 * math.cos(math.radians(a)), y, 0.52 + 0.62 * math.sin(math.radians(a))) for a in range(0, 181, 15)]
        rod(arc, 0.042, hide, whole)
        for x in (-0.50, 0.50):
            turned([(0.0, 0.03), (0.07, 0.03), (0.08, 0.0)], gold, (x, y - 0.045 if y < 0 else y, 0.50), (90, 0, 0), parent=whole)
    for x in (-0.75, 0.75):
        for y in (-0.22, 0.22):
            ball(0.05, gold, (x, y, -0.60), parent=whole)


def ramen():
    clay = stuff(0x1D1E22, 0.25, coat=0.6)
    red = stuff(0xB3261E, 0.3, coat=0.5)
    whole = group((0, 0, -0.32), (36, 0, 0), 1.08)
    profile = [(0.0, -0.40), (0.36, -0.40), (0.38, -0.32), (0.66, -0.12), (0.92, 0.18), (0.98, 0.40), (0.95, 0.42), (0.90, 0.38), (0.84, 0.18), (0.60, -0.06), (0.0, -0.20)]
    turned(profile, clay, parent=whole, sides=96)
    turned([(0.975, 0.33), (0.992, 0.345), (0.992, 0.375), (0.985, 0.39)], red, parent=whole, sides=96)
    turned([(0.0, 0.24), (0.88, 0.24)], stuff(0xB5641E, 0.06, coat=1.0, soft=0.1), parent=whole)
    luck = random.Random(4)
    noodle = stuff(0xF0CF7E, 0.35, coat=0.3, soft=0.2)
    for k in range(46):
        a, r = luck.uniform(0, math.tau), luck.uniform(0.0, 0.45)
        x, y = r * math.cos(a) - 0.05, r * math.sin(a) - 0.12
        way = luck.uniform(0, math.pi)
        pts = []
        for j in range(7):
            t = (j - 3) * 0.13
            bend = 0.05 * math.sin(j * 1.7 + k)
            pts.append((x + t * math.cos(way) - bend * math.sin(way), y + t * math.sin(way) + bend * math.cos(way), 0.27 + 0.07 * math.cos(j * 0.9 + k) * (1 - r)))
        rod(pts, 0.019, noodle, whole)
    white, yolk = stuff(0xF5EFE2, 0.3, soft=0.3), stuff(0xF08A1C, 0.18, coat=0.8, soft=0.3)
    for x, y, turn in ((0.36, -0.40, 18), (0.60, -0.10, 64)):
        egg = group((x, y, 0.33), (-24, 8, turn))
        egg.parent = whole
        ball(0.21, white, (0, 0, -0.02), (0.82, 1.08, 0.55), parent=egg)
        turned([(0.0, 0.105), (0.11, 0.104), (0.125, 0.085)], yolk, (0, 0, 0.0), parent=egg)
    meat, fat = stuff(0x9A5136, 0.35, coat=0.4), stuff(0xE7B793, 0.35, soft=0.3)
    for k, (x, y) in enumerate(((-0.46, -0.34), (-0.60, -0.04), (-0.44, 0.28))):
        cut = group((x, y, 0.32 + 0.012 * k), (-16, -10, 24 * k))
        cut.parent = whole
        turned([(0.0, 0.03), (0.26, 0.03), (0.28, 0.0), (0.26, -0.03)], fat, parent=cut)
        turned([(0.0, 0.034), (0.23, 0.034)], meat, parent=cut)
        rod([(0.17 * math.cos(t) * (1 - t / 9), 0.17 * math.sin(t) * (1 - t / 9), 0.036) for t in [0.5 * j for j in range(13)]], 0.014, fat, cut)
    for k in range(3):
        box((0.36, 0.018, 0.62), stuff(0x15231A, 0.55), (0.18 + 0.15 * k, 0.60 - 0.05 * k, 0.46), (-20, 6 * k, -14 - 5 * k), edge=0.004, parent=whole)
    green = [stuff(c, 0.4, soft=0.2) for c in (0x6FA83A, 0x4E8A2B, 0xA9CB6B)]
    for _ in range(46):
        a, r = luck.uniform(0, math.tau), luck.uniform(0.0, 0.34) ** 0.9
        turned([(0.026, 0.0), (0.034, 0.012), (0.026, 0.024), (0.018, 0.012), (0.026, 0.0)], luck.choice(green),
               (0.10 + r * math.cos(a), 0.12 + r * math.sin(a), 0.345 + luck.uniform(0, 0.02)), [luck.uniform(-30, 30) for _ in range(3)], sides=14, parent=whole)
    pink, cream = stuff(0xE27A9A, 0.4), stuff(0xF6F1E7, 0.4, soft=0.2)
    cake = group((0.02, -0.52, 0.36), (-20, 0, 0))
    cake.parent = whole
    turned([(0.0, 0.03), (0.155, 0.03), (0.17, 0.0), (0.155, -0.03)], cream, parent=cake)
    rod([(0.105 * math.cos(t) * t / 9, 0.105 * math.sin(t) * t / 9, 0.033) for t in [0.5 * j for j in range(2, 20)]], 0.011, pink, cake)
    wood = stuff(0x7A2A1E, 0.3, coat=0.5)
    for k in (0, 1):
        rod([(-1.15, 0.62 + 0.09 * k, 0.52), (1.22, 0.30 + 0.04 * k, 0.60)], 0.026, wood, whole, False)


def burger():
    bun = stuff(0xC9782F, 0.35, coat=0.35, soft=0.15)
    crumb = stuff(0xF1D59C, 0.7, soft=0.2)
    whole = group((0, 0, -0.52), (13, 0, 0), 1.08)
    turned([(0.0, -0.02), (0.74, -0.02), (0.84, 0.08), (0.84, 0.20), (0.78, 0.26), (0.0, 0.26)], bun, parent=whole)
    turned([(0.0, 0.262), (0.77, 0.262)], crumb, parent=whole)
    luck = random.Random(5)

    def leaf(z, tone, wide, waves):
        b = bmesh.new()
        rings = []
        for r in (0.0, 0.5, 0.8, 1.0, 1.12):
            ring = []
            for k in range(120):
                a = 2 * math.pi * k / 120
                lift = 0.10 * max(0.0, r - 0.7) * (math.sin(waves * a) + 0.6 * math.sin((waves + 6) * a + 1)) * 3
                drop = -0.22 * max(0.0, r - 0.9)
                ring.append(b.verts.new((wide * r * math.cos(a), wide * r * math.sin(a), lift + drop)))
            rings.append(ring)
        for low, high in zip(rings, rings[1:]):
            for k in range(120):
                b.faces.new((low[k], low[(k + 1) % 120], high[(k + 1) % 120], high[k]))
        bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-5)
        mesh = bpy.data.meshes.new("leaf")
        b.to_mesh(mesh)
        put(mesh, stuff(tone, 0.35, soft=0.25, coat=0.3), (0, 0, z), parent=whole)

    leaf(0.32, 0x6EA52E, 0.86, 13)
    for x, y in ((-0.30, -0.24), (0.34, -0.20), (0.02, 0.36)):
        turned([(0.0, 0.04), (0.44, 0.04), (0.47, 0.0), (0.44, -0.04), (0.0, -0.04)], stuff(0xC8301F, 0.2, coat=0.7, soft=0.2), (x, y, 0.42), (luck.uniform(-3, 3), 0, 0), parent=whole)
    patty = turned([(0.0, -0.11), (0.78, -0.11), (0.87, -0.05), (0.87, 0.07), (0.80, 0.12), (0.0, 0.12)], stuff(0x55301C, 0.55, coat=0.3), (0, 0, 0.60), sides=128, parent=whole)
    rough = bpy.data.textures.new("rough", "CLOUDS")
    rough.noise_scale = 0.07
    lumps = patty.modifiers.new("lumps", "DISPLACE")
    lumps.texture, lumps.strength = rough, 0.05
    cheese = stuff(0xF2A31B, 0.25, coat=0.4, soft=0.2)
    b = bmesh.new()
    bmesh.ops.create_grid(b, x_segments=40, y_segments=40, size=0.80)
    for v in b.verts:
        r = v.co.length
        v.co.z = -0.34 * max(0.0, r - 0.80) ** 0.9
    mesh = bpy.data.meshes.new("cheese")
    b.to_mesh(mesh)
    o = put(mesh, cheese, (0, 0, 0.745), (0, 0, 38), parent=whole)
    o.modifiers.new("thick", "SOLIDIFY").thickness = 0.035
    leaf(0.80, 0x86B83A, 0.80, 11)
    dome = [(0.84, 0.86), (0.90, 0.95)] + [(0.90 * math.cos(math.radians(a)), 0.95 + 0.52 * math.sin(math.radians(a))) for a in range(5, 91, 5)]
    turned([(0.0, 0.85)] + dome, bun, parent=whole)
    seed = stuff(0xF4E3B8, 0.5)
    for _ in range(120):
        a, t = luck.uniform(0, math.tau), math.radians(luck.uniform(28, 90))
        r, z = 0.905 * math.cos(t), 0.95 + 0.525 * math.sin(t)
        ball(0.028, seed, (r * math.cos(a), r * math.sin(a), z), (0.75, 1.25, 0.6), (math.degrees(math.pi / 2 - t) * 0.0, 0, math.degrees(a)), parent=whole)


def boba(top=0xD9A873, low=0x9C5F36, straw=0xE0566F):
    whole = group((0, 0, -0.05), (10, 6, 0))
    clear = stuff(0xFFFFFF, 0.03, clear=1.0, ior=1.2)
    turned([(0.0, -0.95), (0.44, -0.95), (0.46, -0.90), (0.63, 0.55), (0.66, 0.57), (0.66, 0.60)], clear, parent=whole)

    def tea(u, v):
        swirl = 0.10 * math.sin(14 * u + 3 * v) + 0.06 * math.sin(31 * u - 5 * v)
        return mix(linear(low), linear(top), (v - 0.30 + swirl) / 0.45)

    turned([(0.0, -0.92), (0.425, -0.92), (0.445, -0.88), (0.60, 0.42), (0.0, 0.42)], painted(tea, 0.12), parent=whole)
    foam = stuff(0xF5E7D0, 0.5, soft=0.3)
    turned([(0.0, 0.50), (0.50, 0.49), (0.605, 0.44), (0.60, 0.40)], foam, parent=whole)
    luck = random.Random(8)
    pearl = stuff(0x1C110C, 0.12, coat=1.0)
    for _ in range(90):
        z = luck.uniform(-0.90, -0.48)
        wide = 0.44 + (z + 0.92) * 0.12
        a = luck.uniform(0, math.tau)
        ball(0.060, pearl, (wide * 0.985 * math.cos(a), wide * 0.985 * math.sin(a), z), parent=whole)
    turned([(0.66, 0.58), (0.68, 0.60), (0.66, 0.64)] + [(0.63 * math.cos(math.radians(a)), 0.62 + 0.36 * math.sin(math.radians(a))) for a in range(5, 80, 6)], clear, parent=whole)
    rod([(-0.06, 0.05, -0.75), (0.20, -0.02, 1.42)], 0.055, stuff(straw, 0.35), whole, False)
    drops(whole, 0.60, -0.1, 0.4, 26, 3)


def cone():
    whole = group((0, 0, 0.02), (6, 12, 0))
    base, line = linear(0xD79A4E), linear(0xA8682B)

    def waffle(u, v):
        a, b = (u * 26 + v * 13) % 1, (u * 26 - v * 13) % 1
        return mix(line, base, min(min(a, 1 - a), min(b, 1 - b)) * 7 - 0.2)

    turned([(0.0, -1.20), (0.05, -1.17), (0.52, 0.06), (0.55, 0.08), (0.50, 0.10)], painted(waffle, 0.6, size=512), parent=whole)
    rough = bpy.data.textures.new("cream", "CLOUDS")
    rough.noise_scale = 0.16
    scoops = ((0xF4A7B4, (0.0, 0.0, 0.36), 0.52), (0xF8EBC9, (-0.10, 0.02, 0.88), 0.45), (0x6B4128, (0.10, -0.02, 1.30), 0.36))
    for tone, at, r in scoops:
        o = ball(r, stuff(tone, 0.5, soft=0.25), at, (1, 1, 0.92), parent=whole)
        lumps = o.modifiers.new("lumps", "DISPLACE")
        lumps.texture, lumps.strength = rough, 0.09
    ball(0.12, stuff(0xB5121B, 0.12, coat=1.0), (0.16, -0.03, 1.70), parent=whole)
    rod([(0.16, -0.03, 1.78), (0.22, -0.02, 1.95), (0.34, 0.0, 2.05)], 0.012, stuff(0x4C6B2A, 0.5), whole)
    whole.scale = (0.78,) * 3
    whole.location.z = -0.30


def lipstick(tone=0xB3122E):
    whole = group((0, 0, -0.1), (4, 16, 0), 1.0)
    gold, dark = stuff(0xDDB56A, 0.16, 1.0), stuff(0x17171B, 0.14, coat=1.0)
    turned([(0.0, -0.98), (0.30, -0.98), (0.32, -0.96), (0.32, -0.30), (0.30, -0.28), (0.0, -0.28)], dark, parent=whole)
    turned([(0.27, -0.28), (0.27, 0.12), (0.25, 0.14), (0.0, 0.14)], gold, parent=whole)
    b = bmesh.new()
    bmesh.ops.create_cone(b, cap_ends=True, segments=64, radius1=0.21, radius2=0.21, depth=1.0)
    for v in b.verts:
        if v.co.z > 0:
            v.co.z += 0.30 * v.co.x / 0.21
    bmesh.ops.bevel(b, geom=[e for e in b.edges if min(v.co.z for v in e.verts) > 0.1], offset=0.045, segments=5, profile=0.5, affect="EDGES")
    mesh = bpy.data.meshes.new("stick")
    b.to_mesh(mesh)
    put(mesh, stuff(tone, 0.26, coat=0.5, soft=0.1), (0, 0, 0.50), parent=whole)
    lid = group((0.78, -0.10, -0.42), (0, 0, 0))
    turned([(0.0, -0.66), (0.33, -0.66), (0.35, -0.64), (0.35, 0.40), (0.33, 0.44), (0.0, 0.44)], dark, parent=lid)
    turned([(0.352, 0.20), (0.36, 0.21), (0.36, 0.27), (0.352, 0.28)], gold, parent=lid)


def sofa(tone=0xD98A2B):
    cloth = stuff(tone, 0.85, soft=0.05)
    wood = stuff(0x7A4B2B, 0.45)
    whole = group((0, 0, -0.35), (12, 0, 32), 0.98)
    box((2.0, 0.86, 0.30), cloth, (0, 0, 0.0), edge=0.08, steps=6, parent=whole)
    for x in (-0.44, 0.44):
        box((0.86, 0.80, 0.22), cloth, (x, -0.04, 0.24), edge=0.09, steps=6, parent=whole)
        box((0.86, 0.26, 0.66), cloth, (x, 0.30, 0.58), (-10, 0, 0), edge=0.11, steps=6, parent=whole)
    for x in (-1.02, 1.02):
        box((0.22, 0.90, 0.56), cloth, (x, 0, 0.18), edge=0.09, steps=6, parent=whole)
    for x in (-0.92, 0.92):
        for y in (-0.34, 0.34):
            turned([(0.0, -0.30), (0.03, -0.30), (0.045, 0.0)], wood, (x, y, -0.13), (0, 0, 0), parent=whole)
    box((0.46, 0.16, 0.44), stuff(0xF1EBDD, 0.9), (-0.62, -0.02, 0.56), (-22, 10, 14), edge=0.075, steps=6, parent=whole)
    box((0.42, 0.15, 0.40), stuff(0x2F5B57, 0.9), (0.66, -0.02, 0.54), (-22, -14, -16), edge=0.07, steps=6, parent=whole)


def pad(tone=0xF2F2EE, keys=(0xE8463A, 0x2F8FD8, 0x35A853, 0xF4B71C)):
    shell, dark = stuff(tone, 0.35, coat=0.3), stuff(0x1B1C20, 0.5)
    whole = group((0, 0, 0), (52, 10, 16), 1.0)
    outline = []
    for k in range(64):
        a = 2 * math.pi * k / 64
        x, y = math.cos(a), math.sin(a)
        r = 0.72 + 0.32 * abs(x) ** 1.4 - 0.26 * max(0, -y) * (1 - abs(x)) ** 1.0
        outline.append((1.02 * r * x, 0.80 * r * y * (1.18 if y < 0 and abs(x) > 0.5 else 0.86)))
    b = bmesh.new()
    face = b.faces.new([b.verts.new((x, y, -0.15)) for x, y in outline])
    out = bmesh.ops.extrude_face_region(b, geom=[face])
    bmesh.ops.translate(b, vec=(0, 0, 0.30), verts=[v for v in out["geom"] if isinstance(v, bmesh.types.BMVert)])
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    rims = [e for e in b.edges if abs(e.verts[0].co.z - e.verts[1].co.z) < 1e-6]
    bmesh.ops.bevel(b, geom=rims, offset=0.12, segments=7, profile=0.5, affect="EDGES")
    mesh = bpy.data.meshes.new("pad")
    b.to_mesh(mesh)
    put(mesh, shell, parent=whole)
    for x, y in ((-0.28, -0.12), (0.30, -0.12)):
        turned([(0.17, 0.0), (0.17, 0.05), (0.13, 0.06)], dark, (x, y, 0.13), parent=whole)
        turned([(0.08, 0.0), (0.07, 0.10), (0.13, 0.14), (0.13, 0.17), (0.10, 0.155), (0.0, 0.15)], dark, (x, y, 0.13), parent=whole)
    for turn in (0, 90):
        box((0.28, 0.09, 0.07), dark, (-0.56, 0.20, 0.16), (0, 0, turn), edge=0.02, parent=whole)
    for (dx, dy), tone_ in zip(((0, -0.13), (-0.13, 0), (0, 0.13), (0.13, 0)), keys):
        turned([(0.0, 0.055), (0.05, 0.055), (0.062, 0.04), (0.062, 0.0)], stuff(tone_, 0.2, coat=0.8), (0.57 + dx, 0.20 + dy, 0.14), parent=whole)
    box((0.30, 0.16, 0.02), dark, (0, 0.24, 0.155), edge=0.008, parent=whole)


def cat(fur=0xF3EFE6, spot=0xE59A3C):
    """A round beckoning friend for shops of every kind."""
    whole = group((0, 0, -0.10), (4, 0, 10), 0.98)
    white, orange, dark = stuff(fur, 0.35, coat=0.6), stuff(spot, 0.35, coat=0.6), stuff(0x1C1A1A, 0.2, coat=1.0)
    red, gold, pink = stuff(0xC72A25, 0.3, coat=0.5), stuff(0xE8B63E, 0.18, 1.0), stuff(0xE98A93, 0.4)
    ball(0.72, white, (0, 0, -0.42), (1.0, 0.92, 0.95), parent=whole)
    ball(0.66, white, (0, -0.04, 0.48), (1.12, 0.96, 0.92), parent=whole)
    for s, tone in ((-1, orange), (1, white)):
        turned([(0.0, 0.36), (0.05, 0.33), (0.23, 0.0)], tone, (s * 0.46, 0, 0.90), (0, s * 22, 0), parent=whole)
        turned([(0.0, 0.26), (0.03, 0.24), (0.14, 0.0)], pink, (s * 0.45, -0.10, 0.90), (0, s * 22, 0), parent=whole)
        ball(0.075, dark, (s * 0.27, -0.60, 0.55), (1, 0.6, 1.35), parent=whole)
        ball(0.022, stuff(0xFFFFFF, 0.2, glow=1.0), (s * 0.27 - 0.02, -0.655, 0.59), parent=whole)
        ball(0.085, pink, (s * 0.44, -0.545, 0.40), (1, 0.4, 0.6), parent=whole)
        for k in (-1, 0, 1):
            rod([(s * 0.46, -0.54, 0.44 + 0.03 * k), (s * 0.92, -0.46, 0.46 + 0.11 * k)], 0.008, dark, whole, False)
        ball(0.21, white, (s * 0.38, -0.56, -0.96), (1.0, 1.25, 0.62), parent=whole)
    ball(0.045, pink, (0, -0.675, 0.46), (1.3, 0.8, 0.9), parent=whole)
    rod([(-0.11, -0.655, 0.36), (-0.05, -0.672, 0.33), (0, -0.675, 0.40), (0.05, -0.672, 0.33), (0.11, -0.655, 0.36)], 0.013, dark, whole)
    turned([(0.50, -0.05), (0.60, 0.0), (0.50, 0.05)], red, (0, -0.02, 0.0), (8, 0, 0), parent=whole)
    ball(0.12, gold, (0, -0.60, -0.08), parent=whole)
    rod([(0.56, -0.12, -0.20), (0.86, -0.22, 0.20), (0.80, -0.30, 0.72)], 0.15, white, whole)
    ball(0.19, white, (0.79, -0.33, 0.80), (1, 0.95, 1.05), parent=whole)
    rod([(-0.56, -0.20, -0.18), (-0.62, -0.52, -0.40), (-0.26, -0.70, -0.42)], 0.14, white, whole)
    turned([(0.0, 0.03), (0.30, 0.03), (0.33, 0.0), (0.30, -0.03), (0.0, -0.03)], gold, (-0.10, -0.80, -0.46), (90, 0, 0), parent=whole)


def gift(paper=0xC62A2F, band=0xF0D9A0):
    whole = group((0, 0, -0.30), (14, 0, 30))
    wrap, silk = stuff(paper, 0.3, coat=0.4), stuff(band, 0.25, 0.4, coat=0.4)
    box((1.30, 1.30, 1.00), wrap, (0, 0, 0), edge=0.03, parent=whole)
    box((1.40, 1.40, 0.26), wrap, (0, 0, 0.55), edge=0.03, parent=whole)
    for turn in (0, 90):
        box((0.24, 1.42, 0.262), silk, (0, 0, 0.553), (0, 0, turn), edge=0.012, parent=whole)
        box((0.24, 1.32, 1.004), silk, (0, 0, 0.0), (0, 0, turn), edge=0.012, parent=whole)
    for turn in (20, 110, 200, 290, 65, 245):
        loop = [(0, 0, 0.70), (0.22, 0, 0.96), (0.52, 0, 1.00), (0.60, 0, 0.82), (0.36, 0, 0.72), (0.04, 0, 0.70)]
        a = math.radians(turn)
        rod([(x * math.cos(a), x * math.sin(a), z) for x, _, z in loop], 0.055, silk, whole)
    ball(0.12, silk, (0, 0, 0.78), parent=whole)


THINGS = {
    "phone": phone,
    "phone_gold": lambda: phone((0x2A0B1E, 0xFF7A3C, 0xFFD36B, 0xC02B6B), 0xC9A06A, 9),
    "laptop": laptop,
    "camera": camera,
    "can_red": can,
    "can_green": lambda: can(0x0F7A45, 0xF3E9B8, 2),
    "can_blue": lambda: can(0x1450A8, 0xF2F6FA, 6),
    "perfume": perfume,
    "perfume_rose": lambda: perfume(0xE88BA6, 0xE9C9BE),
    "watch": watch,
    "watch_gold": lambda: watch(0x14211C, 0xE0B665),
    "headphones": headphones,
    "headphones_red": lambda: headphones(0xC9302C, 0x1D1D20),
    "bag": bag,
    "bag_black": lambda: bag(0x202126, 0xD8B568),
    "ramen": ramen,
    "burger": burger,
    "boba": boba,
    "matcha": lambda: boba(0xDFE6B4, 0x7FA24A, 0x3E7A4B),
    "cone": cone,
    "lipstick": lipstick,
    "sofa": sofa,
    "sofa_green": lambda: sofa(0x3F7C6C),
    "pad": pad,
    "cat": cat,
    "gift": gift,
}


def stage():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = SAMPLES
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 10
    scene.cycles.transmission_bounces = 10
    scene.render.film_transparent = True
    scene.cycles.film_transparent_glass = False
    scene.render.resolution_x, scene.render.resolution_y = SIZE
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.35
    world = bpy.data.worlds.new("light")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.80, 0.88, 1.0, 1)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.55

    def light(at, size, power, colour):
        lamp = bpy.data.lights.new("lamp", "AREA")
        lamp.energy, lamp.size, lamp.color = power, size, colour
        o = bpy.data.objects.new("lamp", lamp)
        bpy.context.collection.objects.link(o)
        o.location = at
        o.rotation_euler = (Vector((0, 0, 0)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()

    light((-3.4, -3.2, 3.6), 2.4, 420, (1.0, 0.95, 0.88))
    light((3.8, -2.0, 1.6), 1.6, 190, (0.86, 0.93, 1.0))
    light((0.8, 3.6, 2.8), 2.0, 330, (1.0, 1.0, 1.0))
    light((0.0, -4.5, -1.6), 2.6, 60, (1.0, 0.98, 0.95))
    eye = bpy.data.cameras.new("eye")
    eye.lens = 90
    o = bpy.data.objects.new("eye", eye)
    bpy.context.collection.objects.link(o)
    o.location = (0, -7.0, 0.35)
    o.rotation_euler = (Vector((0, 0, 0)) - o.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = o


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[2:] or THINGS:
        stage()
        THINGS[name]()
        bpy.context.scene.render.filepath = str(out / f"{name}.png")
        bpy.ops.render.render(write_still=True)
        print(name, flush=True)


if __name__ == "__main__":
    main()
