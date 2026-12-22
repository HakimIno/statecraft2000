"""Shops, offices, industry and public services."""
from kit import *

FLOOR = 3.4
GREEN = Finish("smooth", 0x2F8F5B)
PAINT = Finish("smooth", 0xF2F1EC)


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


def shop(m):
    """A corner shop with a home above it."""
    z, floor, eaves = 0.12, 3.5, 6.7
    x, y, w, d = 0, 1.2, 11.0, 9.0
    body = rect(x, y, w, d)
    m.yard(0, 0, 12.6, 13.2, PAVING, 0.06)
    m.core(x, y, w - 0.9, d - 0.9, 0, eaves)
    m.far.append(("wall", x, y, w - 0.6, d - 0.6, eaves, eaves + 2.1))
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, floor, Finish("wood", 0x3F6660) if i == 0 else RED_BRICK) as wall:
            if i == 0:
                wall.shopfront(-2.7, z, 4.2, 2.65, WHITE, 3)
                wall.shopfront(2.0, z, 4.0, 2.65, WHITE, 3, door=0)
                wall.door(4.75, z, 0.95, 2.2, ACCENT, fanlight=0.4)
            elif i == 1:
                wall.shopfront(-2.6, z, 2.8, 2.65, WHITE, 2)
                wall.window(2.3, 1.3, Window(1.4, 1.3, cols=2, head=LIMESTONE))
            else:
                wall.row(spread(3, f.half, 0.5), 1.4, Window(1.2, 1.2, cols=2, head=LIMESTONE))
        with m.facade(f, floor, eaves, RED_BRICK) as wall:
            wall.row(spread(4 if i % 2 == 0 else 3, f.half, 0.4), floor + 0.75, Window(1.15, 1.6, cols=2, rows=2, head=LIMESTONE, flowers=i == 0))
    front, side = edges(body)[:2]
    m.bar(front, -5.5, 5.5, 2.95, 3.55, 0, 0.18, Finish("smooth", 0x2B4A46))
    for k in range(12):
        # A plain row of studs in place of lettering.
        m.bar(front, -3.6 + k * 0.42, -3.36 + k * 0.42, 3.13, 3.37, 0.18, 0.22, Finish("smooth", 0xE2B65A))
    m.awning(front, -0.4, 2.9, 9.0, 1.5, 0.55, ACCENT)
    m.awning(side, -2.6, 2.9, 3.2, 1.2, 0.5, ACCENT)
    m.band(body, floor + 0.1, LIMESTONE, 0.08, 0.18)
    m.cornice(body, eaves - 0.05, WHITE, 0.4, 0.4)
    m.ring(body, [(0.1, eaves + 0.35), (-0.5, eaves + 2.1)], SLATE)
    top = offset(body, -0.5)
    m.ring(top, [(0.1, eaves + 2.05), (0.1, eaves + 2.2), (-0.2, eaves + 2.2)], WHITE)
    m.face([(a, b, eaves + 2.15) for a, b in top], DECK)
    for u in (-3.4, 0, 3.4):
        m.dormer(front.moved(u=u, n=0.2), 0, eaves + 0.45, Window(1.05, 1.1, cols=2, rows=2, arch=0.25, inset=0.08), 1.2, WHITE, SLATE, 0.4)
    m.chimney(3.9, 3.4, eaves + 1.6, eaves + 3.8, RED_BRICK)
    m.cooler(-2.6, 2.6, eaves + 2.15)
    # Crates of fruit on the pavement.
    for k in range(6):
        px = -4.4 + k * 0.95
        m.box(px, -4.1, 0.06, 0.8, 0.75, 0.55, OAK)
        m.blob(px, -4.1, 0.66, 0.33, Finish("leaves", [0xD8572F, 0xE8B23A, 0x7FA13C][k % 3]), 0.6)
    parasol(m, 4.6, -4.7, 0.06)
    for px in (-5.8, 5.9):
        m.planter(px, -5.6, 0.06, 0.7, 0.7, 0.6, Finish("smooth", 0xA5573A))


