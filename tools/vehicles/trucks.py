"""Trucks, buses and working vehicles. The first colour paints the cab or the
body, the second the load or the stripes."""
import math

from cars import arch_stops, beacon, hull, mirrors, onebox, panes, small_face
from shell import (
    ALLOY, AMBER, BAND, BLACK, CHROME, GLASS, GREY, HEAD, PAINT, PLATE, RUBBER, SEAM, SHADE, STEEL, TAIL, TRIM, WHITE,
    Finish, Wheel, outline, spline,
)

TIMBER = Finish("matte", 0x8A6B47)
CANVAS = Finish("matte", 0x4C5A48)
SIGN = Finish("lamp", 0xF0A53A)
DARK_SIGN = Finish("matte", 0x101214)
# A darker shade of the second colour.
BAND_DEEP = Finish("band", 0xB4B4B4)
SLAT = Finish("matte", 0x43484C)
WARNING = Finish("matte", 0xB3261E)

FLAT_NOSE = [(0, 0.03), (0.12, 0.0), (0.45, 0.02), (0.55, 0.06), (0.92, 0.22), (0.97, 0.28), (1, 0.42)]


def cab(m, y0, depth, width, height, sill, screen, lamp, wheel, nose=None, window=None, round_=False, finish=PAINT):
    """A tilting cab over the engine and the front axle. `y0` is its front."""
    half = width / 2
    at = lambda y: y0 + y
    side = [(0, 0.02), (0.08, 0.0), (0.55, 0.0), (0.8, 0.03), (0.92, 0.065), (0.97, 0.10), (1, 0.18)]
    nose = nose or FLAT_NOSE
    window = window or (0.24, depth - 0.24)
    plan = outline(at(0), at(depth), half, (0.05, 0.16, 0.16), (0.0, 0.05, 0.05), [*arch_stops([wheel], 1.16, m.fine), *map(at, window)], fine=m.fine)
    levels = hull.levels
    hull.levels = tuple(f for f, _ in side) + tuple(f for f, _ in nose)
    shell = hull(m, plan, sill, lambda y: height - 0.03, side, nose, [(0, 0), (0.95, 0), (1, 0.06)], [wheel], 1.16, finish, hinge=at(depth))
    hull.levels = levels
    m.cabin(screen[0] + 0.04, at(min(depth - 0.24, window[1] + 0.06)), 1, half - 0.10)
    small_face(m, shell, half, sill, lamp, screen, round_=round_)
    panes(m, shell, at, (window,), (screen[0] + 0.06, screen[1] - 0.04))
    if m.fine:
        m.seam(shell, at(0.23), (sill + 0.08, screen[1]))
        m.seam(shell, at(depth - 0.12), (sill + 0.08, screen[1]))
        z = screen[0] - 0.14
        m.patch(shell, (shell.side(at(depth - 0.36)), shell.side(at(depth - 0.18))), (z, z + 0.03), BLACK, 0.02)
        for s in (1, -1):
            m.box(s * (half - 0.08), at(depth * 0.55), sill - 0.16, 0.18, 0.42, 0.05, TRIM)
    mirrors(m, half, at(0.10), screen[0] + 0.25, 0.16, (0.08, 0.04, 0.17))
    return shell, at


def chassis(m, a, b, z, wheels, half):
    """Two rails, the axles, tanks and tail lamps."""
    if m.fine:
        m.pair(0.36, (a + b) / 2, z - 0.16, 0.09, b - a, 0.16, TRIM)
        m.box(half - 0.24, (a + b) / 2 - 0.35, z - 0.42, 0.34, 0.75, 0.32, STEEL)
        m.box(0.24 - half, (a + b) / 2 - 0.35, z - 0.40, 0.34, 0.6, 0.28, TRIM)
        for w in wheels:
            m.tube([(-half + 0.2, w.y, w.radius), (half - 0.2, w.y, w.radius)], 0.06, BLACK, 5)
    else:
        m.box(0, (a + b) / 2, z - 0.2, 1.0, b - a, 0.2, TRIM)
    for w in wheels:
        m.wheel(w)
    m.box(0, b - 0.03, z - 0.22, 2 * half - 0.12, 0.06, 0.13, TRIM)
    m.pair(half - 0.24, b + 0.005, z - 0.21, 0.26, 0.03, 0.11, TAIL)
    if m.fine:
        m.box(0, b + 0.005, z - 0.21, 0.36, 0.03, 0.11, PLATE)
        for s in (1, -1):
            m.quad([(s * (half - 0.06), wheels[-1].y + wheels[-1].radius + 0.1, z - 0.05), (s * (half - 0.40), wheels[-1].y + wheels[-1].radius + 0.1, z - 0.05), (s * (half - 0.40), wheels[-1].y + wheels[-1].radius + 0.1, 0.16), (s * (half - 0.06), wheels[-1].y + wheels[-1].radius + 0.1, 0.16)], BLACK)


def crate(m, a, b, half, low, high, finish, ribs=0, top=None, edge=GREY):
    """A closed load: a box with corner rails, ribs and doors at the back."""
    m.box(0, (a + b) / 2, low, 2 * half, b - a, high - low, finish, top=top or finish)
    if not m.fine:
        return
    for s in (1, -1):
        for y in (a, b):
            m.box(s * half, y, low, 0.05, 0.05, high - low + 0.01, edge)
        for z in (low, high - 0.04):
            m.box(s * half, (a + b) / 2, z, 0.045, b - a, 0.05, edge)
        for k in range(1, ribs + 1):
            m.box(s * (half + 0.005), a + (b - a) * k / (ribs + 1), low + 0.05, 0.02, 0.035, high - low - 0.09, finish)
    for z in (low, high - 0.04):
        m.box(0, b, z, 2 * half, 0.045, 0.05, edge)
    m.box(0, b + 0.004, low + 0.05, 0.02, 0.02, high - low - 0.09, SEAM)
    for x in (-0.35, 0.35):
        m.tube([(half * x, b + 0.03, low + 0.05), (half * x, b + 0.03, high - 0.06)], 0.015, STEEL, 4)


def gate(m, a, b, half, z, high, finish, posts=0):
    """The boards round an open deck."""
    m.box(0, (a + b) / 2, z - 0.06, 2 * half, b - a, 0.07, finish, top=TIMBER)
    for s in (1, -1):
        m.box(s * (half - 0.02), (a + b) / 2, z, 0.04, b - a, high, finish)
        if m.fine:
            for k in range(posts + 1):
                m.box(s * (half + 0.008), a + 0.05 + (b - a - 0.1) * k / max(1, posts), z - 0.03, 0.025, 0.06, high + 0.04, finish)
    for y in (a + 0.02, b - 0.02):
        m.box(0, y, z, 2 * half, 0.04, high, finish)


def parcels(m, a, b, half, z, count, tones=(0xA9865A, 0xB79566, 0x8E6F49, 0xC2A67C)):
    """Boxes on a deck."""
    random = m.random
    for k in range(count if m.fine else 2):
        w, d, h = random.uniform(0.35, 0.6), random.uniform(0.35, 0.6), random.uniform(0.25, 0.5)
        x = random.uniform(w / 2 - half, half - w / 2)
        y = a + d / 2 + (b - a - d) * ((k + random.random() * 0.6) / count if m.fine else k * 0.6)
        m.box(x, min(y, b - d / 2), z, w, d, h, Finish("matte", random.choice(tones)))


def kei_truck(m):
    """A Japanese farm and market truck, the smallest there is."""
    nose = [(0, 0.03), (0.14, 0.0), (0.45, 0.04), (0.52, 0.10), (0.92, 0.38), (0.97, 0.45), (1, 0.55)]
    a = -1.70
    wheels = [Wheel(a + 0.62, 0.265, 0.62, 0.15, "steel"), Wheel(a + 2.52, 0.265, 0.62, 0.15, "steel")]
    cab(m, a, 1.32, 1.47, 1.79, 0.32, (1.06, 1.64), 0.72, wheels[0], nose, (0.52, 1.18), round_=True)
    chassis(m, a + 1.1, 1.70, 0.62, wheels, 0.735)
    gate(m, a + 1.40, 1.70, 0.73, 0.68, 0.28, PAINT, 3)
    parcels(m, a + 1.5, 1.55, 0.62, 0.69, 5, (0x3F7A45, 0x4A8A50, 0xB58A4A, 0x5A6E8C))
    m.footing(a + 0.15, 1.6, 0.62)


