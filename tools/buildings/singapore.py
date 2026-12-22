"""Singapore: tropical bungalows, painted shophouses, public flats, sky gardens."""
from details import *

TERRACOTTA = Finish("tiles", 0xB9603C)
TIMBER = Finish("smooth", 0x2B2F30)
LIME = Finish("plaster", 0xF2EEE2)
CHICK = Finish("wood", 0xC2A878)


def shutters(m, f, u, v, w, h, paint, arch=0.0):
    """Louvred timber shutters over a tall window."""
    for s in (-1, 1):
        a, b = sorted((u, u + s * w / 2))
        m.bar(f, a + 0.02, b - 0.02, v, v + h, 0.0, 0.06, paint)
        for k in range(int(h / 0.2)):
            y = v + 0.1 + k * 0.2
            m.bar(f, a + 0.1, b - 0.1, y, y + 0.05, 0.06, 0.09, paint, ends=False, under=False)
    if arch:
        fan = outline(u, v + h, w, arch, arch * 0.98, 8)
        m.face([f.at(p, q, 0.02) for p, q in fan], Finish("smooth", 0xDDE7E4))
        for k in range(1, 6):
            t = math.pi * k / 6
            m.tube([f.at(u, v + h, 0.05), f.at(u + w / 2 * math.cos(t), v + h + arch * math.sin(t), 0.05)], 0.025, paint, 4)


def singapore_house(m):
    """A black-and-white bungalow: deep tiled eaves around cool verandas."""
    m.box(0, 0, 0, 15.6, 15.2, 0.06, Finish("leaves", 0x6C9A40))
    m.yard(1.0, -5.6, 3.2, 4.0, Finish("gravel", 0xC9A98A), 0.09)
    x, y, w, d, base, one, two = 0, 1.2, 11.6, 9.4, 0.6, 3.9, 7.0
    m.box(x, y, 0, w, d, base, LIME)
    inner = rect(x, y + 0.3, w - 2.6, d - 2.8)
    m.core(x, y + 0.3, w - 3.4, d - 3.6, base, two, 0.4)
    for k, (v0, v1) in enumerate(((base, one), (one, two))):
        for i, f in enumerate(edges(inner)):
            with m.facade(f, v0, v1, LIME) as g:
                for u in spread(4 if i % 2 == 0 else 3, f.half, 0.2):
                    g.door(u, v0 + 0.08, 1.2, 2.25, TIMBER, leaves=2, fanlight=0.35)
        # The veranda's posts, rail and split-bamboo blinds.
        out = rect(x, y, w - 0.3, d - 0.3)
        for i, f in enumerate(edges(out)):
            bays = 5 if i % 2 == 0 else 4
            marks = [-f.half + 2 * f.half * n / bays for n in range(bays + 1)]
            for u in marks:
                p = f.at(u, 0, 0)
                m.post(p.x, p.y, v0, v1, 0.22, LIME if k == 0 else TIMBER)
            m.bar(f, -f.half, f.half, v1 - 0.35, v1 - 0.12, -0.08, 0.1, TIMBER, back=True)
            for n, (a, b) in enumerate(zip(marks, marks[1:])):
                if k == 1:
                    lattice(m, f, a + 0.1, b - 0.1, v0 + 0.1, v0 + 0.95, TIMBER, 0.0, 0.2, 1, 0.045)
                    drop = [0.55, 1.35, 0.9, 1.6, 0.7][(n * 3 + i) % 5]
                    m.bar(f, a + 0.12, b - 0.12, v1 - 0.35 - drop, v1 - 0.35, 0.02, 0.06, LIME if n % 2 else CHICK, back=True)
                else:
                    m.bar(f, a + 0.11, b - 0.11, one - 0.75, one - 0.35, -0.02, 0.06, LIME, back=True)
        m.slab(rect(x, y, w, d), v1 - 0.12, v1 + 0.02, TIMBER, Finish("wood", 0x8A5A38), LIME)
    skirt_roof(m, rect(x, y, w - 0.2, d - 0.2), one - 0.05, 1.0, 0.45, TERRACOTTA, TIMBER, 0.0)
    m.hip(x, y, w, d, two, 3.4, TERRACOTTA, 1.0, TIMBER)
    # The porch thrusts out over the drive.
    for s in (-1, 1):
        for b in (-6.0, -3.6):
            m.post(1.0 + s * 1.7, b, 0, 3.1, 0.3, LIME)
    m.box(1.0, -4.9, 3.1, 4.0, 3.2, 0.25, TIMBER)
    m.hip(1.0, -4.9, 3.9, 3.0, 3.3, 1.2, TERRACOTTA, 0.35, TIMBER)
    m.steps(Frame((1.0, -3.55, 0), 0), 0, 2.4, base, 3, 0.3, LIMESTONE)
    palm(m, -5.8, -5.6, 5.2)
    palm(m, 6.0, -5.4, 4.4)
    tree(m, -6.2, 5.6, 4.2, 1.4)
    for a, b, r in ((-4.0, -4.6, 0.7), (-2.4, -4.8, 0.55), (4.6, -4.5, 0.65), (6.6, -1.5, 0.7), (-6.8, 0.0, 0.75), (-6.9, 2.5, 0.65)):
        m.blob(a, b, r * 0.75, r, SHRUB if a > 0 else HEDGE, 0.85)
    for a in (-3.2, 5.4):
        m.blob(a, -5.6, 0.35, 0.36, Finish("leaves", 0xD8577A), 0.9)


