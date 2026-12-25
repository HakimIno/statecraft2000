"""What carries a road above the ground: girders, parapets, piers and the walls of ramps.

A road bends, climbs and has one of fifteen widths, so none of this is a whole bridge.
Girders, parapets and walls are pieces `LONG` metres long that the client's shader bends
from one place on the line of the road to the next. They run along Y and end evenly, so
that a row of them has no joint. The road lies at height zero.

A girder, a pier and an abutment are as wide as the road: the client stretches them
sideways from the width that they are drawn in. A parapet and a wall keep their shape,
and the client puts their origin on the edge of the road, which is toward -X.
"""
import math

from mathutils import Vector

from harbour import even, sized
from kit import METRES, Finish, rounded, small
from streets import far

# Metres of road that one piece carries. Matches `bridgework.rs`.
LONG = 4.0
# How far piers reach down. What the ground hides costs nothing.
DEEP = 38.0

# Plain, as poured in one piece: no boards, no panels and no joints. Concrete gives back
# a third of the light at most. The shader adds its grain and its stains: see `poured`.
CONCRETE = Finish("smooth", 0x9B968B)
SOFFIT = Finish("smooth", 0x928E84)
PALE = Finish("smooth", 0xA8A397)
SHADE = Finish("smooth", 0x76736B)
RUBBER = Finish("smooth", 0x26282A)
WHITE = Finish("metal", 0xDCDEDC)
SILVER = Finish("metal", 0xA9AFB2)
PIPE = Finish("metal", 0x9CA1A2)
TEAK = Finish("wood", 0xA8784A)
AMBER = Finish("painted", 0xC98A2B)
GLOW = Finish("lamp", 0xFFE2B4)
SOIL = Finish("gravel", 0x4E3E30)


def repeats(design):
    """Its neighbours shade its ends: see `shade_corners` in build.py."""
    design.repeats = LONG
    return design


# Solids


def sweep(m, profile, finish, smooth=False, ends=(-LONG / 2, LONG / 2)):
    """A profile of (x, z) drawn along the road. Faces look to the left of its way."""
    base = finish.material.partition(".")[0]
    tile = METRES[base]
    # Whole pictures fill a piece, so they run on over a joint.
    along = LONG / max(1, round(LONG / tile))
    points, faces, uv, run = [], [], [], 0.0
    y0, y1 = ends
    for x, z in profile:
        points += [(x, y0, z), (x, y1, z)]
    for k, (a, b) in enumerate(zip(profile, profile[1:])):
        size = math.dist(a, b)
        faces.append((2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1))
        u0, u1 = y0 / along, y1 / along
        # Upright on a wall: `v` runs up.
        v0, v1 = -run / tile, -(run + size) / tile
        uv.append([(u0, v0), (u0, v1), (u1, v1), (u1, v0)])
        run += size
    m.mesh(points, faces, finish, smooth, uv)


def curve(a, b, c, steps=6):
    """Points from `a` to `c` that lean toward `b`."""
    a, b, c = (Vector(p) for p in (a, b, c))
    return [tuple(a.lerp(b, t).lerp(b.lerp(c, t), t)) for t in (k / steps for k in range(steps + 1))]


def loft(m, rings, finish, smooth=True, close=True):
    """A skin over rings of equally many points, counterclockwise from above and from the
    top down."""
    tile = METRES[finish.material.partition(".")[0]]
    count = len(rings[0])
    points = [p for ring in rings for p in ring]
    faces, uv = [], []
    around = [0.0]
    for i in range(count):
        around.append(around[-1] + math.dist(rings[-1][i], rings[-1][(i + 1) % count]))
    # A whole number of pictures goes round, so there is no seam.
    whole = max(1, round(around[-1] / tile)) / around[-1]
    for k in range(len(rings) - 1):
        for i in range(count):
            j = (i + 1) % count
            faces.append((k * count + i, (k + 1) * count + i, (k + 1) * count + j, k * count + j))
            high, low = rings[k][i][2] / tile, rings[k + 1][i][2] / tile
            a, b = around[i] * whole, around[i + 1] * whole
            uv.append([(a, high), (a, low), (b, low), (b, high)])
    m.mesh(points, faces, finish, smooth, uv)
    if close:
        m.face(rings[0], small(finish))


