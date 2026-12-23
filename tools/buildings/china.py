"""China: a courtyard house, lane houses, work-unit flats and towers."""
from details import *

GREY_BRICK = Finish("brick", 0x8C8F8C)
LACQUER = Finish("wood", 0x9A2F22)
GREEN_GLAZE = Finish("tiles", 0x3E7D5C)
YELLOW_GLAZE = Finish("tiles", 0xCF9833)


def studded_gate(m, f, u, v, w, h):
    m.bar(f, u - w / 2, u + w / 2, v, v + h, -0.06, 0.02, LACQUER)
    m.bar(f, u - 0.02, u + 0.02, v, v + h, 0.02, 0.05, BLACK, under=False)
    for a in range(-3, 4):
        for b in range(4):
            if a:
                x, y = u + a * w / 7.4, v + h * (b + 0.7) / 4.4
                m.bar(f, x - 0.05, x + 0.05, y - 0.05, y + 0.05, 0.02, 0.07, GOLD)


def china_house(m):
    """A courtyard house: four grey-tiled halls around a paved yard."""
    m.yard(0, 0, 15.4, 15.2, Finish("paving", 0xA9A69C), 0.12)
    paper = Window(1.3, 1.6, cols=4, rows=4, frame=LACQUER, sill=None, bar=0.05)

    def hall(x, y, w, d, eaves, rise, face, along="x", red=True):
        wide, deep = (w, d) if along == "x" else (d, w)
        m.box(x, y, 0, wide + 0.7, deep + 0.7, 0.4, GREY_STONE)
        m.core(x, y, wide - 0.7, deep - 0.7, 0.4, eaves, 0.35)
        for f in sides(x, y, wide, deep):
            front = f.degrees % 360 == face % 360
            with m.facade(f, 0.4, eaves, LACQUER if front and red else GREY_BRICK) as g:
                if front:
                    g.door(0, 0.42, 1.5, 2.2, LACQUER, leaves=2, fanlight=0.4)
                    bays = [s * (f.half * 0.62) for s in (-1, 1)]
                    g.row(bays, 1.1, paper.but(w=min(2.2, f.half * 0.55)))
            if front:
                for u in spread(4, f.half, -f.half / 3 + 0.12):
                    p = f.at(u, 0, 0.5)
                    m.cylinder(p.x, p.y, 0.4, eaves + 0.05, 0.13, LACQUER, 10)
        swept_roof(m, x, y, w, d, eaves, rise, GREY_TILE, Finish("smooth", 0x2F6B5B), 0.85, 0.4, 0.3, along, gable=GREY_BRICK, horn=0.5)

    hall(0, 4.7, 10.6, 3.9, 3.9, 2.4, 0)
    hall(-5.3, -1.0, 5.6, 2.9, 3.2, 1.5, 90, "y")
    hall(5.3, -1.0, 5.6, 2.9, 3.2, 1.5, -90, "y")
    # The street wall and its gatehouse.
    wall = Frame((0, -6.1, 0), 0)
    for a, b in ((-7.2, -1.5), (1.5, 7.2)):
        m.bar(wall, a, b, 0, 2.7, -0.4, 0, GREY_BRICK, back=True)
        for s, t in ((0.3, -1), (-0.7, 1)):
            edge, mid = (0.3, -0.2) if t < 0 else (-0.7, -0.2)
            q = [wall.at(a, 2.7, edge), wall.at(b, 2.7, edge), wall.at(b, 3.15, mid), wall.at(a, 3.15, mid)]
            m.face(q if t < 0 else q[::-1], GREY_TILE)
        m.tube([wall.at(a, 3.17, -0.2), wall.at(b, 3.17, -0.2)], 0.08, GREY_TILE, 5)
        breeze(m, wall, (a + b) / 2 - 0.55, (a + b) / 2 + 0.55, 1.2, 2.2, STONE, 0.28)
    m.box(0, -5.7, 0, 3.2, 1.7, 3.5, GREY_BRICK)
    gate = Frame((0, -6.55, 0), 0)
    studded_gate(m, gate, 0, 0.35, 1.9, 2.4)
    m.bar(gate, -1.2, 1.2, 2.85, 3.3, 0, 0.12, Finish("smooth", 0x2F6B5B))
    sign(m, gate, 0, 2.88, 1.5, 0.4, BLACK, GOLD, 0.16)
    m.steps(gate, 0, 2.4, 0.35, 2, 0.3, GREY_STONE)
    swept_roof(m, 0, -5.7, 3.2, 1.7, 3.5, 1.2, GREY_TILE, Finish("smooth", 0x2F6B5B), 0.6, 0.35, 0.3, gable=GREY_BRICK, horn=0.5)
    for s in (-1, 1):
        lantern(m, s * 1.25, -7.0, 3.2, 0.26)
        m.lathe(s * 1.35, -6.95, [(0.3, 0), (0.28, 0.35), (0.18, 0.45), (0.28, 0.7), (0.2, 0.98), (0, 1.02)], GREY_STONE, 8)
        lantern(m, s * 2.0, 2.3, 3.7, 0.24)
    tree(m, -2.2, -2.6, 4.0, 1.3)
    pots(m, Frame((0, 1.9, 0), 0), (-3.2, 3.2, 2.4), 0.1, 0.2, 0.34)


