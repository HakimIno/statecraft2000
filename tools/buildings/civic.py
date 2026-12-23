"""The middle of a town: a town hall for each country that gains a storey with
every goal, and what stands on the square around it."""
from details import *
from grounds import bench, lamp

GREY_BRICK = Finish("brick", 0x8C8F8C)
LACQUER = Finish("smooth", 0x9A2F22)
TEAL = Finish("smooth", 0x2F6B5B)


def eaves_brackets(m, f, z, count, dark, light):
    """Painted beam ends in a row under the eaves."""
    m.bar(f, -f.half, f.half, z - 0.5, z, 0, 0.16, dark)
    for u in spread(count, f.half, 0.1):
        m.bar(f, u - 0.13, u + 0.13, z - 0.4, z - 0.1, 0.16, 0.42, light, under=False)


def tiered(s, wall, frame, roof, trim, dark, light, ridge, posts, lift, horn, terrace, rows=4):
    """A hall whose every storey has a gallery and a roof of its own."""
    base, floor = 5.4, 3.5
    s.heights(base, floor)
    w, d, y, up = 11.2, 9.0, 0.7, 1.1
    body, inner = rect(0, y, w, d), rect(0, y, w - 1.7, d - 1.7)
    pane = Window(1.15, 1.55, cols=3, rows=rows, frame=frame, sill=None, bar=0.05)

    m = s.base()
    m.box(0, 0, 0, 15.4, 15.0, 0.18, terrace)
    m.box(0, y, 0.18, w + 2.4, d + 2.4, up - 0.18, terrace)
    front = Frame((0, y - (d + 2.4) / 2, 0.18), 0, (w + 2.4) / 2)
    m.steps(front, 0, 5.0, up - 0.18, 5, 0.32, GREY_STONE)
    for f in sides(0, y, w + 2.2, d + 2.2):
        cut = 2.7 if f.degrees % 360 == 0 else 0
        for a, b in ((-f.half, -cut), (cut, f.half)) if cut else ((-f.half, f.half),):
            m.bar(f, a, b, up + 0.62, up + 0.74, -0.12, 0.0, STONE, back=True)
            for k in range(int((b - a) / 1.3) + 1):
                u = a + 0.08 + (b - a - 0.16) * k / int((b - a) / 1.3)
                m.bar(f, u - 0.08, u + 0.08, up, up + 0.86, -0.14, 0.02, STONE, back=True)
    m.core(0, y, w - 0.9, d - 0.9, up, base)
    for i, f in enumerate(edges(body)):
        with m.facade(f, up, base, wall) as g:
            if i == 0:
                for u in (-1.75, 0.0, 1.75):
                    g.door(u, up + 0.02, 1.5, 2.7, frame, leaves=2, glazed=True)
                g.row([-4.2, 4.2], up + 0.8, pane.but(w=1.7, h=1.9))
            else:
                g.row(spread(4 if i == 2 else 3, f.half, 0.5), up + 0.8, pane.but(h=1.9))
        eaves_brackets(m, f, base - 0.25, 11 if i % 2 == 0 else 9, dark, light)
        for u in spread(5 if i % 2 == 0 else 4, f.half, -0.9):
            p = f.at(u, 0, 0.75)
            m.cylinder(p.x, p.y, up, base - 0.2, 0.17, posts, 10)
    skirt_roof(m, body, base - 0.3, 1.45, 0.75, roof, trim, lift)
    sign(m, edges(body)[0].moved(n=0.45), 0, base - 1.35, 3.4, 0.85, dark, GOLD, 0.12)
    for side in (-1, 1):
        m.cylinder(side * 6.9, -6.7, 0.18, 0.75, 0.3, GREY_STONE, 10)
        m.cylinder(side * 6.9, -6.7, 0.75, 7.4, 0.05, INOX, 6)
        m.cloth(Frame((side * 6.9, -6.7, 0), 0), -side * 0.05, -side * 1.75, 6.1, 7.25, TONES[0] if side < 0 else light, "flag", step=0.3)

    for k, m in s.floors(3):
        m.core(0, y, w - 2.6, d - 2.6, 0, floor)
        for i, f in enumerate(edges(inner)):
            with m.facade(f, 0, floor, wall) as g:
                bays = spread(5 if i % 2 == 0 else 4, f.half, 0.3)
                g.row(bays, 1.0, pane.but(cols=3 + k % 2))
            eaves_brackets(m, f, floor - 0.1, 9 if i % 2 == 0 else 7, dark, light)
            n = 0.72
            points = [(p.x, p.y) for p in (f.at(-f.half - n, 0, n), f.at(f.half + n, 0, n))]
            m.bar(f, -f.half - n, f.half + n, 0.5, 0.72, n - 0.05, n + 0.05, posts, back=True)
            m.bar(f, -f.half - n, f.half + n, 0.92, 1.0, n - 0.05, n + 0.05, posts, back=True)
            for u in spread(7 if i % 2 == 0 else 5, f.half + n):
                m.bar(f, u - 0.04, u + 0.04, 0.3, 0.92, n - 0.04, n + 0.04, posts, back=True)
        skirt_roof(m, inner, floor - 0.2, 1.4, 0.7, roof, trim, lift)
        if k != 1:
            for u in (-3.6, 3.6):
                p = edges(inner)[0].at(u, 0, 1.0)
                lantern(m, p.x, p.y, floor - 0.35, 0.24, TONES[0] if k == 0 else light)

    m = s.top()
    m.core(0, y, w - 3.2, d - 3.2, 0, 1.0)
    for i, f in enumerate(edges(offset(inner, -0.3))):
        with m.facade(f, 0, 1.15, wall) as g:
            g.row(spread(6 if i % 2 == 0 else 4, f.half, 0.3), 0.5, Window(0.9, 0.42, cols=3, frame=frame, sill=None, bar=0.05))
    peak = swept_roof(m, 0, y, w - 2.3, d - 2.3, 1.1, 3.2, roof, trim, 1.55, 0.3 + lift, 0.42, ridge=ridge, gable=wall, horn=horn)
    return m, peak, y