def ring(outline, z):
    return [(x, y, z) for x, y in outline]


def tie(m, a, b, radius, finish, steps=6):
    m.tube([a, b], radius, finish, steps)


def blade(m, shape, y, thick, finish):
    """A plate across the road: `shape` is an outline of (x, z), clockwise."""
    a, b = y - thick / 2, y + thick / 2
    finish = small(finish)
    m.face([(x, a, z) for x, z in shape[::-1]], finish)
    m.face([(x, b, z) for x, z in shape], finish)
    for (x0, z0), (x1, z1) in zip(shape, shape[1:] + shape[:1]):
        m.face([(x0, a, z0), (x1, a, z1), (x1, b, z1), (x0, b, z0)], finish)


# Girders


def girder(m, half, side, floor, pipes=()):
    """`side` runs from the edge of the slab down to the bottom of a box, on the right.
    `floor` goes on from there to its mirror image."""
    mirror = lambda line: [(-x, z) for x, z in line[::-1]]
    top = -0.02
    sweep(m, [(-half, top), (half, top)], SHADE)
    sweep(m, [(half, top), side[0]], CONCRETE)
    sweep(m, side, CONCRETE, True)
    sweep(m, mirror(side), CONCRETE, True)
    sweep(m, [(-side[0][0], side[0][1]), (-half, top)], CONCRETE)
    for a, b, round_ in floor:
        line = curve(a, b[0], b[1], 8) if round_ else [a, b]
        sweep(m, line, SOFFIT, round_)
    y = LONG / 2
    whole = [(half, top), *side]
    # A plate closes each end, where a narrower road may go on.
    bottom = [p for a, b, round_ in floor for p in (curve(a, b[0], b[1], 8)[:-1] if round_ else [a])]
    outline = [*whole, *bottom[1:], *mirror(side), (-half, top)]
    m.face([(x, -y, z) for x, z in outline[::-1]], SOFFIT)
    m.face([(x, y, z) for x, z in outline], SOFFIT)
    for x, z in pipes:
        tie(m, (x, -y, z), (x, y, z), 0.085, PIPE, 8)
        m.box(x, 0, z - 0.11, 0.24, 0.05, 0.36, SILVER)
    far(m, 2 * half, LONG, 0.4)


@repeats
def deck_slim(m):
    """Under a lane, a ramp or a path: one slender box."""
    h = 3.4
    side = [(h, -0.24), (0.66 * h, -0.40), *curve((0.60 * h, -0.43), (0.47 * h, -0.50), (0.43 * h, -0.68)), *curve((0.36 * h, -1.02), (0.33 * h, -1.2), (0.24 * h, -1.2), 5)]
    girder(m, h, side, [(side[-1], (-side[-1][0], side[-1][1]), False)])


@repeats
def deck_box(m):
    """Under a street: a box with leaning sides and wide wings."""
    h = 7.0
    side = [(h, -0.26), (0.68 * h, -0.50), *curve((0.62 * h, -0.54), (0.50 * h, -0.62), (0.455 * h, -0.86), 7), *curve((0.365 * h, -1.46), (0.33 * h, -1.72), (0.265 * h, -1.72), 6)]
    girder(m, h, side, [(side[-1], (-side[-1][0], side[-1][1]), False)], [(0.70 * h, -0.74)])


@repeats
@sized(24, 16)
def deck_twin(m):
    """Under an avenue or an expressway: two boxes and a vault between them."""
    h = 11.4
    side = [(h, -0.28), (0.82 * h, -0.52), *curve((0.79 * h, -0.55), (0.72 * h, -0.62), (0.70 * h, -0.88), 7), *curve((0.65 * h, -1.56), (0.63 * h, -1.84), (0.59 * h, -1.84), 6)]
    a = side[-1]
    b = (0.33 * h, a[1])
    left = lambda p: (-p[0], p[1])
    # Two halves of the vault, each a quarter of an arch.
    girder(
        m,
        h,
        side,
        [(a, b, False), (b, ((0.25 * h, -0.55), (0, -0.55)), True), ((0, -0.55), ((-0.25 * h, -0.55), left(b)), True), (left(b), left(a), False)],
        [(0.79 * h, -0.78), (-0.79 * h, -0.78)],
    )


