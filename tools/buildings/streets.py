"""What stands beside the roads of each country: lamps, traffic lights, signs, bus
stops, benches and bins.

The origin is where a thing stands on the ground, and the road lies toward the
front (-Y). Whoever drives by on the near side comes from the right where traffic
keeps to the right, and from the left elsewhere: lights and signs look that way.
The client finds the origin again from the bounds, so nothing needs to lie evenly
about it.
"""
import math

import bpy
from mathutils import Vector

from details import cloth_glyph, glyph
from kit import DARK, OAK, STEEL, UP, WHITE, Finish, Frame, rect, rounded

# Glows after dark, and looks like frosted glass by day.
LAMP = Finish("lamp", 0xFFE9C4)
COOL_LAMP = Finish("lamp", 0xF4F3EA)
# The lenses of a traffic light, which the client lights in turn.
RED_LENS, AMBER_LENS, GREEN_LENS = (Finish(f"lamp.{k}", c) for k, c in (("red", 0xFF2A1C), ("amber", 0xFFB012), ("green", 0x19F09A)))
WAIT, WALK = Finish("lamp.wait", 0xFF3524), Finish("lamp.walk", 0x2BF08F)

BOLT = Finish("smooth", 0x9BA1A4)
GALVANISED = Finish("smooth", 0xA4ABAE)
SILVER = Finish("smooth", 0xC3C8CA)
CHARCOAL = Finish("smooth", 0x33383C)
BLACK = Finish("smooth", 0x1B1E20)
IRON = Finish("smooth", 0x2B302E)
UMBER = Finish("smooth", 0x4A3D33)
SNOW = Finish("smooth", 0xF1F0EB)
RED = Finish("smooth", 0xC6281F)
DEEP_RED = Finish("smooth", 0x9E1B17)
GOLD = Finish("smooth", 0xD6A53C)
BLUE = Finish("smooth", 0x1C56A8)
GREEN = Finish("smooth", 0x146B45)
PARK_GREEN = Finish("smooth", 0x24483A)
YELLOW = Finish("smooth", 0xF0BE1E)
TEAK = Finish("wood", 0xA8784A)
CEDAR = Finish("wood", 0xC09468)
GRANITE = Finish("granite", 0xB5B1A9)
TILE = Finish("tiles", 0x4C5156)

LEFT = ("japan", "singapore")


def comes(country):
    """The side that drivers on the near side come from, along X."""
    return -1 if country in LEFT else 1


# Solids


def hull(m, rings, finish, smooth=True, caps=True):
    """A skin over rings of equally many points. Faces look away from its middle."""
    count = len(rings[0])
    rings = [[Vector(p) for p in ring] for ring in rings]
    middles = [sum(ring, Vector()) / count for ring in rings]
    points = [p for ring in rings for p in ring]
    faces = []
    for k in range(len(rings) - 1):
        for i in range(count):
            j = (i + 1) % count
            quad = [k * count + i, k * count + j, (k + 1) * count + j, (k + 1) * count + i]
            a, b, c, d = (points[q] for q in quad)
            normal = (c - a).cross(d - b)
            out = (a + b + c + d) / 4 - (middles[k] + middles[k + 1]) / 2
            faces.append(quad if normal.dot(out) >= 0 else quad[::-1])
    m.mesh(points, faces, finish, smooth)
    if caps:
        for ring, middle, other in ((rings[0], middles[0], middles[1]), (rings[-1], middles[-1], middles[-2])):
            normal = sum((a.cross(b) for a, b in zip(ring, ring[1:] + ring[:1])), Vector())
            m.face(ring if normal.dot(middle - other) >= 0 else ring[::-1], finish)


def bend(a, b, c, steps=8):
    """Points from `a` to `c` that lean toward `b`."""
    a, b, c = Vector(a), Vector(b), Vector(c)
    return [a.lerp(b, t).lerp(b.lerp(c, t), t) for t in (k / steps for k in range(steps + 1))]


def taper(m, path, r0, r1, finish, steps=10):
    """A pipe that grows thinner along its way."""
    path = [Vector(p) for p in path]
    rings = []
    for i, p in enumerate(path):
        way = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        side = way.cross(UP if abs(way.z) < 0.9 else Vector((1, 0, 0))).normalized()
        over = side.cross(way)
        r = r0 + (r1 - r0) * i / (len(path) - 1)
        rings.append([p + (side * math.cos(a) + over * math.sin(a)) * r for a in (2 * math.pi * k / steps for k in range(steps))])
    hull(m, rings, finish)


def shaft(m, high, r0, r1, finish, foot=None, steps=12, door=True):
    """A tapered pole on a bolted plate, with a collar and the door to its fuses."""
    foot = foot or finish
    m.box(0, 0, 0, 3.6 * r0 + 0.08, 3.6 * r0 + 0.08, 0.035, GALVANISED)
    reach = 1.45 * r0 + 0.02
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.cylinder(sx * reach, sy * reach, 0.03, 0.085, 0.02, BOLT, 6)
    m.lathe(0, 0, [(1.5 * r0, 0.03), (1.5 * r0, 0.12), (1.18 * r0, 0.3), (1.04 * r0, 0.36)], foot, steps)
    m.lathe(0, 0, [(r0, 0.33), (r0 + (r1 - r0) * 0.16, high * 0.16)], foot, steps)
    m.lathe(0, 0, [(r0 * 1.12, high * 0.16), (r0 * 1.12, high * 0.16 + 0.07)], GALVANISED, steps)
    m.lathe(0, 0, [(r0 + (r1 - r0) * 0.16, high * 0.16), (r1, high), (0, high + r1 * 0.5)], finish, steps)
    if door:
        f = Frame((0, 0.9 * r0, 0), 180)
        m.bar(f, -0.5 * r0, 0.5 * r0, 0.5, 0.86, 0, 0.022, foot)
        m.bar(f, 0.3 * r0, 0.42 * r0, 0.64, 0.7, 0.02, 0.034, BOLT)


def led(m, at, way, long, wide, finish, lamp=COOL_LAMP, thick=0.085, reach=0.0, glow="ffe3ba"):
    """A flat street light: a slim body with cooling fins and a panel of light below.
    `way` is where it points."""
    at, way = Vector(at), Vector(way).normalized()
    side = way.cross(UP).normalized()
    up = side.cross(way)
    rings = []
    for t, w, h in ((0, 0.34, 0.75), (0.1, 0.5, 0.95), (0.24, 0.94, 1.0), (0.7, 1.0, 0.8), (0.93, 0.86, 0.5), (1, 0.6, 0.28)):
        p, w, h = at + way * (long * t), wide * w / 2, thick * h
        section = ((-w, 0), (-w * 0.98, h * 0.45), (-w * 0.62, h), (w * 0.62, h), (w * 0.98, h * 0.45), (w, 0))
        rings.append([p + side * a + up * b for a, b in section])
    hull(m, rings, finish)
    # The panel of light, a little below the body, in a slim frame.
    low = -0.006
    corners = lambda a, b, w, n: [at + way * (long * t) + side * (s * wide * w) + up * n for t, s in ((a, -1), (a, 1), (b, 1), (b, -1))]
    panel = corners(0.28, 0.9, 0.38, low)
    m.face(panel if (panel[1] - panel[0]).cross(panel[2] - panel[1]).z < 0 else panel[::-1], lamp)
    for k in range(5):
        t = 0.3 + 0.09 * k
        a, b = (at + way * (long * t) + side * (s * wide * 0.27) + up * (thick * 0.97) for s in (-1, 1))
        m.tube([a, b], 0.012, finish, 4)
    if reach:
        middle = at + way * long * 0.6
        m.mark(f"lamp {reach:g} {glow}", middle.x, middle.y, middle.z)


def far(m, w, d, high):
    """What stands for it from afar, though the client never draws it there."""
    m.far.append(("wall", 0, 0, w, d, 0, high))


# Lettering and faces of signs


def write(m, f, u, v, high, text, ink, n=0.0, wide=None):
    """Real letters, `high` metres tall and with their middle at `u` and `v`, no wider
    than `wide`."""
    curve = bpy.data.curves.new("text", "FONT")
    curve.body, curve.size, curve.resolution_u = text, 1.0, 3 if high >= 0.2 and len(text) < 4 else 1
    thing = bpy.data.objects.new("text", curve)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    points = [v.co.copy() for v in mesh.vertices]
    faces = [list(p.vertices) for p in mesh.polygons]
    bpy.data.objects.remove(thing)
    low = [min(p[a] for p in points) for a in (0, 1)]
    top = [max(p[a] for p in points) for a in (0, 1)]
    size = high / (top[1] - low[1])
    if wide:
        size = min(size, wide / (top[0] - low[0]))
    middle = [(a + b) / 2 for a, b in zip(low, top)]
    out = [f.at(u + (p.x - middle[0]) * size, v + (p.y - middle[1]) * size, n) for p in points]
    turned = []
    for face in faces:
        a, b, c = (out[i] for i in face[:3])
        turned.append(face if (b - a).cross(c - b).dot(f.n) >= 0 else face[::-1])
    m.mesh(out, turned, ink)


def flat(m, f, points, finish, n):
    """A plain shape on a wall, given anticlockwise as `(u, v)`."""
    m.face([f.at(u, v, n) for u, v in points], finish)


def disc(u, v, r, steps=20, turn=0.0):
    return [(u + r * math.cos(turn + 2 * math.pi * k / steps), v + r * math.sin(turn + 2 * math.pi * k / steps)) for k in range(steps)]


def soft(u, v, w, h, r=0.03):
    return rounded(u, v, w, h, r, 3)


def plate(m, f, points, finish, back=SILVER, thick=0.02, n=0.0):
    """A sheet of metal in some outline, with its grey back."""
    front = [f.at(u, v, n + thick) for u, v in points]
    rear = [f.at(u, v, n) for u, v in points]
    m.face(front, finish)
    m.face(rear[::-1], back)
    count = len(points)
    for i in range(count):
        j = (i + 1) % count
        m.face([rear[i], rear[j], front[j], front[i]], back)


def walker(m, f, u, v, s, ink, n):
    """Someone who walks, for signs: a head, a body, two legs and two arms."""
    flat(m, f, disc(u, v + 0.41 * s, 0.085 * s, 10), ink, n)
    limb = lambda a, b, w: flat(m, f, ribbon(a, b, w), ink, n)

    def ribbon(a, b, w):
        a, b = Vector(a), Vector(b)
        way = (b - a).normalized() * w / 2
        side = Vector((-way.y, way.x))
        quad = [a - side, b - side, b + side, a + side]
        return [(u + p.x * s, v + p.y * s) for p in quad]

    limb((0.0, 0.3), (-0.02, 0.0), 0.15)
    limb((-0.02, 0.03), (0.15, -0.42), 0.085)
    limb((-0.02, 0.03), (-0.17, -0.42), 0.085)
    limb((0.02, 0.27), (0.19, 0.05), 0.06)
    limb((-0.01, 0.27), (-0.19, 0.08), 0.06)


def arrow(m, f, u, v, s, ink, n, turn=0.0):
    """An arrow that points up, or `turn` degrees to the left of that."""
    a = math.radians(turn)
    spin = lambda x, y: (u + s * (x * math.cos(a) - y * math.sin(a)), v + s * (x * math.sin(a) + y * math.cos(a)))
    flat(m, f, [spin(*p) for p in ((-0.07, -0.5), (0.07, -0.5), (0.07, 0.12), (-0.07, 0.12))], ink, n)
    flat(m, f, [spin(*p) for p in ((-0.24, 0.1), (0.24, 0.1), (0.0, 0.5))], ink, n)


# Traffic lights


def lens(m, f, u, v, r, finish, n, hood):
    """A round light under its hood."""
    flat(m, f, disc(u, v, r, 18), finish, n + 0.012)
    m.mesh(*tunnel(f, u, v, r * 1.12, n, hood), BLACK, True)


