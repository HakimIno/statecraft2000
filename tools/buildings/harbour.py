"""The harbour where a town begins: a quay in pieces that the client lines up
along the shore, a passenger terminal for each country, a lighthouse, sheds,
cranes and what works between them. Its ships are in `ships.py`.

The quay and what stands on it is level at zero, and the quay goes down to
`FOOT`. The front of a quay and a crane looks out to sea. The front of a
terminal looks at the town. A design here may be larger than a lot: `sized` says
how large, and it lies evenly about zero."""
from details import *
from grounds import bench, bin_, lamp

FOOT = -7.0
GRANITE = Finish("granite", 0xB9B6AE)
SLABS = Finish("concrete", 0xC2BFB6)
# The ground for people: squares of pale slabs in two tones between darker bands,
# and boards along the water.
FLAGS = Finish("plaza", 0xC9C3B7)
COOL = Finish("plaza", 0xB9B7B1)
BAND = Finish("plaza", 0x85837E)
BOARDS = Finish("wood", 0xB59470)
RUBBER = Finish("smooth", 0x22262A)
SAFETY = Finish("smooth", 0xE8B62E)
ROCK = Finish("cast", 0x9A978E)
SHIP_RED = Finish("smooth", 0x9E3428)
SNOW = Finish("smooth", 0xF4F3EE)
NAVY = Finish("smooth", 0x1F3A5C)
ORANGE = Finish("smooth", 0xE8702A)
TEAK = Finish("wood", 0xA8845C)
METAL = Finish("seam", 0xBFC9CC)
CONTAINERS = [Finish("container", c) for c in (0xA83B30, 0x2B5C8E, 0x3C7A5B, 0xC9702F, 0xD3D6D3, 0x6A9FB8, 0x77403A, 0xBF9C40, 0x4A5560)]
# The paint of a crane, of machines, and of what is galvanised.
PAINT = Finish("girder", 0xCB4430)
MACHINE = Finish("girder", 0xE3A92B)
ZINC_STEEL = Finish("girder", 0xAAB3B6)
CARGO = Finish("yard", 0xA5A39B)
# The walls of a quay: dry, wet from the waves, and green up to the tide.
WALL = Finish("concrete", 0xB4B1A7)
WET = Finish("concrete", 0x86857A)
WEED = Finish("concrete", 0x4B5442)


def sized(w, d):
    """How large a design may be, in metres along the shore and across it."""

    def note(design):
        design.size = (w, d)
        return design

    return note


def even(design):
    """Move a finished design so that it lies evenly about zero."""

    def moved(m):
        design(m)
        for a in range(2):
            low, high = (f(p[a] for p in m.points) for f in (min, max))
            by = (low + high) / 2
            for p in m.points:
                p[a] -= by
            m.far = [(*b[: 1 + a], b[1 + a] - by, *b[2 + a :]) for b in m.far]
            m.marks = [(*k[: 1 + a], k[1 + a] - by, *k[2 + a :]) for k in m.marks]

    moved.__name__, moved.__module__, moved.__doc__ = design.__name__, design.__module__, design.__doc__
    moved.size = design.size
    return moved


def toward(m, points, finish, way, **rest):
    """A face that is seen from `way`, whatever the order of its corners."""
    points = [Vector(p) for p in points]
    normal = Vector((0, 0, 0))
    for a, b in zip(points, points[1:] + points[:1]):
        normal += a.cross(b)
    m.face(points if normal.dot(Vector(way)) >= 0 else points[::-1], finish, **rest)


# The quay


def beam(m, a, b, wide, high, finish, ends=True):
    """A steel box from one point to another. Its welds and splices lie across
    it, whichever way it runs."""
    a, b = Vector(a), Vector(b)
    way = (b - a).normalized()
    side = way.cross(UP if abs(way.z) < 0.95 else Vector((0, 1, 0))).normalized()
    over = side.cross(way)
    long, scale = (b - a).length, METRES[finish.material]
    # Beams that lie side by side do not show the same scratches.
    shift = m.random.random()
    corners = [(1, -1), (1, 1), (-1, 1), (-1, -1)]
    at = lambda p, c: p + side * (c[0] * wide / 2) + over * (c[1] * high / 2)
    for k in range(4):
        c, d = corners[k], corners[(k + 1) % 4]
        across = (high if k % 2 == 0 else wide) / scale
        uv = [(shift, 0), (shift + across, 0), (shift + across, long / scale), (shift, long / scale)]
        m.face([at(a, c), at(a, d), at(b, d), at(b, c)], finish, uv=uv)
    if ends:
        m.face([at(b, c) for c in corners], finish)
        m.face([at(a, c) for c in corners[::-1]], finish)


def pier(m, top, low=FOOT):
    """The walls of a piece of quay, 16 by 8 m. Each piece brings its own top."""
    if low < -2.5 and top > -1.0:
        m.slab(rect(0, 0, 16, 8), low, -1.7, WEED)
        m.slab(rect(0, 0, 16, 8), -1.7, -1.1, WET)
        m.slab(rect(0, 0, 16, 8), -1.1, top, WALL)
    else:
        m.slab(rect(0, 0, 16, 8), low, top, WALL)
    m.far.append(("roof", 0, 0, 16, 8, low, 0))


def flat(m, x0, x1, y0, y1, finish, z=0.0):
    m.face([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], finish)


def laid(m, x0, x1, y0, y1, finish, across=False, z=0.0, start=(0.0, 0.0)):
    """Flat ground whose slabs or boards run along x, or across it, from `start`."""
    scale = METRES[finish.material]
    at = lambda x, y: ((y - start[1]) / scale, (x - start[0]) / scale) if across else ((x - start[0]) / scale, (y - start[1]) / scale)
    ring = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    m.face([(*p, z) for p in ring], finish, uv=[at(*p) for p in ring])


def squares(m, y0=-4.0, y1=4.0, bands=(True, True)):
    """Slabs over a piece of quay in two squares, and half of the bands around
    them: the next piece brings the other half. `bands` are those along x."""
    half = 0.2
    low, high = y0 + half * bands[0], y1 - half * bands[1]
    laid(m, -8 + half, -half, low, high, FLAGS)
    laid(m, half, 8 - half, low, high, COOL, across=True)
    for x0, x1 in ((-8, -8 + half), (-half, half), (8 - half, 8)):
        laid(m, x0, x1, low, high, BAND, across=True, start=(x0 if x0 == -half else x1 if x0 < 0 else x0, 0))
    for y, there in zip((y0, high), bands):
        if there:
            laid(m, -8, 8, y, y + half, BAND, start=(0, low if y == y0 else high))


def edge(m):
    """Where ships lie: a wall that the tide has marked, a granite kerb on it,
    fenders before it and a ladder down to the water."""
    wall = rect(0, 0.2, 16, 7.6)
    m.slab(wall, FOOT, -1.7, WEED)
    m.slab(wall, -1.7, -1.1, WET)
    m.slab(wall, -1.1, -0.6, WALL)
    m.slab(rect(0, 0, 16, 8), -0.6, 0, GRANITE, None, GRANITE)
    m.far.append(("roof", 0, 0, 16, 8, FOOT, 0))
    flat(m, -8, 8, -4, -3.2, GRANITE)
    # A raised kerb in stones of 2 m, open where the ropes run out.
    for k in range(8):
        x = -7 + 2 * k
        if k in (2, 5):
            continue
        m.box(x, -3.8, 0, 1.94, 0.3, 0.2, Finish("granite", 0xC9C6BD) if k % 2 else SAFETY)
    for x in (-3, 3):
        # A bollard with a horn to each side, bolted to its plate.
        m.cylinder(x, -3.35, 0, 0.07, 0.46, DARK, 12)
        m.lathe(x, -3.35, [(0.3, 0.07), (0.21, 0.18), (0.19, 0.46), (0.33, 0.58), (0.33, 0.7), (0.14, 0.78), (0, 0.79)], RUBBER, 14)
        for k in range(6):
            t = math.pi * k / 3
            m.cylinder(x + 0.38 * math.cos(t), -3.35 + 0.38 * math.sin(t), 0.07, 0.11, 0.04, STEEL, 6)
        # A fender: a rubber drum behind a plate that ships slide along.
        for z in (-1.35, -2.85):
            m.tube([(x * 1.9, -3.6, z), (x * 1.9, -3.8, z)], 0.42, RUBBER, 12)
        m.box(x * 1.9, -3.89, -3.7, 1.5, 0.16, 3.1, RUBBER)
        for a in (-0.38, 0.38):
            for k in range(3):
                m.box(x * 1.9 + a, -3.98, -3.55 + 0.98 * k, 0.68, 0.03, 0.9, Finish("smooth", 0x3A4650))
        for a in (-0.6, 0.6):
            m.tube([(x * 1.9 + a, -3.86, -0.62), (x * 1.9 + a * 1.2, -3.62, -0.3)], 0.035, STEEL, 5)
    for s_ in (-0.24, 0.24):
        m.tube([(s_, -3.75, -4.2), (s_, -3.75, 0.02), (s_, -3.6, 0.55), (s_, -3.2, 0.55), (s_, -3.2, 0)], 0.04, SAFETY, 6)
    for k in range(13):
        m.tube([(-0.24, -3.75, -4.0 + 0.33 * k), (0.24, -3.75, -4.0 + 0.33 * k)], 0.026, SAFETY, 5)


@sized(16, 8)
def harbour_edge(m):
    """The edge before the terminal, where people walk along the water."""
    edge(m)
    flat(m, -8, 8, -3.2, -2.5, GRANITE)
    laid(m, -8, 8, -2.5, 1.1, BOARDS, across=False)
    m.box(0, 1.2, 0, 16, 0.2, 0.012, GRANITE)
    laid(m, -8, 8, 1.1, 4, FLAGS)
    bumps(m, -8, 8, -2.85)
    # A tree in a grating between two lamps.
    m.box(7.1, 2.9, 0, 1.7, 1.7, 0.015, DARK)
    m.cylinder(7.1, 2.9, 0.015, 0.03, 0.42, Finish("gravel", 0x6E5A44), 14)
    m.mark("tree 5.6 1.9", 7.1, 2.9, 0.02)
    lamp(m, 0, 2.2, 0, 5.2)
    for s_ in (-1, 1):
        m.lathe(s_ * 0.55, 2.2, [(0, 4.42), (0.16, 4.44), (0.2, 4.66), (0, 4.74)], WHITE, 10)
        m.tube([(0, 2.2, 4.86), (s_ * 0.55, 2.2, 4.86), (s_ * 0.55, 2.2, 4.72)], 0.03, DARK, 5)
        bench(m, s_ * 4.6, 2.4, 0, 0, 2.0)
    bin_(m, 2.6, 2.5, NAVY, 0)
    # A ring to throw to whoever falls in.
    m.post(-1.9, -2.0, 0, 1.55, 0.08, SNOW)
    m.box(-1.9, -2.06, 0.75, 0.75, 0.06, 0.8, RED)
    m.tube([(-1.9 + 0.29 * math.cos(k * math.pi / 7), -2.12, 1.15 + 0.29 * math.sin(k * math.pi / 7)) for k in range(15)], 0.06, ORANGE, 6)
    m.mark("person stand", 5.4, -1.2, 0, 10)


def bumps(m, x0, x1, y):
    """A strip of yellow tiles that feet can feel, before an edge."""
    m.box((x0 + x1) / 2, y, 0, x1 - x0, 0.3, 0.014, Finish("cast", 0xDDB445))


def crane_rail(m, y):
    """A rail for the cranes, sunk into the ground."""
    m.box(0, y, 0, 16, 0.42, 0.012, Finish("cast", 0x5E5F5E))
    m.box(0, y, 0.012, 16, 0.09, 0.05, STEEL)


@sized(16, 8)
def harbour_berth(m):
    """The edge before the cranes: bare concrete, and the first of their rails."""
    edge(m)
    flat(m, -8, 8, -3.2, 4, CARGO)
    m.box(0, -2.75, 0, 16, 0.14, 0.012, SAFETY)
    crane_rail(m, -1.0)
    m.box(0, 0.6, 0, 16, 0.14, 0.012, SAFETY)
    for k in range(10):
        # Slanted stripes where nobody should stand.
        x = -7.4 + 1.6 * k
        m.face([(x, -2.55, 0.013), (x + 0.24, -2.55, 0.013), (x + 0.9, -1.35, 0.013), (x + 0.66, -1.35, 0.013)], SAFETY)
    # Water and power for ships, under two lids.
    for x in (-1.0, 0.2):
        m.box(x, 1.9, 0, 0.9, 0.7, 0.03, Finish("girder", 0x8B9396))