def china_town_hall(s):
    """Red lacquer and green glaze on a white terrace."""
    m, peak, y = tiered(s, LACQUER, Finish("smooth", 0x7A2B22), Finish("tiles", 0x3E7D5C), TEAL, Finish("smooth", 0x2F6B8B), GOLD, Finish("tiles", 0xCF9833), LACQUER, 0.55, 1.1, Finish("stone", 0xD8D4C8))
    m.lathe(0, y, [(0.34, peak + 0.2), (0.2, peak + 0.5), (0.42, peak + 0.85), (0.14, peak + 1.2), (0, peak + 1.7)], GOLD, 10)


def japan_town_hall(s):
    """White plaster, dark timber and grey tiles, as on a castle."""
    white, timber = Finish("plaster", 0xF0EDE4), Finish("wood", 0x4A3528)
    m, peak, y = tiered(s, white, timber, GREY_TILE, white, timber, Finish("smooth", 0xF0EDE4), GREY_TILE, timber, 0.3, 0.0, Finish("rubble", 0x9E9A8E), rows=6)
    for side in (-1, 1):
        # A golden fish at each end of the ridge.
        x = side * 2.9
        m.tube([(x, y, peak + 0.5), (x + side * 0.16, y, peak + 0.95), (x - side * 0.05, y, peak + 1.45), (x + side * 0.22, y, peak + 1.8)], 0.15, GOLD, 6)


def korea_town_hall(s):
    """Green and red timber over granite, under dark tiles."""
    green = Finish("smooth", 0x2F7A63)
    m, peak, y = tiered(s, Finish("plaster", 0xE9E0CC), green, Finish("tiles", 0x4A5054), green, green, Finish("smooth", 0xD9713C), Finish("tiles", 0x3F4548), Finish("smooth", 0xA8382C), 0.45, 0.5, Finish("stone", 0xC4C0B6), rows=5)
    for side in (-1, 1):
        m.box(side * 3.0, y, peak + 0.25, 0.5, 0.36, 0.7, WHITE)


