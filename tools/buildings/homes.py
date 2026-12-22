"""Houses and terraces for one to seven households."""
from kit import *

SASH = Window(1.05, 1.45, cols=2, rows=2, head=WHITE)
WATER = Finish("smooth", 0x4FA3B0)
TEAK = Finish("wood", 0x8A5630)


def cottage(m):
    """Two floors under a tiled gable, with a cross wing, porch and dormer."""
    z, eaves = 0.3, 5.5
    m.slab(rect(-0.5, 0.6, 9.3, 7.3), 0, z, RUBBLE)
    m.slab(rect(1.6, -3.0, 4.2, 1.8), 0, z, RUBBLE)
    m.core(-0.5, 0.6, 8.2, 6.2, z, eaves)
    front, right, back, left = sides(-0.5, 0.6, 9, 7)
    shut = SASH.but(shutters=ACCENT, head=None)
    with m.facade(front, z, eaves, RENDER, -4.5, 0.2) as f:
        f.window(-3.2, 1.05, shut.but(w=1.3, flowers=True))
        f.door(-0.95, z, 1.05, 2.15, ACCENT, fanlight=0.35)
        f.window(-3.2, 3.65, shut)
        f.window(-0.95, 3.65, shut)
    m.wall(front, 4.0, 4.5, z, eaves, RENDER)
    for side in (right, left):
        with m.facade(side, z, eaves, RENDER) as f:
            f.row([-1.9, 1.5], 1.05, SASH)
            f.row([-1.9, 1.5], 3.65, SASH)
    with m.facade(back, z, eaves, RENDER) as f:
        f.row([-3.1, 3.1], 1.05, SASH)
        f.door(0, z, 1.0, 2.1, OAK)
        f.row([-3.1, 0, 3.1], 3.65, SASH)
    m.gable(-0.5, 0.6, 9, 7, eaves, 3.3, attic=Window(0.8, 1.1, cols=2, rows=2, arch=0.3))
    # The wing steps out of the front and carries its own gable.
    wing = sides(1.6, -2.35, 4.0, 2.9)
    with m.facade(wing[0], z, eaves, RENDER) as f:
        f.window(0, 0.95, Window(2.2, 1.6, cols=4, rows=2, head=WHITE, flowers=True))
        f.window(0, 3.6, Window(1.7, 1.5, cols=3, rows=2, shutters=ACCENT))
    m.wall(wing[1], -1.45, -0.55, z, eaves, RENDER)
    m.wall(wing[3], 0.55, 1.45, z, eaves, RENDER)
    m.gable(1.6, -1.4, 4.8, 4.0, eaves, 2.35, along="y", attic=Window(0.7, 0.9, cols=2, rows=2, arch=0.3))
    top = wing[0].moved(v=eaves)
    for u in (-1.1, 1.1):
        m.bar(top, u - 0.06, u + 0.06, 0, 1.0, 0, 0.05, WALNUT)
    m.bar(top, -1.95, 1.95, -0.09, 0.09, 0, 0.06, WALNUT)
    porch = front.moved(u=-0.95)
    for s in (-0.8, 0.8):
        p = porch.at(s, 0, 1.35)
        m.post(p.x, p.y, 0.2, 2.75, 0.14, WHITE)
    m.bar(porch, -1.05, 1.05, 0, 0.28, 0, 1.6, PAVING, under=False)
    m.gable(-1.45, -3.65, 1.7, 2.0, 2.75, 0.85, along="y", over=0.18, verge=0.12, thick=0.1, wall=WHITE)
    m.chimney(-3.4, 1.4, 6.6, 9.9, RED_BRICK)
    m.dormer(front.moved(u=-2.3, n=-1.0), 0, 6.6, Window(0.95, 1.0, cols=2, rows=2), 1.6, WHITE, CLAY)
    m.hedge(-4.2, -5.9, 4.4, 0.6, 0.75)
    m.hedge(3.6, -5.9, 5.0, 0.6, 0.75)
    for x, y, r in ((-4.6, -3.7, 0.55), (-3.4, -3.8, 0.42), (4.7, -3.6, 0.6), (4.6, -1.6, 0.5), (-5.6, 0.5, 0.55)):
        m.blob(x, y, r * 0.7, r)


