"""The harbour where a town begins: a quay in pieces that the client lines up
along the shore, a passenger terminal for each country, a lighthouse, cranes,
sheds and ships.

The quay and what stands on it is level at zero, and the quay goes down to
`FOOT`. Ships float at zero. The front of a quay, a crane and a ship's berth
looks out to sea. The front of a terminal looks at the town. A design here may
be larger than a lot: `sized` says how large, and it lies evenly about zero."""
from details import *
from grounds import bench, lamp

FOOT = -7.0
GRANITE = Finish("granite", 0xB9B6AE)
SLABS = Finish("concrete", 0xC2BFB6)
FLAGS = Finish("paving", 0xCFC7B6)
WARM = Finish("paving", 0xC4A78C)
RUBBER = Finish("smooth", 0x22262A)
SAFETY = Finish("smooth", 0xE8B62E)
ROCK = Finish("cast", 0x9A978E)
SHIP_RED = Finish("smooth", 0x9E3428)
SNOW = Finish("smooth", 0xF4F3EE)
NAVY = Finish("smooth", 0x1F3A5C)
ORANGE = Finish("smooth", 0xE8702A)
TEAK = Finish("wood", 0xA8845C)
VERMILION = Finish("smooth", 0xCF4430)
METAL = Finish("seam", 0xBFC9CC)
CONTAINERS = [Finish("corrugated", c) for c in (0xB23A2E, 0x2D5F93, 0x3E7F5E, 0xD0772F, 0xD9DBD8, 0x6FA9C4, 0x7A3B34, 0xC9A23B)]


def sized(w, d):
    """How large a design may be, in metres along the shore and across it."""

    def note(design):
        design.size = (w, d)
        return design

    return note


def toward(m, points, finish, way, **rest):
    """A face that is seen from `way`, whatever the order of its corners."""
    points = [Vector(p) for p in points]
    normal = Vector((0, 0, 0))
    for a, b in zip(points, points[1:] + points[:1]):
        normal += a.cross(b)
    m.face(points if normal.dot(Vector(way)) >= 0 else points[::-1], finish, **rest)


# The quay


def pier(m, top, low=FOOT):
    """The walls of a piece of quay, 16 by 8 m. Each piece brings its own top."""
    m.slab(rect(0, 0, 16, 8), low, top, SLABS)
    m.far.append(("roof", 0, 0, 16, 8, low, 0))


def flat(m, x0, x1, y0, y1, finish, z=0.0):
    m.face([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], finish)


@sized(16, 8)
def harbour_edge(m):
    """Where ships lie: a granite edge with bollards, fenders and a ladder."""
    m.slab(rect(0, 0.2, 16, 7.6), FOOT, -0.7, SLABS)
    m.slab(rect(0, 0, 16, 8), -0.7, 0, GRANITE, None, GRANITE)
    m.far.append(("roof", 0, 0, 16, 8, FOOT, 0))
    flat(m, -8, 8, -4, -3.1, GRANITE)
    flat(m, -8, 8, -3.1, -2.95, SAFETY)
    flat(m, -8, 8, -2.95, 4, SLABS)
    for x in (-4, 4):
        m.lathe(x, -3.45, [(0.34, 0), (0.24, 0.1), (0.2, 0.42), (0.36, 0.52), (0.34, 0.66), (0, 0.72)], RUBBER, 12)
    for x in (-6.4, -2.0, 2.0, 6.4):
        m.box(x, -3.79, -3.4, 0.5, 0.38, 2.6, RUBBER)
    for s in (-0.22, 0.22):
        m.box(0 + s, -3.72, -3.6, 0.06, 0.06, 2.9, SAFETY)
    for k in range(8):
        m.box(0, -3.72, -3.5 + 0.35 * k, 0.4, 0.05, 0.05, SAFETY)


@sized(16, 8)
def harbour_deck(m):
    """Paving for people, with a warm band through it."""
    pier(m, 0)
    flat(m, -8, 8, -4, -0.8, FLAGS)
    flat(m, -8, 8, -0.8, 0.8, WARM)
    flat(m, -8, 8, 0.8, 4, FLAGS)


@sized(16, 8)
def harbour_yard(m):
    """Concrete for cargo, with yellow lines and a drain."""
    pier(m, 0)
    flat(m, -8, 8, -4, 4, Finish("concrete", 0xA9A79F))
    for x in (-7.2, 0.0, 7.2):
        m.box(x, 0, 0, 0.14, 7.0, 0.012, SAFETY)
    m.box(-3.6, 0, 0, 0.3, 7.6, 0.02, DARK)


