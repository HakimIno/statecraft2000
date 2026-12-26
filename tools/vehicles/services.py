"""Vehicles with one trade each: fuel, cold goods, cars that broke down, building
materials, post, tools and tours. As in trucks.py the first colour paints the cab or the
body, the second the load or the stripes."""
import math

from mathutils import Vector

from cars import SALOON_OLD, beacon, glass, greenhouse, hull, mirrors, onebox, panes, plain_faces, small_face, small_tail
from shell import (
    ALLOY, AMBER, BAND, BLACK, GLASS, GREY, INK, PAINT, RUBBER, SEAM, SHADE, STEEL, TAIL, TRIM, WHITE,
    Finish, Wheel, outline, spline,
)
from trucks import TIMBER, WARNING, bus, cab, chassis, crate, gate, heavy, slanted


# The lids of lockers.
LID = Finish("matte", 0x888D90)


def flat(m, x, y, z, finish, lift=0.0):
    """A panel on a flat side of a load, on both sides. `y` and `z` are pairs."""
    for s in (1, -1):
        ring = [(s * (x + lift), y[0], z[0]), (s * (x + lift), y[1], z[0]), (s * (x + lift), y[1], z[1]), (s * (x + lift), y[0], z[1])]
        m.quad(ring if s > 0 else ring[::-1], finish)


# Loads


def tank(m, a, b, z, half, high, finish):
    """A tank between two places, flatter than it is wide, with ends that bulge. `z` is its
    middle. Gives back a function from a place and an angle to a point on its skin."""
    steps = 24 if m.fine else 8
    ends = [(0.0, 0.50), (0.05, 0.74), (0.14, 0.90), (0.30, 1.0)] if m.fine else [(0.0, 0.7), (0.25, 1.0)]
    rings = [(a + y, k) for y, k in ends] + [(b - y, k) for y, k in ends[::-1]]

    def skin(y, turn, k=1.0, lift=0.0):
        c, s = math.cos(turn), math.sin(turn)
        square = lambda v: math.copysign(abs(v) ** 0.78, v)
        return (square(c) * (half * k + lift), y, z + square(s) * (high * k + lift))

    points = [skin(y, 2 * math.pi * i / steps, k) for y, k in rings for i in range(steps)]
    faces = []
    for j in range(len(rings) - 1):
        for i in range(steps):
            n = (i + 1) % steps
            faces.append((j * steps + n, j * steps + i, (j + 1) * steps + i, (j + 1) * steps + n))
    last = (len(rings) - 1) * steps
    faces += [tuple(range(steps)), tuple(last + i for i in range(steps))[::-1]]
    m.mesh(points, faces, finish, True)
    return skin


def round_tank(m, skin, y, turn, finish, lift=0.008, parts=4):
    """Paint on a tank, between two places and two angles, on both sides."""
    for flip in (False, True):
        points = []
        for k in range(parts + 1):
            t = turn[0] + (turn[1] - turn[0]) * k / parts
            points += [skin(p, math.pi - t if flip else t, lift=lift) for p in y]
        faces = [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(parts)]
        m.mesh(points, [f[::-1] for f in faces] if flip else faces, finish, True, solid=False)


def stranded(m, c, y, z):
    """A car that somebody else carries, without what nobody sees up there. Its nose looks
    forward and its wheels stand on `z`."""
    start, first = len(m.points), len(m.faces)
    middle = c.length / 2
    at = lambda q: q - middle
    half = c.width / 2
    wheels = [Wheel(at(q), c.radius, half - 0.115, 0.2, c.wheel) for q in c.axles]
    top = spline([(at(q), h) for q, h in c.top])
    fine, m.fine = m.fine, False
    plan = outline(at(0), at(c.length), half, c.corner, c.back, [at(q) for q, _ in c.top], parts=5 if fine else None, fine=fine, waist=0.025)
    levels, hull.levels = hull.levels, (0.2, 0.64, 0.82, 0.92)
    m.fine = fine
    # Its arches and wheels are drawn as rounds on its side, so the hull needs none.
    body = hull(m, plan, c.sill, top, c.side, c.nose, c.tail)
    hull.levels = levels
    m.fine = False
    for w in wheels:
        for s in (1, -1):
            rounds = ((1.14, SHADE, 0.004), (1.0, RUBBER, 0.010), (0.66, ALLOY, 0.016)) if fine else ((1.0, RUBBER, 0.012),)
            for r, look, out in rounds:
                m.disc((s * (half + out), w.y, w.radius), (s, 0, 0), w.radius * r, look, 18 if fine else 6)
    cabin = greenhouse(m, c, at, top)
    plain_faces(m, c, at, body)
    glass(m, c, at, cabin)
    m.fine = fine
    if fine:
        for q in c.doors:
            m.seam(body, at(q), (c.sill + 0.09, 2.0), 0.012)
    shift = Vector((0, y, z))
    for k in range(start, len(m.points)):
        m.points[k] = m.points[k] + shift
    # It wears the second colour, and nobody sits in it.
    for k in range(first, len(m.faces)):
        face, finish, smooth, solid = m.faces[k]
        finish = BAND if finish == PAINT else GLASS if finish.kind == "glass" else finish
        m.faces[k] = (face, finish, smooth, solid)


