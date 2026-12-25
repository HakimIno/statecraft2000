"""What a harbour has besides its quay: the breakwater with its lighthouse, the jetty for
small boats, and the things that lie about where people have worked for a long time.
Each is a model of its own, and the client places them.

Level zero is the top of the quay, and what stands in the water goes down to `FOOT`. The
front looks out to sea, but that of the lighthouse looks at the breakwater."""
from harbour import FOOT, even, sized, toward
from weather import *

BRASS = Finish("metal", 0x8C7340)
VERDIGRIS = Finish("seam", 0x5E8C7C)
ROOFING = Finish("tiles", 0x94523C)
GLOW = Finish("lamp", 0xFFE7BC)


def in_water(design):
    """What stands in the sea carries the marks of the tide."""

    def made(m):
        m.stain = tide
        design(m)

    made.__name__, made.__module__, made.__doc__ = design.__name__, design.__module__, design.__doc__
    made.size = design.size
    return made


def tuft(m, x, y, z, high=0.3):
    """Grass that found a joint to grow in."""
    m.plant("silvergrass", x, y, z, high, high * 0.7, 360 * m.random.random(), 0xB3A983)


# The breakwater


@in_water
@sized(15, 15)
def harbour_mole(m):
    """A breakwater: quarried stone toward the harbour, concrete feet toward the waves, a
    path of old slabs on top and a wall that keeps the spray off it."""
    side, base = 2.6, 7.5
    core = Finish("rock", 0x66635C)
    slope = lambda z: side + (base - side) * z / FOOT
    for s in (-1, 1):
        rows = [(z, s * (slope(z) - 0.35)) for z in (FOOT, -4.2, -2.2, 0.0)]
        for (z, y), (w, v) in zip(rows, rows[1:]):
            for k in range(4):
                a, b = -8 + 4 * k, -4 + 4 * k
                toward(m, [(a, y, z), (b, y, z), (b, v, w), (a, v, w)], core, (0, s, 0.5))
        shape = [(s * 8, -base, FOOT), (s * 8, base, FOOT), (s * 8, side, 0), (s * 8, -side, 0)]
        toward(m, shape, core, (s, 0, 0))
    # Large stones first, small ones into the gaps between them.
    for row, (z, size, count) in enumerate(((-0.25, 0.70, 12), (-1.15, 0.92, 10), (-2.15, 1.0, 9), (-3.1, 1.05, 8))):
        for k in range(count):
            x = -8 + 16 * (k + 0.5 + 0.25 * (row % 2)) / count + 0.35 * (m.random.random() - 0.5)
            r = size * (0.78 + 0.42 * m.random.random())
            x = max(-7.9 + r * 1.2, min(7.9 - r * 1.2, x))
            stone(m, x, -slope(z) - 0.05 + 0.3 * (m.random.random() - 0.5), z, r, tone(m, m.random.choice((BASALT, BASALT, SANDY)), 0.22), 0.74, 13, row < 2, -4.4)
    for k in range(26):
        z = -2.5 * m.random.random()
        stone(m, -7.4 + 14.8 * m.random.random(), -slope(z) - 0.42, z + 0.1, 0.24 + 0.22 * m.random.random(), tone(m, BASALT, 0.3), 0.7, 9)
    for row, (z, count) in enumerate(((-0.45, 8), (-1.75, 8), (-3.0, 8))):
        for k in range(count):
            x = -8 + 16 * (k + 0.5) / count + (0.45 if row % 2 else -0.45) + 0.3 * (m.random.random() - 0.5)
            size = 1.18 + 0.12 * m.random.random()
            x = max(-7.95 + size, min(7.95 - size, x))
            tetrapod(m, x, slope(z) + 0.15 + 0.3 * m.random.random(), z, size, tone(m, CASTING, 0.12))
    # The path: rows of slabs that have sunk a little, between heavy stones.
    top = 0.35
    m.slab(rect(0, 0, 16, 2 * side - 0.1), -0.4, top - 0.05, core, core)
    for k in range(10):
        for j in range(3):
            x, y = -7.2 + 1.6 * k, -1.16 + 1.12 * j
            high = top - 0.012 * m.random.random()
            m.slab(rect(x, y, 1.57, 1.09), 0.2, high, tone(m, Finish("cast", 0xA5A195), 0.10, 0.015), tone(m, Finish("cast", 0xADA99D), 0.12, 0.015))
    for k in range(8):
        x = -7 + 2 * k
        high = top + 0.10 + 0.03 * m.random.random()
        m.slab(rect(x, -side + 0.42, 1.95, 0.86), -0.35, high, tone(m, Finish("granite", 0xA5A197), 0.1, 0.015), tone(m, Finish("granite", 0xB2AEA4), 0.12, 0.015))
    # The wall against the waves, in lengths of 4 m, with a step to look over it.
    for k in range(4):
        x, lean = -6 + 4 * k, 0.02 * (m.random.random() - 0.5)
        shape = [(1.72, -0.3), (1.72, 0.72), (2.0, 0.72), (2.06 + lean, 1.62), (2.62 + lean, 1.62), (2.78, -0.3)]
        a, b = x - 1.985, x + 1.985
        old = tone(m, Finish("limewash", 0xCBC7BA), 0.06)
        for (y, z), (v, w) in zip(shape, shape[1:]):
            toward(m, [(a, y, z), (b, y, z), (b, v, w), (a, v, w)], old if z != w else CASTING, (0, -(w - z), v - y))
        for e, way in ((a, -1), (b, 1)):
            toward(m, [(e, y, z) for y, z in shape], CASTING, (way, 0, 0))
        # It drains through holes, which leave their trace.
        m.tube([(x, 1.64, 0.42), (x, 1.80, 0.42)], 0.06, OLD_IRON, 8)
    m.far.append(("wall", 0, 0, 16, 10, FOOT, 0.35))
    for x in (-4, 4):
        lantern_post(m, x, 1.42, top, 3.9, 0)
    for x in (-6.2, 1.4):
        # Iron rings in the edge, and a rope that was left on one of them.
        m.box(x, -side + 0.42, top + 0.1, 0.3, 0.3, 0.05, OLD_IRON)
        m.tube([(x + 0.17 * math.cos(t), -side + 0.40 + 0.05 * math.sin(t), top + 0.2 + 0.17 * math.sin(t)) for t in (math.tau * k / 12 for k in range(13))], 0.025, OLD_IRON, 5)
    coil(m, 2.3, -1.3, top, 0.42, 4, 0.032, HEMP)
    for x, y in ((-2.05, 1.60), (6.1, 1.64)):
        tuft(m, x, y, top - 0.02, 0.22 + 0.2 * m.random.random())
    # Laid out over 16 m and drawn in to 15: two of them and the head beyond have to
    # fit into the water that a harbour is sure to have.
    for p in m.points:
        p[0] *= 15 / 16
    m.far = [(b[0], b[1] * 15 / 16, b[2], b[3] * 15 / 16, *b[4:]) for b in m.far]
    m.marks = [(k[0], k[1] * 15 / 16, *k[2:]) for k in m.marks]


# The lighthouse


def shaft_(m, profile, finish, repeats, steps=36, x=0.0, y=0.0):
    """A round wall whose courses close up: `repeats` pictures go once around it."""
    scale = METRES[finish.material]
    points = [(x + r * math.cos(math.tau * i / steps), y + r * math.sin(math.tau * i / steps), z) for r, z in profile for i in range(steps)]
    faces, uv = [], []
    run = profile[0][1]
    for k in range(len(profile) - 1):
        (r, z), (s, w) = profile[k], profile[k + 1]
        size = math.hypot(r - s, z - w)
        for i in range(steps):
            j = (i + 1) % steps
            faces.append((k * steps + i, k * steps + j, (k + 1) * steps + j, (k + 1) * steps + i))
            a, b = repeats * i / steps, repeats * (i + 1) / steps
            uv.append([(a, run / scale), (b, run / scale), (b, (run + size) / scale), (a, (run + size) / scale)])
        run += size
    m.mesh(points, faces, finish, True, uv)


def round_(m, z, r, finish, count, start=0.0, sweep=math.tau):
    """Places around the tower: a frame for each, turned outward."""
    for k in range(count):
        a = start + sweep * k / count
        yield Frame((r * math.sin(a), -r * math.cos(a), z), math.degrees(a))


def balusters(m, r, z, finish, count, high=1.0, start=0.0, sweep=math.tau, knob=True):
    """A railing round a gallery: posts with a ball on them and three bars."""
    whole = abs(sweep - math.tau) < 1e-6
    at = lambda t, up: (r * math.sin(start + sweep * t), -r * math.cos(start + sweep * t), z + up)
    for k in range(count + (0 if whole else 1)):
        x, y, _ = at(k / count, 0)
        m.lathe(x, y, [(0.045, z), (0.045, z + 0.05), (0.024, z + 0.08), (0.022, z + high)], finish, 6)
        if knob:
            m.lathe(x, y, [(0, z + high + 0.10), (0.042, z + high + 0.05), (0.02, z + high)][::-1], finish, 6)
    for up, thick in ((0.28, 0.013), (0.52, 0.013), (0.76, 0.013), (high, 0.026)):
        m.tube([at(k / (2 * count), up) for k in range(2 * count + 1)], thick, finish, 5)