def bungalow(m):
    """One floor and a deep veranda under a wide hipped roof."""
    z, eaves = 0.3, 3.35
    x, y = -1.8, 1.0
    m.slab(rect(x, y - 0.95, 10.2, 10.0), 0, z, RUBBLE, PAVING)
    m.core(x, y, 9.2, 7.2, z, eaves)
    front, right, back, left = sides(x, y, 10, 8)
    wide = Window(2.1, 1.55, cols=3, rows=1, shutters=ACCENT)
    with m.facade(front, z, eaves, RENDER) as f:
        f.window(-3.1, 0.95, wide)
        f.door(-0.3, z, 1.1, 2.15, OAK, fanlight=0.35)
        f.door(2.9, z, 2.8, 2.3, WHITE, leaves=3, glazed=True)
    for side in (right, left, back):
        with m.facade(side, z, eaves, RENDER) as f:
            f.row(spread(3 if side is not back else 4, side.half), 1.0, Window(1.3, 1.35, cols=2, head=WHITE))
    m.hip(x, y - 0.9, 10, 9.8, eaves, 3.0)
    edge = y - 5.6
    for k in range(5):
        px = x - 4.75 + k * 2.375
        m.post(px, edge, z, eaves, 0.17, WHITE)
        for s in (-1, 1):
            if -1 < k + s < 6 and 0 <= k + s < 5:
                m.tube([(px, edge, eaves - 0.75), (px + s * 0.62, edge, eaves - 0.08)], 0.05, WHITE, 4)
    m.railing([(x - 4.75, edge), (x - 0.2, edge)], z, "bars", WHITE, 0.9)
    m.railing([(x + 2.4, edge), (x + 4.75, edge)], z, "bars", WHITE, 0.9)
    m.steps(Frame((x + 1.1, y - 5.95, 0), 0), 0, 1.9, z, 2)
    m.chimney(x - 2.6, y + 1.2, 4.6, 7.0, RUBBLE, 1.0, 0.8)
    # Garage.
    gx, gy = 5.35, 1.6
    walls = sides(gx, gy, 4.2, 6.4)
    m.core(gx, gy, 3.6, 5.6, 0, 2.7)
    with m.facade(walls[0], 0, 2.8, RENDER) as f:
        f.hole(0, 0.05, 3.0, 2.25)
    m.bar(walls[0], -1.5, 1.5, 0.05, 2.3, -0.2, -0.14, WHITE)
    for k in range(4):
        m.bar(walls[0], -1.42, 1.42, 0.14 + k * 0.55, 0.58 + k * 0.55, -0.14, -0.1, WHITE)
    m.bar(walls[0], -1.7, 1.7, 2.3, 2.5, 0, 0.08, ACCENT)
    with m.facade(walls[1], 0, 2.8, RENDER) as f:
        f.row([-1.4, 1.4], 1.1, Window(1.1, 0.9, cols=2))
    with m.facade(walls[2], 0, 2.8, RENDER) as f:
        f.window(0, 1.1, Window(1.6, 0.9, cols=3))
    m.hip(gx, gy, 4.2, 6.4, 2.8, 1.5, over=0.4)
    m.yard(gx, gy - 4.9, 3.4, 3.4, CONCRETE)
    for px, py, r in ((-6.3, -5.4, 0.6), (-5.1, -5.6, 0.45), (-3.7, -5.5, 0.52), (2.9, -5.3, 0.5), (7.2, -2.2, 0.45)):
        m.blob(px, py, r * 0.7, r)