def china_row(m):
    """A Shanghai lane: grey brick, red bands and stone gates."""
    wide, d, y, eaves, count = 3.9, 9.6, 1.2, 7.0, 4
    m.yard(0, -0.4, 15.8, 14.6, Finish("paving", 0xA49F95), 0.08)
    body = rect(0, y, wide * count, d)
    m.core(0, y, wide * count - 0.9, d - 0.9, 0, eaves, 0.35)
    front, right, back, left = edges(body)
    teal = Finish("smooth", 0x7A2B22)
    pane = Window(0.95, 1.7, cols=2, rows=3, frame=teal, sill=STONE, head=STONE)
    for k in range(2):
        v = k * 3.5
        with m.facade(front, v, v + 3.5, GREY_BRICK) as g:
            for i in range(count):
                x = (i - 1.5) * wide
                if k == 0:
                    g.door(x, 0.1, 1.5, 2.5, BLACK, leaves=2)
                else:
                    g.row([x - 1.1, x, x + 1.1], v + 0.9, pane)
        for f in (right, left, back):
            with m.facade(f, v, v + 3.5, GREY_BRICK) as g:
                g.row(spread(8 if f is back else 3, f.half, 0.4), v + 1.0, pane.but(h=1.4))
    # Red courses between the grey ones.
    for v in (0.5, 2.9, 3.6, 4.2, 6.2):
        m.band(body, v, Finish("brick", 0xA0523D), 0.03, 0.22)
    m.band(body, 3.4, STONE, 0.12, 0.2)
    for i in range(count):
        x = (i - 1.5) * wide
        # The stone gate that gives these lanes their name.
        for s in (-1, 1):
            m.bar(front, x + s * 0.95 - 0.2, x + s * 0.95 + 0.2, 0, 2.75, 0, 0.22, LIMESTONE)
        m.bar(front, x - 1.25, x + 1.25, 2.6, 2.95, 0, 0.3, LIMESTONE)
        arc = outline(x, 2.95, 2.3, 0.85, 0.8, 10)
        m.face([front.at(u, v, 0.2) for u, v in arc], LIMESTONE)
        for (a, b), (c, e) in zip(arc[2:], arc[3:]):
            m.face([front.at(a, b, 0.2), front.at(a, b, 0), front.at(c, e, 0), front.at(c, e, 0.2)], LIMESTONE)
        m.bar(front, x - 0.45, x + 0.45, 3.1, 3.45, 0.2, 0.27, GREY_STONE)
        for s in (-0.25, 0.25):
            m.bar(front, x + s - 0.05, x + s + 0.05, 1.2, 1.35, -0.2, -0.1, GOLD)
        if i < count - 1:
            m.tube([front.at(x + wide / 2, 0, 0.12), front.at(x + wide / 2, eaves, 0.12)], 0.06, STEEL, 5)
        unit(m, front, x + 1.45, 3.75)
        m.dormer(front.moved(u=x, n=-0.9), 0, eaves + 0.75, Window(1.1, 0.85, cols=3, rows=1, frame=teal, sill=None, inset=0.08), 1.9, WHITE, Finish("tiles", 0x8E4632), 0.45)
        m.chimney(x - 1.5, y + 1.2, eaves + 1.6, eaves + 3.7, GREY_BRICK, 0.7, 0.6, 1)
    m.gable(0, y, wide * count, d, eaves, 3.0, Finish("tiles", 0x8E4632), GREY_BRICK, over=0.45, verge=0.15, trim=STONE)
    laundry(m, front.moved(u=-3.9), -1.5, 1.5, 3.3, 1.2)
    pots(m, front, (-7.0, -4.9, -0.95, 0.9, 5.0, 6.9), 0.08, 0.6)
    for x in (-2.0, 3.0):
        m.tube([(x, -5.6, 0.35), (x + 0.35, -5.6, 0.85), (x + 0.95, -5.6, 0.85), (x + 1.2, -5.6, 0.35)], 0.03, BLACK, 4)
        for a in (0, 1.2):
            m.tube([(x + a + 0.32 * math.cos(t * math.pi / 4), -5.6, 0.4 + 0.32 * math.sin(t * math.pi / 4)) for t in range(9)], 0.025, BLACK, 4)


def china_shop(m):
    """An old-street teahouse: two eaves, red columns, lanterns and banners."""
    w, d, y, one, two = 12.4, 9.0, 1.4, 3.7, 7.0
    trim = Finish("smooth", 0x2F6B5B)
    m.yard(0, 0, 14.6, 14.6, Finish("paving", 0xA9A69C), 0.12)
    m.box(0, y, 0, w + 0.8, d + 0.8, 0.35, GREY_STONE)
    m.core(0, y, w - 0.9, d - 0.9, 0.3, one)
    m.core(0, y, w - 2.6, d - 2.6, one, two)
    low, up = rect(0, y, w, d), rect(0, y, w - 1.8, d - 1.8)
    for i, f in enumerate(edges(low)):
        with m.facade(f, 0.35, one, LACQUER if i == 0 else GREY_BRICK) as g:
            if i == 0:
                g.row([-4.5, 4.5], 1.0, Window(2.2, 1.9, cols=6, rows=5, frame=LACQUER, sill=None, bar=0.05))
                for u in (-1.6, 0.0, 1.6):
                    g.door(u, 0.37, 1.45, 2.6, LACQUER, leaves=2, glazed=True)
            else:
                g.row(spread(3, f.half, 0.8), 1.2, Window(1.3, 1.5, cols=4, rows=4, frame=LACQUER, sill=STONE, bar=0.05))
        if i in (0, 1, 3):
            for u in spread(5 if i == 0 else 4, f.half, -0.8 if i == 0 else 0):
                p = f.at(u, 0, 0.55)
                m.cylinder(p.x, p.y, 0.3, one + 0.1, 0.14, Finish("smooth", 0x9A2F22), 10)
    skirt_roof(m, offset(low, -0.9), one, 2.1, 1.05, GREY_TILE, trim, 0.4)
    for i, f in enumerate(edges(up)):
        with m.facade(f, one + 0.9, two, LACQUER) as g:
            g.row(spread(5 if i % 2 == 0 else 3, f.half, 0.3), one + 1.35, Window(1.6, 1.45, cols=5, rows=4, frame=Finish("smooth", 0x7A2B22), sill=None, bar=0.05))
        m.bar(f, -f.half, f.half, two - 0.35, two, 0, 0.12, trim)
        m.bar(f, -f.half, f.half, two - 0.24, two - 0.14, 0.12, 0.14, GOLD)
    swept_roof(m, 0, y, w - 1.8, d - 1.8, two, 3.0, GREY_TILE, trim, 1.25, 0.75, 0.4, gable=LACQUER, horn=1.0)
    front = edges(low)[0]
    sign(m, front.moved(n=0.55), 0, one - 0.75, 3.6, 0.8, BLACK, GOLD, 0.14)
    for u in (-5.6, -3.0, 3.0, 5.6):
        p = front.at(u, 0, 1.15)
        lantern(m, p.x, p.y, one - 0.05, 0.3)
    for u in (-2.6, 2.6):
        p = edges(up)[0].at(u, 0, 0.9)
        lantern(m, p.x, p.y, two - 0.1, 0.26)
    for s in (-1, 1):
        # Tall cloth banners at the kerb.
        x = s * 6.7
        m.tube([(x, -6.0, 0), (x, -6.0, 5.2)], 0.05, WALNUT, 6)
        m.tube([(x + s * 0.12, -6.0, 5.03), (x - s * 0.9, -6.0, 5.03)], 0.025, WALNUT, 5)
        flag = Frame((x, -6.0, 0), 0)
        m.cloth(flag, 0, -s * 0.84, 2.0, 5.02, TONES[1] if s > 0 else TONES[0], "banner")
        for k in range(3):
            cloth_glyph(m, flag, -s * 0.44, 4.2 - k * 0.8, 0.5, RED if s > 0 else TONES[1], (0, 5.02))
    for x in (-3.4, 3.4):
        m.cylinder(x, -5.6, 0.12, 0.85, 0.5, WALNUT, 12)
        for k in range(4):
            a = k * math.pi / 2 + 0.7
            m.cylinder(x + 0.85 * math.cos(a), -5.6 + 0.85 * math.sin(a), 0.12, 0.6, 0.2, WALNUT, 8)
    pots(m, front, (-5.9, 5.9), 0.35, 0.95, 0.34)


