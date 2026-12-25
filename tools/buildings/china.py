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
    """A Northern Siheyuan courtyard house: four grey-tiled halls around a
    stone-paved yard, crimson columns, carved screen wall and studded red gate."""
    m.yard(0, 0, 15.2, 15.0, Finish("paving", 0xABA79E), 0.12)
    roof = Finish("tiles.roof", 0xFFFFFF)
    brick_w = Finish("brick", 0x8A8D8A)
    paper = Window(1.3, 1.6, cols=4, rows=4, frame=LACQUER, sill=None, bar=0.05)

    def hall(x, y, w, d, eaves, rise, face, along="x", red=True):
        wide, deep = (w, d) if along == "x" else (d, w)
        m.box(x, y, 0, wide + 0.7, deep + 0.7, 0.42, GREY_STONE)
        m.core(x, y, wide - 0.7, deep - 0.7, 0.42, eaves, 0.35)
        for f in sides(x, y, wide, deep):
            front = f.degrees % 360 == face % 360
            with m.facade(f, 0.42, eaves, LACQUER if front and red else brick_w) as g:
                if front:
                    g.door(0, 0.44, 1.5, 2.2, LACQUER, leaves=2, fanlight=0.4)
                    bays = [s * (f.half * 0.62) for s in (-1, 1)]
                    g.row(bays, 1.1, paper.but(w=min(2.2, f.half * 0.55)))
                elif f.half >= 3.5:
                    # Subtle high carved transom windows on rear outer wall.
                    g.row([-2.6, 2.6], eaves - 1.35, Window(0.85, 0.75, cols=3, rows=2, frame=WALNUT, sill=GREY_STONE))
            if front:
                for u in spread(4, f.half, -f.half / 3 + 0.12):
                    p = f.at(u, 0, 0.5)
                    m.cylinder(p.x, p.y, 0.42, eaves + 0.05, 0.13, LACQUER, 10)
            else:
                m.bar(f, -f.half, f.half, 0.42, 0.95, 0, 0.04, GREY_STONE)
        swept_roof(m, x, y, w, d, eaves, rise, roof, Finish("smooth.accent"), 0.85, 0.42, 0.3, along, gable=brick_w, horn=0.55)

    hall(0, 4.7, 10.6, 3.9, 3.95, 2.4, 0)
    hall(-5.2, -1.0, 5.6, 2.9, 3.25, 1.5, 90, "y")
    hall(5.2, -1.0, 5.6, 2.9, 3.25, 1.5, -90, "y")
    # Street wall with stone base, tiled cap, pierced breeze windows & gatehouse.
    wall = Frame((0, -6.1, 0), 0)
    for a, b in ((-7.2, -1.55), (1.55, 7.2)):
        m.bar(wall, a, b, 0, 0.65, -0.42, 0.02, GREY_STONE, back=True)
        m.bar(wall, a, b, 0.65, 2.7, -0.4, 0, brick_w, back=True)
        for t in (-1, 1):
            edge, mid = (0.3, -0.2) if t < 0 else (-0.7, -0.2)
            q = [wall.at(a, 2.7, edge), wall.at(b, 2.7, edge), wall.at(b, 3.15, mid), wall.at(a, 3.15, mid)]
            m.face(q if t < 0 else q[::-1], roof)
        m.tube([wall.at(a, 3.17, -0.2), wall.at(b, 3.17, -0.2)], 0.08, roof, 5)
        breeze(m, wall, (a + b) / 2 - 0.55, (a + b) / 2 + 0.55, 1.25, 2.2, STONE, 0.28)
    m.box(0, -5.7, 0, 3.2, 1.7, 3.5, brick_w)
    gate = Frame((0, -6.55, 0), 0)
    studded_gate(m, gate, 0, 0.35, 1.9, 2.4)
    m.bar(gate, -1.2, 1.2, 2.85, 3.3, 0, 0.12, Finish("smooth.accent"))
    sign(m, gate, 0, 2.88, 1.5, 0.4, BLACK, GOLD, 0.16)
    m.steps(gate, 0, 2.4, 0.35, 2, 0.3, GREY_STONE)
    swept_roof(m, 0, -5.7, 3.2, 1.7, 3.5, 1.2, roof, Finish("smooth.accent"), 0.6, 0.35, 0.3, gable=brick_w, horn=0.5)
    for s in (-1, 1):
        lantern(m, s * 1.25, -7.0, 3.2, 0.26)
        porch_lamp(m, gate, s * 1.35, 2.15, 0.02, BLACK)
        m.lathe(s * 1.35, -6.95, [(0.3, 0), (0.28, 0.35), (0.18, 0.45), (0.28, 0.7), (0.2, 0.98), (0, 1.02)], GREY_STONE, 8)
        lantern(m, s * 2.0, 2.3, 3.75, 0.24)
    # Courtyard spirit screen & garden tree.
    m.box(0, -3.5, 0.12, 2.8, 0.35, 2.2, brick_w)
    m.box(0, -3.5, 2.32, 3.1, 0.6, 0.16, roof)
    tree(m, -2.1, -1.4, 4.1, 1.3)
    pots(m, Frame((0, 1.9, 0), 0), (-3.2, 3.2, 2.4), 0.12, 0.2, 0.34)