def modern(m):
    """A white box resting across a stone one, with a pool and a terrace."""
    cedar = Finish("wood", 0x9A6238)
    m.yard(0, -0.2, 14.6, 13.6, PAVING)
    lower = rect(1.0, 2.2, 11.6, 7.0)
    m.core(1.0, 2.2, 10.8, 6.2, 0, 3.2)
    front, right, back, left = edges(lower)
    with m.facade(front, 0.04, 3.3, GREY_STONE) as f:
        f.shopfront(-2.2, 0.06, 5.8, 2.75, DARK, 4, door=1, inset=0.3, base=0.0)
        f.door(1.75, 0.06, 1.25, 2.5, cedar, inset=0.35)
        f.window(4.1, 1.3, Window(2.2, 1.2, cols=2, frame=DARK, sill=None))
    with m.facade(right, 0.04, 3.3, GREY_STONE) as f:
        f.row([-1.6, 1.5], 1.3, Window(1.9, 1.2, cols=2, frame=DARK, sill=None))
    for side in (back, left):
        with m.facade(side, 0.04, 3.3, GREY_STONE) as f:
            f.row(spread(3 if side is back else 2, side.half), 0.9, Window(2.0, 1.8, cols=2, frame=DARK, sill=None))
    m.flat_roof(lower, 3.3, RENDER, 0.3, DARK, PAVING)
    # The upper box reaches out over the terrace door.
    upper = rect(-2.3, 0.7, 8.6, 9.0)
    m.core(-2.3, 0.7, 7.8, 8.2, 3.6, 6.5)
    base, top = 3.6, 6.75
    m.face([(x, y, base) for x, y in upper][::-1], cedar)
    f0, f1, f2, f3 = edges(upper)
    with m.facade(f0, base, top, RENDER) as f:
        f.shopfront(-0.55, base + 0.35, 6.4, 2.35, DARK, 4, inset=0.7, base=0.0)
    for k in range(9):
        u = 1.05 + k * 0.2
        m.bar(f0.moved(n=-0.25), u - 0.045, u + 0.045, base + 0.35, base + 2.7, -0.3, 0.12, cedar)
    with m.facade(f1, base, top, RENDER) as f:
        f.window(-2.6, base + 0.9, Window(2.4, 1.4, cols=2, frame=DARK, sill=None))
        f.window(1.8, base + 0.5, Window(1.0, 2.1, cols=1, frame=DARK, sill=None))
    m.bar(f1, 2.5, 4.2, base + 0.12, top - 0.12, 0, 0.05, cedar)
    with m.facade(f2, base, top, RENDER) as f:
        f.row([-2.4, 1.6], base + 0.9, Window(2.2, 1.4, cols=2, frame=DARK, sill=None))
    with m.facade(f3, base, top, RENDER) as f:
        f.row([-2.2, 2.0], base + 0.9, Window(1.6, 1.4, cols=2, frame=DARK, sill=None))
    m.flat_roof(upper, top, RENDER, 0.35, DARK)
    m.solar(-3.2, 1.8, top + 0.15, 4, 2, 14)
    m.cooler(0.6, 3.4, top + 0.15, 0.9, 0.7, 0.6)
    m.post(-6.3, -3.5, 0, base, 0.16, DARK)
    m.post(1.7, -3.5, 0, base, 0.16, DARK)
    # Roof terrace beside the upper box.
    m.railing([(2.2, -1.1), (6.6, -1.1), (6.6, 5.5)], 3.6, "glass")
    m.pergola(4.6, 2.6, 3.45, 3.4, 4.2, 2.4, cedar, 9)
    m.planter(4.4, 5.0, 3.45, 3.8, 0.6, 0.45, DARK)
    # Pool.
    m.ring(rect(3.5, -4.6, 6.0, 2.7), [(0.3, 0.04), (0.3, 0.16), (0, 0.16), (0, 0.06)], LIMESTONE)
    m.face([(x, y, 0.09) for x, y in rect(3.5, -4.6, 6.0, 2.7)], WATER)
    for x in (4.9, 6.2):
        m.box(x, -2.35, 0.22, 0.65, 1.7, 0.1, WHITE)
        m.box(x, -1.85, 0.3, 0.65, 0.5, 0.22, WHITE)
    m.hedge(-7.0, -0.4, 0.55, 12.6, 1.1)
    m.planter(-3.6, -6.3, 0, 5.2, 0.7, 0.5, CONCRETE)