def china_hall(m):
    """Offices of the 1990s under a great glazed roof."""
    w, d, y, base, floor, floors = 14.0, 10.6, 0.9, 4.6, 3.4, 4
    top = base + floors * floor
    body = rect(0, y, w, d)
    m.yard(0, 0, 15.8, 15.4, Finish("paving", 0xBBB4A6), 0.1)
    m.box(0, y, 0, w + 1.0, d + 1.0, 0.5, GREY_STONE)
    m.core(0, y, w - 0.9, d - 0.9, 0.5, top)
    crimson = Finish("smooth", 0x9A2F22)
    for i, f in enumerate(edges(body)):
        bays = spread(7 if i % 2 == 0 else 5, f.half, 0.25)
        gap = (bays[1] - bays[0]) / 2
        with m.facade(f, 0.5, base, crimson) as g:
            for u in bays:
                if i == 0 and abs(u) < 2.2:
                    g.door(u, 0.52, 1.4, 2.7, LACQUER, leaves=2, fanlight=0.5, glazed=True)
                else:
                    g.window(u, 1.0, Window(1.4, 2.6, cols=3, rows=5, frame=GOLD, sill=None, bar=0.05))
        for k in range(floors):
            v = base + k * floor
            with m.facade(f, v, v + floor, Finish("stone", 0xD8CDB6)) as g:
                g.row(bays, v + 0.85, Window(1.35, 1.95, cols=2, rows=2, frame=BRONZE, sill=None))
            for u in bays:
                m.bar(f, u - 0.67, u + 0.67, v + 0.35, v + 0.78, 0, 0.05, Finish("smooth", 0x2F6B5B))
        for u in [bays[0] - gap] + [u + gap for u in bays]:
            m.bar(f, u - 0.16, u + 0.16, base + 0.3, top - 0.7, 0, 0.2, STONE)
            p = f.at(u, 0, 0.45)
            if i == 0:
                m.cylinder(p.x, p.y, 0.5, base - 0.2, 0.22, crimson, 12)
        # Painted beams under the eaves.
        m.bar(f, -f.half, f.half, top - 0.7, top, 0, 0.3, Finish("smooth", 0x2F6B8B))
        for u in spread(16 if i % 2 == 0 else 12, f.half):
            m.bar(f, u - 0.22, u + 0.22, top - 0.55, top - 0.15, 0.3, 0.36, GOLD if round(u * 7) % 2 else Finish("smooth", 0x2F8B6B))
    trim = Finish("smooth", 0x2F6B5B)
    skirt_roof(m, body, base - 0.25, 0.9, 0.65, GREEN_GLAZE, trim, 0.3)
    skirt_roof(m, offset(body, -0.6), top, 1.45, 1.2, GREEN_GLAZE, trim, 0.5)
    m.face([(a, b, top + 1.18) for a, b in offset(body, -0.55)], GREEN_GLAZE)
    upper = rect(0, y, w - 3.0, d - 3.0)
    m.core(0, y, w - 4, d - 4, top, top + 2.6, 0.5)
    for i, f in enumerate(edges(upper)):
        with m.facade(f, top + 0.8, top + 2.6, crimson) as g:
            g.row(spread(7 if i % 2 == 0 else 4, f.half, 0.3), top + 1.45, Window(1.0, 0.85, cols=3, rows=2, frame=GOLD, sill=None, bar=0.05))
    swept_roof(m, 0, y, w - 3.0, d - 3.0, top + 2.6, 3.3, GREEN_GLAZE, trim, 1.4, 0.8, 0.42, ridge=YELLOW_GLAZE, gable=crimson, horn=1.0)
    front = edges(body)[0]
    sign(m, front.moved(n=0.5), 0, base + 0.75, 5.6, 1.1, crimson, GOLD, 0.16)
    m.steps(front.moved(n=0.5), 0, 6.0, 0.5, 3, 0.35, GREY_STONE)
    for s in (-1, 1):
        # A lion on each side of the steps.
        x = s * 3.9
        m.box(x, -5.9, 0, 0.9, 1.2, 0.8, GREY_STONE)
        m.blob(x, -5.75, 1.15, 0.42, GREY_STONE, 1.0)
        m.blob(x, -6.05, 1.65, 0.36, GREY_STONE, 1.0)
        for u in (2.0, 5.6):
            p = front.at(s * u, 0, 0.95)
            lantern(m, p.x, p.y, base - 0.35, 0.34)
        m.planter(s * 6.2, -6.4, 0.1, 2.2, 0.9, 0.5, GREY_STONE)


def china_villa(m):
    """A three-storey house that a family built for itself: tiles, blue glass."""
    m.yard(0, 0, 15.2, 15.0, Finish("concrete", 0xB7B1A4), 0.08)
    x, y, w, d, floor = 0.6, 1.8, 10.2, 8.6, 3.2
    tile, trim = Finish("ceramic.wall", 0xFFFFFF), Finish("smooth", 0xF0ECE2)
    blue = Finish("smooth", 0x2E6E9E)
    top = 3 * floor
    body = rect(x, y, w, d)
    m.core(x, y, w - 0.9, d - 0.9, 0, top)
    front = edges(body)[0]
    for i, f in enumerate(edges(body)):
        for k in range(3):
            v = k * floor
            with m.facade(f, v, v + floor, tile if k else Finish("stone", 0xB98F6E)) as g:
                if i == 0 and k == 0:
                    g.door(0.2, 0.1, 2.2, 2.5, Finish("smooth", 0xB58A35), leaves=2)
                    g.row([-3.4, 3.7], 0.9, Window(1.9, 1.6, cols=3, frame=INOX, sill=trim))
                elif i == 0:
                    g.door(0.2, v + 0.1, 2.4, 2.4, blue, leaves=3, glazed=True)
                    g.row([-3.4, 3.7], v + 0.85, Window(1.9, 1.7, cols=3, frame=blue, sill=trim, arch=0.0))
                else:
                    g.row(spread(2, f.half, 0.8), v + 0.95, Window(1.4, 1.4, cols=2, frame=blue, sill=trim))
        m.bar(f, -f.half, f.half, floor - 0.15, floor + 0.12, 0, 0.1, trim)
    # Red paper couplets and lanterns flank the door.
    for s in (-1, 1):
        m.bar(front, 0.2 + s * 1.45 - 0.16, 0.2 + s * 1.45 + 0.16, 0.6, 2.6, 0, 0.03, TONES[0])
        for n in range(4):
            glyph(m, front, 0.2 + s * 1.45, 0.72 + n * 0.46, 0.24, GOLD, 0.03)
        p = front.at(0.2 + s * 2.1, 0, 0.8)
        lantern(m, p.x, p.y, floor - 0.25, 0.26)
        for v in (0, floor, 2 * floor):
            q = front.at(0.2 + s * 2.2, 0, 1.75)
            if v:
                m.cylinder(q.x, q.y, v, v + floor, 0.15, trim, 10)
            else:
                m.column(q.x, q.y, 0.08, floor - 0.15, 0.22, trim)
    m.bar(front, -1.0, 1.4, 2.7, 3.0, 0, 0.04, TONES[0])
    for n in range(4):
        glyph(m, front, -0.55 + n * 0.5, 2.73, 0.24, GOLD, 0.04)
    for v in (floor, 2 * floor):
        m.bar(front, -2.4, 2.8, v - 0.15, v + 0.08, 0, 2.05, trim)
        rail = [front.at(u, 0, n) for u, n in ((-2.3, 0.05), (-2.3, 1.95), (2.7, 1.95), (2.7, 0.05))]
        m.railing([(p.x, p.y) for p in rail], v + 0.08, "bars", INOX, 1.0)
    laundry(m, front, -2.0, 1.6, 2 * floor + 2.3, 1.2)
    m.bar(front, -2.4, 2.8, top - 0.15, top + 0.1, 0, 2.05, trim)
    m.hip(x, y, w, d, top, 2.4, Finish("tiles.roof"), 0.6, trim)
    m.gable(front.at(0.2, 0, 0).x, -3.0, 3.6, 4.8, top + 0.1, 1.5, Finish("tiles.roof"), tile, "y", 0.3, 0.3, 0.12, trim)
    unit(m, front, -4.4, floor + 0.15)
    unit(m, front, 2.55, 2 * floor + 0.2)
    # A yard wall and a steel gate.
    street = Frame((0, -7.1, 0), 0)
    for a, b in ((-7.4, -1.4), (3.0, 7.4)):
        m.bar(street, a, b, 0, 1.7, -0.25, 0, GREY_BRICK, back=True)
        m.bar(street, a - 0.05, b + 0.05, 1.7, 1.85, -0.35, 0.1, Finish("tiles", 0x8E4632), back=True)
    for a in (-1.2, 2.8):
        m.box(a, -7.22, 0, 0.6, 0.6, 2.6, Finish("ceramic", 0xB3563F), GOLD)
    m.railing([(-0.9, -7.2), (2.5, -7.2)], 0.05, "bars", Finish("smooth", 0x9A2F22), 1.9)
    m.tank(6.7, 5.6, 0.08, 0.6, 1.5, 0.3, INOX)
    tree(m, -6.0, -4.6, 3.4, 1.1)
    pots(m, front, (-3.9, -3.2, 3.4, 4.2), 0.08, 0.4, 0.3)