@sized(16, 8)
def harbour_steps(m):
    """Wide steps down to the street, between beds."""
    pier(m, -1.5)
    drop, tread = 1.44, 0.375
    flat(m, -8, 8, -0.8, 4, FLAGS)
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
        m.slab(rect(s * (LANE + STREET) / 2, 0, STREET - LANE, 8), 0, 0.12, GRANITE, WARM)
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


@sized(17, 44)
def harbour_crane(m):
    """A gantry crane that reaches over the ships. Its rails lie at 0 and 12 m."""
    paint, white = VERMILION, SNOW
    half, sea, land, portal, boom = 6.4, 0.0, 12.0, 11.5, 24.0
    for y in (sea, land):
        m.box(0, y, 0, 16.6, 0.16, 0.1, STEEL)
        for s in (-1, 1):
            m.box(s * half, y, 0.55, 3.6, 0.9, 0.75, paint)
            for x in (-1.2, -0.4, 0.4, 1.2):
                m.tube([(s * half + x, y - 0.22, 0.36), (s * half + x, y + 0.22, 0.36)], 0.27, DARK, 10)
            m.box(s * half, y, 1.3, 1.0, 1.0, portal - 1.3, paint)
        m.box(0, y, 2.6, 2 * half - 1.0, 0.8, 0.9, paint)
        m.box(0, y, portal, 2 * half + 1.2, 1.1, 1.5, paint)
        for s in (-1, 1):
            m.box(s * half, y, portal + 1.5, 0.9, 0.9, boom - portal - 1.5, paint)
        m.box(0, y, boom - 1.5, 2 * half - 0.9, 0.7, 1.0, paint)
    for s in (-1, 1):
        x = s * half
        m.box(x, (sea + land) / 2, portal + 0.1, 0.8, land - sea - 1.1, 1.2, paint)
        m.tube([(x, sea + 0.4, portal + 1.4), (x, land - 0.4, boom - 1.4)], 0.24, paint, 8)
        # Girders of the boom.
        m.box(s * 1.7, 0, boom, 0.7, 43.8, 1.5, paint)
    for k in range(15):
        y = -21.6 + 3.08 * k
        m.box(0, y, boom + 0.2, 2.7, 0.35, 0.5, paint)
    for y in (sea, land):
        m.box(0, y, boom - 0.55, 2 * half + 0.9, 0.8, 0.54, paint)
    # The mast and its stays.
    top = 36.0
    for s in (-1, 1):
        m.tube([(s * 2.4, sea, boom + 1.5), (s * 0.9, sea + 1.6, top)], 0.32, paint, 8)
        m.tube([(s * 2.4, land, boom + 1.5), (s * 0.9, sea + 1.9, top)], 0.26, paint, 8)
        for y in (-20.5, -11.0, 20.5):
            m.tube([(s * 0.9, sea + 1.7, top - 0.2), (s * 1.7, y, boom + 1.5)], 0.09, white, 6)
    m.box(0, sea + 1.7, top - 0.3, 2.6, 0.9, 0.7, paint)
    m.tube([(0, sea + 1.7, top + 0.3), (0, sea + 1.7, top + 2.0)], 0.06, white, 6)
    m.blob(0, sea + 1.7, top + 2.05, 0.2, RED, 1, 1)
    # Machine house, cabin and a box on its way.
    m.cladding = "panel"
    m.box(0, 16.4, boom + 1.52, 5.4, 6.0, 3.0, white, STEEL)
    for f in sides(0, 16.4, 5.4, 6.0):
        for u in spread(3, f.half, 0.5):
            m.bar(f, u - 0.5, u + 0.5, boom + 2.4, boom + 3.4, 0, 0.05, STEEL)
    m.box(1.7, -7.0, boom - 0.5, 4.4, 3.2, 0.42, DARK)
    m.box(0.9, -4.4, boom - 2.9, 1.9, 2.0, 2.3, white)
    for f in sides(0.9, -4.4, 1.9, 2.0):
        m.glazing(f, -f.half * 0.86, f.half * 0.86, boom - 2.5, boom - 1.1, 0.03, 2, 1, DARK)
    drop = 14.0
    for x in (-2.4, 2.4):
        for y in (-7.8, -6.4):
            m.tube([(x * 0.8, y, boom - 0.5), (x, y, drop + 0.3)], 0.035, DARK, 4)
    m.box(0, -7.1, drop, 6.1, 2.3, 0.35, SAFETY)
    container(m, 0, -7.1, drop - 2.62, CONTAINERS[1])
    # Stairs up one leg.
    for k in range(4):
        z = 1.4 + 2.55 * k
        a, b = (land + 0.8, land + 3.2)[:: 1 if k % 2 else -1]
        m.tube([(half + 0.75, a, z), (half + 0.75, b, z + 2.4)], 0.09, white, 5)
        m.tube([(half + 1.35, a, z), (half + 1.35, b, z + 2.4)], 0.09, white, 5)
        m.box(half + 1.05, land + 2.0, z + 2.38, 0.9, 3.0, 0.08, STEEL)
    m.far.append(("wall", 0, 0, 13.6, 0.9, 0, boom))
    m.far.append(("wall", 0, 12, 13.6, 0.9, 0, boom))
    m.far.append(("roof", 0, 0, 4.0, 43.8, boom, boom + 1.5))
    m.far.append(("wall", 0, 1.6, 2.4, 1.4, boom + 1.5, top))