def teak(m):
    """A raised timber house with steep tiled gables and an open veranda."""
    z, eaves = 2.5, 5.2
    lift = Finish("concrete", 0xC4BDAE)
    m.yard(0, 0.4, 11.4, 9.6, PAVING)
    for x in (-5.0, -2.5, 0.0, 2.5, 5.0):
        for y in (-3.7, -0.6, 2.2, 4.8):
            m.post(x, y, 0.04, z, 0.26, TEAK)
            m.box(x, y, 0, 0.45, 0.45, 0.3, lift)
    m.box(0, 0.5, z - 0.22, 11.0, 9.3, 0.24, WALNUT, Finish("wood", 0xA3703F))
    # Living room, open veranda in front.
    m.core(0, 2.0, 9.4, 5.2, z, eaves)
    m.far.append(("roof", 0, -2.4, 10.0, 2.6, eaves - 0.5, eaves + 0.4))
    front, right, back, left = sides(0, 2.0, 10, 5.8)
    shutter = Window(1.1, 1.5, cols=2, rows=3, frame=CREAM, sill=TEAK, shutters=WALNUT)
    with m.facade(front, z, eaves, TEAK) as f:
        f.row([-3.4, 3.4], z + 0.75, shutter)
        f.door(0, z + 0.02, 2.2, 2.2, WALNUT, leaves=4)
    for side in (right, back, left):
        with m.facade(side, z, eaves, TEAK) as f:
            f.row(spread(2 if side is not back else 4, side.half), z + 0.75, shutter.but(shutters=None))
    for v in (z + 0.05, eaves - 0.2):
        m.band(rect(0, 2.0, 10, 5.8), v, WALNUT, 0.05, 0.16)
    edge = -3.85
    for x in (-5.2, -2.6, 2.6, 5.2):
        m.post(x, edge, z, eaves - 0.3, 0.18, TEAK)
    m.railing([(-5.2, -0.9), (-5.2, edge), (-0.9, edge)], z, "bars", TEAK, 0.9)
    m.railing([(0.9, edge), (5.2, edge), (5.2, -0.9)], z, "bars", TEAK, 0.9)
    # A steep main roof and a lower one over the veranda.
    m.shed((0, -2.6, 10.8, 3.4), eaves - 0.35, eaves + 0.75, CLAY, TEAK, 0.45, WALNUT, 0.14)
    m.gable(0, 2.0, 10.4, 5.9, eaves, 3.7, CLAY, TEAK, over=0.75, verge=0.55, trim=WALNUT)
    for s in (-1, 1):
        # Crossed finials at the ends of the ridge.
        x = s * 5.72
        for t in (-1, 1):
            m.tube([(x, 2.0 - t * 0.5, eaves + 3.45), (x, 2.0 + t * 0.42, eaves + 4.75)], 0.07, WALNUT, 4)
    m.gable(-2.8, -2.75, 3.4, 3.6, eaves + 0.0, 1.9, CLAY, TEAK, along="y", over=0.4, verge=0.35, trim=WALNUT)
    m.slab(rect(-2.8, -2.75, 3.6, 3.4), eaves - 0.3, eaves, TEAK, None, WALNUT)
    count = 10
    for k in range(count):
        m.box(0, edge - 0.35 - k * 0.27, z - (k + 1) * z / count, 1.7, 0.32, 0.09, TEAK)
    for s in (-0.85, 0.85):
        m.tube([(s, edge - 0.1, z - 0.1), (s, edge - 0.45 - count * 0.27, 0.0)], 0.08, WALNUT, 4)
        m.tube([(s, edge - 0.1, z + 0.85), (s, edge - 0.45 - count * 0.27, 0.95)], 0.045, WALNUT, 4)
        m.post(s, edge - 0.5 - count * 0.27, 0, 1.0, 0.12, WALNUT)
    # Water jars and planting below.
    for x, y in ((-4.3, -4.7), (-3.5, -4.9), (4.4, -4.7)):
        m.lathe(x, y, [(0.2, 0), (0.42, 0.35), (0.38, 0.65), (0.24, 0.8), (0.28, 0.86), (0, 0.8)], Finish("smooth", 0x7A4630), 12)
    for x, y, r in ((-5.6, -4.6, 0.6), (5.6, -4.4, 0.65), (3.4, -4.9, 0.45), (6.1, 1.2, 0.6), (-6.1, 2.0, 0.6)):
        m.blob(x, y, r * 0.75, r)


def bay_window(m, x, y, low, high, finish, w=2.2, d=0.85, roof=SLATE):
    """A canted bay in front of a wall that faces the street at `y`."""
    shape = [(x - w / 2, y), (x - w / 2 + 0.5, y - d), (x + w / 2 - 0.5, y - d), (x + w / 2, y)]
    for i, f in enumerate(edges(shape)[:3]):
        wide = 2 * f.half - 0.26
        with m.facade(f, low, high, finish) as wall:
            v = low + 0.75
            while v < high - 1:
                wall.window(0, v, Window(wide, 1.55, cols=2 if i == 1 else 1, rows=2, head=WHITE, inset=0.1))
                v += 2.8
    m.ring(shape, [(0.1, high), (0.1, high + 0.16), (-0.45, high + 0.75)], roof)
    m.face([(a, b, high + 0.74) for a, b in offset(shape, -0.44)], roof)