def tunnel(f, u, v, r, n, deep, steps=10):
    """A visor over the upper part of a round light, seen from both sides."""
    points, faces = [], []
    for k in range(steps + 1):
        a = math.radians(-25 + 230 * k / steps)
        # It is cut back below.
        reach = deep * (0.45 + 0.55 * max(math.sin(a), 0.0) ** 0.6)
        points += [f.at(u + r * math.cos(a), v + r * math.sin(a), n), f.at(u + r * math.cos(a), v + r * math.sin(a), n + reach)]
    for k in range(steps):
        a, b, c, d = 2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2
        faces += [[a, b, c, d], [d, c, b, a]]
    return points, faces


def head(m, f, u, v, upright, body, order=(RED_LENS, AMBER_LENS, GREEN_LENS), r=0.15, board=None, hood=0.24, n=0.0):
    """Three lights in a case around `u` and `v`. The first is above, or to the left
    for whoever sees it."""
    pitch = 2.45 * r
    long = pitch * len(order) + 0.06
    w, h = (2.6 * r, long) if upright else (long, 2.6 * r)
    if board:
        plate(m, f, soft(u, v, w + 0.26, h + 0.26, 0.09), board, BLACK, 0.015, n + 0.03)
    plate(m, f, soft(u, v, w, h, 0.07), body, body, 0.17, n)
    for k, finish in enumerate(order):
        off = pitch * ((len(order) - 1) / 2 - k)
        at = (u, v + off) if upright else (u - off, v)
        lens(m, f, *at, r, finish, n + 0.17, hood)


def crossing_light(m, f, u, v, body, n=0.0):
    """The lights for people on foot: one who waits over one who walks."""
    plate(m, f, soft(u, v, 0.34, 0.7, 0.04), body, body, 0.15, n)
    for dv, finish in ((0.17, WAIT), (-0.17, WALK)):
        flat(m, f, soft(u, v + dv, 0.27, 0.27, 0.02), Finish("smooth", 0x0E1011), n + 0.155)
        if finish is WAIT:
            flat(m, f, disc(u, v + dv + 0.085, 0.024, 8), finish, n + 0.16)
            flat(m, f, rect(u, v + dv - 0.015, 0.06, 0.12), finish, n + 0.16)
            for s in (-1, 1):
                flat(m, f, rect(u + s * 0.017, v + dv - 0.092, 0.024, 0.06), finish, n + 0.16)
        else:
            walker(m, f, u, v + dv, 0.23, finish, n + 0.16)
        m.bar(f, u - 0.16, u + 0.16, v + dv + 0.14, v + dv + 0.152, n + 0.15, n + 0.27, body)


def button(m, f, body):
    m.bar(f, -0.07, 0.07, 1.0, 1.26, 0.08, 0.17, body, back=True)
    flat(m, f, disc(0, 1.09, 0.035, 10), SILVER, 0.175)


# Lamps


def knot(m, x, y, z, s=1.0):
    """A Chinese knot of red cord with a tassel, seen from both ends of the street."""
    f = Frame((x, y, z), 90)
    at = lambda u, v, n=0.0: f.at(u * s, v * s, n)
    for k in range(5):
        a = -0.24 + 0.12 * k
        # Two rows of cords that cross in a diamond.
        for flip in (-1, 1):
            p, q = ((a - 0.24) * 0.7, (a + 0.24) * 0.7), ((a + 0.24) * 0.7, (a - 0.24) * 0.7)
            m.tube([at(flip * p[0], p[1], 0.012 * flip), at(flip * q[0], q[1], 0.012 * flip)], 0.024 * s, RED, 5)
    for u, v in ((-0.37, 0), (0.37, 0), (-0.2, 0.2), (0.2, 0.2), (-0.2, -0.2), (0.2, -0.2)):
        m.tube([at(u + 0.07 * math.cos(2 * math.pi * k / 8), v + 0.07 * math.sin(2 * math.pi * k / 8)) for k in range(9)], 0.018 * s, RED, 4)
    for v, r in ((0.4, 0.05), (-0.42, 0.055)):
        m.lathe(x, y, [(0, z + (v - 0.05) * s), (r * s, z + v * s), (0, z + (v + 0.05) * s)], GOLD, 8)
    m.lathe(x, y, [(0.02 * s, z - 0.47 * s), (0.06 * s, z - 0.52 * s), (0.075 * s, z - 0.95 * s), (0, z - 0.95 * s)], RED, 10)


def red_lantern(m, x, y, z, r=0.27):
    """A round lantern of red silk on bamboo ribs. `z` is where it hangs from."""
    high = 1.5 * r
    middle = z - 0.16 - high / 2
    glow = Finish("lamp", 0xF0321E)
    profile = [(r * (0.42 + 0.58 * math.cos(a) ** 0.8), middle + high / 2 * math.sin(a) / math.sin(1.35)) for a in (-1.35 + 2.7 * k / 8 for k in range(9))]
    m.lathe(x, y, profile, glow, 16)
    for k in range(8):
        a = math.pi * k / 4
        m.tube([(x + (q + 0.004) * math.cos(a), y + (q + 0.004) * math.sin(a), h) for q, h in profile[::2]], 0.007, GOLD, 4)
    for low in (middle - high / 2 - 0.05, middle + high / 2 - 0.01):
        m.lathe(x, y, [(0, low), (r * 0.47, low), (r * 0.47, low + 0.06), (0, low + 0.06)], GOLD, 14)
    m.tube([(x, y, z), (x, y, middle + high / 2)], 0.01, GOLD, 4)
    m.lathe(x, y, [(0.03, middle - high / 2 - 0.05), (0.045, middle - high / 2 - 0.14), (0.055, middle - high / 2 - 0.42), (0, middle - high / 2 - 0.42)], GOLD, 8)


def banner(m, x, y, z, w, h, cloth, ink, bar, marks=3, second=None):
    """A long cloth on two rods beside a pole, which looks along the street."""
    f = Frame((x, y, z), 90)
    side = 1 if y >= 0 else -1
    # In this frame `u` runs along +Y. The sheet hangs away from the pole.
    a, b = side * 0.05, side * (0.05 + w)
    for v in (0.0, h):
        m.tube([f.at(-side * 0.06, v, 0), f.at(side * (w + 0.12), v, 0)], 0.016, bar, 6)
    held = (side * 0.05, h)
    m.cloth(f, a, b, 0.02, h - 0.02, cloth, "banner", 0.0, held)
    if second:
        for n in (-0.004, 0.004):
            m.cloth(f, a, b, 0.02, h * 0.24, second, "banner", n, held)
    size = w * 0.56
    for k in range(marks):
        cloth_glyph(m, f, side * (0.05 + w / 2), h - (k + 1) * size * 1.35 - 0.06, size, ink, held)


def china_lamp(m):
    """White poles with an arm like a wing and a red knot below it."""
    shaft(m, 7.4, 0.105, 0.06, SNOW, SILVER)
    taper(m, bend((0, 0, 6.5), (0, -0.25, 7.75), (0, -1.75, 7.92)), 0.052, 0.036, SNOW)
    # A second tube below the first, like the strut of a wing, and a gilt cloud.
    taper(m, bend((0, 0, 5.8), (0, -0.55, 6.9), (0, -1.3, 7.72)), 0.026, 0.018, GOLD, 8)
    m.lathe(0, 0, [(0.075, 6.42), (0.11, 6.5), (0.075, 6.6)], GOLD, 12)
    m.lathe(0, 0, [(0.07, 7.36), (0.1, 7.44), (0.04, 7.6), (0, 7.78)], GOLD, 10)
    led(m, (0, -1.62, 7.89), (0, -1, 0.06), 0.82, 0.32, SNOW, reach=17)
    m.tube([(0, 0, 5.32), (0, -0.62, 5.32)], 0.018, GOLD, 6)
    knot(m, 0, -0.42, 4.78, 0.95)
    far(m, 0.3, 0.3, 7.4)


def china_lamp_tall(m):
    """For avenues: a tall lamp with an arm to each side and lanterns on a crossbar."""
    shaft(m, 10.6, 0.15, 0.075, SNOW, SILVER, steps=14)
    taper(m, bend((0, 0, 9.4), (0, -0.3, 11.0), (0, -2.9, 11.1), 10), 0.07, 0.042, SNOW)
    taper(m, bend((0, 0, 8.1), (0, 0.2, 8.95), (0, 1.35, 9.02)), 0.052, 0.036, SNOW)
    taper(m, bend((0, 0, 8.7), (0, -0.7, 9.9), (0, -1.9, 10.85)), 0.03, 0.02, GOLD, 8)
    for z, r in ((9.35, 0.135), (8.05, 0.14), (5.6, 0.15)):
        m.lathe(0, 0, [(r * 0.75, z - 0.09), (r, z), (r * 0.75, z + 0.1)], GOLD, 14)
    m.lathe(0, 0, [(0.085, 10.55), (0.13, 10.66), (0.05, 10.9), (0, 11.25)], GOLD, 12)
    led(m, (0, -2.72, 11.08), (0, -1, 0.05), 0.98, 0.38, SNOW, reach=23)
    led(m, (0, 1.2, 8.99), (0, 1, 0.05), 0.66, 0.28, SNOW)
    # Two lanterns, one over the other, on each side.
    for s in (-1, 1):
        taper(m, bend((0, 0, 5.6), (0, s * 0.35, 5.95), (0, s * 0.72, 5.72)), 0.026, 0.02, GOLD, 8)
        red_lantern(m, 0, s * 0.72, 5.7, 0.25)
    far(m, 0.4, 0.4, 10.6)


def china_lantern(m):
    """A palace lantern: six panes under a small roof, on a post with a stone foot."""
    m.box(0, 0, 0, 0.46, 0.46, 0.42, GRANITE)
    m.box(0, 0, 0.42, 0.36, 0.36, 0.08, GRANITE)
    m.lathe(0, 0, [(0.085, 0.5), (0.06, 0.62), (0.048, 0.8), (0.045, 2.55), (0.07, 2.62), (0.1, 2.68)], UMBER, 10)
    six = lambda r, z: [(r * math.cos(math.radians(60 * k + 30)), r * math.sin(math.radians(60 * k + 30)), z) for k in range(6)]
    hull(m, [six(0.12, 2.66), six(0.21, 2.74), six(0.21, 2.79)], DEEP_RED, False)
    hull(m, [six(0.185, 2.79), six(0.235, 3.27)], LAMP, False, False)
    for k in range(6):
        a, b = Vector(six(0.19, 2.79)[k]), Vector(six(0.24, 3.27)[k])
        c, d = Vector(six(0.19, 2.79)[(k + 1) % 6]), Vector(six(0.24, 3.27)[(k + 1) % 6])
        m.tube([a, b], 0.014, DEEP_RED, 5)
        # The lattice of a pane: a frame within the frame.
        lay = lambda s, t: (a.lerp(c, s)).lerp(b.lerp(d, s), t) * 1.0
        out = ((a + c) / 2).normalized() * 0.006
        out.z = 0
        for ring in (((0.18, 0.12), (0.82, 0.12), (0.82, 0.88), (0.18, 0.88), (0.18, 0.12)), ((0.0, 0.3), (0.18, 0.3)), ((0.82, 0.3), (1.0, 0.3)), ((0.0, 0.7), (0.18, 0.7)), ((0.82, 0.7), (1.0, 0.7))):
            m.tube([lay(*p) + out for p in ring], 0.007, DEEP_RED, 4)
    # The roof sweeps up to its corners.
    hull(m, [six(0.25, 3.27), six(0.4, 3.33), six(0.39, 3.36), six(0.22, 3.45), six(0.1, 3.58), six(0.05, 3.62)], TILE, False)
    for p, q in zip(six(0.4, 3.34), six(0.1, 3.59)):
        p, q = Vector(p), Vector(q)
        m.tube([p + Vector((p.x, p.y, 0)).normalized() * 0.05 + UP * 0.07, p, (p + q) / 2 - UP * 0.02, q], 0.016, TILE, 5)
    m.lathe(0, 0, [(0.05, 3.61), (0.065, 3.67), (0.03, 3.73), (0.045, 3.78), (0, 3.86)], GOLD, 10)
    m.mark("lamp 11 ffc27a", 0, 0, 3.0)
    far(m, 0.4, 0.4, 3.8)


