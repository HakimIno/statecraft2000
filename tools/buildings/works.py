"""Shops, offices, industry and public services."""
from kit import *

FLOOR = 3.4
GREEN = Finish("painted", 0x346B4D)
PAINT = Finish("painted", 0xD2D1CC)


def parasol(m, x, y, z=0.0, tone=ACCENT, r=1.15):
    m.post(x, y, z, z + 2.3, 0.06, OAK)
    steps = 8
    for k in range(steps):
        a, b = (2 * math.pi * i / steps for i in (k, k + 1))
        rim = [(x + r * math.cos(t), y + r * math.sin(t), z + 2.1) for t in (a, b)]
        top = (x, y, z + 2.6)
        m.face([rim[0], rim[1], top], tone if k % 2 else WHITE)
    m.cylinder(x, y, z + 0.68, z + 0.74, 0.42, OAK, 10)
    for t in (0.4, 2.5, 4.6):
        m.box(x + 0.75 * math.cos(t), y + 0.75 * math.sin(t), z, 0.36, 0.36, 0.45, OAK)


def office(m):
    """A glass block with vertical fins, a tall lobby and a cut corner."""
    m.cladding = "panel"
    base, floors = 5.0, 7
    body = [(-7.0, -6.2), (4.2, -6.2), (7.0, -3.4), (7.0, 6.8), (-7.0, 6.8)]
    fin = Finish("smooth", 0xD5DADB)
    top = base + floors * FLOOR
    m.core(-0.4, 0.8, 11.6, 10.6, base, top, 1.1)
    m.core(-1.2, 1.2, 8.6, 7.6, 0, base, 1.6)
    lobby = offset(body, -1.1)
    for f in edges(lobby):
        m.glazing(f, -f.half, f.half, 0.05, base, 0, max(2, round(f.half * 2 / 1.5)), 2, DARK, rooms=max(1, round(f.half / 2)))
    for x, y in body[:4] + [(-7.0, 6.8), (-2.0, -6.2), (7.0, 1.8), (-7.0, 0.0)]:
        inner = Vector((x, y)) * 0.93
        m.cylinder(inner.x, inner.y, 0, base, 0.3, CONCRETE, 12)
    m.face([(x, y, base - 0.02) for x, y in body][::-1], OAK)
    for f in edges(body):
        count = max(2, round(f.half * 2 / 1.4))
        for k in range(floors):
            v = base + k * FLOOR
            m.glazing(f, -f.half, f.half, v + 0.5, v + FLOOR - 0.12, 0, count, 1, DARK, 0.06, 0.05, rooms=max(1, round(f.half * 2 / 3.6)))
            m.bar(f, -f.half, f.half, v - 0.12, v + 0.5, -0.05, 0.1, Finish("smooth", 0x47575F), ends=False)
        for k in range(count + 1):
            u = -f.half + 2 * f.half * k / count
            m.bar(f, u - 0.045, u + 0.045, base - 0.1, top + 0.9, 0.05, 0.42, fin, back=True)
    m.ring(body, [(0, base - 0.35), (0.46, base - 0.35), (0.46, base - 0.1), (0, base - 0.1)], fin)
    m.flat_roof(body, top - 0.1, Finish("smooth", 0x47575F), 1.0, fin, PAVING)
    front = edges(body)[0]
    m.bar(front, -1.6, 2.2, 3.1, 3.3, -1.1, 1.1, DARK)
    plant = rect(-1.6, 2.6, 7.6, 5.4)
    for f in edges(plant):
        m.wall(f, -f.half, f.half, top, top + 2.8, Finish("corrugated", 0x8F999D))
    m.face([(x, y, top + 2.8) for x, y in plant], DECK)
    for x in (-3.6, -1.6, 0.4):
        m.cooler(x, 2.6, top + 2.8, 1.5, 1.5, 1.0)
    m.pergola(-3.2, -3.4, top + 0.05, 5.4, 3.0, 2.4, OAK, 10)
    for x, y, w, d in ((4.9, 1.4, 1.0, 6.4), (1.8, -4.2, 3.0, 0.9)):
        m.planter(x, y, top + 0.05, w, d, 0.6, CONCRETE)
    m.planter(-4.6, -6.6, 0, 3.2, 0.8, 0.5, CONCRETE)