def pair(m):
    """Two brick houses that share a wall and a chimney stack."""
    z, eaves = 0.3, 5.6
    w, d, y = 12.6, 7.6, 0.9
    m.slab(rect(0, y, w + 0.2, d + 0.2), 0, z, GREY_STONE)
    m.core(0, y, w - 0.8, d - 0.8, z, eaves)
    front, right, back, left = sides(0, y, w, d)
    with m.facade(front, z, eaves, RED_BRICK) as f:
        for s in (-1, 1):
            f.hole(s * 2.2, z + 0.4, 1.6, 4.4)
            f.door(s * 4.9, z, 1.05, 2.15, ACCENT, fanlight=0.4)
            f.window(s * 4.9, 3.6, SASH.but(w=1.15))
    for s in (-1, 1):
        bay_window(m, s * 2.2, front.origin.y, 0.0, eaves - 0.3, RED_BRICK, 2.7, 0.95)
        porch = front.moved(u=s * 4.9)
        m.bar(porch, -0.95, 0.95, 0, 0.27, 0, 1.3, PAVING, under=False)
        for a in (-0.8, 0.8):
            m.corbel(porch, a, 2.95, 0.85, WHITE, 0.1)
        m.bar(porch, -1.05, 1.05, 2.95, 3.05, 0, 1.1, WHITE)
        m.face([porch.at(-1.1, 3.05, 1.15), porch.at(1.1, 3.05, 1.15), porch.at(1.1, 3.42, 0), porch.at(-1.1, 3.42, 0)], SLATE)
    for side in (right, left):
        with m.facade(side, z, eaves, RED_BRICK) as f:
            f.window(-1.8, 1.0, SASH)
            f.window(1.8, 1.0, SASH)
            f.window(0, 3.6, SASH)
    with m.facade(back, z, eaves, RED_BRICK) as f:
        for s in (-1, 1):
            f.window(s * 4.6, 1.0, SASH)
            f.door(s * 2.4, z, 1.6, 2.2, WHITE, leaves=2, glazed=True)
            f.row([s * 4.6, s * 1.9], 3.6, SASH)
    m.band(rect(0, y, w, d), 3.05, LIMESTONE, 0.05, 0.18)
    m.quoins(rect(0, y, w, d), z, eaves - 0.1, LIMESTONE)
    m.hip(0, y, w, d, eaves, 3.2, SLATE)
    m.chimney(0, y + 0.2, 7.6, 10.2, RED_BRICK, 1.7, 0.7, 4)
    for s in (-1, 1):
        m.dormer(front.moved(u=s * 2.9, n=-1.0), 0, 6.85, Window(1.0, 1.0, cols=2, rows=2), 1.7, WHITE, SLATE)
        m.hedge(s * 5.0, -5.7, 3.2, 0.5, 0.75)
        m.blob(s * 6.2, -3.6, 0.4, 0.5)
    m.fence([(0, -5.9), (0, -3.6)], 0.9)
    m.hedge(-1.6, -5.7, 2.4, 0.5, 0.75)
    m.hedge(1.6, -5.7, 2.4, 0.5, 0.75)


def duplex(m):
    """Two homes with opposite sloping roofs, clad in boards and render."""
    cedar = Finish("wood", 0xA06A3C)
    zinc = Finish("seam", 0x5B6469)
    m.yard(0, 0, 13.6, 12.8, PAVING)
    for s in (-1, 1):
        x = s * 3.2
        y = 0.6 if s < 0 else 1.2
        d, low, high = 8.6, 5.8, 7.6
        body = rect(x, y, 6.2, d)
        m.core(x, y, 5.6, d - 0.8, 0, low)
        front, right, back, left = edges(body)
        with m.facade(front, 0.04, 3.0, cedar) as f:
            f.shopfront(-s * 1.1, 0.06, 3.2, 2.4, DARK, 3, door=1, inset=0.25, base=0.0)
            f.door(s * 1.75, 0.06, 1.1, 2.25, ACCENT, fanlight=0.3)
        with m.facade(front, 3.0, low, RENDER) as f:
            f.window(-s * 1.0, 3.25, Window(2.6, 2.1, cols=3, frame=DARK, sill=None))
            f.window(s * 1.85, 3.9, Window(0.9, 1.3, cols=1, frame=DARK, sill=None))
        outer, inner = (right, left) if s > 0 else (left, right)
        with m.facade(outer, 0.04, low, RENDER) as f:
            f.row([-2.4, 1.4], 1.0, Window(1.5, 1.4, cols=2, frame=DARK, sill=None))
            f.row([-2.4, 1.4], 3.8, Window(1.5, 1.4, cols=2, frame=DARK, sill=None))
        m.wall(inner, -d / 2, d / 2, 0.04, low, RENDER)
        with m.facade(back, 0.04, low, RENDER) as f:
            f.row([-1.5, 1.5], 0.9, Window(1.8, 1.7, cols=2, frame=DARK, sill=None))
            f.row([-1.5, 1.5], 3.8, Window(1.5, 1.4, cols=2, frame=DARK, sill=None))
        m.shed((x, y, 6.2, d), low, high, zinc, RENDER, 0.4, DARK)
        m.far.append(("roof", x, y + 1.6, 6.4, d - 3.0, low, high - 0.5))
        m.band(rect(x, y, 6.2, d), 2.95, DARK, 0.04, 0.12)
        m.balcony(front, -s * 1.0, 3.1, 3.2, 1.3, "bars", PALE, DARK)
        m.bar(front, s * 1.75 - 1.0, s * 1.75 + 1.0, 2.75, 2.88, 0, 1.25, DARK)
        # Panels follow the slope of the roof.
        pitch = (high - low) / d
        for c in range(3):
            for r in range(2):
                a, b = x - 1.9 + c * 1.1, y - 0.6 + r * 1.85
                at = lambda px, py, up: (px, py, low + (py - y + d / 2) * pitch + 0.2 + up)
                q = [at(a, b, 0.08), at(a + 1, b, 0.08), at(a + 1, b + 1.7, 0.08), at(a, b + 1.7, 0.08)]
                m.face(q, SOLAR, [(0, 0), (1, 0), (1, 2), (0, 2)])
                for i in range(4):
                    p, t = Vector(q[i]), Vector(q[(i + 1) % 4])
                    m.face([p - UP * 0.08, t - UP * 0.08, t, p], STEEL)
        m.hedge(s * 6.5, -1.4, 0.5, 8.4, 0.9)
        m.planter(-s * 1.0 + x, y - d / 2 - 1.8, 0, 2.8, 0.6, 0.45, CONCRETE)
    m.fence([(0, -6.2), (0, -3.7)], 1.3, cedar, 0.16)