def lens(m, z, r):
    """The glass that gathers the light: rings of prisms about a lamp."""
    m.lathe(0, 0, [(0.55, z - 0.5), (0.55, z - 0.42), (0.16, z - 0.36), (0.16, z - 0.05)], BRASS, 14)
    for k in range(9):
        t = (k - 4) / 4.5
        out = r * math.sqrt(1 - 0.72 * t * t)
        up = z + 0.80 + t * 0.78
        m.lathe(0, 0, [(out - 0.07, up - 0.065), (out, up), (out - 0.07, up + 0.065)], GLOW, 18, False)
        m.lathe(0, 0, [(out - 0.055, up + 0.066), (out - 0.02, up + 0.082), (out - 0.055, up + 0.098)], BRASS, 18, False)
    for k in range(6):
        a = math.tau * k / 6
        path = [(r * 1.03 * math.sqrt(1 - 0.72 * t * t) * math.cos(a), r * 1.03 * math.sqrt(1 - 0.72 * t * t) * math.sin(a), z + 0.80 + t * 0.80) for t in (-1, -0.6, -0.2, 0.2, 0.6, 1)]
        m.tube(path, 0.018, BRASS, 4)
    m.cylinder(0, 0, z, z + 1.45, 0.17, GLOW, 10)


def keeper(m, x, y, z):
    """The house of the keeper, built against the foot of the tower."""
    w, d, high = 3.0, 3.7, 2.35
    m.slab(rect(x, y, w + 0.24, d + 0.24), z - 0.1, z + 0.32, Finish("ashlar", 0xA8A192), Finish("ashlar", 0xA8A192))
    wood = Finish("limewash", 0x4E6C70)
    pane = Window(0.72, 1.0, cols=2, rows=2, inset=0.18, bar=0.05, frame=Finish("limewash", 0xC9C5B8), sill=Finish("granite", 0xB2AEA4))
    m.core(x, y, w - 0.7, d - 0.7, z, z + high, out=0.35)
    for k, f in enumerate(sides(x, y, w, d)):
        with m.facade(f, z, z + high, LIME) as g:
            if k == 0:
                g.window(0.62, z + 0.95, pane)
                door = Frame(f.at(-0.62, z + 0.32), f.degrees)
                block(m, door, -0.50, 0.50, 0, 2.0, -0.05, 0.06, Finish("granite", 0xB2AEA4))
                for b in range(5):
                    block(m, door, -0.40 + 0.16 * b + 0.006, -0.24 + 0.16 * b - 0.006, 0.02, 1.88, 0.05, 0.09, tone(m, wood, 0.1))
                for v in (0.35, 1.45):
                    block(m, door, -0.38, 0.22, v, v + 0.06, 0.09, 0.105, OLD_IRON)
                m.blob(*door.at(0.30, 0.95, 0.13), 0.04, BRASS, 1, 1)
                m.steps(Frame(f.at(-0.62, z, 0.02), f.degrees), 0, 1.1, 0.30, 2, 0.28, Finish("granite", 0xA5A197))
            elif k == 3:
                g.window(0.0, z + 0.95, pane)
        if k in (0, 3):
            u = 0.62 if k == 0 else 0.0
            for s in (-1, 1):
                leaf = Frame(f.at(u + s * 0.58, z + 0.92, 0.03), f.degrees)
                for b in range(3):
                    block(m, leaf, -0.18 + 0.12 * b + 0.004, -0.06 + 0.12 * b - 0.004, 0, 1.06, 0, 0.035, tone(m, wood, 0.12))
                for v in (0.14, 0.84):
                    block(m, leaf, -0.18, 0.18, v, v + 0.07, 0.035, 0.05, tone(m, wood, 0.1))
    m.gable(x, y, d, w, z + high, 1.25, ROOFING, LIME, along="y", over=0.26, verge=0.18, thick=0.10, trim=Finish("limewash", 0xB9B4A6))
    # A chimney with a pot, and a pipe from the gutter to a barrel.
    m.box(x - 0.55, y + 0.9, z + high + 0.4, 0.5, 0.42, 1.45, Finish("brick", 0x86503F))
    m.box(x - 0.55, y + 0.9, z + high + 1.85, 0.6, 0.52, 0.09, CASTING)
    m.lathe(x - 0.55, y + 0.9, [(0.13, z + high + 1.94), (0.10, z + high + 2.26), (0.13, z + high + 2.30), (0.08, z + high + 2.30)], Finish("tiles", 0x8A5442), 10)
    bx, by = x - w / 2 + 0.2, y - d / 2 - 0.42
    m.tube([(bx, by + 0.2, z + high - 0.06), (bx, by + 0.12, z + 1.4), (bx, by + 0.02, z + 0.98)], 0.045, OLD_IRON, 6)
    m.lathe(bx, by, [(0.24, z), (0.30, z + 0.42), (0.25, z + 0.86), (0.21, z + 0.86), (0.20, z + 0.78), (0, z + 0.78)], DARK_PLANK, 14)
    for up in (0.14, 0.42, 0.72):
        r = 0.305 - 0.35 * (up - 0.42) ** 2
        m.lathe(bx, by, [(r, z + up - 0.025), (r + 0.006, z + up), (r, z + up + 0.025)], OLD_IRON, 14, False)