def cafe(m):
    """A glass-fronted cafe with a planted roof terrace and tables outside."""
    cedar = Finish("wood", 0xA9743F)
    m.yard(0, 0, 14.6, 14.2, Finish("paving", 0xC5B59B), 0.06)
    body, high = rect(0.5, 2.0, 12.0, 8.6), 4.0
    m.core(0.5, 2.6, 10.8, 6.2, 0, high)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, high, cedar if i % 2 == 0 else BUFF_BRICK) as wall:
            if i == 0:
                wall.shopfront(0, 0.08, 11.0, 3.0, DARK, 8, door=3, base=0.0)
            else:
                wall.row(spread(3, f.half, 0.6), 1.0, Window(1.8, 2.0, cols=2, rows=2, frame=DARK, sill=None))
    front = edges(body)[0]
    m.awning(front, 0, 3.55, 11.6, 1.9, 0.6, ACCENT)
    m.flat_roof(body, high, cedar, 0.35, DARK, Finish("wood", 0xB58E63))
    f, z = body, high + 0.15
    rail = offset(body, -0.25)
    m.railing(rail + rail[:1], z + 0.3, "bars", DARK, 0.85)
    room = rect(3.4, 3.4, 5.4, 5.0)
    m.core(3.4, 3.4, 4.8, 4.4, z, z + 2.8)
    for i, s in enumerate(edges(room)):
        with m.facade(s, z, z + 3.0, BUFF_BRICK) as wall:
            if i in (0, 3):
                wall.shopfront(0, z + 0.05, 3.8, 2.4, DARK, 4, door=1, base=0.0)
            else:
                wall.window(0, z + 0.9, Window(1.6, 1.4, cols=2, frame=DARK, sill=None))
    m.slab(offset(room, 0.6), z + 3.0, z + 3.25, DARK, Finish("leaves", 0x7C9450), cedar)
    # A cup on the roof tells passers-by what is sold here.
    sx, sy, sz = 3.4, 2.2, z + 3.25
    m.lathe(sx, sy, [(0.5, sz), (0.55, sz + 0.12), (0.2, sz + 0.12)], WHITE, 14)
    m.lathe(sx, sy, [(0.3, sz + 0.12), (0.62, sz + 0.55), (0.68, sz + 1.15), (0.58, sz + 1.15), (0.55, sz + 1.02), (0, sz + 1.02)], WHITE, 14)
    m.cylinder(sx, sy, sz + 1.0, sz + 1.04, 0.56, Finish("smooth", 0x5B3A24), 14)
    m.tube([(sx + 0.6, sy, sz + 0.98), (sx + 1.0, sy, sz + 0.9), (sx + 1.0, sy, sz + 0.55), (sx + 0.55, sy, sz + 0.45)], 0.07, WHITE, 6)
    parasol(m, -3.6, 1.0, z, ACCENT)
    parasol(m, -1.2, 3.8, z, ACCENT)
    parasol(m, -3.8, 4.2, z, ACCENT)
    for px in (-5.0, -1.7, 1.9, 5.2):
        parasol(m, px, -5.2, 0.06, ACCENT, 1.25)
    for px in (-6.7, 0.1, 6.9):
        m.planter(px, -6.4, 0.06, 0.8, 0.9, 0.55, CONCRETE)
    m.planter(-4.9, 5.7, z, 0.8, 0.6, 0.5, CONCRETE)