# Parapets


def fascia(m, plinth, out=0.30, drop=0.62):
    """The edge of a bridge as the town sees it: a plinth on the road, a slim face that
    leans out over it, and a line of light in its groove. `plinth` is how high it is."""
    sweep(
        m,
        [(-0.05, -0.05), (-0.05, plinth - 0.03), (-0.02, plinth), (out - 0.05, plinth), (out, plinth - 0.04), (out + 0.035, -0.10)],
        PALE,
    )
    sweep(m, [(out + 0.035, -0.10), (out - 0.035, -0.115), (out - 0.035, -0.185)], SHADE)
    sweep(m, [(out - 0.035, -0.185), (out + 0.045, -0.20), (out + 0.03, -drop + 0.03), (out, -drop), (out - 0.10, -drop), (out - 0.12, -0.24)], PALE)
    y = LONG / 2
    sweep(m, [(out - 0.029, -0.125), (out - 0.029, -0.175)], GLOW, ends=(-y, y))


@repeats
def rail_town(m):
    """Along a footway: slim blades that lean out, and tubes between them."""
    fascia(m, 0.36)
    lean = lambda z: 0.10 + 0.10 * (max(0, z - 0.36) / 0.8) ** 1.6
    zs = [0.34 + 0.74 * k / 6 for k in range(7)]
    shape = [(lean(z) - 0.055 + 0.02 * (z - 0.36), z) for z in zs] + [(lean(z) + 0.055 - 0.03 * (z - 0.36), z) for z in zs[::-1]]
    for y in (-1, 1):
        blade(m, shape, y, 0.028, WHITE)
        m.box(0.10, y, 0.36, 0.20, 0.11, 0.018, SILVER)
    for z, r in ((0.54, 0.019), (0.70, 0.019), (0.86, 0.019)):
        tie(m, (lean(z) - 0.03, -LONG / 2, z), (lean(z) - 0.03, LONG / 2, z), r, WHITE)
    tie(m, (lean(1.1), -LONG / 2, 1.11), (lean(1.1), LONG / 2, 1.11), 0.042, WHITE, 8)
    far(m, 0.3, LONG, 1.1)


@repeats
def rail_fast(m):
    """Beside fast lanes: a wall that turns a car back, and one strong rail on it."""
    out = 0.32
    sweep(m, [(-0.10, -0.05), (-0.10, 0.09), (-0.02, 0.30), (0.05, 0.86), (0.08, 0.90), (out - 0.03, 0.90), (out, 0.87), (out + 0.05, -0.10)], PALE)
    sweep(m, [(out + 0.05, -0.10), (out - 0.03, -0.115), (out - 0.03, -0.185)], SHADE)
    sweep(m, [(out - 0.03, -0.185), (out + 0.06, -0.20), (out + 0.045, -0.62), (out + 0.01, -0.65), (out - 0.10, -0.65), (out - 0.12, -0.24)], PALE)
    y = LONG / 2
    sweep(m, [(out - 0.024, -0.125), (out - 0.024, -0.175)], GLOW)
    for at in (-1, 1):
        blade(m, [(0.13, 0.88), (0.12, 1.16), (0.20, 1.16), (0.24, 0.88)], at, 0.03, SILVER)
        m.box(0.02, at + 0.5, 0.60, 0.03, 0.10, 0.06, AMBER)
    tie(m, (0.15, -y, 1.18), (0.15, y, 1.18), 0.055, SILVER, 8)
    far(m, 0.3, LONG, 1.1)