def china_spire(m):
    """A boom-era skyscraper: glass tiers with flying eaves, like a pagoda."""
    m.cladding = "panel"
    y, floor = 0.4, 3.4
    brass, bronze = Finish("smooth", 0xC9A45C), Finish("smooth", 0x7D6A48)
    glaze, granite = Finish("seam", 0xA9BCC0), Finish("stone", 0xA5806B)
    m.yard(0, 0, 15.6, 15.4, Finish("paving", 0xC2B7A2), 0.1)
    z = 0.0
    for n, (w, floors) in enumerate([(12.2, 5), (10.6, 3), (9.0, 3), (7.2, 2), (5.4, 2)]):
        ground = 1.6 if n == 0 else 0.0
        high = floors * floor + ground
        m.core(0, y, w - 1.5, w - 1.5, z, z + high, 0.75)
        v = z
        for k in range(floors):
            h = floor + (ground if k == 0 else 0)
            # Each floor leans out over the one below it.
            a, cut = w / 2 + 0.08 * k, 0.09 * w
            body = [(-a + cut, y - a), (a - cut, y - a), (a, y - a + cut), (a, y + a - cut), (a - cut, y + a), (-a + cut, y + a), (-a, y + a - cut), (-a, y - a + cut)]
            for i, f in enumerate(edges(body)):
                wide = i % 2 == 0
                m.glazing(f, -f.half, f.half, v + 0.12, v + h - 0.6, 0, max(2, round(f.half * 2 / 1.25)) if wide else 1, 1 if h < 4 else 2, brass, 0.09, 0.1, rooms=max(1, round(f.half * 2 / 3.4)))
                m.bar(f, -f.half, f.half, v + h - 0.6, v + h + 0.1, -0.1, 0.12, granite if n == 0 and k == 0 else bronze, ends=False)
                if wide:
                    for u in (-f.half, f.half):
                        m.bar(f, u - 0.16, u + 0.16, v, v + h, -0.05, 0.26, brass, under=k == 0)
            v += h
        z += high
        eaves = rect(0, y, w - 0.5, w - 0.5)
        skirt_roof(m, eaves, z + 0.1, 1.2, 0.8, glaze, brass, 0.7)
        m.face([(a, b, z + 0.85) for a, b in rect(0, y, w - 0.55, w - 0.55)], DECK)
        z += 0.55
    m.hip(0, y, 4.2, 4.2, z + 0.35, 2.0, glaze, 0.0, brass)
    m.far.append(("roof", 0, y, 3.0, 3.0, z, z + 5.0))
    m.lathe(0, y, [(0.6, z + 1.8), (0.42, z + 3.0), (0.75, z + 3.4), (0.3, z + 3.9), (0.55, z + 4.4), (0.2, z + 4.9), (0.36, z + 5.4), (0.1, z + 5.9), (0.05, z + 9.0), (0, z + 9.0)], brass, 12)
    # A red gate under a canopy, and lions' plinths.
    front = Frame((0, y - 6.1, 0), 0)
    m.bar(front, -3.0, 3.0, 3.5, 4.5, 0.15, 1.3, RED)
    for n in range(4):
        glyph(m, front, -1.8 + n * 1.2, 3.62, 0.72, GOLD, 1.3)
    for u in (-2.7, 2.7):
        p = front.at(u, 0, 1.0)
        m.cylinder(p.x, p.y, 0.1, 3.5, 0.22, RED, 12)
        lantern(m, p.x, p.y - 0.55, 3.0, 0.28)
    for x in (-5.4, 5.4):
        m.planter(x, -6.7, 0.1, 2.6, 0.8, 0.5, OLD)