def bureau(m):
    """Moulded concrete frames with deep splayed windows on tall legs."""
    base, floors = 4.6, 6
    cast = Finish("plaster", 0xD8D0C0)
    body = rect(0, 0.2, 14.4, 13.4)
    top = base + floors * FLOOR
    m.core(0, 0.2, 12.6, 11.6, base, top, 0.9)
    m.core(0, 0.2, 10.2, 9.2, 0, base, 1.6)
    inner = offset(body, -1.6)
    for f in edges(inner):
        m.glazing(f, -f.half, f.half, 0.05, base - 0.4, 0, round(f.half * 2 / 1.4), 1, BRONZE)
    m.face([(x, y, base - 0.4) for x, y in body][::-1], cast)
    m.ring(body, [(0, base - 0.4), (0.1, base - 0.4), (0.1, base), (0, base)], cast)
    for i, f in enumerate(edges(body)):
        count = 6 if i % 2 == 0 else 5
        size = 2 * f.half / count
        for k in range(count + 1):
            u = max(-f.half + 0.24, min(f.half - 0.24, -f.half + size * k))
            # Corner legs belong to the front and back.
            if (k % 2 == 0 or k == count) and (i % 2 == 0 or 0 < k < count):
                p = [f.at(u - 0.24, 0, 0), f.at(u + 0.24, 0, 0), f.at(u + 0.24, 0, -0.5), f.at(u - 0.24, 0, -0.5)]
                m.slab([(q.x, q.y) for q in p], 0, base - 0.4, cast)
        for floor in range(floors):
            v = base + floor * FLOOR
            for k in range(count):
                a, b = -f.half + size * k, -f.half + size * (k + 1)
                c, e = v + 0.0, v + FLOOR
                # The frame narrows toward the glass, more on one side.
                lean = 0.62 if (k + floor) % 2 else 0.2
                other = 0.82 - lean
                rim = 0.1
                outer = [(a + rim, c + rim), (b - rim, c + rim), (b - rim, e - rim), (a + rim, e - rim)]
                glass = [(a + lean, c + 0.75), (b - other, c + 0.75), (b - other, e - 0.4), (a + lean, e - 0.4)]
                edge = [(a, c), (b, c), (b, e), (a, e)]
                for j in range(4):
                    n = (j + 1) % 4
                    m.face([f.at(*edge[j], 0.0), f.at(*edge[n], 0.0), f.at(*outer[n], 0.0), f.at(*outer[j], 0.0)], cast)
                    m.face([f.at(*outer[j], 0.0), f.at(*outer[n], 0.0), f.at(*glass[n], -0.75), f.at(*glass[j], -0.75)], cast)
                m.pane(f, glass, -0.75)
                mid = (glass[0][0] + glass[1][0]) / 2
                m.bar(f, mid - 0.03, mid + 0.03, glass[0][1], glass[2][1], -0.75, -0.7, BRONZE, under=False)
    m.ring(body, [(0, top), (0.12, top), (0.12, top + 0.9), (-0.4, top + 0.9), (-0.4, top + 0.1)], cast)
    m.face([(x, y, top + 0.12) for x, y in offset(body, -0.4)], DECK)
    m.slab(rect(1.6, 1.8, 6.6, 5.2), top + 0.1, top + 3.0, CONCRETE, DECK)
    for x in (0.2, 2.6):
        m.cooler(x, 1.8, top + 3.0, 1.6, 1.4, 1.0)
    m.solar(-4.4, -1.4, top + 0.15, 4, 3)
    m.lathe(4.6, -3.8, [(0.12, top), (0.12, top + 1.4), (0, top + 1.4)], STEEL, 6)
    m.lathe(4.6, -3.8, [(0.1, top + 1.3), (0.7, top + 1.6), (0.95, top + 2.0), (0.6, top + 1.75), (0, top + 1.6)], WHITE, 14)
    for x in (-5.2, 5.2):
        m.planter(x, -6.0, 0, 2.6, 0.9, 0.5, CONCRETE)


