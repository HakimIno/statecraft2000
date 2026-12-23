"""Clips for the video walls of the city, made with Blender's Python module.

    python build.py                          all of our own clips
    python build.py koi lotus                some of them
    python build.py --video ad.mp4 my_ad     a video file as the clip `my_ad`
    python build.py --video ad.mp4 my_ad --tall --start 3 --seconds 8

A clip is WIDE (16 by 9) or TALL (9 by 16), silent, and runs in a loop. It is
written to assets/runtime/screens as a `.reel`, which the client embeds when it is
built next. `--preview DIR` also saves a few frames as pictures. See
assets/README.md for the environment. It reads what Blender's own FFmpeg reads.
"""
import argparse
import math
import multiprocessing
import os
import random
import struct
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/runtime/screens"
# Matches `screens.rs`.
LONG, SHORT, RATE = 256, 144, 12
SECONDS = 6
LONGEST = 20
# A video that does not end as it began fades into its start.
FADE = 6


# The file: "REEL", then width, height, frames and frames per second as
# little-endian 16-bit numbers, then each frame in blocks of 4 by 4 (BC1).


def packed(pixels):
    """BC1 blocks of one frame, given as rows from the top of 8-bit RGB."""
    import numpy as np

    h, w, _ = pixels.shape
    blocks = pixels.reshape(h // 4, 4, w // 4, 4, 3).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 3).astype(np.float32)
    middle = blocks.mean(1, keepdims=True)
    apart = blocks - middle
    # The way in which the colours of a block differ most.
    spread = np.einsum("bik,bil->bkl", apart, apart) + np.eye(3) * 1e-3
    way = np.ones((len(blocks), 3, 1), np.float32)
    for _ in range(6):
        way = spread @ way
        way /= np.linalg.norm(way, axis=1, keepdims=True) + 1e-9
    along = (apart @ way)[..., 0]
    low, high = along.min(1, keepdims=True), along.max(1, keepdims=True)
    inset = (high - low) / 32
    ends = [middle[:, 0] + (e * way[..., 0]) for e in (high - inset, low + inset)]

    def short(colour):
        r, g, b = (np.clip(np.rint(colour[:, k] / 255 * top), 0, top).astype(np.uint32) for k, top in enumerate((31, 63, 31)))
        return r << 11 | g << 5 | b

    def long(code):
        parts = [(code >> 11) / 31, (code >> 5 & 63) / 63, (code & 31) / 31]
        return np.stack(parts, 1).astype(np.float32) * 255

    a, b = map(short, ends)
    # The first end is the greater number, or a block would have a hole.
    a, b = np.maximum(a, b), np.minimum(a, b)
    first, last = long(a), long(b)
    colours = np.stack([first, last, (2 * first + last) / 3, (first + 2 * last) / 3], 1)
    error = ((blocks[:, :, None] - colours[:, None]) ** 2).sum(-1)
    pick = error.argmin(-1).astype(np.uint32)
    pick[a == b] = 0
    bits = (pick << (2 * np.arange(16, dtype=np.uint32))).sum(1).astype(np.uint32)
    out = np.zeros(len(blocks), np.dtype([("a", "<u2"), ("b", "<u2"), ("bits", "<u4")]))
    out["a"], out["b"], out["bits"] = a, b, bits
    return out.tobytes()


def frame_pixels(bpy, path):
    import numpy as np

    image = bpy.data.images.load(str(path))
    w, h = image.size
    values = np.empty(w * h * 4, np.float32)
    image.pixels.foreach_get(values)
    bpy.data.images.remove(image)
    return np.rint(values.reshape(h, w, 4)[::-1, :, :3] * 255).astype(np.uint8)


def write(name, frames, preview):
    h, w, _ = frames[0].shape
    data = b"REEL" + struct.pack("<4H", w, h, len(frames), RATE)
    data += b"".join(map(packed, frames))
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{name}.reel").write_bytes(data)
    return f"{name:<14} {w} x {h}, {len(frames) / RATE:.1f} s, {len(data) >> 10} KiB"


def shoot(bpy, size, count, folder, start=1):
    """Render frames to files and read them."""
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.view_settings.view_transform = "Standard"
    frames = []
    for k in range(count):
        scene.frame_set(start + k)
        scene.render.filepath = str(Path(folder) / f"{k:04}.png")
        bpy.ops.render.render(write_still=True)
        frames.append(frame_pixels(bpy, scene.render.filepath))
    return frames


# Our own clips. Each sets up a scene and returns what moves it, given the
# share of the loop that has passed.


class Set:
    """Shorthands for a small scene that Cycles draws."""

    def __init__(self, bpy, back):
        self.bpy = bpy
        self.scene = bpy.context.scene
        world = bpy.data.worlds.new("back")
        world.use_nodes = True
        world.node_tree.nodes["Background"].inputs["Color"].default_value = (*linear(back), 1)
        self.scene.world = world

    def link(self, name, data):
        out = self.bpy.data.objects.new(name, data)
        self.scene.collection.objects.link(out)
        return out

    def paint(self, colour, rough=0.35, metal=0.0, shine=0.0):
        out = self.bpy.data.materials.new("paint")
        out.use_nodes = True
        shader = out.node_tree.nodes["Principled BSDF"]
        shader.inputs["Base Color"].default_value = (*linear(colour), 1)
        shader.inputs["Roughness"].default_value = rough
        shader.inputs["Metallic"].default_value = metal
        if shine:
            shader.inputs["Emission Color"].default_value = (*linear(colour), 1)
            shader.inputs["Emission Strength"].default_value = shine
        return out

    def mesh(self, name, points, faces, paint, smooth=True):
        data = self.bpy.data.meshes.new(name)
        data.from_pydata(points, [], faces)
        data.materials.append(paint)
        if smooth:
            data.polygons.foreach_set("use_smooth", [True] * len(data.polygons))
        return self.link(name, data)

    def ball(self, radius, paint, squash=1.0, steps=24):
        points, faces = [], []
        for i in range(steps // 2 + 1):
            t = math.pi * i / (steps // 2)
            points += [(radius * math.sin(t) * math.cos(2 * math.pi * k / steps), radius * math.sin(t) * math.sin(2 * math.pi * k / steps), radius * squash * math.cos(t)) for k in range(steps)]
        for i in range(steps // 2):
            faces += [(i * steps + k, (i + 1) * steps + k, (i + 1) * steps + (k + 1) % steps, i * steps + (k + 1) % steps) for k in range(steps)]
        return self.mesh("ball", points, faces, paint)

    def plane(self, size, z, paint):
        s = size / 2
        return self.mesh("plane", [(-s, -s, z), (s, -s, z), (s, s, z), (-s, s, z)], [(0, 1, 2, 3)], paint, False)

    def words(self, text, wide, paint, at, thick=0.04):
        """Lettering of a given width. Letters need about 30 pixels each."""
        data = self.bpy.data.curves.new("words", "FONT")
        fonts = Path(self.bpy.utils.system_resource("DATAFILES")) / "fonts"
        data.font = self.bpy.data.fonts.load(str(fonts / "Noto Sans CJK Regular.woff2"), check_existing=True)
        data.body, data.extrude, data.offset = text, thick, 0.008
        data.align_x = data.align_y = "CENTER"
        data.materials.append(paint)
        out = self.link("words", data)
        self.bpy.context.view_layer.update()
        data.size = wide / out.dimensions.x
        out.location = at
        return out

    def camera(self, at, to, lens=50):
        from mathutils import Vector

        data = self.bpy.data.cameras.new("camera")
        data.lens = lens
        out = self.link("camera", data)
        self.aim(out, at, to)
        self.scene.camera = out
        return out

    def aim(self, thing, at, to):
        from mathutils import Vector

        thing.location = at
        thing.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()

    def sun(self, way, power=3.0, colour=0xFFFFFF, soft=10):
        data = self.bpy.data.lights.new("sun", "SUN")
        data.energy, data.angle, data.color = power, math.radians(soft), linear(colour)
        out = self.link("sun", data)
        self.aim(out, (0, 0, 0), way)
        return out


def linear(colour):
    return tuple(((colour >> shift & 255) / 255) ** 2.2 for shift in (16, 8, 0))


TURN = 2 * math.pi


def koi(s):
    """Three koi circle over deep water."""
    s.scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (*linear(0x0E5A66), 1)
    s.camera((0, 0, 10), (0, 0, 0), 36)
    s.sun((0.4, 0.5, -1), 3.6, 0xFFF4DE)
    # Light that plays on the ground, moving round in a circle so that it loops.
    bottom = s.paint(0x0B6A78, 0.8)
    nodes, links = bottom.node_tree.nodes, bottom.node_tree.links
    place, move = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeMapping")
    cells, ramp = nodes.new("ShaderNodeTexVoronoi"), nodes.new("ShaderNodeValToRGB")
    cells.feature, cells.inputs["Scale"].default_value = "SMOOTH_F1", 0.9
    ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (*linear(0x07414F), 1), (*linear(0x39C2BC), 1)
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = 0.35, 1.0
    links.new(place.outputs["Object"], move.inputs["Vector"])
    links.new(move.outputs["Vector"], cells.inputs["Vector"])
    links.new(cells.outputs["Distance"], ramp.inputs["Fac"])
    links.new(ramp.outputs["Color"], nodes["Principled BSDF"].inputs["Base Color"])
    s.plane(40, -2.2, bottom)
    fish = []
    for k, (tone, spot, wide, deep, size) in enumerate([(0xF4F1EA, 0xE8431F, 3.7, 1.75, 1.0), (0xF08A1C, 0xF4F1EA, 2.4, 1.1, 0.85), (0xF4F1EA, 0x23272A, 4.5, 2.2, 0.72)]):
        skin, mark = s.paint(tone, 0.25), s.paint(spot, 0.25)
        rows, round_ = 26, 14
        faces = [(r * round_ + i, r * round_ + (i + 1) % round_, (r + 1) * round_ + (i + 1) % round_, (r + 1) * round_ + i) for r in range(rows - 1) for i in range(round_)]
        body = s.mesh("koi", [(0, 0, 0)] * (rows * round_ + 12), faces + [tuple(rows * round_ + 4 * q + i for i in range(4)) for q in range(3)], skin)
        body.data.materials.append(mark)
        patches = random.Random(k + 4)
        blots = [(patches.uniform(0.12, 0.8), patches.uniform(0.08, 0.16)) for _ in range(3)]
        for p in body.data.polygons:
            row, side = divmod(p.index, round_)
            on = p.index < (rows - 1) * round_ and any(abs(row / rows - c) < r for c, r in blots) and side < round_ * 0.55
            p.material_index = int(on)
        fish.append((body, wide, deep, size, k))

    def move_(t):
        a = TURN * t
        nodes_move = move.inputs["Location"]
        nodes_move.default_value = (0.8 * math.cos(a), 0.8 * math.sin(a), 0.6 * math.sin(a))
        for body, wide, deep, size, k in fish:
            points = []
            way = -1 if k == 1 else 1
            head = way * a + TURN * k / 3 + 0.6
            path = lambda b: (wide * math.cos(b), deep * math.sin(b))
            for r in range(26):
                q = r / 25
                b = head - way * q * 2.7 * size / math.hypot(wide * math.sin(head), deep * math.cos(head))
                x, y = path(b)
                dx, dy = -wide * math.sin(b) * way, deep * math.cos(b) * way
                n = math.hypot(dx, dy)
                dx, dy = dx / n, dy / n
                sway = 0.24 * size * q * q * math.sin(TURN * (6 * t - 1.1 * q) + k)
                x, y = x - dy * sway, y + dx * sway
                fat = size * 0.42 * (math.sin(math.pi * min(1, q * 0.94 + 0.06) ** 0.62) ** 0.8) + 0.02
                for i in range(14):
                    c = TURN * i / 14
                    points.append((x - dy * fat * math.cos(c), y + dx * fat * math.cos(c), -0.3 * k + fat * 0.9 * math.sin(c)))
                if r in (6, 25):
                    last = (x, y, dx, dy)
                    if r == 6:
                        breast = last
            x, y, dx, dy = last
            wag = 0.5 * math.sin(TURN * (6 * t - 1.25) + k)
            z = -0.3 * k
            tail = [(0, 0.06), (-0.95, 0.5 + wag * 0.3), (-0.7, wag * 0.3), (0, -0.06)]
            points += [(x + dx * u * size - dy * v * size, y + dy * u * size + dx * v * size, z) for u, v in tail]
            x, y, dx, dy = breast
            for e in (-1, 1):
                fin = [(0.1, 0.3), (-0.2, 0.95 + 0.1 * math.sin(a * 6)), (-0.5, 0.8), (-0.35, 0.3)]
                points += [(x + dx * u * size - dy * v * e * size, y + dy * u * size + dx * v * e * size, z) for u, v in fin]
            body.data.vertices.foreach_set("co", [c for p in points for c in p])
            body.data.update()

    return move_


def tea(s):
    """A can of tea spins among bubbles in front of bright rays."""
    s.camera((0, -9, 0.2), (0, 0, 0.1), 50)
    s.sun((0.5, 0.9, -0.7), 3.4)
    s.sun((-0.8, 0.5, 0.2), 1.6, 0xFFD9A0)
    rays = []
    for k in range(18):
        a, b = TURN * k / 18, TURN * (k + 0.5) / 18
        rays.append(((0, 0, 0), (14 * math.cos(a), 0, 14 * math.sin(a)), (14 * math.cos(b), 0, 14 * math.sin(b))))
    back = s.mesh("rays", [p for r in rays for p in r], [(3 * k, 3 * k + 1, 3 * k + 2) for k in range(18)], s.paint(0xFFC02E, 1, 0, 0.9), False)
    back.location = (0, 5, 0)
    s.mesh("wall", [(-20, 5.2, -12), (20, 5.2, -12), (20, 5.2, 12), (-20, 5.2, 12)], [(0, 1, 2, 3)], s.paint(0xF2641A, 1, 0, 0.8), False)
    can = s.bpy.data.objects.new("can", None)
    s.scene.collection.objects.link(can)
    steps = 40
    profile = [(0.0, -1.75), (0.78, -1.75), (0.92, -1.6), (0.92, 1.5), (0.76, 1.72), (0.72, 1.72), (0.7, 1.66), (0.0, 1.66)]
    points = [(r * math.cos(TURN * i / steps), r * math.sin(TURN * i / steps), z) for r, z in profile for i in range(steps)]
    faces = [(p * steps + i, p * steps + (i + 1) % steps, (p + 1) * steps + (i + 1) % steps, (p + 1) * steps + i) for p in range(len(profile) - 1) for i in range(steps)]
    tin = s.mesh("tin", points, faces, s.paint(0xDADFE0, 0.2, 1.0))
    tin.data.materials.append(s.paint(0x12805A, 0.25, 0.2))
    tin.data.materials.append(s.paint(0xF6F2E2, 0.3))
    for p in tin.data.polygons:
        if p.index // steps == 2:
            p.material_index = 1
    tin.parent = can
    for e in (0, math.pi):
        for text, size, z in (("青岚", 1.5, 0.45), ("QINGLAN", 1.2, -0.6)):
            w = s.words(text, size, s.paint(0xF6F2E2, 0.3, 0, 0.3), (0.98 * math.sin(e), -0.98 * math.cos(e), z), 0.02)
            w.rotation_euler = (math.pi / 2, 0, e)
            w.parent = can
    lots = random.Random(7)
    balls = []
    for k in range(26):
        tone = lots.choice([0xFFE9A8, 0x9BE3B8, 0xFFFFFF, 0xFF8A3C])
        ball = s.ball(lots.uniform(0.1, 0.34), s.paint(tone, 0.08))
        balls.append((ball, lots.uniform(-4.6, 4.6), lots.uniform(-1.5, 3), lots.random(), lots.choice((1, 1, 2)), lots.uniform(0, 6)))

    def move(t):
        back.rotation_euler = (0, TURN * t / 18 * 2, 0)
        can.rotation_euler = (0.16 * math.sin(TURN * t), 0.12 * math.cos(TURN * t), TURN * t)
        can.location = (0, 0, 0.14 * math.sin(TURN * t * 2))
        for ball, x, y, phase, fast, w in balls:
            up = (phase + t * fast) % 1
            ball.location = (x + 0.2 * math.sin(TURN * (t * 2) + w), y, -3.6 + 7.4 * up)

    return move


def homes(s):
    """Golden towers rise from the dark, for a builder of the game."""
    s.camera((0, -13, 5.2), (0, 0, 2.1), 44)
    s.sun((0.6, 0.7, -0.6), 2.4, 0xFFD08A)
    s.plane(80, 0, s.paint(0x0E1A33, 0.12))
    s.mesh("dusk", [(-40, 14, -2), (40, 14, -2), (40, 14, 30), (-40, 14, 30)], [(0, 1, 2, 3)], s.paint(0x16306B, 1, 0, 0.6), False)
    gold, glass = s.paint(0xF0B649, 0.22, 0.9), s.paint(0xFFD98A, 0.3, 0, 1.6)
    lots = random.Random(3)
    towers = []
    for k in range(34):
        x, y = lots.uniform(-9, 9), lots.uniform(0.5, 9)
        w, h = lots.uniform(0.5, 1.0), lots.uniform(1.2, 3.4) * (1.35 - abs(x) / 12)
        points, faces = [], []
        for z0, z1, e in [(0, 1, 0)]:
            points += [(a * w / 2, b * w / 2, z) for z in (z0, z1) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            faces += [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)]
        body = s.mesh("tower", points, faces, gold, False)
        body.location = (x, y, 0)
        body["high"] = h
        lines = []
        for j in range(5):
            z = 0.12 + 0.17 * j
            e = w / 2 + 0.01
            base = len(lines)
            lines += [(-e * 0.8, -e, z), (e * 0.8, -e, z), (e * 0.8, -e, z + 0.07), (-e * 0.8, -e, z + 0.07)]
        lit = s.mesh("lit", lines, [tuple(range(4 * j, 4 * j + 4)) for j in range(5)], glass, False)
        lit.parent = body
        towers.append((body, h, math.hypot(x, y) / 12))
    name = s.words("云龙地产", 6.0, s.paint(0xFFF3D0, 0.3, 0, 1.6), (0, -3.2, 4.0), 0.06)
    under = s.words("YUNLONG LAND", 5.2, s.paint(0xFFC861, 0.3, 0, 1.3), (0, -3.2, 2.75), 0.03)
    for w in (name, under):
        w.rotation_euler = (math.radians(82), 0, 0)
    camera = s.scene.camera

    def move(t):
        s.aim(camera, (2.2 * math.sin(TURN * t), -13, 4.6), (0, 0, 2.7))
        for body, h, far in towers:
            up = 0.5 - 0.5 * math.cos(TURN * (t - far * 0.35))
            body.scale = (1, 1, max(0.04, h * (0.15 + 0.85 * min(1, up * 1.5))))
        show = min(1, max(0, 1.8 * (0.5 - 0.5 * math.cos(TURN * t)) + 0.15))
        name.scale = (0.8 + 0.2 * show,) * 3
        name.location.z = 4.0 + 0.1 * math.sin(TURN * t)

    return move


def silk(s):
    """Bands of colour that flow like silk."""
    s.camera((0, 0, 10), (0, 0, 0), 36)
    s.sun((0.5, 0.6, -1), 3.0)
    s.sun((-0.9, -0.3, -0.5), 1.4, 0xB0C8FF)
    s.plane(60, -2.6, s.paint(0x3A1470, 0.6, 0, 0.4))
    tones = [0x2B1055, 0x6A1B9A, 0xD81B7A, 0xFF4F5E, 0xFF8A3D, 0xFFC84A, 0x35D0BA, 0x1787E0, 0x1F3FB8]
    along, across = 60, 5
    bands = []
    for k, tone in enumerate(tones):
        faces = [(r * across + i, r * across + i + 1, (r + 1) * across + i + 1, (r + 1) * across + i) for r in range(along - 1) for i in range(across - 1)]
        bands.append((s.mesh("band", [(0, 0, 0)] * (along * across), faces, s.paint(tone, 0.32, 0, 0.35)), k))

    def move(t):
        for band, k in bands:
            points = []
            for r in range(along):
                x = -7 + 14 * r / (along - 1)
                wave = 0.8 * math.sin(x * 0.55 + TURN * t + k * 0.5) + 0.4 * math.sin(x * 1.1 - TURN * 2 * t + k * 0.9)
                wide = 1.15 + 0.35 * math.sin(x * 0.8 + TURN * t + k)
                for i in range(across):
                    e = i / (across - 1) - 0.5
                    y = (k - 4) * 0.95 + wave + e * wide * 1.6
                    z = 0.9 * math.sin(x * 0.7 + e * 2.4 + TURN * t + k * 1.7) + 0.12 * k
                    points.append((x, y, z))
            band.data.vertices.foreach_set("co", [c for p in points for c in p])
            band.data.update()

    return move


def lotus(s):
    """A lotus opens and closes over green water. Tall."""
    s.camera((0, -9.5, 7.2), (0, 0, 1.0), 52)
    s.sun((0.3, 0.8, -0.8), 3.2, 0xFFF0E0)
    s.sun((-0.6, -0.4, -0.5), 1.0, 0xFFB0D8)
    s.plane(60, -0.6, s.paint(0x06352F, 0.08))
    petal = [s.paint(c, 0.4, 0, 0.18) for c in (0xF36FA8, 0xF88FBB, 0xFDB6D2, 0xFFD8E6)]
    leaf = s.paint(0x1F8A4C, 0.35)
    for x, y, r in ((-2.6, 2.2, 1.6), (2.8, 1.0, 1.4), (-1.8, -3.2, 1.3), (2.2, -3.8, 1.1), (0.6, 5.4, 1.9), (-3.0, 7.4, 1.5), (3.2, 7.0, 1.6)):
        ring = [(x + r * math.cos(TURN * k / 28), y + r * math.sin(TURN * k / 28), -0.5 + 0.06 * math.sin(k)) for k in range(1, 28)]
        s.mesh("pad", [(x, y, -0.56), *ring], [(0, k, k + 1) for k in range(1, 27)], leaf)
    heart = s.ball(0.42, s.paint(0xFFC93C, 0.5, 0, 0.6), 0.7)
    heart.location = (0, 0, 0.35)
    rows, wide = 9, 5
    petals = []
    for ring, (count, size) in enumerate([(12, 2.9), (10, 2.5), (8, 2.1), (6, 1.7)]):
        for k in range(count):
            faces = [(r * wide + i, r * wide + i + 1, (r + 1) * wide + i + 1, (r + 1) * wide + i) for r in range(rows - 1) for i in range(wide - 1)]
            petals.append((s.mesh("petal", [(0, 0, 0)] * (rows * wide), faces, petal[ring]), ring, TURN * (k + 0.5 * (ring % 2)) / count, size))
    lots = random.Random(2)
    sparks = [(s.ball(0.05, s.paint(0xFFE9A0, 0.5, 0, 5), 1, 10), lots.uniform(-2.6, 2.6), lots.uniform(-3, 3), lots.random()) for _ in range(22)]

    def move(t):
        open_ = 0.5 - 0.5 * math.cos(TURN * t)
        for thing, ring, a, size in petals:
            lean = (0.25 + 1.05 * open_) * (1 - 0.2 * ring) + 0.1
            points = []
            for r in range(rows):
                q = r / (rows - 1)
                # The petal curls back outward near its tip.
                bend = lean * (0.5 + 0.7 * q)
                out, up = 0.3 + size * q * math.sin(bend), size * q * math.cos(bend)
                w = size * 0.27 * math.sin(math.pi * min(1, q * 0.93 + 0.07) ** 0.8) + 0.01
                for i in range(wide):
                    e = 2 * i / (wide - 1) - 1
                    inward = 0.28 * w * e * e
                    o, v = out - inward, up + inward * 0.6
                    b = a + 0.12 * math.sin(TURN * t)
                    points.append((o * math.cos(b) - e * w * math.sin(b), o * math.sin(b) + e * w * math.cos(b), v))
            thing.data.vertices.foreach_set("co", [c for p in points for c in p])
            thing.data.update()
        for spark, x, y, phase in sparks:
            up = (phase + t) % 1
            spark.location = (x + 0.3 * math.sin(TURN * (t + phase)), y, -0.5 + 6.5 * up)

    return move


def dragon(s):
    """A golden dragon climbs in coils against red. Tall."""
    s.camera((0, -13, 0), (0, 0, 0), 50)
    s.sun((0.5, 0.9, -0.5), 3.4, 0xFFF0D0)
    s.sun((-0.9, 0.3, 0.2), 1.6, 0xFF9050)
    s.mesh("wall", [(-20, 7, -20), (20, 7, -20), (20, 7, 20), (-20, 7, 20)], [(0, 1, 2, 3)], s.paint(0xB01212, 1, 0, 0.75), False)
    gold, bright, horn = s.paint(0xFFB92E, 0.3, 0.3, 0.16), s.paint(0xFF7A1F, 0.4, 0, 0.5), s.paint(0xFFF0C0, 0.35, 0, 0.4)
    dark = s.paint(0x1A0A08, 0.2)
    lots = random.Random(5)
    clouds = []
    for _ in range(7):
        x, z, r = lots.uniform(-3, 3), lots.uniform(-6, 6), lots.uniform(0.5, 0.9)
        puff = s.paint(0xE0402C, 0.9, 0, 0.5)
        parts = [s.ball(r * q, puff, 0.6) for q in (1, 0.75, 0.7)]
        clouds.append((parts, x, z, r, lots.choice((-1, 1))))
    rows, sides = 170, 12
    faces = [(r * sides + i, r * sides + (i + 1) % sides, (r + 1) * sides + (i + 1) % sides, (r + 1) * sides + i) for r in range(rows - 1) for i in range(sides)]
    body = s.mesh("dragon", [(0, 0, 0)] * (rows * sides), faces, gold)
    spikes = s.mesh("spikes", [(0, 0, 0)] * (3 * rows), [(3 * r, 3 * r + 1, 3 * r + 2) for r in range(rows)], bright, False)
    pitch, top, low = 3.6, 2.3, -7.6
    # The head looks along its own x, with z on top.
    head = s.bpy.data.objects.new("head", None)
    s.scene.collection.objects.link(head)

    def part(thing, at, scale=(1, 1, 1), turn=(0, 0, 0)):
        thing.location, thing.scale, thing.rotation_euler, thing.parent = at, scale, turn, head

    def spike(at, to, wide, paint):
        from mathutils import Vector

        a, b = Vector(at), Vector(to)
        way = (b - a).normalized()
        side = way.cross(Vector((0.3, 0.9, 0.2))).normalized()
        over = way.cross(side)
        rim = [a + side * wide * math.cos(TURN * k / 7) + over * wide * math.sin(TURN * k / 7) for k in range(7)]
        s.mesh("spike", [*rim, b], [(k, (k + 1) % 7, 7) for k in range(7)], paint).parent = head

    part(s.ball(0.78, gold), (0, 0, 0), (1.15, 1, 0.92))
    part(s.ball(0.56, gold), (0.95, 0, 0.02), (1.25, 0.95, 0.62))
    part(s.ball(0.5, gold), (0.72, 0, -0.5), (1.3, 0.8, 0.3), (0, 0.28, 0))
    part(s.ball(0.42, bright), (0.85, 0, -0.28), (1.2, 0.8, 0.3), (0, 0.15, 0))
    for e in (-1, 1):
        part(s.ball(0.24, horn), (0.5, e * 0.5, 0.45))
        part(s.ball(0.13, dark), (0.66, e * 0.58, 0.5))
        part(s.ball(0.15, bright), (1.5, e * 0.24, 0.2))
        spike((-0.1, e * 0.42, 0.55), (-1.25, e * 0.95, 1.65), 0.17, horn)
        spike((-0.55, e * 0.62, 1.0), (-0.55, e * 1.15, 1.6), 0.09, horn)
        spike((1.45, e * 0.3, 0.05), (1.0, e * 1.7, 0.5), 0.06, bright)
        for k in range(4):
            spike((-0.3 - 0.12 * k, e * (0.6 - 0.04 * k), 0.25 - 0.3 * k), (-1.5 - 0.1 * k, e * (1.15 - 0.1 * k), 0.55 - 0.42 * k), 0.2, bright)
        for k in range(3):
            spike((0.75 + 0.27 * k, e * 0.36, -0.12), (0.78 + 0.27 * k, e * 0.36, -0.42), 0.07, horn)

    def spine(z, a):
        r = 1.65 + 0.2 * math.sin(z * 0.9)
        b = TURN * z / pitch - a
        return (r * math.cos(b), r * math.sin(b), z)

    def move(t):
        from mathutils import Matrix, Vector

        # Sliding down one coil looks like climbing, and ends as it began.
        a = TURN * t
        points, comb = [], []
        for r in range(rows):
            z = low + (top - low) * r / (rows - 1)
            p, q = Vector(spine(z, a)), Vector(spine(z + 0.05, a))
            way = (q - p).normalized()
            out = Vector((p.x, p.y, 0)).normalized()
            up = way.cross(out).normalized()
            fat = 0.52 + 0.05 * math.sin(r * 1.4)
            for i in range(sides):
                c = TURN * i / sides
                points.append(p + out * math.cos(c) * fat + up * math.sin(c) * fat)
            tip = p + (out * 0.35 - up * 0.95).normalized() * (0.95 if r % 3 == 0 else 0.55)
            comb += [p + (out * 0.35 - up * 0.95).normalized() * 0.45 - way * 0.12, tip + way * 0.1, p + (out * 0.35 - up * 0.95).normalized() * 0.45 + way * 0.16]
        # It looks where it climbs, turned a little toward the street.
        z = way * 0.35 + Vector((0, 0, 1))
        ahead = (way + Vector((0, -0.55, 0.1))).normalized()
        side = z.cross(ahead).normalized()
        head.matrix_world = Matrix((ahead, side, ahead.cross(side))).transposed().to_4x4()
        head.location = p + ahead * 0.35
        body.data.vertices.foreach_set("co", [c for p in points for c in p])
        body.data.update()
        spikes.data.vertices.foreach_set("co", [c for p in comb for c in p])
        spikes.data.update()
        for parts, x, z, r, way in clouds:
            drift = x + way * 0.5 * math.sin(TURN * t)
            for k, part in enumerate(parts):
                part.location = (drift + (0, -0.8, 0.8)[k] * r, 5.2, z - (0, 0.15, 0.2)[k] * r)

    return move


# Each clip, whether it is tall, and the samples it takes to look clean.
CLIPS = {koi: False, tea: False, homes: False, silk: False, lotus: True, dragon: True}


def make(job):
    name, options = job
    import bpy

    quiet, loud = os.open(os.devnull, os.O_WRONLY), os.dup(1)
    os.dup2(quiet, 1)
    try:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        with tempfile.TemporaryDirectory() as folder:
            if options.video:
                frames = film(bpy, options, folder)
            else:
                bpy.ops.preferences.addon_enable(module="cycles")
                clip = next(c for c in CLIPS if c.__name__ == name)
                size = (SHORT, LONG) if CLIPS[clip] else (LONG, SHORT)
                scene = bpy.context.scene
                move = clip(Set(bpy, 0x000000))
                scene.render.engine = "CYCLES"
                scene.cycles.samples, scene.cycles.use_denoising = 10, True
                scene.cycles.max_bounces = 3
                scene.render.use_persistent_data = True
                scene.render.threads_mode, scene.render.threads = "FIXED", options.threads
                frames = []
                count = RATE * SECONDS
                for k in range(count) if not options.quick else range(0, count, count // 4):
                    move(k / count)
                    frames += shoot(bpy, size, 1, folder, k + 1)
        if options.preview:
            save_preview(bpy, name, frames, options.preview)
        line = f"{name}: preview only" if options.quick else write(name, frames, options.preview)
    finally:
        os.dup2(loud, 1)
        os.close(quiet)
        os.close(loud)
    return line


def save_preview(bpy, name, frames, folder):
    """Four frames of the loop side by side."""
    import numpy as np

    picked = np.concatenate([frames[len(frames) * k // 4] for k in range(4)], 1)
    h, w, _ = picked.shape
    image = bpy.data.images.new("preview", w, h)
    values = np.ones((h, w, 4), np.float32)
    values[..., :3] = picked[::-1] / 255
    image.pixels.foreach_set(values.ravel())
    image.filepath_raw, image.file_format = str(Path(folder).resolve() / f"{name}.png"), "PNG"
    image.save()


def film(bpy, options, folder):
    """The frames of a video file, cut to fill the shape."""
    import numpy as np

    path = str(Path(options.video).resolve())
    source = bpy.data.movieclips.load(path)
    (w, h), rate, length = source.size, source.fps, source.frame_duration
    if not w or not h or not rate:
        raise SystemExit(f"{path}: Blender cannot read this video")
    size = (SHORT, LONG) if options.tall else (LONG, SHORT)
    scene = bpy.context.scene
    strip = scene.sequence_editor_create().strips.new_movie("film", path, 1, 1, fit_method="FILL")
    scene.render.resolution_x, scene.render.resolution_y = size
    # Fill the picture and lose the edges, whatever shape the film has.
    zoom = max(size[0] / w, size[1] / h)
    strip.transform.scale_x = strip.transform.scale_y = zoom
    first = round(options.start * rate)
    whole = min((length - first) / rate, options.seconds or SECONDS, LONGEST)
    count = int(whole * RATE)
    if count < 2:
        raise SystemExit(f"{path}: nothing left after {options.start} seconds")
    fade = min(FADE, count // 3)
    frames = []
    for k in range(count):
        frames += shoot(bpy, size, 1, folder, 1 + first + round(k * rate / RATE))
    # The end fades into what comes before the start, or into the start itself.
    for k in range(fade):
        part = (k + 1) / (fade + 1)
        a, b = frames[count - fade + k].astype(np.float32), frames[0].astype(np.float32)
        frames[count - fade + k] = np.rint(a * (1 - part) + b * part).astype(np.uint8)
    return frames


def fresh(path):
    # Importing bpy adds Blender's script folders to the path. See the buildings.
    sys.path[:] = path


def main():
    path = list(sys.path)
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--video", metavar="FILE", help="make the clip from a video file")
    parser.add_argument("--tall", action="store_true", help="9 by 16, for upright video walls")
    parser.add_argument("--start", type=float, default=0.0, help="seconds to skip")
    parser.add_argument("--seconds", type=float, default=0.0, help=f"length, {SECONDS} unless given and at most {LONGEST}")
    parser.add_argument("--preview", metavar="DIR")
    parser.add_argument("--quick", action="store_true", help="four frames for the preview, without writing the clip")
    parser.add_argument("--jobs", type=int, default=3)
    options = parser.parse_args()
    known = [c.__name__ for c in CLIPS]
    if options.video:
        if len(options.names) != 1 or not options.names[0].isidentifier():
            parser.error("--video needs one name for the clip, in letters, digits and _")
        if options.names[0] in known:
            parser.error(f"{options.names[0]} is a clip of our own")
    elif unknown := [n for n in options.names if n not in known]:
        parser.error(f"unknown: {', '.join(unknown)}. Clips: {', '.join(known)}")
    if options.preview:
        Path(options.preview).mkdir(parents=True, exist_ok=True)
    wanted = options.names or known
    options.jobs = min(options.jobs, len(wanted))
    options.threads = max(1, (os.cpu_count() or 2) // options.jobs)
    with multiprocessing.get_context("spawn").Pool(options.jobs, fresh, (path,)) as pool:
        for line in pool.imap_unordered(make, [(n, options) for n in wanted], chunksize=1):
            print(line, flush=True)


if __name__ == "__main__":
    main()