def china_hui(m):
    """A white Huizhou house: stepped horse-head gables, black tiles, a carved
    gate and hardly a window to the street."""
    m.yard(0, 0, 15.4, 15.0, Finish("paving", 0xA3A19A), 0.1)
    lime, ink = Finish("plaster", 0xF0EDE4), Finish("tiles", 0x3B4145)
    x, y, w, d, eaves = -0.6, 1.8, 11.6, 9.4, 6.2
    m.core(x, y, w - 0.8, d - 0.8, 0, eaves, 0.4)
    slot = Window(0.75, 0.75, cols=2, rows=2, frame=WALNUT, sill=ink)
    front, right, back, left = sides(x, y, w, d)
    for f in (front, right, back, left):
        m.bar(f, -f.half, f.half, 0, 0.7, 0, 0.06, GREY_STONE)
    with m.facade(front, 0, eaves, lime) as g:
        g.door(0, 0.3, 1.7, 2.5, WALNUT, leaves=2)
        g.row([-3.9, 3.9], 4.0, slot)
        g.row([-3.9, 3.9], 1.6, slot.but(w=1.0, h=1.0))
    # The gate: stone jambs, brick carving and a small roof with raised ends.
    for s in (-1, 1):
        m.bar(front, s * 1.15 - 0.2, s * 1.15 + 0.2, 0, 3.3, 0, 0.22, GREY_STONE)
    m.bar(front, -1.5, 1.5, 2.95, 3.3, 0, 0.26, GREY_STONE)
    m.bar(front, -1.2, 1.2, 3.35, 3.95, 0, 0.12, GREY_BRICK)
    for k in range(5):
        m.bar(front, -0.95 + k * 0.42, -0.72 + k * 0.42, 3.45, 3.85, 0.12, 0.17, LIMESTONE)
    m.shed((front.at(0, 0, 0.32).x, front.at(0, 0, 0.32).y, 3.0, 0.7), 4.0, 4.4, ink, GREY_BRICK, 0.15, GREY_BRICK, 0.14)
    for s in (-1, 1):
        tip = front.at(s * 1.6, 4.15, 0.6)
        m.tube([tip, tip + Vector((s * 0.3, -0.1, 0.15)), tip + Vector((s * 0.45, -0.1, 0.45))], 0.06, ink, 5)
        lantern(m, front.at(s * 1.7, 0, 0.45).x, front.at(s * 1.7, 0, 0.45).y, 3.0, 0.24)
        m.box(front.at(s * 1.5, 0, 0.7).x, front.at(0, 0, 0.7).y, 0.1, 0.5, 0.5, 0.7, GREY_STONE)
    for f in (right, left, back):
        with m.facade(f, 0, eaves, lime) as g:
            g.row([-2.6, 2.6], 4.1, slot)
            if f is back:
                g.door(0, 0.2, 1.0, 2.2, WALNUT)
    # Two halls with a light well between them.
    m.gable(x, y - 2.7, w - 0.5, 4.0, eaves, 1.6, ink, lime, over=0.25, verge=0.0, thick=0.18, trim=GREY_BRICK)
    m.gable(x, y + 2.7, w - 0.5, 4.0, eaves, 1.9, ink, lime, over=0.25, verge=0.0, thick=0.18, trim=GREY_BRICK)
    m.face([(x - w / 2, y - 0.8, eaves), (x + w / 2, y - 0.8, eaves), (x + w / 2, y + 0.8, eaves), (x - w / 2, y + 0.8, eaves)], GREY_STONE)
    # Fire walls climb in steps above the roofs, each with its own tiles.
    for s in (-1, 1):
        f = right if s > 0 else left
        for at in (-2.7, 2.7):
            c = at if s > 0 else -at
            for half, high in ((2.5, 0.9), (1.55, 1.75), (0.7, 2.6)):
                m.bar(f, c - half, c + half, eaves - 0.05, eaves + high, -0.36, 0.0, lime, back=True, under=False)
                m.bar(f, c - half - 0.14, c + half + 0.14, eaves + high, eaves + high + 0.16, -0.56, 0.2, ink, back=True)
                m.bar(f, c - half - 0.1, c + half + 0.1, eaves + high + 0.16, eaves + high + 0.3, -0.3, -0.06, ink, back=True)
                for e in (-1, 1):
                    tip = f.at(c + e * (half + 0.1), eaves + high + 0.2, -0.18)
                    m.tube([tip, tip + f.u * e * 0.22 + UP * 0.1, tip + f.u * e * 0.3 + UP * 0.38], 0.06, ink, 5)
        far = f.at(0, 0, -0.18)
        m.far.append(("wall", far.x, far.y, 0.4, d, eaves, eaves + 1.6))
    # A low garden wall, a moon gate, bamboo and a jar of lotus.
    wall = Frame((6.3, -0.4, 0), 0)
    street = Frame((0, -6.9, 0), 0)
    for a, b in ((-7.4, -2.6), (2.6, 7.4)):
        m.bar(street, a, b, 0, 1.5, -0.24, 0, lime, back=True)
        m.bar(street, a - 0.06, b + 0.06, 1.5, 1.66, -0.38, 0.14, ink, back=True)
        for k in range(2):
            u = a + (b - a) * (k + 0.5) / 2
            breeze(m, street, u - 0.4, u + 0.4, 0.55, 1.15, GREY_BRICK, 0.2)
    m.bar(wall, -0.9, 0.9, 0, 2.6, -0.24, 0, lime, back=True)
    m.bar(wall, -1.0, 1.0, 2.6, 2.78, -0.38, 0.14, ink, back=True)
    circle = [wall.at(0.7 * math.cos(t * math.pi / 8), 1.35 + 0.85 * math.sin(t * math.pi / 8), 0.02) for t in range(16)]
    m.face(circle, Finish("smooth", 0x2C3331))
    for k in range(9):
        a, b = 5.7 + (k * 37 % 17) * 0.1, 2.4 + (k * 53 % 31) * 0.14
        m.tube([(a, b, 0), (a + 0.1, b, 2.4), (a + 0.35, b - 0.1, 3.6 + k % 3 * 0.3)], 0.035, Finish("leaves", 0x7E9A4A), 4)
        m.blob(a + 0.25, b - 0.05, 3.0 + k % 3 * 0.3, 0.42, Finish("leaves", 0x6E9A3E), 1.4, 1)
    m.lathe(-5.6, -4.6, [(0.5, 0.1), (0.75, 0.5), (0.66, 0.95), (0.55, 0.92), (0.0, 0.85)], Finish("ceramic", 0x55606A), 12)
    m.blob(-3.8, -5.6, 0.45, 0.6, SHRUB, 0.8)
    m.blob(3.9, -5.4, 0.5, 0.62, SHRUB, 0.8)