@repeats
def rail_path(m):
    """On a footbridge: a steel edge, upright bars and a wooden handrail."""
    sweep(m, [(-0.04, -0.03), (-0.04, 0.08), (0.10, 0.08), (0.14, 0.02), (0.14, -0.30), (0.02, -0.34)], WHITE)
    y = LONG / 2
    sweep(m, [(0.143, -0.10), (0.143, -0.15)], GLOW)
    for k in range(4):
        at = -1.5 + k
        blade(m, [(0.00, 0.06), (0.02, 1.08), (0.075, 1.08), (0.10, 0.06)], at, 0.02, WHITE)
    for k in range(32):
        at = -y + (k + 0.5) * LONG / 32
        if k % 8 == 4:
            continue
        m.box(0.05, at, 0.14, 0.014, 0.014, 0.88, WHITE)
    for z in (0.13, 1.02):
        sweep(m, [(0.03, z), (0.03, z + 0.03), (0.07, z + 0.03), (0.07, z), (0.03, z)], WHITE)
    sweep(m, [(0.0, 1.08), (0.005, 1.115), (0.095, 1.115), (0.10, 1.08), (0.0, 1.08)], TEAK)
    far(m, 0.2, LONG, 1.1)


@repeats
def rail_flowers(m):
    """A trough of flowers on the outside of a parapet, as over the roads of southern
    cities."""
    sweep(m, [(0.33, 0.30), (0.33, 0.34), (0.37, 0.36), (0.37, 0.27)], PALE)
    sweep(m, [(0.37, 0.27), (0.72, 0.27)], SOIL)
    sweep(m, [(0.72, 0.27), (0.72, 0.36), (0.77, 0.36), (0.73, 0.02), (0.69, -0.02), (0.40, -0.02), (0.36, 0.02), (0.34, 0.30)], PALE)
    y = LONG / 2
    for at in (-1, 1):
        m.box(0.36, at, -0.06, 0.12, 0.05, 0.08, SILVER)
    for k in range(5):
        at = -y + (k + 0.5) * LONG / 5
        m.mark("plant bougainvillea 0.55 0.42 - -" if k % 2 else "plant azalea 0.5 0.42 - -", 0.55, at, 0.27, 40 * k)
    far(m, 0.5, LONG, 0.4)


# Piers. The girder rests at height zero.


def bearings(m, places, wide=0.62):
    for x in places:
        m.box(x, 0, -0.16, wide, 0.62, 0.05, SILVER)
        m.box(x, 0, -0.11, wide * 0.82, 0.5, 0.13, RUBBER)


def tulip(m, foot, head, high, radius):
    """A pier that opens toward the girder like a flower. `foot` and `head` are half of
    its size across the road and along it."""
    rings = []
    steps = 9
    for k in range(steps + 1):
        t = 1 - k / steps
        open_ = t**2.4
        w = foot[0] + (head[0] - foot[0]) * open_
        d = foot[1] + (head[1] - foot[1]) * open_
        outline = rounded(0, 0, 2 * w, 2 * d, radius, 6)
        rings.append(ring(outline, -0.42 - high * (1 - t)))
    lip = rounded(0, 0, 2 * head[0] + 0.1, 2 * head[1] + 0.1, radius, 6)
    edge = rounded(0, 0, 2 * head[0], 2 * head[1], radius, 6)
    loft(m, [ring(edge, -0.16), ring(lip, -0.20), ring(lip, -0.40)], PALE, False)
    loft(m, [ring(lip, -0.40), rings[0]], PALE, False, False)
    loft(m, rings, CONCRETE, True, False)
    last = rings[-1]
    down = [[(px, py, z) for px, py, _ in last] for z in (last[0][2], -12.0, -DEEP)]
    loft(m, down, CONCRETE, True, False)


@sized(8, 8)
def pier_slim(m):
    """One column under a slender box. Drawn for a road 6.8 m wide."""
    tulip(m, (0.62, 0.55), (1.22, 0.72), 2.3, 0.42)
    bearings(m, (-0.6, 0.6), 0.5)
    far(m, 1.4, 1.2, 1)


@sized(8, 8)
def pier_box(m):
    """One column under a street. Drawn for a road 14 m wide."""
    tulip(m, (1.15, 0.85), (2.3, 1.05), 3.4, 0.55)
    bearings(m, (-1.35, 1.35))
    far(m, 2.4, 1.8, 1)


