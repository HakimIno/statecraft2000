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


def china_block(m):
    """Work-unit flats: stair windows, caged balconies, solar water heaters."""
    w, d, y, floor, floors = 15.4, 10.0, 0.9, 2.95, 6
    top = floors * floor + 0.6
    wall, brick = Finish("plaster", 0xE6D9BE), Finish("brick", 0xA35A45)
    body = rect(0, y, w, d)
    front, right, back, left = edges(body)
    m.yard(0, 0, 15.8, 14.6, Finish("concrete", 0xA8A398), 0.08)
    m.core(0, y, w - 0.9, d - 0.9, 0, top)
    frame = Finish("smooth", 0x4F8F83)
    for f in edges(body):
        m.wall(f, -f.half, f.half, 0, 0.6, GREY_STONE)
    for k in range(floors):
        v = 0.6 + k * floor
        for f in (right, left):
            with m.facade(f, v, v + floor, brick) as g:
                g.row([0.0], v + 1.0, Window(0.9, 1.2, cols=2, frame=frame))
        with m.facade(back, v, v + floor, wall) as g:
            g.row(spread(6, back.half, 0.5), v + 0.95, Window(1.3, 1.35, cols=2, frame=frame))
        with m.facade(front, v, v + floor, wall) as g:
            for s in (-1, 1):
                for a in (1.35, 6.5):
                    g.window(s * a, v + 0.95, Window(1.2, 1.4, cols=2, frame=frame))
        for s in (-1, 1):
            # A glazed balcony, each closed in by its owner.
            u = s * 4.0
            tone = [wall, STONE, Finish("plaster", 0xC9D6CF)][(k + (s > 0)) % 3]
            m.bar(front, u - 1.6, u + 1.6, v, v + 1.0, 0, 1.25, tone)
            m.glazing(front, u - 1.6, u + 1.6, v + 1.0, v + floor - 0.2, 1.17, 5, 1, frame if (k + s) % 2 else INOX, 0.06, 0.05, 1)
            m.bar(front, u - 1.65, u + 1.65, v + floor - 0.2, v + floor, 0, 1.32, STONE)
            for e in (-1.58, 1.58):
                side = Frame(front.at(u + e, 0, 0.6), 90 if e > 0 else -90)
                m.glazing(side, -0.55, 0.55, v + 1.0, v + floor - 0.2, 0.0, 2, 1, frame, 0.06, 0.05, 1)
            if (k * 2 + s) % 3 == 0:
                grille(m, front, u, v + 1.0, 3.1, 1.7, INOX, 1.3, 0.25)
                pots(m, front, (u - 1.0, u + 0.5), v + 1.0, 1.42, 0.14)
            elif k % 2:
                laundry(m, front, u - 1.4, u + 1.3, v + 2.6, 1.7)
            grille(m, front, s * 6.5, v + 0.85, 1.35, 1.6, INOX, 0.05, 0.35 if k % 2 == 0 else 0.0)
            unit(m, front, s * 1.35, v + 0.2, 0)
        # Pierced screens light the stairs.
        if k < floors - 1:
            breeze(m, front, -0.55, 0.55, v + 1.5, v + floor + 0.6, STONE, 0.3)
    m.band(body, 0.6 + floor, brick, 0.05, 0.3)
    m.bar(front, -1.1, 1.1, 2.7, 2.85, 0, 1.5, STONE)
    m.door(front.moved(n=0.24), 0, 0.1, 1.2, 2.2, Finish("smooth", 0x3F6E5F), leaves=2)
    m.flat_roof(body, top, wall, 0.8, STONE, Finish("concrete", 0x9C978C), 0.2)
    z = top + 0.15
    m.penthouse(0, y + 1.2, z, 2.6, 4.0, 2.3, brick)
    for i in range(8):
        # Glass tubes below a steel barrel.
        x = -6.6 + i * 1.75 if i < 4 else -5.2 + i * 1.7
        for t in range(7):
            m.tube([(x - 0.6 + t * 0.2, y - 3.2, z + 0.25), (x - 0.6 + t * 0.2, y - 2.0, z + 1.35)], 0.05, Finish("smooth", 0x27324A), 5)
        for s in (-0.6, 0.6):
            m.post(x + s, y - 1.8, z, z + 1.3, 0.05, STEEL)
        barrel = [(x - 0.85, y - 1.85, z + 1.5), (x + 0.85, y - 1.85, z + 1.5)]
        m.tube(barrel, 0.24, INOX, 10)
    aerial(m, 6.6, y + 3.4, z)
    for x in (-6.6, 6.6, -2.4, 2.4):
        tree(m, x, -6.0, 3.0, 0.85)