@sized(16, 8)
def harbour_deck(m):
    """Paving for people."""
    pier(m, 0)
    squares(m)


def slots(m):
    """The ground of the yard, with the places for containers marked on it."""
    pier(m, 0)
    flat(m, -8, 8, -4, 4, CARGO)
    for x in (-6.4, 0.0, 6.4):
        for y in (-3.4, 3.4):
            m.box(x, y, 0, 1.2, 0.12, 0.012, SNOW)
            m.box(x, y * 0.86, 0, 0.12, 0.84, 0.012, SNOW)
    # A drain with its grating.
    m.box(-3.2, 0, 0, 0.34, 7.8, 0.014, DARK)
    for k in range(24):
        m.box(-3.2, -3.75 + 0.326 * k, 0.014, 0.3, 0.06, 0.02, STEEL)


@sized(16, 8)
def harbour_yard(m):
    """Concrete for cargo."""
    slots(m)


@sized(16, 8)
def harbour_track(m):
    """Concrete for cargo with the second rail of the cranes."""
    slots(m)
    crane_rail(m, 3.0)
    m.box(0, 1.7, 0, 16, 0.14, 0.013, SAFETY)


@sized(16, 8)
def harbour_steps(m):
    """Wide steps down to the street, between beds."""
    pier(m, -1.5)
    drop, tread = 1.44, 0.375
    squares(m, -0.8, 4, (False, True))
    m.slab(rect(0, 1.6, 16, 4.8), -1.5, 0, GRANITE)
    for k in range(8):
        # The lowest step first. Each one hides the foot of the next.
        a = -0.8 - tread * (8 - k)
        m.slab(rect(0, (a - 0.8) / 2, 12.4, -0.8 - a), -1.5, -drop + 0.18 * k, GRANITE, GRANITE)
    for s in (-1, 1):
        x = s * 7.1
        m.slab(rect(x, -2.3, 1.8, 3.0), -1.5, 0.42, GRANITE, Finish("leaves", 0x7C9A4E))
        for k in range(3):
            kind = ("azalea", "boxwood", "tulips")[k]
            m.plant(kind, x, -3.3 + k, 0.4, 0.6, 0.55, 70 * k, m.bloom(kind))
        m.tube([(s * 6.1, -3.7, -0.4), (s * 6.1, -0.8, 1.0), (s * 6.1, 0.1, 1.0)], 0.035, INOX, 6)
        for y, low, high in ((-3.6, -1.4, -0.36), (-0.8, 0, 1.0), (0.05, 0, 1.0)):
            m.post(s * 6.1, y, low, high, 0.05, INOX)


TAR = Finish("asphalt", 0x8A8A88)
# Half of the tar of the street that comes in, and of the street with its sides.
LANE, STREET = 3.9, 5.6


@sized(16, 8)
def harbour_gate(m):
    """The way in: the street comes up between pillars, under a light arch."""
    m.slab(rect(0, 0, 16, 8), FOOT, -1.5, SLABS)
    m.far.append(("roof", 0, 0, 16, 8, FOOT, -0.4))
    low = -1.4
    slope = lambda x0, x1, up, finish: m.face([(x0, -4, low + up), (x1, -4, low + up), (x1, 4, up), (x0, 4, up)], finish)
    slope(-LANE, LANE, 0, TAR)
    for k in range(3):
        y = -2.9 + 2.7 * k
        at = lambda y: low * (4 - y) / 8 + 0.012
        m.face([(-0.07, y, at(y)), (0.07, y, at(y)), (0.07, y + 1.4, at(y + 1.4)), (-0.07, y + 1.4, at(y + 1.4))], SNOW)
    for s in (-1, 1):
        a, b = sorted((s * LANE, s * STREET))
        slope(a, b, 0.12, FLAGS)
        kerb = [(s * LANE, -4, low), (s * LANE, 4, 0), (s * LANE, 4, 0.12), (s * LANE, -4, low + 0.12)]
        toward(m, kerb, GRANITE, (-s, 0, 0))
        # A bed beside the slope, and a pillar with a lamp in it.
        m.slab(rect(s * 6.8, 0, 2.4, 8), -1.5, 0.45, GRANITE, Finish("leaves", 0x7C9A4E))
        for k in range(7):
            if k in (3, 4):
                continue
            kind = ("azalea", "boxwood")[k % 2]
            m.plant(kind, s * 6.8, -3.3 + 1.1 * k, 0.43, 0.65, 0.6, 50 * k, m.bloom(kind) if kind == "azalea" else None)
        m.slab(rect(s * 6.8, 0.6, 1.3, 1.3), 0.45, 5.3, GRANITE, GRANITE)
        m.slab(rect(s * 6.8, 0.6, 1.6, 1.6), 5.3, 5.5, SLABS, SLABS)
        m.lathe(s * 6.8, 0.6, [(0.16, 5.5), (0.34, 5.7), (0.34, 6.2), (0, 6.45)], WHITE, 12)
        m.far.append(("wall", s * 6.8, 0.6, 1.4, 1.4, -1.5, 5.5))
    # The arch: two tubes with rungs between them, and a ship's wheel.
    rise = lambda x, z: (x, 0.6, z + 1.5 * (1 - (x / 6.2) ** 2))
    xs = [-6.2 + 12.4 * k / 12 for k in range(13)]
    for z in (4.3, 5.0):
        m.tube([rise(x, z) for x in xs], 0.09, NAVY, 8)
    for x in xs[1:-1]:
        m.tube([rise(x, 4.3), rise(x, 5.0)], 0.045, NAVY, 6)
    turn = lambda r, k, n: (r * math.cos(2 * math.pi * k / n), 0.42, 6.15 + r * math.sin(2 * math.pi * k / n))
    m.tube([turn(0.62, k, 20) for k in range(21)], 0.075, SAFETY, 8)
    for k in range(8):
        m.tube([(0, 0.42, 6.15), turn(0.95, k, 8)], 0.045, SAFETY, 6)


@sized(16, 8)
def harbour_drive(m):
    """The street goes on over the quay, between two pavements."""
    pier(m, 0)
    flat(m, -LANE, LANE, -4, 4, TAR)
    for y in (-2, 2):
        m.box(0, y, 0, 0.14, 1.6, 0.012, SNOW)
    for s in (-1, 1):
        a, b = sorted((s * STREET, s * 8))
        flat(m, a, b, -4, 4, FLAGS)
        m.slab(rect(s * (LANE + STREET) / 2, 0, STREET - LANE, 8), 0, 0.12, GRANITE, COOL)
    for s in (-1, 1):
        lamp(m, s * 5.2, 0, 0.12, 4.6)


def stadium(w, d, steps=14):
    """A long shape with round ends, about zero."""
    r = d / 2
    ends = ((w / 2 - r, -90), (r - w / 2, 90))
    turn = lambda x, a: (x + r * math.cos(math.radians(a)), r * math.sin(math.radians(a)))
    return [turn(x, a + 180 * k / steps) for x, a in ends for k in range(steps + 1)]


@sized(32, 16)
def harbour_loop(m):
    """Where people get out before the terminal: a lane around an island with an
    old anchor on it. The street comes in from the front."""
    m.slab(stadium(29, 14.4), 0, 0.03, TAR, TAR)
    m.slab([(-LANE, -8), (LANE, -8), (LANE + 1.6, -6.9), (-LANE - 1.6, -6.9)], 0, 0.025, TAR, TAR)
    for s in (-1, 1):
        # Ways on to the car park and to the yard.
        m.slab(ccw([(s * 13, -4.2), (s * 14.4, -WAY), (s * 16, -WAY), (s * 16, WAY), (s * 14.4, WAY), (s * 13, 4.2)]), 0, 0.028, TAR, TAR)
    m.slab(rect(0, 7.65, 26, 0.7), 0, 0.12, GRANITE, GRANITE)
    m.slab(stadium(20.4, 6.2), 0.02, 0.22, GRANITE, GRANITE)
    m.slab(stadium(19.8, 5.6), 0.2, 0.34, GRANITE, Finish("leaves", 0x7C9A4E))
    m.far.append(("roof", 0, 0, 20, 5.8, 0, 0.35))
    for s in (-1, 1):
        # A line of flowers on both sides, and two trees.
        for k in range(15):
            kind = ("tulips", "daisies")[k % 2]
            m.plant(kind, -7.7 + 1.1 * k, s * 2.1, 0.32, 0.5, 0.5, 40 * k, m.bloom(kind))
        for k in range(4):
            m.plant("boxwood", s * (3.0 + 0.9 * k), 0, 0.32, 0.75, 0.6, 70 * k)
        m.mark("tree 5.4 1.8", s * 7.6, 0, 0.33)
        lamp(m, s * 9.3, 0, 0.33, 4.6)
        # Trees in round beds where the lane bends away.
        for y in (-6.6, 6.6):
            m.cylinder(s * 14.4, y, 0, 0.45, 1.25, GREY_STONE, 20, top=Finish("leaves", 0x7C9A4E))
            m.mark("tree 5.4 1.8", s * 14.4, y, 0.43)
        for k in range(4):
            m.cylinder(s * (5.2 + 1.5 * k), -7.75, 0, 0.85, 0.1, INOX, 10)
        for a in (0.2, 0.5):
            m.mark("person stand", s * (4 + 9 * a), 7.5, 0, 90 * s + 60 * a)
    # Cars that wait at the kerb.
    for x in (-5.4, 1.2, 7.4):
        m.mark("car", x, 5.95, 0.04, 90)
    anchor(m)


def anchor(m):
    """An old anchor on a plinth."""
    iron = Finish("smooth", 0x2E3A40)
    for size, low, high in ((3.2, 0.3, 0.75), (2.7, 0.75, 1.2), (2.1, 1.2, 2.7)):
        m.box(0, 0, low, size, size, high - low, Finish("granite", 0xC9C5BB))
    m.far.append(("wall", 0, 0, 2.3, 2.3, 0.3, 2.7))
    for f in sides(0, 0, 2.1, 2.1):
        m.bar(f, -0.7, 0.7, 1.6, 2.35, 0, 0.05, BRONZE)
    # The anchor leans a little, as if it had just been set down.
    at = lambda x, z: Vector((x + 0.06 * (z - 2.7), 0, z))
    m.tube([at(0, 2.9), at(0, 7.4)], 0.2, iron, 10)
    m.tube([at(0, 6.7) + Vector((0, -1.35, 0)), at(0, 6.7) + Vector((0, 1.35, 0))], 0.13, iron, 8)
    for s in (-1, 1):
        m.blob(at(0, 6.7).x, s * 1.4, 6.7, 0.24, iron, 1, 1)
        arm = [at(s * 1.95 * math.sin(math.radians(k * 15)), 4.75 - 1.85 * math.cos(math.radians(k * 15))) for k in range(6)]
        m.tube(arm, 0.2, iron, 8)
        tip = arm[-1]
        fluke = [tip + Vector((s * 0.5, 0, 0.75)), tip + Vector((-s * 0.75, 0.5, -0.1)), tip + Vector((-s * 0.75, -0.5, -0.1))]
        back = tip + Vector((s * 0.35, 0, -0.35))
        for a, b in zip(fluke, fluke[1:] + fluke[:1]):
            m.face([a, b, back], iron)
            m.face([b, a, back], iron)
        m.face(fluke, iron)
        m.face(fluke[::-1], iron)
    ring = [at(0.42 * math.cos(math.radians(30 * k)), 7.8 + 0.42 * math.sin(math.radians(30 * k))) for k in range(13)]
    m.tube(ring, 0.08, iron, 6)
    for k in range(11):
        # A chain that falls from the ring to the plinth.
        a, t = 0.9 * k, k / 10
        m.blob(0.45 + 0.85 * t, 0.25 - 0.5 * t, 7.4 - 4.55 * t ** 0.6, 0.15, iron, 1.3, 1)
    m.far.append(("wall", 0, 0, 0.7, 0.7, 2.7, 8.2))