def terrace(m):
    """Four brick houses as wide as the lot, so rows of them join up."""
    z, eaves = 0.35, 6.0
    y, d = 1.3, 7.8
    brick = Finish("brick", 0xA0634A)
    front, _, back, _ = sides(0, y, 16, d)
    m.core(0, y, 15.4, d - 0.8, 0, eaves, 0.3)
    m.bar(front, -8, 8, 0, z, 0, 0.08, GREY_STONE, ends=False)
    sash = SASH.but(w=1.1, h=1.65, head=LIMESTONE, sill=LIMESTONE)
    with m.facade(front, z, eaves, brick) as f, m.facade(back, 0, eaves, brick) as g:
        for k in range(4):
            u = -6 + 4 * k
            s = 1 if k % 2 else -1
            f.door(u + s * 1.1, z, 1.0, 2.15, ACCENT, fanlight=0.5)
            f.window(u - s * 0.75, 1.05, sash.but(w=1.55, cols=3))
            f.row([u - s * 0.95, u + s * 1.1], 3.75, sash)
            g.window(u + 0.9, 1.0, sash.but(w=1.4))
            g.door(u - 0.95, 0.05, 1.0, 2.2, WHITE)
            g.row([u - 0.95, u + 0.95], 3.75, sash)
    for s, f in ((1, sides(0, y, 16, d)[1]), (-1, sides(0, y, 16, d)[3])):
        m.wall(f, -d / 2, d / 2, 0, eaves, brick)
    m.bar(front, -8, 8, 3.3, 3.48, 0, 0.06, LIMESTONE, ends=False)
    m.bar(front, -8, 8, eaves - 0.3, eaves - 0.12, 0, 0.1, LIMESTONE, ends=False)
    m.gable(0, y, 16, d, eaves, 3.4, SLATE, brick, over=0.4, verge=0.0)
    for k in range(4):
        u = -6 + 4 * k
        s = 1 if k % 2 else -1
        m.steps(front, u + s * 1.1, 1.5, z, 2, 0.32, LIMESTONE)
        m.dormer(front.moved(u=u, n=-0.95), 0, 6.95, Window(1.0, 1.05, cols=2, rows=2), 1.7, WHITE, SLATE)
        hood = front.moved(u=u + s * 1.1)
        m.bar(hood, -0.8, 0.8, 3.05, 3.2, 0, 0.45, LIMESTONE)
        for a in (-0.65, 0.65):
            m.corbel(hood, a, 3.05, 0.35, LIMESTONE, 0.12)
        # Small front gardens behind low walls.
        yard = u - s * 0.7
        m.box(yard, -4.35, 0, 2.3, 0.22, 0.55, brick, LIMESTONE)
        m.hedge(yard, -3.95, 2.2, 0.45, 0.8)
        m.blob(yard - 0.4, -3.2, 0.3, 0.38)
        m.tube([(u + s * 1.9, front.origin.y - 0.06, 0.0), (u + s * 1.9, front.origin.y - 0.06, eaves - 0.1)], 0.05, DARK, 5)
    for x in (-7.45, -4, 0, 4, 7.45):
        m.chimney(x, y + 0.2, 8.4, 10.6, brick, 0.8 if abs(x) > 7 else 1.3, 0.7, 2 if abs(x) > 7 else 4)