def factory(m):
    """A brick works with a sawtooth roof, a chimney and silos."""
    brick = Finish("brick", 0x9A5B46)
    x, y, w, d, high = -1.2, 0.6, 12.6, 12.4, 6.2
    body = rect(x, y, w, d)
    m.core(x, y, w - 0.9, d - 0.9, 0, high)
    grid = Window(2.2, 2.9, cols=5, rows=4, arch=0.45, frame=Finish("smooth", 0x3E5A55), sill=LIMESTONE, inset=0.22)
    for i, f in enumerate(edges(body)):
        bays = spread(4, f.half, 0.3)
        with m.facade(f, 0, high, brick) as wall:
            for j, u in enumerate(bays):
                if i == 0 and j == 1:
                    wall.hole(u, 0.05, 2.7, 3.7)
                    m.bar(f, u - 1.35, u + 1.35, 0.05, 3.75, -0.3, -0.22, Finish("corrugated", 0x4F7F9A))
                elif i == 0 and j == 2:
                    wall.door(u - 0.4, 0.05, 1.1, 2.2, GREEN, fanlight=0.5)
                else:
                    wall.window(u, 1.5, grid)
        gap = (bays[1] - bays[0]) / 2
        for u in [bays[0] - gap] + [u + gap for u in bays]:
            u = max(-f.half + 0.25, min(f.half - 0.25, u))
            m.bar(f, u - 0.25, u + 0.25, 0, high + 0.1, 0, 0.2, brick)
        m.bar(f, -f.half, f.half, 0, 0.7, 0, 0.1, CONCRETE, under=False)
        m.bar(f, -f.half, f.half, high - 0.3, high, 0, 0.26, LIMESTONE)
    front = edges(body)[0]
    m.bar(front, bays[1] - 1.7, bays[1] + 1.7, 4.0, 4.15, 0, 1.4, DARK)
    # Four north lights.
    teeth, size = 4, d / 4
    for k in range(teeth):
        a = y - d / 2 + k * size
        b = a + size
        rise = 2.2
        m.face([(x - w / 2 - 0.15, a - 0.1, high), (x + w / 2 + 0.15, a - 0.1, high), (x + w / 2 + 0.15, b - 0.45, high + rise), (x - w / 2 - 0.15, b - 0.45, high + rise)], Finish("seam", 0x7C888C))
        back = Frame((x, b - 0.45, 0), 180, w / 2)
        m.glazing(back, -w / 2, w / 2, high + 0.3, high + rise, 0, 9, 1, Finish("smooth", 0x3E5A55), rooms=4)
        for s in (-1, 1):
            tri = [(x + s * w / 2, a, high), (x + s * w / 2, b - 0.45, high), (x + s * w / 2, b - 0.45, high + rise)]
            m.face(tri if s > 0 else tri[::-1], brick)
        m.box(x, b - 0.42, high + rise - 0.04, w + 0.4, 0.3, 0.14, DARK)
    m.face([(a, b, high + 0.02) for a, b in body], DECK)
    # Chimney.
    cx, cy = 6.35, 5.4
    m.box(cx, cy, 0, 2.4, 2.4, 3.0, brick, LIMESTONE)
    tall = 19.5
    m.lathe(cx, cy, [(0.98, 3.0), (0.66, tall), (0.84, tall + 0.2), (0.84, tall + 0.7), (0.7, tall + 0.7), (0.55, tall + 0.7), (0.5, tall - 0.5)], brick, 16)
    for v in (tall - 3.2, tall - 1.8):
        r = 0.98 - 0.32 * (v - 3) / (tall - 3) + 0.02
        m.lathe(cx, cy, [(r, v), (r - 0.01, v + 0.7)], PAINT, 16)
    m.far.append(("wall", cx, cy, 1.9, 1.9, 0, tall))
    # Silos and pipes along the right side.
    for k, sy in enumerate((-4.4, -1.6, 1.2)):
        m.lathe(6.35, sy, [(1.15, 1.6), (1.15, 8.2), (0.4, 9.0), (0.4, 9.3), (0, 9.3)], Finish("corrugated", 0xC3C9CB), 16)
        m.lathe(6.35, sy, [(0.25, 0.7), (1.15, 1.6)], STEEL, 16)
        for t in range(4):
            a = math.pi * (t / 2 + 0.25)
            m.post(6.35 + 0.9 * math.cos(a), sy + 0.9 * math.sin(a), 0, 1.8, 0.15, DARK)
        m.tube([(6.35, sy, 9.2), (6.35, sy, 9.8), (4.6, sy, 9.8), (4.6, sy, 7.2)], 0.13, STEEL, 8)
    m.box(6.35, -1.6, 9.3, 0.8, 7.0, 0.07, DARK)
    m.railing([(6.72, -5.0), (6.72, 1.8)], 9.35, "bars", Finish("smooth", 0xE0B23C), 0.9)
    m.tube([(5.35, 3.4, 2.4), (6.35, 3.4, 2.4), (6.35, 4.4, 2.4)], 0.22, STEEL, 8)
    for k in range(3):
        m.box(-5.6 + k * 1.25, -6.7, 0, 1.0, 0.9, 0.9 - 0.2 * (k % 2), OAK)