def china_row(m):
    """A Shanghai Shikumen lane row: grey brick, red bands, carved limestone
    gates, dormers, and detailed rear service yards."""
    wide, d, y, eaves, count = 3.9, 9.2, 0.9, 7.0, 4
    m.yard(0, -0.4, 15.8, 14.2, Finish("paving", 0xA49F95), 0.08)
    roof = Finish("tiles.roof", 0xFFFFFF)
    body = rect(0, y, wide * count, d)
    m.core(0, y, wide * count - 0.9, d - 0.9, 0, eaves, 0.35)
    front, right, back, left = edges(body)
    teal = Finish("smooth.accent")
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
                if f is back and k == 0:
                    for i in range(count):
                        x = (i - 1.5) * wide
                        g.door(x - 0.8, 0.1, 0.95, 2.15, WALNUT)
                        g.window(x + 0.8, 1.05, pane.but(h=1.35))
                else:
                    g.row(spread(8 if f is back else 3, f.half, 0.4), v + 1.0, pane.but(h=1.4))
    for v in (0.5, 2.9, 3.6, 4.2, 6.2):
        m.band(body, v, Finish("brick", 0xA0523D), 0.03, 0.22)
    m.band(body, 3.4, STONE, 0.12, 0.2)
    for i in range(count):
        x = (i - 1.5) * wide
        for s in (-1, 1):
            m.bar(front, x + s * 0.95 - 0.2, x + s * 0.95 + 0.2, 0, 2.75, 0, 0.22, LIMESTONE)
        m.bar(front, x - 1.25, x + 1.25, 2.6, 2.95, 0, 0.3, LIMESTONE)
        arc = outline(x, 2.95, 2.3, 0.85, 0.8, 10)
        m.face([front.at(u, v, 0.2) for u, v in arc], LIMESTONE)
        for (a, b), (c, e) in zip(arc[2:], arc[3:]):
            m.face([front.at(a, b, 0.2), front.at(a, b, 0), front.at(c, e, 0), front.at(c, e, 0.2)], LIMESTONE)
        m.bar(front, x - 0.45, x + 0.45, 3.1, 3.45, 0.2, 0.27, GREY_STONE)
        porch_lamp(m, front, x + 1.35, 2.25, 0.02, BLACK)
        if i < count - 1:
            m.tube([front.at(x + wide / 2, 0, 0.12), front.at(x + wide / 2, eaves, 0.12)], 0.06, STEEL, 5)
            m.tube([back.at(x + wide / 2, 0, 0.12), back.at(x + wide / 2, eaves, 0.12)], 0.055, STEEL, 5)
        unit(m, front, x + 1.45, 3.75)
        # Rear rain visors, small balconies and AC units so back elevation is rich.
        visor(m, back, x - 0.8, 2.45, 1.35, 0.55, 0.08, GREY_STONE)
        if i in (1, 2):
            m.balcony(back, x, 3.55, 2.6, 0.85, "bars", STONE, BLACK, 0.12)
        ac_stack(m, back, x + 1.35, 3.7, 1)
        m.dormer(front.moved(u=x, n=-0.9), 0, eaves + 0.75, Window(1.1, 0.85, cols=3, rows=1, frame=teal, sill=None, inset=0.08), 1.9, WHITE, roof, 0.45)
        m.chimney(x - 1.5, y + 1.2, eaves + 1.6, eaves + 3.7, GREY_BRICK, 0.7, 0.6, 1)
    m.gable(0, y, wide * count, d, eaves, 3.0, roof, GREY_BRICK, over=0.45, verge=0.15, trim=STONE)
    gutter_eave(m, front, -wide * 2, wide * 2, eaves - 0.05, 0.45, DARK)
    gutter_eave(m, back, -wide * 2, wide * 2, eaves - 0.05, 0.45, DARK)
    fence_wall(m, -7.6, 7.1, 7.6, 7.1, 1.4, GREY_BRICK, roof)
    laundry(m, front.moved(u=-3.9), -1.5, 1.5, 3.3, 1.2)
    pots(m, front, (-7.0, -4.9, -0.95, 0.9, 5.0, 6.9), 0.08, 0.6)
    cycles(m, -2.4, -5.6, 3)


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
    """A three-storey modern Chinese family villa: dressed stone base, tiled
    upper floors, columned portico, red couplets, landscaped yard and real driveway car."""
    x, y, w, d, floor = -0.8, 1.8, 9.8, 8.2, 3.15
    tile, trim = Finish("ceramic.wall", 0xFFFFFF), Finish("smooth", 0xF0ECE2)
    roof = Finish("tiles.roof", 0xFFFFFF)
    frame = Finish("smooth.accent")
    top = 3 * floor
    body = rect(x, y, w, d)
    m.core(x, y, w - 0.8, d - 0.8, 0, top)
    front, right, back, left = edges(body)
    for i, f in enumerate((front, right, back, left)):
        for k in range(3):
            v = k * floor
            with m.facade(f, v, v + floor, tile if k else Finish("stone", 0xB59072)) as g:
                if i == 0 and k == 0:
                    g.door(0.0, 0.14, 2.1, 2.48, Finish("smooth", 0xA87C2E), leaves=2)
                    g.row([-3.1, 3.1], 0.9, Window(1.75, 1.55, cols=3, frame=INOX, sill=trim, head=trim))
                elif i == 0:
                    g.door(0.0, v + 0.12, 2.3, 2.35, frame, leaves=3, glazed=True)
                    g.row([-3.1, 3.1], v + 0.85, Window(1.75, 1.65, cols=3, frame=frame, sill=trim, head=trim))
                elif i == 2 and k == 0:
                    g.door(-1.2, 0.14, 2.4, 2.2, frame, leaves=2, glazed=True)
                    g.window(2.4, 0.95, Window(1.6, 1.45, cols=2, frame=frame, sill=trim))
                else:
                    g.row(spread(2, f.half, 0.8), v + 0.95, Window(1.4, 1.4, cols=2, frame=frame, sill=trim))
        m.bar(f, -f.half, f.half, floor - 0.14, floor + 0.12, 0, 0.10, trim)
        m.bar(f, -f.half, f.half, 2 * floor - 0.10, 2 * floor + 0.10, 0, 0.08, trim)
    for s in (-1, 1):
        m.bar(front, s * 1.38 - 0.15, s * 1.38 + 0.15, 0.6, 2.55, 0, 0.03, TONES[0])
        for n in range(4):
            glyph(m, front, s * 1.38, 0.72 + n * 0.45, 0.22, GOLD, 0.03)
        p = front.at(s * 2.0, 0, 0.8)
        lantern(m, p.x, p.y, floor - 0.25, 0.24)
        for v in (0, floor, 2 * floor):
            q = front.at(s * 2.1, 0, 1.7)
            if v:
                m.cylinder(q.x, q.y, v, v + floor, 0.15, trim, 10)
            else:
                m.column(q.x, q.y, 0.08, floor - 0.14, 0.21, trim)
    porch_lamp(m, front, -1.65, 2.2, 0.02, GOLD)
    porch_lamp(m, front, 1.65, 2.2, 0.02, GOLD)
    m.bar(front, -1.1, 1.1, 2.68, 2.96, 0, 0.04, TONES[0])
    for n in range(4):
        glyph(m, front, -0.65 + n * 0.44, 2.71, 0.22, GOLD, 0.04)
    for v in (floor, 2 * floor):
        m.bar(front, -2.4, 2.4, v - 0.14, v + 0.08, 0, 1.95, trim)
        rail = [front.at(u, 0, n) for u, n in ((-2.3, 0.05), (-2.3, 1.85), (2.3, 1.85), (2.3, 0.05))]
        m.railing([(p.x, p.y) for p in rail], v + 0.08, "bars", INOX, 1.0)
    laundry(m, front, -1.8, 1.4, 2 * floor + 2.25, 1.15)
    m.bar(front, -2.4, 2.4, top - 0.14, top + 0.1, 0, 1.95, trim)
    m.hip(x, y, w, d, top, 2.4, roof, 0.65, trim)
    m.gable(front.at(0.0, 0, 0).x, -2.8, 3.6, 4.4, top + 0.1, 1.5, roof, tile, "y", 0.3, 0.3, 0.12, trim)
    gutter_eave(m, front, -w / 2 - 0.5, w / 2 + 0.5, top - 0.02, 0.65, trim, drop_u=-w / 2 + 0.15)
    gutter_eave(m, back, -w / 2 - 0.5, w / 2 + 0.5, top - 0.02, 0.65, trim, drop_u=w / 2 - 0.15)
    m.balcony(back, -1.2, floor + 0.12, 3.2, 0.95, "bars", trim, INOX, 0.14)
    patio_deck(m, x - 0.8, y + d / 2 + 0.52, 4.4, 1.0, 0.24, OAK, GREY_STONE)
    ac_stack(m, left, 1.6, floor + 0.15, 2)
    # Landscaped driveway (real car!), walkway, ornate yard wall & illuminated gate pillars.
    driveway(m, 5.5, -3.6, 3.3, 6.8, Finish("paving", 0xB8B2A5), GREY_STONE, 0.06)
    car(m, 5.5, -3.8, z=0.06, small=False)
    walkway(m, -0.8, -7.1, -2.3, 1.7, Finish("paving", 0xC4BDB0), stones=False, z=0.07)
    fence_wall(m, -7.3, -7.1, -2.2, -7.1, 1.65, GREY_BRICK, roof)
    fence_wall(m, 1.2, -7.1, 3.6, -7.1, 1.65, GREY_BRICK, roof)
    fence_wall(m, -7.3, -7.1, -7.3, 7.25, 1.6, GREY_BRICK, roof)
    fence_wall(m, -7.3, 7.25, 7.3, 7.25, 1.5, GREY_BRICK, roof)
    gate_post(m, -2.0, -7.1, 2.35, 0.52, Finish("ceramic", 0xA85842), GOLD, lamp_top=True, mailbox=True)
    gate_post(m, 1.0, -7.1, 2.35, 0.52, Finish("ceramic", 0xA85842), GOLD, lamp_top=True)
    m.railing([(-1.7, -7.1), (0.7, -7.1)], 0.06, "bars", LACQUER, 1.85)
    m.tank(5.9, 5.5, 0.06, 0.55, 1.4, 0.3, INOX)
    tree(m, -5.5, -4.6, 3.6, 1.15)
    tree(m, -5.4, 5.5, 3.4, 1.1)
    pots(m, front, (-3.6, -2.9, 2.9, 3.6), 0.08, 0.4, 0.3)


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
    """A white Huizhou house: stepped horse-head fire walls, dark clay tiles,
    carved brick gatehouse and bamboo garden behind a moon gate."""
    m.yard(0, 0, 15.2, 14.8, Finish("paving", 0xA4A29A), 0.1)
    lime = Finish("plaster.wall", 0xFFFFFF)
    ink = Finish("tiles.roof", 0xFFFFFF)
    x, y, w, d, eaves = -0.6, 1.8, 11.4, 9.2, 6.2
    m.core(x, y, w - 0.8, d - 0.8, 0, eaves, 0.4)
    slot = Window(0.85, 0.85, cols=2, rows=2, frame=WALNUT, sill=ink)
    front, right, back, left = sides(x, y, w, d)
    for f in (front, right, back, left):
        m.bar(f, -f.half, f.half, 0, 0.72, 0, 0.06, GREY_STONE)
    with m.facade(front, 0, eaves, lime) as g:
        g.door(0, 0.3, 1.7, 2.5, WALNUT, leaves=2)
        g.row([-3.8, 3.8], 4.0, slot)
        g.row([-3.8, 3.8], 1.6, slot.but(w=1.05, h=1.05))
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
        porch_lamp(m, front, s * 1.45, 2.25, 0.02, WALNUT)
        m.box(front.at(s * 1.5, 0, 0.7).x, front.at(0, 0, 0.7).y, 0.1, 0.5, 0.5, 0.7, GREY_STONE)
    for f in (right, left, back):
        with m.facade(f, 0, eaves, lime) as g:
            g.row([-2.6, 2.6], 4.1, slot)
            if f is back:
                g.door(0, 0.2, 1.1, 2.25, WALNUT, leaves=2)
                g.row([-3.6, 3.6], 1.5, slot.but(w=1.1, h=1.1))
        for u in (-2.6, 2.6):
            visor(m, f, u, 5.0, 1.15, 0.34, 0.06, ink, brackets=False)
    visor(m, back, 0, 2.55, 1.6, 0.48, 0.07, ink)
    m.gable(x, y - 2.6, w - 0.5, 4.0, eaves, 1.6, ink, lime, over=0.25, verge=0.0, thick=0.18, trim=GREY_BRICK)
    m.gable(x, y + 2.6, w - 0.5, 4.0, eaves, 1.9, ink, lime, over=0.25, verge=0.0, thick=0.18, trim=GREY_BRICK)
    m.face([(x - w / 2, y - 0.75, eaves), (x + w / 2, y - 0.75, eaves), (x + w / 2, y + 0.75, eaves), (x - w / 2, y + 0.75, eaves)], GREY_STONE)
    for s in (-1, 1):
        f = right if s > 0 else left
        for at in (-2.6, 2.6):
            c = at if s > 0 else -at
            for half, high in ((2.45, 0.9), (1.55, 1.75), (0.7, 2.6)):
                m.bar(f, c - half, c + half, eaves - 0.05, eaves + high, -0.36, 0.0, lime, back=True, under=False)
                m.bar(f, c - half - 0.14, c + half + 0.14, eaves + high, eaves + high + 0.16, -0.56, 0.2, ink, back=True)
                m.bar(f, c - half - 0.1, c + half + 0.1, eaves + high + 0.16, eaves + high + 0.3, -0.3, -0.06, ink, back=True)
                for e in (-1, 1):
                    tip = f.at(c + e * (half + 0.1), eaves + high + 0.2, -0.18)
                    m.tube([tip, tip + f.u * e * 0.22 + UP * 0.1, tip + f.u * e * 0.3 + UP * 0.38], 0.06, ink, 5)
        far = f.at(0, 0, -0.18)
        m.far.append(("wall", far.x, far.y, 0.4, d, eaves, eaves + 1.6))
    wall = Frame((6.2, -0.4, 0), 0)
    street = Frame((0, -6.9, 0), 0)
    for a, b in ((-7.3, -2.5), (2.5, 7.3)):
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
        a, b = 5.6 + (k * 37 % 17) * 0.1, 2.4 + (k * 53 % 31) * 0.14
        m.random.random()
        if k % 3 == 0:
            m.plant("bamboo", a, b, 0, 4.0 + k * 0.08, 1.0, 40 * k)
    m.lathe(-5.5, -4.6, [(0.5, 0.1), (0.75, 0.5), (0.66, 0.95), (0.55, 0.92), (0.0, 0.85)], Finish("ceramic", 0x55606A), 12)
    m.blob(-3.8, -5.6, 0.45, 0.6, SHRUB, 0.8)
    m.blob(3.9, -5.4, 0.5, 0.62, SHRUB, 0.8)


