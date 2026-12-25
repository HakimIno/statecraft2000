"""The harbour where a town begins: a quay in pieces that the client lines up
along the shore, a passenger terminal for each country, a lighthouse, sheds,
cranes and what works between them. Its ships are in `ships.py`.

The quay and what stands on it is level at zero, and the quay goes down to
`FOOT`. The front of a quay and a crane looks out to sea. The front of a
terminal looks at the town. A design here may be larger than a lot: `sized` says
how large, and it lies evenly about zero."""
from details import *
from grounds import bench, bin_
from weather import *

FOOT = -7.0
GRANITE = Finish("granite", 0xAFABA1)
SLABS = Finish("concrete", 0xB3AFA5)
# The ground for people: squares of pale slabs in two tones between darker bands,
# and boards along the water, grey from the sun.
FLAGS = Finish("plaza", 0xBEB7A9)
COOL = Finish("plaza", 0xAFADA6)
BAND = Finish("plaza", 0x7C7A74)
BOARDS = Finish("driftwood", 0xAD9066)
SETTS = Finish("setts", 0x918E85)
RUBBER = Finish("smooth", 0x22262A)
SAFETY = Finish("rusted", 0xD9A62F)
SHIP_RED = Finish("smooth", 0x9E3428)
SNOW = Finish("smooth", 0xE6E3DA)
NAVY = Finish("smooth", 0x24405E)
ORANGE = Finish("smooth", 0xD0693A)
TEAK = Finish("wood", 0x9C8262)
METAL = Finish("seam", 0xBFC9CC)
# Lines of ships have few colours, and the sun takes some of each.
CONTAINERS = [
    Finish("container", c)
    for c in (0x98402F, 0xA5533A, 0x34607F, 0x2D4E70, 0x4A7561, 0xB46F38, 0xC2C0B5, 0x7596A6, 0x74433B, 0xAC9048, 0x525C62, 0x86543C, 0xA3A7A3, 0x3E6A5C)
]
# The paint of a crane, of machines, and of what is galvanised.
PAINT = Finish("girder", 0xBF4636)
MACHINE = Finish("girder", 0xD39A2C)
ZINC_STEEL = Finish("girder", 0x9EA7AA)
CARGO = Finish("yard", 0xA39F95)


def sized(w, d):
    """How large a design may be, in metres along the shore and across it."""

    def note(design):
        design.size = (w, d)
        return design

    return note


def lamp(m, x, y, z=0.0, high=4.6):
    """The lamp of this harbour. It leans toward the middle of what it stands on."""
    lantern_post(m, x, y, z, high, 180 if y < 0 else 0)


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
    quay_wall(m, rect(0, 0, 16, 8), low, top)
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


def bollard(m, x, y, paint=OLD_IRON):
    """What ships tie up to: an iron post with a horn to each side, on a plate that is
    bolted down."""
    m.cylinder(x, y, 0, 0.05, 0.47, OLD_IRON, 14)
    m.lathe(x, y, [(0.33, 0.05), (0.33, 0.09), (0.23, 0.18), (0.20, 0.32), (0.21, 0.46), (0.30, 0.55), (0.34, 0.63), (0.32, 0.72), (0.20, 0.79), (0, 0.82)], paint, 16)
    m.tube([(x - 0.44, y, 0.53), (x - 0.30, y, 0.50), (x + 0.30, y, 0.50), (x + 0.44, y, 0.53)], 0.065, paint, 8)
    for k in range(6):
        t = math.pi * k / 3
        m.cylinder(x + 0.40 * math.cos(t), y + 0.40 * math.sin(t), 0.05, 0.10, 0.042, OLD_IRON, 6)


def moored(m, x, y):
    """A rope from a ship, round a bollard and over the edge."""
    turns = [(x + (0.25 + 0.012 * k) * math.cos(0.7 * k), y + (0.25 + 0.012 * k) * math.sin(0.7 * k), 0.24 + 0.011 * k) for k in range(27)]
    m.tube(turns, 0.034, HEMP, 5)


def ladder(m, x, y=-3.75):
    """Iron rungs down to the water, with two rails to hold on to."""
    for s in (-0.24, 0.24):
        hoop = [(x + s, y + 0.22 - 0.34 * math.cos(t), 0.48 + 0.34 * math.sin(t)) for t in (math.pi * k / 8 for k in range(9))]
        m.tube([(x + s, y - 0.12, -4.2), *hoop, (x + s, y + 0.56, 0)], 0.03, OLD_YELLOW, 7)
        for z in (-3.0, -1.6, -0.35):
            m.tube([(x + s, y - 0.12, z), (x + s, y + 0.10, z)], 0.022, OLD_IRON, 5)
    for k in range(13):
        m.tube([(x - 0.24, y - 0.12, -4.0 + 0.32 * k), (x + 0.24, y - 0.12, -4.0 + 0.32 * k)], 0.02, OLD_YELLOW, 5)


def edge(m, ships=False):
    """Where ships lie: a wall of great blocks that the tide has marked, and a kerb of
    granite that ropes and hulls have worn. Large `ships` lie against fenders of rubber,
    and boats against timbers and old tyres."""
    m.stain = tide
    quay_wall(m, rect(0, 0.2, 16, 7.6), FOOT, -0.55)
    m.slab(rect(0, 0.65, 16, 6.7), -0.56, -0.004, CASTING)
    m.far.append(("roof", 0, 0, 16, 8, FOOT, 0))
    # Stones of 2 m. Each has sunk or turned a little, and corners are gone.
    for k in range(8):
        x, stone_ = -7 + 2 * k, tone(m, GRANITE, 0.13, 0.03)
        y0, high = -4 + 0.03 * m.random.random(), 0.05 + 0.03 * m.random.random()
        a, b = x - 0.992, x + 0.992
        front = [(y0 + 0.02, -0.6), (y0, -0.55), (y0, high - 0.09), (y0 + 0.035, high - 0.03), (y0 + 0.11, high), (-2.72, high - 0.012), (-2.70, -0.01)]
        for (p, z), (q, w) in zip(front, front[1:]):
            toward(m, [(a, p, z), (b, p, z), (b, q, w), (a, q, w)], stone_, (0, z - w, q - p + 1e-6) if abs(q - p) > 0.05 else (0, -1 if q < -3 else 1, 0.3))
        for e, way in ((a, -1), (b, 1)):
            toward(m, [(e, p, z) for p, z in front], stone_, (way, 0, 0))
        if k in (0, 3, 6):
            # A ring for boats, let into the stone.
            m.tube([(x + 0.14 * math.cos(t), -3.975, -0.32 + 0.14 * math.sin(t)) for t in (math.tau * j / 12 for j in range(13))], 0.022, OLD_IRON, 5)
    for x in (-3, 3):
        bollard(m, x, -3.30, tone(m, OLD_YELLOW if ships else OLD_IRON, 0.15))
        if ships:
            # Rubber behind a frame of steel, whose pads hulls have scraped, on chains.
            for z in (-1.25, -2.85):
                m.tube([(x * 1.9, -3.6, z), (x * 1.9, -3.82, z)], 0.42, RUBBER, 14)
            m.box(x * 1.9, -3.91, -3.7, 1.55, 0.14, 3.2, tone(m, OLD_BLUE, 0.15))
            for a in (-0.38, 0.38):
                for k in range(3):
                    m.box(x * 1.9 + a, -3.985, -3.60 + 1.03 * k, 0.70, 0.02, 0.96, tone(m, Finish("asphalt", 0x4A4C4C), 0.2))
            for a in (-0.62, 0.62):
                chain(m, [(x * 1.9 + a, -3.90, -0.52), (x * 1.9 + a * 1.3, -3.70, -0.16)], 0.07)
        else:
            for a in (-0.55, 0.55):
                # Timbers that are bolted to the wall and split from the sun.
                z = -0.22 - 0.08 * m.random.random()
                m.box(x * 1.9 + a, -3.86, -4.6, 0.27, 0.24, 4.6 + z, tone(m, DARK_PLANK, 0.2))
                for v in (-0.7, -2.0, -3.3):
                    m.box(x * 1.9 + a, -3.985, v, 0.29, 0.02, 0.10, OLD_IRON)
                    m.tube([(x * 1.9 + a, -3.97, v + 0.05), (x * 1.9 + a, -4.0, v + 0.05)], 0.034, OLD_IRON, 6)
    if not ships:
        for x in (-7.35, -2.7, 1.9, 7.35):
            tyre(m, x, -3.86, -0.95 - 0.12 * m.random.random(), 0.40, (0, 1, 0), 0.22)
            chain(m, [(x, -3.88, -0.55), (x, -3.95, -0.10)], 0.055)
    ladder(m, 0)


@sized(16, 8)
def harbour_edge(m):
    """The edge before the terminal, where people walk along the water."""
    edge(m)
    laid(m, -8, 8, -2.7, 1.1, BOARDS, across=False)
    m.box(0, 1.2, 0, 16, 0.2, 0.012, GRANITE)
    laid(m, -8, 8, 1.1, 4, FLAGS)
    # A tree in a grating between two lamps.
    m.box(7.1, 2.9, 0, 1.7, 1.7, 0.015, OLD_IRON)
    m.cylinder(7.1, 2.9, 0.015, 0.03, 0.42, Finish("gravel", 0x6E5A44), 14)
    m.mark("tree 5.6 1.9", 7.1, 2.9, 0.02)
    lantern_post(m, 0, 2.2, 0, 4.9)
    for s_ in (-1, 1):
        bench(m, s_ * 4.6, 2.4, 0, 0, 2.0)
    bin_(m, 2.6, 2.5, OLD_GREEN, 0)
    # A ring to throw to whoever falls in.
    m.post(-1.9, -2.0, 0, 1.55, 0.08, OLD_WHITE)
    m.box(-1.9, -2.06, 0.75, 0.75, 0.05, 0.8, Finish("limewash", 0x8E3B2E))
    ring(m, -1.9, -2.15, 1.15, 0.29)
    m.mark("person stand", 5.4, -1.2, 0, 10)


@sized(16, 8)
def harbour_wharf(m):
    """The edge where boats land their catch: setts with a gutter, and the rails of a
    cart."""
    edge(m)
    laid(m, -8, 8, -2.7, 4, SETTS)
    m.box(0, 1.55, 0, 16, 0.34, 0.012, tone(m, GRANITE, 0.05))
    for k in range(16):
        m.box(-7.5 + k, 1.55, 0.012, 0.86, 0.10, 0.006, OLD_IRON)
    for y in (-0.55, 0.45):
        m.box(0, y, 0, 16, 0.07, 0.022, OLD_IRON)
        m.box(0, y + (0.08 if y < 0 else -0.08), 0, 16, 0.05, 0.008, Finish("asphalt", 0x3A3936))
    moored(m, 3, -3.30)
    coil(m, -3.9, -2.2, 0.0, 0.36, 4, 0.032, HEMP)


def bumps(m, x0, x1, y):
    """A strip of yellow tiles that feet can feel, before an edge."""
    m.box((x0 + x1) / 2, y, 0, x1 - x0, 0.3, 0.014, Finish("limewash", 0xB99140))


def crane_rail(m, y):
    """A rail for the cranes, sunk into the ground."""
    m.box(0, y, 0, 16, 0.42, 0.012, Finish("asphalt", 0x4C4B48))
    m.box(0, y, 0.012, 16, 0.13, 0.02, OLD_IRON)
    m.box(0, y, 0.03, 16, 0.075, 0.032, STEEL)


@sized(16, 8)
def harbour_berth(m):
    """The edge before the cranes: bare concrete, and the first of their rails."""
    edge(m, ships=True)
    flat(m, -8, 8, -2.7, 4, CARGO)
    m.box(0, -2.75, 0, 16, 0.14, 0.012, LINE)
    crane_rail(m, -1.0)
    m.box(0, 0.6, 0, 16, 0.14, 0.012, LINE)
    for k in range(10):
        # Slanted stripes where nobody should stand.
        x = -7.4 + 1.6 * k
        m.face([(x, -2.55, 0.013), (x + 0.24, -2.55, 0.013), (x + 0.9, -1.35, 0.013), (x + 0.66, -1.35, 0.013)], LINE)
    # Water and power for ships, under two lids.
    for x in (-1.0, 0.2):
        m.box(x, 1.9, 0, 0.9, 0.7, 0.03, Finish("girder", 0x6F777A))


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
            m.box(x, y, 0, 1.2, 0.12, 0.012, MARKING)
            m.box(x, y * 0.86, 0, 0.12, 0.84, 0.012, MARKING)
    # A drain with its grating.
    m.box(-3.2, 0, 0, 0.34, 7.8, 0.014, Finish("rusted", 0x5C6163))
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
    m.box(0, 1.7, 0, 16, 0.14, 0.013, LINE)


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


TAR = Finish("asphalt", 0x7B7D7F)
# Half of the tar of the street that comes in, and of the street with its sides.
LANE, STREET = 3.9, 5.6


def ramp(m, half, beside):
    """The street comes up to the quay, `half` as wide as its tar, with a kerb and a
    pavement up to `beside` on both sides."""
    m.slab(rect(0, 0, 16, 8), FOOT, -1.5, SLABS)
    m.far.append(("roof", 0, 0, 16, 8, FOOT, -0.4))
    low = -1.4
    # At the foot it is as wide as the street.
    wide = lambda x: math.copysign(LANE if abs(x) == half else abs(x), x)
    slope = lambda x0, x1, up, finish: m.face([(wide(x0), -4, low + up), (wide(x1), -4, low + up), (x1, 4, up), (x0, 4, up)], finish)
    slope(-half, half, 0, TAR)
    for k in range(3):
        y = -2.9 + 2.7 * k
        at = lambda y: low * (4 - y) / 8 + 0.012
        m.face([(-0.07, y, at(y)), (0.07, y, at(y)), (0.07, y + 1.4, at(y + 1.4)), (-0.07, y + 1.4, at(y + 1.4))], MARKING)
    for s in (-1, 1):
        a, b = sorted((s * half, s * beside))
        slope(a, b, 0.12, FLAGS)
        kerb = [(s * LANE, -4, low), (s * half, 4, 0), (s * half, 4, 0.12), (s * LANE, -4, low + 0.12)]
        toward(m, kerb, GRANITE, (-s, 0, 0))