def market(m):
    """An iron and glass market hall on brick arches."""
    iron = Finish("smooth", 0x2F5D50)
    w, d, y, wall_top = 15.0, 13.6, 0.4, 5.0
    body = rect(0, y, w, d)
    m.core(0, y, w - 2, d - 2, 0, wall_top, 1.0)
    m.far.append(("roof", 0, y, 11.6, 10.2, wall_top, wall_top + 2.6))
    for i, f in enumerate(edges(body)):
        count = 5 if i % 2 == 0 else 4
        bays = spread(count, f.half, 0.3)
        with m.facade(f, 0, wall_top, RED_BRICK) as wall:
            for j, u in enumerate(bays):
                arch = Window(2.3, 3.9, cols=4, rows=3, arch=1.15, frame=iron, sill=None, surround=LIMESTONE, inset=0.35)
                if i == 0 and j == count // 2:
                    arch = arch.but(cols=2, rows=2)
                wall.window(u, 0.1, arch)
        gap = (bays[1] - bays[0]) / 2
        for u in [bays[0] - gap] + [u + gap for u in bays]:
            u = max(-f.half + 0.26, min(f.half - 0.26, u))
            m.bar(f, u - 0.26, u + 0.26, 0, wall_top, 0, 0.18, LIMESTONE)
    m.cornice(body, wall_top, LIMESTONE, 0.4, 0.4)
    # Two rising roofs with a glass band between them.
    hall = offset(body, -0.1)
    m.ring(hall, [(0.45, wall_top + 0.4), (-2.7, wall_top + 2.3)], Finish("seam", 0x6F7F86))
    upper = offset(body, -2.8)
    for f in edges(upper):
        m.glazing(f, -f.half, f.half, wall_top + 2.2, wall_top + 3.7, 0, round(f.half * 2 / 0.9), 1, iron)
    ux, uy = w - 5.6, d - 5.6
    m.gable(0, y, ux, uy, wall_top + 3.7, 2.2, Finish("seam", 0x6F7F86), iron, over=0.5, verge=0.5, trim=iron)
    for s in (-1, 1):
        # Skylights along the ridge.
        for k in range(5):
            px = -ux / 2 + ux * (k + 0.5) / 5
            slope = 2.2 / (uy / 2)
            at = lambda a, c: (px + a, y + s * c, wall_top + 3.7 + 2.2 - c * slope + 0.24)
            q = [at(-0.7, 2.9), at(0.7, 2.9), at(0.7, 0.8), at(-0.7, 0.8)]
            q = q if s < 0 else [q[1], q[0], q[3], q[2]]
            m.face(q, Finish(GLASS), [(0, 0), (1, 0), (1, 1), (0, 1)], (0.1 * k, 0.1, 0.12))
            for a in (-0.7, 0.0, 0.7):
                m.tube([at(a, 2.9), at(a, 0.8)], 0.045, iron, 4)
    m.lathe(0, y, [(0.9, wall_top + 5.7), (0.9, wall_top + 6.6), (1.15, wall_top + 6.65), (0.9, wall_top + 7.1), (0.35, wall_top + 7.5), (0.06, wall_top + 7.7), (0.04, wall_top + 8.8), (0, wall_top + 8.8)], COPPER, 10)
    front = edges(body)[0]
    # A clock above the entrance.
    m.bar(front, -1.5, 1.5, wall_top + 0.3, wall_top + 1.6, -0.5, 0.1, LIMESTONE, back=True)
    g = front.moved(v=wall_top + 1.6)
    m.face([g.at(-1.7, 0, 0.12), g.at(1.7, 0, 0.12), g.at(0, 0.8, 0.12)], LIMESTONE)
    m.face([g.at(1.7, 0, -0.5), g.at(-1.7, 0, -0.5), g.at(0, 0.8, -0.5)], LIMESTONE)
    for s in (-1, 1):
        q = [g.at(s * 1.7, 0, 0.12), g.at(s * 1.7, 0, -0.5), g.at(0, 0.8, -0.5), g.at(0, 0.8, 0.12)]
        m.face(q if s > 0 else q[::-1], LIMESTONE)
    dial = [(0.5 * math.cos(t), 0.95 + 0.5 * math.sin(t)) for t in (2 * math.pi * k / 16 for k in range(16))]
    m.face([front.at(u, wall_top + v, 0.13) for u, v in dial], WHITE)
    m.bar(front, -0.03, 0.03, wall_top + 0.93, wall_top + 1.35, 0.13, 0.15, DARK)
    m.bar(front, 0.0, 0.28, wall_top + 0.92, wall_top + 0.98, 0.13, 0.15, DARK)
    for j, u in enumerate((-5.8, -2.95, 2.95, 5.8)):
        m.awning(front, u, 2.7, 2.4, 1.0, 0.45, ACCENT if j % 2 else Finish("smooth", 0xB4483A))