def singapore_town_hall(s):
    """A white civic hall of the 1900s: arcades, louvred windows, a clock."""
    base, floor = 5.2, 3.7
    s.heights(base, floor)
    w, d, y = 13.4, 9.6, 1.4
    white, cream, green = Finish("plaster", 0xF2EFE6), Finish("smooth", 0xF5F2EA), Finish("smooth", 0x4E7F74)
    body = rect(0, y, w, d)
    m = s.base()
    m.yard(0, 0, 15.6, 15.2, Finish("paving", 0xC9C2B2), 0.12)
    m.box(0, y, 0.0, w + 0.6, d + 0.6, 0.6, GREY_STONE)
    m.core(0, y, w - 1.2, d - 1.2, 0.6, base)
    for i, f in enumerate(edges(body)):
        bays = spread(7 if i % 2 == 0 else 5, f.half, 0.2)
        with m.facade(f, 0.6, base, white) as g:
            for u in bays:
                if i == 0 and abs(u) < 2.2:
                    g.door(u, 0.62, 1.3, 2.9, green, leaves=2)
                else:
                    g.window(u, 1.3, Window(1.1, 2.7, cols=2, rows=1, arch=0.55, frame=green, sill=cream))
        for u in [bays[0] - 0.92] + [u + 0.92 for u in bays]:
            m.bar(f, u - 0.17, u + 0.17, 0.6, base - 0.3, 0, 0.16, cream)
    m.cornice(body, base - 0.35, cream, 0.3, 0.35)
    # A porch where cars and visitors arrive.
    front = edges(body)[0]
    for u in (-3.0, -1.0, 1.0, 3.0):
        p = front.at(u, 0, 2.3)
        m.column(p.x, p.y, 0.12, 4.1, 0.2, cream, 8)
    m.box(0, y - d / 2 - 1.2, 4.1, 7.0, 2.7, 0.45, cream)
    gable = [(-3.5, 4.55), (3.5, 4.55), (0, 6.0)]
    m.face([front.at(u, v, 2.5) for u, v in gable], white)
    for a, b in ((0, 2), (2, 1)):
        (p, q), (r, t) = gable[a], gable[b]
        m.face([front.at(p, q, 2.6), front.at(p, q, 0), front.at(r, t, 0), front.at(r, t, 2.6)][::1 if a else -1], CLAY)
    m.steps(front, 0, 6.4, 0.6, 3, 0.3, GREY_STONE)
    for side in (-1, 1):
        m.cylinder(side * 6.9, -6.7, 0.12, 7.2, 0.05, INOX, 6)
        m.cloth(Frame((side * 6.9, -6.7, 0), 0), -side * 0.05, -side * 1.7, 6.0, 7.05, TONES[0] if side < 0 else TONES[6], "flag", step=0.3)

    for k, m in s.floors(3):
        m.core(0, y, w - 1.2, d - 1.2, 0, floor)
        for i, f in enumerate(edges(body)):
            bays = spread(7 if i % 2 == 0 else 5, f.half, 0.2)
            with m.facade(f, 0, floor, white) as g:
                for j, u in enumerate(bays):
                    g.window(u, 0.75, Window(1.0, 2.1, cols=2, rows=3, arch=0.0 if k == 1 else 0.5, frame=green, sill=cream))
            for u in bays:
                for side in (-1, 1):
                    a = u + side * 0.66
                    m.bar(f, a - 0.13, a + 0.13, 0.75, 2.3, 0, 0.05, green, under=False)
            for u in [bays[0] - 0.92] + [u + 0.92 for u in bays]:
                m.bar(f, u - 0.1, u + 0.1, 0.1, floor - 0.3, 0, 0.12, cream, under=False)
        m.band(body, floor - 0.32, cream, 0.22, 0.3)

    m = s.top()
    m.hip(0, y, w, d, 0.0, 2.6, CLAY, 0.7, cream, 0.0)
    m.far.append(("wall", 0, y, 3.4, 3.4, 0, 6.4))
    m.box(0, y, 0.3, 3.4, 3.4, 5.6, white, white)
    for f in sides(0, y, 3.4, 3.4):
        m.pane(f, outline(0, 1.5, 0.9, 1.5, 0.45), 0.02)
        ring = [(1.05 * math.cos(math.pi * t / 10), 4.7 + 1.05 * math.sin(math.pi * t / 10)) for t in range(20)]
        m.face([f.at(a, b, 0.06) for a, b in ring], Finish("smooth", 0xFBF8EE))
        for t in range(12):
            a = math.pi * t / 6
            m.bar(f, 0.86 * math.sin(a) - 0.04, 0.86 * math.sin(a) + 0.04, 4.7 + 0.86 * math.cos(a) - 0.07, 4.7 + 0.86 * math.cos(a) + 0.07, 0.06, 0.09, BLACK, under=False)
        m.bar(f, -0.045, 0.045, 4.66, 5.4, 0.07, 0.11, BLACK, under=False)
        m.bar(f, -0.04, 0.52, 4.66, 4.74, 0.07, 0.11, BLACK, under=False)
    m.cornice(rect(0, y, 3.4, 3.4), 5.8, cream, 0.35, 0.4)
    m.lathe(0, y, [(1.65, 6.2), (1.6, 6.9), (1.3, 7.7), (0.7, 8.3), (0.16, 8.6), (0.12, 9.4), (0, 9.6)], Finish("seam", 0x5F9A86), 16)


# What stands on the square reaches this far into ground that is not level.
SUNK = -0.3


def square_corner(m):
    """A tree in a round bed with benches about it, and two lamps."""
    m.cylinder(0, 0, SUNK, 0.5, 2.1, GREY_STONE, 24, top=Finish("leaves", 0x7C9A4E))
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


def square_side(m):
    """Two long beds with a way between them to the hall."""
    for side in (-1, 1):
        x = side * 5.0
        m.slab(rect(x, 0, 3.0, 9.0), SUNK, 0.42, GREY_STONE, Finish("leaves", 0x7C9A4E))
        for a, b, c, e in ((x, -4.5, 3.2, 0.3), (x, 4.5, 3.2, 0.3), (x - 1.5, 0, 0.3, 8.7), (x + 1.5, 0, 0.3, 8.7)):
            m.box(a, b, 0.42, c, e, 0.1, STONE)
        m.far.append(("roof", x, 0, 3.2, 9.2, 0, 0.5))
        m.mark("tree 5.4 1.8", x, -2.6, 0.42)
        m.mark("tree 5.4 1.8", x, 2.6, 0.42)
        for k in range(8):
            kind = ("azalea", "tulips")[k % 2]
            m.plant(kind, x + 0.55 * (-1) ** (k // 2), -3.6 + k * 1.03, 0.4, 0.55, 0.5, 47 * k, m.bloom(kind))
        bench(m, side * 2.9, 0, 90 * side, 0)
        lamp(m, side * 2.9, -4.4, 0, 4.2)
    m.mark("person stand", -0.6, 2.6, 0, 30)
    m.mark("person play", 0.9, -1.5, 0, 0)


STACKS = [china_town_hall, japan_town_hall, korea_town_hall, singapore_town_hall]
DESIGNS = [square_corner, square_side]