@sized(16, 8)
def harbour_gate(m):
    """The way in: the street comes up between pillars, under a light arch."""
    ramp(m, LANE, STREET)
    for s in (-1, 1):
        # A bed beside the slope, and a pillar with a lamp in it.
        m.slab(rect(s * 6.8, 0, 2.4, 8), -1.5, 0.45, GRANITE, Finish("leaves", 0x7C9A4E))
        for k in range(7):
            if k in (3, 4):
                continue
            kind = ("azalea", "boxwood")[k % 2]
            m.plant(kind, s * 6.8, -3.3 + 1.1 * k, 0.43, 0.65, 0.6, 50 * k, m.bloom(kind) if kind == "azalea" else None)
        m.slab(rect(s * 6.8, 0.6, 1.3, 1.3), 0.45, 5.3, GRANITE, GRANITE)
        m.slab(rect(s * 6.8, 0.6, 1.6, 1.6), 5.3, 5.5, SLABS, SLABS)
        m.lathe(s * 6.8, 0.6, [(0.16, 5.5), (0.16, 5.62), (0.24, 5.66)], OLD_IRON, 12)
        m.lathe(s * 6.8, 0.6, [(0.20, 5.66), (0.28, 6.10), (0.0, 6.12)], Finish("lamp", 0xFFE1B0), 8, False)
        m.lathe(s * 6.8, 0.6, [(0.36, 6.10), (0.10, 6.34), (0.05, 6.46), (0, 6.48)], OLD_IRON, 8, False)
        m.far.append(("wall", s * 6.8, 0.6, 1.4, 1.4, -1.5, 5.5))
    # The arch: two tubes with rungs between them, and a ship's wheel.
    rise = lambda x, z: (x, 0.6, z + 1.5 * (1 - (x / 6.2) ** 2))
    xs = [-6.2 + 12.4 * k / 12 for k in range(13)]
    for z in (4.3, 5.0):
        m.tube([rise(x, z) for x in xs], 0.09, OLD_BLUE, 8)
    for x in xs[1:-1]:
        m.tube([rise(x, 4.3), rise(x, 5.0)], 0.045, OLD_BLUE, 6)
    turn = lambda r, k, n: (r * math.cos(2 * math.pi * k / n), 0.42, 6.15 + r * math.sin(2 * math.pi * k / n))
    m.tube([turn(0.62, k, 20) for k in range(21)], 0.075, SAFETY, 8)
    for k in range(8):
        m.tube([(0, 0.42, 6.15), turn(0.95, k, 8)], 0.045, SAFETY, 6)


@sized(16, 8)
def harbour_yard_gate(m):
    """The way in for lorries: a wider slope under a beam in warning colours."""
    ramp(m, 4.6, 6.0)
    for s in (-1, 1):
        m.slab(rect(s * 7.0, 0, 2.0, 8), -1.5, 0.3, SLABS, SLABS)
        # A crash barrier, and a gate of steel pales that stands open.
        for y in (-3.4, -1.1, 1.2, 3.5):
            m.post(s * 6.25, y, 0.3, 1.05, 0.12, STEEL)
        m.box(s * 6.16, 0, 0.72, 0.08, 7.8, 0.32, ZINC_STEEL)
        m.box(s * 6.9, 0.6, 0.3, 0.55, 0.55, 5.4, ZINC_STEEL)
        for k in range(6):
            m.box(s * 6.9, 0.6, 0.6 + 0.3 * k, 0.59, 0.59, 0.15, BLACK if k % 2 else SAFETY)
        lamp(m, s * 7.3, -2.8, 0.3, 5.6)
    beam(m, (-6.9, 0.6, 5.55), (6.9, 0.6, 5.55), 0.5, 0.7, Finish("girder", 0x3A5266))
    for k in range(12):
        # How high a lorry may be: a bar that hangs below the beam.
        x = -4.4 + 0.8 * k
        m.box(x, 0.3, 4.72, 0.8, 0.1, 0.22, BLACK if k % 2 else SAFETY)
    for x in (-4.6, 0.0, 4.6):
        m.tube([(x, 0.3, 4.9), (x, 0.3, 5.3)], 0.025, STEEL, 4)
    m.far.append(("wall", 0, 0.6, 14.4, 0.6, 5.1, 5.9))


@sized(16, 8)
def harbour_drive(m):
    """The street goes on over the quay, between two pavements."""
    pier(m, 0)
    flat(m, -LANE, LANE, -4, 4, TAR)
    for y in (-2, 2):
        m.box(0, y, 0, 0.14, 1.6, 0.012, MARKING)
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


@sized(32, 24)
def harbour_loop(m):
    """Where people get out before the terminal: a lane around a garden with an old
    anchor in it. The street comes in from the front, and the way to the car park
    leaves on the right, 4 m behind the middle. Whoever stops does so at the kerb of
    the terminal, and there is room to pass."""
    m.slab(rounded(0, 0, 29.4, 22.6, 8.5, 16), 0, 0.03, TAR, TAR)
    m.slab([(-LANE, -12), (LANE, -12), (LANE + 2.7, -10.6), (-LANE - 2.7, -10.6)], 0, 0.025, TAR, TAR)
    m.slab(ccw([(13, -0.6), (14.2, 4 - WIDE), (16, 4 - WIDE), (16, 4 + WIDE), (14.2, 4 + WIDE), (13, 8.6)]), 0, 0.028, TAR, TAR)
    m.slab(rect(0, 11.65, 26, 0.7), 0, 0.12, GRANITE, GRANITE)
    m.slab(rounded(0, 0, 20.6, 11.4, 5.0, 16), 0.02, 0.22, GRANITE, GRANITE)
    m.slab(rounded(0, 0, 20.0, 10.8, 4.7, 16), 0.2, 0.3, GRANITE, TURF)
    m.far.append(("roof", 0, 0, 20, 11, 0, 0.35))
    m.cylinder(0, 0, 0.3, 0.34, 3.6, GRANITE, 32, top=COOL)
    for k in range(28):
        # A ring of flowers about the anchor, and hedges behind it.
        a = 2 * math.pi * k / 28
        kind = ("tulips", "daisies")[k % 2]
        m.plant(kind, 4.1 * math.cos(a), 4.1 * math.sin(a), 0.29, 0.45, 0.4, 40 * k, m.bloom(kind))
    for s in (-1, 1):
        for y in (-3.2, 3.2):
            m.mark("tree 6.2 2.1", s * 7.2, y, 0.28)
            for k in range(3):
                m.plant("azalea", s * (4.9 + 0.8 * k), y * 1.38, 0.29, 0.6, 0.5, 60 * k, m.bloom("azalea"))
        for k in range(5):
            m.plant("boxwood", s * 9.1, -1.7 + 0.85 * k, 0.29, 0.75, 0.6, 70 * k)
        lamp(m, s * 5.6, 0, 0.3, 4.8)
        # Trees in round beds where the lane bends away.
        for y in (-10.9, 10.9):
            m.cylinder(s * 14.9, y, 0, 0.45, 1.1, GREY_STONE, 20, top=Finish("leaves", 0x7C9A4E))
            m.mark("tree 5.8 1.9", s * 14.9, y, 0.43)
        for a in (0.2, 0.5):
            m.mark("person stand", s * (2.2 + 9 * a), 11.65, 0.12, 90 * s + 60 * a)
    # The kerb where cars and buses stop: a yellow line.
    m.box(0, 11.05, 0.03, 15, 0.13, 0.012, LINE)
    anchor(m)


def anchor(m):
    """An old anchor on a plinth."""
    iron = Finish("smooth", 0x2E3A40)
    for size, low, high in ((2.9, 0.3, 0.75), (2.45, 0.75, 1.2), (2.0, 1.2, 2.7)):
        m.box(0, 0, low, size, size, high - low, Finish("granite", 0xC9C5BB))
    m.far.append(("wall", 0, 0, 2.3, 2.3, 0.3, 2.7))
    for f in sides(0, 0, 2.0, 2.0):
        m.bar(f, -0.7, 0.7, 1.6, 2.35, 0, 0.05, BRONZE)
    # The anchor leans a little, as if it had just been set down.
    at = lambda x, z, y=0.0: Vector((x + 0.06 * (z - 2.7), y, z))
    m.tube([at(0, 2.9), at(0, 4.6), at(0, 6.1), at(0, 7.4)], 0.2, iron, 12)
    for z, r in ((6.45, 0.27), (6.95, 0.27), (3.02, 0.30)):
        m.tube([at(0, z - 0.07), at(0, z + 0.07)], r, iron, 12)
    m.tube([at(0, 6.7, y) for y in (-1.35, -0.5, 0.5, 1.35)], 0.12, iron, 10)
    for s in (-1, 1):
        ball = [(max(0.001, 0.23 * math.sin(math.pi * k / 8)), -0.23 * math.cos(math.pi * k / 8)) for k in range(9)]
        m.lathe(at(0, 6.7).x, s * 1.42, [(r, 6.7 + z) for r, z in ball], iron, 12, True)
        turns = [math.radians(k * 6.5) for k in range(12)]
        arm = [at(s * 1.95 * math.sin(a), 4.75 - 1.85 * math.cos(a)) for a in turns]
        m.tube(arm, 0.2, iron, 12)
        # The palm: a broad shield with a point, thick enough to have an edge.
        tip, way = arm[-1], (arm[-1] - arm[-2]).normalized()
        out = Vector((way.z, 0, -way.x)) * s
        shield = [(0.95, 0.0), (0.45, 0.34), (-0.10, 0.52), (-0.62, 0.42), (-0.80, 0.0), (-0.62, -0.42), (-0.10, -0.52), (0.45, -0.34)]
        inner = [tip + way * u - out * 0.20 + Vector((0, v, 0)) for u, v in shield]
        outer = [q + out * 0.09 for q in inner]
        ridge = [tip + way * 0.80 - out * 0.05, tip - way * 0.65 + out * 0.10]
        n = len(shield)
        front = [q for q in inner]
        turned = (front[1] - front[0]).cross(front[2] - front[0]).dot(out) > 0
        put = lambda c: m.face(c[::-1] if turned else c, iron)
        put(front)
        for i in range(n):
            j = (i + 1) % n
            put([outer[i], outer[j], inner[j], inner[i]])
            near = lambda q: ridge[0] if q in (0, 1, 7) else ridge[1]
            back = [outer[j], outer[i], near(i)] + ([near(j)] if near(i) is not near(j) else [])
            put(back)
    ring = [at(0.42 * math.cos(math.tau * k / 20), 7.8 + 0.42 * math.sin(math.tau * k / 20)) for k in range(21)]
    m.tube(ring, 0.08, iron, 8)
    # A chain that falls from the ring and lies about the foot of the plinth.
    fall = [(0.75, 0.05, 7.72), (0.95, 0.18, 7.1), (1.02, 0.30, 6.0), (0.98, 0.42, 4.6), (0.92, 0.55, 3.3), (0.86, 0.66, 2.84)]
    lies = [(0.55, 0.78, 2.80), (0.05, 0.72, 2.80), (-0.45, 0.80, 2.80), (-0.80, 0.70, 2.82), (-1.10, 0.72, 2.45), (-1.14, 0.74, 1.6), (-1.18, 0.76, 1.30), (-1.45, 0.85, 1.05), (-1.62, 0.90, 0.62), (-1.90, 0.55, 0.42), (-2.1, 0.0, 0.42)]
    chain(m, fall + lies, 0.17, iron)
    m.far.append(("wall", 0, 0, 0.7, 0.7, 2.7, 8.2))


# The ways for cars over the quay. A lane is 6 m wide and lies along x in the
# middle of a piece 16 m deep, so that all pieces fit each other. Before a
# barrier it is wider.
WAY = 3.0
WIDE = 3.7
KERB = 0.3
WALK = 0.13
TURF = Finish("grass", 0x66803F)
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
        m.box(x, y, z - 0.012, 1.6, 0.13, 0.012, MARKING)


# Tar that was laid later than the rest is darker, and what seals its edges is black.
FRESH, SEALED = Finish("asphalt", 0x5E6062), Finish("asphalt", 0x343436)
BLUE_BAY = Finish("lines", 0x4B7099)


def ground(m, x0, x1, y0, y1, z, marks=(), cell=0.25, rows=0.5):
    """Tar with what cars leave on it. Each of the `marks` darkens a place: `(x, y, rx,
    ry, share)`. It is laid in small squares, so every corner can take its own tone."""
    nx, ny = max(1, round((x1 - x0) / cell)), max(1, round((y1 - y0) / rows))
    points = [(x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * j / ny, z) for j in range(ny + 1) for i in range(nx + 1)]
    faces = [(j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i) for j in range(ny) for i in range(nx)]

    def stain(point, material, colour):
        if material not in ("asphalt", "lines") or point.z > z + 0.03:
            return colour
        left = 1.0
        for x, y, rx, ry, share in marks:
            off = ((point.x - x) / rx) ** 2 + ((point.y - y) / ry) ** 2
            if off < 6:
                left *= 1 - share * math.exp(-off)
        return tuple(c * left for c in colour)

    m.stain = stain
    m.mesh(points, faces, TAR)


def bay_marks(m, x, y, way):
    """Where cars stand: drops of oil under the engine, and paler dust where nothing
    drives. `way` tells on which side the nose is."""
    turn = m.random.random
    out = []
    if turn() < 0.8:
        out.append((x + 0.5 * (turn() - 0.5), y + way * (0.6 + 0.7 * turn()), 0.30 + 0.25 * turn(), 0.40 + 0.3 * turn(), 0.30 + 0.28 * turn()))
    if turn() < 0.45:
        out.append((x + 0.8 * (turn() - 0.5), y - way * (0.4 + 0.9 * turn()), 0.26, 0.42, 0.18 + 0.15 * turn()))
    # Tyres rub off where they turn in.
    for s in (-1, 1):
        out.append((x + s * 0.74, y - way * 1.4, 0.20, 1.7, 0.10 + 0.08 * turn()))
    return out


def stroke(m, path, width, z, finish):
    """A painted line of this width along a path on the ground."""
    points = []
    for i, p in enumerate(path):
        a, b = path[max(i - 1, 0)], path[min(i + 1, len(path) - 1)]
        long = math.dist(a, b)
        nx, ny = -(b[1] - a[1]) / long * width / 2, (b[0] - a[0]) / long * width / 2
        points += [(p[0] - nx, p[1] - ny, z), (p[0] + nx, p[1] + ny, z)]
    m.mesh(points, [(2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1) for k in range(len(path) - 1)], finish)


def paint(m, points, z, finish=MARKING):
    m.face([(x, y, z) for x, y in ccw(points)], finish)


def arrow(m, x, y, way, z):
    """Which way a lane runs."""
    at = lambda u, v: (x + way * u, y + way * v)
    paint(m, [at(-1.1, -0.075), at(0.35, -0.075), at(0.35, 0.075), at(-1.1, 0.075)], z)
    paint(m, [at(0.32, -0.30), at(1.15, 0), at(0.32, 0.30)], z)