def china_danwei(s):
    """Work-unit flats: stair screens, balconies each closed in by its owner,
    cages, and solar water heaters on the roof. As wide as its lot."""
    floor, base = 2.9, 0.7
    s.heights(base, floor)
    w, d, y = 15.84, 9.6, 1.2
    wall, brick = Finish("plaster.wall"), Finish("brick", 0xA35A45)
    green = Finish("smooth", 0x4F8F83)
    body = rect(0, y, w, d)
    inside = lambda m, high: m.core(0, y, w - 0.9, d - 0.9, 0, high)
    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.96, 15.0, Finish("concrete", 0xA8A398), 0.08)
    for f in edges(body):
        m.wall(f, -f.half, f.half, 0, base, GREY_STONE)
    cycles(m, -2.9, -5.9, 8, 0.7)
    m.box(-0.4, -5.5, 2.0, 6.4, 1.8, 0.08, Finish("corrugated", 0x5F86A8))
    for x in (-3.4, -0.4, 2.6):
        m.post(x, -4.8, 0, 2.0, 0.08, STEEL)
    for x in (-6.3, 6.4):
        tree(m, x, -5.6, 3.3, 0.95)
    # A stone table for chess.
    m.cylinder(4.4, -6.0, 0, 0.7, 0.4, GREY_STONE, 10)
    for a, b in ((3.7, -6.0), (5.1, -6.0), (4.4, -6.7)):
        m.cylinder(a, b, 0, 0.42, 0.18, GREY_STONE, 8)
    for k, m in s.floors(4):
        inside(m, floor)
        front, right, back, left = edges(body)
        for f in (right, left):
            with m.facade(f, 0, floor, brick) as g:
                g.window(0, 1.0, Window(0.9, 1.2, cols=2, frame=green, sill=None))
        with m.facade(back, 0, floor, wall) as g:
            g.row(spread(6, back.half, 0.5), 0.95, Window(1.3, 1.35, cols=2, frame=green))
        for u in (-4.4, 2.6):
            unit(m, back, u + (k % 2) * 1.8, 0.2)
        with m.facade(front, 0, floor, wall) as g:
            for a in (-6.7, -1.45, 1.45, 6.7):
                g.window(a, 0.95, Window(1.2, 1.4, cols=2, frame=green))
        for q, side in enumerate((-1, 1)):
            u, mark = side * 4.1, (k + q * 2) % 4
            tone = [wall, STONE, Finish("plaster", 0xC9D6CF), Finish("ceramic", 0xE6E2D6)][mark]
            pane = green if mark % 2 else INOX
            m.bar(front, u - 1.6, u + 1.6, 0, 1.0, 0, 1.2, tone)
            m.bar(front, u - 1.65, u + 1.65, floor - 0.2, floor, 0, 1.27, STONE)
            if mark == 3:
                # Still open, with washing.
                laundry(m, front, u - 1.4, u + 1.4, 2.35, 0.95)
                pots(m, front, (u - 1.2, u + 1.1), 1.0, 1.08, 0.18)
                with m.facade(front.moved(n=0.02), 1.0, floor - 0.2, wall, u - 1.6, u + 1.6) as g:
                    g.window(u, 1.0, Window(2.0, 1.5, cols=3, frame=green, sill=None, inset=0.05))
                for e in (-1.57, 1.57):
                    m.bar(front, u + e - 0.04, u + e + 0.04, 1.0, floor - 0.2, 1.08, 1.16, tone, under=False)
            else:
                m.glazing(front, u - 1.6, u + 1.6, 1.0, floor - 0.2, 1.12, 4, 1, pane, 0.06, 0.05, 1)
                for e in (-1.58, 1.58):
                    wing = Frame(front.at(u + e, 0, 0.57), 90 if e > 0 else -90)
                    m.glazing(wing, -0.55, 0.55, 1.0, floor - 0.2, 0.0, 1, 1, pane, 0.06, 0.05, 1)
            if mark == 1:
                grille(m, front, u, 1.0, 3.1, 1.6, INOX, 1.25, 0.25)
                pots(m, front, (u - 1.0, u + 0.5), 1.0, 1.36, 0.14)
            grille(m, front, side * 6.7, 0.85, 1.35, 1.6, INOX, 0.05, 0.3 if (k + q) % 2 == 0 else 0.0)
            unit(m, front, side * 1.45, 0.15)
        breeze(m, front, -0.6, 0.6, -0.5, 1.4, STONE, 0.3)
        m.band(body, floor - 0.12, STONE, 0.05, 0.12)
    m = s.top()
    front = edges(body)[0]
    m.flat_roof(body, 0, wall, 0.8, STONE, Finish("concrete", 0x9C978C), 0.2)
    m.far.append(("wall", 0, y, w, d, 0, 0.8))
    z = 0.15
    m.penthouse(0, y + 1.2, z, 2.6, 4.0, 2.3, brick)
    for i in range(6):
        x = (-6.4, -4.6, -2.8, 2.8, 4.6, 6.4)[i]
        for t in range(5):
            m.tube([(x - 0.56 + t * 0.28, y - 3.2, z + 0.25), (x - 0.56 + t * 0.28, y - 2.0, z + 1.35)], 0.06, Finish("smooth", 0x27324A), 4)
        m.tube([(x - 0.8, y - 1.85, z + 1.5), (x + 0.8, y - 1.85, z + 1.5)], 0.24, INOX, 8)
        for e in (-0.6, 0.6):
            m.post(x + e, y - 1.8, z, z + 1.3, 0.05, STEEL)
    aerial(m, 6.6, y + 3.4, z)