def china_tower(m):
    """A tower of the housing boom, with stacked bay windows and a winged top."""
    floor, floors, base = 2.95, 11, 4.2
    top = base + floors * floor
    wall, tint, white = Finish("plaster.wall", 0xFFF6E8), Finish("plaster", 0xB5674A), Finish("smooth", 0xF0ECE2)
    m.yard(0, 0, 15.4, 15.0, Finish("paving", 0xB7AE9E), 0.1)
    # A cross plan gives every room a window.
    wings = [rect(0, 1.0, 14.4, 7.2), rect(0, 0.6, 7.4, 12.6)]
    m.core(0, 1.0, 13.5, 6.3, 0, top)
    m.core(0, 0.6, 6.5, 11.7, 0, top)
    podium = rect(0, 0.6, 14.8, 13.2)
    for i, f in enumerate(edges(podium)):
        with m.facade(f, 0, base, Finish("stone", 0xB98F6E)) as g:
            for u in spread(5 if i % 2 == 0 else 4, f.half, 0.3):
                g.shopfront(u, 0.12, 2.3, 2.9, BRONZE, 2, door=0)
        if i == 0:
            for k, u in enumerate(spread(5, f.half, 0.3)):
                sign(m, f, u, 3.2, 2.4, 0.7, TONES[k % 5], TONES[6] if k % 2 else TONES[1])
    m.flat_roof(podium, base, white, 0.7, white, Finish("paving", 0xA9A297))
    pane = Window(1.4, 1.6, cols=3, rows=1, frame=white, sill=None)
    for j, body in enumerate(wings):
        for i, f in enumerate(edges(body)):
            long = f.half > 5
            us = {0: [-5.4, 5.4], 2: [-5.4, 5.4], 1: [0.0], 3: [0.0]}[i] if j == 0 else {0: [-2.2, 2.2], 2: [-2.2, 2.2], 1: [-5.0, 4.6], 3: [-4.6, 5.0]}[i]
            for k in range(floors):
                v = base + k * floor
                body_wall = tint if k >= floors - 2 else wall
                with m.facade(f, v, v + floor, body_wall) as g:
                    for u in us:
                        g.window(u, v + 0.75, pane.but(w=1.7 if j == 0 and i % 2 == 0 else 1.5))
                for u in us:
                    # A bay with its cooling unit behind a slatted rail.
                    m.bar(f, u - 1.05, u + 1.05, v + 0.35, v + 0.65, 0, 0.5, white)
                    m.bar(f, u - 1.05, u + 1.05, v + 2.4, v + 2.58, 0, 0.5, white)
                    if i == 0 and j == 1:
                        m.balcony(f, u, v + 0.05, 2.7, 1.1, "glass", white, white, 0.16)
            if long or j == 1:
                m.bar(f, -f.half, f.half, top - 2 * floor - 0.15, top - 2 * floor + 0.15, 0, 0.16, white)
    for j, body in enumerate(wings):
        m.flat_roof(body, top, white, 1.0, white, DECK, 0.24)
    # The top: red-tiled wings on a white frame.
    z = top + 0.9
    m.box(0, 1.0, z - 0.7, 5.4, 5.0, 4.0, wall, DECK)
    for s in (-1, 1):
        for a in (2.9, 6.6):
            for b in (-1.7, 3.7):
                m.post(s * a, b, z, z + (3.6 if a < 3 else 2.2), 0.3, white)
        for b in (-1.7, 3.7):
            m.tube([(s * 2.7, b, z + 3.7), (s * 4.8, b, z + 2.7), (s * 7.3, b, z + 2.9)], 0.16, white, 6)
        for t in range(7):
            x = 2.9 + t * 0.7
            m.box(s * x, 1.0, z + 3.55 - (x - 2.9) * 0.42 + max(0, x - 5.2) * 0.45, 0.14, 6.0, 0.16, white)
    swept_roof(m, 0, 1.0, 5.4, 5.0, z + 3.3, 1.9, Finish("tiles", 0xA64B32), white, 0.8, 0.25, 0.5, gable=white)
    for x in (-6.2, 6.2):
        tree(m, x, -6.4, 3.0, 0.8)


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
        m.tube([(x, -6.0, 0), (x, -6.0, 5.2)], 0.05, WALNUT, 5)
        flag = Frame((x, -6.0, 0), 0)
        m.bar(flag, *sorted((0, -s * 0.8)), 2.0, 5.0, -0.02, 0.02, TONES[1] if s > 0 else TONES[0], back=True)
        for k in range(3):
            glyph(m, flag, -s * 0.4, 4.2 - k * 0.8, 0.5, RED if s > 0 else TONES[1], 0.02)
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


DESIGNS = [china_house, china_villa, china_row, china_block, china_tower, china_shop, china_hall, china_spire]