@in_water
@even
@sized(17, 17)
def lighthouse(m):
    """An old lighthouse on the round head of the breakwater: a foot of granite blocks,
    whitewashed masonry that leans in as it rises, a gallery on brackets, and a copper
    dome over the lens. Its keeper lived beside it."""
    top, head, foot = 0.35, 7.5, 8.5
    core, granite = Finish("rock", 0x66635C), Finish("granite", 0xADA99F)
    m.lathe(0, 0, [(foot - 0.35, FOOT), (head + 0.6, -3.0), (head - 0.25, -0.35)], core, 40)
    out = lambda z: head + (foot - head) * z / FOOT
    # Concrete feet all round, but for where the path comes in.
    for row, (z, count) in enumerate(((-0.75, 25), (-1.95, 27))):
        for k in range(count):
            a = math.tau * (k + 0.5 * row) / count + 0.06 * (m.random.random() - 0.5)
            r = out(z) - (0.30 if row == 0 else 0.50)
            y = -r * math.cos(a)
            if y < -6.4 and abs(r * math.sin(a)) < 3.0:
                continue
            tetrapod(m, r * math.sin(a), y, z, 1.10 + 0.1 * m.random.random(), tone(m, CASTING, 0.12))
    for k in range(30):
        a, z = math.tau * m.random.random(), -0.5 - 2.0 * m.random.random()
        r = out(z) - 0.35
        stone(m, r * math.sin(a), -r * math.cos(a), z, 0.35 + 0.25 * m.random.random(), tone(m, BASALT, 0.25), 0.75, 10)
    # The head: large slabs in rings, and a rim of heavy blocks.
    m.lathe(0, 0, [(head, -0.4), (head, top - 0.02), (head - 0.8, top - 0.02)], granite, 48, False)
    m.cylinder(0, 0, 0, top - 0.02, head - 0.6, core, 40, top=core)
    around = lambda r, a, z: (r * math.sin(a), -r * math.cos(a), z)
    for r0, r1, count, high in ((2.6, 3.9, 14, 0.0), (3.9, 5.25, 20, 0.0), (5.25, 6.62, 26, 0.0), (6.62, head + 0.02, 30, 0.13)):
        for k in range(count):
            a, b = (math.tau * (k + e) / count + 0.02 * r0 for e in (0.012 * 3 / r0, 1 - 0.012 * 3 / r0))
            z = top + high - 0.012 * m.random.random()
            tones = tone(m, granite if high else Finish("cast", 0xADA99D), 0.13, 0.015)
            c = (a + b) / 2
            m.face([around(r0 + 0.012, a, z), around(r1 - 0.012, a, z), around(r1 - 0.012, c, z), around(r1 - 0.012, b, z), around(r0 + 0.012, b, z), around(r0 + 0.012, c, z)], tones)
            if high:
                m.face([around(r0 + 0.012, b, z), around(r0 + 0.012, a, z), around(r0 + 0.012, a, 0.2), around(r0 + 0.012, b, 0.2)], tones)
                for p, q in ((a, c), (c, b)):
                    m.face([around(r1 - 0.012, p, -0.2), around(r1 - 0.012, q, -0.2), around(r1 - 0.012, q, z), around(r1 - 0.012, p, z)], tones)
    # A wall toward the sea, and a railing where it is calmer.
    a0, a1, count = math.radians(62), math.radians(298), 18
    for k in range(count):
        a, b = (a0 + (a1 - a0) * (k + e) / count for e in (0.0, 1.0))
        high = top + 1.12 + 0.02 * m.random.random()
        old = tone(m, Finish("limewash", 0xD9D5C8), 0.05)
        inner, outer = 6.72, 7.28
        quad = lambda r, s, z, w: [around(r, a, z), around(r, b, z), around(s, b, w), around(s, a, w)]
        toward(m, quad(outer, outer - 0.08, top, high), old, Vector(around(1, (a + b) / 2, 0)))
        toward(m, quad(inner, inner + 0.05, top, high), old, -Vector(around(1, (a + b) / 2, 0)))
        toward(m, quad(inner + 0.0, outer + 0.03, high, high + 0.0), granite, UP)
        for z, w, r, way in ((high, high + 0.14, inner - 0.05, -1), (high, high + 0.14, outer + 0.04, 1)):
            toward(m, quad(r, r, z, w), tone(m, granite, 0.08), Vector(around(way, (a + b) / 2, 0)))
        toward(m, quad(inner - 0.05, outer + 0.04, high + 0.14, high + 0.14), tone(m, granite, 0.1), UP)
    for a in (a0, a1):
        turn = Vector(around(1, a + math.pi / 2, 0))
        toward(m, [around(r, a, z) for r, z in ((6.67, top), (7.32, top), (7.32, top + 1.26), (6.67, top + 1.26))], granite, turn if a == a1 else -turn)
    for start, sweep in ((-62, 36), (26, 36)):
        balusters(m, 7.0, top + 0.12, OLD_WHITE, 5, 1.0, math.radians(start), math.radians(sweep))

    # The tower. Its wall is thick below and leans in quickly at first.
    low, high, wide, slim = 2.35, 15.9, 2.62, 1.72
    at = lambda z: slim + (wide - slim) * (1 - (z - low) / (high - low)) ** 2.1
    ashlar = Finish("ashlar", 0xA8A192)
    shaft_(m, [(3.28, 0.2), (3.28, 0.75), (3.14, 0.85), (2.98, 2.02)], ashlar, 6)
    shaft_(m, [(2.98, 2.02), (3.10, 2.05), (3.10, 2.24), (2.62, 2.38)], granite, 6)
    bands = ((low, 8.0, LIME), (8.0, 11.4, OXIDE), (11.4, high, LIME))
    for a, b, paint in bands:
        n = max(4, round((b - a) / 0.8))
        shaft_(m, [(at(a + (b - a) * k / n), a + (b - a) * k / n) for k in range(n + 1)], paint, 3)
    for z, paint in ((8.0, LIME), (11.4, LIME)):
        # A course that stands out where one colour ends.
        r = at(z)
        shaft_(m, [(r, z - 0.13), (r + 0.09, z - 0.10), (r + 0.09, z + 0.08), (r, z + 0.13)], paint, 3)
    m.far.append(("wall", 0, 0, 4.0, 4.0, 0.3, high))
    m.far.append(("roof", 0, 0, 2.6, 2.6, high, high + 4.8))
    # The way in: a portal of granite with a gable, and a door of old boards.
    door = Frame((0, -2.9, top), 0)
    block(m, door, -0.92, 0.92, 0, 0.62, -0.4, 0.62, granite)
    m.steps(Frame(door.at(0, 0, 0.60), 0), 0, 1.5, 0.62, 3, 0.30, granite)
    for s in (-1, 1):
        for k in range(5):
            wider = 0.05 if k % 2 else 0.0
            a, b = sorted((s * 0.52, s * (0.84 + wider)))
            block(m, door, a, b, 0.62 + 0.42 * k + 0.008, 0.62 + 0.42 * (k + 1), -0.4, 0.42, tone(m, granite, 0.12))
    arc = [(0.52 * math.cos(t), 2.30 + 0.42 * math.sin(t)) for t in (math.pi * k / 8 for k in range(9))]
    for (a, b), (c, d) in zip(arc, arc[1:]):
        toward(m, [door.at(a, b, 0.42), door.at(c, d, 0.42), door.at(c, d, 0.02), door.at(a, b, 0.02)], granite, door.at(0, 2.2, 0.2) - door.at((a + c) / 2, (b + d) / 2, 0.2))
        toward(m, [door.at(a, b, 0.42), door.at(c, d, 0.42), door.at(c * 1.72, 2.9, 0.42), door.at(a * 1.72, 2.9, 0.42)], granite, (0, -1, 0))
    toward(m, [door.at(-0.95, 2.72, 0.42), door.at(0.95, 2.72, 0.42), door.at(0, 3.42, 0.42)], granite, (0, -1, 0))
    for s in (-1, 1):
        roof = [door.at(s * 1.06, 2.70, 0.54), door.at(0, 3.52, 0.54), door.at(0, 3.52, -0.5), door.at(s * 1.06, 2.70, -0.5)]
        plate = [p + UP * 0.10 for p in roof]
        toward(m, plate, tone(m, granite, 0.06), UP)
        toward(m, [roof[0], roof[1], plate[1], plate[0]], granite, (0, -1, 0))
        toward(m, [roof[3], roof[0], plate[0], plate[3]], granite, (s, 0, 0))
        toward(m, roof, granite, -UP)
        toward(m, [door.at(s * 0.86, 2.0, 0.42), door.at(s * 0.86, 2.75, 0.42), door.at(s * 0.86, 2.75, -0.5), door.at(s * 0.86, 2.0, -0.5)], granite, (s, 0, 0))
    m.face([door.at(a, b, 0.03) for a, b in [(-0.52, 0.62), (0.52, 0.62), *arc]], INSIDE)
    boards = Finish("limewash", 0x7A3328)
    for k in range(6):
        u = -0.5 + k / 6
        rise = 2.28 + 0.40 * math.sqrt(max(0, 1 - ((u + 1 / 12) / 0.52) ** 2))
        block(m, door, u + 0.006, u + 1 / 6 - 0.006, 0.64, rise, 0.04, 0.10, tone(m, boards, 0.12))
    for v in (1.0, 2.05):
        block(m, door, -0.48, 0.34, v, v + 0.075, 0.10, 0.12, OLD_IRON)
        for u in (-0.4, -0.1, 0.2):
            m.blob(*door.at(u, v + 0.037, 0.125), 0.022, OLD_IRON, 1, 1)
    m.tube([door.at(0.36 + 0.06 * math.cos(t), 1.52 + 0.06 * math.sin(t), 0.13) for t in (math.tau * k / 10 for k in range(11))], 0.012, OLD_IRON, 4)
    lamp_ = door.at(0, 3.0, 0.60)
    m.tube([door.at(0, 3.2, 0.42), door.at(0, 3.24, 0.60), lamp_ + UP * 0.08], 0.014, OLD_IRON, 5)
    m.lathe(lamp_.x, lamp_.y, [(0.0, lamp_.z - 0.16), (0.07, lamp_.z - 0.12), (0.07, lamp_.z + 0.04)], GLOW, 8)
    m.lathe(lamp_.x, lamp_.y, [(0.13, lamp_.z + 0.02), (0.03, lamp_.z + 0.12), (0, lamp_.z + 0.12)], OLD_IRON, 8)
    plate = Frame(door.at(0, 3.02, 0.43), 0)
    block(m, plate, -0.26, 0.26, 0.55, 0.85, -0.45, -0.38, BRASS)
    # Small deep windows climb with the stair.
    for z, turn in ((5.0, 0), (6.6, 118), (6.6, -100), (9.2, 180), (9.4, 40), (12.3, 0), (12.9, 150), (12.9, -120)):
        a = math.radians(turn)
        r = at(z + 0.5) - 0.02
        f = Frame((r * math.sin(a), -r * math.cos(a), z), turn)
        dressed = Finish("limewash", 0xD8D3C4) if 8 < z < 11 else granite
        for u, v, p, q in ((-0.42, -0.42 + 0.17, 0, 1.12), (0.25, 0.42, 0, 1.12)):
            block(m, f, u, v, p, q, -0.3, 0.10, dressed)
        block(m, f, -0.50, 0.50, -0.14, 0.0, -0.3, 0.17, tone(m, granite, 0.1))
        block(m, f, -0.46, 0.46, 1.12, 1.30, -0.3, 0.14, dressed)
        m.pane(f, [(-0.25, 0), (0.25, 0), (0.25, 1.12), (-0.25, 1.12)], -0.02, 4)
        block(m, f, -0.022, 0.022, 0, 1.12, -0.02, 0.02, Finish("limewash", 0xC9C5B8))
        for v in (0.37, 0.75):
            block(m, f, -0.25, 0.25, v - 0.018, v + 0.018, -0.02, 0.018, Finish("limewash", 0xC9C5B8))
    # The gallery rests on brackets of stone.
    shaft_(m, [(slim, high - 0.55), (slim + 0.12, high - 0.50), (slim + 0.12, high - 0.36), (slim, high - 0.30), (slim, high + 0.1)], LIME, 3)
    deck = high + 0.42
    for f in round_(m, 0, slim - 0.05, None, 16):
        for n, v0, v1 in ((0.26, high - 0.62, high + 0.10), (0.50, high - 0.32, high + 0.10), (0.78, high - 0.08, high + 0.12)):
            block(m, f, -0.10, 0.10, v0, v1, 0, n, LIME)
    m.lathe(0, 0, [(slim, high + 0.10), (2.62, high + 0.10), (2.70, high + 0.18), (2.70, high + 0.34), (2.62, deck), (1.0, deck)], granite, 36, False)
    balusters(m, 2.54, deck, OLD_RED, 22, 1.0)
    # The room below the lamp, with a small door, and the lantern.
    shaft_(m, [(1.52, deck - 0.05), (1.52, deck + 0.95), (1.60, deck + 1.0), (1.60, deck + 1.10), (1.46, deck + 1.14)], Finish("limewash", 0x9C3A2C), 2, 28)
    for k in range(8):
        f = Frame((1.52 * math.sin(math.tau * (k + 0.5) / 8), -1.52 * math.cos(math.tau * (k + 0.5) / 8), deck), 45 * (k + 0.5))
        m.tube([f.at(0, 0.62, -0.02), f.at(0, 0.62, 0.05)], 0.09, OLD_IRON, 10)
    hatch = Frame((0, 1.5, deck), 180)
    block(m, hatch, -0.34, 0.34, 0, 0.92, -0.1, 0.06, OLD_WHITE)
    lit = deck + 1.12
    lens(m, lit + 0.32, 0.74)
    m.cylinder(0, 0, lit - 0.1, lit, 1.45, OLD_IRON, 24)
    panes, tall, r = 12, 2.1, 1.40
    corner = lambda k, up: (r * math.sin(math.tau * k / panes), -r * math.cos(math.tau * k / panes), lit + up)
    for k in range(panes):
        m.tube([corner(k, 0), corner(k, tall)], 0.032, OLD_WHITE, 5)
        # Bars that cross, so that they cast no upright shadow.
        for a, b, p, q in ((k, k + 1, 0, tall / 2), (k + 1, k, 0, tall / 2), (k, k + 1, tall / 2, tall), (k + 1, k, tall / 2, tall)):
            m.tube([corner(a, p), corner(b, q)], 0.017, OLD_WHITE, 4)
    for up, thick in ((0.03, 0.045), (tall / 2, 0.024), (tall, 0.045)):
        m.tube([corner(k, up) for k in range(panes + 1)], thick, OLD_WHITE, 6)
    # A dome of old copper with ribs, a vent, a vane and a rod against lightning.
    dome = lit + tall
    curve = [(1.72, dome - 0.04), (1.74, dome + 0.06), (1.60, dome + 0.14), (1.42, dome + 0.40), (1.14, dome + 0.72), (0.78, dome + 0.97), (0.38, dome + 1.12), (0.24, dome + 1.16)]
    shaft_(m, curve, VERDIGRIS, 5, 24)
    m.lathe(0, 0, [(1.2, dome - 0.02), (1.72, dome - 0.04)], OLD_IRON, 24)
    for k in range(12):
        a = math.tau * (k + 0.5) / 12
        m.tube([((c + 0.012) * math.sin(a), -(c + 0.012) * math.cos(a), z + 0.012) for c, z in curve[1:]], 0.022, tone(m, VERDIGRIS, 0.15), 4)
    m.lathe(0, 0, [(0.24, dome + 1.12), (0.24, dome + 1.30), (0.34, dome + 1.34), (0.36, dome + 1.52), (0.22, dome + 1.72), (0.05, dome + 1.80), (0.03, dome + 3.0), (0, dome + 3.05)], VERDIGRIS, 14)
    m.blob(0, 0, dome + 2.02, 0.10, BRASS, 1, 2)
    vane = dome + 2.42
    m.tube([(-0.62, 0, vane), (0.62, 0, vane)], 0.018, OLD_IRON, 5)
    for way in (-1, 1):
        toward(m, [(0.62, 0, vane - 0.12), (0.86, 0, vane), (0.62, 0, vane + 0.12)], BRASS, (0, way, 0))
        toward(m, [(-0.72, 0, vane - 0.16), (-0.38, 0, vane - 0.05), (-0.38, 0, vane + 0.05), (-0.72, 0, vane + 0.16)], BRASS, (0, way, 0))
    a = math.radians(200)
    m.tube([((c + 0.035) * math.sin(a), -(c + 0.035) * math.cos(a), z) for c, z in [(2.70, deck), (2.70, high + 0.1), (at(high - 0.8), high - 0.8), *((at(low + (high - 0.8 - low) * k / 8), low + (high - 0.8 - low) * k / 8) for k in range(8, -1, -1)), (3.12, 2.2), (3.02, 1.9), (3.30, 0.4)]], 0.016, OLD_IRON, 4)
    keeper(m, -4.85, 0.4, top)
    # A bench at the wall, a ring for whoever falls in, oil for the lamp, and boxes.
    bench(m, 3.55, -2.1, 40, top, 1.7)
    m.post(2.9, -6.0, top, top + 1.5, 0.08, OLD_WHITE)
    ring(m, 2.9, -6.08, top + 1.12, 0.33)
    drum(m, 4.3, 1.2, top, OLD_BLUE)
    drum(m, 4.75, 0.6, top, OLD_RED)
    crate(m, 4.6, 2.2, top, 0.9, 0.7, 0.6, 28)
    coil(m, 3.9, 3.6, top, 0.42, 4, 0.035, TARRED)
    for k in range(3):
        a = math.radians(80 + 70 * k)
        tuft(m, 6.6 * math.sin(a), -6.6 * math.cos(a), top - 0.02, 0.2 + 0.18 * m.random.random())
    m.mark("person stand", -1.9, -5.4, top, 20)