def arcade(m):
    """Shops behind a stone colonnade, offices above and a corner turret."""
    base, floors = 4.4, 3
    body = rect(0, 0.4, 14.2, 12.8)
    top = base + floors * FLOOR
    m.core(-0.75, 1.2, 11.3, 9.0, 0, top)
    tall = Window(1.25, 2.2, cols=2, rows=2, surround=PALE, sill=PALE, frame=BRONZE)
    walls = edges(body)
    for i, f in enumerate(walls):
        with m.facade(f, 0, base, LIMESTONE) as wall:
            if i < 2:
                bays = spread(5 if i == 0 else 4, f.half, 0.35)
                for u in bays:
                    wall.hole(u, 0.05, 2.1, 3.65, 1.05)
                    shape = outline(u, 0.05, 2.1, 3.65, 1.05)
                    for a, b in zip(shape, shape[1:] + shape[:1]):
                        m.face([f.at(*a, 0), f.at(*b, 0), f.at(*b, -0.5), f.at(*a, -0.5)], LIMESTONE)
                    m.surround(f, u, 0.05, Window(2.1, 3.65, arch=1.05, surround=PALE), 0.16, 0.06)
                    m.bar(f, u - 0.14, u + 0.14, 3.6, 4.0, 0, 0.14, PALE)
                rear = f.moved(n=-1.5)
                m.glazing(rear, -f.half + 0.2, f.half - 0.2, 0.05, 3.7, 0, 12, 1, BRONZE, rooms=5)
                m.awning(rear, 0, 3.4, 2 * f.half - 2.4, 0.9, 0.5, ACCENT)
                m.face([f.at(-f.half, 3.72, -1.5), f.at(f.half, 3.72, -1.5), f.at(f.half, 3.72, 0), f.at(-f.half, 3.72, 0)], PALE)
                # Just above the arches' own sills, which would show through.
                m.face([f.at(-f.half, 0.08, 0), f.at(f.half, 0.08, 0), f.at(f.half, 0.08, -1.5), f.at(-f.half, 0.08, -1.5)], PAVING)
            else:
                for u in spread(4, f.half, 0.5):
                    wall.shopfront(u, 0.06, 2.2, 3.0, BRONZE, 2)
        us = spread(6 if i % 2 == 0 else 5, f.half, 0.5)
        for k in range(floors):
            v = base + k * FLOOR
            with m.facade(f, v, v + FLOOR, LIMESTONE) as wall:
                wall.row(us, v + 0.6, tall.but(arch=0.62 if k == floors - 1 else 0))
        gap = (us[1] - us[0]) / 2
        for u in [u + gap for u in us[:-1]]:
            m.bar(f, u - 0.17, u + 0.17, base + 0.3, top - 0.3, 0, 0.13, PALE)
            m.bar(f, u - 0.24, u + 0.24, top - 0.55, top - 0.3, 0, 0.2, PALE)
    m.band(body, base - 0.15, PALE, 0.25, 0.4)
    m.dentils(body, top - 0.28, PALE, 0.5, 0.2, 0.3)
    m.cornice(body, top - 0.05, PALE, 0.6, 0.6)
    m.flat_roof(body, top + 0.2, LIMESTONE, 0.8, PALE)
    # The turret stands on the corner the camera sees.
    tx, ty = 5.9, -4.8
    r = 2.0
    for k in range(floors + 1):
        v = base + k * FLOOR
        for j in range(12):
            f = Frame((tx, ty, 0), 30 * j).moved(n=r * math.cos(math.pi / 12))
            half = r * math.sin(math.pi / 12)
            with m.facade(f, v, v + FLOOR, LIMESTONE, -half, half) as wall:
                wall.window(0, v + 0.6, Window(0.62, 2.1, cols=1, rows=2, arch=0.31, frame=BRONZE, sill=None))
    circle = [(tx + r * math.cos(math.pi * k / 6 + math.pi / 12), ty + r * math.sin(math.pi * k / 6 + math.pi / 12)) for k in range(12)]
    m.ring(circle, [(-1.4, base - 1.2), (-0.5, base - 0.5), (0.12, base - 0.2), (0.12, base + 0.15), (0, base + 0.15)], PALE)
    z = base + (floors + 1) * FLOOR
    m.cornice(circle, z - 0.1, PALE, 0.4, 0.45)
    dome = [(r * math.cos(t) + 0.1, z + 0.35 + 2.3 * math.sin(t)) for t in (math.pi / 2 * k / 7 for k in range(8))]
    m.lathe(tx, ty, dome[:-1] + [(0.35, z + 2.65)], COPPER, 24)
    m.lathe(tx, ty, [(0.35, z + 2.6), (0.35, z + 3.3), (0.5, z + 3.35), (0.1, z + 3.8), (0.04, z + 5.2), (0, z + 5.2)], COPPER, 10)
    # Glass roof over the inner court.
    z = top + 0.35
    m.shed((-1.6, 1.0, 7.4, 3.0), z + 0.5, z + 1.8, Finish("seam", 0x7D8A90), PALE, 0.2, DARK)
    m.cooler(-5.0, 4.6, z)
    m.cooler(-3.4, 4.6, z)
    m.penthouse(3.6, 4.2, z, 3.2, 2.8, 2.5, LIMESTONE)