def container(m, x, y, z, finish, along="x"):
    """Six metres of steel, with doors at one end."""
    w, d, h = 6.06, 2.44, 2.59
    w, d = (w, d) if along == "x" else (d, w)
    m.box(x, y, z + 0.05, w - 0.08, d - 0.08, h - 0.1, finish)
    frame = Finish("smooth", finish.colour)
    for a in (-1, 1):
        for b in (-1, 1):
            m.box(x + a * (w / 2 - 0.08), y + b * (d / 2 - 0.08), z, 0.16, 0.16, h, frame)
    for f in sides(x, y, w, d):
        for v in (0.0, h - 0.14):
            m.bar(f, -f.half + 0.16, f.half - 0.16, z + v, z + v + 0.14, -0.08, -0.01, frame, ends=False)
        if f.half < 1.5:
            for u in (-0.55, -0.2, 0.2, 0.55):
                m.bar(f, u - 0.03, u + 0.03, z + 0.2, z + h - 0.2, -0.05, 0.03, INOX)


@sized(13, 8)
def harbour_stack(m):
    """Containers in rows, higher in the middle."""
    heights = ((3, 2), (4, 3), (2, 3))
    last = None
    for row, pair in enumerate(heights):
        for k, count in enumerate(pair):
            for level in range(count):
                tone = m.random.choice([c for c in CONTAINERS if c != last])
                last = tone
                container(m, -3.2 + 6.4 * k, -2.64 + 2.64 * row, level * 2.6, tone)
    m.far.append(("wall", -3.2, 0, 6.1, 7.7, 0, 7.8))
    m.far.append(("wall", 3.2, 0, 6.1, 7.7, 0, 6.9))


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


# Ships


def hull(m, stations, draught, bottom, side, band, deck, line=0.35):
    """A hull through `[(x, half width at the water, half width and height of
    the deck), ...]` from the stern to the bow."""
    keel = -draught
    rows = []
    for x, water, wide, high in stations:
        low = max(0.05, water * 0.72)
        split = high - 0.55
        mid = lambda z: water + (wide - water) * (z - line) / (high - line)
        rows.append([(x, 0.0, keel), (x, low, keel + 0.12), (x, water * 0.97, -draught * 0.45), (x, water, line), (x, mid(split), split), (x, wide, high)])
    for a, b in zip(rows, rows[1:]):
        for k in range(5):
            finish = bottom if k < 3 else side if k == 3 else band
            for s in (-1, 1):
                quad = [(p[0], s * p[1], p[2]) for p in (a[k], b[k], b[k + 1], a[k + 1])]
                toward(m, quad, finish, (0, s, -0.6 if k == 0 else 0.0))
        toward(m, [(a[5][0], -a[5][1], a[5][2]), (a[5][0], a[5][1], a[5][2]), (b[5][0], b[5][1], b[5][2]), (b[5][0], -b[5][1], b[5][2])], deck, (0, 0, 1))
    for row, way in ((rows[0], -1), (rows[-1], 1)):
        for k in range(1, 5):
            finish = bottom if k < 3 else side if k == 3 else band
            quad = [(p[0], s * p[1], p[2]) for p, s in ((row[k], -1), (row[k], 1), (row[k + 1], 1), (row[k + 1], -1))]
            toward(m, quad, finish, (way, 0, 0))