def mended(m, x, y, w, d, z):
    """A trench that was dug and filled again, with tar along its edges."""
    m.face([(x - w / 2, y - d / 2, z), (x + w / 2, y - d / 2, z), (x + w / 2, y + d / 2, z), (x - w / 2, y + d / 2, z)], tone(m, FRESH, 0.08))
    ring = [(x - w / 2, y - d / 2), (x + w / 2, y - d / 2), (x + w / 2, y + d / 2), (x - w / 2, y + d / 2)]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mid = ((a[0] + b[0]) / 2 + 0.03 * (m.random.random() - 0.5), (a[1] + b[1]) / 2 + 0.03 * (m.random.random() - 0.5))
        stroke(m, [a, mid, b], 0.07, z + 0.008, SEALED)


def drain(m, x, y, z, turn=False):
    """A grate of cast iron in its frame."""
    w, d = (0.34, 0.62) if turn else (0.62, 0.34)
    m.box(x, y, z - 0.01, w + 0.08, d + 0.08, 0.013, Finish("cast", 0x6E6C68))
    m.face([(x - w / 2, y - d / 2, z + 0.005), (x + w / 2, y - d / 2, z + 0.005), (x + w / 2, y + d / 2, z + 0.005), (x - w / 2, y + d / 2, z + 0.005)], BLACK)
    for k in range(7):
        t = (k + 0.5) / 7 - 0.5
        m.box(x + (0 if turn else w * t), y + (d * t if turn else 0), z, d * 1.0 if turn else 0.032, 0.032 if turn else d, 0.010, OLD_IRON)


def manhole(m, x, y, z):
    m.cylinder(x, y, z - 0.01, z + 0.008, 0.40, Finish("cast", 0x8A8781), 20)
    m.cylinder(x, y, z, z + 0.016, 0.33, OLD_IRON, 20)
    for k in range(5):
        m.box(x, y - 0.22 + 0.11 * k, z + 0.012, 0.50 - 0.09 * abs(k - 2), 0.03, 0.008, Finish("cast", 0x55534F))


def stopper(m, x, y, z):
    """Two blocks of rubber that stop the front wheels."""
    for s in (-1, 1):
        a = x + s * 0.52
        w, d = 0.56, 0.15
        low = [(a - w / 2, y - d / 2, z), (a + w / 2, y - d / 2, z), (a + w / 2, y + d / 2, z), (a - w / 2, y + d / 2, z)]
        top = [(a - w / 2 + 0.03, y - d / 4, z + 0.105), (a + w / 2 - 0.03, y - d / 4, z + 0.105), (a + w / 2 - 0.03, y + d / 4, z + 0.105), (a - w / 2 + 0.03, y + d / 4, z + 0.105)]
        m.mesh([*low, *top], [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)], tone(m, Finish("asphalt", 0x4A4A4C), 0.1))
        for k in (-1, 0, 1):
            m.box(a + 0.17 * k, y, z + 0.02, 0.055, 0.115, 0.089, SAFETY)


def wheels(x0, x1, y=0.0, share=0.10):
    """Where the wheels of two lanes along x run."""
    count = max(1, round((x1 - x0) / 3))
    return [(x0 + (x1 - x0) * (k + 0.5) / count, y + q, 2.4, 0.32, share) for k in range(count) for q in (-2.35, -0.85, 0.85, 2.35)]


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
    ground(m, -4, 4, -WIDE, WIDE, 0.03, wheels(-4, 4), 0.5)
    drain(m, -2.9, WIDE - 0.25, 0.03)
    m.far.append(("roof", 0, 0, 8, 16, 0, 0.06))
    for s in (-1, 1):
        walks(m, lambda off: [(-4, s * (WIDE + off)), (4, s * (WIDE + off))], -4, 4)
        for x0, x1 in ((-4, -1.5), (1.5, 4)):
            verge(m, x0, x1, s, 5.6)
        dashes(m, [s * 2.9])
        # Where people wait, feet feel it.
        m.box(0, s * (WIDE + 0.75), WALK, 2.8, 0.45, 0.014, Finish("limewash", 0xB99140))
    for k in range(7):
        m.box(0, -3 + k, 0.03, 2.8, 0.5, 0.012, MARKING)
    m.mark("person stand", 0.5, 5.0, WALK, 160)
    # The sign of the car park, to be read from both sides.
    m.post(-3.3, 5.3, 0.1, 3.3, 0.09, STEEL)
    for way in (-90, 90):
        f = Frame((-3.3, 5.3, 0), way)
        m.bar(f, -0.5, 0.5, 2.3, 3.3, 0.04, 0.09, Finish("smooth", 0x2A62AE), back=True)
        for u0, u1, v0, v1 in ((-0.22, -0.08, 2.45, 3.15), (-0.08, 0.2, 3.02, 3.15), (-0.08, 0.2, 2.74, 2.87), (0.1, 0.24, 2.8, 3.1)):
            m.bar(f, u0, u1, v0, v1, 0.09, 0.11, WHITE)


@sized(8, 16)
def harbour_pass(m):
    """The way in and out: a hut on an island between two barriers."""
    wide = 4.4
    m.slab(rect(0, 0, 8, 16), 0, 0.015, FLAGS, FLAGS)
    path = lambda s: lambda off: [(-4, s * (WAY + off)), (-2.3, s * (wide + off)), (2.3, s * (wide + off)), (4, s * (WIDE + off))]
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
    m.slab(rounded(0, 0, 4.7, 1.5, 0.7), 0.02, 0.17, SAFETY, GRANITE)
    hut = rect(0, 0, 2.0, 1.2)
    for f in edges(hut):
        with m.facade(f, 0.17, 2.5, Finish("smooth", 0xE9E6DC)) as wall:
            wall.window(0, 1.05, Window(1.5 if f.half > 0.8 else 0.85, 1.0, cols=2 if f.half > 0.8 else 1, frame=DARK, sill=None, inset=0.05))
    m.slab(offset(hut, 0.3), 2.5, 2.66, NAVY, TIN)
    for s in (-1, 1):
        # The post of a barrier. Its arm moves, so it comes with the traffic.
        m.box(-1.75 * s, s * 0.42, 0.17, 0.32, 0.36, 1.0, RED)
        dashes(m, [3.15 * s], 0.0)