def singapore_row(m):
    """Peranakan shophouses: pastel fronts over a covered footway."""
    wide, d, y, one, two = 3.92, 11.0, 1.1, 3.7, 7.3
    m.yard(0, -0.2, 15.8, 14.9, Finish("paving", 0xB9A894), 0.12)
    schemes = [(0x8FC1B5, 0x2F6B5B, 0xF3D7D9), (0xE9B9B4, 0x7A2F3A, 0xBFDCE6), (0xF0D58C, 0x2F5F7A, 0xE7E0F0), (0xA9C3E0, 0x35456F, 0xF6E3B4)]
    for i, (paint, wood, tile) in enumerate(schemes):
        x = (i - 1.5) * wide
        wall, leaf, glazed = Finish("plaster", paint), Finish("smooth", wood), Finish("ceramic", tile)
        top = two + (0.0 if i % 2 else 0.35)
        front, right, back, left = sides(x, y, wide, d)
        m.core(x, y + 1.2, wide - 0.5, d - 3.4, 0, top, 0.2)
        # The five-foot way: an open arcade with the shop set back.
        shop = front.moved(n=-1.6)
        with m.facade(shop, 0, one, glazed) as g:
            g.door(0, 0.14, 1.5, 2.4, leaf, leaves=2, fanlight=0.4)
            g.row([-1.35, 1.35], 1.15, Window(0.8, 1.4, cols=2, rows=2, frame=leaf, sill=None))
        for s in (-1, 1):
            # Clear of the side wall, or the shared face turns black.
            m.box(x + s * (wide / 2 - 0.27), y - d / 2 + 0.28, 0, 0.42, 0.5, one - 0.95, wall)
            m.box(x + s * (wide / 2 - 0.27), y - d / 2 + 0.28, 0, 0.48, 0.56, 1.0, glazed)
            m.wall(Frame((x + s * (wide / 2 - 0.01), y - d / 2 + 0.8, 0), -90 * s), -0.8, 0.8, 0, one, wall)
        with m.facade(front, one - 0.95, one, wall) as g:
            g.hole(0, one - 0.95, wide - 0.9, 0.62, 0.3)
        m.face([front.at(-wide / 2, one - 0.02, -1.6), front.at(wide / 2, one - 0.02, -1.6), front.at(wide / 2, one - 0.02, 0), front.at(-wide / 2, one - 0.02, 0)], WHITE)
        m.face([front.at(-wide / 2, 0.14, 0), front.at(wide / 2, 0.14, 0), front.at(wide / 2, 0.14, -1.6), front.at(-wide / 2, 0.14, -1.6)], Finish("ceramic", 0xB5624A))
        sign(m, front, 0, one - 0.3, 2.3, 0.5, leaf, GOLD, 0.12)
        # Three tall windows between pilasters, under plaster garlands.
        m.wall(front, -wide / 2, wide / 2, one, top, wall)
        for u in (-1.16, 0, 1.16):
            shutters(m, front, u, one + 0.75, 0.82, 1.65, leaf, 0.38)
            m.surround(front, u, one + 0.75, Window(0.86, 2.04, arch=0.41, surround=WHITE), 0.09, 0.07)
            m.bar(front, u - 0.36, u + 0.36, one + 0.32, one + 0.66, 0, 0.05, glazed)
            m.lathe(front.at(u, 0, 0.04).x, front.at(u, 0, 0.04).y, [(0, top - 0.78), (0.15, top - 0.7), (0.15, top - 0.55), (0, top - 0.48)], WHITE, 8)
        for u in (-1.78, -0.58, 0.58, 1.78):
            m.bar(front, u - 0.11, u + 0.11, one + 0.2, top - 0.3, 0, 0.12, WHITE)
            m.bar(front, u - 0.17, u + 0.17, top - 0.45, top - 0.28, 0, 0.18, WHITE)
        for v in (one + 0.05, top - 0.25):
            m.bar(front, -wide / 2, wide / 2, v, v + 0.2, 0, 0.24, WHITE)
        for f in (right, left):
            with m.facade(f, 0, top, wall if (i in (0, 3)) else LIME) as g:
                if (f is left and i == 0) or (f is right and i == 3):
                    g.row([-2.0, 2.0], 4.6, Window(0.9, 1.4, cols=2, frame=leaf, shutters=leaf))
        with m.facade(back, 0, top, LIME) as g:
            g.row([-0.9, 0.9], 1.2, Window(0.8, 1.2, cols=2, frame=leaf))
            g.row([-0.9, 0.9], 4.6, Window(0.8, 1.2, cols=2, frame=leaf))
        # Ridge along the street, party walls and a jack roof.
        m.gable(x, y, wide - 0.26, d, top, 2.5, TERRACOTTA, wall, over=0.35, verge=0.0, trim=WHITE)
        m.box(x, y + 0.4, top + 1.9, 2.3, 2.6, 0.85, LIME)
        m.gable(x, y + 0.4, 2.3, 2.6, top + 2.75, 0.75, TERRACOTTA, LIME, over=0.3, verge=0.2, trim=WHITE)
        for f in sides(x, y + 0.4, 2.3, 2.6)[:2]:
            lattice(m, f, -0.9, 0.9, top + 2.2, top + 2.68, leaf, 0.0, 0.2, 1, 0.05)
        for s in (-1, 1):
            end = Frame((x + s * (wide / 2 - 0.07), y, 0), 90)
            for q in (-1, 1):
                a, b = q * (d / 2 + 0.1), 0
                m.face([end.at(a, top - 0.05, 0.07), end.at(b, top - 0.05, 0.07), end.at(b, top + 2.95, 0.07), end.at(a, top + 0.35, 0.07)][:: 1 if q < 0 else -1], WHITE)
                m.face([end.at(a, top - 0.05, -0.07), end.at(b, top - 0.05, -0.07), end.at(b, top + 2.95, -0.07), end.at(a, top + 0.35, -0.07)][:: -1 if q < 0 else 1], WHITE)
                lid = [end.at(a, top + 0.35, 0.07), end.at(b, top + 2.95, 0.07), end.at(b, top + 2.95, -0.07), end.at(a, top + 0.35, -0.07)]
                m.face(lid if q < 0 else lid[::-1], WHITE)
        pots(m, front, (-1.3, 1.3) if i % 2 else (1.3,), 0.12, 0.45, 0.28)
    lantern(m, -5.9, -5.0, 3.2, 0.24)
    lantern(m, 2.0, -5.0, 3.2, 0.24)


