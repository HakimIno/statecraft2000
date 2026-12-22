"""Trucks, buses and working vehicles. The first colour paints the cab or the
body, the second the load or the stripes."""
import math

from cars import arch_stops, beacon, hull, mirrors, onebox, panes, small_face
from shell import (
    ALLOY, AMBER, BAND, BLACK, CHROME, GLASS, GREY, HEAD, PAINT, PLATE, RUBBER, SEAM, SHADE, STEEL, TAIL, TRIM, WHITE,
    Finish, Wheel, outline,
)

TIMBER = Finish("matte", 0x8A6B47)
CANVAS = Finish("matte", 0x4C5A48)
SIGN = Finish("lamp", 0xF0A53A)
DARK_SIGN = Finish("matte", 0x101214)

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
        m.patch(shell, (0, n(0.24)), (sill + 0.16, sill + 0.27), PLATE, 0.012)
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
        m.patch(shell, (t(0.22), end), (sill + 0.70, sill + 0.80), PLATE, 0.012)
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
    kei_truck, flatbed, lorry, box_truck, dump, mixer, fire_engine, garbage,
    bus_japan, bus_korea, bus_china, double_decker,
]