def china_new(m):
    """A contemporary New-Chinese (Xin Zhongshi) luxury residence: crisp white
    plaster, dark ashlar stone base, walnut louvers, sweeping slate eaves,
    carport and minimalist bamboo court."""
    wall = Finish("plaster.wall", 0xFFFFFF)
    base = Finish("stone", 0x585B5E)
    wood = Finish("wood", 0x6A442C)
    roof = Finish("slate.roof", 0xFFFFFF)
    bronze = Finish("smooth.accent")
    one, top = 3.25, 6.4
    # L-shaped luxury house wrapping a front-left landscaped courtyard.
    mx, my, mw, md = -0.8, 2.2, 11.2, 6.8
    wx, wy, ww, wd = -4.2, -2.0, 4.4, 3.6
    m.core(mx, my, mw - 0.8, md - 0.8, 0, top)
    m.core(wx, wy, ww - 0.7, wd - 0.6, 0, one)
    front, right, back, left = sides(mx, my, mw, md)
    for i, f in enumerate((front, right, back, left)):
        with m.facade(f, 0, one, base) as g:
            if i == 0:
                g.door(1.2, 0.14, 1.65, 2.55, wood, leaves=2, frame=bronze)
                g.window(3.8, 0.65, Window(2.2, 1.9, cols=2, frame=BLACK, sill=None, inset=0.25))
            elif i == 2:
                g.door(-1.8, 0.2, 3.6, 2.35, BLACK, leaves=3, glazed=True)
                g.window(2.8, 0.85, Window(2.2, 1.65, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-1.5, 1.6], 0.9, Window(1.4, 1.5, cols=2, frame=BLACK, sill=None))
        with m.facade(f, one, top, wall) as g:
            if i == 0:
                g.door(-1.4, one + 0.14, 3.6, 2.3, BLACK, leaves=3, glazed=True)
                g.window(3.2, one + 0.75, Window(2.6, 1.75, cols=2, frame=BLACK, sill=None, inset=0.25))
            elif i == 2:
                g.row([-2.8, 0.6, 3.4], one + 0.8, Window(2.0, 1.55, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-1.5, 1.6], one + 0.85, Window(1.4, 1.4, cols=2, frame=BLACK, sill=None))
        m.bar(f, -f.half, f.half, one - 0.10, one + 0.12, 0, 0.14, bronze)
    # Front-left single-storey garden pavilion wing with rooftop terrace.
    wfront, wright, _, wleft = sides(wx, wy, ww, wd)
    for f, k in ((wfront, 0), (wright, 1), (wleft, 3)):
        with m.facade(f, 0, one, base) as g:
            if k == 0:
                g.window(0, 0.55, Window(2.8, 2.0, cols=3, frame=BLACK, sill=None, inset=0.25))
            elif k == 1:
                g.door(0, 0.14, 2.0, 2.35, BLACK, leaves=2, glazed=True)
    m.flat_roof(rect(wx, wy, ww, wd), one, wall, 0.4, bronze, Finish("wood", 0x9A724B), 0.18)
    m.railing([(wx - ww / 2 + 0.15, wy - wd / 2 + 0.15), (wx + ww / 2 - 0.15, wy - wd / 2 + 0.15), (wx + ww / 2 - 0.15, wy + wd / 2)], one + 0.4, "glass", bronze, 0.95)
    # Sleek New-Chinese low-pitched hip roof with wide walnut soffits & crisp bronze fascia.
    m.hip(mx, my, mw, md, top, 2.1, roof, over=1.05, trim=wood)
    gutter_eave(m, front, -mw / 2 - 0.9, mw / 2 + 0.9, top - 0.02, 1.05, bronze, drop_u=mw / 2 - 0.2)
    gutter_eave(m, back, -mw / 2 - 0.9, mw / 2 + 0.9, top - 0.02, 1.05, bronze, drop_u=-mw / 2 + 0.2)
    # Decorative vertical bronze/wood screen + recessed porch canopy.
    lattice(m, front, 1.6, 2.4, one + 0.2, top - 0.2, wood, 0.18, 0.14, 1, 0.045)
    visor(m, front, 1.2, 2.95, 2.4, 1.15, 0.12, bronze)
    porch_lamp(m, front, 0.15, 2.25, 0.02, bronze)
    porch_lamp(m, front, 2.25, 2.25, 0.02, bronze)
    m.steps(front, 1.2, 2.1, 0.14, 1, 0.4, GREY_STONE)
    # Rear garden deck & utilities.
    patio_deck(m, mx - 1.2, my + md / 2 + 0.62, 5.0, 1.2, 0.26, wood, base)
    ac_stack(m, left, 1.8, 0.08, 2)
    # Right-side sleek carport (real car!), stepping-stone entry, low wall & bamboo court.
    carport(m, 5.4, -3.5, 3.3, 5.6, 2.55, bronze, Finish("seam", 0x3D4248), side="right", small=False)
    walkway(m, 0.4, -7.1, -1.5, 1.4, Finish("stone", 0x9B978E), stones=True, z=0.07)
    fence_wall(m, -7.2, -7.0, -0.8, -7.0, 1.4, wall, roof)
    fence_wall(m, 1.6, -7.0, 3.5, -7.0, 1.4, wall, roof)
    fence_wall(m, -7.2, -7.0, -7.2, 7.1, 1.4, wall, roof)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.35, wall, roof)
    gate_post(m, -0.7, -7.0, 1.7, 0.4, base, bronze, lamp_top=True, mailbox=True)
    gate_post(m, 1.5, -7.0, 1.7, 0.4, base, bronze, lamp_top=True)
    m.plant("bamboo", -6.2, -5.6, 0.05, 3.9, 0.95, 15)
    m.plant("bamboo", -5.2, -5.8, 0.05, 3.5, 0.85, 80)
    tree(m, -5.8, 5.8, 3.7, 1.2)
    tree(m, 5.6, 5.5, 3.4, 1.1)
    for a, b, r in ((-1.6, -5.2, 0.5), (-2.6, -5.8, 0.42), (2.4, -5.8, 0.48)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def china_south(m):
    """A Southern Chinese / Lingnan tiled village house: ochre-cream plaster
    with brick quoins, shaded front columned veranda, louvred shutters, steep
    terracotta clay roof and side parking."""
    wall = Finish("plaster.wall", 0xFFFFFF)
    brick_q = Finish("brick", 0x925540)
    roof = Finish("tiles.roof", 0xFFFFFF)
    shutter = Finish("wood.accent")
    one, top = 3.2, 6.2
    x, y, w, d = -1.2, 1.6, 9.6, 7.6
    m.core(x, y + 0.4, w - 0.8, d - 1.6, 0, one)
    m.core(x, y, w - 0.8, d - 0.8, one, top)
    front, right, back, left = sides(x, y, w, d)
    # Recessed front ground veranda behind brick/stone columns.
    veranda = front.moved(n=-1.3)
    with m.facade(veranda, 0, one, wall) as g:
        g.door(0, 0.32, 1.45, 2.25, WALNUT, leaves=2, fanlight=0.35)
        g.row([-3.0, 3.0], 1.05, Window(1.3, 1.4, cols=2, rows=2, frame=WALNUT, shutters=shutter, sill=STONE))
    m.box(x, y - d / 2 + 0.65, 0, w, 1.4, 0.32, GREY_STONE)
    for u in (-w / 2 + 0.28, -1.6, 1.6, w / 2 - 0.28):
        p = front.at(u, 0, -0.22)
        m.post(p.x, p.y, 0.32, one, 0.28, brick_q)
    m.bar(front, -w / 2, w / 2, one - 0.32, one, -1.35, 0.04, wall, back=True)
    m.steps(front, 0, 2.1, 0.32, 2, 0.32, GREY_STONE)
    porch_lamp(m, veranda, -1.1, 2.2, 0.02, WALNUT)
    porch_lamp(m, veranda, 1.1, 2.2, 0.02, WALNUT)
    # Sides, rear & upper floor with warm shutters and brick corner quoins.
    win = Window(1.25, 1.45, cols=2, rows=2, frame=WALNUT, shutters=shutter, sill=STONE)
    for i, f in enumerate((front, right, back, left)):
        if i:
            with m.facade(f, 0, one, wall) as g:
                if i == 2:
                    g.door(-1.8, 0.28, 1.1, 2.2, WALNUT)
                    g.row([0.6, 3.0], 1.1, win.but(shutters=None))
                else:
                    g.row([-1.5, 1.7], 1.1, win.but(shutters=None))
        with m.facade(f, one, top, wall) as g:
            if i == 0:
                g.row([-3.0, 0.0, 3.0], one + 0.85, win)
            elif i == 2:
                g.row([-2.8, 0.0, 2.8], one + 0.85, win.but(shutters=None))
            else:
                g.row([-1.6, 1.6], one + 0.9, win.but(shutters=None))
        m.bar(f, -f.half, f.half, one - 0.08, one + 0.1, 0, 0.08, brick_q)
    m.quoins(rect(x, y, w, d), 0.32, top - 0.15, brick_q, 0.45, 0.05)
    # Steep Lingnan pitched gable roof with ridge beam & projecting timber eaves.
    m.gable(x, y, w, d, top, 2.75, roof, wall, "x", over=0.82, verge=0.45, thick=0.18, trim=WALNUT)
    peak = top + 2.75 + 0.18
    m.bar(Frame((x, y, 0), 0), -w / 2 - 0.35, w / 2 + 0.35, peak - 0.05, peak + 0.32, -0.14, 0.14, roof, back=True)
    gutter_eave(m, front, -w / 2 - 0.35, w / 2 + 0.35, top - 0.06, 0.8, WALNUT, drop_u=-w / 2 + 0.15)
    gutter_eave(m, back, -w / 2 - 0.35, w / 2 + 0.35, top - 0.06, 0.8, WALNUT, drop_u=w / 2 - 0.15)
    visor(m, back, -1.8, 2.55, 1.5, 0.55, 0.08, roof)
    patio_deck(m, x + 1.2, y + d / 2 + 0.68, 4.0, 1.3, 0.25, OAK, GREY_STONE)
    ac_stack(m, left, 1.5, 0.1, 1)
    # Side gravel parking (compact real car), low brick & breeze-block yard wall & lush garden.
    driveway(m, 5.5, -3.2, 3.0, 6.2, Finish("gravel", 0xB8AE9E), brick_q, 0.06)
    car(m, 5.5, -3.5, z=0.06, small=True)
    walkway(m, -1.2, -7.1, -2.4, 1.35, Finish("paving", 0xB6AA9A), stones=False, z=0.07)
    fence_wall(m, -7.2, -7.0, -2.2, -7.0, 1.3, brick_q, roof)
    fence_wall(m, -0.1, -7.0, 3.6, -7.0, 1.3, brick_q, roof)
    fence_wall(m, -7.2, -7.0, -7.2, 7.1, 1.3, brick_q, roof)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.25, brick_q, roof)
    gate_post(m, -2.1, -7.0, 1.55, 0.38, brick_q, roof, lamp_top=True, mailbox=True)
    gate_post(m, 0.0, -7.0, 1.55, 0.38, brick_q, roof, lamp_top=True)
    tree(m, -5.4, -4.6, 3.8, 1.3)
    tree(m, 5.2, 5.4, 3.5, 1.2)
    pots(m, front, (-3.6, 3.6), 0.32, 0.15, 0.3)
    for a, b, r in ((-4.2, -5.8, 0.5), (1.8, -5.8, 0.55), (-6.3, 1.8, 0.6)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def china_townhouse(m):
    """A contemporary Chinese suburban stone-and-slate villa: recessed garage,
    arched ground windows, steep hipped roof with dormers and rear pergola."""
    wall = Finish("painted.wall", 0xFFFFFF)
    base = Finish("stone", 0xD2C6B0)
    roof = Finish("slate.roof", 0xFFFFFF)
    trim = Finish("smooth", 0xEDE8DC)
    one, top = 3.2, 6.3
    x, y, w, d = 0.0, 1.5, 11.4, 8.2
    m.core(x, y, w - 0.8, d - 0.8, 0, top)
    front, right, back, left = sides(x, y, w, d)
    arched = Window(1.5, 1.8, cols=2, rows=2, arch=0.35, frame=BRONZE, sill=trim, surround=trim)
    win = Window(1.45, 1.55, cols=2, rows=2, frame=BRONZE, sill=trim, head=trim)
    for i, f in enumerate((front, right, back, left)):
        with m.facade(f, 0, one, base) as g:
            if i == 0:
                g.window(-3.6, 0.75, arched)
                g.door(-0.6, 0.24, 1.45, 2.35, WALNUT, leaves=2, fanlight=0.35)
                g.hole(3.1, 0.08, 3.4, 2.45)
            elif i == 2:
                g.door(-2.2, 0.22, 3.0, 2.25, BRONZE, leaves=3, glazed=True)
                g.row([1.8, 4.0], 0.9, win.but(w=1.35))
            else:
                g.row([-1.9, 1.8], 0.95, win.but(w=1.3))
        with m.facade(f, one, top, wall) as g:
            if i == 0:
                g.row([-3.6, 3.1], one + 0.85, win.but(w=1.7))
                g.door(-0.4, one + 0.14, 2.2, 2.2, BRONZE, leaves=2, glazed=True)
            elif i == 2:
                g.row([-3.4, 0.0, 3.4], one + 0.85, win.but(w=1.6))
            else:
                g.row([-1.9, 1.8], one + 0.9, win.but(w=1.3))
        m.bar(f, -f.half, f.half, one - 0.12, one + 0.12, 0, 0.12, trim)
    garage_door(m, front, 3.1, 0.08, 3.4, 2.45, OAK, panels=5, n=-0.24)
    m.steps(front, -0.6, 2.2, 0.24, 2, 0.34, GREY_STONE)
    m.balcony(front, -0.4, one + 0.14, 3.4, 1.25, "bars", trim, BLACK, 0.15)
    for s in (-1, 1):
        p = front.at(-0.4 + s * 1.4, 0, 1.05)
        m.column(p.x, p.y, 0.24, one, 0.16, trim)
    porch_lamp(m, front, -1.6, 2.25, 0.02, BLACK)
    porch_lamp(m, front, 0.4, 2.25, 0.02, BLACK)
    # Steep slate hipped roof with twin dormers, chimney & gutters.
    m.hip(x, y, w, d, top, 2.95, roof, over=0.58, trim=trim)
    for u in (-3.2, 3.0):
        m.dormer(front.moved(u=u, n=-1.1), 0, top + 0.65, Window(1.15, 1.05, cols=2, frame=BRONZE, sill=trim), 1.8, trim, roof, 0.55)
    m.chimney(x - 4.2, y + 1.4, top + 1.3, top + 3.8, base, 0.9, 0.75, 1)
    gutter_eave(m, front, -w / 2 - 0.5, w / 2 + 0.5, top - 0.02, 0.58, DARK, drop_u=-w / 2 + 0.18)
    gutter_eave(m, back, -w / 2 - 0.5, w / 2 + 0.5, top - 0.02, 0.58, DARK, drop_u=w / 2 - 0.18)
    # Rear pergola patio & AC stack.
    patio_deck(m, x - 2.0, y + d / 2 + 0.65, 4.6, 1.25, 0.24, OAK, GREY_STONE)
    m.pergola(x - 2.0, y + d / 2 + 1.05, 0.24, 4.2, 1.8, 2.45, OAK, 6)
    ac_stack(m, right, 2.0, 0.08, 2)
    # Front driveway (real parked car!) + stone path + low wrought-iron & stone yard wall.
    driveway(m, 3.1, -5.0, 3.5, 4.6, Finish("paving", 0xB8B4AC), GREY_STONE, 0.06)
    car(m, 3.1, -5.0, z=0.06, small=False)
    walkway(m, -0.6, -7.1, -2.8, 1.5, Finish("paving", 0xC4BDB1), stones=False, z=0.07)
    fence_wall(m, -7.2, -7.0, -1.8, -7.0, 1.25, base, trim, slats=BLACK, base_h=0.55)
    fence_wall(m, 5.2, -7.0, 7.2, -7.0, 1.25, base, trim, slats=BLACK, base_h=0.55)
    fence_wall(m, -7.2, -7.0, -7.2, 7.2, 1.25, base, trim)
    fence_wall(m, -7.2, 7.2, 7.2, 7.2, 1.25, base, trim)
    gate_post(m, -1.7, -7.0, 1.6, 0.42, base, trim, lamp_top=True, mailbox=True)
    gate_post(m, 0.6, -7.0, 1.6, 0.42, base, trim, lamp_top=True)
    garden_bed(m, -4.4, -5.6, 3.6, 1.1, base)
    tree(m, -5.8, -4.2, 3.5, 1.15)
    tree(m, 5.8, 5.8, 3.4, 1.1)
    for a, b, r in ((-3.0, -6.2, 0.45), (6.3, -1.6, 0.5), (-6.3, 2.2, 0.55)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def china_terrace(m):
    """Modern Chinese Lianpai neo-traditional 3-unit townhouses: crisp white
    plaster over stone plinths, dark pitched slate eaves, timber screens,
    front courtyard walls and real compact parked cars."""
    wide, d, y, count = 5.1, 8.2, 1.4, 3
    one, two = 3.05, 6.1
    wall = Finish("plaster.wall", 0xFFFFFF)
    base = Finish("stone", 0x626568)
    roof = Finish("slate.roof", 0xFFFFFF)
    wood = Finish("wood", 0x6E4830)
    for i in range(count):
        x = (i - 1) * wide
        dy = -0.35 if i == 1 else 0.0
        top = two + (0.45 if i == 1 else 0.0)
        body = rect(x, y + dy, wide - 0.08, d)
        front, right, back, left = edges(body)
        m.core(x, y + dy, wide - 1.0, d - 1.0, 0, top)
        for j, f in enumerate((front, right, back, left)):
            with m.facade(f, 0, one, base) as g:
                if j == 0:
                    g.door(-1.1, 0.14, 1.2, 2.3, wood, frame=BLACK)
                    g.window(1.1, 0.8, Window(1.8, 1.6, cols=2, frame=BLACK, sill=None))
                elif j == 2:
                    g.door(0.0, 0.16, 2.4, 2.15, BLACK, leaves=2, glazed=True)
                elif (j == 3 and i == 0) or (j == 1 and i == 2):
                    g.row([-1.6, 1.8], 1.0, Window(1.1, 1.2, cols=1, frame=BLACK, sill=None))
            with m.facade(f, one, top, wall) as g:
                if j == 0:
                    g.door(0.4, one + 0.14, 2.3, 2.15, BLACK, leaves=2, glazed=True)
                    g.window(-1.4, one + 0.85, Window(1.0, 1.35, cols=1, frame=BLACK, sill=STONE))
                elif j == 2:
                    g.row([-1.25, 1.25], one + 0.85, Window(1.4, 1.35, cols=2, frame=BLACK, sill=STONE))
                elif (j == 3 and i == 0) or (j == 1 and i == 2):
                    g.row([-1.6, 1.8], one + 0.9, Window(1.1, 1.2, cols=1, frame=BLACK, sill=None))
            m.bar(f, -f.half, f.half, one - 0.08, one + 0.08, 0, 0.09, Finish("smooth.accent"))
        visor(m, front, -1.1, 2.75, 1.75, 0.7, 0.08, BLACK)
        porch_lamp(m, front, -0.25, 2.15, 0.02, BLACK)
        m.balcony(front, 0.4, one + 0.14, 2.9, 1.05, "bars", STONE, BLACK, 0.14)
        lattice(m, front, 1.55, 2.2, one + 0.25, top - 0.2, wood, 0.14, 0.13, 1, 0.04)
        patio_deck(m, x, y + dy + d / 2 + 0.65, 3.2, 1.2, 0.22, wood, base)
        ac_stack(m, back, -1.7, 0.1, 1)
        m.gable(x, y + dy, wide - 0.08, d, top, 1.9, roof, wall, "x", over=0.58, verge=0.06, thick=0.16, trim=wood)
        # Party wall parapet rising subtly between units.
        if i < count - 1:
            m.box(x + wide / 2, y + dy, top - 0.2, 0.22, d + 0.5, 2.2, wall, roof)
        if i in (0, 2):
            driveway(m, x + (0.6 if i == 2 else -0.6), -5.0, 2.75, 4.6, Finish("paving", 0xB6B2A8), base, 0.06)
            car(m, x + (0.6 if i == 2 else -0.6), -5.0, z=0.06, small=True)
            walkway(m, x + (-1.3 if i == 2 else 1.3), -7.1, -2.7, 1.0, Finish("paving", 0xC2BEB4), stones=True, z=0.06)
        else:
            walkway(m, x - 0.8, -7.1, -2.9, 1.25, Finish("paving", 0xC2BEB4), stones=False, z=0.06)
            fence_wall(m, x + 0.2, -7.0, x + 2.3, -7.0, 1.35, wall, roof)
            gate_post(m, x - 1.7, -7.0, 1.55, 0.34, base, roof, lamp_top=True, mailbox=True)
            m.plant("bamboo", x + 1.4, -5.6, 0.05, 3.1, 0.8, 30)
    fence_wall(m, -7.5, 7.1, 7.5, 7.1, 1.35, wall, roof)
    for a in (-4.8, 0.0, 4.8):
        m.blob(a, 6.5, 0.45, 0.5, SHRUB, 0.85)
    tree(m, -6.5, 6.2, 3.1, 0.85)
    tree(m, 6.5, 6.2, 3.0, 0.85)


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


DESIGNS = [
    china_house,
    china_villa,
    china_hui,
    china_new,
    china_south,
    china_townhouse,
    china_row,
    china_terrace,
    china_shop,
    china_hall,
    china_spire,
]
STACKS = [china_danwei, china_slab, china_tower, china_highrise]