def singapore_block(m):
    """Streamlined flats of the 1930s: white, rounded, red-roofed at the stair."""
    w, d, y, floor, floors = 14.2, 9.2, 1.4, 3.2, 4
    top = floors * floor + 0.5
    white, red = Finish("plaster", 0xF4F0E6), Finish("smooth", 0xA8402F)
    body = rounded(0, y, w, d, 3.2, 7, (1, 1, 0, 0))
    m.box(0, 0, 0, 15.8, 15.0, 0.06, Finish("leaves", 0x6C9A40))
    m.yard(0, -4.9, 15.6, 3.0, Finish("paving", 0xB8AFA0), 0.09)
    m.core(0, y + 0.3, w - 1.8, d - 1.8, 0, top, 0.6)
    long = {i: f for i, f in enumerate(edges(body)) if f.half > 1.2}
    for i, f in enumerate(edges(body)):
        straight = f.half > 1.2
        for k in range(floors):
            v = 0.5 + k * floor
            if straight:
                with m.facade(f, v if k else 0, v + floor, white) as g:
                    if f.degrees % 360 == 0:
                        for u in (-3.0, 3.0):
                            if k == 0:
                                g.shopfront(u, 0.12, 2.8, 2.6, red, 3, door=1)
                            else:
                                g.door(u, v + 0.1, 2.4, 2.25, Finish("smooth", 0x3E5A4E), leaves=3, glazed=True)
                    else:
                        g.row(spread(max(2, round(f.half / 1.4)), f.half, 0.3), v + 0.95, Window(1.3, 1.35, cols=3, rows=2, frame=Finish("smooth", 0x3E5A4E), sill=white))
            else:
                # Strip windows follow the curve.
                m.wall(f, -f.half, f.half, v if k else 0, v + 0.95, white)
                m.glazing(f, -f.half, f.half, v + 0.95, v + 2.3, -0.04, 1, 2, Finish("smooth", 0x3E5A4E), 0.05, 0.05, 1)
                m.wall(f, -f.half, f.half, v + 2.3, v + floor, white)
    for k in range(1, floors + 1):
        v = 0.5 + k * floor
        # Thin sunshades wrap the building like the decks of a ship.
        m.ring(body, [(0.0, v - 0.12), (0.7, v - 0.12), (0.7, v + 0.02), (0.0, v + 0.02)], white)
        if k < floors:
            m.ring(body, [(0.03, v + 0.55), (0.03, v + 0.68)], red)
    front = [f for f in edges(body) if f.degrees % 360 == 0][0]
    for k in range(1, floors):
        v = 0.5 + k * floor
        for u in (-3.0, 3.0):
            m.bar(front, u - 1.6, u + 1.6, v, v + 0.85, 0.95, 1.05, white, back=True)
            m.bar(front, u - 1.6, u + 1.6, v - 0.12, v + 0.02, 0.6, 1.05, white)
            m.bar(front, u - 1.6, u + 1.6, v + 1.0, v + 1.05, 0.98, 1.03, red, back=True)
            pots(m, front, (u - 1.1, u + 0.9), v, 0.75, 0.24)
    # The stair tower with porthole windows and a flag mast.
    tower = rounded(0, y - d / 2 + 0.2, 2.6, 2.6, 1.25, 6, (1, 1, 0, 0))
    m.slab(tower, 0, top + 2.4, white, red, None, False)
    m.ring(tower, [(0.0, top + 2.25), (0.18, top + 2.25), (0.18, top + 2.45), (0.0, top + 2.45)], red)
    f = Frame((0, y - d / 2 - 1.1, 0), 0)
    for k in range(floors + 1):
        v = 4.2 + k * 2.6
        if v < top + 1.4:
            circle = [f.at(0.42 * math.cos(t * math.pi / 6), v + 0.42 * math.sin(t * math.pi / 6), 0.03) for t in range(12)]
            m.face(circle, Finish("smooth", 0x33464C))
            for t in range(12):
                a, b = t * math.pi / 6, (t + 1) * math.pi / 6
                q = [f.at(r * math.cos(c), v + r * math.sin(c), 0.06) for r, c in ((0.42, a), (0.56, a), (0.56, b), (0.42, b))]
                m.face(q, red)
    m.bar(f, -0.75, 0.75, 0.1, 2.5, 0, 0.05, Finish("smooth", 0x3E5A4E))
    m.bar(f, -1.3, 1.3, 2.7, 2.85, -0.4, 0.9, white)
    m.tube([(0, y - d / 2 + 0.4, top + 2.4), (0, y - d / 2 + 0.4, top + 5.4)], 0.05, INOX, 5)
    m.flat_roof(rect(0, y + 0.4, w - 1.6, d - 1.8), top + 0.02, white, 0.75, red, Finish("paving", 0xB98A68), 0.2)
    m.slab(offset(body, -0.05), top - 0.1, top + 0.03, white, DECK)
    m.penthouse(4.2, y + 2.0, top + 0.17, 2.8, 2.6, 2.3, white)
    m.pergola(-3.8, y + 0.8, top + 0.17, 4.2, 3.4, 2.3, white, 8)
    palm(m, -6.0, -5.7, 5.0)
    palm(m, 6.0, -5.7, 4.5)
    for x in (-4.4, -2.4, 2.4, 4.4):
        m.blob(x, -4.2, 0.4, 0.5, SHRUB, 0.85)