@sized(24, 8)
def pier_twin(m):
    """Two arms that part from one stem, each under a box. Drawn for a road 23 m wide."""
    reach, split = 5.25, -7.4
    for s in (-1, 1):
        rings = []
        for k in range(13):
            t = k / 12
            z = -0.42 + (split + 0.42) * t
            # Upright at the top, and it leans more and more.
            x = reach * (1 - t) ** 1.18 + 0.78 * t
            w = 1.42 + (0.86 - 1.42) * min(1, t * 1.7) ** 0.7
            outline = rounded(s * x, 0, 2 * w, 1.9, 0.42, 5)
            rings.append(ring(outline, z))
        top = lambda grow, z: ring(rounded(s * reach, 0, 2.84 + grow, 1.9 + grow, 0.42, 5), z)
        loft(m, [top(0, -0.16), top(0.1, -0.20), top(0.1, -0.40)], PALE, False)
        loft(m, [top(0.1, -0.40), rings[0]], PALE, False, False)
        loft(m, rings, CONCRETE, True, False)
        bearings(m, (s * (reach - 0.75), s * (reach + 0.75)))
    # The stem, with a saddle where the arms part.
    stem = lambda w, z: ring(rounded(0, 0, 2 * w, 1.92, 0.5, 5), z)
    loft(m, [stem(0.7, split + 0.9), stem(1.2, split + 0.35), stem(1.62, split - 0.4), stem(1.62, -14.0), stem(1.62, -DEEP)], CONCRETE)
    far(m, 3.2, 1.9, 1)


@sized(8, 8)
def pier_foot(m):
    """Where a pier meets the ground, which lies at height zero: a low worn kerb and
    gravel inside it."""
    outline = lambda w, d: rounded(0, 0, 2 * w, 2 * d, 0.7, 5)
    loft(m, [ring(outline(1.72, 1.42), 0.24), ring(outline(1.78, 1.48), 0.18), ring(outline(1.82, 1.52), -1.6)], CONCRETE, False)
    far(m, 3.4, 2.8, 0.3)


@sized(10, 10)
def pier_pile(m):
    """Where a pier stands in water, whose level is height zero: a cap on piles, with
    fenders for the boats."""
    outline = lambda w, d: rounded(0, 0, 2 * w, 2 * d, 1.5, 7)
    loft(m, [ring(outline(2.9, 2.3), 1.05), ring(outline(3.0, 2.4), 0.95), ring(outline(3.0, 2.4), -0.7)], CONCRETE, False)
    for x in (-1.9, 1.9):
        for y in (-1.3, 1.3):
            m.cylinder(x, y, -14, -0.6, 0.55, SOFFIT, 12)
    for k in range(10):
        a = 2 * math.pi * (k + 0.5) / 10
        m.box(3.0 * math.cos(a) * 0.98, 2.4 * math.sin(a) * 0.98, 0.1, 0.18, 0.18, 0.72, RUBBER)
    far(m, 6, 4.8, 1)


# Ramps


@repeats
def ramp_wall(m):
    """The side of a ramp: a plain wall that leans in a little toward its top."""
    sweep(m, [(0.10, -0.30), (0.14, -8.5)], CONCRETE)
    far(m, 0.2, LONG, 0.4)


@even
@sized(16, 8)
def abutment(m):
    """The end of a ramp, where the girder begins. It faces -Y and is drawn for a road 14 m
    wide."""
    h = 7.05
    # The wall behind, and a shelf on which the girder rests.
    m.box(0, 0.4, -12, 2 * h, 0.8, 11.7, CONCRETE)
    m.box(0, -0.2, -12, 1.24 * h, 0.4, 10.0, PALE)
    m.box(0, -0.2, -2.0, 1.30 * h, 0.62, 0.14, PALE)
    far(m, 2 * h, 1, 1)


DESIGNS = [
    deck_slim,
    deck_box,
    deck_twin,
    rail_town,
    rail_fast,
    rail_path,
    rail_flowers,
    pier_slim,
    pier_box,
    pier_twin,
    pier_foot,
    pier_pile,
    ramp_wall,
    abutment,
]