# Trucks


def tanker(m):
    """A lorry with a tank for fuel, a walk along its top and hoses at its side."""
    a = -4.55
    heavy(m, a, 9.0, axles=(1.25, 5.55, 6.90))
    y0, y1, z = a + 2.42, a + 9.02, 2.03
    skin = tank(m, y0, y1, z, 1.21, 0.83, BAND)
    # It lies in saddles on the frame.
    for k in range(5 if m.fine else 2):
        y = y0 + 0.55 + (y1 - y0 - 1.1) * k / (4 if m.fine else 1)
        m.box(0, y, 1.06, 1.70, 0.14, 0.34, TRIM, taper=-0.12)
    round_tank(m, skin, (y0 + 0.42, y1 - 0.42), (-0.10, 0.20), PAINT, parts=3 if m.fine else 1)
    if not m.fine:
        m.box(0, (y0 + y1) / 2, z + 0.80, 0.62, y1 - y0 - 1.0, 0.09, TRIM)
        m.box(0, (y0 + y1) / 2 - 0.3, 0.52, 2.30, 1.5, 0.55, GREY)
        return
    # Hoops where one chamber ends and the next begins.
    for k in range(1, 5):
        y = y0 + (y1 - y0) * k / 5
        count = 24
        points = [skin(y + w, 2 * math.pi * i / count, lift=0.014) for w in (-0.035, 0.035) for i in range(count)]
        m.mesh(points, [((i + 1) % count, i, count + i, count + (i + 1) % count) for i in range(count)], STEEL, True, solid=False)
    # The walk with a lid over each chamber, and a rail that folds down.
    top = z + 0.83
    m.box(0, (y0 + y1) / 2, top - 0.03, 0.66, y1 - y0 - 0.9, 0.05, TRIM)
    for k in range(5):
        y = y0 + (y1 - y0) * (k + 0.5) / 5
        m.lathe((0, y, top + 0.01), (0, 0, 1), [(0.25, 0.0), (0.25, 0.10), (0.21, 0.13), (0.0, 0.14)], STEEL, 14)
        m.box(0.0, y + 0.02, top + 0.14, 0.07, 0.34, 0.04, GREY)
    for s in (1, -1):
        rail = [(s * 0.42, y0 + 0.75, top), (s * 0.42, y0 + 0.85, top + 0.24), (s * 0.42, y1 - 0.85, top + 0.24), (s * 0.42, y1 - 0.75, top)]
        m.tube(rail, 0.018, STEEL, 4)
    # A ladder up its back.
    for s in (1, -1):
        m.tube([(s * 0.20 + 0.55, y1 + 0.10, 0.95), (s * 0.20 + 0.55, y1 + 0.08, 2.2), (s * 0.20 + 0.45, y1 - 0.40, top + 0.10)], 0.018, STEEL, 4)
    for k in range(5):
        m.tube([(0.35, y1 + 0.09, 1.10 + 0.26 * k), (0.75, y1 + 0.09, 1.10 + 0.26 * k)], 0.014, STEEL, 3)
    # Cabinets for its valves, hoses in tubes, and boards that warn of the load.
    for q in (-0.32, 0.32):
        flat(m, 1.2, (a + 4.15 + q - 0.28, a + 4.15 + q + 0.28), (0.55, 1.00), LID, 0.003)
    for s in (1, -1):
        m.box(s * 1.02, a + 4.15, 0.50, 0.36, 1.30, 0.55, GREY)
        m.tube([(s * 1.02, a + 5.0, 1.22), (s * 1.02, a + 8.6, 1.22)], 0.075, ALLOY, 8)
    m.box(-0.62, y1 + 0.02, 1.52, 0.40, 0.03, 0.30, AMBER._replace(kind="matte"))
    m.box(-0.62, y1 + 0.037, 1.665, 0.40, 0.004, 0.012, INK)
    m.box(0.60, a + 0.005, 0.60, 0.36, 0.05, 0.20, AMBER._replace(kind="matte"))