def japan_lamp(m):
    """A slim brown pole with a bar of light, and the flag of a shopping street."""
    shaft(m, 6.5, 0.085, 0.055, UMBER)
    m.tube([(0, 0.32, 6.32), (0, -1.05, 6.52)], 0.032, UMBER, 8)
    m.tube([(0, -0.02, 5.75), (0, -0.7, 6.44)], 0.016, UMBER, 6)
    led(m, (0, -0.92, 6.5), (0, -1, 0.12), 1.0, 0.2, UMBER, reach=15, thick=0.06, glow="fff0d8")
    m.lathe(0, 0, [(0.075, 5.7), (0.075, 5.8)], SILVER, 12)
    banner(m, 0, 0.03, 3.5, 0.46, 1.5, Finish("cloth", 0xF3EEE4), Finish("cloth", 0xB4453C), UMBER, 3, Finish("cloth", 0xE3A3AE))
    # The number of the pole, and the notice that hangs on every one.
    f = Frame((0, -0.078, 0), 0)
    m.bar(f, -0.06, 0.06, 1.75, 2.15, 0, 0.012, SNOW)
    write(m, f, 0, 1.95, 0.24, "3", BLUE, 0.014, 0.08)
    far(m, 0.25, 0.25, 6.5)


def japan_lamp_tall(m):
    """For avenues: a straight silver pole that bends over the road, with the name of
    the junction."""
    shaft(m, 8.2, 0.125, 0.082, SILVER)
    taper(m, [(0, 0, 8.15)] + bend((0, 0, 8.3), (0, -0.05, 10.0), (0, -2.5, 10.15), 12), 0.08, 0.04, SILVER)
    led(m, (0, -2.4, 10.14), (0, -1, 0.05), 0.9, 0.34, SILVER, reach=22, glow="fff0d8")
    taper(m, bend((0, 0.0, 5.6), (0, 0.1, 6.35), (0, 0.95, 6.42)), 0.04, 0.03, SILVER, 8)
    led(m, (0, 0.85, 6.4), (0, 1, 0.05), 0.55, 0.22, SILVER, thick=0.06)
    m.lathe(0, 0, [(0.115, 5.52), (0.115, 5.64)], CHARCOAL, 12)
    f = Frame((0, 0, 0), -90)
    plate(m, f, soft(-0.42, 3.25, 0.62, 0.3, 0.03), SNOW, n=0.0)
    flat(m, f, soft(-0.42, 3.25, 0.58, 0.26, 0.02), BLUE, 0.022)
    write(m, f, -0.42, 3.25, 0.15, "国道", SNOW, 0.024, 0.45)
    for v in (3.17, 3.33):
        m.tube([(0, 0, v), (0, -0.2, v)], 0.012, STEEL, 5)
    far(m, 0.3, 0.3, 9.6)


def japan_lantern(m):
    """An andon of timber and paper on a black post, under a little roof."""
    m.box(0, 0, 0, 0.3, 0.3, 0.07, GRANITE)
    m.slab(rect(0, 0, 0.09, 0.09), 0.07, 2.4, BLACK, BLACK)
    m.slab(rect(0, 0, 0.3, 0.3), 2.4, 2.45, CEDAR, CEDAR, CEDAR)
    m.slab(rect(0, 0, 0.23, 0.23), 2.45, 2.95, LAMP)
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.slab(rect(sx * 0.125, sy * 0.125, 0.035, 0.035), 2.45, 2.95, CEDAR)
    for turn in (0, 90, 180, 270):
        f = Frame((0, 0, 0), turn).moved(n=0.117)
        for u in (-0.045, 0.045):
            m.bar(f, u - 0.006, u + 0.006, 2.45, 2.95, 0, 0.012, CEDAR, ends=True)
        for v in (2.57, 2.7, 2.83):
            m.bar(f, -0.11, 0.11, v - 0.006, v + 0.006, 0, 0.011, CEDAR)
    m.slab(rect(0, 0, 0.32, 0.32), 2.95, 2.99, CEDAR, CEDAR, CEDAR)
    hull(m, [[(x, y, z) for x, y in rect(0, 0, s, s)] for s, z in ((0.48, 2.99), (0.5, 3.02), (0.27, 3.1), (0.06, 3.2))], BLACK, False)
    m.mark("lamp 10 ffcf94", 0, 0, 2.7)
    far(m, 0.3, 0.3, 3.2)