def flatbed(m):
    """The one-ton truck behind every Korean shop."""
    a = -2.55
    nose = [(0, 0.03), (0.14, 0.0), (0.36, 0.03), (0.46, 0.20), (0.54, 0.34), (0.92, 0.78), (0.97, 0.86), (1, 1.0)]
    wheels = [Wheel(a + 0.86, 0.33, 0.74, 0.19, "steel"), Wheel(a + 3.50, 0.28, 0.70, 0.17, "steel", True)]
    cab(m, a, 1.72, 1.74, 1.96, 0.34, (1.14, 1.80), 0.82, wheels[0], nose, (0.86, 1.52))
    chassis(m, a + 1.5, 2.55, 0.74, wheels, 0.86)
    gate(m, a + 1.86, 2.55, 0.86, 0.80, 0.38, PAINT, 4)
    if m.fine:
        # A rack behind the cab, and a net of goods.
        for x in (-0.8, 0.8):
            m.tube([(x, a + 1.90, 0.8), (x, a + 1.90, 1.92)], 0.022, PAINT, 4)
        for z in (1.45, 1.70, 1.92):
            m.tube([(-0.8, a + 1.90, z), (0.8, a + 1.90, z)], 0.018, PAINT, 4)
    parcels(m, a + 2.0, 2.4, 0.76, 0.81, 9)
    m.footing(a + 0.2, 2.45, 0.75)


def lorry(m):
    """A Singaporean light lorry with a canopy over its deck."""
    a = -2.95
    wheels = [Wheel(a + 0.72, 0.38, 0.84, 0.2, "truck"), Wheel(a + 4.05, 0.38, 0.80, 0.2, "truck", True)]
    cab(m, a, 1.52, 1.98, 2.22, 0.42, (1.28, 2.02), 0.84, wheels[0], window=(0.46, 1.36))
    chassis(m, a + 1.3, 2.95, 0.90, wheels, 0.98)
    gate(m, a + 1.66, 2.95, 0.98, 0.97, 0.42, BAND, 4)
    y0, y1 = a + 1.70, 2.91
    posts = 4 if m.fine else 2
    for s in (1, -1):
        for k in range(posts):
            y = y0 + (y1 - y0) * k / (posts - 1)
            m.box(s * 0.95, y, 1.0, 0.045, 0.045, 1.42, STEEL)
    m.box(0, (y0 + y1) / 2, 2.42, 2.02, y1 - y0 + 0.16, 0.05, CANVAS)
    m.box(0, (y0 + y1) / 2, 2.47, 1.92, y1 - y0 + 0.1, 0.07, CANVAS, taper=0.18)
    parcels(m, y0 + 0.1, y1 - 0.2, 0.85, 0.98, 6)
    m.footing(a + 0.2, 2.8, 0.85)


def box_truck(m):
    """A delivery truck with a tall closed body and a wind deflector."""
    a = -3.15
    wheels = [Wheel(a + 0.78, 0.40, 0.88, 0.21, "truck"), Wheel(a + 4.45, 0.40, 0.84, 0.21, "truck", True)]
    cab(m, a, 1.62, 2.08, 2.32, 0.44, (1.34, 2.12), 0.88, wheels[0], window=(0.48, 1.44))
    chassis(m, a + 1.4, 3.15, 0.92, wheels, 1.05)
    crate(m, a + 1.78, 3.15, 1.07, 1.0, 3.08, BAND, 5, top=WHITE)
    # The deflector closes the step between the cab and the load.
    m.mesh([(-0.85, a + 0.95, 2.28), (0.85, a + 0.95, 2.28), (0.92, a + 1.62, 2.98), (-0.92, a + 1.62, 2.98), (-0.92, a + 1.62, 2.28), (0.92, a + 1.62, 2.28)], [(0, 1, 2, 3), (1, 5, 2), (0, 3, 4)], PAINT)
    if m.fine:
        # A chiller over the cab is common on food trucks: here a plain lamp row.
        for x in (-0.6, 0, 0.6):
            m.box(x, a + 1.0, 2.33, 0.12, 0.06, 0.05, AMBER)
    m.footing(a + 0.2, 3.0, 0.9)


def heavy(m, a, length, sill=0.55, axles=(1.25, 4.75, 6.05), rail=1.08):
    """The cab and three axles of a heavy truck."""
    wheels = [Wheel(a + axles[0], 0.50, 1.06, 0.28, "truck")]
    wheels += [Wheel(a + y, 0.50, 1.04, 0.25, "truck", True) for y in axles[1:]]
    cab(m, a, 2.02, 2.46, 2.86, sill, (1.62, 2.52), 0.98, wheels[0], window=(0.55, 1.62))
    if m.fine:
        # Steps, a sun visor and a grille.
        for s in (1, -1):
            m.box(s * 1.13, a + 0.45, 0.34, 0.2, 0.42, 0.06, TRIM)
        m.box(0, a + 0.12, 2.54, 2.0, 0.26, 0.05, TRIM)
        for z in (1.12, 1.24, 1.36):
            m.box(0, a + 0.02, z, 1.5, 0.05, 0.05, BLACK)
        for s in (1, -1):
            m.lathe((s * 0.62, a + 2.14, rail), (0, 0, 1), [(0.09, 0), (0.09, 1.7), (0.07, 1.78)], STEEL, 8)
    chassis(m, a + 1.8, a + length, rail, wheels, 1.22)
    m.footing(a + 0.3, a + length - 0.2, 1.05)
    return wheels


def dump(m):
    """A tipper with a ribbed steel body full of earth."""
    a = -3.85
    heavy(m, a, 7.7)
    y0, y1, low, high, half = a + 2.32, a + 7.75, 1.18, 2.36, 1.24
    slope = 0.42
    points = [(s * half, y, z) for s in (-1, 1) for y, z in ((y0, low), (y1 - slope, low), (y1, high), (y0, high))]
    m.mesh(points, [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (0, 4, 7, 3)], BAND)
    soil = Finish("matte", 0x6B5540)
    count = 5 if m.fine else 1
    if m.fine:
        # A heap, with a rough top.
        n, points, faces = 6, [], []
        for i in range(n + 1):
            for j in range(n + 1):
                x, y = (2 * i / n - 1) * (half - 0.04), y0 + 0.05 + (y1 - y0 - 0.1) * j / n
                rise = (1 - (2 * i / n - 1) ** 2) * (1 - (2 * j / n - 1) ** 2)
                points.append((x, y, high - 0.12 + 0.42 * rise + m.random.uniform(-0.05, 0.05)))
        for i in range(n):
            for j in range(n):
                k = i * (n + 1) + j
                faces.append((k, k + n + 1, k + n + 2, k + 1))
        m.mesh(points, faces, soil)
        for s in (1, -1):
            for k in range(count):
                y = y0 + 0.4 + (y1 - y0 - 1.1) * k / (count - 1)
                m.box(s * (half + 0.03), y, low + 0.03, 0.07, 0.10, high - low - 0.05, BAND)
            m.box(s * (half + 0.03), (y0 + y1) / 2, high - 0.09, 0.08, y1 - y0, 0.10, BAND)
        m.box(0, y0 - 0.32, high - 0.03, 2 * half - 0.2, 0.72, 0.06, BAND)
    else:
        m.quad([(-half, y0, high), (half, y0, high), (half, y1, high), (-half, y1, high)], soil, True)