# The jetty


@in_water
@sized(5, 24)
def harbour_jetty(m):
    """Planks on piles, where small boats tie up."""
    y, k = -11.93, 0
    while y < 11.9:
        wide = min(0.20 + 0.05 * m.random.random(), 11.93 - y)
        if wide < 0.1:
            break
        half = 1.5 + 0.07 * m.random.random()
        lean, up = 0.018 * (m.random.random() - 0.5), -0.004 - 0.016 * m.random.random()
        wood = GREY_PLANK if k % 5 else BROWN_PLANK
        plank(m, (-half, y + wide / 2 - lean, up), (half - 0.05 * m.random.random(), y + wide / 2 + lean, up), wide - 0.022, 0.055, tone(m, wood, 0.2, 0.08))
        y, k = y + wide, k + 1
    for x in (-1.25, 0.0, 1.25):
        m.box(x, 0, -0.34, 0.2, 23.8, 0.26, DARK_PLANK)
    for k in range(8):
        y = -11.4 + 3.24 * k
        m.box(0, y, -0.62, 3.5, 0.24, 0.28, tone(m, DARK_PLANK))
        for s in (-1, 1):
            # No pile is quite upright, and each was sawn off at a height of its own.
            lean, bow = 0.10 * (m.random.random() - 0.5), 0.06 * (m.random.random() - 0.5)
            r, high = 0.165 + 0.025 * m.random.random(), 0.45 + 0.55 * m.random.random()
            x = s * 1.72
            wood = tone(m, Finish("driftwood", 0x6A5D4D), 0.18)
            path = [(x + lean * t + s * 0.02, y + bow * t, z) for t, z in ((1.6, FOOT), (0.6, -2.6), (0.3, -1.2), (0.0, high - 0.03))]
            m.tube(path, r, wood, 10)
            m.cylinder(x + s * 0.02, y, high - 0.03, high, r * 0.92, tone(m, GREY_PLANK, 0.1), 10, tip=r * 0.8)
            m.lathe(x + s * 0.02, y, [(r + 0.012, high - 0.19), (r + 0.016, high - 0.15), (r + 0.012, high - 0.11)], OLD_IRON, 10, False)
            if (k + (s > 0)) % 3 == 0:
                for t in range(5):
                    z = 0.10 + 0.055 * t
                    m.tube([(x + s * 0.02 + (r + 0.02) * math.cos(a), y + (r + 0.02) * math.sin(a), z + 0.02 * math.sin(a)) for a in (math.tau * j / 10 for j in range(11))], 0.026, HEMP, 5)
        if k < 7 and k % 2 == 0:
            for a, b in ((-1.55, 1.55), (1.55, -1.55)):
                m.tube([(a, y + 0.2, -0.5), (b, y + 0.2, -2.7)], 0.07, DARK_PLANK, 6)
    m.far.append(("roof", 0, 0, 3, 24, -0.6, 0))
    for s, y in ((-1, -8.1), (1, -4.9), (-1, -1.6), (1, 1.6), (-1, 5.0)):
        # Old tyres hang from the edge on ropes.
        tyre(m, s * 1.74, y, -0.62, 0.36, (1, 0, 0), 0.2)
        for e in (-0.12, 0.12):
            m.tube([(s * 1.55, y + e, 0.02), (s * 1.66, y + e, -0.02), (s * 1.76, y + e, -0.42)], 0.016, HEMP, 4)
    for s, y in ((1, -9.8), (-1, -4.9), (1, 4.9)):
        # Cleats, one of them with a line to a boat.
        m.box(s * 1.32, y, 0, 0.12, 0.2, 0.09, OLD_IRON)
        m.tube([(s * 1.32, y - 0.24, 0.115), (s * 1.32, y - 0.1, 0.10), (s * 1.32, y + 0.1, 0.10), (s * 1.32, y + 0.24, 0.115)], 0.032, OLD_IRON, 6)
    # A ladder at the end, a lamp, and what was landed this morning.
    for s in (-0.22, 0.22):
        m.tube([(s, -11.97, -3.2), (s, -11.97, 0.75), (s, -11.7, 0.95), (s, -11.3, 0.0)], 0.028, OLD_YELLOW, 6)
    for k in range(10):
        m.tube([(-0.22, -11.97, -2.9 + 0.3 * k), (0.22, -11.97, -2.9 + 0.3 * k)], 0.018, OLD_YELLOW, 5)
    lantern_post(m, -1.25, -10.4, 0, 3.6, 90)
    coil(m, 0.95, -10.3, 0, 0.34, 4, 0.028, HEMP)
    net(m, -0.85, -7.4, 1.0, 1.7, 0.42, NYLON, 22, 6)
    z = fish_box(m, 1.05, -7.6, 0, 82, 0x3E6E8E)
    fish_box(m, 1.05, -7.6, z, 85, 0xA8683A)
    fish_box(m, 1.02, -8.35, 0, 90, 0x4A7A66, Finish("gravel", 0xB9C2C4))
    for k in range(3):
        trap(m, -1.0, 3.2 + 0.72 * k, 0.0, 88 + 5 * k)
    trap(m, -1.0, 3.5, 0.36, 93)
    ring(m, -1.62, 8.2, 0.62, 0.28, 90)
    for s in (-1, 1):
        m.box(s * 2.32, 11.82, -0.16, 0.36, 0.356, 0.16, Finish("granite", 0xA5A197))
    m.mark("person stand", 0.4, -5.9, 0, 30)
    m.mark("person stand", 0.5, 6.6, 0, 200)