def town_houses(m):
    """Three tall gabled fronts, each with its own colour and crown."""
    d, y = 9.0, 1.0
    units = [
        (-5.1, 5.0, 8.7, Finish("plaster", 0xD9A24F), "step", Finish("wood", 0x2F5D50)),
        (0.0, 5.2, 9.5, RED_BRICK, "bell", Finish("wood", 0x27405C)),
        (5.1, 5.0, 8.2, Finish("plaster", 0xCFDCE0), "neck", Finish("wood", 0x8E3B2F)),
    ]
    for x, w, top, wall, crown, leaf in units:
        front, right, back, left = sides(x, y, w, d)
        a = w / 2
        m.core(x, y, w - 0.8, d - 0.8, 0, top)
        m.bar(front, -a, a, 0, 0.5, 0, 0.07, GREY_STONE, under=False)
        tall = Window(1.05, 1.75, cols=2, rows=3, head=WHITE)
        with m.facade(front, 0.0, top, wall) as f:
            f.door(-1.45, 0.45, 1.05, 2.15, leaf, fanlight=0.55)
            f.window(0.75, 1.05, Window(2.3, 1.95, cols=3, rows=2, head=WHITE))
            for v in (3.75, 6.35):
                if v + 1.75 < top:
                    f.row([-1.5, 0, 1.5], v, tall.but(h=1.75 if v < 5 else 1.5))
        m.steps(front, -1.45, 1.4, 0.45, 3, 0.28, GREY_STONE)
        m.bar(front, -a, a, 3.25, 3.42, 0, 0.1, WHITE)
        for side, outer in ((right, x > 1), (left, x < -1)):
            with m.facade(side, 0, top, wall) as f:
                if outer:
                    for v in (3.75, 6.35):
                        f.row([-1.8, 1.8], v, Window(0.95, 1.4, cols=2, rows=2, head=WHITE))
        with m.facade(back, 0, top, wall) as f:
            for v in (0.9, 3.75, 6.35):
                f.row([-1.3, 1.3], v, Window(1.2, 1.5, cols=2, rows=2))
        rise = 3.0
        m.gable(x, y + 0.2, d - 0.4, w - 0.05, top, rise, CLAY if crown != "bell" else SLATE, wall, along="y", over=0.0, verge=0.1)
        # The front gable stands proud of the roof.
        g = front.moved(v=top)
        if crown == "step":
            for k in range(5):
                h0, half = k * 0.72, a - k * 0.47
                m.bar(g, -half, half, h0, h0 + 0.72, -0.35, 0.0, wall, back=True, under=False)
                for s in (-1, 1):
                    m.bar(g, *sorted((s * half + s * 0.05, s * (half - 0.52))), h0 + 0.72, h0 + 0.82, -0.4, 0.06, WHITE)
        else:
            if crown == "bell":
                edge = [(a, 0), (a, 0.35), (a * 0.72, 0.8), (a * 0.52, 1.5), (a * 0.44, 2.4), (a * 0.42, 3.1)]
            else:
                edge = [(a, 0), (a, 0.3), (a * 0.5, 0.75), (a * 0.5, 2.9)]
            cap = [(a * 0.42, 3.1), (a * 0.25, 3.45), (0, 3.6)] if crown == "bell" else [(a * 0.6, 2.9), (0, 3.65)]
            shape = edge + cap
            shape += [(-u, v) for u, v in reversed(shape[:-1])]
            m.face([g.at(u, v, 0.0) for u, v in shape], wall)
            m.face([g.at(u, v, -0.35) for u, v in reversed(shape)], wall)
            for (u, v), (s, t) in zip(shape[1:], shape[2:-1] + [shape[-1]]):
                m.face([g.at(u, v, 0.08), g.at(u, v, -0.4), g.at(s, t, -0.4), g.at(s, t, 0.08)], WHITE)
                way = Vector((s - u, t - v)).normalized() * 0.14
                m.face([g.at(u, v, 0.08), g.at(s, t, 0.08), g.at(s - way.y, t + way.x, 0.08), g.at(u - way.y, v + way.x, 0.08)][::1], WHITE)
        m.window_flat(g, 0, 0.75, Window(0.9, 1.25, cols=2, rows=2, arch=0.35 if crown == "bell" else 0))
        m.bar(g, -0.07, 0.07, 2.75, 2.9, 0, 0.85, WALNUT)
    for x in (-2.55, 2.55):
        m.chimney(x, y + 1.6, 9.4, 12.6, BROWN_BRICK, 0.6, 0.9, 2)
    for x, y0 in ((-7.0, -4.3), (-3.4, -4.3), (1.0, -4.3), (6.4, -4.3)):
        m.planter(x, y0, 0, 0.6, 0.6, 0.5, Finish("smooth", 0xA5573A))