def fridge_truck(m):
    """A lorry for cold food: a smooth white body, with a chiller over the cab."""
    a = -2.95
    wheels = [Wheel(a + 0.74, 0.37, 0.84, 0.20, "truck"), Wheel(a + 4.15, 0.37, 0.80, 0.20, "truck", True)]
    cab(m, a, 1.54, 1.98, 2.18, 0.42, (1.26, 1.98), 0.84, wheels[0], window=(0.46, 1.38))
    chassis(m, a + 1.3, 2.95, 0.88, wheels, 1.0)
    y0, y1, half, low, high = a + 1.72, 2.95, 1.04, 0.95, 2.92
    crate(m, y0, y1, half, low, high, BAND, 0, top=WHITE, edge=ALLOY)
    # The chiller hangs on the front of the body, over the cab.
    m.box(0, y0 - 0.26, 2.26, 1.44, 0.50, 0.58, WHITE, taper=0.05)
    m.box(0, y0 - 0.515, 2.34, 1.10, 0.03, 0.36, TRIM)
    # A wave in the colour of the cab, that rises to the back.
    for s in (1, -1):
        for low_, high_ in (((1.12, 1.12, 1.30, 1.72), (1.30, 1.34, 1.62, 2.20)), ((1.36, 1.42, 1.74, 2.36), (1.42, 1.48, 1.84, 2.52))):
            ys = (y0 + 0.10, y0 + 1.50, y0 + 2.70, y1 - 0.10)
            x = s * (half + 0.006)
            points = [p for y, u, v in zip(ys, low_, high_) for p in ((x, y, u), (x, y, v))]
            faces = [(2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1) for k in range(3)]
            m.mesh(points, faces if s > 0 else [f[::-1] for f in faces], PAINT, solid=False)
    if m.fine:
        for k in range(5):
            m.box(0, y0 - 0.535, 2.39 + 0.06 * k, 1.04, 0.012, 0.018, GREY)
        for x in (-0.33, 0.33):
            m.lathe((x, y0 - 0.27, 2.82), (0, 0, 1), [(0.20, 0.0), (0.20, 0.05), (0.17, 0.05), (0.16, 0.01)], GREY, 14)
            m.disc((x, y0 - 0.27, 2.835), (0, 0, 1), 0.165, BLACK, 14)
        # A door for people on the kerb's side, with its hinges and its latch.
        for s in (1, -1):
            y, x = y1 - 1.35, s * (half + 0.009)
            for p, q in (((y, low + 0.10), (y + 0.012, high - 0.15)), ((y + 0.86, low + 0.10), (y + 0.872, high - 0.15)), ((y, high - 0.162), (y + 0.872, high - 0.15))):
                ring = [(x, p[0], p[1]), (x, q[0], p[1]), (x, q[0], q[1]), (x, p[0], q[1])]
                m.quad(ring if s > 0 else ring[::-1], SEAM)
            m.box(s * (half + 0.02), y + 0.10, 1.55, 0.05, 0.05, 0.30, STEEL)
        # Bars that keep people from under it, between the axles.
        for s in (1, -1):
            for z in (0.48, 0.70):
                m.box(s * 0.97, a + 2.85, z, 0.035, 1.55, 0.09, ALLOY)
        for x in (-0.8, 0.8):
            m.box(x, y1 + 0.01, high - 0.13, 0.12, 0.05, 0.05, TAIL)
    m.footing(a + 0.2, 2.8, 0.86)