def korea_lamp(m):
    """A dark pole that leans into one thin blade of light, with a pair of banners."""
    shaft(m, 7.0, 0.1, 0.07, CHARCOAL, steps=8)
    rings = []
    for t, w, h in ((0, 0.12, 0.13), (0.5, 0.1, 0.09), (1, 0.09, 0.05)):
        p = Vector((0, 0.42, 6.66)).lerp(Vector((0, -1.5, 7.36)), t)
        rings.append([p + Vector((x * w / 2, 0, z * h / 2)) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    hull(m, rings, CHARCOAL, False)
    led(m, (0, -1.4, 7.33), (0, -1, 0.3), 0.85, 0.24, CHARCOAL, reach=16, thick=0.055)
    # A ring of blue light below the arm.
    m.lathe(0, 0, [(0.098, 6.1), (0.098, 6.22)], Finish("lamp", 0x5FB7FF), 8)
    for s, cloth, foot in ((-1, 0xF2F1EC, 0x1F4E9C), (1, 0xF2F1EC, 0xC23A33)):
        banner(m, 0, s * 0.04, 3.7, 0.5, 1.75, Finish("cloth", cloth), Finish("cloth", 0x2C3440), SILVER, 3, Finish("cloth", foot))
    far(m, 0.3, 0.3, 7.0)


def korea_lamp_tall(m):
    """For avenues: two arms like the wings of a gull, white over a dark foot."""
    shaft(m, 10.2, 0.14, 0.085, SNOW, CHARCOAL)
    for y, z, long, wide, reach in ((-2.7, 11.0, 1.0, 0.34, 23), (1.5, 10.75, 0.7, 0.28, 0)):
        s = 1 if y > 0 else -1
        taper(m, bend((0, 0, 9.6), (0, 0.3 * y, 10.75), (0, y, z), 10), 0.062, 0.036, SNOW)
        led(m, (0, y - s * 0.14, z - 0.01), (0, s, 0.08), long, wide, CHARCOAL, reach=reach)
    m.lathe(0, 0, [(0.105, 9.5), (0.105, 9.72)], CHARCOAL, 12)
    m.lathe(0, 0, [(0.118, 6.9), (0.118, 7.05)], Finish("lamp", 0x5FB7FF), 12)
    # A box for a camera, as on every avenue.
    m.tube([(0, 0, 5.6), (0, -0.5, 5.7)], 0.02, SNOW, 6)
    m.lathe(0, -0.52, [(0, 5.42), (0.09, 5.48), (0.11, 5.58), (0.11, 5.7), (0, 5.74)], SNOW, 12)
    far(m, 0.35, 0.35, 10.2)


def korea_lantern(m):
    """Red silk over blue: the lantern that led a bride, on a hooked iron post."""
    m.lathe(0, 0, [(0.13, 0), (0.13, 0.08), (0.075, 0.18), (0.05, 0.26)], IRON, 12)
    path = [Vector((0, 0, 0.2)), Vector((0, 0, 2.6))] + bend((0, 0, 2.8), (0, 0.0, 3.5), (0, -0.42, 3.42), 8) + [Vector((0, -0.5, 3.3))]
    taper(m, path, 0.042, 0.018, IRON, 8)
    curl = [(0, -0.12 - 0.1 * (1 - k / 14) * math.sin(k * 0.55), 2.86 + 0.1 * (1 - k / 14) * math.cos(k * 0.55)) for k in range(12)]
    m.tube(curl, 0.01, IRON, 5)
    x, y, top = 0, -0.5, 3.28
    m.tube([(x, y, top + 0.02), (x, y, top - 0.1)], 0.008, IRON, 4)
    m.lathe(x, y, [(0.06, top - 0.1), (0.14, top - 0.14), (0.14, top - 0.17)], IRON, 14)
    m.lathe(x, y, [(0.155, top - 0.42), (0.165, top - 0.3), (0.14, top - 0.17)], Finish("lamp", 0xE8402E), 16)
    m.lathe(x, y, [(0.13, top - 0.66), (0.158, top - 0.55), (0.155, top - 0.42)], Finish("lamp", 0x3D63D8), 16)
    m.lathe(x, y, [(0.158, top - 0.43), (0.162, top - 0.42), (0.158, top - 0.41)], GOLD, 16)
    m.lathe(x, y, [(0, top - 0.69), (0.13, top - 0.69), (0.135, top - 0.66)], IRON, 14)
    m.tube([(x, y, top - 0.69), (x, y, top - 0.92)], 0.018, RED, 5)
    m.mark("lamp 10 ffb98a", x, y, top - 0.4)
    far(m, 0.3, 0.6, 3.4)


def singapore_lamp(m):
    """A grey tapered pole with a basket of bougainvillea: the garden city."""
    shaft(m, 7.6, 0.1, 0.055, GALVANISED, PARK_GREEN)
    taper(m, bend((0, 0, 7.3), (0, -0.2, 8.1), (0, -1.7, 8.2)), 0.05, 0.034, GALVANISED)
    led(m, (0, -1.6, 8.19), (0, -1, 0.06), 0.8, 0.31, GALVANISED, reach=17)
    m.lathe(0, 0, [(0.062, 7.2), (0.075, 7.3), (0.062, 7.4)], PARK_GREEN, 12)
    f = Frame((0, 0, 0), comes("singapore") * 90)
    m.bar(f.moved(n=0.085), -0.07, 0.07, 1.9, 2.3, 0, 0.012, YELLOW)
    write(m, f.moved(n=0.085), 0, 2.1, 0.3, "27", BLACK, 0.014, 0.1)
    # Two baskets on a bracket that curls.
    for s in (-1, 1):
        taper(m, bend((0, 0, 3.55), (0, s * 0.25, 3.95), (0, s * 0.52, 3.7)), 0.018, 0.012, PARK_GREEN, 6)
        m.tube([(0, s * 0.52, 3.7), (0, s * 0.52, 3.42)], 0.008, PARK_GREEN, 4)
        m.lathe(0, s * 0.52, [(0, 3.02), (0.13, 3.06), (0.24, 3.2), (0.27, 3.3)], UMBER, 12)
        m.plant("azalea", 0, s * 0.52, 3.2, 0.42, 0.36, 40 * s, (0xD0307E, 0xE0663A)[s > 0])
        m.plant("fern", 0, s * 0.52, 3.16, 0.3, 0.36, 90 * s)
    far(m, 0.3, 0.3, 7.6)


def singapore_lamp_tall(m):
    """For expansive avenues under rain trees: high and slim, with an arm to each side."""
    shaft(m, 10.8, 0.14, 0.07, GALVANISED, PARK_GREEN)
    taper(m, bend((0, 0, 10.4), (0, -0.25, 11.5), (0, -2.8, 11.55), 10), 0.064, 0.04, GALVANISED)
    led(m, (0, -2.65, 11.54), (0, -1, 0.05), 0.95, 0.36, GALVANISED, reach=23)
    taper(m, bend((0, 0, 7.4), (0, 0.15, 8.1), (0, 1.15, 8.15)), 0.046, 0.032, GALVANISED)
    led(m, (0, 1.05, 8.14), (0, 1, 0.05), 0.62, 0.26, GALVANISED)
    for z in (7.35, 10.3):
        m.lathe(0, 0, [(0.09, z - 0.1), (0.115, z), (0.09, z + 0.1)], PARK_GREEN, 12)
    f = Frame((0, 0, 0), comes("singapore") * 90)
    m.bar(f.moved(n=0.115), -0.075, 0.075, 1.9, 2.34, 0, 0.012, YELLOW)
    write(m, f.moved(n=0.115), 0, 2.12, 0.32, "104", BLACK, 0.014, 0.12)
    far(m, 0.35, 0.35, 10.8)


def singapore_lantern(m):
    """A cast-iron lamp of the old civic district: a fluted post and four panes."""
    m.lathe(0, 0, [(0.2, 0), (0.2, 0.1), (0.15, 0.16), (0.15, 0.5), (0.17, 0.55), (0.1, 0.68), (0.065, 0.8)], PARK_GREEN, 8, False)
    m.lathe(0, 0, [(0.058, 0.8), (0.045, 2.5)], PARK_GREEN, 12)
    for k in range(8):
        a = math.pi * k / 4
        m.tube([(0.056 * math.cos(a), 0.056 * math.sin(a), 0.85), (0.045 * math.cos(a), 0.045 * math.sin(a), 2.45)], 0.009, PARK_GREEN, 4)
    for z, r in ((0.82, 0.085), (2.5, 0.08), (2.74, 0.07)):
        m.lathe(0, 0, [(r * 0.6, z - 0.05), (r, z), (r * 0.6, z + 0.05)], PARK_GREEN, 12)
    m.lathe(0, 0, [(0.04, 2.5), (0.04, 2.8), (0.11, 2.9)], PARK_GREEN, 12)
    # The bar for the ladder.
    m.tube([(-0.32, 0, 2.62), (0.32, 0, 2.62)], 0.017, PARK_GREEN, 6)
    for s in (-1, 1):
        m.lathe(s * 0.33, 0, [(0, 2.59), (0.03, 2.62), (0, 2.65)], PARK_GREEN, 8)
    four = lambda s, z: [(x, y, z) for x, y in rect(0, 0, s, s)]
    hull(m, [four(0.22, 2.9), four(0.25, 2.93)], PARK_GREEN, False)
    hull(m, [four(0.22, 2.93), four(0.36, 3.4)], LAMP, False, False)
    for p, q in zip(four(0.225, 2.93), four(0.365, 3.4)):
        m.tube([p, q], 0.014, PARK_GREEN, 5)
    hull(m, [four(0.4, 3.4), four(0.42, 3.44), four(0.26, 3.6), four(0.13, 3.64), four(0.13, 3.7), four(0.16, 3.72), four(0.04, 3.8)], PARK_GREEN, False)
    m.lathe(0, 0, [(0.02, 3.78), (0.035, 3.84), (0, 3.95)], GOLD, 8)
    m.mark("lamp 11 ffd6a0", 0, 0, 3.15)
    far(m, 0.4, 0.4, 3.8)


def road_mast(m):
    """Between the two ways of a fast road: high arms to both sides."""
    shaft(m, 11.4, 0.16, 0.085, GALVANISED, steps=8, door=False)
    for s in (-1, 1):
        taper(m, bend((0, 0, 11.1), (0, s * 0.3, 12.1), (0, s * 2.7, 12.15), 10), 0.066, 0.042, GALVANISED)
        led(m, (0, s * 2.55, 12.14), (0, s, 0.05), 1.0, 0.38, GALVANISED, reach=24)
    far(m, 0.4, 0.4, 11.4)


def road_mast_side(m):
    """Beside a fast road: one high arm."""
    shaft(m, 10.4, 0.14, 0.08, GALVANISED, steps=8)
    taper(m, bend((0, 0, 10.1), (0, -0.3, 11.1), (0, -2.5, 11.15), 10), 0.062, 0.04, GALVANISED)
    led(m, (0, -2.35, 11.14), (0, -1, 0.05), 1.0, 0.38, GALVANISED, reach=24)
    far(m, 0.4, 0.4, 10.4)


# Traffic lights


def china_signal(m):
    """A long arm with its lights side by side, seconds to wait and the name of the road."""
    f = Frame((0, 0, 0), 90 * comes("china"))
    shaft(m, 6.4, 0.13, 0.1, SILVER, steps=8)
    taper(m, bend((0, 0, 5.6), (0, -0.9, 6.15), (0, -4.6, 6.25), 8), 0.075, 0.045, SILVER, 8)
    m.lathe(0, 0, [(0.135, 5.5), (0.135, 5.72)], GALVANISED, 8)
    # In this frame `u` runs toward +Y, away from the road.
    head(m, f, -3.9, 5.98, False, BLACK, n=0.07)
    plate(m, f, soft(-2.86, 5.98, 0.52, 0.42, 0.04), BLACK, BLACK, 0.14, 0.07)
    write(m, f, -2.86, 5.98, 0.28, "18", GREEN_LENS, 0.214, 0.4)
    plate(m, f, soft(-1.5, 5.62, 1.5, 0.42, 0.04), BLUE, n=0.06)
    write(m, f, -1.5, 5.62, 0.24, "人民路", SNOW, 0.084, 1.2)
    head(m, f, -0.34, 3.3, True, BLACK, r=0.11, hood=0.17, n=0.02)
    crossing_light(m, Frame((0, 0, 0), 0), 0, 2.45, BLACK, 0.1)
    button(m, Frame((0, 0, 0), 180), YELLOW)
    far(m, 0.3, 0.3, 6.4)


def japan_signal(m):
    """Lights side by side in a flat pale case, with the name of the junction."""
    side = comes("japan")
    f = Frame((0, 0, 0), 90 * side)
    out = 1 if side < 0 else -1  # The road along `u`.
    shaft(m, 6.0, 0.115, 0.09, SILVER)
    for z in (5.35, 5.75):
        m.tube([(0, 0, z), (0, -3.1, z + 0.08)], 0.034, SILVER, 8)
    m.tube([(0, -1.5, 5.39), (0, -1.5, 5.79)], 0.022, SILVER, 6)
    pale = Finish("smooth", 0xD8D9D2)
    # Green is on the left there.
    head(m, f, out * 2.55, 5.58, False, pale, (GREEN_LENS, AMBER_LENS, RED_LENS), 0.15, hood=0.13, n=0.05)
    plate(m, f, soft(out * 1.15, 5.58, 1.15, 0.34, 0.03), SNOW, n=0.05)
    write(m, f, out * 1.15, 5.62, 0.17, "駅前", BLUE, 0.074, 0.6)
    write(m, f, out * 1.15, 5.48, 0.065, "Ekimae", BLACK, 0.074, 0.6)
    crossing_light(m, Frame((0, 0, 0), 0), 0, 2.5, pale, 0.09)
    button(m, Frame((0, 0, 0), 180), YELLOW)
    far(m, 0.3, 0.3, 6.0)


def korea_signal(m):
    """A black case far over the road, with an arrow for those who turn left."""
    f = Frame((0, 0, 0), 90 * comes("korea"))
    shaft(m, 6.3, 0.135, 0.11, CHARCOAL, steps=8)
    taper(m, [(0, 0, 5.75), (0, -5.0, 6.05)], 0.08, 0.05, CHARCOAL, 8)
    m.tube([(0, 0, 6.35), (0, -2.2, 5.95)], 0.016, SILVER, 5)
    head(m, f, -4.1, 5.92, False, BLACK, (RED_LENS, AMBER_LENS, GREEN_LENS), 0.155, YELLOW, 0.26, 0.08)
    plate(m, f, soft(-1.75, 5.72, 1.7, 0.46, 0.05), GREEN, n=0.08)
    write(m, f, -1.75, 5.79, 0.22, "세종대로", SNOW, 0.104, 1.3)
    write(m, f, -1.75, 5.59, 0.09, "Sejong-daero", SNOW, 0.104, 1.3)
    crossing_light(m, Frame((0, 0, 0), 0), 0, 2.5, BLACK, 0.11)
    button(m, Frame((0, 0, 0), 180), YELLOW)
    far(m, 0.3, 0.3, 6.3)


def singapore_signal(m):
    """Upright lights at the kerb and over the road, black with a white rim."""
    side = comes("singapore")
    f = Frame((0, 0, 0), 90 * side)
    out = 1 if side < 0 else -1
    shaft(m, 6.0, 0.12, 0.09, GALVANISED, PARK_GREEN)
    taper(m, bend((0, 0, 5.2), (0, -0.4, 6.1), (0, -3.6, 6.15), 10), 0.064, 0.042, GALVANISED, 8)
    head(m, f, out * 3.45, 5.75, True, BLACK, board=SNOW, r=0.14, n=0.06)
    head(m, f, 0, 3.35, True, BLACK, board=SNOW, r=0.13, n=0.1)
    plate(m, f, soft(out * 1.7, 5.68, 1.5, 0.32, 0.03), GREEN, n=0.06)
    write(m, f, out * 1.7, 5.68, 0.15, "ORCHARD RD", SNOW, 0.084, 1.3)
    crossing_light(m, Frame((0, 0, 0), 0), 0, 2.45, BLACK, 0.1)
    button(m, Frame((0, 0, 0), 180), YELLOW)
    far(m, 0.3, 0.3, 6.0)


# Signs


def stand(m, high, finish=SILVER, r=0.034):
    m.lathe(0, 0, [(0.09, 0), (0.09, 0.03), (r, 0.05)], GALVANISED, 10)
    m.lathe(0, 0, [(r, 0.03), (r, high), (0, high + 0.02)], finish, 10)


def looks(country):
    """The plane of a sign that a driver on the near side sees, before its pole."""
    return Frame((0, 0, 0), 90 * comes(country)).moved(n=0.04)


def ring_sign(m, f, v, r, rim, face):
    plate(m, f, disc(0, v, r, 24), rim)
    flat(m, f, disc(0, v, r * 0.8, 24), face, 0.022)


def three(v, r, down):
    """The corners of a triangle around a height."""
    turn = -90 if down else 90
    return [(r * math.cos(math.radians(turn + 120 * k)), v + r * math.sin(math.radians(turn + 120 * k))) for k in range(3)]


def eight(v, r):
    return disc(0, v, r, 8, math.radians(22.5))


def china_stop(m):
    """停, and the names of both roads above it."""
    stand(m, 3.1)
    f = looks("china")
    plate(m, f, eight(2.15, 0.38), SNOW)
    flat(m, f, eight(2.15, 0.355), RED, 0.022)
    write(m, f, 0, 2.15, 0.42, "停", SNOW, 0.024)
    for turn, name, tone, v in ((0, "和平路", BLUE, 2.95), (90, "长安街", GREEN, 2.68)):
        for side in (0, 180):
            g = Frame((0, 0, 0), turn + side).moved(n=0.036)
            plate(m, g, soft(0, v, 1.05, 0.25, 0.03), tone, n=0.0)
            write(m, g, 0, v, 0.15, name, SNOW, 0.024, 0.8)
    far(m, 0.3, 0.3, 3.1)


def japan_stop(m):
    """止まれ, on its point."""
    stand(m, 2.75)
    f = looks("japan")
    plate(m, f, three(2.3, 0.5, True), SNOW)
    flat(m, f, three(2.3, 0.45, True), RED, 0.022)
    write(m, f, 0, 2.39, 0.13, "止まれ", SNOW, 0.024, 0.46)
    write(m, f, 0, 2.23, 0.075, "STOP", SNOW, 0.024, 0.3)
    # A mirror for the blind corner.
    m.tube([(0, 0, 2.7), (0, 0, 3.15)], 0.03, Finish("smooth", 0xE0751F), 8)
    g = Frame((0, 0, 0), 90 * comes("japan") - 35).moved(n=0.05)
    plate(m, g, disc(0, 3.2, 0.3, 20), Finish("smooth", 0xE0751F), Finish("smooth", 0xE0751F), 0.05)
    flat(m, g, disc(0, 3.2, 0.265, 20), Finish("smooth", 0xBFD0DA), 0.052)
    far(m, 0.3, 0.3, 2.9)


def korea_stop(m):
    stand(m, 2.95)
    f = looks("korea")
    plate(m, f, eight(2.2, 0.38), SNOW)
    flat(m, f, eight(2.2, 0.355), RED, 0.022)
    write(m, f, 0, 2.27, 0.24, "정지", SNOW, 0.024, 0.5)
    write(m, f, 0, 2.03, 0.1, "STOP", SNOW, 0.024, 0.4)
    # A name plate that points along the road.
    for side in (0, 180):
        g = Frame((0, 0, 0), side).moved(n=0.036)
        s = 1 if side == 0 else -1
        points = [(-0.6, 2.68), (0.6, 2.68), (0.6, 2.92), (-0.6, 2.92)]
        plate(m, g, points[:1] + ([(0.6, 2.68), (0.75, 2.8), (0.6, 2.92)] if s > 0 else [(0.6, 2.68), (0.6, 2.92)]) + ([(-0.6, 2.92)] if s > 0 else [(-0.6, 2.92), (-0.75, 2.8)]), BLUE)
        write(m, g, 0, 2.83, 0.12, "종로 12길", SNOW, 0.024, 0.9)
        write(m, g, 0, 2.73, 0.05, "Jong-ro 12-gil", SNOW, 0.024, 0.9)
    far(m, 0.3, 0.3, 2.95)


def singapore_stop(m):
    stand(m, 2.9, GALVANISED)
    f = looks("singapore")
    plate(m, f, eight(2.15, 0.38), SNOW)
    flat(m, f, eight(2.15, 0.355), RED, 0.022)
    write(m, f, 0, 2.15, 0.2, "STOP", SNOW, 0.024, 0.58)
    for turn, name, v in ((0, "Bras Basah Rd", 2.82), (90, "Victoria St", 2.6)):
        for side in (0, 180):
            g = Frame((0, 0, 0), turn + side).moved(n=0.036)
            plate(m, g, soft(0, v, 1.1, 0.18, 0.02), GREEN)
            write(m, g, 0, v, 0.09, name, SNOW, 0.024, 0.95)
    far(m, 0.3, 0.3, 2.9)


def china_crossing(m):
    stand(m, 2.75)
    f = looks("china")
    plate(m, f, soft(0, 2.35, 0.66, 0.66, 0.05), BLUE)
    flat(m, f, three(2.31, 0.36, False), SNOW, 0.022)
    walker(m, f, 0, 2.29, 0.34, BLACK, 0.024)
    far(m, 0.3, 0.3, 2.7)


def japan_crossing(m):
    """The blue sign with five corners."""
    stand(m, 2.75)
    f = looks("japan")
    five = lambda s: [(-0.34 * s, 2.36 - 0.36 * s), (0.34 * s, 2.36 - 0.36 * s), (0.34 * s, 2.36 + 0.1 * s), (0, 2.36 + 0.38 * s), (-0.34 * s, 2.36 + 0.1 * s)]
    plate(m, f, five(1.0), BLUE)
    flat(m, f, three(2.33, 0.3, False), SNOW, 0.022)
    walker(m, f, 0, 2.3, 0.28, BLACK, 0.024)
    far(m, 0.3, 0.3, 2.7)


def korea_crossing(m):
    stand(m, 2.8)
    f = looks("korea")
    five = [(-0.34, 2.0), (0.34, 2.0), (0.34, 2.46), (0, 2.76), (-0.34, 2.46)]
    plate(m, f, five, BLUE)
    flat(m, f, three(2.36, 0.29, False), SNOW, 0.022)
    walker(m, f, 0, 2.33, 0.27, BLACK, 0.024)
    write(m, f, 0, 2.07, 0.075, "횡단보도", SNOW, 0.024, 0.5)
    far(m, 0.3, 0.3, 2.75)


def singapore_crossing(m):
    """The amber globe of a zebra crossing, on a striped pole."""
    m.lathe(0, 0, [(0.09, 0), (0.09, 0.03), (0.05, 0.05)], GALVANISED, 10)
    for k in range(8):
        m.cylinder(0, 0, 0.04 + 0.32 * k, 0.04 + 0.32 * (k + 1), 0.042, SNOW if k % 2 else BLACK, 12)
    m.lathe(0, 0, [(0.05, 2.58), (0.15, 2.66), (0.18, 2.78), (0.15, 2.9), (0, 2.97)], Finish("lamp", 0xFFA51E), 16)
    f = looks("singapore")
    plate(m, f, three(2.12, 0.4, False), RED)
    flat(m, f, three(2.12, 0.3, False), SNOW, 0.022)
    walker(m, f, 0, 2.1, 0.26, BLACK, 0.024)
    far(m, 0.3, 0.3, 2.9)


def limit(m, country, number, no_parking=True):
    stand(m, 2.85)
    f = looks(country)
    ring_sign(m, f, 2.5, 0.32, RED, SNOW)
    ink = BLUE if country == "japan" else BLACK
    write(m, f, 0, 2.5, 0.25, number, ink, 0.024, 0.4)
    if no_parking:
        ring_sign(m, f, 1.88, 0.27, RED, BLUE)
        for turn in (45,) if country == "japan" else (45, -45):
            a = math.radians(turn)
            way, side = Vector((math.cos(a), math.sin(a))), Vector((-math.sin(a), math.cos(a))) * 0.022
            flat(m, f, [(p.x, p.y + 1.88) for p in (way * -0.23 - side, way * 0.23 - side, way * 0.23 + side, way * -0.23 + side)], RED, 0.024)
    far(m, 0.3, 0.3, 2.8)


def china_limit(m):
    limit(m, "china", "40")


def japan_limit(m):
    limit(m, "japan", "40")


def korea_limit(m):
    limit(m, "korea", "50")


def singapore_limit(m):
    limit(m, "singapore", "50")


def board(m, country, tone, names, pole=SILVER):
    """A board over the road before a large junction: where each way leads."""
    side = comes(country)
    out = 1 if side < 0 else -1
    shaft(m, 6.6, 0.14, 0.11, pole, steps=8)
    for z in (5.0, 6.2):
        taper(m, [(0, 0, z), (0, -4.7, z + 0.05)], 0.06, 0.045, pole, 8)
    f = Frame((0, 0, 0), 90 * side).moved(n=0.07)
    u, v, w, h = out * 3.1, 5.62, 3.3, 1.75
    plate(m, f, soft(u, v, w, h, 0.09), SNOW, thick=0.035)
    flat(m, f, soft(u, v, w - 0.09, h - 0.09, 0.07), tone, 0.037)
    n = 0.04
    # The junction as a cross with arrow heads, and a name at the end of each arm.
    flat(m, f, rect(u, v - 0.14, 0.11, 1.0), SNOW, n)
    for s in (-1, 1):
        flat(m, f, rect(u + s * 0.315, v - 0.16, 0.52, 0.11), SNOW, n)
    flat(m, f, [(u - 0.15, v + 0.34), (u + 0.15, v + 0.34), (u, v + 0.56)], SNOW, n)
    flat(m, f, [(u - 0.56, v - 0.31), (u - 0.56, v - 0.01), (u - 0.78, v - 0.16)], SNOW, n)
    flat(m, f, [(u + 0.56, v - 0.31), (u + 0.78, v - 0.16), (u + 0.56, v - 0.01)], SNOW, n)
    for (name, latin), x, y in zip(names, (0, -1.13, 1.13), (0.71, 0.2, 0.2)):
        if x == 0:
            write(m, f, u - 0.82, v + 0.6, 0.2, name, SNOW, n, 0.95)
            write(m, f, u + 0.8, v + 0.6, 0.12, latin, SNOW, n, 1.0)
            continue
        write(m, f, u + x, v + y, 0.22, name, SNOW, n, 0.85)
        write(m, f, u + x, v + y - 0.62, 0.1, latin, SNOW, n, 0.85)
    far(m, 0.4, 0.4, 6.6)


def china_board(m):
    board(m, "china", BLUE, (("市中心", "City Centre"), ("火车站", "Railway Sta."), ("港口", "Harbour")))


def japan_board(m):
    board(m, "japan", BLUE, (("中央区", "Chuo"), ("駅", "Station"), ("港", "Port")))


def korea_board(m):
    board(m, "korea", GREEN, (("시청", "City Hall"), ("서울역", "Seoul Sta."), ("항구", "Harbour")), CHARCOAL)


def singapore_board(m):
    board(m, "singapore", GREEN, (("CITY", "City Hall"), ("PIE", "Changi"), ("PORT", "Marina")), GALVANISED)


# Bus stops


def stop_frame(m, w, finish, roof, high=2.45):
    """Posts and beams along the back, where nobody walks, and arms that carry a roof."""
    for x in (-w / 2 + 0.12, 0, w / 2 - 0.12):
        m.slab(rect(x, 0.6, 0.08, 0.08), 0, high, finish, finish)
        m.tube([(x, 0.6, high - 0.05), (x, -0.6, high + 0.06)], 0.035, finish, 6)
    m.tube([(-w / 2 + 0.12, 0.6, high - 0.06), (w / 2 - 0.12, 0.6, high - 0.06)], 0.03, finish, 6)


def seat(m, x, w, wood, iron, y=0.4, back=False):
    f = Frame((x, y, 0), 0)
    for n in (-0.13, 0.0, 0.13):
        m.bar(f, -w / 2, w / 2, 0.42, 0.455, n - 0.055, n + 0.055, wood, back=True)
    for u in (-w / 2 + 0.2, w / 2 - 0.2):
        m.bar(f, u - 0.025, u + 0.025, 0, 0.42, -0.14, 0.14, iron, back=True)
    if back:
        for v in (0.6, 0.76):
            m.bar(f, -w / 2, w / 2, v, v + 0.1, -0.2, -0.165, wood, back=True)


def poster(m, x, w, low, high, tone, ink, frame, y=0.57):
    """A picture with light behind it, in the back of the shelter."""
    f = Frame((x, y, 0), 0)
    m.bar(f, -w / 2, w / 2, low, high, -0.05, 0.05, frame, back=True)
    flat(m, f, rect(0, (low + high) / 2, w - 0.12, high - low - 0.12), Finish("lamp", tone), 0.055)
    flat(m, f, rect(0, low + (high - low) * 0.27, w - 0.3, (high - low) * 0.2), Finish("lamp", ink), 0.058)
    flat(m, f, disc(0, low + (high - low) * 0.64, w * 0.25, 20), Finish("lamp", ink), 0.058)


def flag(m, x, y, high, finish):
    m.lathe(x, y, [(0.13, 0), (0.13, 0.05), (0.035, 0.08), (0.035, high)], finish, 10)


def china_shelter(m):
    """Grey steel under a roof with raised eaves, and a red line along it."""
    w = 5.2
    stop_frame(m, w, CHARCOAL, None)
    rings = []
    for x in (-w / 2 - 0.15, -w / 2 + 0.35, 0, w / 2 - 0.35, w / 2 + 0.15):
        lift = 0.16 * (abs(x) / (w / 2 + 0.15)) ** 4
        rings.append([(x, y, 2.45 + z + lift) for y, z in ((-0.85, 0.1), (-0.85, 0.16), (0.1, 0.34), (0.78, 0.2), (0.78, 0.14), (0.1, 0.26))])
    hull(m, rings, TILE, False)
    f = Frame((0, -0.86, 0), 0)
    m.bar(f, -w / 2 + 0.3, w / 2 - 0.3, 2.53, 2.64, -0.03, 0.02, DEEP_RED)
    write(m, f, 0, 2.585, 0.085, "人民广场站", GOLD, 0.024, 1.0)
    poster(m, -1.75, 1.15, 0.45, 2.15, 0xF2E3C6, 0xC8392C, CHARCOAL)
    poster(m, 1.75, 1.15, 0.45, 2.15, 0xDCEBF2, 0x2C6FA8, CHARCOAL)
    for k in range(9):
        m.bar(Frame((0, 0.6, 0), 0), -1.05 + 0.2625 * k - 0.012, -1.05 + 0.2625 * k + 0.012, 0.5, 2.0, -0.015, 0.015, DEEP_RED, back=True)
    for v in (0.5, 1.25, 2.0):
        m.bar(Frame((0, 0.6, 0), 0), -1.1, 1.1, v, v + 0.035, -0.02, 0.02, DEEP_RED, back=True)
    seat(m, 0, 2.0, OAK, CHARCOAL)
    far(m, w, 1.4, 2.6)


def japan_shelter(m):
    """White steel as thin as paper over boards of cedar, and the round sign."""
    w = 4.4
    stop_frame(m, w, SNOW, None)
    m.slab(rect(0, -0.05, w + 0.3, 1.65), 2.5, 2.56, SNOW, SILVER, SNOW)
    m.slab(rect(0, -0.05, w + 0.1, 0.12), 2.485, 2.5, COOL_LAMP, None, COOL_LAMP)
    for k in range(12):
        m.bar(Frame((0, 0.62, 0), 0), -w / 2 + 0.2, w / 2 - 1.4, 0.5 + 0.13 * k, 0.6 + 0.13 * k, -0.012, 0.012, CEDAR, back=True)
    poster(m, w / 2 - 0.7, 0.9, 0.7, 2.05, 0xF3F1E9, 0x2F73B5, SNOW)
    seat(m, -0.6, 2.2, CEDAR, SNOW)
    flag(m, -w / 2 - 0.05, -0.6, 2.35, SNOW)
    for turn in (90, -90):
        f = Frame((-w / 2 - 0.05, -0.6, 0), turn).moved(n=0.03)
        plate(m, f, disc(0, 2.25, 0.27, 24), RED, SNOW)
        flat(m, f, disc(0, 2.25, 0.2, 24), SNOW, 0.022)
        write(m, f, 0, 2.25, 0.14, "バス", BLUE, 0.024, 0.32)
        plate(m, f, soft(0, 1.5, 0.42, 0.62, 0.02), SNOW)
        for k in range(6):
            flat(m, f, rect(0, 1.72 - 0.08 * k, 0.32, 0.022), BLUE if k == 0 else CHARCOAL, 0.022)
    far(m, w, 1.4, 2.6)


def korea_shelter(m):
    """A smart stop: a dark frame with a line of light and a board of arrivals."""
    w = 5.0
    stop_frame(m, w, CHARCOAL, None)
    m.slab(rect(0, -0.05, w + 0.2, 1.7), 2.5, 2.68, CHARCOAL, SILVER, SNOW)
    f = Frame((0, -0.9, 0), 0)
    flat(m, f, rect(0, 2.59, w, 0.05), Finish("lamp", 0x8FD0FF), 0.004)
    m.slab(rect(0, 0.0, w - 0.4, 0.1), 2.485, 2.5, COOL_LAMP, None, COOL_LAMP)
    # Arrivals in lines of amber.
    g = Frame((-0.9, 0.52, 0), 0)
    m.bar(g, -0.55, 0.55, 1.7, 2.2, -0.05, 0.05, BLACK, back=True)
    for k, (a, b) in enumerate((("472", "3분"), ("143", "7분"), ("N26", "12분"))):
        write(m, g, -0.32, 2.08 - 0.145 * k, 0.085, a, Finish("lamp", 0xFFB437), 0.056, 0.32)
        write(m, g, 0.28, 2.08 - 0.145 * k, 0.085, b, Finish("lamp", 0x7CF0A0), 0.056, 0.32)
    poster(m, 1.6, 1.2, 0.4, 2.2, 0xE6F0F6, 0x1E5FB3, CHARCOAL)
    m.bar(Frame((-0.9, 0.62, 0), 0), -1.4, 1.4, 0.55, 1.5, -0.012, 0.012, SILVER, back=True)
    seat(m, -0.9, 2.4, TEAK, CHARCOAL)
    flag(m, w / 2 + 0.05, -0.6, 2.7, CHARCOAL)
    for turn in (90, -90):
        f = Frame((w / 2 + 0.05, -0.6, 0), turn).moved(n=0.03)
        plate(m, f, soft(0, 2.45, 0.4, 0.5, 0.04), BLUE)
        write(m, f, 0, 2.52, 0.14, "버스", SNOW, 0.024, 0.3)
        write(m, f, 0, 2.33, 0.07, "BUS", SNOW, 0.024, 0.3)
    far(m, w, 1.4, 2.7)


def singapore_shelter(m):
    """A deep roof against rain and sun on round green posts, with plants on it."""
    w = 5.4
    for x in (-w / 2 + 0.3, w / 2 - 0.3):
        m.lathe(x, 0.5, [(0.1, 0), (0.1, 0.1), (0.065, 0.14), (0.065, 2.4), (0.12, 2.55)], PARK_GREEN, 14)
        m.tube([(x, 0.5, 2.3), (x, -0.55, 2.55)], 0.03, PARK_GREEN, 6)
    m.slab(rect(0, -0.05, w + 0.6, 1.75), 2.55, 2.66, SNOW, None, SNOW)
    m.slab(rect(0, -0.05, w + 0.5, 1.65), 2.66, 2.74, Finish("grass", 0x6E9A42), Finish("grass", 0x6E9A42))
    for k in range(5):
        m.plant("fern", -2.2 + 1.1 * k, 0.15 * (-1) ** k, 2.7, 0.3, 0.45, 70 * k)
    f = Frame((0, -0.93, 0), 0)
    write(m, f, -1.2, 2.61, 0.07, "Dhoby Ghaut Stn", PARK_GREEN, 0.004, 1.3)
    m.bar(Frame((-1.35, 0.56, 0), 0), -0.75, 0.75, 0.5, 2.0, -0.03, 0.03, PARK_GREEN, back=True)
    flat(m, Frame((-1.35, 0.56, 0), 0), rect(0, 1.25, 1.36, 1.36), SNOW, 0.034)
    for k in range(5):
        flat(m, Frame((-1.35, 0.56, 0), 0), rect(-0.05 * k, 1.75 - 0.23 * k, 1.1 - 0.1 * k, 0.035), (RED, GREEN, BLUE, YELLOW, Finish("smooth", 0x7E3F98))[k], 0.037)
    poster(m, 1.55, 1.15, 0.45, 2.1, 0xF6EBD2, 0xD9702A, PARK_GREEN)
    # A rail to lean on, as at every stop there.
    for v in (0.62, 0.84):
        m.tube([(-0.45, 0.35, v), (0.85, 0.35, v)], 0.032, Finish("smooth", 0xE0751F), 8)
    for x in (-0.4, 0.8):
        m.tube([(x, 0.35, 0), (x, 0.35, 0.84)], 0.03, SILVER, 6)
    flag(m, -w / 2 - 0.1, -0.6, 2.95, GALVANISED)
    for turn in (90, -90):
        f = Frame((-w / 2 - 0.1, -0.6, 0), turn).moved(n=0.03)
        plate(m, f, soft(0, 2.65, 0.42, 0.52, 0.03), SNOW)
        flat(m, f, soft(0, 2.76, 0.36, 0.22, 0.02), Finish("smooth", 0xD9541C), 0.022)
        write(m, f, 0, 2.76, 0.1, "BUS", SNOW, 0.024, 0.3)
        write(m, f, 0, 2.52, 0.09, "08057", BLACK, 0.024, 0.34)
    far(m, w, 1.5, 2.7)


# Benches and what stands with them


def china_bench(m):
    """Blocks of granite with a top of timber."""
    for x in (-0.62, 0.62):
        m.slab(rect(x, 0, 0.3, 0.44), 0, 0.38, GRANITE, GRANITE)
    f = Frame((0, 0, 0), 0)
    for n in (-0.17, -0.057, 0.057, 0.17):
        m.bar(f, -0.9, 0.9, 0.38, 0.43, n - 0.05, n + 0.05, TEAK, back=True)
    far(m, 1.8, 0.45, 0.45)


def japan_bench(m):
    """Cedar slats on thin black legs."""
    f = Frame((0, 0, 0), 0)
    for k in range(6):
        n = -0.18 + 0.072 * k
        m.bar(f, -0.8, 0.8, 0.4, 0.435, n - 0.027, n + 0.027, CEDAR, back=True)
    for x in (-0.6, 0.6):
        m.tube([(x, -0.17, 0), (x, -0.17, 0.39), (x, 0.17, 0.39), (x, 0.17, 0)], 0.018, BLACK, 6)
    far(m, 1.6, 0.4, 0.45)


def korea_bench(m):
    """A white shell that curves up into its back."""
    path = [(-0.22, 0.36), (-0.2, 0.41), (0.0, 0.4), (0.14, 0.42), (0.2, 0.55), (0.25, 0.8)]
    ring = lambda x: [(x, y, z) for y, z in path] + [(x, y + 0.045, z - 0.03) for y, z in path[::-1]]
    hull(m, [ring(-0.85), ring(0.85)], SNOW, False)
    f = Frame((0, 0, 0), 0)
    for n in (0.1, 0.0, -0.1):
        m.bar(f, -0.8, 0.8, 0.41, 0.432, n - 0.04, n + 0.04, TEAK, back=True)
    for x in (-0.6, 0.6):
        m.slab(rect(x, 0.02, 0.06, 0.34), 0, 0.385, CHARCOAL, CHARCOAL)
    far(m, 1.7, 0.5, 0.7)


def singapore_bench(m):
    """Green iron arms that curl, and slats of teak."""
    f = Frame((0, 0, 0), 0)
    for n in (-0.17, -0.06, 0.05, 0.16):
        m.bar(f, -0.85, 0.85, 0.41, 0.445, n - 0.045, n + 0.045, TEAK, back=True)
    for k in range(3):
        m.bar(f, -0.85, 0.85, 0.54 + 0.13 * k, 0.63 + 0.13 * k, -0.255 - 0.02 * k, -0.225 - 0.02 * k, TEAK, back=True)
    for x in (-0.78, 0.78):
        m.tube([(x, 0.2, 0), (x, 0.17, 0.4), (x, 0.25, 0.92)], 0.024, PARK_GREEN, 6)
        m.tube([(x, -0.26, 0), (x, -0.2, 0.4), (x, -0.24, 0.6), (x, -0.12, 0.66), (x, 0.2, 0.64)], 0.022, PARK_GREEN, 6)
    far(m, 1.7, 0.5, 0.85)


def china_bin(m):
    """Two sorts of refuse under one steel roof."""
    for x, tone, sign in ((-0.27, GREEN, "可回收"), (0.27, CHARCOAL, "其他")):
        m.box(x, 0, 0.12, 0.5, 0.36, 0.72, tone)
        for turn in (0, 180):
            f = Frame((x if turn == 0 else x, 0, 0), turn).moved(n=0.18)
            flat(m, f, rect(0, 0.72, 0.3, 0.11), BLACK, 0.004)
            write(m, f, 0, 0.42, 0.09, sign, SNOW, 0.005, 0.36)
    for x in (-0.55, 0.55):
        m.slab(rect(x, 0, 0.05, 0.36), 0, 1.05, SILVER, SILVER)
    m.slab(rect(0, 0, 1.24, 0.48), 1.05, 1.1, SILVER, SILVER, SILVER)
    far(m, 1.2, 0.45, 1.05)


def japan_bin(m):
    """There are few bins in Japan, and machines that sell drinks on every street."""
    m.box(0, 0.05, 0.06, 1.0, 0.62, 1.76, SNOW)
    m.box(0, 0.05, 0, 0.92, 0.5, 0.06, BLACK)
    f = Frame((0, -0.26, 0), 0)
    flat(m, f, rect(0, 1.31, 0.9, 0.82), Finish("smooth", 0x20262B), 0.004)
    drinks = (0xD8352F, 0x2F73B5, 0x3C9A5B, 0xF0BE1E, 0x6A4A38, 0xF1F0EB, 0xE0751F)
    for row in range(3):
        v = 0.98 + 0.27 * row
        m.bar(f, -0.43, 0.43, v - 0.03, v - 0.012, 0.004, 0.05, SNOW)
        flat(m, f, rect(0, v - 0.045, 0.84, 0.022), Finish("lamp", 0xF6F4E8), 0.052)
        for k in range(7):
            x = -0.36 + 0.12 * k
            tone = Finish("lamp", drinks[(k * 3 + row * 2) % 7])
            m.lathe(x, -0.29, [(0.028, v), (0.03, v + 0.1), (0.014, v + 0.14), (0.014, v + 0.165), (0, v + 0.165)], tone, 7)
    flat(m, f, rect(0, 0.62, 0.9, 0.34), RED, 0.004)
    write(m, f, -0.12, 0.62, 0.16, "つめた～い", SNOW, 0.008, 0.56)
    flat(m, f, rect(0, 0.28, 0.62, 0.18), BLACK, 0.004)
    m.bar(f, 0.3, 0.42, 0.52, 0.76, 0.004, 0.02, SILVER)
    far(m, 1.0, 0.6, 1.8)


def korea_bin(m):
    """Two round bins of brushed steel."""
    for x, tone in ((-0.26, CHARCOAL), (0.26, BLUE)):
        m.lathe(x, 0, [(0.2, 0), (0.2, 0.04), (0.22, 0.06), (0.22, 0.78)], SILVER, 18)
        m.lathe(x, 0, [(0.225, 0.62), (0.225, 0.74)], tone, 18)
        m.lathe(x, 0, [(0.235, 0.78), (0.235, 0.84), (0.13, 0.9), (0.12, 0.87), (0, 0.87)], tone, 18)
    far(m, 0.95, 0.45, 0.9)


def singapore_bin(m):
    """The dark green bin with a round hood, and an ashtray on it."""
    m.lathe(0, 0, [(0.23, 0), (0.25, 0.05), (0.26, 0.72), (0.28, 0.75), (0.28, 0.8)], PARK_GREEN, 18)
    m.lathe(0, 0, [(0.27, 0.8), (0.26, 0.96), (0.19, 1.08), (0.1, 1.12), (0, 1.13)], PARK_GREEN, 18)
    for turn in (0, 180):
        f = Frame((0, 0, 0), turn).moved(n=0.262)
        flat(m, f, soft(0, 0.9, 0.26, 0.13, 0.04), BLACK, 0.008)
        write(m, f, 0, 0.5, 0.06, "Keep Singapore Clean", SNOW, 0.012, 0.26)
    m.lathe(0, 0, [(0.263, 0.6), (0.266, 0.62), (0.263, 0.64)], SNOW, 18)
    far(m, 0.5, 0.5, 1.1)


def tree_pit(m):
    """Earth and an iron grating around the foot of a street tree."""
    w = 0.86
    m.slab(rect(0, 0, w - 0.06, w - 0.06), 0, 0.03, Finish("smooth", 0x3B2D22), Finish("gravel", 0x4C3C2E))
    for x, y, a, b in ((0, -w / 2 + 0.03, w, 0.06), (0, w / 2 - 0.03, w, 0.06), (-w / 2 + 0.03, 0, 0.06, w - 0.12), (w / 2 - 0.03, 0, 0.06, w - 0.12)):
        m.slab(rect(x, y, a, b), 0, 0.055, IRON, IRON)
    inner = 0.2
    for k in range(20):
        a = 2 * math.pi * (k + 0.5) / 20
        out = (w / 2 - 0.05) / max(abs(math.cos(a)), abs(math.sin(a)))
        m.tube([(inner * math.cos(a), inner * math.sin(a), 0.042), (out * math.cos(a), out * math.sin(a), 0.042)], 0.011, IRON, 4)
    for r in (inner, 0.31):
        m.tube([(r * math.cos(2 * math.pi * k / 20), r * math.sin(2 * math.pi * k / 20), 0.045) for k in range(21)], 0.013, IRON, 4)
    far(m, w, w, 0.05)


# What people use on the way: drinks, parcels and a snack


def drinks_machine(m, x, body, front, words, tones):
    """A machine that sells cans, lit behind its glass."""
    m.box(x, 0.05, 0.06, 0.98, 0.62, 1.76, body)
    m.box(x, 0.05, 0, 0.9, 0.5, 0.06, BLACK)
    f = Frame((x, -0.26, 0), 0)
    flat(m, f, rect(0, 1.31, 0.88, 0.82), Finish("smooth", 0x20262B), 0.004)
    for row in range(3):
        v = 0.98 + 0.27 * row
        m.bar(f, -0.42, 0.42, v - 0.03, v - 0.012, 0.004, 0.05, SNOW)
        flat(m, f, rect(0, v - 0.045, 0.82, 0.022), Finish("lamp", 0xF6F4E8), 0.052)
        for k in range(6):
            m.lathe(x - 0.35 + 0.14 * k, -0.29, [(0.03, v), (0.032, v + 0.12), (0.014, v + 0.165), (0, v + 0.165)], Finish("lamp", tones[(k * 3 + row * 2) % len(tones)]), 6)
    flat(m, f, rect(0, 0.62, 0.88, 0.34), front, 0.004)
    write(m, f, -0.1, 0.62, 0.15, words, SNOW if front is not SNOW else RED, 0.008, 0.56)
    flat(m, f, rect(0, 0.28, 0.62, 0.18), BLACK, 0.004)
    m.bar(f, 0.3, 0.41, 0.52, 0.76, 0.004, 0.02, SILVER)


def japan_kiosk(m):
    """Two machines side by side, and the round holes of the bin beside them."""
    drinks_machine(m, -0.78, RED, SNOW, "あったか～い", (0xD8352F, 0x2F73B5, 0x3C9A5B, 0xF0BE1E, 0x6A4A38, 0xF1F0EB))
    drinks_machine(m, 0.24, SNOW, BLUE, "つめた～い", (0x2F73B5, 0xF1F0EB, 0x3C9A5B, 0xE0751F, 0x6A4A38))
    m.box(1.0, 0.05, 0, 0.42, 0.42, 0.98, Finish("smooth", 0x2F73B5))
    f = Frame((1.0, -0.16, 0), 0)
    for u in (-0.09, 0.09):
        flat(m, f, disc(u, 0.8, 0.066, 14), BLACK, 0.004)
    write(m, f, 0, 0.55, 0.09, "あきカン", SNOW, 0.005, 0.34)
    far(m, 2.6, 0.62, 1.82)


def china_kiosk(m):
    """Lockers where parcels wait, under a little roof with a line of light."""
    w = 2.7
    m.box(0, 0.05, 0.08, w, 0.5, 1.92, Finish("smooth", 0xE9EDE6))
    m.box(0, 0.05, 0, w - 0.08, 0.42, 0.08, CHARCOAL)
    f = Frame((0, -0.2, 0), 0)
    tone = Finish("smooth", 0x2FA06A)
    for k in range(6):
        u = -w / 2 + 0.24 + 0.445 * k
        if k == 3:
            # The screen that asks for the number.
            flat(m, f, rect(u, 1.32, 0.34, 0.26), Finish("lamp", 0xBFE3F5), 0.006)
            flat(m, f, rect(u, 0.98, 0.3, 0.2), CHARCOAL, 0.006)
            flat(m, f, rect(u, 0.5, 0.38, 0.62), tone, 0.004)
            write(m, f, u, 1.62, 0.12, "取件", tone, 0.006, 0.3)
            continue
        high = 0.14
        for j, size in enumerate((0.42, 0.26, 0.2, 0.2, 0.26, 0.32)):
            flat(m, f, rect(u, high + size / 2, 0.4, size - 0.025), Finish("smooth", 0xF7F8F4) if (j + k) % 5 else tone, 0.006)
            m.bar(f, u + 0.13, u + 0.16, high + size / 2 - 0.03, high + size / 2 + 0.03, 0.006, 0.02, CHARCOAL)
            high += size
    m.slab(rect(0, -0.08, w + 0.24, 0.95), 2.06, 2.13, tone, tone, SNOW)
    m.bar(f, -w / 2, w / 2, 1.86, 2.05, 0, 0.03, tone)
    write(m, f, 0, 1.955, 0.13, "智能快递柜  24小时自助", SNOW, 0.034, 2.4)
    m.slab(rect(0, -0.42, w, 0.05), 2.045, 2.06, COOL_LAMP, None, COOL_LAMP)
    far(m, w, 0.6, 2.1)


def korea_kiosk(m):
    """A stall on wheels under a red awning: rice cakes, fish cakes and steam."""
    m.box(0, 0.02, 0.16, 1.9, 0.8, 0.72, Finish("smooth", 0xD9DCDB), Finish("smooth", 0xBFC4C6))
    f = Frame((0, -0.38, 0), 0)
    flat(m, f, rect(0, 0.52, 1.86, 0.62), Finish("smooth", 0xD8412F), 0.004)
    write(m, f, 0, 0.56, 0.3, "떡볶이 · 어묵", SNOW, 0.008, 1.6)
    for x in (-0.7, 0.7):
        for y in (-0.25, 0.3):
            m.lathe(x, y, [(0.05, 0), (0.05, 0.16)], BLACK, 8)
    for x, y in ((-0.92, -0.36), (0.92, -0.36), (0.92, 0.4), (-0.92, 0.4)):
        m.tube([(x, y, 0.88), (x, y, 2.12 if y < 0 else 2.2)], 0.018, SILVER, 6)
    # Trays with the food.
    for x, tone in ((-0.6, 0xC23A1E), (0.0, 0xE2B46A), (0.58, 0xD9A24A)):
        m.slab(rect(x, 0.0, 0.52, 0.5), 0.88, 0.94, SILVER, Finish("gravel", tone))
    for k in range(6):
        x = 0.38 + 0.08 * k
        m.tube([(x, 0.05, 0.94), (x + 0.02, 0.16, 1.16)], 0.008, TEAK, 4)
    red, white = Finish("smooth", 0xC9352A), Finish("smooth", 0xF3EFE6)
    for k in range(8):
        a, b = -1.05 + 0.2625 * k, -1.05 + 0.2625 * (k + 1)
        tone = red if k % 2 else white
        m.face([(a, -0.72, 1.98), (b, -0.72, 1.98), (b, 0.1, 2.36), (a, 0.1, 2.36)], tone)
        m.face([(b, 0.55, 2.16), (a, 0.55, 2.16), (a, 0.1, 2.36), (b, 0.1, 2.36)], tone)
        m.face([(a, -0.72, 1.82), (b, -0.72, 1.82), (b, -0.72, 1.98), (a, -0.72, 1.98)], tone)
        m.face([(b, -0.715, 1.975), (a, -0.715, 1.975), (a, 0.1, 2.35), (b, 0.1, 2.35)], tone)
    m.lathe(0, 0.0, [(0, 1.72), (0.07, 1.74), (0.09, 1.82), (0.02, 1.92), (0.01, 2.2)], Finish("lamp", 0xFFD9A0), 10)
    far(m, 2.1, 1.2, 2.3)


def singapore_kiosk(m):
    """The cart of an ice cream seller, under a wide umbrella."""
    m.box(0, 0.05, 0.34, 1.25, 0.66, 0.62, Finish("smooth", 0xF2EFE6), SILVER)
    f = Frame((0, -0.28, 0), 0)
    flat(m, f, rect(0, 0.64, 1.18, 0.5), Finish("smooth", 0xF7D44C), 0.004)
    write(m, f, 0, 0.72, 0.17, "ICE CREAM", Finish("smooth", 0xC4312A), 0.008, 1.0)
    write(m, f, 0, 0.5, 0.11, "雪糕  $1.50", Finish("smooth", 0x1C56A8), 0.008, 0.9)
    for x in (-0.42, 0.42):
        m.tube([(x - 0.02, 0.4 + 0.27 * math.cos(a), 0.3 + 0.27 * math.sin(a)) for a in [2 * math.pi * k / 16 for k in range(17)]], 0.022, BLACK, 5)
    m.lathe(0.2, 0.05, [(0.12, 0.96), (0.12, 1.0), (0.04, 1.03), (0, 1.03)], SILVER, 12)
    m.lathe(-0.25, 0.05, [(0.09, 0.96), (0.09, 1.0), (0.03, 1.03), (0, 1.03)], SILVER, 12)
    m.tube([(0, 0.05, 0.96), (0, 0.05, 2.35)], 0.02, SILVER, 6)
    tones = (Finish("smooth", 0xD8352F), Finish("smooth", 0xF1F0EB), Finish("smooth", 0x2F73B5), Finish("smooth", 0xF0BE1E))
    for k in range(8):
        a, b = 2 * math.pi * k / 8, 2 * math.pi * (k + 1) / 8
        p, q = ((1.15 * math.cos(t), 0.05 + 1.15 * math.sin(t), 2.02) for t in (a, b))
        m.face([p, q, (0, 0.05, 2.42)], tones[k % 4])
        m.face([q, p, (0, 0.05, 2.41)], tones[k % 4])
    far(m, 1.7, 1.2, 2.4)


def ring(m, x, y, r, along, finish, thick=0.018, steps=12):
    """An upright wheel at a place, in the plane of a way on the ground."""
    c, s = along
    points = [(x + c * r * math.cos(t), y + s * r * math.cos(t), r + 0.01 + r * math.sin(t)) for t in (2 * math.pi * k / steps for k in range(steps + 1))]
    m.tube(points, thick, finish, 4)


def bicycle(m, x, y, turn, tone, basket=None, solid=False):
    """A city bicycle on its stand, its nose toward `turn` degrees from the front."""
    a = math.radians(turn)
    along = (math.sin(a), -math.cos(a))
    at = lambda d, z, e=0.0: (x + along[0] * d - along[1] * e, y + along[1] * d + along[0] * e, z)
    for d in (-0.52, 0.52):
        ring(m, *at(d, 0)[:2], 0.32, along, BLACK)
        if solid:
            ring(m, *at(d, 0)[:2], 0.17, along, tone, 0.03, 8)
        for k in range(3):
            t = math.pi * k / 3
            m.tube([at(d - 0.3 * math.cos(t), 0.33 - 0.3 * math.sin(t)), at(d + 0.3 * math.cos(t), 0.33 + 0.3 * math.sin(t))], 0.005, SILVER, 3)
    pipe = lambda path, r=0.02: m.tube(path, r, tone, 5)
    pipe([at(0.52, 0.33), at(0.36, 0.86)])
    pipe([at(0.38, 0.78), at(-0.08, 0.32)], 0.026)
    pipe([at(-0.08, 0.32), at(-0.24, 0.8)])
    pipe([at(-0.52, 0.33), at(-0.08, 0.32)], 0.014)
    pipe([at(-0.52, 0.33), at(-0.22, 0.7)], 0.014)
    m.tube([at(0.34, 0.96, -0.24), at(0.4, 1.0, -0.1), at(0.4, 1.0, 0.1), at(0.34, 0.96, 0.24)], 0.014, BLACK, 5)
    m.tube([at(0.37, 0.84), at(0.4, 1.0)], 0.014, SILVER, 5)
    hull(m, [[at(-0.36, 0.86, e) for e in (-0.09, 0.09)] + [at(-0.36, 0.9, e) for e in (0.09, -0.09)], [at(-0.1, 0.87, e) for e in (-0.025, 0.025)] + [at(-0.1, 0.9, e) for e in (0.025, -0.025)]], BLACK, False)
    m.tube([at(-0.24, 0.8), at(-0.25, 0.87)], 0.014, SILVER, 4)
    # A mudguard, and the basket before the bars.
    m.tube([at(-0.52 + 0.36 * math.cos(t), 0.33 + 0.36 * math.sin(t)) for t in (0.4, 1.1, 1.8, 2.5)], 0.02, tone, 4)
    if basket:
        low = [at(d, 0.72, e) for d, e in ((0.46, -0.11), (0.46, 0.11), (0.7, 0.11), (0.7, -0.11))]
        top = [at(d, 0.95, e) for d, e in ((0.42, -0.16), (0.42, 0.16), (0.78, 0.16), (0.78, -0.16))]
        hull(m, [low, top], basket, False)


def china_rack(m):
    """Bicycles for everybody, in the colours of three companies."""
    tones = (Finish("smooth", 0xF2C21E), Finish("smooth", 0x2E86D2), Finish("smooth", 0x3FB56A))
    for k in range(6):
        tone = tones[(0, 0, 1, 1, 0, 2)[k]]
        bicycle(m, -1.75 + 0.7 * k, 0.0, 32 + m.random.uniform(-4, 4), tone, CHARCOAL, True)
    far(m, 4.6, 1.5, 1.0)


def japan_rack(m):
    """Bicycles with baskets, before the station and every shop."""
    tones = (SILVER, Finish("smooth", 0x7A1F2B), Finish("smooth", 0x24375C), SNOW, Finish("smooth", 0x2F6B55), SILVER)
    for k in range(6):
        bicycle(m, -1.6 + 0.64 * k, 0.0, 30 + m.random.uniform(-5, 5), tones[k], SILVER)
    m.tube([(-1.95, 0.36, 0.22), (2.05, 0.36, 0.22)], 0.018, SILVER, 5)
    for x in (-1.95, 0.05, 2.05):
        m.tube([(x, 0.36, 0), (x, 0.36, 0.22)], 0.018, SILVER, 5)
    far(m, 4.4, 1.5, 1.0)


def moped(m, x, y, turn, tone, box):
    """The machine that brings supper to every flat."""
    a = math.radians(turn)
    along = (math.sin(a), -math.cos(a))
    at = lambda d, z, e=0.0: (x + along[0] * d - along[1] * e, y + along[1] * d + along[0] * e, z)
    for d in (-0.6, 0.62):
        ring(m, *at(d, 0)[:2], 0.21, along, BLACK, 0.055, 10)
        ring(m, *at(d, 0)[:2], 0.09, along, SILVER, 0.04, 8)
    section = lambda d, low, high, w: [at(d, low, -w), at(d, low, w), at(d, high, w), at(d, high, -w)]
    hull(m, [section(-0.85, 0.5, 0.66, 0.1), section(-0.6, 0.42, 0.74, 0.16), section(-0.1, 0.3, 0.72, 0.17), section(0.02, 0.24, 0.34, 0.16), section(0.38, 0.24, 0.32, 0.16)], tone)
    hull(m, [section(0.36, 0.26, 0.4, 0.19), section(0.46, 0.4, 0.98, 0.18), section(0.5, 0.8, 1.02, 0.08)], tone)
    hull(m, [section(-0.72, 0.74, 0.8, 0.13), section(-0.05, 0.72, 0.8, 0.12)], BLACK)
    m.tube([at(0.62, 0.22), at(0.44, 0.98)], 0.03, SILVER, 6)
    m.tube([at(0.36, 1.05, -0.3), at(0.44, 1.04, 0), at(0.36, 1.05, 0.3)], 0.02, BLACK, 5)
    hull(m, [section(-0.98, 0.82, 1.24, 0.22), section(-0.54, 0.82, 1.24, 0.22)], box, False)


def korea_rack(m):
    """Three mopeds with boxes that wait for the next order."""
    for k, (tone, box) in enumerate(((SNOW, Finish("smooth", 0x35B5AC)), (CHARCOAL, Finish("smooth", 0x2B2F33)), (RED, Finish("smooth", 0x35B5AC)))):
        moped(m, -1.15 + 1.15 * k, 0.0, 34 + 5 * (k - 1), tone, box)
    far(m, 3.8, 1.8, 1.2)


def singapore_rack(m):
    """Bicycles inside a yellow box on the ground, under a blue sign."""
    for a, b, c, d in ((0, -0.72, 4.3, 0.07), (0, 0.72, 4.3, 0.07), (-2.12, 0, 0.07, 1.5), (2.12, 0, 0.07, 1.5)):
        m.slab(rect(a, b, c, d), 0, 0.012, YELLOW, YELLOW)
    tones = (Finish("smooth", 0xE3692B), Finish("smooth", 0x2F6B55), SILVER, Finish("smooth", 0xE3692B), CHARCOAL)
    for k in range(5):
        bicycle(m, -1.5 + 0.72 * k, 0.0, 26 + m.random.uniform(-4, 4), tones[k], SILVER if k in (1, 2) else None)
    stand(m, 2.3)
    for turn in (0, 180):
        f = Frame((0, 0, 0), turn).moved(n=0.04)
        plate(m, f, soft(0, 2.05, 0.42, 0.42, 0.03), BLUE)
        write(m, f, 0, 2.05, 0.24, "P", SNOW, 0.024, 0.3)
    far(m, 4.4, 1.6, 2.3)


# Poles with wires. The client hangs the wires, see `wires` in `street.rs`.


def power_pole(m, high, arms, cans, box, stripes):
    """A pole of concrete with cross arms, insulators and transformers. The wires
    run along X, past the pole."""
    concrete = Finish("concrete", 0xB9B6AE)
    m.lathe(0, 0, [(0.17, 0), (0.095, high), (0, high)], concrete, 12)
    # Steps for whoever climbs it, one side after the other.
    for k in range(9):
        z, s = 2.2 + 0.45 * k, 1 if k % 2 else -1
        m.tube([(0, 0, z), (0.27 * s, 0, z)], 0.011, BOLT, 4)
    for k in range(6):
        low = 0.35 + 0.24 * k
        r = 0.178 - 0.0068 * low
        m.lathe(0, 0, [(r, low), (r - 0.0016, low + 0.24)], stripes[k % 2], 12)
    for z, half in arms:
        m.box(0, 0.12, z, 0.07, 2 * half, 0.075, GALVANISED)
        m.box(0.0, 0.12, z, 0.24, 0.1, 0.05, GALVANISED)
        for y in (-half + 0.08, 0.0 if half < 0.7 else -half * 0.33, half - 0.08):
            y = y if abs(y) > 0.05 else 0.2
            m.lathe(0, 0.12 + y, [(0.03, z + 0.075), (0.055, z + 0.12), (0.035, z + 0.15), (0.055, z + 0.18), (0.03, z + 0.22), (0, z + 0.23)], SNOW, 8)
    for x, y, z in cans:
        m.lathe(x, y, [(0, z), (0.2, z + 0.02), (0.22, z + 0.06), (0.22, z + 0.66), (0.19, z + 0.72), (0, z + 0.74)], Finish("smooth", 0xA9AEAD), 14)
        for k in (-1, 1):
            m.lathe(x + 0.09 * k, y, [(0.028, z + 0.72), (0.04, z + 0.78), (0.024, z + 0.86), (0, z + 0.86)], SNOW, 7)
        m.box(x / 2, y / 2 + 0.05, z + 0.3, abs(x) + 0.05, abs(y) + 0.05, 0.06, GALVANISED)
    for z in box:
        m.box(0, -0.2, z, 0.42, 0.2, 0.3, CHARCOAL)
        m.tube([(0.2, -0.2, z + 0.1), (0.3, -0.1, z + 0.4), (0.12, 0, z + 0.7)], 0.014, BLACK, 5)
        m.tube([(-0.2, -0.2, z + 0.12), (-0.34, -0.14, z + 0.32), (-0.1, 0, z + 0.62)], 0.012, BLACK, 5)


def japan_pole(m):
    """On every street of a Japanese town, with the name of the block on it."""
    power_pole(m, 10.6, ((10.0, 0.85), (9.1, 0.62)), ((0.0, -0.42, 7.5), (0.0, 0.5, 7.5)), (5.9,), (BLACK, YELLOW))
    f = Frame((0, -0.17, 0), 0)
    flat(m, f, rect(0, 2.55, 0.2, 0.86), Finish("smooth", 0x1F6B4E), 0.006)
    for k, letter in enumerate("本町三丁目"):
        write(m, f, 0, 2.89 - 0.17 * k, 0.12, letter, SNOW, 0.01, 0.14)
    # A lamp on an arm, as most have there.
    m.tube([(0, -0.1, 4.7), (0, -0.7, 4.95), (0, -1.0, 4.95)], 0.024, GALVANISED, 6)
    led(m, (0, -0.95, 4.95), (0, -1, -0.08), 0.5, 0.2, GALVANISED, reach=9)
    far(m, 0.4, 1.8, 10.6)


def korea_pole(m):
    """Taller and thicker, with a knot of cables that every flat adds to."""
    power_pole(m, 11.4, ((10.8, 0.95), (9.8, 0.7)), ((0.0, -0.46, 7.9), (0.0, 0.52, 7.9), (0.46, 0.0, 7.9)), (5.7, 6.3), (BLACK, YELLOW))
    for k in range(5):
        r, z = 0.2 + 0.03 * k, 6.0 + 0.16 * k
        points = [(r * 1.5 * math.cos(t), r * math.sin(t) * 0.8, z + 0.14 * math.sin(2 * t + k)) for t in (2 * math.pi * j / 10 for j in range(11))]
        m.tube(points, 0.012, BLACK, 4)
    f = Frame((0, -0.172, 0), 0)
    flat(m, f, rect(0, 2.3, 0.22, 0.5), Finish("smooth", 0xF7D44C), 0.006)
    write(m, f, 0, 2.38, 0.09, "주차", BLACK, 0.01, 0.18)
    write(m, f, 0, 2.22, 0.09, "금지", RED, 0.01, 0.18)
    far(m, 0.5, 2.0, 11.4)


DESIGNS = [
    globals()[f"{country}_{what}"]
    for country in ("china", "japan", "korea", "singapore")
    for what in ("lamp", "lamp_tall", "lantern", "signal", "stop", "crossing", "limit", "board", "shelter", "bench", "bin", "kiosk", "rack")
] + [road_mast, road_mast_side, tree_pit, japan_pole, korea_pole]