def cabin(m, outline_, z, high, wall, glass, over=0.25, roof=None, cols=None, gap=0.5):
    """A storey of a ship: a wall with a band of windows and a deck over it."""
    low, up = z + high * 0.36, z + high * 0.8
    m.slab(outline_, z, low, wall)
    m.slab(outline_, up, z + high, wall)
    for f in edges(outline_):
        if f.half < 0.6:
            m.wall(f, -f.half, f.half, low, up, wall)
            continue
        count = cols(f) if cols else max(1, round(2 * f.half / 1.7))
        a = f.half - min(gap, f.half * 0.25)
        for u0, u1 in ((-f.half, -a), (a, f.half)):
            m.wall(f, u0, u1, low, up, wall)
        m.glazing(f, -a, a, low, up, -0.06, count, 1, glass, 0.22, 0.06, rooms=max(1, count // 2))
    lid = offset(outline_, over)
    m.slab(lid, z + high, z + high + 0.14, SNOW, roof or Finish("smooth", 0x7F8D86), SNOW)


def lifeboat(m, x, y, z):
    s = 1 if y > 0 else -1
    profile = [(-1.9, 0.12), (-1.4, 0.55), (0, 0.72), (1.4, 0.55), (1.9, 0.12)]
    for (a, r), (b, t) in zip(profile, profile[1:]):
        ring = lambda c, q: [(x + c, y + q * math.cos(k * math.pi / 4), z + 0.75 * q * math.sin(k * math.pi / 4)) for k in range(8)]
        p, o = ring(a, r), ring(b, t)
        for k in range(8):
            j = (k + 1) % 8
            way = (0, math.cos((k + 0.5) * math.pi / 4), math.sin((k + 0.5) * math.pi / 4))
            toward(m, [p[k], p[j], o[j], o[k]], ORANGE, way)
    for a in (-1.2, 1.2):
        m.tube([(x + a, y - s * 1.0, z - 0.8), (x + a, y - s * 0.6, z + 1.0), (x + a, y, z + 1.0), (x + a, y, z + 0.4)], 0.06, SNOW, 5)


@sized(54, 11)
def ferry(m):
    """The ship that brought the first families: three white decks and a red
    funnel."""
    line = [(-26, 3.6, 4.6, 3.1), (-24, 4.3, 5.0, 3.1), (-14, 5.0, 5.2, 3.0), (4, 5.0, 5.2, 3.0), (14, 4.2, 5.0, 3.2), (20, 2.7, 4.2, 3.6), (24, 1.1, 2.6, 4.1), (26, 0.12, 0.4, 4.5)]
    hull(m, line, 2.3, SHIP_RED, SNOW, NAVY, Finish("smooth", 0x7E9088))
    red = Finish("smooth", 0xC93A2E)
    # A red line along the side.
    for s in (-1, 1):
        for (x, w, b, z), (x1, w1, b1, z1) in zip(line, line[1:]):
            f = lambda a, wide, water, high, v: (a, s * (water + (wide - water) * (v - 0.35) / (high - 0.35) + 0.03), v)
            quad = [f(x, b, w, z, 1.3), f(x1, b1, w1, z1, 1.3), f(x1, b1, w1, z1, 1.6), f(x, b, w, z, 1.6)]
            toward(m, quad, red, (0, s, 0))
    prow = lambda x0, x1, w, nose: [(x0, -w), (x1 - nose, -w), (x1, -w * 0.45), (x1, w * 0.45), (x1 - nose, w), (x0, w)]
    cabin(m, prow(-23.0, 17.5, 4.5, 3.5), 3.02, 2.5, SNOW, NAVY, 0.3)
    cabin(m, prow(-20.0, 14.5, 4.2, 3.0), 5.66, 2.4, SNOW, NAVY, 0.3)
    m.slab(prow(-14.0, 11.0, 3.4, 2.4), 8.2, 8.5, SNOW)
    cabin(m, prow(2.0, 11.4, 3.5, 2.0), 8.2, 2.3, SNOW, DARK, 0.35, cols=lambda f: max(1, round(f.half * 2)))
    for s in (-1, 1):
        # Bridge wings, boats and rails.
        m.box(8.6, s * 4.3, 8.2, 2.0, 1.9, 0.16, SNOW)
        m.railing([(9.6, s * 3.5), (9.6, s * 5.2), (7.6, s * 5.2), (7.6, s * 3.5)], 8.36, "solid", SNOW, 0.9)
        for x in (-15.5, -10.4, -5.3):
            lifeboat(m, x, s * 4.35, 9.35)
        m.railing([(1.6, s * 4.3), (-20.0, s * 4.3)], 8.2, "bars", SNOW, 1.0)
        m.railing([(17.0, s * 4.7), (20.0, s * 4.1), (24.0, s * 2.5), (25.7, s * 0.5)], 3.6, "bars", SNOW, 1.1)
    m.railing([(-20.2, -4.3), (-20.2, 4.3)], 8.2, "bars", SNOW, 1.0)
    m.railing([(-25.8, -4.5), (-25.8, 4.5)], 3.1, "bars", SNOW, 1.0)
    # Funnel with its badge, and a mast.
    pipe = lambda z, lean, k: [(-12.0 - lean + 2.3 * k * math.cos(a), 1.35 * k * math.sin(a), z) for a in (2 * math.pi * j / 16 for j in range(16))]
    for (z, e, k, y, g, n, tone) in ((8.5, 0, 1, 10.4, 0.5, 0.96, red), (10.4, 0.5, 0.96, 11.3, 0.75, 0.94, SNOW), (11.3, 0.75, 0.94, 12.6, 1.1, 0.9, NAVY)):
        a, b = pipe(z, e, k), pipe(y, g, n)
        for j in range(16):
            i = (j + 1) % 16
            t = 2 * math.pi * (j + 0.5) / 16
            toward(m, [a[j], a[i], b[i], b[j]], tone, (math.cos(t), math.sin(t), 0))
    m.face(pipe(12.6, 1.1, 0.9), DARK)
    m.tube([(5.0, 0, 10.6), (4.4, 0, 14.8)], 0.12, SNOW, 6)
    m.box(4.7, 0, 13.0, 0.16, 3.2, 0.12, SNOW)
    m.box(4.9, 0, 11.9, 0.5, 2.2, 0.22, SNOW)
    m.cloth(Frame((-25.9, 0, 0), 90), 0.05, 1.7, 5.3, 6.4, RED, "flag", step=0.3)
    m.tube([(-25.9, 0, 3.1), (-25.9, 0, 6.5)], 0.05, SNOW, 6)
    for x in (-18.0, -16.6, 13.0):
        m.cooler(x, 0, 8.2 if x < 12 else 8.2, 1.0, 1.2, 0.8)
    m.box(22.0, 0, 3.95, 0.9, 1.4, 0.6, DARK)
    m.far.append(("wall", -1, 0, 50, 9.6, -2.3, 3.2))
    m.far.append(("wall", -3, 0, 40, 8.6, 3.2, 8.2))
    m.far.append(("wall", 6.5, 0, 9, 6.6, 8.2, 10.6))
    m.far.append(("roof", -12.4, 0, 4.4, 2.6, 8.2, 12.5))


@sized(66, 13)
def freighter(m):
    """A coaster with containers on deck and its house at the stern."""
    line = [(-32.5, 4.4, 5.6, 5.0), (-29.5, 5.6, 6.2, 4.7), (-20.5, 6.2, 6.3, 4.2), (6.5, 6.2, 6.3, 4.2), (18.5, 5.2, 6.1, 4.5), (26.5, 2.9, 4.9, 5.5), (31, 0.9, 2.6, 6.4), (32.5, 0.12, 0.7, 6.8)]
    side = Finish("smooth", 0x2F6E8F)
    hull(m, line, 3.2, SHIP_RED, side, side, Finish("smooth", 0x8C4A3A))
    wall = lambda x0, x1, w: rect((x0 + x1) / 2, 0, x1 - x0, 2 * w)
    z = 4.2
    for k in range(4):
        cabin(m, wall(-29.9 + 0.5 * k, -21.1 - 0.3 * k, 5.4 - 0.35 * k), z, 2.5, SNOW, NAVY, 0.25, cols=lambda f: max(2, round(f.half)))
        z += 2.64
    cabin(m, wall(-26.9, -22.7, 4.6), z, 2.4, SNOW, DARK, 0.3, cols=lambda f: max(2, round(f.half * 1.6)))
    for s in (-1, 1):
        m.box(-23.9, s * 5.1, z - 0.02, 1.8, 1.8, 0.16, SNOW)
        m.railing([(-23.0, s * 4.6), (-23.0, s * 6.0), (-24.8, s * 6.0), (-24.8, s * 4.6)], z + 0.14, "solid", SNOW, 0.9)
        m.railing([(19.1, s * 5.8), (26.5, s * 4.7), (30.9, s * 2.5), (32.3, s * 0.7)], 5.6, "bars", SNOW, 1.0)
    m.tube([(-24.7, 0, z + 2.5), (-24.7, 0, z + 6.2)], 0.14, SNOW, 6)
    m.box(-24.7, 0, z + 4.6, 0.16, 3.0, 0.14, SNOW)
    funnel = Finish("smooth", 0xD9A62E)
    m.box(-29.5, 0, 4.9, 2.4, 3.0, 11.2, funnel, DARK)
    m.box(-29.5, 0, 13.4, 2.5, 3.1, 1.2, NAVY)
    # Hatches and boxes on them. The load is lower toward the bow.
    last = None
    for bay in range(5):
        x = -16.3 + 6.9 * bay
        m.box(x, 0, 4.15, 6.4, 10.4, 1.05, STEEL)
        for row in range(4):
            count = (3, 3, 2, 3, 2)[bay] - (row in (0, 3) and bay in (1, 3))
            for level in range(count):
                tone = m.random.choice([c for c in CONTAINERS if c != last])
                last = tone
                container(m, x, -3.72 + 2.48 * row, 5.22 + 2.6 * level, tone)
    m.tube([(26.1, 0, 5.4), (26.1, 0, 12.4)], 0.16, SNOW, 6)
    m.box(24.1, 0, 5.2, 1.6, 3.4, 0.9, STEEL)
    m.far.append(("wall", -2, 0, 59, 12, -3.2, 4.3))
    m.far.append(("wall", -25.5, 0, 8.6, 10, 4.3, z + 2.4))
    m.far.append(("roof", -9.4, 0, 20, 9.8, 4.3, 12.5))
    m.far.append(("roof", 7.8, 0, 13, 9.8, 4.3, 11.0))


@sized(13, 4.4)
def harbour_boat(m):
    """A small fishing boat with its lamps and a flag."""
    line = [(-6.0, 1.3, 1.6, 1.35), (-4.5, 1.65, 1.9, 1.2), (0, 1.8, 2.05, 1.15), (3.4, 1.3, 1.8, 1.5), (5.2, 0.5, 1.0, 2.0), (6.0, 0.08, 0.2, 2.4)]
    blue = Finish("smooth", 0x2F6FA3)
    hull(m, line, 0.8, SHIP_RED, blue, SNOW, TEAK, 0.2)
    cabin(m, rect(-1.6, 0, 3.4, 2.4), 1.18, 2.1, SNOW, blue, 0.25, blue, cols=lambda f: max(2, round(f.half)))
    m.tube([(-1.2, 0, 3.4), (-1.2, 0, 6.4)], 0.07, SNOW, 6)
    m.tube([(3.2, 0, 1.5), (3.2, 0, 4.6)], 0.07, SNOW, 6)
    m.tube([(-1.2, 0, 5.6), (3.2, 0, 4.4)], 0.025, DARK, 4)
    for k in range(5):
        x = -0.6 + 0.75 * k
        m.blob(x, 0, 5.2 - 0.27 * (x + 1.2) - 0.05, 0.13, SAFETY, 1, 1)
    m.cloth(Frame((-5.6, 0, 0), 0), 0.05, 0.95, 2.4, 3.0, RED, "flag", step=0.3)
    m.tube([(-5.6, 0, 1.3), (-5.6, 0, 3.05)], 0.035, OAK, 5)
    for x, y, tone in ((-4.4, -0.7, ORANGE), (-4.2, 0.6, Finish("smooth", 0x3E7F5E)), (1.7, 0.7, SNOW)):
        m.box(x, y, 1.18, 0.75, 0.6, 0.45, tone)
    m.blob(1.6, -0.6, 1.4, 0.45, Finish("cast", 0x4E8F84), 0.6, 1)
    for s in (-1, 1):
        for x in (-3.0, 0.4):
            m.lathe(x, s * 2.1, [(0.0, 0.5), (0.1, 0.55), (0.1, 1.0), (0, 1.05)], RUBBER, 8)
    m.far.append(("wall", -0.4, 0, 11, 3.4, -0.8, 1.4))
    m.far.append(("roof", -1.6, 0, 3.4, 2.4, 1.4, 3.4))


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
    harbour_deck,
    harbour_yard,
    harbour_steps,
    harbour_gate,
    harbour_drive,
    harbour_loop,
    harbour_tree,
    harbour_mole,
    lighthouse,
    harbour_jetty,
    harbour_crane,
    harbour_stack,
    harbour_shed,
    ferry,
    freighter,
    harbour_boat,
]