def tow_truck(m):
    """A truck with a deck that tilts, and on it a car that broke down."""
    a = -3.70
    deck, y0, y1, half = 0.98, a + 2.02, 3.68, 1.08
    # The car first: what casts rays from above must not meet the truck.
    stranded(m, SALOON_OLD, (y0 + y1) / 2 + 0.18, deck + 0.075)
    wheels = [Wheel(a + 0.78, 0.39, 0.88, 0.21, "truck"), Wheel(a + 5.25, 0.39, 0.84, 0.21, "truck", True)]
    cab(m, a, 1.66, 2.06, 2.26, 0.44, (1.32, 2.06), 0.88, wheels[0], window=(0.48, 1.48))
    chassis(m, a + 1.4, 3.45, 0.86, wheels, 1.03)
    beacon(m, a + 0.92, 2.22, 1.25, 0xE8830E, 0xE8830E)
    # The deck of folded steel, with a rail on both sides and a stop behind the cab.
    m.box(0, (y0 + y1) / 2, deck - 0.12, 2 * half, y1 - y0, 0.17, TRIM, top=STEEL)
    flat(m, half, (y0 + 0.15, y1 - 0.15), (deck - 0.09, deck + 0.01), PAINT, 0.006)
    if not m.fine:
        return
    m.pair(half - 0.03, (y0 + y1) / 2, deck + 0.05, 0.06, y1 - y0, 0.07, PAINT)
    m.box(0, y0 - 0.05, deck, 2.0, 0.07, 0.42, PAINT)
    for s in (1, -1):
        m.tube([(s * 0.95, y0 - 0.05, deck + 0.4), (s * 0.95, y0 - 0.05, 2.30), (0, y0 - 0.05, 2.34)], 0.035, PAINT, 5)
        # Straps over the wheels, lockers under the deck and stripes at its end.
        for q in (0.84, 3.40):
            y = (y0 + y1) / 2 + 0.18 - 2.21 + q
            m.tube([(s * 0.80, y - 0.42, deck + 0.06), (s * 0.80, y - 0.16, deck + 0.66), (s * 0.80, y + 0.16, deck + 0.66), (s * 0.80, y + 0.42, deck + 0.06)], 0.022, WARNING, 4)
        m.box(s * 0.86, a + 3.35, 0.46, 0.36, 1.25, 0.38, GREY)
        for k in range(5):
            x = s * (0.12 + 0.19 * k)
            ring = [(x, y1 + 0.004, deck - 0.11), (x + s * 0.19, y1 + 0.004, deck - 0.11), (x + s * 0.19, y1 + 0.004, deck + 0.04), (x, y1 + 0.004, deck + 0.04)]
            m.quad(ring[::-1] if s > 0 else ring, WHITE if k % 2 else WARNING)
    for y in (2.80, 3.38):
        flat(m, 1.04, (a + y, a + y + 0.52), (0.50, 0.80), LID, 0.004)
    # The winch, and its rope to the car.
    m.lathe((-0.22, y0 + 0.13, deck + 0.17), (1, 0, 0), [(0.10, 0.0), (0.10, 0.44)], STEEL, 10)
    m.tube([(0.0, y0 + 0.2, deck + 0.17), (0.0, y0 + 0.72, deck + 0.34)], 0.014, BLACK, 3)
    m.footing(a + 0.2, 3.3, 0.86)