def singapore_tower(m):
    """Public housing: a void deck, open corridors, colour and laundry poles."""
    w, d, y, floor, floors, base = 15.4, 8.8, 1.4, 2.85, 13, 3.6
    top = base + floors * floor
    body = rect(0, y, w, d)
    front, right, back, left = edges(body)
    white = Finish("smooth", 0xF0EEE6)
    # Every block of an estate has its own colour.
    bands = [Finish("smooth.accent", c) for c in (0xFFFFFF, 0xC4C4C4)] + [Finish("smooth", 0xE9D9AE)]
    m.box(0, 0, 0, 15.8, 15.2, 0.06, Finish("leaves", 0x6C9A40))
    m.yard(0, 0.6, 15.6, 11.0, Finish("paving", 0xB5ADA0), 0.1)
    m.core(0, y + 0.2, w - 0.9, d - 1.2, base, top, 0.35)
    # The void deck is open: columns, tables and letter boxes.
    m.far.append(("wall", 0, y + 0.6, w - 3.0, d - 2.0, 0, base))
    for x in spread(6, w / 2, -0.9):
        for b in (-2.7, 1.4, 5.5):
            m.post(x, b, 0, base, 0.42, white)
    m.slab(body, base - 0.3, base, white, None, OLD)
    for x in (-4.6, 4.8):
        table(m, x, -0.6, 0.1, TONES[3])
    m.box(0, 2.6, 0.1, 5.0, 4.6, base - 0.4, Finish("ceramic", 0xE5DDCB))
    for a in range(10):
        for b in range(4):
            m.bar(Frame((0, 0.3, 0), 0), -2.2 + a * 0.44, -1.84 + a * 0.44, 0.7 + b * 0.36, 0.98 + b * 0.36, 0, 0.05, INOX)
    homes = [-5.55, -1.85, 1.85, 5.55]
    for k in range(floors):
        v = base + k * floor
        with m.facade(front, v, v + floor, white) as g:
            for u in homes:
                g.window(u - 0.75, v + 0.85, Window(1.5, 1.45, cols=3, frame=INOX, sill=None))
                g.window(u + 0.95, v + 0.85, Window(1.0, 1.45, cols=2, frame=INOX, sill=None))
        for j, u in enumerate(homes):
            m.bar(front, u - 1.65, u + 1.6, v + 2.38, v + 2.46, 0, 0.75, white)
            unit(m, front, u + 0.95, v + 0.08)
            mark = (k * 5 + j * 3) % 7
            if mark in (0, 2, 5):
                # Bamboo poles of washing point straight out.
                for n in range(3):
                    x = u - 1.35 + n * 0.45
                    p, q = front.at(x, v + 0.72, 0.05), front.at(x, v + 0.98, 1.45)
                    m.tube([p, q], 0.025, CHICK, 4)
                    side = Frame(front.at(x, 0, 0.8), front.degrees + 90)
                    for c in range(2):
                        a = -0.45 + c * 0.55
                        tone = m.random.choice(TONES)
                        m.bar(side, a, a + 0.42, v + 0.2, v + 0.86, -0.012, 0.012, tone, back=True)
        for u in [homes[0] - 1.85] + [h + 1.85 for h in homes]:
            u = max(-w / 2 + 0.14, min(w / 2 - 0.14, u))
            m.bar(front, u - 0.14, u + 0.14, v, v + floor, 0, 0.8, white, under=k == 0)
        m.bar(front, -w / 2, w / 2, v - 0.08, v + 0.06, 0, 0.12, bands[k // 2 % 3])
        for f in (right, left):
            m.wall(f, -d / 2, d / 2, v, v + floor, white)
            m.bar(f, -d / 2, d / 2 - 3.2, v, v + floor, 0, 0.04, bands[k // 2 % 3], ends=False, under=False)
        # The common corridor runs along the back.
        with m.facade(back, v, v + floor, white) as g:
            for u in spread(4, back.half):
                g.door(u - 0.8, v + 0.05, 0.95, 2.1, Finish("smooth", 0x7A5A40))
                g.window(u + 0.7, v + 0.95, Window(1.2, 1.15, cols=3, frame=INOX, sill=None))
        m.bar(back, -w / 2, w / 2, v - 0.1, v + 0.95, 1.2, 1.3, bands[k // 2 % 3] if k % 2 == 0 else white, back=True)
        m.bar(back, -w / 2, w / 2, v - 0.12, v, 0, 1.3, white)
    m.flat_roof(body, top, white, 0.9, white, DECK, 0.22)
    z = top + 0.15
    for x in (-4.4, 4.4):
        # Pitched caps were added to many blocks in the 1990s.
        m.box(x, y + 0.6, z, 3.6, 4.2, 2.6, white)
        m.hip(x, y + 0.6, 3.6, 4.2, z + 2.6, 1.5, TERRACOTTA, 0.45, white)
    m.solar(0, y + 0.3, z, 4, 3)
    for x, r in ((-6.2, 1.0), (6.1, 1.05), (-2.4, 0.9)):
        tree(m, x, -5.7, 3.8, r)
    palm(m, 2.6, -5.8, 4.6)


def singapore_shop(m):
    """A coffee shop on a corner: open to the street, blinds down, tables out."""
    w, d, y, one, two = 11.8, 9.2, 1.7, 3.8, 7.0
    body = rect(-0.3, y, w, d)
    front, right, back, left = edges(body)
    cream, leaf = Finish("plaster.wall", 0xFFFFFF), Finish("smooth", 0x2F6B4F)
    m.yard(0, 0, 14.8, 14.8, Finish("paving", 0xB9A894), 0.1)
    m.core(-0.3, y + 1.4, w - 3.4, d - 4.2, 0, one, 1.2)
    m.core(-0.3, y, w - 0.9, d - 0.9, one, two)
    for i, f in enumerate(edges(body)):
        count = 4 if i % 2 == 0 else 3
        for n in range(count + 1):
            u = -f.half + 2 * f.half * n / count
            u = max(-f.half + 0.22, min(f.half - 0.22, u))
            m.bar(f, u - 0.22, u + 0.22, 0, one - 0.5, -0.44, 0, cream, back=True)
            m.bar(f, u - 0.26, u + 0.26, 0, 1.1, 0, 0.05, Finish("ceramic", 0x4F8F83))
        if i >= 2:
            m.wall(f, -f.half, f.half, 0, one - 0.5, Finish("ceramic", 0xE5DDCB))
        with m.facade(f, one - 0.5, two, cream) as g:
            for u in spread(count, f.half):
                g.hole(u, one + 0.75, 1.5, 1.7)
        for u in spread(count, f.half):
            shutters(m, f, u, one + 0.75, 1.5, 1.7, leaf)
            m.surround(f, u, one + 0.75, Window(1.5, 1.7, surround=WHITE), 0.13, 0.07)
            if i < 2:
                # Striped blinds half down against the sun.
                a = f.half / count - 0.3
                low = [1.5, 2.1, 1.7, 2.3][round(u * 3) % 4]
                strips = 5
                for c in range(strips):
                    q0, q1 = u - a + 2 * a * c / strips, u - a + 2 * a * (c + 1) / strips
                    m.bar(f, q0, q1, low, one - 0.55, 0.04, 0.07, TONES[4] if c % 2 == 0 else STONE, ends=False, back=True)
        for v in (one + 0.1, two - 0.25):
            m.bar(f, -f.half, f.half, v, v + 0.2, 0, 0.18, WHITE)
    m.face([(p[0], p[1], one - 0.45) for p in body[::-1]], WHITE)
    m.face([(p[0], p[1], 0.13) for p in body], Finish("ceramic", 0xC9B79A))
    sign(m, front, 0, one - 0.42, 6.4, 0.75, TONES[0], TONES[1], 0.3)
    sign(m, right, 0, one - 0.42, 4.0, 0.75, TONES[0], TONES[1], 0.3)
    # Food stalls glow at the back of the room.
    counter = Frame((-0.3, y - 0.8, 0), 0)
    for k in range(4):
        u = -4.0 + k * 2.65
        m.bar(counter, u - 1.25, u + 1.25, 0.13, 1.1, 0, 0.7, INOX)
        m.bar(counter, u - 1.25, u + 1.25, 2.35, 3.0, 0, 0.35, TONES[k])
        for n in range(3):
            glyph(m, counter, u - 0.7 + n * 0.7, 2.45, 0.42, STONE, 0.35)
    m.hip(-0.3, y, w, d, two, 2.9, TERRACOTTA, 0.7, WHITE)
    for k, (a, b) in enumerate(((-4.6, -5.3), (-1.7, -5.0), (1.3, -5.4), (4.3, -5.1), (6.6, -2.0), (-3.2, -2.3), (0.6, -2.2), (3.6, -2.3))):
        table(m, a, b, 0.1, TONES[(0, 3)[k % 2]])
        if k in (0, 3):
            parasol(m, a, b, TONES[3] if k else TONES[0], 1.3, 0.1)
    pots(m, right, (-3.8, 3.4), 0.1, 0.5, 0.3)
    unit(m, right, 2.6, one + 0.1)


def singapore_hall(m):
    """Offices wrapped in gardens, with trees on open sky terraces."""
    y, base, floor, floors = 0.8, 5.0, 3.6, 7
    white, mesh = Finish("smooth", 0xEFEDE6), Finish("smooth", 0xC4613A)
    m.box(0, 0, 0, 15.8, 15.6, 0.06, Finish("leaves", 0x6C9A40))
    m.yard(0, 0.2, 15.2, 13.6, Finish("paving", 0xC2BAAC), 0.1)
    plan = lambda out=0.0: rounded(0, y, 12.6 + 2 * out, 11.2 + 2 * out, 2.5 + out, 6)
    lobby = rounded(0, y, 10.4, 8.6, 1.6, 4)
    for f in edges(lobby):
        m.glazing(f, -f.half, f.half, 0.1, base, 0, max(1, round(f.half * 2 / 1.5)), 2, INOX, 0.07, 0.07)
    m.core(0, y, 7.0, 5.0, 0, base, 1.6)
    for x in (-5.4, 0.0, 5.4):
        for b in (y - 4.7, y + 4.7):
            m.cylinder(x, b, 0, base, 0.34, white, 14)
    v = base
    garden = {2, 5}
    vines = [Finish("leaves", c) for c in (0x5C7F33, 0x76A03F, 0x4A6E36)]
    for k in range(floors):
        open_ = k in garden
        tall = floor * (1.25 if open_ else 1)
        m.ring(plan(), [(-1.5, v - 0.3), (0.7, v - 0.3), (0.7, v + 0.15), (-1.5, v + 0.15)], white)
        if open_:
            m.core(0, y, 6.0, 5.0, v, v + tall, 0.8)
            for f in edges(rounded(0, y, 7.6, 6.6, 1.2, 3)):
                m.glazing(f, -f.half, f.half, v + 0.15, v + tall - 0.3, 0, max(1, round(f.half * 2 / 1.4)), 1, INOX, 0.06, 0.06)
            m.face([(a, b, v + 0.16) for a, b in plan(0.6)], Finish("leaves", 0x76A03F))
            for a, b in ((-4.9, y - 4.2), (4.9, y - 4.2), (-4.9, y + 4.0), (4.9, y + 4.0)):
                m.cylinder(a, b, v, v + tall, 0.26, white, 10)
            for n, (a, b) in enumerate(((-3.2, y - 4.8), (0.4, y - 4.9), (3.4, y - 4.7), (5.4, y - 1.4), (5.4, y + 1.8), (-5.4, y - 1.0), (-5.4, y + 2.0))):
                tree(m, a, b, 2.3 + 0.3 * (n % 3), 0.85, vines[n % 3], v + 0.15)
        else:
            m.core(0, y, 11.2, 9.8, v, v + tall, 0.5)
            for f in edges(plan()):
                m.glazing(f, -f.half, f.half, v + 0.15, v + tall - 0.3, 0, max(1, round(f.half * 2 / 1.5)), 1, INOX, 0.06, 0.06)
        # Planting spills over the edge of every floor.
        rim = plan(0.55)
        for i, f in enumerate(edges(rim)):
            count = max(1, round(f.half * 2 / 0.85))
            for n in range(count):
                if m.random.random() < (0.9 if (i + k) % 3 else 0.55):
                    u = -f.half + 2 * f.half * (n + 0.5) / count
                    p = f.at(u, 0, 0.1)
                    r = m.random.uniform(0.3, 0.46)
                    m.blob(p.x, p.y, v + 0.22, r, vines[m.random.randrange(3)], m.random.uniform(0.8, 1.25), 1)
        if not open_:
            # Vertical fins shade the glass.
            for f in edges(plan(0.5)):
                if f.half > 1.5:
                    count = round(f.half * 2 / 0.75)
                    for n in range(count + 1):
                        u = -f.half + 2 * f.half * n / count
                        m.bar(f, u - 0.035, u + 0.035, v + 0.15, v + tall - 0.3, -0.3, 0.05, mesh if (n // 3 + k) % 2 else white, back=True)
        v += tall
    m.slab(plan(0.7), v - 0.3, v + 0.15, white, Finish("leaves", 0x76A03F), white)
    m.core(0, y, 6.6, 5.0, v, v + 3.0, 0.2)
    for f in edges(rect(0, y, 7.4, 5.8)):
        m.glazing(f, -f.half, f.half, v + 0.15, v + 2.9, 0, round(f.half * 2 / 1.2), 1, INOX, 0.06, 0.06)
    # A light canopy with panels shades the roof garden.
    for a in (-5.0, 5.0):
        for b in (y - 4.0, y + 4.0):
            m.cylinder(a, b, v, v + 4.6, 0.16, white, 8)
    m.slab(rounded(0, y, 12.4, 10.8, 2.4, 5), v + 4.6, v + 4.8, white, Finish("solar"), white)
    for n, (a, b) in enumerate(((-5.4, y - 1.6), (5.4, y - 1.4), (-3.0, y - 4.4), (3.0, y - 4.4), (0.0, y - 4.6))):
        tree(m, a, b, 2.2, 0.75, vines[n % 3], v + 0.1)
    palm(m, -6.1, -6.0, 4.4)
    palm(m, 6.1, -6.0, 4.0)
    for x in (-4.0, -2.0, 2.0, 4.0):
        m.planter(x, -6.7, 0.1, 1.5, 0.8, 0.45, white)


def singapore_semi(m):
    """A pair of family houses under one ridge, each with a car porch."""
    m.box(0, 0, 0, 15.6, 15.0, 0.06, Finish("leaves", 0x6C9A40))
    y, w, d, one, two = 2.2, 14.0, 8.4, 3.2, 6.3
    white, screen = Finish("plaster.wall", 0xFFFFFF), Finish("wood", 0x9A6238)
    m.core(0, y, w - 0.9, d - 0.9, 0, two)
    body = rect(0, y, w, d)
    front, right, back, left = edges(body)
    for i, f in enumerate(edges(body)):
        for k, (a, b) in enumerate(((0, one), (one, two))):
            with m.facade(f, a, b, white) as g:
                if i == 0:
                    for s in (-1, 1):
                        if k == 0:
                            g.door(s * 4.6, 0.15, 3.0, 2.4, BLACK, leaves=3, glazed=True)
                            g.door(s * 1.5, 0.15, 1.1, 2.3, screen)
                        else:
                            g.window(s * 5.1, a + 0.85, Window(2.0, 1.5, cols=3, frame=BLACK, sill=None))
                            g.door(s * 2.0, a + 0.12, 2.2, 2.2, BLACK, leaves=2, glazed=True)
                else:
                    g.row(spread(3, f.half, 0.6), a + 1.0, Window(1.2, 1.3, cols=2, frame=BLACK, sill=None))
    m.hip(0, y, w, d, two, 2.7, TERRACOTTA, 0.75, WHITE)
    m.bar(front, -0.12, 0.12, 0, two + 0.4, 0, 1.1, WHITE)
    for s in (-1, 1):
        tone = Finish("ceramic", 0xCBB79A) if s < 0 else Finish("ceramic", 0x9FB3A6)
        # The porch roof is a terrace with timber screens.
        m.yard(s * 4.6, -4.6, 5.0, 5.4, tone, 0.1)
        for a in (2.4, 6.9):
            m.post(s * a, -6.2, 0, one - 0.25, 0.26, WHITE)
        m.box(s * 4.6, -4.1, one - 0.25, 5.2, 4.6, 0.25, WHITE, tone)
        edge = [(s * 2.1, -1.9), (s * 2.1, -6.3), (s * 7.1, -6.3), (s * 7.1, -1.9)]
        m.railing(edge if s > 0 else edge[::-1], one, "glass", INOX, 0.95)
        lattice(m, front.moved(u=s * 5.1), -1.25, 1.25, one + 0.7, one + 2.5, screen, 0.12, 0.2, 2)
        m.bar(front, s * 2.0 - 1.3, s * 2.0 + 1.3, one + 2.5, one + 2.62, 0, 1.2, WHITE)
        car(m, s * 4.7, -4.4, Finish("smooth", 0xD8DADB) if s < 0 else Finish("smooth", 0x8E2F2B), 0.08)
        pots(m, front, (s * 2.7, s * 0.7), one if s < 0 else 0.06, 1.0, 0.3)
        m.railing([(min(s * 2.0, s * 7.4), -7.1), (max(s * 2.0, s * 7.4), -7.1)], 0.05, "bars", BLACK, 1.5)
        for a in (0.5, 1.9, 7.5):
            m.box(s * a, -7.1, 0, 0.3, 0.3, 1.7, WHITE)
        m.bar(Frame((0, -7.0, 0), 0), min(s * 0.6, s * 1.8), max(s * 0.6, s * 1.8), 0, 1.3, -0.12, 0.05, Finish("stone", 0x9C968A), back=True)
        unit(m, right if s > 0 else left, 0.0, one + 0.1)
    m.bar(Frame((0, -4.0, 0), 90), -3.0, 2.0, 0, 1.5, -0.08, 0.08, WHITE, back=True)
    palm(m, 0.9, -5.4, 3.7)
    m.blob(-1.0, -5.4, 0.45, 0.55, Finish("leaves", 0xD8577A), 0.95, 1)
    for a, b in ((-0.9, -3.4), (1.0, -3.2), (-7.2, 3.0), (7.2, 3.0)):
        m.blob(a, b, 0.4, 0.45, HEDGE, 0.95, 1)


def singapore_spire(m):
    """Three leaning towers that carry a park in the sky, shaped like a boat."""
    y, base, floor, floors = 1.4, 4.4, 3.2, 12
    top = base + floors * floor
    white, vine = Finish("smooth", 0xF0EEE7), [Finish("leaves", c) for c in (0x5C7F33, 0x76A03F, 0x4A6E36)]
    m.box(0, 0, 0, 15.8, 15.4, 0.06, Finish("leaves", 0x6C9A40))
    m.yard(0, 0.2, 15.4, 13.8, Finish("paving", 0xC2BAAC), 0.1)
    for x in (-5.2, 0.0, 5.2):
        m.core(x, y + 0.6, 2.9, 5.0, 0, top, 0.45)
        for k in range(floors):
            # The street side sweeps outward toward the ground.
            v, n = base + k * floor, y - 3.0 - 3.0 * max(0.0, 1 - k / 8) ** 2
            deep = y + 3.6 - n
            body = rect(x, n + deep / 2, 3.9, deep)
            front, right, back, left = edges(body)
            m.glazing(front, -1.95, 1.95, v + 0.1, v + floor - 0.35, 0, 3, 1, INOX, 0.07, 0.06, rooms=1)
            m.glazing(back, -1.95, 1.95, v + 0.1, v + floor - 0.35, 0, 3, 1, INOX, 0.07, 0.06, rooms=1)
            for f in (right, left):
                m.wall(f, -f.half, f.half, v, v + floor, white)
                m.pane(f, [(-0.8, v + 0.7), (0.8, v + 0.7), (0.8, v + 2.5), (-0.8, v + 2.5)], 0.03)
            m.slab(offset(body, 0.14), v - 0.35, v + 0.1, white, white, white)
            rim = front.moved(n=0.05)
            for u in (-1.5, -0.75, 0.0, 0.75, 1.5):
                if m.random.random() < 0.75:
                    p = rim.at(u, 0, 0)
                    m.blob(p.x, p.y, v + 0.22, m.random.uniform(0.26, 0.38), vine[m.random.randrange(3)], m.random.uniform(0.8, 1.2), 1)
        m.slab(offset(body, 0.14), top - 0.3, top + 0.03, white, white)
        for a in (x - 1.7, x + 1.7):
            for b in (y - 5.6, y + 3.3):
                m.post(a, b, 0, base - 0.35, 0.42, white)
    # One glass hall joins the towers at the street.
    hall = rect(0, y + 0.4, 14.6, 6.0)
    for f in edges(hall):
        m.glazing(f, -f.half, f.half, 0.1, base - 0.6, 0, round(f.half * 2 / 1.5), 1, INOX, 0.08, 0.08)
    m.slab(offset(hall, 0.2), base - 0.6, base - 0.42, white, DECK, white)
    # The park: a hull, a deck with palms and a pool along its edge.
    half = lambda x: 2.75 * (1 - min(1, abs(x + 0.4) / 8.3) ** 3) + 0.25
    marks = [-7.7 + 15.4 * k / 16 for k in range(17)]
    middle = y + 0.4
    hull = [(x, middle - half(x)) for x in marks] + [(x, middle + half(x)) for x in reversed(marks)]
    m.slab(offset(hull, -0.55), top + 0.05, top + 0.1, white, None, white)
    m.ring(offset(hull, -0.55), [(0, top + 0.1), (0.4, top + 0.7), (0.55, top + 1.5), (0.55, top + 1.75), (0.4, top + 1.75)], white)
    m.face([(a, b, top + 1.62) for a, b in offset(hull, -0.12)], Finish("wood", 0xB08A5E))
    m.far.append(("wall", 0, middle, 15.0, 5.0, top, top + 1.7))
    deck = top + 1.62
    m.box(-0.6, middle - 1.9, deck, 9.0, 1.0, 0.1, Finish("ceramic", 0x4FB6CF))
    m.box(4.2, middle + 0.5, deck, 3.2, 2.0, 2.2, white)
    m.slab(rect(4.2, middle + 0.5, 4.0, 2.8), deck + 2.2, deck + 2.4, white, SOLAR, white)
    for a, b, h in ((-6.3, 0.2, 2.6), (-4.8, 1.4, 3.0), (-3.2, 0.4, 2.8), (-1.6, 1.5, 3.2), (0.1, 0.5, 2.7), (1.6, 1.6, 3.0)):
        palm(m, a, middle + b, h * 0.8, deck)
        m.blob(a + 0.7, middle + b + 0.2, deck + 0.3, 0.45, vine[1], 0.9, 1)
    for a in (-6.6, -2.6, 2.6, 6.6):
        palm(m, a * 0.92, -6.1, 3.6)
        m.blob(a * 0.92 + 0.9, -6.4, 0.35, 0.45, vine[0], 0.9, 1)


DESIGNS = [singapore_house, singapore_semi, singapore_row, singapore_block, singapore_tower, singapore_shop, singapore_hall, singapore_spire]