def exchange(m):
    """A bank with a temple front, a rusticated base and a copper dome."""
    base, floors, y = 4.8, 3, 1.8
    body = rect(0, y, 14.4, 10.8)
    top = base + floors * FLOOR
    front = edges(body)[0]
    m.core(0, y, 13.4, 9.6, 0, top)
    big = Window(1.4, 2.2, cols=2, rows=3, surround=PALE, sill=PALE, frame=BRONZE)
    for i, f in enumerate(edges(body)):
        us = [-5.4, -2.7, 0, 2.7, 5.4] if i % 2 == 0 else spread(4, f.half, 0.6)
        with m.facade(f, 0, base, GREY_STONE) as wall:
            for u in us:
                if i == 0 and u == 0:
                    wall.door(0, 1.2, 1.9, 2.7, BRONZE, leaves=2, fanlight=0.6)
                else:
                    wall.window(u, 1.5, big.but(h=2.4, arch=0.7, surround=None, sill=LIMESTONE))
        for k in range(floors):
            v = base + k * FLOOR
            with m.facade(f, v, v + FLOOR, LIMESTONE) as wall:
                wall.row(us, v + 0.6, big.but(h=2.2 if k < 2 else 1.7))
        m.bar(f, -f.half, f.half, 0, 1.0, 0, 0.14, GREY_STONE, under=False)
    m.band(body, base - 0.2, PALE, 0.16, 0.4)
    m.quoins(body, base + 0.3, top - 0.2, PALE, 0.55, 0.07)
    # Portico: steps, six columns through two floors, entablature, pediment.
    d, half = 2.7, 4.6
    deck = 1.2
    m.bar(front, -half, half, 0, deck, 0, d, GREY_STONE, under=False)
    m.steps(front.moved(n=d), 0, 6.4, deck, 6, 0.27, LIMESTONE)
    for s in (-1, 1):
        m.bar(front.moved(n=d), *sorted((s * 3.3, s * half)), 0, deck, 0, 1.65, GREY_STONE, under=False)
        lx, ly = s * 3.95, front.origin.y - d - 1.1
        m.lathe(lx, ly, [(0.3, deck), (0.12, deck + 0.3), (0.09, deck + 1.4), (0.26, deck + 1.5), (0.3, deck + 1.85), (0.1, deck + 2.15), (0, deck + 2.2)], BRONZE, 10)
    head = base + 2 * FLOOR
    for k in range(6):
        u = -half + 0.5 + k * (2 * half - 1.0) / 5
        m.column(u, front.origin.y - d + 0.5, deck, head, 0.36, PALE, 14)
    m.bar(front, -half - 0.1, half + 0.1, head, head + 0.95, 0, d + 0.1, PALE)
    m.bar(front, -half - 0.35, half + 0.35, head + 0.95, head + 1.2, 0, d + 0.35, PALE)
    p = front.moved(v=head + 1.2, n=d + 0.1)
    rise = 1.75
    m.face([p.at(-half, 0), p.at(half, 0), p.at(0, rise)], LIMESTONE)
    for s in (-1, 1):
        q = [p.at(s * (half + 0.4), 0, 0.3), p.at(s * (half + 0.4), 0, -d), p.at(0, rise + 0.16, -d), p.at(0, rise + 0.16, 0.3)]
        q = q if s > 0 else q[::-1]
        m.face([c + UP * 0.22 for c in q], ZINC)
        m.face(q[::-1], PALE)
        for a, b in zip(q, q[1:] + q[:1]):
            m.face([a, b, b + UP * 0.22, a + UP * 0.22], PALE)
    disc = [(0.62 * math.cos(t), 0.72 + 0.62 * math.sin(t)) for t in (2 * math.pi * k / 16 for k in range(16))]
    m.face([p.at(u, v, 0.06) for u, v in disc], Finish("smooth", 0xD6B46A))
    m.dentils(body, top - 0.25, PALE, 0.5, 0.2, 0.32)
    m.cornice(body, top, PALE, 0.65, 0.65)
    m.flat_roof(body, top + 0.3, LIMESTONE, 0.8, PALE)
    # Drum and dome.
    z, r, cy = top + 0.45, 3.5, 2.0
    m.far.append(("wall", 0, cy, 1.6 * r, 1.6 * r, top, z + 5))
    drum = [(r * math.cos(math.pi * (k + 0.5) / 8), cy + r * math.sin(math.pi * (k + 0.5) / 8)) for k in range(16)]
    for f in edges(drum):
        with m.facade(f, z, z + 2.6, LIMESTONE) as wall:
            wall.window(0, z + 0.6, Window(0.72, 1.6, cols=1, rows=2, arch=0.36, frame=BRONZE, sill=None))
        m.bar(f, -f.half - 0.02, -f.half + 0.2, z, z + 2.6, 0, 0.16, PALE)
    m.cornice(drum, z + 2.5, PALE, 0.35, 0.4)
    dome = [(r * math.cos(t) + 0.05, z + 2.9 + 3.0 * math.sin(t)) for t in (math.pi / 2 * k / 8 for k in range(8))]
    m.lathe(0, cy, dome + [(0.6, z + 5.9)], COPPER, 32)
    m.lathe(0, cy, [(0.6, z + 5.8), (0.6, z + 6.9), (0.8, z + 6.95), (0.5, z + 7.4), (0.1, z + 7.7), (0.05, z + 9.4), (0, z + 9.4)], PALE, 12)
    m.cooler(-5.6, 5.4, top + 0.45)
    m.cooler(5.6, 5.4, top + 0.45)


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