def crane_truck(m):
    """A truck that unloads itself: a crane folded over its cab, and pipes and bricks on
    its deck."""
    a = -3.55
    wheels = [Wheel(a + 0.78, 0.40, 0.90, 0.21, "truck"), Wheel(a + 4.95, 0.40, 0.86, 0.21, "truck", True)]
    cab(m, a, 1.62, 2.10, 2.28, 0.44, (1.34, 2.08), 0.88, wheels[0], window=(0.48, 1.44))
    chassis(m, a + 1.4, 3.55, 0.94, wheels, 1.05)
    y0, y1 = a + 2.55, 3.55
    gate(m, y0, y1, 1.08, 1.02, 0.36, PAINT, 5)
    # The post turns on a foot between cab and deck, and its beam lies over the cab.
    p = a + 2.08
    m.box(0, p, 0.90, 1.95, 0.46, 0.22, BAND)
    m.box(0, p, 1.10, 0.52, 0.48, 0.42, BAND)
    m.box(0, p, 1.50, 0.32, 0.36, 1.10, BAND, taper=0.03)
    tilt = lambda y: 2.62 + (p - y) * 0.085
    for (b, c), w, h, finish in (((a + 0.10, p + 0.22), 0.26, 0.28, BAND), ((a - 0.12, a + 0.12), 0.19, 0.20, STEEL)):
        points = [(s * w / 2, y, tilt(y) + z) for y in (b, c) for z in (-h / 2, h / 2) for s in (-1, 1)]
        m.mesh(points, [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)], finish)
    if not m.fine:
        m.box(0, (y0 + y1) / 2, 1.08, 1.5, y1 - y0 - 0.8, 0.42, STEEL)
        return
    m.tube([(0, p - 0.18, 1.72), (0, p - 0.62, tilt(p - 0.62) - 0.14)], 0.055, STEEL, 8)
    m.tube([(0, a + 0.02, tilt(a) - 0.10), (0, a + 0.02, 2.44)], 0.012, BLACK, 3)
    m.box(0, a + 0.02, 2.40, 0.13, 0.13, 0.13, AMBER)
    for s in (1, -1):
        # Legs that come out before it lifts, and the levers.
        m.box(s * 0.98, p, 0.86, 0.17, 0.20, 0.52, BAND)
        m.box(s * 0.98, p, 0.42, 0.10, 0.12, 0.46, STEEL)
        m.box(s * 0.98, p, 0.38, 0.24, 0.24, 0.05, STEEL)
        for k in range(4):
            m.tube([(s * 0.72, p - 0.15 + 0.09 * k, 1.12), (s * 0.80, p - 0.15 + 0.09 * k, 1.36)], 0.010, BLACK, 3)
    m.lathe((0.17, p + 0.05, 2.36), (1, 0, 0), [(0.11, 0.0), (0.11, 0.18)], STEEL, 10)
    # A bundle of pipes, a pallet of bricks and some timber.
    for k, (x, z) in enumerate(((-0.72, 0.0), (-0.52, 0.0), (-0.32, 0.0), (-0.62, 0.17), (-0.42, 0.17), (-0.52, 0.34))):
        m.tube([(x, y0 + 0.12, 1.16 + z), (x, y1 - 0.16 - 0.05 * (k % 3), 1.16 + z)], 0.095, GREY if k % 2 else STEEL, 9)
        m.disc((x, y1 - 0.155 - 0.05 * (k % 3), 1.16 + z), (0, 1, 0), 0.075, SHADE, 9)
    brick = Finish("matte", 0x8F4A36)
    for j, y in enumerate((y0 + 0.62, y0 + 1.72)):
        m.box(0.46, y, 1.04, 0.92, 0.92, 0.10, TIMBER)
        for k in range(4 - j):
            m.box(0.46, y, 1.145 + 0.155 * k, 0.86, 0.86, 0.145, brick)
    for k in range(6):
        m.box(0.24 + 0.16 * (k % 3), y1 - 0.98, 1.04 + 0.09 * (k // 3), 0.13, 1.55, 0.08, TIMBER)
    m.footing(a + 0.2, 3.4, 0.9)


# Vans


def post_van(m):
    """A small van with a high roof that brings letters and parcels."""
    nose = [(0, 0.03), (0.15, 0.0), (0.34, 0.04), (0.44, 0.30), (0.50, 0.50), (0.93, 1.04), (0.97, 1.12), (1, 1.26)]
    shell, at = onebox(m, 4.20, 1.72, 1.88, (0.78, 3.42), nose, radius=0.30, stops=(1.0, 1.10, 1.80, 1.90, 2.9, 3.95), corner=(0.10, 0.30, 0.26))
    half = 0.86
    m.cabin(1.08, at(1.92), 1, half - 0.10)
    small_face(m, shell, half, 0.2, 0.74, (1.08, 1.70))
    panes(m, shell, at, ((1.10, 1.80),), (1.06, 1.60))
    small_tail(m, shell, half, 0.2, (1.15, 1.58), (0.74, 1.12), 0.40)
    on = lambda y: shell.side(at(y))
    m.patch(shell, (on(1.20), shell.stations - 1.0), (0.52, 0.66), BAND, 0.005)
    # A letter on its side: no country's own sign.
    m.patch(shell, (on(2.42), on(3.22)), (0.98, 1.46), WHITE, 0.006)
    if m.fine:
        slanted(m, shell, at(2.44), at(2.82), (1.415, 1.175), (1.445, 1.205), INK, 0.010)
        slanted(m, shell, at(2.82), at(3.20), (1.175, 1.415), (1.205, 1.445), INK, 0.010)
        for y in (0.94, 1.86, 2.36):
            m.seam(shell, at(y), (0.29, 1.70))
        m.patch(shell, (on(2.38), on(3.96)), (0.80, 0.82), SEAM, 0.004)
        m.patch(shell, (shell.tail(0.01), shell.stations - 1.0), (0.42, 1.70), SEAM, 0.01)
    mirrors(m, half, at(0.98), 1.14, 0.11, (0.07, 0.04, 0.09))


def kei_van(m):
    """The van of Japanese craftsmen, as small as their cars, with a ladder on its roof."""
    nose = [(0, 0.03), (0.18, 0.0), (0.42, 0.05), (0.50, 0.14), (0.92, 0.46), (0.97, 0.54), (1, 0.66)]
    shell, at = onebox(m, 3.40, 1.48, 1.86, (0.62, 2.92), nose, radius=0.260, stops=(0.8, 1.44, 1.54, 2.34, 2.44, 3.2), corner=(0.05, 0.18, 0.16))
    half = 0.74
    m.cabin(1.04, at(1.46), 1, half - 0.10)
    small_face(m, shell, half, 0.2, 0.70, (1.06, 1.66), round_=False, grille=False)
    panes(m, shell, at, ((0.72, 1.42), (1.54, 2.34), (2.44, 3.18)), (1.04, 1.56))
    small_tail(m, shell, half, 0.2, (1.08, 1.58), (0.66, 0.98))
    if m.fine:
        for y in (0.64, 1.48, 2.39):
            m.seam(shell, at(y), (0.27, 1.60))
        m.patch(shell, (shell.side(at(1.5)), shell.side(at(3.24))), (0.94, 0.96), SEAM)
    # The rack with the ladder and some pipes.
    y0, y1, z = at(0.95), at(3.10), 1.90
    m.pair(0.50, (y0 + y1) / 2, z + 0.05, 0.04, y1 - y0, 0.04, STEEL)
    if m.fine:
        for y in (y0 + 0.12, (y0 + y1) / 2, y1 - 0.12):
            m.box(0, y, z + 0.05, 1.10, 0.05, 0.035, STEEL)
            m.pair(0.50, y, z - 0.10, 0.04, 0.05, 0.17, STEEL)
        for x in (0.02, 0.36):
            m.box(x, at(1.95), z + 0.095, 0.045, 2.75, 0.07, ALLOY)
        for k in range(9):
            m.tube([(0.02, at(0.72) + 0.31 * k, z + 0.13), (0.36, at(0.72) + 0.31 * k, z + 0.13)], 0.014, ALLOY, 4)
        for x in (-0.34, -0.22):
            m.tube([(x, y0 - 0.05, z + 0.14), (x, y1 + 0.10, z + 0.14)], 0.045, GREY, 7)
    else:
        m.box(0.19, at(1.95), z + 0.08, 0.38, 2.7, 0.07, ALLOY)
    mirrors(m, half, at(0.66), 1.12, 0.10)


# Coaches


def coach(m):
    """A coach for long ways: people sit high over their luggage."""
    length, belt, head, half = 11.8, 1.62, 2.84, 1.25
    shell, at = bus(m, length, 2 * half, 3.56, (2.80, 8.60), sill=0.30, belt=belt, head=head, face="raked", doors=((0.46, 0.92),), stripe=(0.36, 0.50), roof=False)
    n, on = shell.nose, lambda y: shell.side(at(y))
    # The windscreen goes on down in front of the driver.
    m.patch(shell, (0, n(half * 0.94)), (1.16, belt - 0.11), GLASS, 0.008)
    # A dark frame round the lamps, which a white coach would swallow.
    m.patch(shell, (n(half * 0.55), n(half * 0.97)), (0.60, 0.84), BLACK, 0.005)
    # A sweep of the second colour, from the front axle up over the windows behind.
    slanted(m, shell, at(3.5), at(length - 0.25), (0.62, 0.62), (0.70, 1.56), BAND, 0.005)
    slanted(m, shell, at(9.0), at(length - 0.25), (2.90, 2.90), (2.92, 3.12), BAND, 0.005)
    m.box(0, at(3.6), 3.52, 1.6, 2.2, 0.16, WHITE, taper=0.12)
    m.box(0, at(8.4), 3.52, 1.6, 2.2, 0.16, WHITE, taper=0.12)
    if not m.fine:
        return
    # Lids over the luggage between the axles, and over the engine.
    for y in (3.45, 4.55, 5.65, 6.75, 7.85, 9.45, 10.60):
        m.seam(shell, at(y), (0.40, 1.34), 0.016)
    for a, b in ((3.45, 7.85), (9.45, 10.60)):
        m.patch(shell, (on(a), on(b)), (1.335, 1.350), SEAM, 0.004)
    for y in (4.0, 5.1, 6.2, 7.3):
        m.patch(shell, (on(y - 0.09), on(y + 0.09)), (1.24, 1.27), BLACK, 0.012)
    for y in (2.0, 5.6, 9.4, 11.3):
        m.patch(shell, (on(y - 0.05), on(y + 0.05)), (0.54, 0.58), AMBER, 0.012)
    m.box(0, at(6.0), 3.52, 0.8, 0.8, 0.08, GREY, taper=0.05)


DESIGNS = [tanker, fridge_truck, tow_truck, crane_truck, post_van, kei_van, coach]