@sized(16, 16)
def harbour_bays(m):
    """Bays on both sides of a lane that runs on, each row with a tree at one end.
    Who stands in them is for the client to say."""
    first = {1: -8, -1: -4.5}
    marks = [mark for s in (1, -1) for k in range(5) for mark in bay_marks(m, first[s] + (k + 0.5) * BAY, s * 5.1, s)]
    # The lane is darker where wheels run.
    marks += [(x, y, 2.6, 0.30, 0.09) for y in (-2.35, -0.85, 0.85, 2.35) for x in (-7, -3, 1, 5)]
    ground(m, -8, 8, -7.4, 7.4, 0.03, marks)
    m.slab(rect(0, 0, 16, 16), 0, 0.02, TAR, TAR)
    m.far.append(("roof", 0, 0, 16, 16, 0, 0.06))
    mended(m, 1.7, -0.6, 1.1, 5.2, 0.038)
    dashes(m, [-6, -2.6, 5.2])
    arrow(m, -4.0, -1.55, 1, 0.042)
    arrow(m, 4.4, 1.55, -1, 0.042)
    manhole(m, -1.2, 1.7, 0.03)
    line = lambda x, y, w, d: m.box(x, y, 0.03, w, d, 0.008, MARKING)
    for s in (-1, 1):
        # A hedge behind the bays, in a strip of granite.
        m.slab(rect(0, s * 7.7, 16, 0.6), 0, 0.2, GRANITE, Finish("leaves", 0x7C9A4E))
        m.hedge(0, s * 7.7, 15.8, 0.5, 0.62, 0.18)
        drain(m, first[s] + 2 * BAY, s * 7.18, 0.03)
        for k in range(5 + 1):
            line(min(max(first[s] + k * BAY, -7.94), 7.94), s * 5.15, 0.11, 4.3)
        for k in range(5):
            x = first[s] + (k + 0.5) * BAY
            stopper(m, x, s * 6.92, 0.03)
            if (k, s) != (4, 1):
                number(m, x, s * 3.45, 0.03, k % 5 + 1, 0.46, MARKING, s)
                continue
            # Kept free for whoever comes in a wheelchair, with room to get out.
            # The client lifts what lies less than 6 mm over something else, so each coat
            # is thicker than that.
            paint(m, [(x - 1.09, 3.05), (x + 1.09, 3.05), (x + 1.09, 6.72), (x - 1.09, 6.72)], 0.038, BLUE_BAY)
            at = lambda u, v: (x + u, 4.85 + v)
            arc = [math.radians(195 + 20 * k) for k in range(12)]
            stroke(m, [at(0.50 * math.cos(a), 0.50 * math.sin(a) - 0.35) for a in arc], 0.11, 0.046, MARKING)
            stroke(m, [at(-0.12, 0.70), at(-0.12, -0.06)], 0.15, 0.054, MARKING)
            stroke(m, [at(-0.18, -0.08), at(0.42, -0.08), at(0.74, -0.82), at(0.92, -0.74)], 0.13, 0.062, MARKING)
            stroke(m, [at(-0.04, 0.30), at(0.40, 0.30)], 0.11, 0.046, MARKING)
            paint(m, [at(-0.12 + 0.17 * math.cos(2 * math.pi * k / 14), 0.92 + 0.17 * math.sin(2 * math.pi * k / 14)) for k in range(14)], 0.046)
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
    path = lambda s: lambda off: bent([(left - off, s * 8), (left - off, s * (WIDE + off)), (-12, s * (WIDE + off))], [bend - off])
    m.slab(ccw([(right, -8), (right, 8), *path(1)(0), *path(-1)(0)[::-1]]), 0.01, 0.03, TAR, TAR)
    m.far.append(("roof", 0, 0, 24, 16, 0, 0.06))
    for s in (-1, 1):
        walks(m, path(s), -12, left)
        x0, x1 = -12, left - 4.2
        verge(m, x0, (x0 + x1) / 2 - 0.2, s, 5.6)
        verge(m, (x0 + x1) / 2 + 0.2, x1, s, 5.6)
        lamp(m, left - 1.4, s * 5.6, WALK, 4.6)
        lamp(m, right + 1.2, s * 4, WALK, 4.6)
    dashes(m, [-10.4, -6.8])
    line = lambda off: [(right + off, -8), (right + off, 8)]
    walks(m, line, 0, 0)
    for y in (-6, -2, 2, 6):
        m.box(mid, y, 0.03, 0.14, 1.6, 0.012, MARKING)
    # Who comes out of the lane gives way.
    for k in range(6):
        m.box(left - bend - 0.3, -2.6 + 0.5 * k, 0.03, 0.35, 0.3, 0.012, MARKING)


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
        m.box(-0.25, -c + 3.2 + 4 * k, 0.03, 0.13, 1.6, 0.012, MARKING)
    for s in (-1, 1):
        for x, y, size in ((-1.9, 6.0, "tree 6.2 2.2"), (2.0, 6.3, "tree 5.2 1.8")):
            m.mark(size, x, s * (c + y), 0.18)
        for k in range(8):
            kind = ("azalea", "tulips")[(k // 2) % 2]
            m.plant(kind, -2.6 + 0.85 * k, s * (c + 4.1), 0.18, 0.5, 0.42, 70 * k, m.bloom(kind))


@sized(8, 40)
def harbour_return(m):
    loop_end(m, 40)


# The yard has a way of its own for lorries. Its gate lies at x = 0. They go up to
# the cranes on one side, along under them, and come back on the other.
SIDE, HALF_WAY = 23.0, 2.7


def yellow(m, line, z=0.032):
    """A line along the edge of the tar, from its outline."""
    for a, b in zip(line, line[1:]):
        a, b = Vector(a), Vector(b)
        long = (b - a).length
        if long < 1e-6:
            continue
        side = Vector((-(b - a).y, (b - a).x)) / long
        p, q = side * 0.16, side * 0.3
        toward(m, [(*(a + p), z), (*(b + p), z), (*(b + q), z), (*(a + q), z)], LINE, (0, 0, 1))


@sized(54, 24)
def harbour_yard_entry(m):
    """Behind the gate for lorries: a hut between two barriers under a roof, a scale
    in each lane, and the lane that leads to both sides of the yard."""
    out, inn = SIDE + HALF_WAY, SIDE - HALF_WAY
    land, sea = -6 + HALF_WAY, -6 - HALF_WAY
    lane = 5.7
    right = [(4.6, 12), (4.6, 11.4), *bent([(lane, 8.6), (lane, land), (out, land), (out, -12)], [3.0, 5.4])]
    inner = bent([(inn, -12), (inn, sea), (-inn, sea), (-inn, -12)], [3.2, 3.2])
    left = [(-x, y) for x, y in right[::-1]]
    m.slab(ccw([*right, *inner, *left]), 0, 0.02, TAR, TAR)
    for line in (right[::-1], inner[::-1], left[::-1]):
        yellow(m, line)
    m.far.append(("roof", 0, -6, 2 * out, 2 * HALF_WAY, 0, 0.06))
    m.far.append(("roof", 0, 4, 2 * lane, 14, 0, 0.06))
    dashes(m, [x for k in range(5) for x in (-(8.6 + 3 * k), 8.6 + 3 * k) if x < inn - 3], -6, 0.032)
    # The island with its hut, and a roof over both lanes.
    m.slab(rounded(0, 4, 2.0, 9.4, 0.9), 0.01, 0.17, SAFETY, GRANITE)
    hut = rect(0, 4, 1.4, 3.0)
    for f in edges(hut):
        with m.facade(f, 0.17, 2.6, Finish("smooth", 0xE9E6DC)) as wall:
            wall.window(0, 1.05, Window(2.2 if f.half > 1.0 else 0.9, 1.05, cols=2 if f.half > 1.0 else 1, frame=DARK, sill=None, inset=0.05))
    m.slab(offset(hut, 0.2), 2.6, 2.74, NAVY, TIN)
    m.slab(rect(0, 4, 14.4, 6.4), 4.95, 5.35, NAVY, TIN, SNOW)
    m.far.append(("roof", 0, 4, 14.4, 6.4, 4.95, 5.35))
    m.box(0, 7.22, 5.0, 14.4, 0.04, 0.3, SAFETY)
    for s in (-1, 1):
        for y in (1.6, 6.4):
            m.box(s * 6.6, y, 0, 0.34, 0.34, 4.95, ZINC_STEEL)
            m.box(s * 6.6, y, 0.02, 0.4, 0.4, 0.9, SAFETY)
        for y in (0.0, 8.0):
            m.box(0, y, 0.17, 0.3, 0.3, 4.78, ZINC_STEEL)
        # The post of a barrier. Its arm moves, so it comes with the traffic.
        m.box(s * 0.62, 4 - 1.8 * s, 0.17, 0.36, 0.32, 1.0, RED)
        # The scale: a plate in a frame.
        m.box(s * 3.3, 4, 0.02, 3.2, 8.4, 0.008, DARK)
        m.box(s * 3.3, 4, 0.024, 3.0, 8.2, 0.01, ZINC_STEEL)
        # Lights that say who may go.
        m.box(s * 1.6, 7.3, 4.5, 0.3, 0.2, 0.45, DARK)
        m.box(s * 1.6, 7.41, 4.72, 0.16, 0.03, 0.16, Finish("smooth", 0x3FB56B))


@sized(7, 8)
def harbour_yard_lane(m):
    """A piece of the lane for lorries beside the containers."""
    m.slab(rect(0, 0, 2 * HALF_WAY, 8), 0, 0.02, TAR, TAR)
    m.far.append(("roof", 0, 0, 2 * HALF_WAY, 8, 0, 0.06))
    yellow(m, [(HALF_WAY, -4), (HALF_WAY, 4)])
    yellow(m, [(-HALF_WAY, 4), (-HALF_WAY, -4)])
    for s in (-1, 1):
        # Bollards that keep lorries off the containers.
        m.cylinder(s * (HALF_WAY + 0.35), 0, 0, 0.95, 0.12, SAFETY, 10)
        m.cylinder(s * (HALF_WAY + 0.35), 0, 0.55, 0.72, 0.124, BLACK, 10)


@sized(5.4, 8)
def harbour_yard_mouth(m):
    """The same lane where the bays of the lorries open onto it, on the right."""
    m.slab(rect(0, 0, 2 * HALF_WAY, 8), 0, 0.02, TAR, TAR)
    m.far.append(("roof", 0, 0, 2 * HALF_WAY, 8, 0, 0.06))
    yellow(m, [(-HALF_WAY, 4), (-HALF_WAY, -4)])
    for k in range(4):
        m.box(HALF_WAY - 0.2, -3 + 2 * k, 0.02, 0.14, 1.0, 0.012, LINE)


# Bars of a painted number, as on a clock with digits: across at three heights, and
# upright on both sides of the upper and the lower half.
BARS = {
    "a": (0, 1, 1, 0),
    "g": (0, 0, 1, 0),
    "d": (0, -1, 1, 0),
    "f": (-1, 0.5, 0, 1),
    "b": (1, 0.5, 0, 1),
    "e": (-1, -0.5, 0, 1),
    "c": (1, -0.5, 0, 1),
}
DIGITS = {1: "bc", 2: "abged", 3: "abgcd", 4: "fgbc", 5: "afgcd"}


def number(m, x, y, z, digit, tall, finish, way=0):
    """A digit painted on the ground. Whoever comes from the left reads it, or from the
    front (`way` 1) or the back (-1)."""
    half, bold = tall / 2, tall * 0.13
    for bar in DIGITS[digit]:
        a, b, across, _ = BARS[bar]
        long = half + bold
        u, v = a * half / 2, b * half
        w, d = (bold, long) if across else (long, bold)
        if way:
            m.box(x + way * u, y + way * v, z, d, w, 0.008, finish)
        else:
            m.box(x + v, y - u, z, w, d, 0.01, finish)


@sized(13, 20)
def harbour_yard_bays(m):
    """Five bays for the lorries of the harbour, which back in from the lane on the
    left. The lorries come with the traffic."""
    pitch, near, far = 4.0, -3.1, 5.9
    m.slab(rect(-0.2, 0, 12.6, 20), 0, 0.02, TAR, TAR)
    m.slab(rect(6.3, 0, 0.4, 20), 0, 0.16, GRANITE, GRANITE)
    m.far.append(("roof", 0, 0, 13, 20, 0, 0.06))
    line = lambda x, y, w, d, finish=MARKING: m.box(x, y, 0.02, w, d, 0.012, finish)
    for k in range(6):
        y = min(max(-10 + pitch * k, -9.9), 9.9)
        line((near + far) / 2, y, far - near, 0.14)
    for k in range(5):
        y = -8 + pitch * k
        # Two short bars in the corners of the mouth, and the number before it.
        for s in (-1, 1):
            line(near, y + s * 1.55, 0.14, 0.76)
        number(m, near - 1.2, y, 0.02, k + 1, 1.3, LINE)
        # Stops for the rear wheels.
        for s in (-1, 1):
            m.box(5.35, y + s * 0.85, 0.02, 0.22, 0.95, 0.16, SAFETY)
    for y in (-9.6, 9.6):
        m.cylinder(5.8, y, 0, 0.95, 0.12, SAFETY, 10)
        m.cylinder(5.8, y, 0.55, 0.72, 0.124, BLACK, 10)


@sized(54, 18)
def harbour_route(m):
    """Where the lanes for lorries come to the cranes, and the two lanes under
    those, painted on the concrete. The front looks out to sea."""
    for s in (-1, 1):
        # The tar ends at the rail of the cranes.
        m.slab(rect(s * SIDE, 4.8, 2 * HALF_WAY, 8.0), 0, 0.02, TAR, TAR)
        m.far.append(("roof", s * SIDE, 4.8, 2 * HALF_WAY, 8.0, 0, 0.06))
        edge_ = [(s * SIDE + HALF_WAY, 0.8), (s * SIDE + HALF_WAY, 8.8)]
        yellow(m, edge_)
        yellow(m, [(2 * s * SIDE - x, y) for x, y in edge_[::-1]])
    # The lanes bend into those under the cranes.
    line = lambda a, b, r: bent([(-a, -0.8), (-a, b), (a, b), (a, -0.8)], [r, r])
    yellow(m, line(SIDE + HALF_WAY, -8.96, 6.4), 0.014)
    for k in range(9):
        m.box(-14.4 + 3.6 * k, -5.7, 0.013, 1.8, 0.14, 0.012, LINE)
    m.box(0, -2.1, 0.013, 32, 0.14, 0.012, LINE)


@sized(16, 16)
def harbour_garden(m):
    """Four lawns about a round place with benches and a bed of flowers."""
    m.slab(rect(0, 0, 15.6, 15.6), 0, 0.03, COOL, COOL)
    m.far.append(("roof", 0, 0, 15.6, 15.6, 0, 0.12))
    way, ring, end = 1.2, 4.0, 7.7
    start = math.asin(way / ring)
    arc = [start + (math.pi / 2 - 2 * start) * k / 8 for k in range(9)]
    for sx in (-1, 1):
        for sy in (-1, 1):
            at = lambda x, y: (sx * x, sy * y)
            lawn = [*(at(ring * math.cos(a), ring * math.sin(a)) for a in arc), at(way, end), at(end, end), at(end, way)]
            turf(m, lawn)
            m.mark(("tree 6.4 2.3", "tree 5.4 1.9")[(sx + sy) // 2 % 2], *at(5.7, 5.7), 0.18)
            m.mark("tree 4.4 1.5", *at(2.6, 6.4), 0.18)
            for k, a in enumerate(arc[1:-1]):
                kind = ("tulips", "azalea", "daisies")[k % 3]
                m.plant(kind, *at((ring + 0.5) * math.cos(a), (ring + 0.5) * math.sin(a)), 0.18, 0.5, 0.42, 50 * k, m.bloom(kind))
            for k in range(3):
                kind = ("hydrangea", "boxwood")[k % 2]
                m.plant(kind, *at(7.0, 2.2 + 0.9 * k), 0.18, 0.7, 0.55, 60 * k, m.bloom(kind) if kind == "hydrangea" else None)
            a = math.pi / 4
            bench(m, *at(3.2 * math.cos(a), 3.2 * math.sin(a)), math.degrees(math.atan2(sx, -sy)), 0.03)
    m.cylinder(0, 0, 0.03, 0.42, 1.3, GREY_STONE, 24, top=Finish("leaves", 0x7C9A4E))
    for k in range(10):
        a = 2 * math.pi * k / 10
        kind = ("tulips", "daisies")[k % 2]
        m.plant(kind, 0.85 * math.cos(a), 0.85 * math.sin(a), 0.4, 0.45, 0.4, 40 * k, m.bloom(kind))
    m.plant("boxwood", 0, 0, 0.4, 0.9, 0.8, 0)
    for x, y in ((-1.5, 7.2), (1.5, -7.2)):
        lamp(m, x, y, 0.03, 4.2)
    m.mark("person stand", 0.6, 3.0, 0.03, 200)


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


def coping(m):
    """Dressed stones along the top of a wall, which reach a little over both of its
    sides. No two sit quite the same."""
    for k in range(4):
        x, high = -3 + 2 * k, 0.13 + 0.015 * m.random.random()
        side, top = (tone(m, GRANITE, 0.1) for _ in range(2))
        m.slab(rect(x, 0, 1.984, 0.49), 0, high - 0.02, side, side)
        m.slab(rect(x, 0, 1.944, 0.45), high - 0.02, high, side, top)


@sized(8, 0.5)
def harbour_rail(m):
    """A railing at the edge of a quay where no ship lies: posts of cast iron, bars, and
    a hand rail of wood that many hands have worn."""
    coping(m)
    m.far.append(("wall", 0, 0, 8, 0.08, 0, 1.0))
    paint = Finish("rusted", 0x3D606C)
    for k in range(5):
        x = -3.9 + 1.95 * k
        m.lathe(x, 0, [(0.075, 0.10), (0.075, 0.17), (0.045, 0.21), (0.036, 0.55), (0.05, 0.58), (0.05, 0.63), (0.034, 0.66), (0.030, 1.0), (0.048, 1.03)], paint, 8)
    m.box(0, 0, 1.03, 8, 0.10, 0.05, GREY_PLANK)
    for z in (0.32, 0.50, 0.68, 0.86):
        m.tube([(-4, 0, z), (4, 0, z)], 0.014, paint, 5)


@sized(8, 0.5)
def harbour_fence(m):
    """A fence of steel pales around the yard."""
    paint = Finish("rusted", 0x50695B)
    coping(m)
    m.far.append(("wall", 0, 0, 8, 0.08, 0, 1.6))
    for k in range(4):
        m.post(-3.0 + 2.0 * k, 0, 0.1, 2.35, 0.08, paint)
        m.box(-3.0 + 2.0 * k, 0, 2.35, 0.11, 0.11, 0.03, paint)
    for z in (0.4, 2.0):
        m.box(0, 0.03, z, 8, 0.04, 0.05, paint)
    for k in range(48):
        x, out = -3.92 + 0.1668 * k, 0.02 * (m.random.random() - 0.5)
        lean = 0.0
        top = 2.22 + 0.02 * m.random.random()
        for way in (-1, 1):
            toward(m, [(x - 0.034, -0.005 + 0.01 * way, 0.2), (x + 0.034, -0.005 + 0.01 * way, 0.2), (x + 0.034 + lean, out, top), (x + lean, out, top + 0.10), (x - 0.034 + lean, out, top)], paint, (0, way, 0))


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


# What stands on it


def spot(m, x, y, z, way):
    """A floodlight that looks down and to one side."""
    m.box(x, y, z, 0.62, 0.3, 0.42, DARK)
    f = Frame((x, y + way * 0.16, 0), 0 if way < 0 else 180)
    m.face([f.at(-0.26, z + 0.05), f.at(0.26, z + 0.05), f.at(0.26, z + 0.37), f.at(-0.26, z + 0.37)], Finish("smooth", 0xFBF3D8))


# The boom of a crane and its house are paler than its legs.
PALE_STEEL = Finish("girder", 0xDDDACF)
LIT = Finish("smooth", 0xFBF3D8)


def plate(m, shape, way, thick, finish):
    """A flat piece of steel: a convex shape that is `thick` along `way`."""
    way = Vector(way).normalized()
    shape = [Vector(p) for p in shape]
    middle = sum(shape, Vector((0, 0, 0))) / len(shape)
    near, far = ([p + way * (s * thick / 2) for p in shape] for s in (-1, 1))
    toward(m, near, finish, -way)
    toward(m, far, finish, way)
    for k in range(len(shape)):
        j = (k + 1) % len(shape)
        toward(m, [near[k], near[j], far[j], far[k]], finish, (shape[k] + shape[j]) / 2 - middle)


def splice(m, x, y, z, w, d, finish):
    """Where two lengths of a leg are bolted together."""
    m.box(x, y, z - 0.11, w + 0.24, d + 0.24, 0.09, finish)
    m.box(x, y, z - 0.02, w + 0.1, d + 0.1, 0.04, DARK)
    m.box(x, y, z + 0.02, w + 0.24, d + 0.24, 0.09, finish)


def louvre(m, f, u, v, w, h):
    m.bar(f, u - w / 2, u + w / 2, v, v + h, 0, 0.03, DARK, ends=False)
    count = round(h / 0.17)
    for k in range(count):
        z = v + h * (k + 0.2) / count
        m.bar(f, u - w / 2, u + w / 2, z, z + 0.09, 0.03, 0.08, ZINC_STEEL, ends=False)
    for s in (-1, 1):
        m.bar(f, u + s * w / 2 - 0.05, u + s * w / 2 + 0.05, v - 0.05, v + h + 0.05, 0, 0.1, PALE_STEEL)


def crane_foot(m, x, y, out):
    """What a leg runs on: a beam on two bogies with four wheels, and their motors
    on the side away from the lanes. `out` is that side."""
    plate(m, [(x - 1.6, y, 1.2), (x + 1.6, y, 1.2), (x + 0.75, y, 1.8), (x - 0.75, y, 1.8)], (0, 1, 0), 0.72, PAINT)
    for e in (-1, 1):
        c = x + e * 1.05
        plate(m, [(c - 0.88, y, 0.44), (c + 0.88, y, 0.44), (c + 0.88, y, 0.76), (c + 0.34, y, 1.16), (c - 0.34, y, 1.16), (c - 0.88, y, 0.76)], (0, 1, 0), 0.54, PAINT)
        m.tube([(c, y - 0.4, 1.08), (c, y + 0.4, 1.08)], 0.15, STEEL, 10)
        for w in (-0.45, 0.45):
            m.tube([(c + w, y - 0.34, 0.36), (c + w, y + 0.34, 0.36)], 0.35, DARK, 14)
            m.tube([(c + w, y - 0.38, 0.36), (c + w, y + 0.38, 0.36)], 0.13, STEEL, 8)
        m.tube([(c, y + out * 0.27, 0.72), (c, y + out * 0.8, 0.72)], 0.17, MACHINE, 10)
        m.tube([(c, y + out * 0.8, 0.72), (c, y + out * 0.86, 0.72)], 0.12, DARK, 10)
        # A guard that pushes away what lies on the rail.
        m.box(c + e * 0.95, y, 0.14, 0.1, 0.66, 0.5, SAFETY)
    s = 1 if x > 0 else -1
    m.tube([(x + s * 1.6, y, 0.95), (x + s * 2.0, y, 0.95)], 0.12, STEEL, 8)
    m.tube([(x + s * 2.0, y, 0.95), (x + s * 2.15, y, 0.95)], 0.2, RUBBER, 10)


def crane_legs(m, half, sea, land, portal, boom):
    """Four legs, the portal that they carry, and the beams that the boom hangs from.
    Boxes pass between them: no beam across is wider than 1.2 m, or higher than
    12.95 m until the boom."""
    head = boom + 1.5
    for y, out in ((sea, -1), (land, 1)):
        for s in (-1, 1):
            x = s * half
            crane_foot(m, x, y, out)
            beam(m, (x, y, 1.75), (x, y, portal), 1.12, 1.12, PAINT, ends=False)
            beam(m, (x, y, portal + 1.4), (x, y, head), 0.96, 0.96, PAINT, ends=False)
            splice(m, x, y, 7.9, 1.12, 1.12, PAINT)
            splice(m, x, y, 18.0, 0.96, 0.96, PAINT)
            for k in range(5):
                m.box(x, y, 2.0 + 0.3 * k, 1.16, 1.16, 0.3, BLACK if k % 2 else SAFETY)
            # Knees where beams meet a leg, and a brace up to the beam on top.
            inner = lambda by, x=x, s=s: x - s * by
            for low, high, long in ((4.9, 4.05, 0.85), (5.9, 6.75, 0.85), (portal, portal - 1.25, 1.4), (portal + 1.45, portal + 2.6, 1.0)):
                plate(m, [(inner(0.5), y, low), (inner(0.5 + long), y, low), (inner(0.5), y, high)], (0, 1, 0), 0.34, PAINT)
            m.tube([(inner(0.3), y, 18.7), (inner(2.7), y, head + 0.1)], 0.17, PAINT, 8)
            # A warning lamp.
            m.cylinder(x, y + out * 0.72, 3.62, 3.86, 0.11, ORANGE, 8)
            m.box(x, y + out * 0.64, 3.54, 0.26, 0.3, 0.08, DARK)
            spot(m, s * 4.6, y + out * 0.45, portal + 1.45, out)
        # High enough for a lorry with a container.
        beam(m, (-half + 0.5, y, 5.4), (half - 0.5, y, 5.4), 0.8, 1.0, PAINT, ends=False)
        beam(m, (-half - 0.72, y, portal + 0.7), (half + 0.72, y, portal + 0.7), 1.12, 1.5, PAINT)
        beam(m, (-half - 0.65, y, head + 0.47), (half + 0.65, y, head + 0.47), 0.96, 0.95, PAINT)
        for x in (-4.3, -2.6, 2.6, 4.3):
            m.box(x, y, portal - 0.06, 0.07, 1.19, 1.5, PAINT)
            m.box(x, y, head + 0.0, 0.07, 1.04, 0.97, PAINT)
        for x in (-3.4, -1.15, 1.15, 3.4):
            m.box(x, y, 4.88, 0.07, 0.88, 1.04, PAINT)
        # The number of the crane.
        f = Frame((0, y + out * 0.56, 0), 0 if out < 0 else 180)
        for k in range(3):
            glyph(m, f, -1.35 + 1.35 * k, portal + 0.2, 0.98, SNOW, 0.01)
    for s in (-1, 1):
        x = s * half
        beam(m, (x, sea + 0.5, portal + 0.7), (x, land - 0.5, portal + 0.7), 0.85, 1.25, PAINT, ends=False)
        beam(m, (x, sea + 0.4, head - 1.9), (x, land - 0.4, head - 1.9), 0.55, 0.75, PAINT, ends=False)
        # Two pipes that hold the frame square, with their plates.
        middle = (sea + land) / 2
        for y in (sea + 0.45, land - 0.45):
            m.tube([(x, y, head - 2.5), (x, middle, portal + 1.5)], 0.23, PAINT, 10)
            way = 1 if y < middle else -1
            plate(m, [(x, y, head - 2.3), (x, y + way * 1.3, head - 2.3), (x, y + way * 0.75, head - 3.5), (x, y, head - 3.8)], (1, 0, 0), 0.1, PAINT)
        plate(m, [(x, middle - 1.2, portal + 1.3), (x, middle + 1.2, portal + 1.3), (x, middle + 0.7, portal + 2.3), (x, middle - 0.7, portal + 2.3)], (1, 0, 0), 0.1, PAINT)
        # A way along the portal.
        m.box(x, middle, portal + 1.33, 1.1, land - sea - 1.4, 0.05, ZINC_STEEL)
        for by in (-0.52, 0.52):
            m.railing([(x + by, sea + 0.75), (x + by, land - 0.75)], portal + 1.38, "bars", SNOW, 1.0)


def crane_boom(m, half, boom):
    """Two girders with the rails of the trolley inside them. The part over the water
    folds up at a hinge. It hangs under the beams of the legs, so the trolley runs
    through."""
    reach, hinge = 21.9, -1.6
    for s in (-1, 1):
        x = s * 1.75
        for a, b in ((-reach, hinge - 0.08), (hinge + 0.08, reach)):
            beam(m, (x, a, boom + 0.75), (x, b, boom + 0.75), 0.62, 1.42, PALE_STEEL)
            for z in (boom, boom + 1.44):
                m.box(x, (a + b) / 2, z, 0.8, b - a, 0.06, PALE_STEEL)
        for k in range(19):
            y = -20.7 + 2.3 * k
            if abs(y - hinge) > 1.1:
                m.box(x + s * 0.34, y, boom + 0.06, 0.07, 0.08, 1.38, PALE_STEEL)
        # Bands in the colour of the legs at both ends.
        for y in (0.45, 1.55):
            for e in (-1, 1):
                m.box(x, e * (reach - y), boom + 0.03, 0.68, 0.55, 1.44, PAINT)
        m.box(s * 1.33, 0, boom + 0.05, 0.12, 2 * reach - 0.6, 0.14, STEEL)
        # The hinge: a pin through two plates.
        for by in (-0.37, 0.37):
            plate(m, [(x + by, hinge + y, boom + z) for y, z in ((-1.05, 0.35), (-0.6, 0.0), (0.6, 0.0), (1.05, 0.35), (0.62, 1.6), (-0.62, 1.6))], (1, 0, 0), 0.07, PAINT)
        m.tube([(x - 0.48, hinge, boom + 0.95), (x + 0.48, hinge, boom + 0.95)], 0.25, STEEL, 12)
        # A way beside the girder, under the beams, with a yellow board at its edge.
        m.box(s * 2.55, 0, boom + 0.06, 0.82, 2 * reach - 0.5, 0.05, ZINC_STEEL)
        m.box(s * 2.97, 0, boom + 0.06, 0.03, 2 * reach - 0.5, 0.2, SAFETY)
        m.railing([(s * 2.94, -s * (reach - 0.3)), (s * 2.94, s * (reach - 0.3))], boom + 0.11, "bars", SNOW, 1.05)
        for y in (-18.0, -12.6, -7.2, 4.4, 9.2, 15.0):
            # Lights that look down on the work.
            m.box(s * 3.1, y, boom - 0.2, 0.46, 0.62, 0.24, DARK)
            toward(m, [(s * 3.1 + a * 0.19, y + b * 0.27, boom - 0.205) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], LIT, (0, 0, -1))
    for k in range(11):
        y = -21.0 + 4.2 * k
        beam(m, (-1.45, y, boom + 1.12), (1.45, y, boom + 1.12), 0.3, 0.42, PALE_STEEL, ends=False)
        if k < 10:
            for e in (-1, 1):
                m.tube([(-1.42 * e, y + 0.15, boom + 1.12), (1.42 * e, y + 4.05, boom + 1.12)], 0.065, PALE_STEEL, 5)
    for e in (-1, 1):
        # What stops the trolley, and the wheels for the ropes at the tips.
        beam(m, (-1.45, e * (reach - 0.2), boom + 0.75), (1.45, e * (reach - 0.2), boom + 0.75), 0.3, 1.3, PAINT, ends=False)
        for x in (-0.55, 0.55):
            m.tube([(x - 0.07, e * (reach - 0.75), boom + 1.15), (x + 0.07, e * (reach - 0.75), boom + 1.15)], 0.34, DARK, 14)
    m.tube([(1.75, -reach + 0.4, boom + 1.5), (1.75, -reach + 0.4, boom + 2.2)], 0.035, STEEL, 5)
    m.cylinder(1.75, -reach + 0.4, boom + 2.2, boom + 2.42, 0.1, RED, 8)
    # The cable of the trolley hangs in loops from a rail of its own.
    m.box(-3.24, 11.3, boom - 0.02, 0.09, 20.4, 0.1, STEEL)
    for k in range(13):
        y = 1.4 + 1.5 * k
        m.tube([(-3.24, y + 1.5 * t, boom - 0.05 - 1.25 * (1 - (2 * t - 1) ** 2)) for t in (0, 0.14, 0.32, 0.5, 0.68, 0.86, 1)], 0.032, BLACK, 4)


def crane_mast(m, sea, land, foot, boom):
    """The frame over the legs, its ropes' wheels, and the stays that hold the boom."""
    top, lean = 37.2, 1.5
    leg = lambda s, z: Vector((s * (2.55 - 1.55 * (z - foot) / (top - foot)), sea + lean * (z - foot) / (top - foot), z))
    back = lambda s, z: Vector((s * (2.55 - 1.55 * (z - foot) / (top - foot)), land + (sea + lean + 0.5 - land) * (z - foot) / (top - foot), z))
    for s in (-1, 1):
        beam(m, leg(s, foot - 0.1), leg(s, top), 0.62, 0.7, PAINT, ends=False)
        beam(m, back(s, foot - 0.1), back(s, top - 0.2), 0.48, 0.5, PAINT, ends=False)
        beam(m, leg(s, 31.4), back(s, 31.4), 0.3, 0.36, PAINT, ends=False)
        m.tube([leg(s, 31.4), back(s, foot + 0.6)], 0.11, PAINT, 6)
        for y in (sea, land):
            plate(m, [(s * 2.55 + a, y, foot + b) for a, b in ((-0.75, 0), (0.75, 0), (0.42, 0.9), (-0.42, 0.9))], (0, 1, 0), 0.84, PAINT)
        # Flat bars in lengths that fold with the boom, and what they hold.
        for y in (-20.1, -11.2):
            a, b = Vector((s * 1.1, sea + lean - 0.2, top - 0.1)), Vector((s * 1.75, y, boom + 2.25))
            for by in (-0.12, 0.12):
                beam(m, a + Vector((by, 0, 0)), b + Vector((by, 0, 0)), 0.07, 0.27, SNOW, ends=False)
            for t in (0.0, 1 / 3, 2 / 3, 1.0):
                p = a.lerp(b, t)
                m.tube([p - Vector((0.27, 0, 0)), p + Vector((0.27, 0, 0))], 0.25, PAINT, 8)
            plate(m, [(s * 1.75, y + a, boom + b) for a, b in ((-0.75, 1.48), (0.75, 1.48), (0.24, 2.5), (-0.24, 2.5))], (1, 0, 0), 0.13, PAINT)
    for p in (leg, back):
        for z in (31.4, *((34.4,) if p is leg else ())):
            beam(m, p(-1, z), p(1, z), 0.3, 0.36, PAINT, ends=False)
    y = sea + lean + 0.1
    beam(m, (-1.75, y, top + 0.1), (1.75, y, top + 0.1), 1.05, 0.75, PAINT)
    # The platform on top, with the wheels that the ropes of the boom run over.
    m.box(0, y, top + 0.475, 4.0, 2.3, 0.06, ZINC_STEEL)
    ring = rect(0, y, 3.9, 2.2)
    m.railing(ring + ring[:1], top + 0.535, "bars", SNOW, 1.0)
    for x in (-0.9, -0.3, 0.3, 0.9):
        m.tube([(x - 0.07, y, top + 1.05), (x + 0.07, y, top + 1.05)], 0.5, DARK, 16)
        m.tube([(x - 0.1, y, top + 1.05), (x + 0.1, y, top + 1.05)], 0.16, STEEL, 8)
    for x in (-1.2, -0.6, 0.0, 0.6, 1.2):
        m.box(x, y, top + 0.53, 0.07, 0.5, 0.68, PAINT)
    m.tube([(1.5, y + 0.7, top + 0.5), (1.5, y + 0.7, top + 3.0)], 0.05, SNOW, 6)
    m.lathe(1.5, y + 0.7, [(0, top + 2.95), (0.17, top + 3.05), (0.17, top + 3.3), (0, top + 3.4)], RED, 8)


def crane_house(m, y, foot):
    """The machine house over the land side, on a platform of its own."""
    m.cladding = "panel"
    wall, eaves = SNOW, foot + 3.25
    house, deck = rect(0, y, 5.4, 7.0), rect(0, y, 7.2, 8.5)
    m.slab(deck, foot, foot + 0.12, PAINT, ZINC_STEEL, PAINT)
    m.railing(offset(deck, -0.05) + offset(deck, -0.05)[:1], foot + 0.12, "bars", SNOW, 1.05)
    for by in (-3.4, 0.0, 3.4):
        beam(m, (-3.5, y + by, foot - 0.15), (3.5, y + by, foot - 0.15), 0.24, 0.3, PAINT)
    m.slab(house, foot + 0.12, eaves, wall)
    m.slab(offset(house, 0.05), foot + 0.12, foot + 0.4, DARK)
    # A low roof with a ridge that lets the warm air out.
    over = offset(house, 0.28)
    m.slab(over, eaves, eaves + 0.16, PAINT, ZINC_STEEL, PAINT)
    for s in (-1, 1):
        toward(m, [(s * 2.98, y - 3.78, eaves + 0.16), (s * 2.98, y + 3.78, eaves + 0.16), (0, y + 3.78, eaves + 0.62), (0, y - 3.78, eaves + 0.62)], Finish("corrugated", 0xC4CACB), (s, 0, 3))
        toward(m, [(-2.98, y + s * 3.78, eaves + 0.16), (2.98, y + s * 3.78, eaves + 0.16), (0, y + s * 3.78, eaves + 0.62)], wall, (0, s, 0))
    m.box(0, y, eaves + 0.5, 0.9, 5.2, 0.5, DARK)
    m.box(0, y, eaves + 1.0, 1.25, 5.5, 0.08, PAINT)
    for by in (-2.3, 2.3):
        m.cylinder(1.9, y + by, eaves + 0.2, eaves + 0.75, 0.3, ZINC_STEEL, 10)
        m.cylinder(1.9, y + by, eaves + 0.75, eaves + 0.87, 0.42, ZINC_STEEL, 10)
    for f in edges(house):
        m.bar(f, -f.half, f.half, eaves - 0.62, eaves - 0.2, 0, 0.03, PAINT)
        if f.half > 3:
            for u in (-2.5, 2.5):
                louvre(m, f, u, foot + 0.75, 1.3, 1.5)
            for k in range(3):
                glyph(m, f, -1.05 + 1.05 * k, foot + 1.1, 0.82, NAVY, 0.0)
        elif f.n.y > 0:
            # A gate for spare parts, under a beam with a hoist.
            m.bar(f, -1.25, 1.25, foot + 0.15, foot + 2.45, 0, 0.05, NAVY)
            for k in range(6):
                m.bar(f, -1.2, 1.2, foot + 0.45 + 0.35 * k, foot + 0.49 + 0.35 * k, 0.05, 0.075, STEEL, ends=False)
        else:
            m.bar(f, -2.0, -1.1, foot + 0.15, foot + 2.25, 0, 0.05, NAVY)
            m.bar(f, -1.8, -1.3, foot + 1.35, foot + 2.0, 0.05, 0.07, Finish("smooth", 0x9DB9C4))
            for u in (0.1, 1.4):
                m.bar(f, u - 0.55, u + 0.55, foot + 1.2, foot + 2.2, 0, 0.05, DARK)
                m.bar(f, u - 0.47, u + 0.47, foot + 1.28, foot + 2.12, 0.05, 0.06, Finish("smooth", 0x54707C))


def crane_ways(m, half, land, boom):
    """Stairs up the leg on the land side, a flight at a time, over to the boom, and a
    ladder at the water. The stairs leave room for the lanes under the crane."""
    x, rung, levels = half + 1.25, SNOW, 9
    rise = (boom - 1.6) / levels
    for k in range(levels):
        z = 1.5 + rise * k
        a, b = (land - 0.7, land + 3.1)[:: 1 if k % 2 == 0 else -1]
        for q in (-0.34, 0.34):
            beam(m, (x + q, a, z), (x + q, b, z + rise), 0.05, 0.2, rung, ends=False)
            m.tube([(x + q, a, z + 1.0), (x + q, b, z + rise + 1.0)], 0.025, rung, 4)
            m.tube([(x + q, a, z + 0.55), (x + q, b, z + rise + 0.55)], 0.018, rung, 4)
            for t in (0.02, 0.5, 0.98):
                m.tube([(x + q, a + (b - a) * t, z + rise * t), (x + q, a + (b - a) * t, z + rise * t + 1.0)], 0.02, rung, 4)
        for t in range(10):
            r = (t + 0.5) / 10
            m.box(x, a + (b - a) * r, z + rise * r, 0.62, 0.26, 0.04, ZINC_STEEL)
        end = 0.45 if b > a else -0.45
        m.box(x, b + end, z + rise - 0.03, 0.8, 0.9, 0.06, ZINC_STEEL)
        m.railing([(x - 0.38, b + 2 * end), (x + 0.38, b + 2 * end)], z + rise, "bars", rung, 1.0)
        m.tube([(half + 0.4, land, z + rise - 0.45), (x, b + end, z + rise - 0.06)], 0.05, PAINT, 4)
    # From the last landing to the way along the boom.
    y = land + 3.55
    m.box((3.0 + x - 0.4) / 2, y, boom - 0.03, x - 3.4, 0.86, 0.06, ZINC_STEEL)
    for by in (-0.4, 0.4):
        m.railing([(3.05, y + by), (x - 0.4, y + by)], boom + 0.03, "bars", rung, 1.0)
        m.box((3.0 + x - 0.4) / 2, y + by, boom - 0.16, x - 3.4, 0.06, 0.2, PAINT)
    # The ladder, in its cage.
    x = -half - 0.56
    for q in (-0.24, 0.24):
        m.tube([(x - 0.2, q, 3.7), (x - 0.2, q, 14.0)], 0.03, rung, 4)
    for k in range(29):
        z = 3.9 + 0.35 * k
        m.tube([(x - 0.2, -0.24, z), (x - 0.2, 0.24, z)], 0.016, rung, 4)
    for k in range(8):
        z = 6.0 + 1.1 * k
        m.tube([(x - 0.2 - 0.62 * math.sin(math.pi * t), -0.34 * math.cos(math.pi * t), z) for t in (0, 0.2, 0.4, 0.6, 0.8, 1)], 0.02, rung, 4)
    for t in (0.25, 0.5, 0.75):
        p = (x - 0.2 - 0.62 * math.sin(math.pi * t), -0.34 * math.cos(math.pi * t))
        m.tube([(*p, 6.0), (*p, 13.7)], 0.016, rung, 4)


def crane_power(m, half, land):
    """The reel for its cable, and the cabinets on a leg."""
    x, y, z = -half + 1.5, land - 0.62, 2.95
    m.tube([(x, y - 0.13, z), (x, y + 0.13, z)], 1.1, BLACK, 24)
    for by in (-0.17, 0.17):
        points = [(x + r * math.cos(a), y + by, z + r * math.sin(a)) for a in (2 * math.pi * k / 24 for k in range(24)) for r in (1.08, 1.34)]
        for way in (-1, 1):
            for k in range(24):
                q = [points[2 * k], points[2 * k + 1], points[(2 * k + 3) % 48], points[(2 * k + 2) % 48]]
                toward(m, q, MACHINE, (0, way, 0))
        for k in range(4):
            c, s = math.cos(math.pi * k / 4), math.sin(math.pi * k / 4)
            beam(m, (x - 1.2 * c, y + by * 1.1, z - 1.2 * s), (x + 1.2 * c, y + by * 1.1, z + 1.2 * s), 0.04, 0.09, MACHINE)
    m.tube([(x, y - 0.34, z), (x, y + 0.6, z)], 0.24, STEEL, 12)
    beam(m, (x, land, z), (-half + 0.4, land, z), 0.34, 0.4, PAINT)
    m.tube([(x - 1.1, y, z - 0.1), (x - 1.1, y, 0.12), (x - 1.4, y, 0.05)], 0.04, BLACK, 5)
    for k, (high, tone) in enumerate(((2.1, PALE_STEEL), (1.6, PALE_STEEL))):
        q = -half - 0.36 + 0.74 * k
        m.box(q, land + 0.86, 0.5, 0.7, 0.56, high, tone)
        m.box(q, land + 0.86, 0.5 + high, 0.78, 0.64, 0.06, STEEL)
        f = Frame((q, land + 1.14, 0), 180)
        m.bar(f, -0.29, 0.29, 0.6, 0.42 + high, 0, 0.025, tone)
        m.bar(f, 0.2, 0.24, 1.2, 1.5, 0.025, 0.06, DARK)
        toward(m, [f.at(-0.17, 1.62, 0.03), f.at(0.05, 1.62, 0.03), f.at(-0.06, 1.82, 0.03)], SAFETY, (0, 1, 0))
    m.box(-half, land + 0.84, 0.36, 1.6, 0.66, 0.14, DARK)


@sized(18, 44)
def harbour_crane(m):
    """A gantry crane that reaches over the ships. Its rails lie at 0 and 12 m. What
    moves on it are models of tools/vehicles: the trolley, the spreader and its
    ropes. Their ways are in harbour/crane.rs of the client: keep free what lies
    within 3.4 m of the middle, up to the girders, but for the beams between legs."""
    half, sea, land, portal, boom = 6.6, 0.0, 12.0, 11.5, 24.0
    head = boom + 1.5
    crane_legs(m, half, sea, land, portal, boom)
    crane_boom(m, half, boom)
    crane_mast(m, sea, land, head + 0.95, boom)
    crane_house(m, 17.05, head)
    crane_ways(m, half, land, boom)
    crane_power(m, half, land)
    for y in (sea, land):
        for s in (-1, 1):
            m.far.append(("wall", s * half, y, 1.12, 1.12, 0, head))
        m.far.append(("wall", 0, y, 14.6, 1.15, portal, portal + 1.45))
        m.far.append(("wall", 0, y, 14.6, 1.2, head, head + 0.95))
    for s in (-1, 1):
        m.far.append(("roof", s * 1.95, 0, 1.3, 43.8, boom, head))
    m.far.append(("roof", 0, 17.05, 5.6, 7.2, head, head + 3.6))
    m.far.append(("wall", 0, 1.0, 3.2, 0.8, head, 38.0))


def pressed(m, f, u0, u1, v0, v1, finish, dents=0.045):
    """A wall of folded steel that things have run into: here and there it is dented."""
    nu, nv = (max(1, round((u1 - u0) / 0.62)), 4) if dents else (1, 1)
    seed = Vector((m.random.random() * 90, m.random.random() * 90, 0))
    scale = METRES[finish.material]
    points, uv = [], []
    for j in range(nv + 1):
        for i in range(nu + 1):
            u, v = u0 + (u1 - u0) * i / nu, v0 + (v1 - v0) * j / nv
            rim = i in (0, nu) or j in (0, nv)
            hit = 0 if rim else max(0.0, noise.noise(Vector((u * 0.9, v * 1.1, 0)) + seed) - 0.12)
            points.append(f.at(u, v, -0.04 - dents * 2.4 * hit))
            uv.append((u / scale + seed.x, v / scale))
    row = nu + 1
    faces = [(j * row + i, j * row + i + 1, (j + 1) * row + i + 1, (j + 1) * row + i) for j in range(nv) for i in range(nu)]
    m.mesh(points, faces, finish, True, [[uv[k] for k in q] for q in faces])


def container(m, x, y, z, finish, along="x", long=6.06, doors=True, near=True):
    """Folded steel in a frame, with castings at its corners. One end has doors
    with their bars, and some carry the letters of a line. Their walls are a
    little dented, as they are after some voyages. On a ship nobody comes `near` enough to see."""
    d, h = 2.44, 2.59
    finish = tone(m, finish, 0.14)
    size = (long, d) if along == "x" else (d, long)
    frame = Finish("girder", finish.colour)
    dark = Finish("rusted", sum((finish.colour >> 8 * k & 255) * 6 // 10 << 8 * k for k in range(3)))
    m.face([(px, py, z + h - 0.05) for px, py in rect(x, y, size[0] - 0.12, size[1] - 0.12)], finish)
    m.face([(px, py, z + 0.1) for px, py in rect(x, y, size[0] - 0.12, size[1] - 0.12)[::-1]], dark)
    for a in (-1, 1):
        for b in (-1, 1):
            px, py = x + a * (size[0] / 2 - 0.08), y + b * (size[1] / 2 - 0.08)
            m.box(px, py, z + 0.12, 0.15, 0.15, h - 0.24, frame)
            for v in (0.0, h - 0.12):
                m.box(px, py, z + v, 0.18, 0.17, 0.12, dark)
    pale = sum(finish.colour >> 8 * k & 255 for k in range(3)) > 390
    ink = Finish("limewash", 0x3B4A55 if pale else 0xC6C2B5)
    pick = m.random.random()
    letters = pick < 0.28 and long > 5
    for k, f in enumerate(sides(x, y, *size)):
        for v, tall in ((0.02, 0.15), (h - 0.13, 0.11)):
            m.bar(f, -f.half + 0.16, f.half - 0.16, z + v, z + v + tall, -0.08, 0, frame, ends=False)
        pressed(m, f, -f.half + 0.08, f.half - 0.08, z + 0.12, z + h - 0.08, finish, 0 if not near else 0.022 if f.half > 1.5 else 0.01)
        if f.half > 1.5:
            if letters:
                for j in range(4):
                    glyph(m, f, -f.half + 1.1 + 0.72 * j, z + 1.55, 0.52, ink, -0.038)
            elif pick < 0.45:
                # Two stripes in place of a name.
                for v in (1.55, 1.78):
                    m.bar(f, -f.half + 0.7, -f.half + 2.1, z + v, z + v + 0.13, -0.05, -0.028, ink, ends=False, under=False)
            for j in range(7 if near else 0):
                # The number that every container has.
                m.bar(f, f.half - 1.25 + 0.13 * j + 0.05 * (j > 3), f.half - 1.17 + 0.13 * j + 0.05 * (j > 3), z + 2.16, z + 2.30, -0.05, -0.034, ink, ends=False, under=False)
        elif doors and k in (0, 1):
            # Two leaves with four bars, their handles and a plate.
            m.bar(f, -1.06, 1.06, z + 0.18, z + h - 0.15, -0.06, -0.025, frame, under=False)
            m.bar(f, -0.012, 0.012, z + 0.18, z + h - 0.15, -0.025, -0.018, BLACK, ends=False, under=False)
            for u in (-0.75, -0.28, 0.28, 0.75):
                m.tube([f.at(u, z + 0.1, 0.0), f.at(u, z + h - 0.08, 0.0)], 0.02, ZINC_STEEL, 5 if near else 3)
                for v in (0.35, 1.3, 2.25) if near else ():
                    m.bar(f, u - 0.05, u + 0.05, z + v, z + v + 0.05, -0.025, 0.025, dark, under=False)
                a, b = (u, u + 0.26) if u < 0 else (u - 0.26, u)
                m.bar(f, a, b, z + 1.02, z + 1.08, 0.0, 0.03, ZINC_STEEL, ends=False)
            m.bar(f, 0.42, 0.66, z + 1.5, z + 1.95, -0.024, -0.016, ink, ends=False, under=False)
            for v in (2.08, 2.2):
                m.bar(f, 0.34, 0.68, z + v, z + v + 0.05, -0.024, -0.016, ink, ends=False, under=False)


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


@sized(8, 8)
def harbour_pile(m):
    """A layer of short containers under the back of the crane. It keeps the places
    on top of them for those that it moves."""
    last = None
    for row in range(3):
        last = m.random.choice([c for c in CONTAINERS if c != last])
        container(m, 0, -2.6 + 2.6 * row, 0, last)
    m.far.append(("wall", 0, 0, 6.1, 7.6, 0, 2.6))


@sized(4, 4)
def harbour_mast(m):
    """A tall mast with a crown of lights over the yard."""
    m.cylinder(0, 0, 0, 0.9, 0.95, Finish("cast", 0xA5A195), 16, top=Finish("cast", 0xA5A195))
    m.lathe(0, 0, [(0.96, 0.55), (0.96, 0.82)], Finish("limewash", 0xB98F35), 16)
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
@sized(30, 16)
def harbour_shed(m):
    """A godown of brick under two tiled roofs. Its doors open to the quay, over a
    platform where carts are loaded."""
    w, d, high = 28.0, 12.0, 6.2
    brick, tile = Finish("brick", 0x8E4C39), Finish("tiles", 0x5C5B59)
    dressed, green = Finish("granite", 0xABA79D), Finish("limewash", 0x47705F)
    m.core(0, 0, w - 0.9, d - 0.9, 0, high)
    arch = Window(1.5, 1.9, cols=3, rows=3, arch=0.5, frame=Finish("limewash", 0x5B6B64), sill=dressed)
    front = -d / 2
    for i, f in enumerate(sides(0, 0, w, d)):
        with m.facade(f, 0, high, brick) as g:
            if i % 2 == 0:
                for k, u in enumerate(spread(6, f.half, 0.6)):
                    if k % 2 == 0:
                        g.hole(u, 0.02, 3.2, 3.9, 0.9)
                        m.face([f.at(a, b, -0.5) for a, b in outline(u, 0.02, 3.2, 3.9, 0.9)], INSIDE)
                        # Doors on a rail. One of them was left half open.
                        slide = 1.35 if (i, k) == (0, 2) else 0.0
                        for a in range(16):
                            u0 = u - 1.6 + 0.2 * a
                            if u0 + slide > u + 1.59:
                                continue
                            up = 3.05 + 0.85 * math.sqrt(max(0, 1 - ((u0 + slide + 0.1 - u) / 1.6) ** 2))
                            block(m, f, u0 + slide + 0.005, u0 + slide + 0.195, 0.06, up, -0.34, -0.29, tone(m, green, 0.12))
                        for v in (0.45, 1.75, 2.95):
                            block(m, f, u - 1.55 + slide, u + 1.55, v, v + 0.16, -0.29, -0.25, tone(m, green, 0.1))
                        for a in (-0.35, 0.25):
                            block(m, f, u + a + slide * 0.5, u + a + 0.06 + slide * 0.5, 1.1, 1.5, -0.25, -0.19, OLD_IRON)
                        # A roof of tin on brackets keeps the rain off it.
                        for a in range(4):
                            u0, u1 = u - 2.0 + a, u - 1.0 + a
                            tin = tone(m, OLD_TIN, 0.2)
                            toward(m, [f.at(u0, 4.25, 1.55), f.at(u1, 4.25, 1.55), f.at(u1, 4.72, 0), f.at(u0, 4.72, 0)], tin, UP)
                            toward(m, [f.at(u0, 4.22, 1.55), f.at(u1, 4.22, 1.55), f.at(u1, 4.69, 0), f.at(u0, 4.69, 0)], tin, -UP)
                        for a in (-1.85, 0.0, 1.85):
                            m.tube([f.at(u + a, 4.20, 1.5), f.at(u + a, 4.62, 0.02), f.at(u + a, 3.95, 0.02)], 0.035, OLD_IRON, 5)
                            m.tube([f.at(u + a, 4.24, 1.35), f.at(u + a, 3.98, 0.02)], 0.026, OLD_IRON, 5)
                    else:
                        g.window(u, 1.7, arch)
            else:
                for u in spread(3, f.half, 0.8):
                    g.window(u, 1.9, arch)
        for u in spread(7 if i % 2 == 0 else 4, f.half + (2.2 if i % 2 == 0 else 1.5)):
            if abs(u) <= f.half:
                m.bar(f, u - 0.22, u + 0.22, 0, high - 0.35, 0, 0.14, brick, under=False)
                # Plates of iron hold the walls together.
                m.bar(f, u - 0.17, u + 0.17, 4.85, 5.19, 0.14, 0.17, OLD_IRON)
        m.bar(f, -f.half, f.half, high - 0.35, high - 0.1, 0, 0.2, dressed)
        if i % 2:
            m.bar(f, -f.half, f.half, 0, 0.45, 0, 0.09, dressed, under=False)
        for u in (-f.half + 0.55, f.half - 0.55):
            m.tube([f.at(u, high - 0.1, 0.24), f.at(u, high - 0.5, 0.20), f.at(u, 0.35, 0.20), f.at(u, 0.12, 0.38)], 0.055, OLD_IRON, 7)
            for v in (1.4, 3.0, 4.6):
                m.tube([f.at(u - 0.08, v, 0.20), f.at(u + 0.08, v, 0.20)], 0.07, OLD_IRON, 6)
    for s in (-1, 1):
        m.gable(s * w / 4, 0, d, w / 2, high, 3.0, tile, brick, along="y", over=0.35, verge=0.4, trim=dressed)
        for e in (-1, 1):
            f = Frame((s * w / 4, e * d / 2, 0), 0 if e < 0 else 180)
            m.bar(f, -0.75, 0.75, high + 0.75, high + 1.9, 0.02, 0.1, Finish("limewash", 0xC9C4B4))
            glyph(m, f, 0, high + 0.9, 0.82, Finish("limewash", 0x3B4A55), 0.1)
        for k in range(3):
            m.lathe(s * w / 4, -3.4 + 3.4 * k, [(0.34, high + 2.9), (0.30, high + 3.45), (0.42, high + 3.5), (0.42, high + 3.75), (0.58, high + 3.78), (0, high + 4.1)], OLD_IRON, 12)
    # The platform with its worn edge, steps, and what waits on it and before it.
    for k in range(9):
        x = -12.6 + 3.15 * k
        m.slab(rect(x, front - 0.75, 3.12, 1.5), 0, 0.42 + 0.02 * m.random.random(), tone(m, CASTING, 0.12), tone(m, Finish("cast", 0xA5A195), 0.12))
        m.box(x, front - 1.52, 0.30, 3.1, 0.05, 0.12, OLD_IRON)
    for x in (-4.7, 9.4):
        m.box(x, front - 1.75, 0, 1.3, 0.42, 0.21, dressed)
    for x, h, turn in ((-9.2, 0.9, 8), (-8.1, 0.6, -12), (0.2, 0.7, 4)):
        crate(m, x, front - 0.75, 0.43, 0.95, 0.85, h, turn)
    for x, y, paint in ((4.6, -0.62, OLD_BLUE), (5.25, -0.72, OLD_RED), (4.95, -1.1, OLD_GREEN)):
        drum(m, x, front + y, 0.43, tone(m, paint, 0.12))
    z = pallet(m, -12.3, front - 0.76, 0.43, 3)
    pallet(m, -12.28, front - 0.74, z, -4)
    m.box(0, d / 2 + 0.6, 0, 0.9, 0.8, 0.8, BROWN_PLANK)
    for u in spread(3, 14.0, 0.6):
        # Lamps with enamel hoods over the doors.
        x = u + 2.2
        m.tube([(x, front, 5.35), (x, front - 0.55, 5.60), (x, front - 0.75, 5.42)], 0.02, OLD_IRON, 5)
        m.lathe(x, front - 0.75, [(0.24, 5.22), (0.10, 5.36), (0.04, 5.44)], OLD_GREEN, 12)
        m.lathe(x, front - 0.75, [(0, 5.12), (0.06, 5.16), (0.06, 5.26)], Finish("lamp", 0xFFE1B0), 8)


# Terminals. Their front looks at the town.


ALUMINIUM = Finish("metal", 0xB4BABD)
SOFFIT = Finish("slat", 0xB08D66)


def bays(m, f, us, low, tops, finish, bar=0.07, rails=(3.0,), out=0.1):
    """A glass wall under a roof that bends: `tops` are its heights at `us`. The panes
    lie back in a dark seal between bars, and every third bar carries the wall."""
    deep, foot = -0.10, low + 0.26
    levels = [foot, *rails]
    for k, (a, b) in enumerate(zip(us, us[1:])):
        for j, v in enumerate(levels):
            over = levels[j + 1] if j + 1 < len(levels) else None
            left, right = (min(t, over) if over else t for t in (tops[k], tops[k + 1]))
            if max(left, right) - v < 0.05:
                continue
            shape = [(a, v), (b, v), (b, max(right, v)), (a, max(left, v))]
            m.pane(f, [q for i, q in enumerate(shape) if q != shape[i - 1]], deep)
    m.bar(f, us[0], us[-1], low, foot, deep, 0.07, GRANITE, under=False)
    for k, (u, top) in enumerate(zip(us, tops)):
        strong = k % 3 == 0 or k == len(us) - 1
        wide, reach = (bar, out + 0.14) if strong else (bar * 0.55, out)
        m.bar(f, u - wide - 0.025, u + wide + 0.025, foot, top, deep, deep + 0.03, BLACK, ends=False, under=False)
        m.bar(f, u - wide, u + wide, low, top, deep, reach, finish, under=False)
    for v in rails:
        m.bar(f, us[0], us[-1], v - 0.075, v + 0.075, deep, deep + 0.03, BLACK, ends=False)
        m.bar(f, us[0], us[-1], v - 0.045, v + 0.045, deep, out * 0.7, finish, ends=False)


def sunshade(m, f, spans, v, reach=0.85, finish=ALUMINIUM):
    """Blades on brackets that keep the high sun off a glass wall."""
    for a, b in spans:
        count = max(1, round((b - a) / 2))
        for k in range(count + 1):
            u = a + (b - a) * k / count
            m.bar(f, u - 0.02, u + 0.02, v - 0.03, v + 0.10, 0.0, reach, finish)
        for k in range(5):
            n = 0.20 + (reach - 0.22) * k / 4
            q = [f.at(u, v + 0.10 + up, n + d) for u, d, up in ((a, 0, 0), (b, 0, 0), (b, 0.10, 0.05), (a, 0.10, 0.05))]
            m.face(q[::-1], finish)
            m.face(q, finish)
        m.bar(f, a, b, v + 0.02, v + 0.14, reach - 0.02, reach + 0.03, finish)


def sheets(xs, y0, y1, height, thick, ts=(0, 0.25, 0.5, 0.75, 1)):
    """How high the flat pieces of a roof as in `shell` really are at a place."""

    def at(x, y):
        t = (y - y0) / (y1 - y0)
        i = max(0, min(len(xs) - 2, sum(x >= q for q in xs) - 1))
        j = max(0, min(len(ts) - 2, sum(t >= q for q in ts) - 1))
        a, b = (x - xs[i]) / (xs[i + 1] - xs[i]), (t - ts[j]) / (ts[j + 1] - ts[j])
        low, high = (height(xs[i], q) * (1 - a) + height(xs[i + 1], q) * a for q in (ts[j], ts[j + 1]))
        return low * (1 - b) + high * b + thick

    return at


def seams(m, xs, y0, y1, z, step=0.62, finish=METAL, ts=(0, 0.25, 0.5, 0.75, 1), rim=0.5):
    """The upright folds between the sheets of a roof. `z` is from `sheets`."""

    def at(x, t, up):
        y = min(max(y0 + (y1 - y0) * t, y0 + rim), y1 - rim)
        return Vector((x, y, z(x, y) + up))

    count = round((xs[-1] - xs[0]) / step)
    for k in range(1, count):
        x = xs[0] + (xs[-1] - xs[0]) * k / count
        for t, q in zip(ts, ts[1:]):
            for s in (-1, 1):
                toward(m, [at(x + s * 0.028, t, 0), at(x + s * 0.028, q, 0), at(x, q, 0.065), at(x, t, 0.065)], finish, (s, 0, 0.6))


def skylight(m, x, y, w, d, z):
    """A window in a roof, on a kerb of metal. `z` gives the heights of the roof."""
    corners = rect(x, y, w, d)
    ring = lambda grow, up: [(a + math.copysign(grow, a - x), b + math.copysign(grow, b - y), z(a, b) + up) for a, b in corners]
    low, high = ring(0.10, -0.05), ring(0.0, 0.30)
    for k in range(4):
        j = (k + 1) % 4
        m.face([low[k], low[j], high[j], high[k]], ALUMINIUM)
    m.face(ring(-0.09, 0.335), Finish(GLASS), [(0, 0), (1, 0), (1, 1), (0, 1)], (m.random.random(), 0.1, 0.1))
    m.face(high, ALUMINIUM)
    for k in range(1, max(2, round(w / 1.2))):
        a = x - w / 2 + w * k / max(2, round(w / 1.2))
        p, q = (a, y - d / 2 + 0.08), (a, y + d / 2 - 0.08)
        m.tube([(*p, z(*p) + 0.345), (*q, z(*q) + 0.345)], 0.03, ALUMINIUM, 4)


def sliding_doors(m, f, u, w, high, low=0.16, n=0.0):
    """Two leaves of glass that slide apart, in a steel frame with a sensor above."""
    half = w / 2
    for s in (-1, 1):
        a, b = sorted((u + s * half, u + s * (half + 0.09)))
        m.bar(f, a, b, low, high + 0.32, n - 0.08, n + 0.14, INOX)
    m.bar(f, u - half, u + half, high, high + 0.32, n - 0.08, n + 0.16, INOX)
    m.bar(f, u - 0.16, u + 0.16, high + 0.05, high + 0.14, n + 0.16, n + 0.22, BLACK)
    m.bar(f, u - half * 0.62, u + half * 0.62, high + 0.40, high + 0.66, n - 0.02, n + 0.10, Finish("lamp", 0xEAF3F6))
    for s in (-1, 1):
        a, b = sorted((u + s * 0.012, u + s * half))
        m.pane(f, [(a, low + 0.12), (b, low + 0.12), (b, high - 0.05), (a, high - 0.05)], n + 0.02)
        for p, q in ((low + 0.02, low + 0.14), (high - 0.07, high)):
            m.bar(f, a, b, p, q, n, n + 0.06, INOX)
        for p in (a, b - 0.05):
            m.bar(f, p, p + 0.05, low + 0.02, high, n, n + 0.06, INOX)
        # A band of dots, so that nobody walks into the glass.
        for k in range(6):
            c = a + (b - a) * (k + 0.75) / 6.5
            m.bar(f, c - 0.022, c + 0.022, low + 1.05, low + 1.095, n + 0.028, n + 0.036, SNOW, ends=False, under=False)
    p = f.at(u, 0, 1.0)
    m.slab(rect(p.x, p.y, w if abs(f.at(1, 0, 0).x - f.at(0, 0, 0).x) > 0.5 else 1.5, 1.5), low, low + 0.012, Finish("felt", 0x3A3B3D), Finish("felt", 0x3A3B3D))


def trolleys(m, x, y, z, turn, count=5):
    """Carts for luggage, pushed into each other."""
    f = Frame((x, y, z), turn)
    for k in range(count):
        n = 0.24 * k
        for s in (-1, 1):
            m.tube([f.at(s * 0.24, 0.16, n + 0.85), f.at(s * 0.27, 0.16, n + 0.02), f.at(s * 0.27, 0.95, n - 0.16), f.at(s * 0.24, 1.03, n - 0.22)], 0.014, INOX, 5)
            m.lathe(*f.at(s * 0.25, 0, n + 0.02)[:2], [(0.0, z), (0.05, z + 0.02), (0.05, z + 0.09), (0, z + 0.11)], BLACK, 8)
        m.tube([f.at(-0.25, 1.03, n - 0.22), f.at(0.25, 1.03, n - 0.22)], 0.020, NAVY, 6)
        for up in (0.17, 0.42, 0.62):
            m.tube([f.at(-0.27, up, n + 0.02 - 0.18 * up), f.at(0.27, up, n + 0.02 - 0.18 * up)], 0.010, INOX, 4)
        m.lathe(*f.at(0, 0, n + 0.80)[:2], [(0.0, z), (0.05, z + 0.02), (0.05, z + 0.09), (0, z + 0.11)], BLACK, 8)


def totem(m, x, y, z, turn, tone_=NAVY):
    """An upright sign that tells where to go."""
    f = Frame((x, y, z), turn)
    m.bar(f, -0.46, 0.46, 0, 0.12, -0.14, 0.14, GRANITE, back=True)
    m.bar(f, -0.40, 0.40, 0.12, 2.75, -0.07, 0.07, Finish("metal", 0x3A4147), back=True)
    for g in (f, Frame((x, y, z), turn + 180)):
        m.bar(g, -0.40, 0.40, 2.08, 2.75, 0.07, 0.085, tone_)
        glyph(m, g, -0.17, 2.22, 0.36, SNOW, 0.085)
        glyph(m, g, 0.21, 2.28, 0.22, SNOW, 0.085)
        for k in range(6):
            v = 1.80 - 0.24 * k
            m.bar(g, -0.31, -0.19, v - 0.06, v + 0.06, 0.07, 0.08, (GOLD, SNOW, SNOW)[k % 3])
            m.bar(g, -0.12, 0.08 + 0.22 * m.random.random(), v + 0.005, v + 0.045, 0.07, 0.078, SNOW)
            m.bar(g, -0.12, 0.0 + 0.2 * m.random.random(), v - 0.05, v - 0.025, 0.07, 0.078, Finish("metal", 0x9AA1A5))


def bollards(m, xs, y, z):
    for x in xs:
        m.lathe(x, y, [(0.075, z), (0.075, z + 0.78), (0.055, z + 0.84), (0, z + 0.86)], INOX, 12)
        m.lathe(x, y, [(0.078, z + 0.60), (0.078, z + 0.68)], BLACK, 12)


def flagpole(m, x, y, z, high, cloth):
    m.lathe(x, y, [(0.20, z), (0.20, z + 0.06), (0.09, z + 0.10), (0.055, z + 0.6), (0.032, z + high), (0.07, z + high + 0.03), (0.07, z + high + 0.10), (0, z + high + 0.14)], ALUMINIUM, 10)
    f = Frame((x, y, 0), 0)
    m.cloth(f, 0.05, 1.75, z + high - 1.25, z + high - 0.12, cloth, "flag", step=0.3)


def before_the_hall(m, xs, y=-9.35, z=0.16):
    """What stands on the pavement before any terminal: bollards along the kerb, a strip
    that feet can feel, bins and carts for luggage. `xs` are where people go in."""
    a, b = xs
    m.box((a + b) / 2, y + 0.55, z, b - a, 0.32, 0.012, Finish("lines", 0xB99140))
    count = round((b - a) / 1.7)
    bollards(m, [a + (b - a) * k / count for k in range(count + 1)], y, z)


def shell(m, xs, y0, y1, height, top, under, thick=0.35, lip=None):
    """A roof that bends along the hall: `height(x, t)` with `t` from 0 at the
    front to 1 at the back."""
    ts = (0, 0.25, 0.5, 0.75, 1)
    at = lambda x, t, up: Vector((x, y0 + (y1 - y0) * t, height(x, t) + up))
    lip = lip or under
    # A drip edge of metal goes round the top of the rim, and a gutter lies behind it.
    for t, s in ((0, -1), (1, 1)):
        path = [at(x, t, thick) for x in xs]
        for a, b in zip(path, path[1:]):
            out = Vector((0, s * 0.05, 0))
            toward(m, [a + out - UP * 0.10, b + out - UP * 0.10, b + out + UP * 0.05, a + out + UP * 0.05], ALUMINIUM, (0, s, 0))
            toward(m, [a + out + UP * 0.05, b + out + UP * 0.05, b - out * 3 + UP * 0.05, a - out * 3 + UP * 0.05], ALUMINIUM, UP)
            toward(m, [a - out * 3 + UP * 0.012, b - out * 3 + UP * 0.012, b - out * 9 + UP * 0.012, a - out * 9 + UP * 0.012], BLACK, UP)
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
    shell(m, xs, -9.4, 9.4, height, METAL, SOFFIT, 0.4, SNOW)
    on_roof = sheets(xs, -9.4, 9.4, height, 0.4)
    seams(m, xs, -9.4, 9.4, on_roof)
    for k in range(6):
        for s in (-1, 1):
            skylight(m, x0 - 14.0 + 5.6 * k, s * 4.4, 3.4, 1.7, on_roof)
    for k in range(7):
        # Vents along the hollow in the middle, where the rain runs off.
        x = x0 - 16.8 + 5.6 * k
        m.lathe(x, 0, [(0.26, on_roof(x, 0) - 0.05), (0.26, on_roof(x, 0) + 0.34), (0.38, on_roof(x, 0) + 0.36), (0.38, on_roof(x, 0) + 0.50), (0, on_roof(x, 0) + 0.62)], ALUMINIUM, 12)
    # Lamps in the eaves.
    for s in (-1, 1):
        for k in range(17):
            x = x0 - 19.2 + 2.4 * k
            z = height(x, 0.5 + s * 8.6 / 18.8)
            m.lathe(x, s * 8.6, [(0.11, z), (0.11, z - 0.03)], INOX, 10)
            m.lathe(x, s * 8.6, [(0, z - 0.032), (0.085, z - 0.03)], Finish("lamp", 0xFFE6BE), 10)
    m.hall = (7.6, 12.0)
    m.core(x0, 0, w - 7.0, d - 5.0, 0.16, 5.2)
    m.far[-1] = ("wall", x0, 0, w, d, 0, 7.4)
    count = 20
    us = [-half + w * k / count for k in range(count + 1)]
    for s, f in ((-1, Frame((x0, -d / 2, 0), 0)), (1, Frame((x0, d / 2, 0), 180))):
        t = 0.5 + s * d / 2 / 18.8
        tops = [height(x0 + (u if s < 0 else -u), t) for u in us]
        bays(m, f, us, 0.16, tops, ALUMINIUM, rails=(3.2, 6.0))
        # The floor of the gallery shows as a band of panels.
        m.bar(f, -half, half, 4.36, 4.74, -0.09, 0.02, Finish("panel", 0xC4C6C2), ends=False)
        sunshade(m, f, ((-half, -5.6), (5.6, half)) if s < 0 else ((-half, half),), 3.26)
    for s, f in ((-1, Frame((x0 - half, 0, 0), -90)), (1, Frame((x0 + half, 0, 0), 90))):
        us2 = [-d / 2 + d * k / 6 for k in range(7)]
        tops = [height(x0 + s * half, 0.5 + s * u / 18.8) for u in us2]
        bays(m, f, us2, 0.16, tops, ALUMINIUM, rails=(3.2, 6.0))
        m.bar(f, -d / 2, d / 2, 4.36, 4.74, -0.09, 0.02, Finish("panel", 0xC4C6C2), ends=False)
    # Columns that fork under the eaves.
    for s in (-1, 1):
        for k in range(6):
            x = x0 - 17.5 + 7 * k
            m.lathe(x, s * 7.6, [(0.34, 0.16), (0.34, 0.24), (0.22, 0.27), (0.20, 0.34), (0.20, 4.40), (0.27, 4.44), (0.27, 4.60), (0, 4.62)], SNOW, 14)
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
    # A line of gold along its edge, and lamps under it.
    for v in (4.58, 5.98):
        m.bar(f, -4.9, 4.9, v, v + 0.05, 1.9, 1.925, GOLD, ends=False)
    for u in (-3.6, -1.2, 1.2, 3.6):
        m.bar(f, u - 0.35, u + 0.35, 4.47, 4.5, 0.7, 1.1, Finish("lamp", 0xFFE6BE))
    for u in (-2.75, 0, 2.75):
        sliding_doors(m, f, u, 2.1, 2.7, n=0.06)
    m.hall = None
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
    before_the_hall(m, (-9.6, 2.8))
    trolleys(m, 4.6, -7.4, 0.16, 90)
    trolleys(m, 4.6, -8.2, 0.16, 90, 4)
    totem(m, -10.8, -8.4, 0.16, 0, red)
    for x in (-8.9, 8.8):
        bin_(m, x, -7.9, OLD_GREEN, 0.16)
    for k, cloth in enumerate((NAVY, RED, NAVY)):
        flagpole(m, 16.4 + 1.9 * k, -8.7, 0.16, 8.6, cloth)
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
    m.hall = (7.4, d)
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
        slope = lambda t, s, y, up: Vector((x + s * w / 2 * (1 - t), y, wall + rise * t + up))
        for s in (-1, 1):
            # Folds from the ridge to the gutter, and the ends of rafters under the eaves.
            for k_ in range(28):
                y = -run + 2 * run * (k_ + 0.5) / 28
                for e in (-1, 1):
                    toward(m, [slope(0.02, s, y + e * 0.03, 0.22), slope(1, s, y + e * 0.03, 0.22), slope(1, s, y, 0.30), slope(0.02, s, y, 0.30)], dark, (0, e, 0.5))
            for e in (-1, 1):
                for j in range(9):
                    t = 0.06 + 0.88 * j / 8
                    a, b = slope(t, s, e * (d / 2), -0.10), slope(t, s, e * (run - 0.12), -0.10)
                    m.tube([a, b], 0.055, timber, 4)
        m.tube([(x, -run, wall + rise + 0.24), (x, run, wall + rise + 0.24)], 0.13, dark, 8)
        for e in (-1, 1):
            # A board of timber under the edge of the gable.
            for s in (-1, 1):
                q = [slope(0, s, e * (run + 0.02), 0.20), slope(1, s, e * (run + 0.02), 0.20), slope(1, s, e * (run + 0.02), -0.16), slope(0, s, e * (run + 0.02), -0.16)]
                toward(m, q, timber, (0, e, 0))
    for k in range(6):
        # Gutters in the valleys, with chains that lead the rain down.
        x = (k - 2.5) * w
        m.tube([(x, -run, wall + 0.24), (x, run, wall + 0.24)], 0.12, OLD_IRON, 8)
        for e in (-1, 1):
            m.tube([(x, e * (run - 0.05), wall + 0.1), (x, e * (run - 0.05), 0.3)], 0.022, OLD_IRON, 5)
            for j in range(12):
                m.lathe(x, e * (run - 0.05), [(0.02, 0.45 + 0.33 * j), (0.055, 0.56 + 0.33 * j), (0.05, 0.57 + 0.33 * j)], OLD_IRON, 8)
            m.cylinder(x, e * (run - 0.05), 0.16, 0.30, 0.28, GREY_STONE, 14)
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
    for u in (-1.35, 1.35):
        sliding_doors(m, f, u, 2.1, 2.3, n=0.05)
    m.hall = None
    for u in (-2.9, 2.9):
        # A paper lantern beside the way in.
        q = f.at(u, 0, 2.62)
        m.lathe(q.x, q.y, [(0.10, 2.22), (0.20, 2.32), (0.23, 2.52), (0.20, 2.74), (0.10, 2.84)], Finish("lamp", 0xF6E3BC), 14)
        for v in (2.17, 2.84):
            m.lathe(q.x, q.y, [(0.11, v), (0.11, v + 0.05), (0, v + 0.06)], BLACK, 12)
        m.tube([(q.x, q.y, 2.9), (q.x, q.y, 3.32)], 0.012, BLACK, 4)
    before_the_hall(m, (-5.6, 5.6))
    trolleys(m, 5.0, -7.5, 0.16, 90)
    totem(m, -4.6, -8.3, 0.16, 0)
    bin_(m, 6.9, -7.6, OLD_GREEN, 0.16)
    m.planter(-9, -8.7, 0.16, 5.0, 1.1, 0.45, GRANITE)
    m.planter(10, -8.7, 0.16, 5.0, 1.1, 0.45, GRANITE)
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
        for j in range(steps):
            q = [a[j], b[j], b[j + 1], a[j + 1]]
            way = (0, -math.cos(math.pi * (j + 0.5) / steps), math.sin(math.pi * (j + 0.5) / steps) + 0.05)
            if 4 <= j < 10:
                toward(m, q, METAL, way)
                continue
            # Places in the hall, which run the other way at the back.
            side = 1 if j < 4 else -1
            m.face(q if side > 0 else q[::-1], Finish(HALL), [(side * p.x, p.z) for p in (q if side > 0 else q[::-1])], (m.random.random(), 7.4 / 16, 14 / 32))
    for i, x in enumerate(xs):
        if i % 2 == 0 or i == len(xs) - 1:
            m.tube(rib(x, 0.12), 0.16, SNOW, 8)
        else:
            m.tube(rib(x, 0.05), 0.045, ALUMINIUM, 5)
    for i in range(3 * (len(xs) - 1)):
        # Folds between the sheets on the crown.
        ring = rib(xs[0] + (xs[-1] - xs[0]) * (i + 0.5) / (3 * (len(xs) - 1)), 0.02)[4:11]
        m.tube(ring, 0.028, METAL, 4)
    m.hall = (7.4, 14.0)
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
        sliding_doors(m, f, u, 2.2, 2.6, n=-0.3)
    m.hall = None
    before_the_hall(m, (1.2, 13.0))
    trolleys(m, 14.4, -8.4, 0.16, 90)
    totem(m, -0.6, -8.7, 0.16, 0, blue)
    bin_(m, 15.8, -8.4, OLD_GREEN, 0.16)
    for k, cloth in enumerate((SNOW, blue, SNOW)):
        flagpole(m, -10.4 + 1.9 * k, -9.0, 0.16, 8.6, cloth)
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
    m.hall = (8.6, md)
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
    m.hall = None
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
    before_the_hall(m, (-7.0, 7.0))
    trolleys(m, 8.6, -7.6, 0.16, 90)
    totem(m, -9.4, -8.2, 0.16, 0, green)
    bin_(m, 11.0, -7.9, OLD_GREEN, 0.16)
    for x, y, turn in ((-3.2, -8.8, 190), (1.8, -9.0, 150), (12.0, -7.6, 200), (-9.8, 8.6, 0)):
        m.mark("person stand", x, y, 0.16, turn)


DESIGNS = [
    china_terminal,
    japan_terminal,
    korea_terminal,
    singapore_terminal,
    harbour_edge,
    harbour_wharf,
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
    harbour_yard_gate,
    harbour_yard_entry,
    harbour_yard_lane,
    harbour_yard_mouth,
    harbour_yard_bays,
    harbour_route,
    harbour_garden,
    harbour_lawn,
    harbour_rail,
    harbour_fence,
    harbour_tree,
    harbour_crane,
    harbour_stack,
    harbour_pile,
    harbour_shed,
    harbour_mast,
    harbour_stacker,
]