def trap(m, x, y, z, turn=0.0):
    """A pot for crabs: a frame of iron with twine across it."""
    f = Frame((x, y, z), turn)
    w, d, h = 0.36, 0.24, 0.34
    ends = [(a, b) for a, b in ((-w, -d), (w, -d), (w, d), (-w, d))]
    for (a, b), (c, e) in zip(ends, ends[1:] + ends[:1]):
        for v in (0.015, h):
            m.tube([f.at(a, v, b), f.at(c, v, e)], 0.012, OLD_IRON, 4)
        m.tube([f.at(a, 0.015, b), f.at(a, h, b)], 0.012, OLD_IRON, 4)
        for k in range(1, 6):
            t = k / 6
            p, q = a + (c - a) * t, b + (e - b) * t
            m.tube([f.at(p, 0.015, q), f.at(p, h, q)], 0.005, TARRED, 3)
        for v in (0.12, 0.23):
            m.tube([f.at(a, v, b), f.at(c, v, e)], 0.005, TARRED, 3)
    for k in range(1, 6):
        u = -w + 2 * w * k / 6
        m.tube([f.at(u, h, -d), f.at(u, h, d)], 0.005, TARRED, 3)
    m.blob(*f.at(0.1, 0.08, 0.02), 0.07, Finish("cast", 0xB8693A), 1, 1)


# Things that people work with


def solid(m, x, y, w, d, high):
    """What stands for it from afar."""
    m.far.append(("wall", x, y, w, d, 0, high))


@even
@sized(4.4, 3.2)
def quay_crates(m):
    """Crates that wait for a ship, some of them under a sheet that is tied down."""
    top = crate(m, -1.25, 0.55, pallet(m, -1.25, 0.55, 0, 4), 1.05, 0.85, 0.75, 4)
    crate(m, -1.32, 0.52, top, 0.85, 0.7, 0.62, -9)
    crate(m, -1.45, -0.75, 0, 0.95, 0.8, 0.8, 21)
    crate(m, -0.45, -0.95, 0, 0.62, 0.5, 0.45, -14)
    base = pallet(m, 0.95, 0.35, 0, -3)
    for s in (-1, 1):
        crate(m, 0.95 + 0.3 * s, 0.35, base, 0.55, 0.9, 0.8, -3)
    drape(m, 0.95, 0.35, 0.0, 1.75, 1.5, 1.02, Finish("felt", 0x4A6B62), -3)
    for u in (-0.4, 0.35):
        path = [(0.95 + u + 0.03 * t, 0.35 + b, z) for t, (b, z) in enumerate(((-0.86, 0.03), (-0.72, 0.55), (-0.60, 1.04), (0.0, 1.09), (0.60, 1.04), (0.72, 0.55), (0.86, 0.03)))]
        m.tube(path, 0.014, HEMP, 4)
    crate(m, 1.75, -1.0, 0, 0.7, 0.55, 0.5, 33, open_=True)
    # Short boards from one that was opened, leaning on it.
    for k in range(3):
        plank(m, (1.15 + 0.13 * k, -1.35, 0.03), (1.22 + 0.14 * k, -0.72, 0.42 + 0.02 * k), 0.11, 0.02, tone(m, GREY_PLANK, 0.2))
    solid(m, 0, 0.2, 3.6, 1.8, 1.2)


@even
@sized(3.8, 3.2)
def quay_fish(m):
    """Where the catch is sorted: boxes in stacks, a table of zinc, and scales."""
    colours = (0x3E6E8E, 0x4A7A66, 0xA8683A, 0xB9B4A4, 0x3B5F86)
    ice = Finish("gravel", 0xB9C2C4)
    for k, (x, y, n, turn) in enumerate(((-1.45, 0.95, 5, 3), (-0.72, 1.0, 3, -4), (-1.42, 0.42, 4, 5), (-1.5, -0.95, 2, 24), (1.45, 1.05, 4, 91))):
        z = 0
        for level in range(n):
            z = fish_box(m, x + 0.03 * (m.random.random() - 0.5), y + 0.03 * (m.random.random() - 0.5), z, turn + 5 * (m.random.random() - 0.5), colours[(k * 2 + level * 3) % 5], ice if level == n - 1 and k % 2 else None)
    zinc = Finish("girder", 0x9AA3A5)
    m.box(0.55, -0.15, 0.80, 1.7, 0.8, 0.05, zinc)
    for sx in (-0.78, 0.78):
        for sy in (-0.33, 0.33):
            m.tube([(0.55 + sx, -0.15 + sy, 0), (0.55 + sx * 0.98, -0.15 + sy * 0.98, 0.8)], 0.024, OLD_IRON, 5)
    m.box(0.55, -0.15, 0.26, 1.5, 0.62, 0.03, GREY_PLANK)
    fish_box(m, 0.15, -0.12, 0.85, 88, 0x3B5F86, ice)
    # Scales with a dial and a pan.
    m.box(1.05, -0.1, 0.85, 0.26, 0.3, 0.12, OLD_GREEN)
    m.lathe(1.05, -0.1, [(0.03, 0.97), (0.03, 1.12), (0.20, 1.14), (0.22, 1.17), (0, 1.15)], zinc, 14)
    m.tube([(1.05, -0.24, 1.04), (1.05, -0.28, 1.04)], 0.09, OLD_WHITE, 12)
    for x, y in ((-0.35, -0.9), (0.95, -1.1)):
        # Buckets with their handles.
        m.lathe(x, y, [(0.12, 0), (0.165, 0.30), (0.175, 0.31), (0.155, 0.30), (0.12, 0.05), (0, 0.05)], Finish("girder", 0x8B9396), 12)
        m.tube([(x + 0.165 * math.cos(t), y - 0.09 * math.sin(t), 0.30 - 0.05 * math.sin(t)) for t in (math.pi * k / 8 for k in range(9))], 0.006, OLD_IRON, 3)
    # A hose for the floor, and what ran off the table.
    path = [(-0.2 + 0.9 * math.sin(1.9 * t) * (1 - 0.1 * t), -0.55 - 0.25 * t + 0.16 * math.cos(3 * t), 0.022) for t in (k / 6 for k in range(16))]
    m.tube(path, 0.02, Finish("felt", 0x47685A), 5)
    m.mark("person stand", 0.5, 0.62, 0, 0)
    m.mark("person stand", -0.35, -0.1, 0, 95)
    solid(m, -0.2, 0.4, 3.0, 1.6, 0.9)