def shophouses(m):
    """Three narrow city houses with shops below, balconies and roof tanks."""
    d, y, floor = 11.4, 1.2, 3.2
    fronts = [
        (-5.2, 4, Finish("plaster", 0xE7C77E), Finish("smooth", 0x2F6E66)),
        (0.0, 3, Finish("plaster", 0xE9E2D2), Finish("smooth", 0x9C3F33)),
        (5.2, 4, Finish("plaster", 0x9EC0B4), Finish("smooth", 0x2D4D72)),
    ]
    for i, (x, floors, wall, paint) in enumerate(fronts):
        w, top = 5.2, 3.5 + (floors - 1) * floor
        front, right, back, left = sides(x, y, w, d)
        m.core(x, y, w - 0.8, d - 1.8, 0, top)
        with m.facade(front, 0, 3.5, PALE) as f:
            if i == 1:
                f.hole(0, 0.05, 4.3, 2.75)
                m.bar(front, -2.15, 2.15, 0.05, 2.8, -0.25, -0.2, Finish("corrugated", 0xB9BEC0))
            else:
                f.shopfront(0, 0.08, 4.3, 2.8, paint, 4, door=2)
        m.awning(front, 0, 3.05, 4.7, 1.5, 0.55, paint)
        m.bar(front, -2.3, 2.3, 3.1, 3.75, 0, 0.16, paint)
        for k in range(1, floors):
            v = 3.5 + (k - 1) * floor
            with m.facade(front, v, v + floor, wall) as f:
                if i == 0:
                    f.row([-1.55, 0, 1.55], v + 0.7, Window(1.0, 2.0, cols=2, rows=2, arch=0.45, frame=paint, surround=WHITE))
                elif i == 1:
                    f.door(0, v + 0.1, 3.4, 2.45, WHITE, leaves=4, glazed=True)
                else:
                    f.row([-1.3, 1.3], v + 0.75, Window(1.7, 1.7, cols=3, rows=1, frame=WHITE, shutters=None, head=WHITE))
            if i == 1:
                m.balcony(front, 0, v + 0.1, 4.6, 1.15, "bars", PALE, paint)
                for u in (-1.9, 1.9):
                    p = front.at(u, 0, 0.75)
                    m.blob(p.x, p.y, v + 0.45, 0.32)
            elif i == 2:
                for n in range(12):
                    u = -2.42 + n * 0.44
                    m.bar(front, u - 0.05, u + 0.05, v + 0.3, v + floor - 0.15, 0.28, 0.5, WHITE, back=True)
                m.bar(front, -2.55, 2.55, v + 0.05, v + 0.2, 0, 0.55, WHITE)
            else:
                m.bar(front, -2.6, 2.6, v + 0.02, v + 0.2, 0, 0.12, WHITE)
            unit = front.moved(u=2.1 if i == 0 else -2.1)
            if i != 2:
                m.bar(unit, -0.35, 0.35, v + 0.35, v + 0.85, 0.02, 0.4, WHITE)
        for side, outer in ((right, x > 1), (left, x < -1)):
            with m.facade(side, 0, top, wall) as f:
                if outer:
                    for k in range(1, floors):
                        v = 3.5 + (k - 1) * floor
                        f.row([-3.2, 0.2, 3.2], v + 0.95, Window(1.1, 1.35, cols=2, frame=paint))
        for k in range(floors):
            v = 3.5 + (k - 1) * floor if k else 0
            with m.facade(back, v, 3.5 + k * floor, wall) as f:
                f.row([-1.3, 1.2], v + 1.0, Window(1.2, 1.4, cols=2, frame=paint))
            m.bar(back, 0.1, 0.8, v + 1.4, v + 1.9, 0.02, 0.4, STEEL)
        m.flat_roof(rect(x, y, w, d), top, wall, 0.9, WHITE, Finish("paving", 0xB98A68), 0.2)
        crest = front.moved(v=top + 1.0)
        if i == 0:
            shape = [(-2.6, 0), (2.6, 0), (2.6, 0.2), (1.3, 0.35), (0.9, 1.0), (0, 1.25), (-0.9, 1.0), (-1.3, 0.35), (-2.6, 0.2)]
            m.face([crest.at(u, v, 0) for u, v in shape], wall)
            m.face([crest.at(u, v, -0.2) for u, v in shape[::-1]], wall)
            for (a, b), (c, e) in zip(shape[2:], shape[3:]):
                m.face([crest.at(a, b, 0.06), crest.at(a, b, -0.24), crest.at(c, e, -0.24), crest.at(c, e, 0.06)], WHITE)
        m.penthouse(x + 0.7, y + 3.4, top + 0.15, 2.8, 2.6, 2.3, wall)
        m.tank(x - 1.5, y + 3.6, top + 0.15, 0.62, 1.2, 1.0, STEEL if i != 1 else Finish("smooth", 0x3E6C93))
        if i != 0:
            m.pergola(x, y - 2.6, top + 0.15, 3.8, 3.4, 2.2, OAK if i == 1 else WHITE, 7)
        for u in (-1.8, 1.8):
            m.planter(x + u, y - 4.9, top + 0.15, 0.9, 0.5, 0.4, Finish("smooth", 0xA5573A))


# Western styles, kept for a nation that may build in them. No nation does yet.
DESIGNS = []
SPARE = [cottage, bungalow, modern, teak, pair, duplex, terrace, town_houses, shophouses]