def plant(m):
    """A steel-clad hall with tanks, ducts and a loading dock."""
    m.cladding = "panel"
    clad, blue = Finish("corrugated", 0xD3D8D8), Finish("corrugated", 0x3F6F93)
    x, y, w, d, high = -2.2, 1.0, 10.8, 12.4, 7.6
    body = rect(x, y, w, d)
    m.core(x, y, w - 0.8, d - 0.8, 0, high)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, 1.2, CONCRETE) as low, m.facade(f, 1.2, high - 1.7, clad) as mid:
            if i == 0:
                for u in (-3.5, 0.0):
                    low.hole(u, 0.9, 2.7, 0.3)
                    mid.hole(u, 1.2, 2.7, 2.7)
                    m.bar(f, u - 1.35, u + 1.35, 0.9, 3.9, -0.3, -0.22, Finish("corrugated", 0xB4BCBE))
                    m.bar(f, u - 1.6, u + 1.6, 4.0, 4.2, 0, 1.6, blue)
                    for s in (-1, 1):
                        m.bar(f, u + s * 1.5 - 0.12, u + s * 1.5 + 0.12, 0.5, 1.2, 0, 0.35, Finish("smooth", 0xE0B23C))
                low.hole(3.6, 0.06, 1.1, 1.14)
                mid.hole(3.6, 1.2, 1.1, 1.0)
                m.bar(f, 3.05, 4.15, 0.06, 2.2, -0.2, -0.12, blue)
            else:
                for u in spread(3, f.half, 0.5):
                    mid.window(u, 3.6, Window(2.6, 1.1, cols=4, frame=DARK, sill=None))
        m.wall(f, -f.half, f.half, high - 1.7, high, blue)
        m.bar(f, -f.half, f.half, high - 1.74, high - 1.62, 0, 0.08, DARK)
        for u in spread(5, f.half):
            m.bar(f, u - 0.06 + f.half / 5, u + 0.06 + f.half / 5, 0, high, 0, 0.09, DARK, under=False)
    m.gable(x, y, w, d, high, 1.1, Finish("seam", 0x9AA5A8), blue, over=0.3, verge=0.3, trim=DARK)
    for k in range(4):
        px = x - 3.8 + k * 2.5
        m.lathe(px, y, [(0.42, high + 1.0), (0.42, high + 1.7), (0.62, high + 1.8), (0.5, high + 2.2), (0, high + 2.3)], STEEL, 12)
    for s in (-1, 1):
        for k in range(3):
            px, c, slope = x - 3.2 + k * 3.2, 3.2, 1.1 / 6.2
            at = lambda a, e: (px + a, y + s * e, high + 1.1 - e * slope + 0.24)
            q = [at(-0.6, 5.0), at(0.6, 5.0), at(0.6, 1.8), at(-0.6, 1.8)]
            q = q if s < 0 else [q[1], q[0], q[3], q[2]]
            m.face(q, Finish(GLASS), [(0, 0), (1, 0), (1, 1), (0, 1)], (0.3, 0.08, 0.2))
    # Dock, tanks and stack.
    m.box(x - 1.7, -6.0, 0, 6.8, 1.6, 0.9, CONCRETE)
    tx = 5.6
    for sy, r, t in ((-3.4, 1.75, 6.4), (0.6, 1.75, 8.6)):
        m.lathe(tx, sy, [(r, 0.3), (r, t), (r * 0.92, t + 0.25), (0, t + 0.8)], PAINT, 24)
        m.cylinder(tx, sy, 0, 0.3, r + 0.2, CONCRETE, 24)
        for v in (t * 0.33, t * 0.66):
            m.lathe(tx, sy, [(r + 0.03, v), (r + 0.03, v + 0.16)], blue, 24)
        rim = [(tx + (r - 0.05) * math.cos(a), sy + (r - 0.05) * math.sin(a)) for a in (2 * math.pi * k / 10 for k in range(11))]
        m.railing(rim, t, "bars", Finish("smooth", 0xE0B23C), 0.8)
        for s in (-0.22, 0.22):
            m.post(tx + s, sy - r - 0.12, 0.3, t + 0.8, 0.06, DARK)
        for k in range(int(t / 0.45)):
            m.box(tx, sy - r - 0.12, 0.6 + k * 0.45, 0.44, 0.05, 0.05, DARK)
    for v in (3.0, 3.5):
        m.tube([(3.0, 2.4 + v / 4, v), (tx, 2.4 + v / 4, v), (tx, 1.8, v)], 0.14, Finish("smooth", 0xC96A35), 8)
    m.far.append(("wall", 5.4, 5.6, 1.2, 1.2, 0, 15.9))
    m.lathe(5.4, 5.6, [(0.62, 0), (0.5, 15.4), (0.58, 15.45), (0.58, 15.9), (0.42, 15.9), (0.42, 15.0)], STEEL, 14)
    for v in (12.0, 14.2):
        m.lathe(5.4, 5.6, [(0.56, v), (0.55, v + 0.8)], Finish("smooth", 0xC8453E), 14)
    m.tube([(3.0, 5.6, 6.0), (5.4, 5.6, 6.0)], 0.4, STEEL, 10)