def china_slab(s):
    """A lift slab of the 1990s: small tiles, round balconies, blue glass and a
    frame like a pair of wings on the roof."""
    floor, base = 2.95, 3.9
    s.heights(base, floor)
    w, d, y = 14.8, 9.4, 1.4
    tile, white, blue = Finish("ceramic.wall"), Finish("smooth", 0xF0ECE2), Finish("smooth", 0x3E6E8E)
    body = rect(0, y, w, d)
    inside = lambda m, high: m.core(0, y, w - 0.9, d - 0.9, 0, high)
    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.6, 15.0, Finish("paving", 0xB7AE9E), 0.1)
    tones = [TONES[0], TONES[2], TONES[3], TONES[4], TONES[1]]
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, Finish("stone", 0xA98A72)) as g:
            if i == 0:
                bays = spread(5, f.half, 0.3)
                for j, u in enumerate(bays):
                    if j == 2:
                        g.door(u, 0.12, 1.9, 2.6, BRONZE, leaves=2, glazed=True)
                    else:
                        g.shopfront(u, 0.12, 2.4, 2.7, INOX, 2, door=j % 2)
            elif i == 2:
                g.row(spread(5, f.half, 0.6), 1.3, Window(1.2, 1.1, cols=2, frame=INOX, sill=None))
    front = edges(body)[0]
    for j, u in enumerate(spread(5, front.half, 0.3)):
        if j != 2:
            sign(m, front, u, 3.0, 2.6, 0.7, tones[j], TONES[1] if j % 2 else STONE)
    m.bar(front, -1.5, 1.5, 3.0, 3.2, 0, 1.7, blue)
    for x in (-5.6, -2.6, 2.6, 5.6):
        m.planter(x, -6.5, 0.1, 1.5, 0.7, 0.45, GREY_STONE)
    for k, m in s.floors(3):
        inside(m, floor)
        front, right, back, left = edges(body)
        with m.facade(front, 0, floor, tile) as g:
            for a in (-6.3, -1.9, 1.9, 6.3):
                g.window(a, 0.8, Window(1.3, 1.6, cols=2, frame=INOX, sill=None))
            for a in (-4.1, 4.1):
                g.door(a, 0.08, 2.2, 2.3, INOX, leaves=3, glazed=True)
        # Bay windows push out beside the balconies.
        for a in (-6.3, -1.9, 1.9, 6.3):
            m.bar(front, a - 0.85, a + 0.85, 0.5, 0.72, 0, 0.45, white)
            m.bar(front, a - 0.85, a + 0.85, 2.45, 2.6, 0, 0.45, white)
        for q, u in enumerate((-4.1, 4.1)):
            curve = [(u - 1.45 + 2.9 * t / 8, 0.75 + 0.75 * math.sin(math.pi * t / 8)) for t in range(9)]
            deck = [front.at(a, 0, n) for a, n in [(u + 1.45, 0)] + curve[::-1] + [(u - 1.45, 0)]]
            m.slab([(p.x, p.y) for p in deck][::-1], -0.16, 0.0, white, OLD, white)
            path = [front.at(a, 0, n - 0.05) for a, n in [(u - 1.4, 0)] + curve + [(u + 1.4, 0)]]
            points = [(p.x, p.y) for p in path]
            for a, b in zip(points, points[1:]):
                way = Vector(b) - Vector(a)
                mid = (Vector(a) + Vector(b)) / 2
                f = Frame((mid.x, mid.y, 0), math.degrees(math.atan2(way.y, way.x)), way.length / 2)
                m.bar(f, -f.half, f.half, 0, 0.55, -0.05, 0.05, white, back=True, ends=False)
                m.bar(f, -f.half, f.half, 0.98, 1.04, -0.03, 0.03, INOX, back=True, ends=False)
            if (k + q) % 3 == 0:
                laundry(m, front, u - 1.1, u + 1.1, 2.25, 0.9)
            elif (k + q) % 3 == 1:
                pots(m, front, (u - 0.9, u + 0.8), 0.0, 1.0, 0.24)
            unit(m, front, u + 1.05, 0.1)
        for f in (right, left):
            with m.facade(f, 0, floor, tile) as g:
                g.row([-2.4, 2.4], 0.95, Window(1.1, 1.3, cols=2, frame=INOX, sill=None))
            m.bar(f, -0.5, 0.5, 0, floor, 0, 0.12, white, under=False)
        with m.facade(back, 0, floor, tile) as g:
            g.row(spread(6, back.half, 0.4), 0.95, Window(1.2, 1.3, cols=2, frame=INOX, sill=None))
            g.window(0, 1.2, Window(0.7, 1.1, cols=1, frame=INOX, sill=None))
        for u in (-5.0, 0.9, 3.8):
            unit(m, back, u, 0.15)
        m.bar(front, -0.55, 0.55, 0, floor, 0, 0.35, white, under=False)
        m.pane(front, [(-0.35, 0.3), (0.35, 0.3), (0.35, floor - 0.3), (-0.35, floor - 0.3)], 0.36)
    m = s.top()
    front = edges(body)[0]
    m.flat_roof(body, 0, tile, 1.0, white, DECK, 0.24)
    m.far.append(("wall", 0, y, w, d, 0, 1.0))
    m.box(0, y + 0.6, 0.15, 4.2, 5.4, 3.0, tile, DECK)
    m.far.append(("wall", 0, y + 0.6, 4.2, 5.4, 0.2, 3.1))
    swept_roof(m, 0, y + 0.6, 4.2, 5.0, 3.15, 1.6, Finish("tiles.roof"), white, 0.7, 0.2, 0.5, along="x", gable=white)
    for side in (-1, 1):
        for b in (-3.6, 3.6):
            m.post(side * 6.9, y + b, 0.15, 2.9, 0.3, white)
            m.post(side * 3.4, y + b, 0.15, 3.7, 0.3, white)
            m.tube([(side * 3.2, y + b, 3.75), (side * 5.0, y + b, 2.95), (side * 7.2, y + b, 3.1)], 0.16, white, 5)
        for t in range(6):
            x = 3.5 + t * 0.68
            m.box(side * x, y, 3.62 - (x - 3.5) * 0.38 + max(0, x - 5.2) * 0.4, 0.13, 7.4, 0.15, white)


def china_tower(s):
    """A tower of the housing boom: a cross plan over shops, stacked bays and a
    tiled lantern on top."""
    floor, base = 2.95, 4.9
    s.heights(base, floor)
    wall, white = Finish("plaster.wall"), Finish("smooth", 0xF0ECE2)
    wings = [rect(0, 1.0, 14.2, 7.2), rect(0, 0.6, 7.4, 12.4)]

    def inside(m, high):
        m.core(0, 1.0, 13.3, 6.3, 0, high)
        m.core(0, 0.6, 6.5, 11.5, 0, high)

    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.4, 15.0, Finish("paving", 0xB7AE9E), 0.1)
    podium = rect(0, 0.6, 14.8, 13.2)
    m.far.append(("wall", 0, 0.6, 14.8, 13.2, 0, 4.2))
    for i, f in enumerate(edges(podium)):
        with m.facade(f, 0, 4.2, Finish("stone", 0xB98F6E)) as g:
            for u in spread(5 if i % 2 == 0 else 4, f.half, 0.3):
                g.shopfront(u, 0.12, 2.3, 2.9, BRONZE, 2, door=0)
        if i == 0:
            for k, u in enumerate(spread(5, f.half, 0.3)):
                sign(m, f, u, 3.2, 2.4, 0.7, TONES[k % 5], TONES[6] if k % 2 else TONES[1])
    m.flat_roof(podium, 4.2, white, 0.6, white, Finish("paving", 0xA9A297))
    for x, b in ((-5.6, -4.4), (5.6, -4.4), (-5.6, 5.7), (5.6, 5.7)):
        m.planter(x, b, 4.35, 2.4, 0.9, 0.4, GREY_STONE)
    for k, m in s.floors(3):
        inside(m, floor)
        pane = Window(1.5, 1.6, cols=3, frame=white, sill=None)
        for j, body in enumerate(wings):
            for i, f in enumerate(edges(body)):
                us = {0: [-5.3, 5.3], 2: [-5.3, 5.3], 1: [0.0], 3: [0.0]}[i] if j == 0 else {0: [-2.1, 2.1], 2: [-2.1, 2.1], 1: [-4.9, 4.6], 3: [-4.6, 4.9]}[i]
                with m.facade(f, 0, floor, wall) as g:
                    for u in us:
                        g.window(u, 0.75, pane.but(w=1.7 if j == 0 and i % 2 == 0 else 1.5))
                for q, u in enumerate(us):
                    # A bay with its cooling unit behind a slatted rail.
                    m.bar(f, u - 1.05, u + 1.05, 0.3, 0.6, 0, 0.5, white)
                    m.bar(f, u - 1.05, u + 1.05, 2.42, 2.58, 0, 0.5, white)
                    if i in (0, 2) and j == 1:
                        m.balcony(f, u, 0.05, 2.7, 1.1, "glass", white, white, 0.16)
                        if i == 0 and (k + q) % 2:
                            laundry(m, f, u - 1.1, u + 1.1, 2.3, 0.75)
                    elif (k + q + i) % 2 == 0:
                        unit(m, f, u + 1.45, 0.3)
                m.bar(f, -f.half, f.half, -0.08, 0.06, 0, 0.09, white, ends=False)
    m = s.top()
    for body in wings:
        m.flat_roof(body, 0, white, 1.0, white, DECK, 0.24)
    m.far.append(("wall", 0, 1.0, 14.2, 7.2, 0, 1.0))
    m.box(0, 1.0, 0.2, 5.4, 5.0, 4.0, wall, DECK)
    m.far.append(("wall", 0, 1.0, 5.4, 5.0, 0.2, 4.2))
    for f in sides(0, 1.0, 5.4, 5.0):
        for u in (-1.4, 0, 1.4):
            m.bar(f, u - 0.4, u + 0.4, 1.2, 3.4, 0, 0.05, Finish("smooth", 0x35505E))
    for side in (-1, 1):
        for a in (2.9, 6.6):
            for b in (-1.7, 3.7):
                m.post(side * a, b, 0.2, 4.5 if a < 3 else 3.1, 0.3, white)
        for b in (-1.7, 3.7):
            m.tube([(side * 2.7, b, 4.6), (side * 4.8, b, 3.6), (side * 7.0, b, 3.8)], 0.16, white, 6)
        for t in range(7):
            x = 2.9 + t * 0.66
            m.box(side * x, 1.0, 4.45 - (x - 2.9) * 0.42 + max(0, x - 5.2) * 0.45, 0.14, 6.0, 0.16, white)
    swept_roof(m, 0, 1.0, 5.4, 5.0, 4.2, 1.9, Finish("tiles.roof"), white, 0.8, 0.25, 0.5, gable=white)