def spire(m):
    """A slender glass tower that steps in twice under a mast."""
    metal = Finish("smooth", 0xC4CCD0)
    dark = Finish("smooth", 0x5F727C)
    parts = [(14.0, 13.4, 5), (11.6, 11.2, 5), (9.0, 8.8, 4)]
    z = 0.0
    for n, (w, d, floors) in enumerate(parts):
        cut = 1.5
        a, b = w / 2, d / 2
        body = [(-a + cut, -b), (a - cut, -b), (a, -b + cut), (a, b - cut), (a - cut, b), (-a + cut, b), (-a, b - cut), (-a, -b + cut)]
        high = floors * FLOOR + (1.4 if n == 0 else 0)
        m.core(0, 0, w - 2.4, d - 2.4, z, z + high, 1.0)
        for i, f in enumerate(edges(body)):
            wide = i % 2 == 0
            count = max(2, round(f.half * 2 / 1.45)) if wide else 1
            v = z
            for k in range(floors):
                h = FLOOR + (1.4 if n == 0 and k == 0 else 0)
                m.glazing(f, -f.half, f.half, v + 0.08, v + h - 0.45, 0, count, 1 if h < 4 else 2, dark, 0.06, 0.05, rooms=max(1, round(f.half * 2 / 3.6)))
                m.bar(f, -f.half, f.half, v + h - 0.45, v + h + 0.08, -0.05, 0.07, metal if k == floors - 1 else dark, ends=False)
                v += h
            if wide:
                for u in (-f.half, f.half):
                    m.bar(f, u - 0.13, u + 0.13, z, z + high + 0.9, -0.05, 0.22, metal)
                # Bracing climbs the face in long diagonals.
                spans = 1 if floors < 5 else 2
                for k in range(spans):
                    lo, hi = z + high * k / spans, z + high * (k + 1) / spans
                    s = 1 if k % 2 == 0 else -1
                    m.tube([f.at(-s * f.half, lo, 0.14), f.at(s * f.half, hi, 0.14)], 0.12, metal, 4)
        z += high
        m.flat_roof(body, z, dark, 0.9, metal, PAVING)
        if n < 2:
            up, ud = parts[n + 1][:2]
            for s in (-1, 1):
                m.planter(0, s * (d + ud) / 4, z + 0.15, up - 3, 0.6, 0.5, CONCRETE)
                m.planter(s * (w + up) / 4, 0, z + 0.15, 0.6, ud - 3, 0.5, CONCRETE)
    front = Frame((0, -6.7, 0), 0)
    m.bar(front, -2.6, 2.6, 3.3, 3.55, 0, 1.0, metal)
    m.slab(rect(0, 0.4, 5.0, 4.6), z + 0.1, z + 3.2, Finish("corrugated", 0x8F999D), DECK)
    m.lathe(0, 0.4, [(0.5, z + 3.2), (0.42, z + 5.4), (0.22, z + 5.5), (0.18, z + 9.0), (0.08, z + 9.1), (0.05, z + 13.0), (0, z + 13.0)], metal, 10)
    for x in (-1.7, 1.7):
        m.cooler(x, 0.4, z + 3.2)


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
    m.flat_roof(podium, base, GREY_STONE, 0.5, WHITE, Finish("leaves", 0x7C9450))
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
SPARE = [shop, cafe, market, arcade, exchange, spire]