def cross(m, f, u, v, size, n, finish=GREEN, back=False):
    a, b = size / 2, size / 6
    m.bar(f, u - b, u + b, v - a, v + a, n, n + 0.12, finish, back=back)
    m.bar(f, u - a, u - b, v - b, v + b, n, n + 0.12, finish, back=back)
    m.bar(f, u + b, u + a, v - b, v + b, n, n + 0.12, finish, back=back)


def clinic(m):
    """A low white clinic with a green cross, a canopy and a garden."""
    cedar = Finish("wood", 0xB98452)
    m.yard(0, 0, 15.2, 14.6, PAVING, 0.05)
    white = Finish("plaster", 0xF1F0EA)
    body, floor = rect(-0.8, 1.8, 12.8, 9.4), 3.6
    top = 2 * floor
    m.core(-0.8, 1.8, 11.8, 8.4, 0, top)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, floor, white if i else GREY_STONE) as wall:
            if i == 0:
                wall.shopfront(1.0, 0.06, 5.0, 2.9, WHITE, 4, door=1, base=0.0)
                wall.window(-4.3, 1.0, Window(2.8, 1.7, cols=3, frame=DARK, sill=None))
                wall.window(5.0, 1.0, Window(1.4, 1.7, cols=2, frame=DARK, sill=None))
            else:
                wall.row(spread(3, f.half, 0.5), 1.0, Window(2.0, 1.6, cols=2, frame=DARK, sill=None))
        with m.facade(f, floor, top, white) as wall:
            count = 4 if i % 2 == 0 else 3
            for j, u in enumerate(spread(count, f.half, 0.5)):
                wall.window(u, floor + 0.85, Window(2.0, 1.8, cols=2, frame=DARK, sill=None))
                m.bar(f, u + 1.02, u + 1.42, floor + 0.85, floor + 2.65, 0, 0.05, GREEN if j % 2 else cedar)
        m.bar(f, -f.half, f.half, floor - 0.12, floor + 0.12, 0, 0.12, GREEN)
    m.flat_roof(body, top, white, 0.6, WHITE)
    front = edges(body)[0]
    m.bar(front, -2.2, 4.4, 3.0, 3.25, 0, 2.8, WHITE)
    for u in (-1.9, 4.1):
        p = front.at(u, 0, 2.5)
        m.post(p.x, p.y, 0, 3.0, 0.16, STEEL)
    # Sign tower with a cross on each side.
    tx, ty, tall = 6.5, -1.6, 11.4
    m.slab(rect(tx, ty, 1.9, 1.9), 0, tall, white._replace(material="panel"), GREEN)
    m.far.append(("wall", tx, ty, 1.9, 1.9, 0, tall))
    for f in sides(tx, ty, 1.9, 1.9):
        cross(m, f, 0, tall - 1.3, 1.5, 0)
        m.bar(f, -0.95, 0.95, tall - 0.18, tall, 0, 0.06, GREEN)
    m.solar(-3.0, 1.6, top + 0.15, 5, 2)
    m.penthouse(2.8, 3.9, top + 0.15, 3.0, 2.8, 2.4, white)
    m.cooler(-5.4, 4.6, top + 0.15)
    for x, w in ((-5.2, 3.6), (6.0, 2.2)):
        m.planter(x, -5.7, 0.05, w, 1.0, 0.5, CONCRETE)
    m.hedge(-7.1, 1.6, 0.6, 9.0, 0.9, 0.05)