# The ways for cars over the quay. A lane is 6 m wide and lies along x in the
# middle of a piece 16 m deep, so that all pieces fit each other.
WAY = 3.0
KERB = 0.3
WALK = 0.13
TURF = Finish("grass", 0x6F8F49)
BAY = 2.5


def ccw(points):
    """The same outline, counter-clockwise."""
    turn = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    return points if turn > 0 else points[::-1]


def bent(points, radii, steps=6):
    """A line through points, round at each one between its ends."""
    out = [points[0]]
    for a, b, c, r in zip(points, points[1:], points[2:], radii):
        a, b, c = Vector(a), Vector(b), Vector(c)
        back, on = (a - b).normalized(), (c - b).normalized()
        # The corners here are square, so the arc starts one radius away.
        p, q = b + back * r, b + on * r
        middle = p + on * r
        for k in range(steps + 1):
            t = math.pi / 2 * k / steps
            out.append(tuple(middle - on * r * math.cos(t) - back * r * math.sin(t)))
    return [*out, points[-1]]


def between(m, a, b, low, high, side, top):
    """Ground between two lines that run the same way."""
    m.slab(ccw([*a, *b[::-1]]), low, high, side, top)


def turf(m, outline, z=0.0):
    """A lawn in a rim of granite."""
    m.slab(ccw(outline), z, 0.2, GRANITE, TURF)


def dashes(m, xs, y=0.0, z=0.042):
    for x in xs:
        m.box(x, y, z - 0.012, 1.6, 0.13, 0.012, SNOW)