def mixer(m):
    """A concrete mixer with its tilted drum."""
    a = -3.95
    heavy(m, a, 7.9)
    steps = 18 if m.fine else 8
    foot = (0, a + 2.55, 1.98)
    way = (0, math.cos(math.radians(13)), math.sin(math.radians(13)))
    drum = [(0.10, 0.0), (0.72, 0.12), (1.12, 1.25), (1.16, 2.2), (0.98, 3.3), (0.55, 4.55), (0.52, 4.62), (0.42, 4.60)]
    m.lathe(foot, way, drum, BAND, steps)
    if m.fine:
        # Painted spirals, which show that the drum turns.
        for turn in range(3):
            points = []
            for k in range(25):
                t = 0.25 + 4.1 * k / 24
                r = next(p + (q - p) * (t - b) / (c - b) for (p, b), (q, c) in zip(drum, drum[1:]) if b <= t <= c) + 0.012
                for w in (-0.10, 0.10):
                    ang = 2 * math.pi * (turn / 3 + 0.62 * k / 24) + w
                    y, z = math.cos(math.radians(13)), math.sin(math.radians(13))
                    points.append((r * math.sin(ang), foot[1] + y * t - z * r * math.cos(ang), foot[2] + z * t + y * r * math.cos(ang)))
            m.mesh(points, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(24)], PAINT, True, solid=False)
        for s in (1, -1):
            m.tube([(s * 0.9, a + 6.6, 1.1), (s * 0.55, a + 6.75, 2.5)], 0.05, PAINT, 5)
            m.tube([(s * 0.5, a + 2.62, 1.1), (s * 0.3, a + 2.62, 1.9)], 0.06, PAINT, 5)
        # Hopper, chute and ladder.
        m.box(0, a + 7.05, 3.02, 0.95, 0.62, 0.50, PAINT, taper=-0.12)
        m.mesh([(-0.28, a + 7.2, 2.55), (0.28, a + 7.2, 2.55), (0.22, a + 7.95, 1.45), (-0.22, a + 7.95, 1.45), (-0.30, a + 7.25, 2.68), (0.30, a + 7.25, 2.68), (0.24, a + 8.0, 1.58), (-0.24, a + 8.0, 1.58)], [(0, 3, 2, 1), (0, 4, 7, 3), (1, 2, 6, 5)], STEEL)
        for s in (0.62, 0.92):
            m.tube([(s, a + 7.5, 1.1), (s, a + 7.3, 3.2)], 0.02, STEEL, 4)
        for k in range(6):
            z = 1.35 + 0.32 * k
            m.tube([(0.62, a + 7.5 - 0.03 * k, z), (0.92, a + 7.5 - 0.03 * k, z)], 0.015, STEEL, 3)
    else:
        m.box(0, a + 7.05, 2.6, 0.95, 0.7, 0.9, PAINT)


# A short sea container: half of its length and width, and its height.
SEA_BOX = (3.03, 1.22, 2.59)