def china_highrise(s):
    """A new residence in the manner of the 1920s: stone piers from the street
    to a stepped crown, with bronze rails between them."""
    floor, base = 3.1, 7.2
    s.heights(base, floor)
    y, w, d = 0.6, 12.6, 11.2
    stone, bronze = Finish("stone.wall"), Finish("smooth", 0x5A4632)
    pale = Finish("stone", 0xE2D8C2)
    body = rect(0, y, w, d)
    inside = lambda m, high: m.core(0, y, w - 1.0, d - 1.0, 0, high, 0.5)
    piers = lambda f: [-f.half + 0.45, -f.half * 0.36, f.half * 0.36, f.half - 0.45]
    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.6, 15.4, Finish("paving", 0xBBAF9A), 0.1)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, pale) as g:
            for u in (-f.half * 0.68, 0, f.half * 0.68):
                if u == 0 and i % 2 == 0:
                    g.door(0, 0.12, 2.4, 3.6, bronze, fanlight=1.6, leaves=2, glazed=True, frame=bronze)
                else:
                    g.window(u, 0.8, Window(2.0, 4.4, cols=2, rows=3, arch=0.9, frame=bronze, sill=pale, surround=stone))
        for u in piers(f):
            m.bar(f, u - 0.42, u + 0.42, 0, base, 0, 0.45, pale, under=False)
    m.ring(body, [(0, 5.9), (0.5, 5.9), (0.5, 6.1), (0.75, 6.35), (0.75, 6.6), (0, 6.6)], pale)
    front = edges(body)[0]
    m.bar(front, -2.4, 2.4, 4.5, 4.75, 0.3, 2.1, bronze, back=True)
    for u in (-2.2, 2.2):
        p = front.at(u, 0, 1.9)
        m.column(p.x, p.y, 0.1, 4.5, 0.24, pale, 12)
    for x in (-6.3, 6.3):
        m.cypress(x, -6.4, 3.8, 0.1, 0.6)
        m.planter(x * 0.62, -6.7, 0.1, 1.7, 0.8, 0.5, GREY_STONE)
    for k, m in s.floors(3):
        inside(m, floor)
        for i, f in enumerate(edges(body)):
            marks = piers(f)
            with m.facade(f, 0, floor, stone) as g:
                for q, (a, b) in enumerate(zip(marks, marks[1:])):
                    u, wide = (a + b) / 2, b - a - 1.3
                    if q == 1:
                        g.window(u, 0.55, Window(wide, 2.1, cols=3, frame=bronze, sill=None, inset=0.3))
                    else:
                        g.door(u, 0.05, wide, 2.55, bronze, leaves=2, glazed=True, frame=bronze)
            for u in marks:
                m.bar(f, u - 0.36, u + 0.36, 0, floor, 0, 0.42, stone, under=False)
                m.bar(f, u - 0.12, u + 0.12, 0, floor, 0.42, 0.52, pale, under=False)
            for q, (a, b) in enumerate(zip(marks, marks[1:])):
                u, half = (a + b) / 2, (b - a) / 2 - 0.36
                if q == 1:
                    # A cast panel below the window.
                    m.bar(f, u - half, u + half, 0.0, 0.5, 0, 0.12, bronze, ends=False)
                    for t in range(4):
                        x = u - half * 0.75 + half * 0.5 * t
                        m.bar(f, x - 0.1, x + 0.1, 0.1, 0.4, 0.12, 0.17, pale, under=False)
                else:
                    m.bar(f, u - half, u + half, -0.12, 0.04, 0, 0.62, pale)
                    path = [f.at(u - half, 0, 0.55), f.at(u + half, 0, 0.55)]
                    m.railing([(p.x, p.y) for p in path], 0.04, "bars", bronze, 1.0)
                    if (k + q + i) % 3 == 0:
                        pots(m, f, (u - half * 0.5, u + half * 0.4), 0.04, 0.32, 0.2)
    m = s.top()
    m.ring(body, [(0, -0.05), (0.62, -0.05), (0.62, 0.2), (0.8, 0.45), (0.8, 0.7), (0, 0.7)], pale)
    m.slab(body, 0, 0.7, stone, DECK)
    tiers = [(10.4, 9.0, 0.7, 4.3), (7.6, 6.4, 4.3, 7.4), (4.6, 3.8, 7.4, 9.8)]
    for j, (a, b, low, high) in enumerate(tiers):
        tier = rect(0, y, a, b)
        m.core(0, y, a - 0.6, b - 0.6, low - 0.1, high, 0.3)
        for f in edges(tier):
            n = 3 if j < 2 else 1
            with m.facade(f, low, high, stone) as g:
                g.row(spread(n, f.half, 0.5), low + 0.5, Window(f.half * 2 / n * 0.5, high - low - 1.1, cols=2, rows=2, frame=bronze, sill=None, inset=0.25))
            for u in [-f.half + 0.3] + [f.half * (2 * t / n - 1) for t in range(1, n)] + [f.half - 0.3]:
                m.bar(f, u - 0.26, u + 0.26, low, high + 0.7, 0, 0.3, pale, under=False, back=True)
        m.slab(offset(tier, 0.1), high, high + 0.25, pale, DECK)
    m.lathe(0, y, [(1.5, 10.0), (1.2, 10.7), (0.35, 11.4), (0.12, 12.4), (0.0, 14.2)], Finish("seam", 0xB08A4A), 8, False)


DESIGNS = [china_house, china_villa, china_hui, china_row, china_shop, china_hall, china_spire]
STACKS = [china_danwei, china_slab, china_tower, china_highrise]