def hospital(m):
    """A ward tower on a podium, with a helipad and an ambulance bay."""
    white = Finish("plaster", 0xEFEFEA)
    teal = Finish("smooth", 0x3E8E8A)
    podium, base = rect(0, 0, 15.4, 15.0), 4.2
    m.core(0, 0.4, 14.0, 13.0, 0, base)
    for i, f in enumerate(edges(podium)):
        with m.facade(f, 0, base, GREY_STONE) as wall:
            if i == 0:
                wall.shopfront(-2.6, 0.06, 7.0, 3.3, WHITE, 6, door=2, base=0.0)
                wall.hole(4.8, 0.05, 3.8, 3.2)
                m.bar(f, 2.9, 6.7, 0.05, 3.25, -0.5, -0.42, Finish("corrugated", 0xD8DCDC))
            else:
                wall.row(spread(4, f.half, 0.5), 1.0, Window(2.4, 1.9, cols=3, frame=DARK, sill=None))
        m.bar(f, -f.half, f.half, base - 0.55, base - 0.15, 0, 0.1, teal)
    front = edges(podium)[0]
    m.bar(front, -6.0, 0.8, 3.45, 3.65, 0, 0.35, WHITE)
    m.bar(front, 2.6, 7.1, 3.35, 3.6, 0, 0.35, Finish("smooth", 0xC8453E))
    m.flat_roof(podium, base, GREY_STONE, 0.5, WHITE, Finish("grass", 0x7C9450))
    floors, h = 7, 3.3
    wards = rect(0.4, 1.4, 13.0, 9.0)
    top = base + floors * h
    m.core(0.4, 1.4, 12.0, 8.0, base, top)
    for i, f in enumerate(edges(wards)):
        for k in range(floors):
            v = base + k * h
            if i % 2 == 0:
                with m.facade(f, v, v + h, white) as wall:
                    for j, u in enumerate(spread(5, f.half, 0.3)):
                        wall.window(u, v + 0.8, Window(1.95, 1.75, cols=2, frame=DARK, sill=None, inset=0.2))
                m.bar(f, -f.half, f.half, v + 2.62, v + 2.74, 0, 0.55, WHITE)
                m.bar(f, -f.half, f.half, v - 0.05, v + 0.5, 0, 0.07, teal if k % 2 else white, ends=False)
            else:
                with m.facade(f, v, v + h, white) as wall:
                    wall.window(0, v + 0.35, Window(2.6, 2.5, cols=3, frame=DARK, sill=None))
                    wall.row([-3.0, 3.0], v + 0.9, Window(1.2, 1.5, cols=2, frame=DARK, sill=None))
    m.flat_roof(wards, top, white, 0.6, WHITE)
    # The lift core rises past the roof and carries the cross.
    lift = rect(-4.6, -3.4, 3.6, 2.6)
    high = top + 4.2
    m.slab(lift, base, high, white._replace(material="panel"), DECK)
    m.far.append(("wall", -4.6, -3.4, 3.6, 2.6, base, high))
    f0, f1, _, f3 = edges(lift)
    m.glazing(f0.moved(n=0.05), -0.7, 0.7, base + 0.6, top, 0, 1, floors, DARK, rooms=1)
    cross(m, f0, 0, high - 1.6, 2.2, 0)
    cross(m, f1, 0, high - 1.6, 1.8, 0)
    cross(m, f3, 0, high - 1.6, 1.8, 0)
    # Helipad on a steel frame.
    px, py, z, r = 2.3, 1.6, top + 2.2, 3.9
    m.slab(rect(-3.8, 3.4, 3.6, 4.2), top + 0.1, top + 3.0, white, DECK)
    for a in range(6):
        t = math.pi * a / 3
        m.tube([(px + 2.6 * math.cos(t), py + 2.6 * math.sin(t), top + 0.1), (px + 3.3 * math.cos(t), py + 3.3 * math.sin(t), z)], 0.12, STEEL, 6)
    disc = lambda q, v: [(px + q * math.cos(t), py + q * math.sin(t), v) for t in (2 * math.pi * k / 28 for k in range(28))]
    m.cylinder(px, py, z, z + 0.28, r, STEEL, 28, Finish("smooth", 0x4C5A5C))
    outer, inner = disc(3.35, z + 0.3), disc(3.0, z + 0.3)
    for k in range(28):
        j = (k + 1) % 28
        m.face([outer[k], outer[j], inner[j], inner[k]], Finish("smooth", 0xE8C94A))
    for a, b, w, d in ((-0.95, 0, 0.45, 2.7), (0.95, 0, 0.45, 2.7), (0, 0, 1.5, 0.45)):
        m.face([(x, y, z + 0.31) for x, y in rect(px + a, py + b, w, d)], WHITE)
    rim = [(p[0], p[1]) for p in disc(r + 0.35, 0)]
    m.ring(rim, [(-0.35, z + 0.2), (0.0, z + 0.32), (-0.02, z + 0.36), (-0.35, z + 0.24)], DARK)
    for x, w in ((-5.4, 3.4), (5.9, 2.6)):
        m.planter(x, -6.6, base + 0.15, w, 0.8, 0.45, CONCRETE)


# Modern workplaces that suit every nation, and Western styles that none uses yet.
DESIGNS = [office, bureau, factory, plant, clinic, hospital]