def slanted(m, shell, a, b, low, high, finish, lift):
    """A panel on the side of a shell from `a` to `b`, with a pair of heights for
    its lower and its upper edge. Both stay straight wherever the stations are."""
    u0, u1 = shell.side(a), shell.side(b)
    cuts = [u0, *(float(k) for k in range(math.floor(u0) + 1, math.ceil(u1)) if u0 + 1e-3 < k < u1 - 1e-3), u1]
    along = [(shell.at(u, shell.levels // 2).y - a) / (b - a) for u in cuts]
    rise = lambda pair, t: pair[0] + (pair[1] - pair[0]) * t
    for u, v, s, t in zip(cuts, cuts[1:], along, along[1:]):
        m.patch(shell, (u, v), ((rise(low, s), rise(low, t)), (rise(high, s), rise(high, t))), finish, lift)


def long_cab(m, y0, depth, half, wheel):
    """The tall cab of a long-distance lorry. Its roof climbs to the height of
    the load, its windscreen goes round the corners and its lamps lie in a
    bumper that stands out. `y0` is its front."""
    at = lambda y: y0 + y
    sill = 0.36
    roof = [(0, 2.96), (0.45, 3.06), (0.95, 3.32), (1.45, 3.54), (depth, 3.63)]
    top = spline([(at(y), z) for y, z in roof])
    nose = [(0, 0.09), (0.05, 0.015), (0.10, 0.0), (0.185, 0.0), (0.20, 0.055), (0.48, 0.075), (0.68, 0.15), (0.86, 0.25), (0.94, 0.38), (1, 0.66)]
    side = [(0, 0.035), (0.05, 0.0), (0.5, 0.0), (0.86, 0.035), (0.94, 0.085), (1, 0.20)]
    stops = [at(y) for y, _ in roof[1:-1]]
    plan = outline(at(0), at(depth), half, (0.09, 0.30, 0.26), (0.0, 0.32, 0.08), [*arch_stops([wheel], 1.15, m.fine), *stops, at(1.62)], fine=m.fine)
    levels = hull.levels
    hull.levels = tuple(f for f, _ in nose)
    shell = hull(m, plan, sill, top, side, nose, [(0, 0), (0.95, 0), (1, 0.08)], [wheel], 1.15, hinge=at(0.95))
    hull.levels = levels
    n, on = shell.nose, lambda y: shell.side(at(y))

    # The windscreen in its black frame, and a dark visor over it.
    m.cabin(1.70, at(1.56), 1, half - 0.12)
    if m.fine:
        m.patch(shell, (0, n(half * 0.985)), (1.60, 2.70), BLACK, 0.004)
    m.patch(shell, (0, n(half * 0.94)), (1.67, 2.62), GLASS, 0.009)
    if m.fine:
        ends = [n(half * 0.96) * k / 6 for k in range(7)]
        rows = []
        for u in ends:
            p, way = shell.at(u, shell.level(u, 2.76)), shell.normal(u, shell.level(u, 2.5))
            flat = math.hypot(way.x, way.y)
            x, y = way.x / flat, way.y / flat
            rows.append([(p.x + x * out, p.y + y * out, z) for out, z in ((0.0, 2.77), (0.19, 2.63), (0.18, 2.605), (0.0, 2.73))])
        for s in (1, -1):
            points = [(s * x, y, z) for row in rows for x, y, z in row]
            faces = [(4 * k + j, 4 * k + 4 + j, 4 * k + 5 + j, 4 * k + 1 + j) for k in range(6) for j in range(3)]
            faces = [f[::-1] for f in faces] if s > 0 else faces
            m.mesh(points, [*faces, (24, 25, 26, 27)], Finish("glass", 0x1B2024))
        # Two wipers, and marker lamps on the brow.
        for x in (-0.72, 0.10):
            foot, tip = (shell.at(n(abs(q)), shell.level(n(abs(q)), z)).y - 0.03 for q, z in ((x, 1.66), (x + 0.62, 1.86)))
            m.tube([(x, foot, 1.65), (x + 0.62, tip, 1.86)], 0.011, BLACK, 3)
        for x in (-0.80, -0.40, 0.0, 0.40, 0.80):
            u = n(abs(x))
            m.box(x, shell.at(u, shell.level(u, 2.86)).y - 0.005, 2.835, 0.13, 0.05, 0.045, AMBER)

    # The grille: a black field with slats, under a bright bar.
    m.patch(shell, (0, n(half * 0.80)), ((0.95, 1.04), (1.50, 1.50)), BLACK)
    if m.fine:
        for k in range(4):
            z = 1.03 + 0.105 * k
            m.patch(shell, (0, n(half * (0.70 + 0.02 * k))), (z, z + 0.05), SLAT, 0.026)
        m.patch(shell, (0, n(half * 0.80)), (1.475, 1.515), CHROME, 0.022)
        y = shell.at(0, shell.level(0, 1.25)).y
        m.lathe((0, y, 1.255), (0, -1, 0), [(0.12, 0.0), (0.12, 0.045), (0.095, 0.055)], CHROME, 14)
        m.disc((0, y - 0.052, 1.255), (0, -1, 0), 0.095, BAND, 14)

    # The bumper: lamps that go round the corners and an intake between them.
    m.patch(shell, (n(half * 0.56), on(0.52)), ((0.53, 0.61), (0.80, 0.80)), BLACK if m.fine else HEAD)
    m.patch(shell, (0, n(half * 0.50)), (0.47, 0.70), BLACK)
    if m.fine:
        m.patch(shell, (n(half * 0.60), n(half * 0.93)), ((0.60, 0.64), (0.735, 0.735)), HEAD, 0.014)
        m.patch(shell, (n(half * 0.60), on(0.42)), (0.755, 0.785), HEAD, 0.014)
        m.patch(shell, (n(half * 0.95), on(0.44)), ((0.64, 0.66), (0.735, 0.735)), AMBER, 0.014)
        m.patch(shell, (n(half * 0.62), n(half * 0.80)), (0.44, 0.50), HEAD, 0.010)
        for z in (0.51, 0.58):
            m.patch(shell, (0, n(half * 0.48)), (z, z + 0.03), SLAT, 0.018)
        m.plate(shell.at(0, shell.level(0, 0.65)).y - 0.02, 0.60, -1, 0.40)
        m.patch(shell, (0, on(0.80)), (0.365, 0.42), TRIM, 0.008)

    # The doors, with a stripe in the second colour.
    slanted(m, shell, at(0.60), at(depth - 0.10), (1.13, 1.13), (1.20, 1.50), BAND, 0.006)
    if m.fine:
        slanted(m, shell, at(0.58), at(1.52), (1.61, 1.71), (2.56, 2.60), BLACK, 0.007)
    slanted(m, shell, at(0.62), at(1.48), (1.65, 1.75), (2.51, 2.55), GLASS, 0.012)
    if m.fine:
        for y, low in ((0.53, 0.97), (1.60, 1.42)):
            m.seam(shell, at(y), (low, 2.72))
        m.seam(shell, at(1.98), (0.98, 3.30))
        m.patch(shell, (on(0.53), on(1.60)), (2.71, 2.724), SEAM, 0.004)
        m.patch(shell, (on(1.30), on(1.50)), (1.50, 1.545), CHROME, 0.022)
        # Two steps in a dark well behind the bumper.
        m.patch(shell, (on(0.56), on(0.82)), (0.44, 0.93), SHADE, 0.007)
        for s in (1, -1):
            for z in (0.47, 0.70):
                m.box(s * (half - 0.005), at(0.69), z, 0.07, 0.25, 0.035, STEEL)
        # Mirrors: a long one over a wide one.
        for s in (1, -1):
            x, y = s * (half + 0.11), at(0.33)
            for z in (2.44, 1.94):
                m.tube([(s * (half - 0.09), at(0.50), z), (x, y + 0.02, z)], 0.018, BLACK, 4)
            m.box(x, y, 2.10, 0.16, 0.10, 0.38, BLACK, taper=0.015)
            m.box(x, y, 1.88, 0.15, 0.09, 0.19, BLACK, taper=0.01)
            m.quad([(x - 0.062, y + 0.054, 2.13), (x + 0.062, y + 0.054, 2.13), (x + 0.055, y + 0.044, 2.45), (x - 0.055, y + 0.044, 2.45)][::-1], CHROME)
        # Flaps that lead the air past the gap to the load.
        for s in (1, -1):
            m.box(s * (half - 0.055), at(depth + 0.04), 0.98, 0.04, 0.30, 2.26, PAINT)
    return shell, at


def folds(a, b, count, out, deep):
    """The line of folded steel between two places, as `(along, height)`."""
    pitch = (b - a) / count
    line = [(a + pitch * (k + t), h) for k in range(count) for t, h in ((0.14, out), (0.36, deep), (0.64, deep), (0.86, out))]
    return [(a, out), *line, (b, out)]


def sheet(m, line, place, finish, flip=False):
    """Folded steel. `place` gives both ends of a fold from a point of its line."""
    points = [p for q in line for p in place(*q)]
    faces = [(2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1) for k in range(len(line) - 1)]
    m.mesh(points, [f[::-1] for f in faces] if flip else faces, finish)


def painted(m, line, shape, finish, lift=0.006):
    """Paint a convex shape, as `(y, z)`, on the folds of both sides."""
    def cut(shape, at, keep):
        out = []
        for (y, z), (p, q) in zip(shape, shape[1:] + shape[:1]):
            if keep * (y - at) >= 0:
                out.append((y, z))
            if (y - at) * (p - at) < 0:
                out.append((at, z + (q - z) * (at - y) / (p - y)))
        return out

    for (a, x0), (b, x1) in zip(line, line[1:]):
        part = cut(cut(shape, a, 1), b, -1) if shape[0] else []
        if len(part) < 3 or max(y for y, _ in part) - min(y for y, _ in part) < 1e-4:
            continue
        for s in (1, -1):
            points = [(s * (x0 + (x1 - x0) * (y - a) / (b - a) + lift), y, z) for y, z in part]
            m.quad(points if s > 0 else points[::-1], finish)


def container_lorry(m):
    """A long-distance lorry with a bare frame for a short sea container. What it
    carries is a `container` of its own. The lanes and the cranes of the harbour know
    its length and where its load lies, see `half` and `LOAD` in harbour/rounds.rs."""
    a, half = -4.25, 1.24
    at = lambda y: a + y
    front = Wheel(at(1.42), 0.50, 1.07, 0.29, "truck")
    rear = [Wheel(at(y), 0.50, 1.05, 0.25, "truck", True) for y in (5.72, 6.98)]
    long_cab(m, a, 2.12, half, front)
    for w in (front, *rear):
        m.wheel(w)
    m.footing(at(0.35), at(8.2), 1.05)

    # The frame, and between the axles a tank and a skirt in the cab's colour.
    end = at(8.40)
    for x in (0.40, -0.40) if m.fine else (0.0,):
        m.box(x, at(5.22), 0.84, 0.13 if m.fine else 0.94, 6.3, 0.29, TRIM)
    for s in (1, -1):
        m.box(s * 1.195, at(4.22), 0.50, 0.04, 1.60, 0.56, PAINT)
        m.box(s * 1.195, at(4.22), 0.42, 0.045, 1.60, 0.085, TRIM)
        if not m.fine:
            m.box(s * 0.92, at(2.72), 0.44, 0.5, 1.16, 0.52, STEEL)
    m.box(0, end - 0.02, 0.60, 2.36, 0.07, 0.17, TRIM)
    if not m.fine:
        m.pair(0.98, end + 0.02, 0.62, 0.34, 0.03, 0.13, TAIL)
        return
    # Beams across, and at the corners of the load what locks it.
    for y in (2.48, 3.98, 5.41, 6.84, 8.34):
        ends = y in (2.48, 8.34)
        m.box(0, at(y), 1.0, 2.40 if ends else 2.1, 0.20 if ends else 0.10, 0.15, PAINT if ends else TRIM)
        if ends:
            for s in (1, -1):
                m.box(s * 1.1, at(y), 1.15, 0.12, 0.10, 0.07, STEEL)
    m.pair(1.16, at(5.41), 1.0, 0.07, 5.8, 0.13, TRIM)
    for w in (front, *rear):
        m.tube([(-0.95, w.y, w.radius), (0.95, w.y, w.radius)], 0.07, BLACK, 6)
    for s in (1, -1):
        tank = [(0.20, 0.0), (0.285, 0.035), (0.285, 1.125), (0.20, 1.16)]
        m.lathe((s * 0.915, at(2.17), 0.72), (0, 1, 0), tank, ALLOY, 16)
        for y in (2.17, 3.33):
            m.disc((s * 0.915, at(y), 0.72), (0, -1 if y < 3 else 1, 0), 0.20, ALLOY, 16)
        for y in (2.46, 3.02):
            m.lathe((s * 0.915, at(y), 0.72), (0, 1, 0), [(0.292, 0.0), (0.292, 0.05)], BLACK, 16)
        m.box(s * 1.05, at(2.75), 1.005, 0.30, 1.16, 0.03, TRIM)
        # Skirt: joints, a stripe in the second colour, and side markers.
        x = s * 1.2165
        def flat(y, z, long, tall, finish, x=x, s=s):
            ring = [(x, at(y), z), (x, at(y + long), z), (x, at(y + long), z + tall), (x, at(y), z + tall)]
            m.quad(ring if s > 0 else ring[::-1], finish)
        flat(3.42, 0.92, 1.60, 0.07, BAND)
        flat(4.21, 0.50, 0.014, 0.56, SEAM)
        for y in (3.50, 4.86):
            flat(y, 0.70, 0.10, 0.045, AMBER)
        # Guards over the rear wheels, with a flap behind them.
        arc = [(math.radians(d)) for d in range(-4, 185, 21)]
        for w in rear:
            ring = [(w.y + 0.575 * math.cos(t), w.radius + 0.545 * math.sin(t)) for t in arc]
            points = [(s * x, y, z) for y, z in ring for x in (0.66, 1.21)] + [(s * 1.21, w.y + (y - w.y) * 0.93, w.radius + (z - w.radius) * 0.93) for y, z in ring]
            count = len(ring)
            faces = [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(count - 1)]
            faces += [(2 * k + 1, 2 * count + k, 2 * count + k + 1, 2 * k + 3) for k in range(count - 1)]
            m.mesh(points, faces if s > 0 else [f[::-1] for f in faces], BLACK)
        y = rear[-1].y + 0.60
        m.box(s * 0.935, y, 0.17, 0.53, 0.018, 0.55, BLACK)
        m.box(s * 0.935, y + 0.012, 0.21, 0.34, 0.006, 0.07, WHITE)
        # Round lamps at the back, and a striped board beside the plate.
        for x, finish in ((1.08, TAIL), (0.92, AMBER), (0.76, TAIL)):
            m.lathe((s * x, end + 0.012, 0.685), (0, 1, 0), [(0.074, 0.0), (0.074, 0.022)], STEEL, 10)
            m.disc((s * x, end + 0.036, 0.685), (0, 1, 0), 0.066, finish, 10)
        for k in range(4):
            q = s * (0.30 + 0.09 * k)
            ring = [(q, end + 0.018, 0.61), (q + s * 0.09, end + 0.018, 0.61), (q + s * 0.09, end + 0.018, 0.76), (q, end + 0.018, 0.76)]
            m.quad(ring[::-1] if s > 0 else ring, WHITE if k % 2 else WARNING)
    m.box(0, end + 0.015, 0.625, 0.46, 0.012, 0.12, PLATE)


def container(m):
    """A short sea container, no vehicle. The band paints it."""
    long, half, high = SEA_BOX
    y0, y1 = -long, long
    # The mark of a line: three bars that lean toward the nose, and a long one.
    marks = [[(y0 + y, 0.72), (y0 + y + 0.40, 0.72), (y0 + y - 0.02, 1.67), (y0 + y - 0.42, 1.67)] for y in (1.05, 1.67, 2.29)]
    marks.append([(y0 + 2.86, 0.72), (y1 - 0.62, 0.72), (y1 - 0.62, 0.86), (y0 + 2.80, 0.86)])
    if not m.fine:
        inner = half - 0.075
        m.box(0, (y0 + y1) / 2, 0.02, 2 * inner, y1 - y0 - 0.12, high - 0.06, BAND)
        for shape in marks:
            painted(m, [(y0, inner), (y1, inner)], shape, WHITE)
        return
    sides = folds(y0 + 0.15, y1 - 0.15, 20, half - 0.014, half - 0.050)
    for s in (1, -1):
        sheet(m, sides, lambda y, x: ((s * x, y, 0.12), (s * x, y, high - 0.07)), BAND, s < 0)
        # Posts and rails, with a casting at every corner.
        for y in (y0 + 0.08, y1 - 0.08):
            m.box(s * (half - 0.08), y, 0, 0.16, 0.16, high - 0.01, BAND)
            for z in (0.0, high - 0.115):
                m.box(s * (half - 0.085), y, z, 0.182, 0.182, 0.12, BAND_DEEP)
        for z, tall in ((0.01, 0.14), (high - 0.085, 0.07)):
            m.box(s * (half - 0.045), (y0 + y1) / 2, z, 0.09, y1 - y0 - 0.3, tall, BAND)
    for shape in marks:
        painted(m, sides, shape, WHITE)
    # Where its number is written, too far away to read.
    for y, z, wide in ((0.42, high - 0.36, 1.15), (0.42, high - 0.50, 0.58)):
        painted(m, sides, [(y1 - y - wide, z), (y1 - y, z), (y1 - y, z + 0.085), (y1 - y - wide, z + 0.085)], WHITE)
    sheet(m, folds(y0 + 0.12, y1 - 0.12, 13, high - 0.022, high - 0.044), lambda y, z: ((half - 0.07, y, z), (-half + 0.07, y, z)), BAND)
    sheet(m, folds(-half + 0.15, half - 0.15, 8, y0 + 0.02, y0 + 0.06), lambda x, y: ((x, y, 0.12), (x, y, high - 0.07)), BAND)
    for y in (y0 + 0.05, y1 - 0.05):
        for z, tall in ((0.01, 0.14), (high - 0.10, 0.085)):
            m.box(0, y, z, 2 * half - 0.3, 0.1, tall, BAND)
    # Two leaves, each with two bars, their handles and hinges.
    m.box(0, y1 - 0.07, 0.14, 2 * half - 0.3, 0.05, high - 0.22, BAND)
    m.box(0, y1 - 0.045, 0.15, 0.025, 0.012, high - 0.24, SEAM)
    for s in (1, -1):
        for z in (0.42, 1.02, 1.62, 2.16):
            m.box(s * 0.545, y1 - 0.045, z, 0.86, 0.022, 0.07, BAND_DEEP)
            m.box(s * 1.05, y1 - 0.01, z - 0.03, 0.09, 0.05, 0.13, BAND_DEEP)
        for x in (0.26, 0.76):
            m.tube([(s * x, y1 - 0.012, 0.04), (s * x, y1 - 0.012, high - 0.03)], 0.021, STEEL, 5)
            m.box(s * (x + 0.10), y1 + 0.004, 0.88, 0.25, 0.02, 0.045, STEEL)
    m.quad([(0.92, y1 - 0.03, 1.80), (0.48, y1 - 0.03, 1.80), (0.48, y1 - 0.03, 2.08), (0.92, y1 - 0.03, 2.08)], WHITE)


def crane_trolley(m):
    """What runs along the boom of a crane, no vehicle: a frame that hangs from wheels
    on the rails inside the girders, the wheels over which the ropes run, and before it
    the cab of the driver, which hangs lowest. The girders begin at `up`."""
    up, x, front = 2.7, 1.9, -4.5
    side = [(-2.4, 0.05), (-3.85, 0.05), (-4.32, 0.55), (front, 1.95), (-2.4, 1.95)]
    if not m.fine:
        m.box(0, 0, up - 0.36, 3.0, 4.6, 0.32, PAINT)
        m.box(x, -3.3, up - 0.34, 2.1, 1.9, 0.2, PAINT)
        m.box(x, -3.4, 1.95, 1.94, 2.2, 0.16, BAND)
        m.box(x, -3.35, 0.0, 1.84, 1.9, 0.5, BAND)
        m.box(x, -3.4, 0.5, 1.8, 2.1, 1.45, GLASS)
        return
    # The frame, and the wheels that it hangs from.
    m.pair(1.32, 0, up - 0.38, 0.28, 4.7, 0.34, PAINT)
    for y in (-2.2, -0.42, 0.42, 2.2):
        m.box(0, y, up - 0.36, 2.4, 0.24, 0.28, PAINT)
    for y in (-1.65, 1.65):
        m.pair(1.19, y, up - 0.1, 0.08, 0.9, 0.55, PAINT)
        for s in (1, -1):
            for w in (-0.27, 0.27):
                m.tube([(s * 1.24, y + w, up + 0.35), (s * 1.38, y + w, up + 0.35)], 0.15, STEEL, 12)
            m.box(s * 1.05, y, up + 0.1, 0.2, 0.42, 0.26, GREY)
    m.box(0, 0, up - 0.38, 0.7, 4.2, 0.04, STEEL)
    # Wheels for the ropes, where these end.
    for sx in (-0.55, 0.55):
        for y in (-1.0, 1.0):
            m.tube([(sx - 0.07, y, up - 0.24), (sx + 0.07, y, up - 0.24)], 0.25, STEEL, 14)
            m.tube([(sx - 0.1, y, up - 0.24), (sx + 0.1, y, up - 0.24)], 0.08, BLACK, 8)
            for s in (-0.12, 0.12):
                m.box(sx + s, y, up - 0.42, 0.03, 0.42, 0.36, PAINT)
    # Lamps that shine on the load.
    for y in (-2.45, 2.45):
        for sx in (-0.9, 0.9):
            m.box(sx, y, up - 0.62, 0.46, 0.16, 0.24, TRIM)
            m.quad([(sx - 0.19, y + 0.05, up - 0.63), (sx + 0.19, y + 0.05, up - 0.63), (sx + 0.19, y - 0.05, up - 0.63), (sx - 0.19, y - 0.05, up - 0.63)][::-1], HEAD)

    # The cab, on an arm beside the load.
    m.box(1.75, -2.75, up - 0.34, 2.2, 0.24, 0.24, PAINT)
    m.box(1.75, -3.85, up - 0.34, 2.2, 0.24, 0.24, PAINT)
    m.box(0.78, -3.1, up - 0.32, 0.22, 1.7, 0.2, PAINT)
    for sx in (-0.75, 0.75):
        for y in (-2.75, -3.85):
            m.box(x + sx, y, 2.08, 0.1, 0.1, 0.3, TRIM)
    m.box(x, -3.44, 1.95, 2.0, 2.3, 0.14, BAND)
    m.box(x, front - 0.12, 1.98, 1.9, 0.24, 0.07, TRIM)
    half = 0.92
    for s in (1, -1):
        wall = lambda points: [(x + s * half, y, z) for y, z in points][:: 1 if s < 0 else -1]
        # A solid wall below and behind, and glass before the driver.
        m.quad(wall([(-2.4, 0.05), (-2.4, 0.62), (-4.335, 0.62), (-4.32, 0.55), (-3.85, 0.05)]), BAND, True)
        m.quad(wall([(-2.4, 0.62), (-2.4, 1.95), (-2.95, 1.95), (-2.95, 0.62)]), BAND, True)
        m.quad(wall([(-2.95, 0.62), (-2.95, 1.95), (front, 1.95), (-4.335, 0.62)]), GLASS, True)
        ring = [(x + s * half, y, z) for y, z in side]
        for a, b in zip(ring, ring[1:] + ring[:1]):
            m.tube([a, b], 0.045, BAND, 4)
        m.tube([(x + s * half, -2.95, 0.62), (x + s * half, -2.95, 1.95)], 0.035, BAND, 4)
        m.quad([(x + s * (half + 0.004), y, z) for y, z in ((-2.4, 0.3), (-2.4, 0.44), (-4.2, 0.44), (-4.09, 0.3))][:: 1 if s < 0 else -1], PAINT)
    back = [(x - half, -2.4, 0.0), (x + half, -2.4, 0.0), (x + half, -2.4, 1.95), (x - half, -2.4, 1.95)]
    m.quad(back[::-1], BAND, True)
    m.quad([(px, py - 0.02, pz) for px, py, pz in back], TRIM, True)
    m.quad([(x - 0.4, -2.39, 0.1), (x + 0.4, -2.39, 0.1), (x + 0.4, -2.39, 1.8), (x - 0.4, -2.39, 1.8)][::-1], PAINT)
    m.box(x, -2.85, 0.0, 1.84, 0.9, 0.06, TRIM)
    # The windows in front are open to the eye: bars, and behind them who drives.
    for sx in (-0.31, 0.31):
        path = [(x + sx, y, z) for y, z in side[1:4]]
        m.tube(path, 0.022, BAND, 4)
    for y, z in ((-3.35, 0.05), side[1], side[2], side[3]):
        m.tube([(x - half, y, z), (x + half, y, z)], 0.04, BAND, 4)
    seat, vest, skin = Finish("matte", 0x23364C), Finish("matte", 0xE8702A), Finish("matte", 0xC99A78)
    m.box(x, -3.2, 0.06, 0.2, 0.2, 0.34, TRIM)
    m.box(x, -3.22, 0.4, 0.54, 0.54, 0.13, seat)
    m.box(x, -2.94, 0.5, 0.5, 0.12, 0.72, seat)
    for s in (1, -1):
        m.box(x + s * 0.43, -3.42, 0.3, 0.2, 0.72, 0.42, GREY)
        m.tube([(x + s * 0.43, -3.62, 0.7), (x + s * 0.43, -3.66, 0.86)], 0.022, BLACK, 4)
        m.tube([(x + s * 0.2, -3.12, 0.98), (x + s * 0.34, -3.3, 0.78), (x + s * 0.42, -3.58, 0.84)], 0.055, vest, 5)
        m.tube([(x + s * 0.12, -3.2, 0.56), (x + s * 0.13, -3.62, 0.56), (x + s * 0.13, -3.7, 0.12)], 0.075, seat, 5)
    m.box(x, -3.12, 0.52, 0.42, 0.25, 0.56, vest, taper=0.03)
    m.ball((x, -3.17, 1.24), (0.1, 0.11, 0.13), skin)
    m.ball((x, -3.15, 1.31), (0.13, 0.15, 0.1), WHITE)
    # A step behind the door, and a lamp on the roof.
    m.box(x, -2.1, 0.0, 1.8, 0.56, 0.05, STEEL)
    for s in (1, -1):
        m.tube([(x + s * 0.88, -1.84, 0.03), (x + s * 0.88, -1.84, 1.0), (x + s * 0.88, -2.38, 1.0)], 0.022, BAND, 4)
        m.tube([(x + s * 0.88, -1.84, 0.03), (x + s * 0.88, -1.84, up - 0.3)], 0.02, STEEL, 4)
    m.tube([(x - 0.88, -1.84, 1.0), (x + 0.88, -1.84, 1.0)], 0.022, BAND, 4)
    m.box(x + 0.7, -4.2, 2.09, 0.14, 0.14, 0.12, AMBER)


def crane_spreader(m):
    """The frame that takes hold of a container, no vehicle. It rests on the four
    corners of one and hangs from `crane_ropes`, which end at its wheels."""
    long, half, _ = SEA_BOX
    if not m.fine:
        m.box(0, 0, 0.1, 1.2, 2.5, 0.36, PAINT)
        m.pair(0.36, 0, 0.14, 0.26, 2 * long - 0.2, 0.22, PAINT)
        for y in (0.15 - long, long - 0.15):
            m.box(0, y, 0.1, 2 * half, 0.28, 0.28, PAINT)
        return
    # A frame, and beams that slide out of it for longer boxes.
    m.pair(0.42, 0, 0.12, 0.34, 3.3, 0.34, PAINT)
    m.pair(0.42, 0, 0.17, 0.22, 2 * long - 0.4, 0.23, BAND)
    for y in (-1.62, 1.62):
        m.pair(0.42, y, 0.09, 0.4, 0.1, 0.4, PAINT)
    for y in (-1.45, -0.5, 0.5, 1.45):
        m.box(0, y, 0.14, 0.6, 0.18, 0.28, PAINT)
    for t in (1, -1):
        y = t * (long - 0.15)
        m.box(0, y, 0.12, 2 * half - 0.4, 0.28, 0.3, PAINT)
        # Braces to the corners.
        for s in (1, -1):
            m.tube([(s * 0.5, t * (long - 0.95), 0.28), (s * (half - 0.22), y, 0.28)], 0.06, PAINT, 5)
            x = s * (half - 0.13)
            m.box(x, y, 0.06, 0.26, 0.3, 0.38, TRIM)
            m.box(x, y, 0.0, 0.14, 0.16, 0.07, STEEL)
            m.tube([(x, y, 0.44), (x, y, 0.56)], 0.06, STEEL, 8)
            # Flaps that find the corner, folded up.
            for a, b in (((half, y - 0.13), (half, y + 0.13)), ((x - 0.12, t * long), (x + 0.12, t * long))):
                way = (s * 0.07, 0.0) if a[0] == b[0] else (0.0, t * 0.04)
                low = [(*a, 0.12), (*b, 0.12)]
                high = [(b[0] + way[0], b[1] + way[1], 0.62), (a[0] + way[0], a[1] + way[1], 0.62)]
                m.quad([*low, *high], BAND, True)
                m.quad([*low, *high][::-1], BAND, True)
            for k in range(3):
                m.box(s * (0.32 + 0.24 * k), y, 0.115, 0.11, 0.29, 0.31, BLACK)
        m.box(0, y, 0.42, 0.16, 0.12, 0.09, AMBER)
    # The block that the ropes hold: four wheels between plates.
    m.box(0, 0, 0.46, 1.5, 2.5, 0.08, TRIM)
    for y in (-1.0, 1.0):
        for x in (-0.55, 0.55):
            m.tube([(x - 0.06, y, 0.7), (x + 0.06, y, 0.7)], 0.22, STEEL, 14)
            m.tube([(x - 0.15, y, 0.7), (x + 0.15, y, 0.7)], 0.06, BLACK, 8)
            for s in (-0.11, 0.11):
                m.box(x + s, y, 0.52, 0.035, 0.42, 0.32, PAINT, taper=0.0)
        m.box(0, y, 0.54, 0.86, 0.12, 0.14, PAINT)
    # The basket in which its cable coils up, the pump and its hoses.
    m.lathe((0, 0, 0.54), (0, 0, 1), [(0.3, 0.0), (0.4, 0.42), (0.37, 0.42), (0.28, 0.06)], STEEL, 14)
    m.disc((0, 0, 0.68), (0, 0, 1), 0.3, BLACK, 14)
    m.box(0, -1.9, 0.38, 0.5, 0.42, 0.26, GREY)
    m.tube([(0.2, -1.7, 0.5), (0.24, -0.9, 0.46), (0.24, 1.2, 0.46), (0.3, 2.3, 0.44)], 0.022, BLACK, 4)
    m.tube([(-0.2, -1.7, 0.5), (-0.24, -2.3, 0.46), (-0.3, -2.75, 0.45)], 0.022, BLACK, 4)


def crane_ropes(m):
    """Three metres of the four ropes of a crane, no vehicle. As many as it takes
    hang one over another."""
    for x in (-0.55, 0.55):
        for y in (-1.0, 1.0):
            if m.fine:
                m.tube([(x, y, 0.0), (x, y, 3.0)], 0.03, BLACK, 5)
            else:
                m.box(x, y, 0.0, 0.06, 0.06, 3.0, BLACK)


def barrier_arm(m):
    """The arm of a barrier, no vehicle. It is hung near the middle, points
    forward and has a weight behind. What drives lifts it."""
    m.box(0, 0.24, 0.0, 0.13, 0.5, 0.2, TRIM)
    count = 8 if m.fine else 4
    long = 3.6 / count
    for k in range(count):
        m.box(0, -long * (k + 0.5), 0.035, 0.075, long, 0.11, PAINT if k % 2 else BAND)
    if m.fine:
        m.tube([(-0.09, 0, 0.1), (0.09, 0, 0.1)], 0.1, STEEL, 10)
        for y in (-1.2, -2.4, -3.5):
            m.box(0, y, 0.145, 0.05, 0.08, 0.05, SIGN)


def fire_engine(m):
    """A pumper with lockers, hoses and a ladder on its roof."""
    a = -3.75
    wheels = [Wheel(a + 1.25, 0.48, 1.02, 0.27, "truck"), Wheel(a + 5.35, 0.48, 1.00, 0.24, "truck", True)]
    # Two rows of seats need a long cab.
    shell, at = cab(m, a, 3.05, 2.42, 2.78, 0.52, (1.58, 2.42), 0.96, wheels[0], window=(0.52, 1.40))
    panes(m, shell, at, ((1.72, 2.72),), (1.64, 2.38))
    chassis(m, a + 2.8, 3.75, 0.98, wheels, 1.2)
    y0, y1 = a + 3.12, 3.72
    m.box(0, (y0 + y1) / 2, 0.98, 2.42, y1 - y0, 1.72, PAINT, top=Finish("matte", 0x9FA3A5))
    for s in (1, -1):
        for k in range(4 if m.fine else 1):
            # Roller shutters.
            w = (y1 - y0) / (4 if m.fine else 1)
            y = y0 + w * (k + 0.5)
            low = 1.72 if k == 2 and m.fine else 1.06
            x = s * 1.216
            q = lambda z0, z1, f, x=x, y=y, w=w: m.quad([(x, y - w / 2 + 0.06, z0), (x, y + w / 2 - 0.06, z0), (x, y + w / 2 - 0.06, z1), (x, y - w / 2 + 0.06, z1)], f)
            q(low, 2.50, Finish("chrome", 0xB9BDC0))
            if m.fine:
                for j in range(1, 7):
                    z = low + (2.50 - low) * j / 7
                    m.quad([(x + s * 0.003, y - w / 2 + 0.06, z - 0.008), (x + s * 0.003, y + w / 2 - 0.06, z - 0.008), (x + s * 0.003, y + w / 2 - 0.06, z + 0.008), (x + s * 0.003, y - w / 2 + 0.06, z + 0.008)], GREY)
    stripe = (shell.side(at(0.1)), shell.stations - 1.0)
    m.patch(shell, stripe, (1.12, 1.26), BAND)
    beacon(m, a + 0.75, 2.75, 1.7)
    m.pair(0.95, 3.6, 2.70, 0.24, 0.16, 0.13, Finish("lamp", 0xC4161B))
    if m.fine:
        # The ladder.
        for x in (0.25, 0.75):
            m.box(x, 1.1, 2.98, 0.06, 5.0, 0.09, STEEL)
        for k in range(14):
            m.box(0.5, -1.2 + k * 0.35, 3.0, 0.46, 0.04, 0.04, STEEL)
        for y in (-0.9, 3.2):
            m.box(0.5, y, 2.7, 0.62, 0.06, 0.30, TRIM)
        # A reel of hose.
        m.lathe((-0.85, 2.3, 2.96), (1, 0, 0), [(0.28, 0), (0.28, 0.5)], RUBBER, 12)
        m.disc((-0.85, 2.3, 2.96), (-1, 0, 0), 0.30, STEEL, 12)
        m.disc((-0.35, 2.3, 2.96), (1, 0, 0), 0.30, STEEL, 12)
        m.box(0, a - 0.06, 0.50, 2.36, 0.18, 0.24, WHITE)
    else:
        m.box(0.5, 1.1, 2.72, 0.6, 5.0, 0.3, STEEL)


def garbage(m):
    """A refuse truck that presses its load from the back."""
    a = -3.2
    wheels = [Wheel(a + 0.82, 0.42, 0.92, 0.22, "truck"), Wheel(a + 4.30, 0.42, 0.88, 0.22, "truck", True)]
    cab(m, a, 1.66, 2.14, 2.34, 0.46, (1.36, 2.14), 0.90, wheels[0], window=(0.48, 1.46))
    chassis(m, a + 1.4, 2.9, 0.94, wheels, 1.07)
    y0, y1 = a + 1.80, 2.15
    m.box(0, (y0 + y1) / 2, 0.98, 2.16, y1 - y0, 1.62, BAND, top=BAND)
    # The hopper at the back, sloping inward at its foot.
    s0, s1 = 2.17, 3.12
    points = [(s * 1.05, y, z) for s in (-1, 1) for y, z in ((s0, 0.72), (s1 - 0.25, 0.72), (s1, 1.15), (s1 - 0.18, 2.35), (s0, 2.62))]
    m.mesh(points, [(0, 4, 3, 2, 1), (5, 6, 7, 8, 9), (0, 1, 6, 5), (1, 2, 7, 6), (3, 4, 9, 8)], PAINT)
    m.quad([(-0.95, s1 - 0.015, 1.22), (0.95, s1 - 0.015, 1.22), (0.95, s1 - 0.15, 2.2), (-0.95, s1 - 0.15, 2.2)], SHADE)
    if m.fine:
        for s in (1, -1):
            for k in range(4):
                m.box(s * 1.09, y0 + 0.35 + (y1 - y0 - 0.7) * k / 3, 1.0, 0.05, 0.09, 1.58, BAND)
            m.box(s * 1.09, (y0 + y1) / 2, 2.52, 0.05, y1 - y0, 0.08, BAND)
            m.tube([(s * 1.08, 2.35, 1.0), (s * 1.08, 2.75, 2.25)], 0.045, STEEL, 5)
        m.box(0, 2.62, 2.45, 0.5, 0.12, 0.12, AMBER)
        m.box(0, s1 + 0.12, 0.52, 1.9, 0.26, 0.04, TRIM)
    m.footing(a + 0.2, 3.0, 0.9)


# Buses


def bus(m, length, width, height, axles, sill=0.30, belt=1.08, head=2.40, face="flat", doors=(), door_side=-1, radius=0.47, spans=None, stripe=None, roof=True, lower=False):
    """A city bus. `doors` are the places of its doors on the kerb's side."""
    nose = {
        "flat": [(0, 0.05), (0.1, 0.0), (0.5, 0.03), (0.9, 0.12), (0.96, 0.18), (1, 0.30)],
        "raked": [(0, 0.05), (0.1, 0.0), (0.3, 0.03), (0.6, 0.18), (0.9, 0.44), (0.96, 0.54), (1, 0.72)],
        "round": [(0, 0.05), (0.1, 0.0), (0.32, 0.02), (0.6, 0.10), (0.86, 0.30), (0.95, 0.46), (1, 0.72)],
    }[face]
    side = [(0, 0.02), (0.05, 0.0), (0.5, 0.0), (0.86, 0.02), (0.94, 0.06), (0.98, 0.12), (1, 0.22)]
    half = width / 2
    spans = spans or [(k * 1.32 + 1.5, k * 1.32 + 2.74) for k in range(int((length - 2.1) / 1.32))]
    corner = {"flat": (0.05, 0.16, 0.16), "raked": (0.10, 0.30, 0.28), "round": (0.14, 0.42, 0.36)}[face]
    shell, at = onebox(m, length, width, height, axles, nose, side, sill=sill, radius=radius, corner=corner, back=(0.04, 0.18, 0.16), stops=[y for s in spans for y in s], wheel="truck", gap=1.14, hinge=1.4)
    n, t, end = shell.nose, shell.tail, shell.stations - 1.0
    # One band of dark glass, with thin posts between its panes.
    m.cabin(belt + 0.04, at(1.9), int((length - 2.4) / 0.86), half - 0.08)
    m.patch(shell, (shell.side(at(spans[0][0])), shell.side(at(spans[-1][1]))), (belt, head), GLASS if not m.fine else BLACK, 0.005)
    if m.fine:
        for a, b in spans:
            m.patch(shell, (shell.side(at(a) + 0.03), shell.side(at(b) - 0.03)), (belt + 0.03, head - 0.04), GLASS, 0.009)
            m.patch(shell, (shell.side(at(a) + 0.03), shell.side(at(b) - 0.03)), (head - 0.38, head - 0.355), BLACK, 0.012)
    panes(m, shell, at, ((0.42, 1.36),), (belt + 0.02, head))
    # The nose: a deep windscreen under a lit destination.
    low = belt - (0.0 if face == "flat" else 0.12)
    m.patch(shell, (0, n(half * 0.94)), (low, head + 0.02), GLASS)
    if m.fine:
        m.patch(shell, (0, n(half * 0.012)), (low, head), BLACK, 0.012)
        m.patch(shell, (0, n(half * 0.80)), (head + 0.05, head + 0.31), DARK_SIGN, 0.012)
        m.patch(shell, (0, n(half * 0.58)), (head + 0.11, head + 0.25), SIGN, 0.016)
        for s in (0.05, 0.42):
            m.tube([(s, shell.at(0, shell.level(0, low)).y - 0.03, low + 0.02), (s + 0.42, shell.at(0, shell.level(0, low + 0.55)).y - 0.02, low + 0.55)], 0.012, BLACK, 3)
        m.patch(shell, (0, n(half * 0.9)), (sill + 0.02, sill + 0.13), TRIM)
        m.plate(shell.at(0, shell.level(0, sill + 0.2)).y - 0.004, sill + 0.155, -1, 0.42)
    lamp = sill + 0.42
    if face == "round":
        for s in (1, -1):
            for x in (0.80, 0.60):
                u = n(half * x)
                p = shell.at(u, shell.level(u, lamp))
                m.disc((s * p.x, p.y - 0.02, p.z), (s * 0.15, -1, 0), 0.10, HEAD, 12 if m.fine else 6)
    else:
        m.patch(shell, (n(half * 0.60), n(half * 0.94)), (lamp - 0.09, lamp + 0.09), HEAD)
        if m.fine:
            m.patch(shell, (n(half * 0.60), n(half * 0.70)), (lamp - 0.09, lamp + 0.09), AMBER, 0.012)
    # The tail: a window, an engine grille and lamps.
    m.patch(shell, (t(half * 0.80), end), (belt + 0.25, head - 0.05), GLASS)
    m.patch(shell, (t(half * 0.96), t(half * 0.82)), (sill + 0.35, sill + 0.85), TAIL)
    if m.fine:
        m.patch(shell, (t(half * 0.96), t(half * 0.82)), (sill + 0.52, sill + 0.64), AMBER, 0.012)
        m.patch(shell, (t(half * 0.62), end), (sill + 0.22, sill + 0.62), BLACK)
        for k in range(4):
            m.patch(shell, (t(half * 0.60), end), (sill + 0.27 + k * 0.09, sill + 0.30 + k * 0.09), GREY, 0.012)
        m.patch(shell, (t(half * 0.42), end), (head + 0.06, head + 0.26), SIGN, 0.012)
        m.plate(shell.at(end, shell.level(end, sill + 0.75)).y - 0.004, sill + 0.69, 1, 0.42)
    # Colour: a stripe below the windows, or everything under them.
    a, b = stripe or (belt - 0.26, belt - 0.06)
    m.patch(shell, (shell.side(at(0.30)), shell.side(at(length - 0.25))), (a, b), BAND, 0.004)
    for y, w in doors:
        u = (shell.side(at(y)), shell.side(at(y + w)))
        m.patch(shell, u, (sill + 0.02, head), BLACK, 0.014, (door_side,))
        if m.fine:
            for k in (0, 1):
                p = y + w * k / 2
                m.patch(shell, (shell.side(at(p + 0.06)), shell.side(at(p + w / 2 - 0.06))), (sill + 0.12, head - 0.08), GLASS, 0.018, (door_side,))
    if roof:
        m.box(0, at(length * 0.36), height - 0.03, 1.5, 2.1, 0.22, WHITE, taper=0.12)
        m.box(0, at(length * 0.74), height - 0.03, 1.3, 1.5, 0.16, WHITE, taper=0.10)
    if m.fine:
        for s in (1, -1):
            # Mirrors on long arms.
            m.tube([(s * (half - 0.12), at(0.2), head + 0.1), (s * (half + 0.10), at(-0.16), head), (s * (half + 0.12), at(-0.18), head - 0.18)], 0.022, BLACK, 4)
            m.box(s * (half + 0.12), at(-0.18), head - 0.58, 0.2, 0.09, 0.40, BLACK)
    return shell, at


def bus_japan(m):
    """A square Japanese city bus with one step and a door in the middle."""
    bus(m, 10.4, 2.48, 3.02, (2.05, 7.35), sill=0.32, belt=1.22, head=2.36, face="flat", doors=((0.45, 0.95), (4.10, 1.25)), door_side=1, stripe=(0.62, 1.02))


def bus_korea(m):
    """A bold, single-coloured bus with a deep raked windscreen."""
    bus(m, 11.0, 2.49, 3.12, (2.35, 8.10), sill=0.26, belt=1.02, head=2.46, face="raked", doors=((0.50, 1.15), (5.0, 1.30)), stripe=(0.34, 0.46))


def bus_china(m):
    """A long bus with a round nose and gas bottles on its roof."""
    _, at = bus(m, 12.0, 2.50, 3.10, (2.55, 8.70), sill=0.27, belt=1.06, head=2.46, face="round", doors=((0.55, 1.20), (5.55, 1.30)), stripe=(0.50, 0.92), roof=False)
    m.box(0, at(4.0), 3.06, 1.6, 3.2, 0.26, WHITE, taper=0.12)
    if m.fine:
        for s in (-0.38, 0.38):
            m.lathe((s, at(6.4), 3.22), (0, 1, 0), [(0.05, 0), (0.17, 0.12), (0.17, 1.9), (0.05, 2.02)], GREY, 9)


def double_decker(m):
    """Singapore's two-deck bus."""
    length, half = 11.6, 1.25
    spans = [(k * 1.32 + 1.5, k * 1.32 + 2.74) for k in range(7)]
    shell, at = bus(m, length, 2.50, 4.35, (2.55, 8.35), sill=0.26, belt=1.02, head=1.98, face="raked", doors=((0.50, 1.15), (5.15, 1.30)), door_side=1, spans=spans, stripe=(2.10, 2.36), roof=False)
    upper = [(0.62, 1.40), *spans, (10.78, 11.30)]
    m.cabin(2.90, at(1.6), 11, half - 0.08)
    m.patch(shell, (shell.side(at(0.62)), shell.side(at(11.3))), (2.86, 3.80), GLASS if not m.fine else BLACK, 0.005)
    if m.fine:
        for a, b in upper:
            m.patch(shell, (shell.side(at(a) + 0.03), shell.side(at(b) - 0.03)), (2.90, 3.76), GLASS, 0.009)
    n, t, end = shell.nose, shell.tail, shell.stations - 1.0
    m.patch(shell, (0, n(half * 0.94)), (2.82, 3.84), GLASS)
    m.patch(shell, (t(half * 0.80), end), (2.95, 3.72), GLASS)
    if m.fine:
        m.patch(shell, (0, n(half * 0.012)), (2.82, 3.84), BLACK, 0.012)
        # A guard rail behind the upper windscreen, and vents on the roof.
        for y in (3.0, 7.6):
            m.box(0, at(y), 4.31, 1.3, 1.0, 0.09, PAINT, taper=0.08)


DESIGNS = [
    kei_truck, flatbed, lorry, box_truck, dump, mixer, container_lorry, fire_engine, garbage,
    bus_japan, bus_korea, bus_china, double_decker, barrier_arm, container, crane_trolley, crane_spreader, crane_ropes,
]