@even
@sized(5.0, 3.6)
def quay_nets(m):
    """Nets in heaps, and one that dries on poles."""
    net(m, -1.35, -0.75, 2.1, 1.5, 0.62, NYLON, 52, 12)
    net(m, 0.85, -0.95, 1.6, 1.2, 0.46, Finish("felt", 0x5C7046), 34, 8)
    for x in (-2.1, 0.0, 2.1):
        for s in (-1, 1):
            m.tube([(x, 1.15 + s * 0.42, 0), (x, 1.15 - s * 0.05, 1.95)], 0.035, tone(m, GREY_PLANK, 0.2), 6)
    m.tube([(-2.35, 1.15, 1.86), (0.1, 1.15, 1.82), (2.35, 1.15, 1.87)], 0.04, tone(m, BROWN_PLANK, 0.1), 7)
    # The net on them: strands that cross and sag between the poles.
    for s in (-1, 1):
        at = lambda u, v: (-2.0 + 4.0 * u, 1.15 + s * (0.05 + 0.32 * v), 1.90 - 1.45 * v * (0.82 + 0.18 * math.cos(9 * u)) - 0.05 * math.sin(math.pi * 2 * u) ** 2)
        for k in range(29):
            a = k / 28
            lean = 0.10 * math.sin(7 * a)
            m.tube([at(min(1, max(0, a + lean * v)), v) for v in (0, 0.33, 0.67, 1)], 0.007, NYLON, 3)
        for k in range(1, 12):
            m.tube([at(u / 14, k / 12) for u in range(15)], 0.006, NYLON, 3)
        m.tube([at(u / 14, 1) for u in range(15)], 0.018, HEMP, 4)
        for u in range(1, 13, 2):
            x, y, z = at(u / 13, 1)
            m.blob(x, y, z, 0.06, Finish("cast", (0xB8693A, 0xC9B98E)[u // 2 % 2]), 0.8, 1)
    coil(m, 2.05, -0.6, 0, 0.32, 4, 0.03, ORANGE_LINE)
    m.mark("person stand", 0.0, 0.2, 0, 10)
    solid(m, 0, 0.2, 4.4, 2.6, 0.9)


@even
@sized(3.2, 2.6)
def quay_ropes(m):
    """Ropes that moor ships, laid down in rings, and floats beside them."""
    coil(m, -0.75, 0.35, pallet(m, -0.75, 0.35, 0, 6), 0.56, 4, 0.055, HEMP, 4)
    coil(m, 0.75, 0.45, 0, 0.50, 4, 0.048, Finish("felt", 0x5F7A86), 3)
    coil(m, 0.35, -0.75, 0, 0.36, 4, 0.034, TARRED, 2)
    for x, y, r, colour in ((-1.25, -0.65, 0.27, 0xB35A34), (-0.75, -0.9, 0.24, 0xBFB79E), (-1.0, -0.28 - 0.35, 0.0, 0)):
        if r:
            m.lathe(x, y, [(0, 0.0), (r * 0.6, r * 0.2), (r, r), (r * 0.6, r * 1.75), (0.05, r * 1.98), (0.05, r * 2.2), (0, r * 2.2)], tone(m, Finish("cast", colour)), 14)
    chain(m, [(1.35, -0.95, 0.06), (1.05, -0.45, 0.06), (1.35, -0.1, 0.06), (1.2, 0.1, 0.12)], 0.085)
    solid(m, 0, 0.1, 2.6, 1.6, 0.4)


@even
@sized(3.4, 2.6)
def quay_drums(m):
    """Drums of oil and tar, some of them on a pallet."""
    top = pallet(m, -0.85, 0.4, 0, -4)
    for x, y, paint in ((-1.15, 0.12, OLD_BLUE), (-0.55, 0.10, OLD_BLUE), (-1.14, 0.70, OLD_RED), (-0.55, 0.70, OLD_GREEN)):
        drum(m, x, y, top, tone(m, paint, 0.12))
    for x, y, paint in ((0.35, 0.75, OLD_YELLOW), (0.98, 0.62, OLD_BLUE), (0.62, 0.12, OLD_IRON)):
        drum(m, x, y, 0, tone(m, paint, 0.12))
    drum(m, 1.05, -0.55, 0, tone(m, OLD_RED))
    drum(m, -1.2, -0.75, 0, tone(m, OLD_GREEN))
    m.box(-0.35, -0.85, 0, 0.32, 0.22, 0.30, OLD_RED)
    m.tube([(-0.42, -0.85, 0.30), (-0.35, -0.85, 0.37), (-0.28, -0.85, 0.30)], 0.012, OLD_IRON, 4)
    solid(m, 0, 0.3, 2.8, 1.4, 0.9)


@even
@sized(3.4, 2.4)
def quay_pallets(m):
    """Empty pallets, stacked as they came back."""
    z = 0
    for k in range(9):
        z = pallet(m, -0.75 + 0.05 * (m.random.random() - 0.5), 0.25 + 0.05 * (m.random.random() - 0.5), z, 6 * (m.random.random() - 0.5), tone(m, GREY_PLANK if k % 3 else BROWN_PLANK, 0.18))
    z = 0
    for k in range(4):
        z = pallet(m, 0.85 + 0.06 * (m.random.random() - 0.5), 0.35, z, 88 + 7 * (m.random.random() - 0.5), tone(m, GREY_PLANK, 0.2))
    # Sacks on the lower one.
    for level in range(2):
        for k in range(3):
            x, y = 0.85, 0.02 + 0.33 * k
            sack(m, x + 0.03 * (m.random.random() - 0.5), y, z + 0.085 + 0.15 * level, 9 * (m.random.random() - 0.5), tone(m, Finish("felt", 0xA2947A), 0.14))
    # One leans on the stack.
    start = len(m.points)
    pallet(m, 0, 0, 0, 0, tone(m, BROWN_PLANK, 0.15))
    lean = Matrix.Rotation(math.radians(74), 3, "X")
    for p in m.points[start:]:
        p[:] = lean @ (p + Vector((0, 0.5, 0))) + Vector((-0.72, -0.66, 0.04))
    solid(m, 0, 0.3, 2.6, 1.2, 0.9)


@even
@sized(5.6, 4.0)
def quay_buoys(m):
    """Buoys that were brought ashore to be painted, on their sides and upright, and the
    blocks that hold them in place."""
    def buoy(x, y, paint, conical):
        m.lathe(x, y, [(0, 0.05), (0.42, 0.06), (0.78, 0.22), (0.92, 0.50), (0.92, 0.82), (0.80, 1.02), (0.50, 1.10), (0.36, 1.12), (0, 1.12)], paint, 20)
        m.lathe(x, y, [(0.925, 0.60), (0.96, 0.62), (0.96, 0.70), (0.925, 0.72)], OLD_IRON, 20, False)
        for k in range(4):
            a = math.tau * (k + 0.5) / 4
            m.tube([(x + 0.52 * math.cos(a), y + 0.52 * math.sin(a), 1.05), (x + 0.20 * math.cos(a), y + 0.20 * math.sin(a), 2.45)], 0.032, paint, 5)
        for up, r in ((1.55, 0.405), (2.02, 0.30), (2.45, 0.21)):
            m.tube([(x + r * math.cos(t), y + r * math.sin(t), up) for t in (math.tau * k / 14 for k in range(15))], 0.02, paint, 4)
        if conical:
            m.lathe(x, y, [(0, 2.52), (0.26, 2.52), (0.02, 3.0), (0, 3.0)], paint, 12, False)
        else:
            m.lathe(x, y, [(0, 2.52), (0.20, 2.52), (0.20, 2.92), (0, 2.92)], paint, 12, False)
        m.lathe(x, y, [(0, 2.12), (0.08, 2.14), (0.09, 2.26), (0, 2.30)], OLD_WHITE, 8)

    buoy(-1.55, 0.6, tone(m, OLD_RED), True)
    buoy(0.75, 0.85, tone(m, OLD_GREEN), False)
    # A round one lies on old tyres.
    tyre(m, 2.0, -0.75, 0.12, 0.42, (0, 0, 1))
    m.lathe(2.0, -0.75, [(0.55 * math.sin(t), 0.64 - 0.53 * math.cos(t)) for t in (math.pi * k / 12 for k in range(13))], OLD_YELLOW, 20)
    m.lathe(2.0, -0.75, [(0.10, 1.10), (0.10, 1.22), (0, 1.22)], OLD_IRON, 8)
    for x, y, turn in ((-0.35, -1.0, 12), (0.75, -1.25, -8)):
        f = Frame((x, y, 0), turn)
        a, b = 0.46, 0.34
        for s in range(4):
            side = Frame(f.at(0, 0, 0), turn + 90 * s)
            toward(m, [side.at(-a, 0, a), side.at(a, 0, a), side.at(b, 0.55, b), side.at(-b, 0.55, b)], CASTING, side.n)
        m.face([f.at(u, 0.55, n) for u, n in ((-b, b), (b, b), (b, -b), (-b, -b))], CASTING)
        m.tube([f.at(0.13 * math.cos(t), 0.55 + 0.15 * math.sin(t), 0) for t in (math.pi * k / 8 for k in range(9))], 0.03, OLD_IRON, 5)
    chain(m, [(-0.35, -1.0, 0.68), (-0.75, -0.95, 0.35), (-1.1, -1.05, 0.07), (-1.75, -0.95, 0.07), (-2.05, -1.35, 0.07), (-1.35, -1.55, 0.07), (-1.0, -1.35, 0.10), (-1.5, -1.2, 0.17), (-1.9, -1.2, 0.17)], 0.10)
    solid(m, 0, 0.4, 4.0, 1.8, 1.4)


@even
@sized(5.0, 3.4)
def quay_anchors(m):
    """Old anchors, and chain in a heap."""
    def anchor(x, y, turn, size, iron):
        f = Frame((x, y, 0.16 * size), turn)
        m.tube([f.at(0, 0.10 * size, -1.3 * size), f.at(0, 0, 1.15 * size)], 0.085 * size, iron, 8)
        arm = [f.at(0.82 * size * math.sin(t), 0.02, 1.15 * size - 0.62 * size * (1 - math.cos(t)) ) for t in (math.radians(-78 + 15.6 * k) for k in range(11))]
        m.tube(arm, 0.075 * size, iron, 8)
        for end, inner in ((arm[0], arm[2]), (arm[-1], arm[-3])):
            way = (end - inner).normalized()
            side = way.cross(UP)
            tip = [end + way * 0.24 * size, end - way * 0.2 * size + side * 0.2 * size, end - way * 0.2 * size - side * 0.2 * size]
            for s in (-1, 1):
                toward(m, [p + UP * 0.05 * s for p in tip], iron, UP * s)
        m.tube([f.at(0, -0.12 * size, -1.12 * size), f.at(0, 0.95 * size, -1.12 * size)], 0.055 * size, iron, 7)
        m.tube([f.at(0.15 * size * math.cos(t), 0.10 * size + 0.15 * size * math.sin(t), -1.42 * size) for t in (math.tau * k / 12 for k in range(13))], 0.03 * size, iron, 5)

    anchor(-1.2, 0.0, 14, 1.0, OLD_IRON)
    anchor(0.55, 0.35, -152, 0.8, tone(m, OLD_IRON, 0.3))
    # The heap: rings of chain on each other.
    for level, r in enumerate((0.62, 0.50, 0.55, 0.36, 0.40, 0.2)):
        path = [(1.75 + r * math.cos(t + level) * (1 + 0.12 * math.sin(3 * t)), -0.55 + r * math.sin(t + level) * 0.9, 0.06 + 0.085 * level) for t in (math.tau * k / 16 for k in range(17))]
        chain(m, path, 0.10)
    chain(m, [(1.2, -0.7, 0.06), (0.5, -1.1, 0.06), (-0.4, -0.95, 0.06), (-1.0, -1.2, 0.06)], 0.10)
    solid(m, 0, 0, 4.0, 2.2, 0.4)


@even
@sized(4.2, 2.6)
def quay_spools(m):
    """Cable on wooden drums, and pipes between them."""
    def spool(x, y, r, wide, turn, rope):
        a = math.radians(turn)
        axis = Vector((math.cos(a), math.sin(a), 0))
        u = axis.cross(UP)
        middle, steps = Vector((x, y, r)), 20
        for s in (-1, 1):
            rim = [[middle + axis * (s * (wide / 2 + e)) + (u * math.cos(t) + UP * math.sin(t)) * r for t in (math.tau * k / steps for k in range(steps))] for e in (0, 0.05)]
            for face, way in ((rim[0], -s), (rim[1], s)):
                toward(m, face, tone(m, GREY_PLANK, 0.12), axis * way)
            for k in range(steps):
                j = (k + 1) % steps
                toward(m, [rim[0][k], rim[0][j], rim[1][j], rim[1][k]], GREY_PLANK, (rim[0][k] + rim[0][j]) / 2 - middle - axis * (s * wide / 2))
            for k in range(4):
                p = u * math.cos(math.pi * k / 4) + UP * math.sin(math.pi * k / 4)
                at_ = middle + axis * (s * (wide / 2 + 0.058))
                plank(m, at_ - p * r * 0.9, at_ + p * r * 0.9, 0.10, 0.02, tone(m, BROWN_PLANK, 0.15), 0.0) if abs(p.z) < 0.05 else m.tube([at_ - p * r * 0.9, at_ + p * r * 0.9], 0.025, tone(m, BROWN_PLANK, 0.15), 4)
            m.tube([middle + axis * (s * (wide / 2 + 0.04)), middle + axis * (s * (wide / 2 + 0.10))], 0.09, OLD_IRON, 10)
        path = []
        count = int(wide / 0.075)
        for k in range(count * 12):
            t = k / 12
            path.append(middle + axis * (-wide / 2 + 0.04 + 0.075 * t) + (u * math.cos(math.tau * t) + UP * math.sin(math.tau * t)) * (r * 0.66))
        m.tube(path, 0.042, rope, 5)

    spool(-1.05, 0.35, 0.72, 0.62, 8, Finish("felt", 0x33363A))
    spool(0.55, 0.45, 0.52, 0.50, 84, Finish("girder", 0x7E8789))
    for k, (y, z) in enumerate(((-0.95, 0.09), (-0.76, 0.09), (-0.57, 0.09), (-0.855, 0.25), (-0.665, 0.25))):
        a, b = -1.5 + 0.1 * m.random.random(), 1.9 - 0.15 * m.random.random()
        m.tube([(a, y, z), (b, y, z)], 0.085, tone(m, OLD_IRON, 0.25), 10)
        m.tube([(b - 0.002, y, z), (b + 0.004, y, z)], 0.06, INSIDE, 8)
    for x in (-0.9, 1.2):
        m.box(x, -0.42, 0, 0.12, 0.10, 0.14, BROWN_PLANK)
        m.box(x, -1.10, 0, 0.12, 0.10, 0.14, BROWN_PLANK)
    solid(m, 0.1, 0.1, 3.1, 1.6, 0.8)


@even
@sized(6.2, 5.0)
def quay_hut(m):
    """The store of those who fish here: walls of old boards, a roof of tin, and what
    they hang on it."""
    w, d, high = 4.4, 3.2, 2.35
    x, y = -0.3, 0.45
    m.slab(rect(x, y, w + 0.3, d + 0.3), 0, 0.12, CASTING, CASTING)
    m.core(x, y, w - 0.3, d - 0.3, 0.1, high + 0.1, out=0.15)
    for k, f in enumerate(sides(x, y, w, d)):
        count = round(2 * f.half / 0.2)
        for b in range(count):
            u0, u1 = (-f.half + 2 * f.half * (b + e) / count for e in (0, 1))
            u = (u0 + u1) / 2
            if k == 0 and 0.35 < u < 1.35:
                continue
            tall = high + (0.05 * m.random.random() if k % 2 == 0 else 0)
            hole = (k == 0 and -1.45 < u < -0.45) or (k == 1 and abs(u) < 0.45)
            for v0, v1 in ((0.12, 1.02), (1.80, tall)) if hole else ((0.12, tall),):
                block(m, f, u0 + 0.006, u1 - 0.006, v0 + 0.03 * m.random.random(), v1, -0.05, 0.004 + 0.012 * m.random.random(), tone(m, GREY_PLANK if b % 7 else BROWN_PLANK, 0.18), under=False)
        for u, there in ((-0.95, k == 0), (0.0, k == 1)):
            if there:
                old = Finish("limewash", 0x5F7F86)
                m.pane(f, [(u - 0.46, 1.04), (u + 0.46, 1.04), (u + 0.46, 1.80), (u - 0.46, 1.80)], -0.03)
                for a, b, c, e in ((u - 0.56, u + 0.56, 0.95, 1.05), (u - 0.56, u + 0.56, 1.78, 1.88), (u - 0.56, u - 0.46, 1.0, 1.82), (u + 0.46, u + 0.56, 1.0, 1.82), (u - 0.02, u + 0.02, 1.0, 1.82), (u - 0.5, u + 0.5, 1.40, 1.43)):
                    block(m, f, a, b, c, e, -0.03, 0.035, old)
    front = sides(x, y, w, d)[0]
    # The door stands open, and it is dark inside.
    m.face([front.at(a, b, -0.02) for a, b in ((0.35, 0.12), (1.35, 0.12), (1.35, 2.1), (0.35, 2.1))], INSIDE)
    for a, b, c, e in ((0.27, 0.36, 0.12, 2.18), (1.34, 1.43, 0.12, 2.18), (0.27, 1.43, 2.08, 2.18)):
        block(m, front, a, b, c, e, -0.05, 0.05, Finish("limewash", 0x5F7F86))
    leaf = Frame(front.at(1.38, 0.14, 0.05), front.degrees - 68)
    for b in range(5):
        block(m, leaf, 0.19 * b + 0.004, 0.19 * (b + 1) - 0.004, 0, 1.92, -0.02, 0.02, tone(m, Finish("limewash", 0x5F7F86), 0.12))
    for v in (0.25, 1.5):
        block(m, leaf, 0, 0.94, v, v + 0.11, 0.02, 0.045, Finish("limewash", 0x5F7F86))
    # Two slopes of tin that do not quite match, and a stovepipe.
    m.gable(x, y, w, d, high, 0.85, OLD_TIN, Finish("driftwood", 0x9A9080), along="x", over=0.34, verge=0.28, thick=0.03, trim=BROWN_PLANK)
    px, py = x + 1.35, y + 0.75
    m.tube([(px, py, high + 0.2), (px, py, high + 1.30)], 0.075, OLD_IRON, 10)
    m.lathe(px, py, [(0.17, high + 1.30), (0.02, high + 1.44), (0, high + 1.44)], OLD_IRON, 10)
    # On the wall: a ring, floats on a line and oars. Beside it, a barrel and a bench.
    ring(m, *front.at(-1.75, 1.35, 0.10), 0.27)
    for k in range(6):
        p = front.at(0.15, 1.95 - 0.17 * k, 0.10)
        m.blob(p.x, p.y, p.z, 0.075, Finish("cast", (0xB8693A, 0xC9B98E, 0x4F7470)[k % 3]), 1, 1)
    for k in range(2):
        a, b = front.at(-2.05 + 0.10 * k, 0.02, 0.42 - 0.06 * k), front.at(-2.12 + 0.16 * k, 2.22, 0.07)
        m.tube([a, b], 0.022, tone(m, BROWN_PLANK, 0.1), 5)
        p = a.lerp(b, 0.9)
        plank(m, a.lerp(b, 0.72), b, 0.13, 0.02, tone(m, GREY_PLANK, 0.1), 0.0)
    drum(m, x + w / 2 + 0.42, y - 1.0, 0, OLD_BLUE)
    crate(m, x + w / 2 + 0.45, y - 0.15, 0, 0.62, 0.6, 0.5, 8)
    trap(m, x + w / 2 + 0.45, y - 0.15, 0.5, 12)
    trap(m, x + w / 2 + 0.45, y + 0.75, 0, 80)
    trap(m, x + w / 2 + 0.43, y + 0.75, 0.35, 86)
    bench(m, x - 0.9, y - d / 2 - 0.62, 0, 0, 1.4)
    coil(m, x + 2.0, -2.0, 0, 0.30, 4, 0.03, HEMP)
    for a, b in ((x - w / 2 - 0.22, y + 0.6),):
        tuft(m, a, b, 0, 0.45)
    m.mark("person stand", x + 0.85, y - d / 2 - 0.85, 0, 20)


@even
@sized(5.2, 5.2)
def quay_derrick(m):
    """A crane that is turned by hand: a post, a beam that leans out over the water, and a
    winch with two wheels."""
    m.cylinder(0, 0.9, 0, 0.42, 0.95, Finish("granite", 0xA5A197), 14, top=Finish("granite", 0xB2AEA4))
    for k in range(8):
        a = math.tau * k / 8
        m.cylinder(0.72 * math.cos(a), 0.9 + 0.72 * math.sin(a), 0.42, 0.50, 0.045, OLD_IRON, 6)
    iron, y = tone(m, OLD_GREEN, 0.05), 0.9
    m.lathe(0, y, [(0.55, 0.42), (0.55, 0.52), (0.30, 0.62), (0.24, 0.9), (0.20, 3.6), (0.24, 3.66), (0.24, 3.86), (0.10, 3.95), (0, 3.97)], iron, 14)
    tip = Vector((0, -2.2, 4.35))
    root = Vector((0, y - 0.2, 1.25))
    for s in (-1, 1):
        a, b = root + Vector((s * 0.22, 0, 0)), tip + Vector((s * 0.10, 0, 0))
        m.tube([a, a.lerp(b, 0.5) + Vector((0, 0.10, 0.10)), b], 0.05, iron, 7)
        m.tube([(s * 0.12, y, 3.78), tip + Vector((s * 0.10, 0, 0.02))], 0.024, OLD_IRON, 5)
        m.tube([(s * 0.12, y, 3.78), (s * 0.50, y + 0.66, 0.42)], 0.034, iron, 6)
    for k in range(1, 7):
        t = k / 7
        half = 0.22 - 0.12 * t
        p = root.lerp(tip, t) + Vector((0, 0.10, 0.10)) * (1 - abs(2 * t - 1))
        m.tube([p - Vector((half, 0, 0)), p + Vector((half, 0, 0))], 0.022, iron, 5)
    m.tube([tip - Vector((0.13, 0, 0)), tip + Vector((0.13, 0, 0))], 0.17, OLD_IRON, 14)
    # The rope runs from the winch over the wheel at the tip, down to a hook.
    m.tube([(0, y - 0.42, 1.12), tip + Vector((0, 0.10, 0.17)), tip + Vector((0, -0.12, 0.14)), tip + Vector((0, -0.18, 0)), (0, tip.y - 0.18, 1.9)], 0.014, TARRED, 4)
    m.lathe(0, tip.y - 0.18, [(0, 1.62), (0.07, 1.66), (0.09, 1.78), (0.03, 1.92), (0, 1.92)], OLD_IRON, 8)
    m.tube([(0.10 * math.sin(t), tip.y - 0.18, 1.52 + 0.10 * math.cos(t)) for t in (math.radians(20 + 26 * k) for k in range(10))], 0.022, OLD_IRON, 5)
    m.tube([(-0.30, y - 0.42, 1.05), (0.30, y - 0.42, 1.05)], 0.13, OLD_IRON, 12)
    for x, r in ((0.34, 0.36), (-0.36, 0.24)):
        m.tube([(x, y - 0.42 + r * math.cos(t), 1.05 + r * math.sin(t)) for t in (math.tau * k / 18 for k in range(19))], 0.028, OLD_IRON, 5)
        for k in range(3):
            a = math.pi * k / 3
            m.tube([(x, y - 0.42 - r * math.cos(a), 1.05 - r * math.sin(a)), (x, y - 0.42 + r * math.cos(a), 1.05 + r * math.sin(a))], 0.018, OLD_IRON, 4)
    m.tube([(0.36, y - 0.42, 1.05), (0.52, y - 0.42, 1.05), (0.52, y - 0.42, 1.38), (0.72, y - 0.42, 1.38)], 0.020, OLD_IRON, 5)
    crate(m, 1.55, 1.35, 0, 0.9, 0.7, 0.65, 15)
    coil(m, -1.35, 0.7, 0, 0.36, 4, 0.032, HEMP)
    solid(m, 0, 0.9, 1.2, 1.2, 3.8)


@even
@sized(3.0, 4.8)
def quay_forklift(m):
    """A forklift with a crate on its fork, which looks to the front."""
    paint = Finish("girder", 0xD39A2C)
    y0 = 0.75
    for s in (-1, 1):
        tyre(m, s * 0.56, y0 - 0.75, 0.36, 0.36, (1, 0, 0), 0.26)
        m.tube([(s * 0.44, y0 - 0.75, 0.36), (s * 0.68, y0 - 0.75, 0.36)], 0.20, tone(m, OLD_YELLOW), 10)
        tyre(m, s * 0.50, y0 + 0.75, 0.29, 0.29, (1, 0, 0), 0.22)
        m.tube([(s * 0.40, y0 + 0.75, 0.29), (s * 0.60, y0 + 0.75, 0.29)], 0.16, tone(m, OLD_YELLOW), 10)
    shape = [(-0.95, 0.30), (-0.95, 0.62), (-0.60, 0.70), (-0.25, 0.52), (0.05, 0.52), (0.15, 0.98), (1.10, 1.00), (1.28, 0.80), (1.28, 0.34), (1.05, 0.26)]
    side = [Vector((0, y0 + a, b)) for a, b in shape]
    middle = Vector((0, y0 + 0.2, 0.6))
    for (p, q) in zip(side, side[1:] + side[:1]):
        out = (p + q) / 2 - middle
        toward(m, [p + Vector((-0.46, 0, 0)), p + Vector((0.46, 0, 0)), q + Vector((0.46, 0, 0)), q + Vector((-0.46, 0, 0))], paint, (0, out.y, out.z))
    for s in (-1, 1):
        for part in ((0, 1, 2, 9), (2, 3, 9), (3, 4, 9), (4, 5, 9), (5, 6, 7, 8, 9)):
            toward(m, [side[k] + Vector((s * 0.46, 0, 0)) for k in part], paint, (s, 0, 0))
        m.box(s * 0.52, y0 - 0.75, 0.70, 0.30, 0.86, 0.04, paint)
    m.box(0, y0 + 1.22, 0.38, 0.98, 0.26, 0.52, Finish("cast", 0x3A3C3E))
    # The seat, the wheel, levers and the cage over them.
    m.box(0, y0 + 0.42, 0.98, 0.48, 0.46, 0.11, Finish("felt", 0x2B2C2E))
    block(m, Frame((0, y0 + 0.66, 1.05), 0), -0.23, 0.23, 0, 0.48, -0.05, 0.05, Finish("felt", 0x2B2C2E))
    m.tube([(0, y0 - 0.42, 0.62), (0, y0 - 0.20, 1.18)], 0.022, OLD_IRON, 5)
    m.tube([(0.17 * math.cos(t), y0 - 0.19 + 0.07 * math.sin(t), 1.19 + 0.15 * math.sin(t)) for t in (math.tau * k / 14 for k in range(15))], 0.014, TYRE, 5)
    for k in range(3):
        m.tube([(0.24 + 0.05 * k, y0 - 0.36, 0.70), (0.25 + 0.05 * k, y0 - 0.28, 1.02)], 0.009, OLD_IRON, 4)
    for s in (-1, 1):
        m.tube([(s * 0.44, y0 - 0.55, 0.68), (s * 0.40, y0 - 0.32, 2.05), (s * 0.40, y0 + 0.72, 2.05), (s * 0.44, y0 + 1.02, 0.98)], 0.03, paint, 6)
    for k in range(7):
        m.box(0, y0 - 0.30 + 0.17 * k, 2.03, 0.82, 0.045, 0.03, paint)
    # The mast with its carriage, chains and fork, a pallet and what lies on it.
    for s in (-1, 1):
        m.box(s * 0.33, y0 - 1.12, 0.10, 0.08, 0.13, 2.05, tone(m, OLD_IRON, 0.2))
        m.tube([(s * 0.12, y0 - 1.12, 0.35), (s * 0.12, y0 - 1.12, 2.02)], 0.010, OLD_IRON, 4)
    for z in (0.12, 1.15, 2.07):
        m.box(0, y0 - 1.10, z, 0.74, 0.07, 0.08, OLD_IRON)
    m.tube([(0, y0 - 1.08, 0.15), (0, y0 - 1.08, 1.75)], 0.045, Finish("girder", 0x8B9396), 8)
    for z in (0.30, 0.68):
        m.box(0, y0 - 1.23, z, 0.92, 0.05, 0.09, OLD_IRON)
    for s in (-1, 1):
        m.box(s * 0.26, y0 - 1.28, 0.16, 0.11, 0.04, 0.62, OLD_IRON)
        m.box(s * 0.26, y0 - 1.84, 0.16, 0.11, 1.10, 0.035, OLD_IRON)
        m.lathe(s * 0.40, y0 - 0.86, [(0, 1.38), (0.07, 1.39), (0.07, 1.50), (0, 1.52)], OLD_WHITE, 8)
    z = pallet(m, 0, y0 - 1.82, 0.10, 90)
    crate(m, -0.02, y0 - 1.80, z, 0.86, 0.95, 0.62, 2)
    solid(m, 0, 0.4, 1.0, 3.3, 1.4)


@even
@sized(3.0, 2.4)
def quay_tyres(m):
    """Tyres to hang between a ship and the quay."""
    for k in range(4):
        tyre(m, -0.65 + 0.06 * (m.random.random() - 0.5), 0.25, 0.13 + 0.24 * k, 0.47, (0.03 * (m.random.random() - 0.5), 0.02, 1), 0.25)
    for k in range(2):
        tyre(m, 0.45, 0.42, 0.13 + 0.24 * k, 0.44, (0, 0.03, 1), 0.25)
    tyre(m, 0.42, -0.22, 0.42, 0.44, (0.12, 1, 0.38), 0.25)
    tyre(m, -0.35, -0.78, 0.11, 0.38, (0.05, 0, 1), 0.22)
    chain(m, [(1.05, -0.6, 0.05), (0.75, -0.8, 0.05), (0.95, -0.35, 0.05), (1.15, 0.1, 0.05)], 0.075)
    solid(m, -0.1, 0.2, 2.0, 1.2, 0.8)


DESIGNS = [
    harbour_mole,
    lighthouse,
    harbour_jetty,
    quay_crates,
    quay_fish,
    quay_nets,
    quay_ropes,
    quay_drums,
    quay_pallets,
    quay_buoys,
    quay_anchors,
    quay_spools,
    quay_hut,
    quay_derrick,
    quay_forklift,
    quay_tyres,
]