def verge(m, x0, x1, s, low=4.9):
    """A bed beside a lane with a tree and what flowers, from `low` to the edge."""
    x, y = (x0 + x1) / 2, s * (low + 8) / 2
    turf(m, rect(x, y, x1 - x0, 8 - low))
    m.mark("tree 5.8 2.0", x, y, 0.18)
    count = int((x1 - x0) / 0.62)
    for k in range(count):
        kind = ("azalea", "boxwood")[(k // 2) % 2]
        m.plant(kind, x0 + (k + 0.5) * (x1 - x0) / count, s * (low + 0.45), 0.18, 0.55, 0.42, 70 * k, m.bloom(kind) if kind == "azalea" else None)


def walks(m, path, x0, x1):
    """Kerb and pavement on one side of a lane."""
    between(m, path(0), path(KERB), 0, 0.15, GRANITE, GRANITE)
    between(m, path(KERB), path(1.9), 0, WALK, GRANITE, COOL)


@sized(8, 16)
def harbour_lane(m):
    """A lane between pavements and beds, with a crossing for people."""
    m.slab(rect(0, 0, 8, 16), 0, 0.015, FLAGS, FLAGS)
    m.slab(rect(0, 0, 8, 2 * WAY), 0.01, 0.03, TAR, TAR)
    m.far.append(("roof", 0, 0, 8, 16, 0, 0.06))
    for s in (-1, 1):
        walks(m, lambda off: [(-4, s * (WAY + off)), (4, s * (WAY + off))], -4, 4)
        for x0, x1 in ((-4, -1.5), (1.5, 4)):
            verge(m, x0, x1, s)
        dashes(m, [s * 2.9])
        # Where people wait, feet feel it.
        m.box(0, s * (WAY + 0.75), WALK, 2.8, 0.45, 0.014, Finish("cast", 0xDDB445))
    for k in range(6):
        m.box(0, -2.5 + k, 0.03, 2.8, 0.5, 0.012, SNOW)
    m.mark("person stand", 0.5, 4.6, WALK, 160)
    # The sign of the car park, to be read from both sides.
    m.post(-3.3, 5.1, 0.1, 3.3, 0.09, STEEL)
    for way in (-90, 90):
        f = Frame((-3.3, 5.1, 0), way)
        m.bar(f, -0.5, 0.5, 2.3, 3.3, 0.04, 0.09, Finish("smooth", 0x2A62AE), back=True)
        for u0, u1, v0, v1 in ((-0.22, -0.08, 2.45, 3.15), (-0.08, 0.2, 3.02, 3.15), (-0.08, 0.2, 2.74, 2.87), (0.1, 0.24, 2.8, 3.1)):
            m.bar(f, u0, u1, v0, v1, 0.09, 0.11, WHITE)


@sized(8, 16)
def harbour_pass(m):
    """The way in and out: a hut on an island between two barriers."""
    wide = 4.5
    m.slab(rect(0, 0, 8, 16), 0, 0.015, FLAGS, FLAGS)
    path = lambda s: lambda off: [(-4, s * (WAY + off)), (-2.9, s * (WAY + off)), (-1.7, s * (wide + off)), (1.7, s * (wide + off)), (2.9, s * (WAY + off)), (4, s * (WAY + off))]
    m.slab(ccw([*path(-1)(0), *path(1)(0)[::-1]]), 0.01, 0.03, TAR, TAR)
    m.far.append(("roof", 0, 0, 8, 16, 0, 0.06))
    for s in (-1, 1):
        between(m, path(s)(0), path(s)(KERB), 0, 0.15, GRANITE, GRANITE)
        line = [(x, y) for x, y in path(s)(KERB)]
        turf(m, [*line, (4, s * 8), (-4, s * 8)])
        m.mark("tree 6.0 2.1", 2.2 * s, s * 6.7, 0.18)
        for k in range(9):
            kind = ("boxwood", "azalea", "boxwood")[k % 3]
            m.plant(kind, -3.4 + 0.85 * k, s * 5.45, 0.18, 0.6, 0.46, 50 * k, m.bloom(kind) if kind == "azalea" else None)
    m.slab(rounded(0, 0, 5.2, 1.7, 0.8), 0.02, 0.17, SAFETY, GRANITE)
    hut = rect(0, 0, 2.0, 1.3)
    for f in edges(hut):
        with m.facade(f, 0.17, 2.5, Finish("smooth", 0xE9E6DC)) as wall:
            wall.window(0, 1.05, Window(1.5 if f.half > 0.8 else 0.85, 1.0, cols=2 if f.half > 0.8 else 1, frame=DARK, sill=None, inset=0.05))
    m.slab(offset(hut, 0.3), 2.5, 2.66, NAVY, TIN)
    for s in (-1, 1):
        # Those who come in keep to one side of the hut, and those who leave to the other.
        x = -1.75 * s
        m.box(x, s * 0.45, 0.17, 0.32, 0.36, 1.0, RED)
        lift = math.radians(4 if s < 0 else 62)
        for k in range(8):
            a, b = 0.45 * k, 0.45 * (k + 1)
            at = lambda t: (x, s * (0.55 + t * math.cos(lift)), 1.0 + t * math.sin(lift))
            beam(m, at(a), at(b), 0.07, 0.11, SNOW if k % 2 else RED)
        dashes(m, [3.0 * s], 0.0)


@sized(16, 16)
def harbour_bays(m):
    """Bays on both sides of a lane that runs on, each row with a tree at one end."""
    m.slab(rect(0, 0, 16, 16), 0, 0.03, TAR, TAR)
    m.far.append(("roof", 0, 0, 16, 16, 0, 0.06))
    dashes(m, [-6, -2, 2, 6])
    line = lambda x, y, w, d: m.box(x, y, 0.03, w, d, 0.012, SNOW)
    for s in (-1, 1):
        # A hedge behind the bays, in a strip of granite.
        m.slab(rect(0, s * 7.7, 16, 0.6), 0, 0.2, GRANITE, Finish("leaves", 0x7C9A4E))
        m.hedge(0, s * 7.7, 15.8, 0.5, 0.62, 0.18)
        first = -8 if s > 0 else -4.5
        for k in range(5 + 1):
            line(min(max(first + k * BAY, -7.94), 7.94), s * 5.15, 0.11, 4.3)
        for k in range(5):
            x = first + (k + 0.5) * BAY
            m.box(x, s * 6.95, 0.03, 1.6, 0.15, 0.12, CONCRETE)
            if (k, s) == (4, 1):
                # Kept free for whoever comes in a wheelchair.
                m.box(x, s * 5.1, 0.03, 2.2, 4.0, 0.01, Finish("smooth", 0x2F6DB3))
                at = lambda u, v: (x + u, s * 5.1 + v, 0.045)
                wheel_ = [math.radians(200 + 20 * k) for k in range(11)]
                m.tube([at(0.5 * math.cos(a), 0.5 * math.sin(a) - 0.35) for a in wheel_], 0.06, SNOW, 4)
                for line_ in ([at(-0.1, 0.7), at(-0.1, -0.1), at(0.45, -0.1), at(0.7, -0.8)], [at(-0.1, 0.35), at(0.4, 0.35)]):
                    m.tube(line_, 0.07, SNOW, 4)
                m.cylinder(x - 0.1, s * 5.1 + 1.05, 0.04, 0.052, 0.2, SNOW, 12)
            elif (k, s) not in ((1, 1), (3, -1)):
                m.mark("car", x + m.random.uniform(-0.1, 0.1), s * (4.9 + m.random.uniform(-0.1, 0.15)), 0.04, (180 if s > 0 else 0) + (180 if m.random.random() < 0.3 else 0))
        x = s * 6.25
        bed = rounded(x, s * 5.45, 3.3, 3.9, 1.1, corners=(1, 1, 0, 0) if s > 0 else (0, 0, 1, 1))
        turf(m, bed)
        m.mark("tree 6.2 2.2", x + s * 0.5, s * 5.9, 0.18)
        for k in range(4):
            kind = ("azalea", "boxwood")[k % 2]
            m.plant(kind, x - 1.05 + 0.7 * k, s * 4.2, 0.18, 0.55, 0.42, 90 * k, m.bloom(kind) if kind == "azalea" else None)
        # A mast with a lamp over each row.
        lamp(m, x - s * 0.9, s * 6.2, 0.18, 5.0)


@sized(24, 16)
def harbour_fork(m):
    """The street over the quay, and the lane to the car park that leaves it to
    the left. The middle of the street lies 4 m right of the middle."""
    mid, bend = 4.0, 3.2
    left, right = mid - LANE, mid + LANE
    m.slab(rect(0, 0, 24, 16), 0, 0.015, FLAGS, FLAGS)
    path = lambda s: lambda off: bent([(left - off, s * 8), (left - off, s * (WAY + off)), (-12, s * (WAY + off))], [bend - off])
    m.slab(ccw([(right, -8), (right, 8), *path(1)(0), *path(-1)(0)[::-1]]), 0.01, 0.03, TAR, TAR)
    m.far.append(("roof", 0, 0, 24, 16, 0, 0.06))
    for s in (-1, 1):
        walks(m, path(s), -12, left)
        x0, x1 = -12, left - 4.2
        verge(m, x0, (x0 + x1) / 2 - 0.2, s)
        verge(m, (x0 + x1) / 2 + 0.2, x1, s)
        lamp(m, left - 1.4, s * 5.6, WALK, 4.6)
        lamp(m, right + 1.2, s * 4, WALK, 4.6)
    dashes(m, [-10.4, -6.8])
    line = lambda off: [(right + off, -8), (right + off, 8)]
    walks(m, line, 0, 0)
    for y in (-6, -2, 2, 6):
        m.box(mid, y, 0.03, 0.14, 1.6, 0.012, SNOW)
    # Who comes out of the lane gives way.
    for k in range(6):
        m.box(left - bend - 0.3, -2.6 + 0.5 * k, 0.03, 0.35, 0.3, 0.012, SNOW)


def far_end(m, long, path, inner=None):
    """Lawns about the end of the lanes, which come in from the right."""
    m.slab(rect(0, 0, 8, long), 0, 0.015, GRANITE, GRANITE)
    m.far.append(("roof", 0, 0, 8, long, 0, 0.06))
    way = [*path(0), *(inner(0)[::-1] if inner else [])]
    m.slab(ccw(way), 0.01, 0.03, TAR, TAR)
    between(m, path(0), path(KERB), 0, 0.15, GRANITE, GRANITE)
    half = long / 2
    turf(m, [*path(KERB), (4, half), (-4, half), (-4, -half), (4, -half)])


def loop_end(m, long):
    """The two lanes meet: a lane joins their ends."""
    c = long / 2 - 8
    out = lambda off: bent([(4, -c - WAY - off), (-3.1 - off, -c - WAY - off), (-3.1 - off, c + WAY + off), (4, c + WAY + off)], [3.6 + off] * 2)
    inner = lambda off: bent([(4, -c + WAY + off), (2.6 + off, -c + WAY + off), (2.6 + off, c - WAY - off), (4, c - WAY - off)], [1.0 - off] * 2)
    far_end(m, long, out, inner)
    between(m, inner(0), inner(KERB), 0, 0.15, GRANITE, GRANITE)
    turf(m, inner(KERB))
    count = round((2 * c - 2 * WAY - 1) / 0.9)
    for k in range(count):
        m.plant("boxwood", 3.45, (k + 0.5 - count / 2) * 0.9, 0.18, 0.6, 0.42, 60 * k)
    dashes(m, [3.0], -c)
    dashes(m, [3.0], c)
    for k in range(int(2 * c / 4)):
        m.box(-0.25, -c + 3.2 + 4 * k, 0.03, 0.13, 1.6, 0.012, SNOW)
    for s in (-1, 1):
        for x, y, size in ((-1.9, 6.0, "tree 6.2 2.2"), (2.0, 6.3, "tree 5.2 1.8")):
            m.mark(size, x, s * (c + y), 0.18)
        for k in range(8):
            kind = ("azalea", "tulips")[(k // 2) % 2]
            m.plant(kind, -2.6 + 0.85 * k, s * (c + 4.1), 0.18, 0.5, 0.42, 70 * k, m.bloom(kind))


@sized(8, 32)
def harbour_return(m):
    loop_end(m, 32)


@sized(8, 40)
def harbour_return_long(m):
    loop_end(m, 40)


@sized(8, 16)
def harbour_end(m):
    """Where a single lane ends, with room to turn a car round."""
    far = 6.2
    path = lambda off: bent(
        [(4, -WAY - off), (2.4 + off, -WAY - off), (2.4 + off, -far - off), (-3.2 - off, -far - off), (-3.2 - off, far + off), (2.4 + off, far + off), (2.4 + off, WAY + off), (4, WAY + off)],
        [1.0 - off, 1.4 + off, 1.4 + off, 1.4 + off, 1.4 + off, 1.0 - off],
    )
    far_end(m, 16, path)
    dashes(m, [3.0])
    for s in (-1, 1):
        for k in range(8):
            kind = ("azalea", "tulips")[(k // 2) % 2]
            m.plant(kind, -3.3 + 0.95 * k, s * 7.3, 0.18, 0.5, 0.42, 70 * k, m.bloom(kind))


@sized(47.6, 30)
def harbour_route(m):
    """The way for lorries through the yard: between the rows of containers, then
    along the fence to the cranes. The front looks out to sea."""
    x0, x1, y0, y1 = -23.8, 23.8, 15.0, -15.0
    wide, narrow = 6.4, 4.2
    line = lambda off: bent(
        [(x0, y0 - off), (x1 - off, y0 - off), (x1 - off, y1)],
        [5.0 - off],
    )
    inner = lambda off: bent([(x0, y0 - wide + off), (x1 - narrow + off, y0 - wide + off), (x1 - narrow + off, y1)], [1.6 + off])
    m.slab(ccw([*line(0), *inner(0)[::-1]]), 0, 0.02, TAR, TAR)
    m.far.append(("roof", 0, y0 - wide / 2, 47.6, wide, 0, 0.06))
    m.far.append(("roof", x1 - narrow / 2, -wide / 2, narrow, 30 - wide, 0, 0.06))
    for path in (line, inner):
        between(m, path(0.18), path(0.32), 0.015, 0.03, SAFETY, SAFETY)
    dashes(m, [x0 + 2 + 4 * k for k in range(10)], y0 - wide / 2, 0.032)
    for y in (4.0, -3.0, -10.0):
        # One way to the cranes.
        x = x1 - narrow / 2
        m.box(x, y + 0.7, 0.02, 0.2, 1.4, 0.012, SNOW)
        m.face([(x - 0.5, y, 0.032), (x, y - 1.1, 0.032), (x + 0.5, y, 0.032)], SNOW)
    m.box(x1 - narrow / 2, y1 + 0.3, 0.02, narrow - 0.6, 0.4, 0.012, SNOW)


@sized(16, 8)
def harbour_lawn(m):
    """A lawn along the land or a wall, with trees, flowers and a bench."""
    turf(m, rect(0, 0, 16, 7.4))
    m.far.append(("roof", 0, 0, 16, 7.4, 0, 0.2))
    # A path of slabs cuts through to the bench.
    m.slab(rounded(1.0, -1.98, 4.6, 3.4, 1.2, corners=(0, 0, 1, 1)), 0, 0.22, GRANITE, COOL)
    for x in (-0.1, 2.1):
        bench(m, x, -1.1, 0, 0.22)
    m.mark("person stand", 1.6, -2.9, 0.22, 20)
    for x, y, size in ((-5.9, 0.9, "tree 6.6 2.4"), (-2.6, 2.0, "tree 5.4 1.9"), (4.9, 1.6, "tree 6.2 2.2"), (6.6, -1.9, "tree 4.6 1.6")):
        m.mark(size, x, y, 0.18)
    m.hedge(0, 3.35, 15.8, 0.55, 0.75, 0.18)
    for k in range(15):
        # A ribbon of flowers that swings about.
        kind = ("tulips", "azalea", "daisies")[(k // 3) % 3]
        x = -7.4 + 0.42 * k
        m.plant(kind, x, -1.9 + 0.7 * math.sin(k * 0.55), 0.18, 0.5, 0.42, 60 * k, m.bloom(kind))
    for k in range(5):
        kind = ("hydrangea", "azalea")[k % 2]
        m.plant(kind, 0.1 + 0.75 * k - 0.7, 0.2, 0.18, 0.7, 0.5, 50 * k, m.bloom(kind))


@sized(8, 0.3)
def harbour_rail(m):
    """A railing at the edge of a quay where no ship lies."""
    m.box(0, 0, 0, 8, 0.3, 0.12, GRANITE)
    m.far.append(("wall", 0, 0, 8, 0.08, 0, 1.0))
    for k in range(5):
        m.post(-3.96 + 1.98 * k, 0, 0.1, 1.08, 0.055, INOX)
    m.box(0, 0, 1.06, 8, 0.09, 0.05, OAK)
    for z in (0.32, 0.5, 0.68, 0.86):
        m.box(0, 0, z, 8, 0.02, 0.02, INOX)


@sized(8, 0.3)
def harbour_fence(m):
    """A fence of steel pales around the yard."""
    green = Finish("smooth", 0x3D5A50)
    m.box(0, 0, 0, 8, 0.3, 0.14, CONCRETE)
    m.far.append(("wall", 0, 0, 8, 0.08, 0, 1.6))
    for k in range(4):
        m.post(-3.0 + 2.0 * k, 0, 0.1, 2.35, 0.08, green)
    for z in (0.4, 2.0):
        m.box(0, 0, z, 8, 0.05, 0.06, green)
    for k in range(40):
        m.box(-3.9 + 0.2 * k, 0, 0.25, 0.035, 0.02, 1.95, green)


def harbour_tree(m):
    """A tree in a round bed with benches about it, and two lamps."""
    m.cylinder(0, 0, 0, 0.5, 2.1, GREY_STONE, 24, top=Finish("leaves", 0x7C9A4E))
    m.lathe(0, 0, [(1.75, 0.5), (2.2, 0.5), (2.2, 0.62), (1.75, 0.62)], STONE, 24)
    m.far.append(("wall", 0, 0, 4.0, 4.0, 0, 0.6))
    m.mark("tree 6.4 2.3", 0, 0, 0.5)
    for k in range(9):
        a = 2 * math.pi * k / 9
        kind = ("tulips", "boxwood", "daisies")[k % 3]
        m.plant(kind, 1.3 * math.cos(a), 1.3 * math.sin(a), 0.48, 0.45, 0.4, 40 * k, m.bloom(kind) if kind != "boxwood" else None)
    for k in range(4):
        a = math.radians(45 + 90 * k)
        bench(m, 3.3 * math.cos(a), 3.3 * math.sin(a), 45 + 90 * k + 90, 0)
    for x, y in ((-5.6, -5.6), (5.6, 5.6)):
        lamp(m, x, y, 0, 4.2)
    m.mark("person stand", 2.6, -4.6, 0, 160)
    m.mark("person stand", 3.4, -4.9, 0, -60)


@sized(16, 14)
def harbour_mole(m):
    """A breakwater of rocks with a path on it and a wall against the waves."""
    top, side, base = 0.0, 2.6, 7.0
    for s in (-1, 1):
        out = [(-8, s * base, FOOT), (8, s * base, FOOT), (8, s * side, top), (-8, s * side, top)]
        toward(m, out, Finish("rubble", 0x8E8B82), (0, s, 0.5))
        for k in range(26):
            t = m.random.random()
            z = FOOT * 0.62 * t
            y = s * (side + (base - side) * z / FOOT + 0.05)
            r = 0.55 + 0.45 * m.random.random()
            m.blob(-7.1 + 14.2 * (k + 0.5) / 26, y, z, r, ROCK, 0.75, 1)
    for s in (-1, 1):
        shape = [(s * 8, -base, FOOT), (s * 8, base, FOOT), (s * 8, side, top), (s * 8, -side, top)]
        toward(m, shape, Finish("rubble", 0x8E8B82), (s, 0, 0))
    m.slab(rect(0, 0, 16, 2 * side), top, 0.35, GRANITE, SLABS)
    m.slab(rect(0, side - 0.35, 16, 0.7), 0.35, 1.45, GRANITE, GRANITE)
    m.far.append(("wall", 0, 0, 16, 9, FOOT, 0.35))
    for x in (-4, 4):
        lamp(m, x, -side + 0.35, 0.35, 3.6)


def rail(m, x, y, r, z, finish=INOX, steps=16):
    path = [(x + r * math.cos(2 * math.pi * k / steps), y + r * math.sin(2 * math.pi * k / steps)) for k in range(steps + 1)]
    m.railing(path, z, "bars", finish, 1.0)


@sized(15, 15)
def lighthouse(m):
    """White and red, on the round head of the breakwater."""
    m.lathe(0, 0, [(7.4, FOOT), (5.4, -0.4)], Finish("rubble", 0x8E8B82), 28)
    for k in range(44):
        a, t = 2 * math.pi * k / 44 + 0.2 * m.random.random(), m.random.random()
        z = -0.3 + FOOT * 0.6 * t
        r = 5.4 + 2.0 * (z + 0.4) / (FOOT + 0.4)
        m.blob((r - 0.3) * math.cos(a), (r - 0.3) * math.sin(a), z, 0.5 + 0.35 * m.random.random(), ROCK, 0.75, 1)
    m.lathe(0, 0, [(5.4, -0.4), (5.4, 0.35), (0, 0.35)], GRANITE, 28, smooth=False)
    rail(m, 0, 0, 5.0, 0.35, SNOW, 20)
    white, red = Finish("plaster", 0xF6F4EE), Finish("plaster", 0xC23A2E)
    m.lathe(0, 0, [(3.0, 0.35), (3.0, 0.95), (2.55, 1.05)], GRANITE, 28, smooth=False)
    high, count = 15.4, 5
    at = lambda z: 2.45 - 0.95 * ((z - 1.0) / (high - 1.0)) ** 0.8
    for k in range(count):
        a, b = (1.0 + (high - 1.0) * j / count for j in (k, k + 1))
        profile = [(at(a + (b - a) * j / 3), a + (b - a) * j / 3) for j in range(4)]
        m.lathe(0, 0, profile, red if k % 2 else white, 28)
    m.far.append(("wall", 0, 0, 4.0, 4.0, 0.3, high))
    m.far.append(("roof", 0, 0, 2.6, 2.6, high, high + 4.4))
    door = Frame((0, -2.5, 1.0), 0)
    m.bar(door, -0.75, 0.75, 0, 2.6, -0.4, 0.12, GRANITE)
    m.bar(door, -0.5, 0.5, 0, 2.2, 0.12, 0.18, RED)
    m.steps(door.moved(v=-0.65, n=0.12), 0, 1.8, 0.65, 3, 0.3, GRANITE)
    for k, z in enumerate((5.2, 8.6, 12.0)):
        for turn in (0, 180) if k % 2 == 0 else (90, 270):
            way = math.radians(turn)
            f = Frame((math.sin(way) * at(z), -math.cos(way) * at(z), 0), turn)
            m.bar(f, -0.4, 0.4, z - 0.12, z + 1.22, -0.2, 0.06, SNOW)
            m.pane(f, outline(0, z, 0.56, 1.1, 0.28), 0.08)
    m.lathe(0, 0, [(1.5, high), (2.3, high + 0.45), (2.3, high + 0.65), (0, high + 0.65)], SNOW, 28, smooth=False)
    deck = high + 0.65
    rail(m, 0, 0, 2.15, deck, SNOW, 18)
    m.lathe(0, 0, [(1.35, deck), (1.35, deck + 0.7), (1.2, deck + 0.75)], SNOW, 16, smooth=False)
    count = 10
    ring = [(1.18 * math.cos(2 * math.pi * k / count), 1.18 * math.sin(2 * math.pi * k / count)) for k in range(count)]
    for f in edges(ring):
        m.pane(f, outline(0, deck + 0.75, 2 * f.half, 1.7), 0, 4)
        m.bar(f, -f.half - 0.04, -f.half + 0.04, deck + 0.75, deck + 2.45, -0.02, 0.05, RED, under=False)
    m.lathe(0, 0, [(0.3, deck + 0.75), (0.45, deck + 1.2), (0.45, deck + 1.9), (0.2, deck + 2.3)], SAFETY, 12)
    cap = deck + 2.45
    m.lathe(0, 0, [(1.18, cap - 0.02), (1.55, cap), (1.5, cap + 0.16), (1.1, cap + 0.75), (0.5, cap + 1.15), (0.16, cap + 1.3), (0.2, cap + 1.5), (0, cap + 1.7)], RED, 20)
    m.post(0, 0, cap + 1.6, cap + 3.0, 0.06, DARK)


@sized(5, 24)
def harbour_jetty(m):
    """Planks on piles for small boats."""
    for k in range(48):
        y = -11.75 + 0.5 * k
        m.box(0, y, -0.12, 3.0, 0.44, 0.12, TEAK._replace(colour=(0xA8845C, 0x9C7A54, 0xB18E66)[k % 3]))
    for x in (-1.2, 1.2):
        m.box(x, 0, -0.42, 0.24, 24, 0.3, WALNUT)
    for k in range(7):
        y = -11.4 + 3.8 * k
        for s in (-1, 1):
            m.cylinder(s * 1.68, y, FOOT, 0.75, 0.17, WALNUT, 10, top=SNOW)
        m.box(0, y, -0.7, 3.7, 0.26, 0.28, WALNUT)
    m.far.append(("roof", 0, 0, 3, 24, -0.6, 0))
    for s, y in ((-1, -8), (1, -2), (-1, 4)):
        # Tyres hang between the piles.
        for t in range(10):
            a, b = (2 * math.pi * j / 10 for j in (t, t + 1))
            m.tube([(s * 1.72, y + 0.34 * math.cos(c), -0.55 + 0.34 * math.sin(c)) for c in (a, b)], 0.11, RUBBER, 6)
    m.box(2.3, 11.8, -0.12, 0.4, 0.4, 0.12, TEAK)
    m.box(-2.3, 11.8, -0.12, 0.4, 0.4, 0.12, TEAK)
    m.mark("person stand", 0.4, -9.0, 0, 30)


# What stands on it


def spot(m, x, y, z, way):
    """A floodlight that looks down and to one side."""
    m.box(x, y, z, 0.62, 0.3, 0.42, DARK)
    f = Frame((x, y + way * 0.16, 0), 0 if way < 0 else 180)
    m.face([f.at(-0.26, z + 0.05), f.at(0.26, z + 0.05), f.at(0.26, z + 0.37), f.at(-0.26, z + 0.37)], Finish("smooth", 0xFBF3D8))


@sized(18, 44)
def harbour_crane(m):
    """A gantry crane that reaches over the ships. Its rails lie at 0 and 12 m."""
    paint, white, rung = PAINT, SNOW, SNOW
    half, sea, land, portal, boom = 6.6, 0.0, 12.0, 11.5, 24.0
    for y in (sea, land):
        for s in (-1, 1):
            # Two bogies under each leg, with their wheels and buffers.
            m.box(s * half, y, 1.15, 2.6, 0.7, 0.45, paint)
            for e in (-1, 1):
                x = s * half + e * 1.05
                m.box(x, y, 0.5, 1.75, 0.62, 0.62, paint)
                for w in (-0.42, 0.42):
                    m.tube([(x + w, y - 0.36, 0.36), (x + w, y + 0.36, 0.36)], 0.31, DARK, 14)
                    m.tube([(x + w, y - 0.39, 0.36), (x + w, y + 0.39, 0.36)], 0.12, STEEL, 8)
            m.tube([(s * (half + 1.85), y, 0.85), (s * (half + 2.15), y, 0.85)], 0.17, RUBBER, 8)
            beam(m, (s * half, y, 1.55), (s * half, y, portal), 1.05, 1.05, paint, ends=False)
            beam(m, (s * half, y, portal + 1.4), (s * half, y, boom - 0.5), 0.9, 0.9, paint, ends=False)
            # Warning stripes at the foot.
            for k in range(4):
                m.box(s * half, y, 1.7 + 0.36 * k, 1.09, 1.09, 0.18, BLACK if k % 2 else SAFETY)
        beam(m, (-half + 0.5, y, 4.0), (half - 0.5, y, 4.0), 0.8, 1.0, paint, ends=False)
        beam(m, (-half - 0.7, y, portal + 0.7), (half + 0.7, y, portal + 0.7), 1.15, 1.5, paint)
        beam(m, (-half - 0.5, y, boom - 0.42), (half + 0.5, y, boom - 0.42), 0.85, 0.82, paint)
        # The number of the crane.
        f = Frame((0, y - 0.6, 0), 0)
        for k in range(3):
            glyph(m, f, -1.5 + 1.5 * k, portal + 0.22, 0.95, SNOW, 0.02)
    for s in (-1, 1):
        x = s * half
        beam(m, (x, sea + 0.55, portal + 0.7), (x, land - 0.55, portal + 0.7), 0.85, 1.25, paint, ends=False)
        beam(m, (x, sea + 0.3, portal + 1.5), (x, land - 0.3, boom - 1.2), 0.5, 0.5, paint, ends=False)
        # The girders of the boom, with a walkway outside each.
        beam(m, (s * 1.75, -21.9, boom + 0.75), (s * 1.75, 21.9, boom + 0.75), 0.72, 1.5, paint)
        m.box(s * 2.55, 0, boom + 0.62, 0.86, 43.4, 0.06, ZINC_STEEL)
        m.railing([(s * 2.95, -21.6 * s), (s * 2.95, 21.6 * s)], boom + 0.68, "bars", rung, 1.05)
        for k in range(12):
            y = -20.5 + 3.7 * k
            m.tube([(s * 2.1, y, boom + 0.1), (s * 2.9, y, boom + 0.6)], 0.05, paint, 4)
        m.box(s * 1.33, 0, boom + 0.05, 0.12, 43.4, 0.14, STEEL)
    for k in range(11):
        y = -21.0 + 4.2 * k
        beam(m, (-1.4, y, boom + 1.1), (1.4, y, boom + 1.1), 0.34, 0.5, paint, ends=False)
        if k < 10:
            e = 1 if k % 2 else -1
            m.tube([(-1.4 * e, y + 0.2, boom + 1.1), (1.4 * e, y + 4.0, boom + 1.1)], 0.08, paint, 5)
    # The mast and its stays: flat bars with pins.
    top = 36.0
    for s in (-1, 1):
        beam(m, (s * 2.4, sea, boom + 1.5), (s * 0.95, sea + 1.6, top), 0.62, 0.62, paint, ends=False)
        beam(m, (s * 2.4, land, boom + 1.5), (s * 0.95, sea + 1.9, top), 0.46, 0.46, paint, ends=False)
        beam(m, (s * 1.62, sea + 0.75, boom + 7.4), (s * 1.62, sea + 6.6, boom + 7.0), 0.2, 0.2, paint, ends=False)
        for y in (-20.2, -11.0, 20.4):
            beam(m, (s * 0.95, sea + 1.7, top - 0.2), (s * 1.75, y, boom + 1.6), 0.09, 0.26, white, ends=False)
            m.box(s * 1.75, y, boom + 1.45, 0.5, 0.7, 0.45, paint)
    beam(m, (-1.6, sea + 1.7, top + 0.05), (1.6, sea + 1.7, top + 0.05), 1.0, 0.8, paint)
    beam(m, (-1.55, sea + 0.8, boom + 7.4), (1.55, sea + 0.8, boom + 7.4), 0.34, 0.4, paint, ends=False)
    m.railing([(1.5, sea + 1.2), (-1.5, sea + 1.2)], top + 0.45, "bars", rung, 0.95)
    m.tube([(0, sea + 1.7, top + 0.4), (0, sea + 1.7, top + 2.4)], 0.06, white, 6)
    m.lathe(0, sea + 1.7, [(0, top + 2.35), (0.17, top + 2.45), (0.17, top + 2.7), (0, top + 2.8)], RED, 8)
    # The machine house over the land side.
    m.cladding = "panel"
    house = rect(0, 16.6, 5.6, 6.6)
    m.slab(house, boom + 1.52, boom + 4.5, white)
    m.slab(offset(house, 0.15), boom + 4.5, boom + 4.66, STEEL, ZINC_STEEL, STEEL)
    for f in edges(house):
        for k, u in enumerate(spread(2, f.half, 0.3)):
            if k == 0:
                grille(m, f, u, boom + 2.3, 1.5, 1.2, STEEL)
            else:
                m.bar(f, u - 0.45, u + 0.45, boom + 1.6, boom + 3.6, 0, 0.05, NAVY)
    m.railing(offset(house, -0.1) + offset(house, -0.1)[:1], boom + 4.66, "bars", rung, 1.0)
    for x in (-1.6, 0.4):
        m.cooler(x, 17.4, boom + 4.66, 1.3, 1.1, 0.8)
    # The trolley has a box on its hook, over the yard, and the driver before it.
    at = 5.6
    m.box(0, at, boom - 0.32, 3.4, 4.6, 0.3, DARK)
    for y in (at - 1.7, at + 1.7):
        m.tube([(-1.5, y, boom + 0.02), (1.5, y, boom + 0.02)], 0.2, STEEL, 10)
    m.box(1.9, at - 3.4, boom - 0.3, 2.2, 2.4, 0.16, DARK)
    cab = rect(1.9, at - 3.4, 1.9, 2.1)
    m.slab(cab, boom - 2.7, boom - 1.9, white, None, STEEL)
    m.slab(cab, boom - 0.62, boom - 0.3, white)
    for f in edges(cab):
        m.glazing(f, -f.half, f.half, boom - 1.9, boom - 0.62, -0.02, 2, 1, DARK, 0.08, 0.05, rooms=1)
    drop = 10.4
    for x in (-1.5, 1.5):
        for y in (at - 0.8, at + 0.8):
            m.tube([(x * 0.75, y, boom - 0.3), (x, y * 0.4 + at * 0.6, drop + 0.55)], 0.03, DARK, 4)
    m.box(0, at, drop + 0.3, 3.6, 1.3, 0.3, MACHINE)
    for y in (at - 0.95, at + 0.95):
        beam(m, (-3.0, y, drop + 0.16), (3.0, y, drop + 0.16), 0.24, 0.28, MACHINE)
    for x in (-2.95, 2.95):
        beam(m, (x, at - 1.2, drop + 0.16), (x, at + 1.2, drop + 0.16), 0.26, 0.3, MACHINE)
        for y in (at - 1.15, at + 1.15):
            m.box(x, y, drop - 0.1, 0.16, 0.16, 0.2, STEEL)
    container(m, 0, at, drop - 2.6, CONTAINERS[1])
    # Stairs up the leg on the land side, a flight at a time.
    x = half + 1.25
    levels = 9
    rise = (boom - 1.6) / levels
    for k in range(levels):
        z = 1.5 + rise * k
        a, b = (land - 2.6, land + 1.2)[:: 1 if k % 2 else -1]
        for q in (-0.34, 0.34):
            beam(m, (x + q, a, z), (x + q, b, z + rise), 0.05, 0.2, rung, ends=False)
            m.tube([(x + q, a, z + 1.0), (x + q, b, z + rise + 1.0)], 0.025, rung, 4)
        for t in range(8):
            r = (t + 0.5) / 8
            m.box(x, a + (b - a) * r, z + rise * r, 0.62, 0.26, 0.04, ZINC_STEEL)
        m.box(x, b + (0.45 if b > a else -0.45), z + rise - 0.03, 0.8, 0.9, 0.06, ZINC_STEEL)
        m.tube([(half + 0.5, b, z + rise - 0.06), (x + 0.3, b, z + rise - 0.06)], 0.05, paint, 4)
    # The reel for its cable, and lights over the quay.
    m.tube([(-half + 1.4, land - 0.75, 2.9), (-half + 1.4, land - 0.45, 2.9)], 1.25, MACHINE, 20)
    m.tube([(-half + 1.4, land - 0.8, 2.9), (-half + 1.4, land - 0.4, 2.9)], 0.95, BLACK, 20)
    for x in (-4.2, 0.0, 4.2):
        spot(m, x, sea - 0.75, portal + 1.45, -1)
        spot(m, x, land + 0.75, portal + 1.45, 1)
    m.far.append(("wall", 0, 0, 13.6, 0.9, 0, boom))
    m.far.append(("wall", 0, 12, 13.6, 0.9, 0, boom))
    m.far.append(("roof", 0, 0, 4.0, 43.8, boom, boom + 1.5))
    m.far.append(("wall", 0, 1.6, 2.4, 1.4, boom + 1.5, top))


def container(m, x, y, z, finish, along="x", long=6.06, doors=True):
    """Folded steel in a frame, with castings at its corners. One end has doors
    with their bars, and some carry the letters of a line."""
    d, h = 2.44, 2.59
    size = (long, d) if along == "x" else (d, long)
    frame = Finish("girder", finish.colour)
    dark = Finish("smooth", sum((finish.colour >> 8 * k & 255) * 6 // 10 << 8 * k for k in range(3)))
    m.slab(rect(x, y, size[0] - 0.12, size[1] - 0.12), z + 0.08, z + h - 0.05, finish, finish)
    for a in (-1, 1):
        for b in (-1, 1):
            px, py = x + a * (size[0] / 2 - 0.08), y + b * (size[1] / 2 - 0.08)
            m.box(px, py, z + 0.12, 0.15, 0.15, h - 0.24, frame)
            for v in (0.0, h - 0.12):
                m.box(px, py, z + v, 0.18, 0.17, 0.12, dark)
    letters = m.random.random() < 0.45 and long > 5
    for k, f in enumerate(sides(x, y, *size)):
        for v, tall in ((0.02, 0.15), (h - 0.13, 0.11)):
            m.bar(f, -f.half + 0.16, f.half - 0.16, z + v, z + v + tall, -0.08, 0, frame, ends=False)
        if f.half > 1.5:
            if letters:
                ink = SNOW if finish.colour != 0xD3D6D3 else NAVY
                for j in range(4):
                    glyph(m, f, -f.half + 1.3 + 0.95 * j, z + 1.25, 0.75, ink, -0.05)
        elif doors and k in (0, 1):
            # Two leaves with four bars, their handles and a plate.
            m.bar(f, -1.06, 1.06, z + 0.18, z + h - 0.15, -0.06, -0.025, frame, under=False)
            m.bar(f, -0.012, 0.012, z + 0.18, z + h - 0.15, -0.025, -0.018, BLACK, ends=False, under=False)
            for u in (-0.75, -0.28, 0.28, 0.75):
                m.bar(f, u - 0.022, u + 0.022, z + 0.1, z + h - 0.08, -0.02, 0.02, INOX, under=False)
                m.bar(f, u - 0.02, u + 0.26 * (1 if u < 0 else -1), z + 1.02, z + 1.08, 0.0, 0.03, INOX, ends=False) if u < 0 else m.bar(f, u - 0.26, u + 0.02, z + 1.02, z + 1.08, 0.0, 0.03, INOX, ends=False)
            m.bar(f, 0.42, 0.98 - 0.32, z + 1.5, z + 1.95, -0.024, -0.016, SNOW, ends=False, under=False)
            for v in (2.08, 2.2):
                m.bar(f, 0.34, 0.68, z + v, z + v + 0.05, -0.024, -0.016, SNOW, ends=False, under=False)


@even
@sized(13, 8)
def harbour_stack(m):
    """Containers in rows, short ones and long ones, higher in the middle."""
    last = None

    def tone():
        nonlocal last
        last = m.random.choice([c for c in CONTAINERS if c != last])
        return last

    for row, pair in enumerate(((3, 2), (4, 3), (2, 3))):
        y = -2.64 + 2.64 * row
        both = min(pair)
        # Long boxes lie on two short ones.
        long = [level for level in range(both) if m.random.random() < 0.45]
        for level in range(max(pair)):
            z = level * 2.6
            if level in long:
                container(m, 0, y, z, tone(), long=12.19)
                continue
            for k, count in enumerate(pair):
                if level < count:
                    nudge = 0.05 * (m.random.random() - 0.5)
                    container(m, -3.2 + 6.4 * k + nudge, y + nudge, z, tone())
    m.far.append(("wall", -3.2, 0, 6.1, 7.7, 0, 7.8))
    m.far.append(("wall", 3.2, 0, 6.1, 7.7, 0, 6.9))


@sized(4, 4)
def harbour_mast(m):
    """A tall mast with a crown of lights over the yard."""
    m.cylinder(0, 0, 0, 0.9, 0.95, Finish("cast", 0xB9B7AF), 16, top=SAFETY)
    m.cylinder(0, 0, 0.9, 1.0, 0.5, STEEL, 12)
    m.lathe(0, 0, [(0.3, 1.0), (0.26, 8.0), (0.2, 15.0), (0.13, 22.0)], ZINC_STEEL, 10)
    m.bar(Frame((0, -0.29, 0), 0), -0.14, 0.14, 1.6, 2.4, -0.05, 0.04, DARK)
    m.lathe(0, 0, [(0.13, 21.2), (0.9, 21.3), (0.9, 21.42), (0.13, 21.5)], DARK, 12)
    for k in range(6):
        a = math.pi * k / 3
        x, y = 1.05 * math.cos(a), 1.05 * math.sin(a)
        f = Frame((x, y, 0), math.degrees(a) + 90)
        m.bar(f, -0.32, 0.32, 20.95, 21.4, -0.2, 0.1, DARK, back=True)
        m.face([f.at(-0.27, 20.98, 0.13), f.at(0.27, 20.98, 0.13), f.at(0.27, 21.36, 0.13), f.at(-0.27, 21.36, 0.13)], Finish("smooth", 0xFBF3D8))
    m.post(0, 0, 22.0, 23.4, 0.04, STEEL)
    m.far.append(("wall", 0, 0, 0.5, 0.5, 0, 21.5))


def wheel(m, x, y, r, wide):
    """A tyre with its rim, across X."""
    m.tube([(x - wide / 2, y, r), (x + wide / 2, y, r)], r, RUBBER, 16)
    m.tube([(x - wide / 2 - 0.02, y, r), (x + wide / 2 + 0.02, y, r)], r * 0.52, ZINC_STEEL, 10)
    m.tube([(x - wide / 2 - 0.05, y, r), (x + wide / 2 + 0.05, y, r)], r * 0.2, DARK, 8)


@even
@sized(7, 13)
def harbour_stacker(m):
    """A reach stacker with a container before it. It looks to the front."""
    paint = MACHINE
    for s in (-1, 1):
        for x in (1.25, 1.95):
            wheel(m, s * x, -1.6, 0.85, 0.6)
        wheel(m, s * 1.55, 4.3, 0.78, 0.6)
    m.box(0, 1.5, 0.85, 2.0, 8.2, 0.75, paint)
    m.box(0, -1.6, 0.7, 2.6, 1.3, 0.7, DARK)
    m.box(0, 4.6, 1.6, 2.9, 2.4, 1.15, paint)
    m.box(0, 5.75, 0.8, 3.0, 0.5, 1.5, paint)
    f = Frame((0, 6.0, 0), 180)
    for k in range(6):
        m.bar(f, -1.4 + 0.47 * k, -1.17 + 0.47 * k, 0.85, 1.15, 0, 0.03, BLACK if k % 2 else SAFETY, ends=False)
    grille(m, f, 0, 1.45, 1.8, 0.7, DARK)
    # The driver sits in the middle, under the boom.
    cab = rect(0, 1.6, 1.7, 1.9)
    m.slab(cab, 1.6, 2.3, paint)
    m.slab(offset(cab, 0.06), 3.5, 3.66, paint, DARK, DARK)
    for f in edges(cab):
        m.glazing(f, -f.half, f.half, 2.3, 3.5, -0.02, 1, 1, DARK, 0.1, 0.05)
    root, tip = Vector((0, 5.2, 3.5)), Vector((0, -4.6, 7.3))
    way = (tip - root).normalized()
    beam(m, root, root + way * 6.6, 0.95, 1.0, paint)
    beam(m, root + way * 6.4, tip, 0.72, 0.76, Finish("girder", 0xD0D5D6))
    for s in (-1, 1):
        m.box(s * 0.62, 5.2, 2.7, 0.2, 1.1, 1.2, paint)
        m.tube([(s * 0.75, 0.0, 1.5), (s * 0.68, 0.7, 5.0)], 0.17, DARK, 8)
        m.tube([(s * 0.68, 0.7, 4.1), (s * 0.62, 0.9, 5.3)], 0.11, INOX, 8)
        for y in (3.0, 4.4):
            m.lathe(s * 1.25, y, [(0, 2.75), (0.1, 2.8), (0.1, 3.0), (0, 3.05)], ORANGE, 8)
    m.box(0, -4.6, 6.2, 0.7, 0.8, 1.0, DARK)
    m.box(0, -4.6, 5.9, 5.9, 1.1, 0.34, paint)
    for x in (-2.9, 2.9):
        m.box(x, -4.6, 5.75, 0.24, 2.4, 0.3, paint)
    container(m, 0, -4.6, 3.12, CONTAINERS[3])
    m.box(0, 6.1, 1.0, 0.5, 0.3, 0.3, DARK)
    m.far.append(("wall", 0, 1.5, 3.4, 8.6, 0, 2.8))
    m.far.append(("wall", 0, -4.6, 6.0, 2.4, 3.1, 5.8))


@even
@sized(17, 4)
def harbour_truck(m):
    """A yard tractor and its trailer with a long container, bound for +X."""
    paint = Finish("girder", 0xF0EEE6)
    turned_wheel = lambda x, y, r=0.5: (m.tube([(x, y - 0.16, r), (x, y + 0.16, r)], r, RUBBER, 14), m.tube([(x, y - 0.18, r), (x, y + 0.18, r)], r * 0.55, ZINC_STEEL, 10))
    for s in (-1, 1):
        for x in (-6.6, -5.4, -4.2, 3.3, 4.4):
            turned_wheel(x, s * 1.0)
        turned_wheel(7.0, s * 1.05)
        beam(m, (-7.9, s * 0.5, 1.15), (4.6, s * 0.5, 1.15), 0.16, 0.34, DARK)
        beam(m, (2.6, s * 0.42, 0.85), (7.9, s * 0.42, 0.85), 0.14, 0.26, STEEL)
        m.box(1.0, s * 0.95, 0.12, 0.14, 0.14, 1.0, STEEL)
    for x in (-7.7, -4.6, -1.5, 1.6, 4.4):
        m.box(x, 0, 1.18, 0.18, 2.44, 0.16, DARK)
    container(m, -1.65, 0, 1.36, CONTAINERS[4], long=12.19)
    m.slab(rect(6.75, -0.35, 1.7, 1.5), 0.95, 1.95, paint)
    m.slab(rect(6.75, -0.35, 1.8, 1.6), 2.85, 3.0, paint, paint, DARK)
    for f in sides(6.75, -0.35, 1.7, 1.5):
        m.glazing(f, -f.half, f.half, 1.95, 2.85, -0.02, 1, 1, DARK, 0.1, 0.04)
    m.box(6.9, 0.75, 0.95, 1.8, 0.7, 0.75, paint)
    m.box(8.05, 0, 0.5, 0.2, 2.4, 0.5, SAFETY)
    for y in (-0.85, 0.85):
        m.box(8.16, y, 0.62, 0.04, 0.3, 0.2, Finish("smooth", 0xFBF3D8))
        m.box(-7.98, y, 0.95, 0.05, 0.3, 0.16, RED)
    m.lathe(6.4, -0.35, [(0, 3.0), (0.11, 3.03), (0.11, 3.2), (0, 3.25)], ORANGE, 8)
    m.tube([(5.75, 0.8, 1.0), (5.75, 0.8, 3.1)], 0.07, INOX, 8)
    m.far.append(("wall", -1.65, 0, 12.2, 2.4, 0.4, 3.95))
    m.far.append(("wall", 6.9, 0, 2.0, 2.2, 0.4, 3.0))


@sized(30, 16)
def harbour_shed(m):
    """A godown of red brick under two tiled roofs, with doors to the quay."""
    w, d, high = 28.0, 12.6, 6.2
    brick, tile = Finish("brick", 0x9A4A38), Finish("tiles", 0x5A5F62)
    m.core(0, 0, w - 0.9, d - 0.9, 0, high)
    arch = Window(1.5, 1.9, cols=3, rows=3, arch=0.5, frame=DARK, sill=GRANITE)
    for i, f in enumerate(sides(0, 0, w, d)):
        with m.facade(f, 0, high, brick) as g:
            if i % 2 == 0:
                for k, u in enumerate(spread(6, f.half, 0.6)):
                    if k % 2 == 0:
                        g.hole(u, 0.02, 3.2, 3.9, 0.9)
                        m.face([f.at(a, b, -0.35) for a, b in outline(u, 0.02, 3.2, 3.9, 0.9)], Finish("wood", 0x3F6B57))
                        for a in (-1.45, 0.0, 1.45):
                            m.bar(f, u + a - 0.07, u + a + 0.07, 0.02, 3.0, -0.35, -0.27, DARK)
                        for v in (0.5, 1.9, 3.0):
                            m.bar(f, u - 1.55, u + 1.55, v, v + 0.12, -0.35, -0.25, DARK, ends=False)
                        m.bar(f, u - 1.9, u + 1.9, 4.15, 4.35, 0, 1.5, STEEL)
                    else:
                        g.window(u, 1.7, arch)
            else:
                for u in spread(3, f.half, 0.8):
                    g.window(u, 1.9, arch)
        for u in spread(7 if i % 2 == 0 else 4, f.half + (2.2 if i % 2 == 0 else 1.5)):
            if abs(u) <= f.half:
                m.bar(f, u - 0.22, u + 0.22, 0, high - 0.35, 0, 0.14, brick, under=False)
        m.bar(f, -f.half, f.half, high - 0.35, high - 0.1, 0, 0.2, GRANITE)
        m.bar(f, -f.half, f.half, 0, 0.45, 0, 0.09, GRANITE, under=False) if i % 2 else None
    for s in (-1, 1):
        m.gable(s * w / 4, 0, d, w / 2, high, 3.0, tile, brick, along="y", over=0.35, verge=0.4, trim=GRANITE)
        for e in (-1, 1):
            f = Frame((s * w / 4, e * d / 2, 0), 0 if e < 0 else 180)
            m.bar(f, -0.75, 0.75, high + 0.75, high + 1.9, 0.02, 0.1, GRANITE)
            glyph(m, f, 0, high + 0.9, 0.82, DARK, 0.1)
        for k in range(3):
            m.lathe(s * w / 4, -3.6 + 3.6 * k, [(0.34, high + 2.9), (0.34, high + 3.5), (0.55, high + 3.6), (0, high + 4.0)], STEEL, 10)
    for x, h in ((-9.2, 1.0), (-8.1, 0.7), (9.4, 0.9)):
        m.box(x, -d / 2 - 0.65, 0, 0.95, 0.85, h, OAK)
    m.box(0, d / 2 + 0.6, 0, 0.9, 0.8, 0.8, OAK)


# Terminals. Their front looks at the town.


def bays(m, f, us, low, tops, finish, bar=0.07, rails=(3.0,), out=0.1):
    """A glass wall under a roof that bends: `tops` are its heights at `us`."""
    for k, (a, b) in enumerate(zip(us, us[1:])):
        shape = [(a, low), (b, low), (b, tops[k + 1]), (a, tops[k])]
        if k % 3 == 0:
            room = m.random.randrange(16)
        window = (us[k - k % 3], us[min(len(us) - 1, k - k % 3 + 3)], low, max(tops))
        m.pane(f, shape, 0, room, window)
    for u, top in zip(us, tops):
        m.bar(f, u - bar, u + bar, low, top, 0, out, finish, under=False)
    for v in rails:
        m.bar(f, us[0], us[-1], v - 0.06, v + 0.06, 0, out * 0.8, finish, ends=False)


def shell(m, xs, y0, y1, height, top, under, thick=0.35, lip=None):
    """A roof that bends along the hall: `height(x, t)` with `t` from 0 at the
    front to 1 at the back."""
    ts = (0, 0.25, 0.5, 0.75, 1)
    at = lambda x, t, up: Vector((x, y0 + (y1 - y0) * t, height(x, t) + up))
    lip = lip or under
    for a, b in zip(xs, xs[1:]):
        for t, q in zip(ts, ts[1:]):
            m.face([at(a, t, thick), at(b, t, thick), at(b, q, thick), at(a, q, thick)], top)
            m.face([at(a, q, 0), at(b, q, 0), at(b, t, 0), at(a, t, 0)], under)
        m.face([at(a, 0, 0), at(b, 0, 0), at(b, 0, thick), at(a, 0, thick)], lip)
        m.face([at(b, 1, 0), at(a, 1, 0), at(a, 1, thick), at(b, 1, thick)], lip)
    for x, way in ((xs[0], -1), (xs[-1], 1)):
        for t, q in zip(ts, ts[1:]):
            toward(m, [at(x, t, 0), at(x, q, 0), at(x, q, thick), at(x, t, thick)], lip, (way, 0, 0))


@sized(50, 20)
def china_terminal(m):
    """A glass hall under one long white roof whose ends rise like wings, and a
    slim tower with the name of the harbour."""
    w, d = 40.0, 12.0
    x0 = -3.4
    m.slab(rect(0, 0, 49.6, 19.6), 0, 0.16, GRANITE, FLAGS)
    rise = lambda x: 7.4 + 4.6 * abs((x - x0) / 21.4) ** 2.2
    height = lambda x, t: rise(x) + 0.9 * (2 * t - 1) ** 2
    half = w / 2
    xs = [x0 - 21.4 + 42.8 * k / 22 for k in range(23)]
    shell(m, xs, -9.4, 9.4, height, METAL, SNOW, 0.4)
    m.core(x0, 0, w - 7.0, d - 5.0, 0.16, 5.2)
    m.far[-1] = ("wall", x0, 0, w, d, 0, 7.4)
    count = 20
    us = [-half + w * k / count for k in range(count + 1)]
    for s, f in ((-1, Frame((x0, -d / 2, 0), 0)), (1, Frame((x0, d / 2, 0), 180))):
        t = 0.5 + s * d / 2 / 18.8
        tops = [height(x0 + (u if s < 0 else -u), t) for u in us]
        bays(m, f, us, 0.16, tops, SNOW, rails=(3.2, 6.0))
    for s, f in ((-1, Frame((x0 - half, 0, 0), -90)), (1, Frame((x0 + half, 0, 0), 90))):
        us2 = [-d / 2 + d * k / 6 for k in range(7)]
        tops = [height(x0 + s * half, 0.5 + s * u / 18.8) for u in us2]
        bays(m, f, us2, 0.16, tops, SNOW, rails=(3.2, 6.0))
    # Upper floor inside, seen through the glass.
    m.box(x0, 0.6, 4.6, w - 1.0, d - 2.4, 0.3, SNOW)
    # Columns that fork under the eaves.
    for s in (-1, 1):
        for k in range(6):
            x = x0 - 17.5 + 7 * k
            m.cylinder(x, s * 7.6, 0.16, 4.6, 0.2, SNOW, 12)
            for a in (-1.7, 0, 1.7):
                m.tube([(x, s * 7.6, 4.5), (x + a, s * 8.0, height(x + a, 0.5 + s * 8.0 / 18.8) + 0.05)], 0.12, SNOW, 8)
    # The way in: a red portal with the name over it.
    f = Frame((x0, -d / 2, 0), 0)
    red = Finish("smooth", 0xB92D22)
    for u in (-4.6, 4.6):
        m.bar(f, u - 0.3, u + 0.3, 0.16, 4.5, 0.1, 1.9, red)
    m.bar(f, -4.9, 4.9, 4.5, 6.1, 0.1, 1.9, red)
    for k in range(4):
        glyph(m, f, -2.85 + 1.9 * k, 4.75, 1.1, GOLD, 1.9)
    for u in (-2.6, 0, 2.6):
        m.bar(f, u - 1.05, u + 1.05, 0.16, 2.9, 0.0, 0.14, INOX)
        m.pane(f, outline(u, 0.3, 1.8, 2.45), 0.16)
    # The tower.
    tx, ty, high = 21.6, 2.0, 27.0
    m.core(tx, ty, 3.0, 3.0, 0.16, high - 4.0)
    m.far[-1] = ("wall", tx, ty, 4.0, 4.0, 0, high)
    skin = Finish("granite", 0xE3E0D8)
    for i, f in enumerate(sides(tx, ty, 3.8, 3.8)):
        m.wall(f, -f.half, -0.75, 0.16, high - 4.0, skin)
        m.wall(f, 0.75, f.half, 0.16, high - 4.0, skin)
        if i % 2 == 0:
            m.bar(f, -0.75, 0.75, 0.16, high - 4.0, -0.25, 0.12, red)
            for k in range(5):
                glyph(m, f, 0, high - 7.0 - 2.3 * k, 1.05, GOLD, 0.12)
        else:
            for k in range(6):
                a = 0.6 + 3.6 * k
                m.glazing(f, -0.75, 0.75, a, a + 3.5, -0.12, 1, 2, SNOW)
        m.glazing(f, -f.half, f.half, high - 4.0, high - 1.0, -0.1, 3, 1, SNOW, 0.14, 0.1, rooms=1)
    m.slab(rect(tx, ty, 4.8, 4.8), high - 4.25, high - 4.0, SNOW, SNOW, SNOW)
    m.slab(rect(tx, ty, 3.4, 3.4), high - 4.0, high - 3.9, SNOW, SNOW)
    for k, (size, z) in enumerate(((5.4, high - 1.0), (4.0, high - 0.6), (2.6, high - 0.2))):
        m.slab(rect(tx, ty, size, size), z, z + 0.4, SNOW, METAL, SNOW)
    m.cylinder(tx, ty, high + 0.2, high + 4.6, 0.09, INOX, 8, tip=0.04)
    for k, x in enumerate((-21.0, -17.4, 12.6)):
        m.planter(x, -8.6, 0.16, 2.6, 1.1, 0.5, GRANITE)
    for x, turn in ((-13.2, 0), (7.0, 0)):
        bench(m, x, -8.7, turn, 0.16)
    for x, y, turn in ((-1.0, -8.2, 200), (-6.6, -7.8, 30), (9.4, -7.6, 170), (-12.0, 8.4, 0)):
        m.mark("person stand", x, y, 0.16, turn)


@sized(50, 20)
def japan_terminal(m):
    """Five steep roofs of dark metal in a row over timber and glass."""
    m.slab(rect(0, 0, 49.6, 19.6), 0, 0.16, GRANITE, FLAGS)
    dark, timber = Finish("seam", 0x3C444A), Finish("wood", 0xB98B5A)
    w, d, wall, rise = 8.8, 13.0, 4.4, 4.6
    m.core(0, 0, 5 * w - 1.2, d - 5.0, 0.16, 4.2)
    m.far[-1] = ("wall", 0, 0, 5 * w, d, 0, wall)
    for k in range(5):
        x = (k - 2) * w
        for s in (-1, 1):
            f = Frame((x, s * d / 2, 0), 0 if s < 0 else 180)
            a = w / 2 - 0.25
            us = [-a + 2 * a * j / 6 for j in range(7)]
            tops = [wall + rise * (1 - abs(u) / (w / 2)) - 0.15 for u in us]
            bays(m, f, us, 0.16, tops, timber, 0.06, (2.9, wall))
            for u in (-w / 2, w / 2):
                m.bar(f, u - 0.25, u + 0.25, 0.16, wall, -0.3, 0.25, timber, under=False, back=True)
            if s > 0 or k != 2:
                lattice(m, f, -a, a, wall + 0.1, wall + 0.75, timber, 0.12, 0.3)
        run = d / 2 + 2.0
        for s in (-1, 1):
            low, top = Vector((x + s * w / 2, 0, wall)), Vector((x, 0, wall + rise))
            for up, finish, way in ((0.22, dark, (s, 0, 1)), (0, timber, (-s, 0, -1))):
                q = [low + Vector((0, -run, up)), low + Vector((0, run, up)), top + Vector((0, run, up)), top + Vector((0, -run, up))]
                toward(m, q, finish, way)
            for e in (-1, 1):
                q = [p + Vector((0, e * run, u)) for p, u in ((low, 0), (top, 0), (top, 0.22), (low, 0.22))]
                toward(m, q, dark, (0, e, 0))
        m.far.append(("roof", x, 0, w * 0.55, 2 * run, wall, wall + rise * 0.85))
    for s in (-1, 1):
        # Walls of cedar boards at both ends.
        f = Frame((s * 2.5 * w, 0, 0), 90 * s)
        m.wall(f, -d / 2, d / 2, 0.16, wall, Finish("wood", 0x6E4A32))
        q = [(s * 2.5 * w, e * run, z) for e, z in ((-1, wall), (1, wall), (1, wall + 0.22), (-1, wall + 0.22))]
        toward(m, q, dark, (s, 0, 0))
    f = Frame((0, -d / 2, 0), 0)
    for u in (-2.9, 2.9):
        m.bar(f, u - 0.14, u + 0.14, 0.16, 3.3, 0.1, 2.3, timber)
    m.bar(f, -3.2, 3.2, 3.3, 3.5, 0.1, 2.5, dark)
    # Short curtains at the door, as on an inn.
    for k in range(5):
        m.cloth(f, -2.5 + k * 1.0, -1.56 + k * 1.0, 2.35, 3.25, NAVY, "hung", 2.0, step=0.3)
    sign(m, f.moved(n=0.4), 0, 4.65, 4.2, 1.0, SNOW, BLACK, 0.14)
    m.planter(-9, -8.7, 0.16, 5.0, 1.1, 0.45, GRANITE)
    m.planter(9, -8.7, 0.16, 5.0, 1.1, 0.45, GRANITE)
    for x, y, turn in ((-1.6, -9.0, 180), (4.4, -8.6, 210), (-15.0, -8.8, 150), (13.0, 8.8, 0)):
        m.mark("person stand", x, y, 0.16, turn)
    m.mark("tree 6 2", -22.8, -8.0, 0.16)
    m.mark("tree 6 2", 22.8, -8.0, 0.16)


@sized(50, 20)
def korea_terminal(m):
    """A vault of white ribs over blue glass that swells like a wave."""
    m.slab(rect(0, 0, 49.6, 19.6), 0, 0.16, GRANITE, FLAGS)
    high = lambda x: 7.0 + 6.0 * math.exp(-((x - 7.0) / 11.0) ** 2) + 1.4 * math.exp(-((x + 17) / 6.0) ** 2)
    deep = lambda x: 6.2 + 2.0 * math.exp(-((x - 7.0) / 13.0) ** 2)
    xs = [-23 + 46 * k / 23 for k in range(24)]
    steps = 14
    def rib(x, grow=0.0):
        out = []
        for j in range(steps + 1):
            a = math.pi * j / steps
            c, s = math.cos(a), math.sin(a)
            out.append(Vector((x, -(deep(x) + grow) * math.copysign(abs(c) ** 0.75, c), 0.16 + (high(x) + grow) * s ** 0.8)))
        return out
    ribs = [rib(x) for x in xs]
    for i, (a, b) in enumerate(zip(ribs, ribs[1:])):
        room = m.random.randrange(16) if i % 3 == 0 else room
        for j in range(steps):
            q = [a[j], b[j], b[j + 1], a[j + 1]]
            way = (0, -math.cos(math.pi * (j + 0.5) / steps), math.sin(math.pi * (j + 0.5) / steps) + 0.05)
            if 4 <= j < 10:
                toward(m, q, METAL, way)
                continue
            k = i % 3
            uv = [(k / 3, j / steps), ((k + 1) / 3, j / steps), ((k + 1) / 3, (j + 1) / steps), (k / 3, (j + 1) / steps)]
            pick = (room * 16 + m.random.randrange(16)) / 255
            m.face(q, Finish(GLASS), uv, (pick, 0.375, 0.6))
    for i, x in enumerate(xs):
        if i % 2 == 0 or i == len(xs) - 1:
            m.tube(rib(x, 0.12), 0.16, SNOW, 6)
    for x, s in ((xs[0], -1), (xs[-1], 1)):
        ring = rib(x)
        f = Frame((x, 0, 0), 90 * s)
        shape = [((p.y if s > 0 else -p.y), p.z) for p in ring]
        shape = shape if s > 0 else shape[::-1]
        m.pane(f, shape, 0)
        for u in (-4, -2, 0, 2, 4):
            top = 0.16 + high(x) * (1 - (abs(u) / deep(x)) ** 2) ** 0.45
            m.bar(f, u - 0.07, u + 0.07, 0.16, top, 0.0, 0.1, SNOW, under=False)
        m.bar(f, -deep(x) + 0.4, deep(x) - 0.4, 3.1, 3.25, 0, 0.1, SNOW)
    for v in (1, 2, 3):
        for s in (-1, 1):
            m.tube([(p.x, s * p.y * 1.004, p.z) for p in (r[v] for r in ribs)], 0.06, SNOW, 5)
    m.core(0, 0, 40, 7.0, 0.16, 4.4)
    m.far[-1] = ("wall", 0, 0, 46, 13, 0, 6.0)
    m.far.append(("roof", 7, 0, 20, 10, 6.0, 12.0))
    f = Frame((7.0, -7.9, 0), 0)
    blue = Finish("smooth", 0x2C5E9E)
    m.bar(f, -5.0, 5.0, 3.7, 5.0, -1.4, 1.3, blue, back=True)
    for k in range(4):
        glyph(m, f, -2.55 + 1.7 * k, 3.9, 0.9, SNOW, 1.3)
    for u in (-4.4, -1.5, 1.5, 4.4):
        m.bar(f, u - 0.12, u + 0.12, 0.16, 3.7, 0.6, 0.84, SNOW, back=True)
    for u in (-2.95, 0, 2.95):
        m.bar(f, u - 1.2, u + 1.2, 0.16, 3.0, -0.4, -0.2, INOX)
        m.pane(f, outline(u, 0.3, 2.0, 2.5), -0.18)
    for x in (-19.0, -13.0, 21.0):
        m.planter(x, -8.9, 0.16, 3.4, 1.0, 0.45, GRANITE)
    for x, y, turn in ((3.0, -9.2, 190), (11.6, -9.0, 150), (-9.0, -9.0, 200), (-4.0, 8.9, 0)):
        m.mark("person stand", x, y, 0.16, turn)


@sized(50, 20)
def singapore_terminal(m):
    """A pier house of the 1930s in white plaster: three great arches between
    long arcades under clay roofs."""
    m.slab(rect(0, 0, 49.6, 19.6), 0, 0.16, GRANITE, FLAGS)
    white, cream, green = Finish("plaster", 0xF4F1E8), Finish("smooth", 0xF7F4EC), Finish("smooth", 0x3F7A6C)
    # The wings.
    ww, wd, wh = 15.0, 11.0, 5.4
    for s in (-1, 1):
        x = s * 15.4
        m.core(x, 0, ww - 1.4, wd - 1.4, 0.16, wh)
        for i, f in enumerate(sides(x, 0, ww, wd)):
            if (i == 3 and s > 0) or (i == 1 and s < 0):
                continue
            us = spread(5 if i % 2 == 0 else 3, f.half, 0.4)
            with m.facade(f, 0.16, wh, white) as g:
                for u in us:
                    g.window(u, 0.6, Window(1.9, 3.7, cols=3, rows=3, arch=0.95, frame=green, sill=cream, inset=0.3))
            for u in [us[0] - (us[1] - us[0]) / 2] + [u + (us[1] - us[0]) / 2 for u in us]:
                m.bar(f, u - 0.2, u + 0.2, 0.16, wh - 0.4, 0, 0.18, cream, under=False)
        m.cornice(rect(x, 0, ww, wd), wh - 0.4, cream, 0.35, 0.4)
        m.hip(x, 0, ww, wd, wh, 2.6, CLAY._replace(material="tiles", colour=0xB4573C), 0.7, cream)
    # The middle.
    mw, md, mh = 16.4, 14.0, 9.4
    m.core(0, 0, mw - 1.6, md - 1.6, 0.16, mh)
    for i, f in enumerate(sides(0, 0, mw, md)):
        with m.facade(f, 0.16, mh, white) as g:
            if i % 2 == 0:
                for u in (-4.9, 0, 4.9):
                    g.window(u, 0.2, Window(3.6, 7.0, cols=4, rows=4, arch=1.8, frame=green, sill=None, inset=0.5, bar=0.09))
            else:
                g.row((-5.6, 5.6), 6.4, Window(1.1, 1.8, frame=green, sill=cream))
        if i % 2 == 0:
            for u in (-7.6, -2.45, 2.45, 7.6):
                m.bar(f, u - 0.42, u + 0.42, 0.16, mh + 1.0, 0, 0.35, cream, under=False)
                m.bar(f, u - 0.28, u + 0.28, mh + 1.0, mh + 1.7, 0, 0.3, cream)
            for k, (a, b, c) in enumerate(((7.0, mh + 0.62, mh + 1.3), (4.6, mh + 1.3, mh + 2.1), (2.6, mh + 2.1, mh + 2.8))):
                m.bar(f, -a, a, b, c, -0.6, 0.12 - 0.02 * k, white, back=True)
            star = [(0.62 * r * math.sin(math.pi * k / 5), mh + 1.75 + 0.62 * r * math.cos(math.pi * k / 5)) for k in range(10) for r in ((1, 0.42)[k % 2],)]
            m.face([f.at(u, v, 0.16) for u, v in star[::-1]], GOLD)
            sign(m, f, 0, 7.62, 4.4, 0.9, green, GOLD, 0.1)
    m.cornice(rect(0, 0, mw, md), mh, cream, 0.5, 0.6)
    m.gable(0, 0, mw - 1.4, md - 1.6, mh + 0.4, 2.4, Finish("tiles", 0xB4573C), white, along="y", over=0.2, verge=0.0, trim=cream)
    m.cylinder(0, 0, mh + 2.6, mh + 9.0, 0.07, SNOW, 8)
    m.cloth(Frame((0, 0, 0), 0), 0.1, 2.3, mh + 7.4, mh + 8.8, RED, "flag", step=0.3)
    f = Frame((0, -md / 2, 0), 0)
    m.bar(f, -7.6, 7.6, 3.6, 3.8, 0.36, 2.2, cream)
    for u in (-7.2, -2.45, 2.45, 7.2):
        m.tube([f.at(u, 3.8, 2.0), f.at(u, 5.6, 0.36)], 0.04, DARK, 5)
    for x in (-21, -15, 15, 21):
        m.plant("areca_pot", x, -7.6, 0.16)
    for x, y, turn in ((-3.2, -8.8, 190), (1.8, -9.0, 150), (12.0, -7.6, 200), (-9.8, 8.6, 0)):
        m.mark("person stand", x, y, 0.16, turn)


DESIGNS = [
    china_terminal,
    japan_terminal,
    korea_terminal,
    singapore_terminal,
    harbour_edge,
    harbour_berth,
    harbour_deck,
    harbour_yard,
    harbour_track,
    harbour_steps,
    harbour_gate,
    harbour_drive,
    harbour_loop,
    harbour_fork,
    harbour_lane,
    harbour_pass,
    harbour_bays,
    harbour_return,
    harbour_return_long,
    harbour_end,
    harbour_route,
    harbour_lawn,
    harbour_rail,
    harbour_fence,
    harbour_tree,
    harbour_mole,
    lighthouse,
    harbour_jetty,
    harbour_crane,
    harbour_stack,
    harbour_shed,
    harbour_mast,
    harbour_stacker,
    harbour_truck,
]
