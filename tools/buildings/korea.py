"""South Korea: a hanok, red-brick villas, numbered towers, sign-clad blocks."""
from details import *

GIWA = Finish("tiles", 0x434A50)
PINEWOOD = Finish("wood", 0x734B30)
PAPER = Finish("plaster", 0xD2CEC2)
DAZZLE = Finish("metal", 0x33554C)
GREEN_ROOF = Finish("felt", 0x3D6250)
VILLA_BRICK = Finish("brick", 0x8A503E)
GRANITE = Finish("stone", 0xB8B3AA)


def green_roof(m, footprint, z, wall, high=0.95):
    """The green waterproof paint seen on every Korean flat roof, with dark metal coping."""
    m.flat_roof(footprint, z, wall, high, DARK, GREEN_ROOF, 0.18)


def korea_house(m):
    """A traditional Hanok: L-shaped pine timber & plaster halls on a granite
    base, curved giwa tiled roof, daecheong floor, damjang wall and onggi terrace."""
    m.box(-0.6, -2.6, 0, 11.4, 7.6, 0.05, Finish("gravel", 0xC6BC9F))
    roof = Finish("tiles.roof", 0xFFFFFF)
    base, eaves = 0.75, 3.75

    def hall(x, y, w, d, rise, along="x"):
        wide, deep = (w, d) if along == "x" else (d, w)
        m.box(x, y, 0, wide + 1.0, deep + 1.0, base, GRANITE)
        m.core(x, y, wide - 0.8, deep - 0.8, base, eaves, 0.4)
        for f in sides(x, y, wide, deep):
            count = max(2, round(f.half * 2 / 2.1))
            bays = spread(count, f.half)
            m.wall(f, -f.half, f.half, base, eaves, PAPER)
            for j, u in enumerate(bays):
                a = f.half / count - 0.16
                if f.degrees % 360 in (0, 90):
                    m.bar(f, u - a, u + a, base + 0.1, eaves - 0.75, 0, 0.03, Finish("smooth", 0xF6F0DF))
                    lattice(m, f, u - a, u + a, base + 0.1, eaves - 0.75, PINEWOOD, 0.03, 0.19, 5, 0.03)
                    m.bar(f, u - 0.04, u + 0.04, base + 0.1, eaves - 0.75, 0.03, 0.12, PINEWOOD, under=False)
                else:
                    m.bar(f, u - 0.52, u + 0.52, base + 1.05, base + 2.05, 0, 0.03, Finish("smooth", 0xF6F0DF))
                    lattice(m, f, u - 0.52, u + 0.52, base + 1.05, base + 2.05, PINEWOOD, 0.03, 0.18, 3, 0.03)
            for u in [bays[0] - f.half / count] + [b + f.half / count for b in bays]:
                u = max(-f.half + 0.11, min(f.half - 0.11, u))
                m.bar(f, u - 0.12, u + 0.12, base, eaves, 0, 0.12, PINEWOOD)
            for v in (base + 0.05, eaves - 0.62, eaves - 0.2):
                m.bar(f, -f.half, f.half, v - 0.09, v + 0.09, 0, 0.1, PINEWOOD, ends=False)
        swept_roof(m, x, y, w, d, eaves, rise, roof, PINEWOOD, 1.12, 0.48, 0.42, along, ridge=Finish("smooth", 0x5B6268), gable=Finish("brick", 0x8A7E72))

    hall(0.9, 3.8, 10.2, 4.4, 2.55)
    hall(-4.5, -1.0, 6.0, 3.8, 2.1, "y")
    m.box(2.2, 1.25, base - 0.05, 5.2, 0.85, 0.12, PINEWOOD)
    m.steps(Frame((2.2, 0.82, 0), 0), 0, 1.6, 0.6, 2, 0.35, GRANITE)
    walkway(m, 3.2, -7.0, 0.4, 1.4, GRANITE, stones=True, z=0.07)
    # Rubble-and-plaster damjang garden wall with giwa tiled cap & roofed gate.
    street = Frame((0, -6.7, 0), 0)
    for a, b in ((-7.3, 1.7), (4.7, 7.1)):
        m.bar(street, a, b, 0, 0.72, -0.45, 0, RUBBLE, back=True)
        m.bar(street, a, b, 0.72, 1.55, -0.4, -0.05, PAPER, back=True)
        for s in (-1, 1):
            e = 0.2 if s < 0 else -0.65
            q = [street.at(a, 1.55, e), street.at(b, 1.55, e), street.at(b, 1.9, -0.22), street.at(a, 1.9, -0.22)]
            m.face(q if s < 0 else q[::-1], roof)
        m.tube([street.at(a, 1.93, -0.22), street.at(b, 1.93, -0.22)], 0.09, roof, 5)
    side = Frame((7.1, 0, 0), 90)
    m.bar(side, -6.2, 5.8, 0, 0.72, -0.4, 0, RUBBLE, back=True)
    m.bar(side, -6.2, 5.8, 0.72, 1.5, -0.35, -0.05, PAPER, back=True)
    m.bar(side, -6.2, 5.8, 1.5, 1.7, -0.5, 0.1, roof, back=True)
    for s in (-1, 1):
        m.box(3.2 + s * 1.2, -6.9, 0, 0.3, 0.8, 2.75, PINEWOOD)
    gate = Frame((3.2, -6.95, 0), 0)
    m.bar(gate, -1.05, 1.05, 0.15, 2.4, -0.05, 0.02, PINEWOOD, back=True)
    m.bar(gate, -0.02, 0.02, 0.15, 2.4, 0.02, 0.05, BLACK)
    porch_lamp(m, gate, -1.25, 2.05, 0.04, PINEWOOD)
    porch_lamp(m, gate, 1.25, 2.05, 0.04, PINEWOOD)
    swept_roof(m, 3.2, -6.55, 3.0, 0.9, 2.75, 0.75, roof, PINEWOOD, 0.45, 0.2, 0.3, gable=PINEWOOD)
    # Onggi sauce jars on stone terrace.
    m.box(5.6, -1.4, 0, 2.2, 2.6, 0.3, GRANITE)
    for a in range(3):
        for b in range(3):
            r = 0.28 + 0.07 * ((a + b) % 2)
            m.lathe(4.95 + a * 0.68, -2.2 + b * 0.8, [(r * 0.6, 0.3), (r, 0.3 + r * 1.1), (r * 0.7, 0.3 + r * 2.1), (r * 0.85, 0.3 + r * 2.2), (r * 0.2, 0.3 + r * 2.6), (0, 0.3 + r * 2.7)], Finish("ceramic", 0x5B3424), 12)
    garden_pine(m, 0.4, -3.9, 3.7)
    tree(m, -5.8, 5.4, 3.6, 1.15)
    for a, b, r in ((-6.3, -5.8, 0.5), (-2.0, -5.6, 0.45), (6.1, 1.6, 0.6)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.8)


def korea_row(m):
    """Red-brick Korean Dasedae villas with outside stairs, green roofs,
    rooftop rooms, real compact parked car and detailed rear walls."""
    d, y, ground, floor = 9.8, 1.2, 2.9, 2.85
    m.yard(0, -0.3, 15.6, 14.4, Finish("paving", 0xB3AEA3), 0.08)
    plots = [
        (-4.0, 7.2, 3, Finish("brick.wall", 0xFFFFFF), Finish("smooth", 0x2F6FB5)),
        (3.9, 7.0, 3, Finish("brick", 0xB98A5E), Finish("smooth", 0xE2B52F)),
    ]
    for i, (x, w, floors, wall, tank) in enumerate(plots):
        top = ground + (floors - 1) * floor
        body = rect(x, y, w, d)
        front, right, back, left = edges(body)
        m.core(x, y + 0.4, w - 0.8, d - 1.8, 0, top, 0.35)
        with m.facade(front, 0, ground, GRANITE) as g:
            if i == 0:
                g.window(-1.7, 0.8, Window(2.2, 1.4, cols=3, frame=INOX, sill=None))
                g.door(1.9, 0.08, 1.1, 2.15, Finish("smooth.accent"))
            else:
                g.hole(-1.2, 0.08, 3.6, 2.4)
                g.door(2.3, 0.08, 1.1, 2.15, Finish("smooth", 0x7A2F2B))
        if i == 1:
            garage_door(m, front, -1.2, 0.08, 3.6, 2.4, SHUTTER, panels=6, n=-0.16)
        else:
            grille(m, front, -1.7, 0.75, 2.3, 1.5, INOX, 0.03)
        porch_lamp(m, front, 1.2 if i == 0 else 1.55, 2.05, 0.02, BLACK)
        for k in range(1, floors):
            v = ground + (k - 1) * floor
            with m.facade(front, v, v + floor, wall) as g:
                g.window(-1.4, v + 0.85, Window(2.9, 1.45, cols=4, frame=STONE, sill=STONE, head=GRANITE))
                g.window(2.0, v + 1.0, Window(1.2, 1.2, cols=2, frame=STONE, sill=STONE, head=GRANITE))
            m.bar(front, -w / 2, w / 2, v - 0.1, v + 0.16, 0, 0.12, GRANITE)
            if (k + i) % 2:
                m.balcony(front, -1.4, v + 0.7, 3.3, 0.55, "bars", GRANITE, STONE, 0.12)
                pots(m, front, (-2.6, -1.9, -0.4), v + 0.7, 0.3, 0.2)
            else:
                grille(m, front, -1.4, v + 0.8, 3.0, 1.55, STONE, 0.02, 0.18)
            unit(m, front, 2.0, v + 0.2)
        for f in (right, left, back):
            with m.facade(f, 0, ground, GRANITE) as g:
                if f is back:
                    g.door(-1.4, 0.08, 1.05, 2.1, DARK)
                    g.window(1.2, 0.9, Window(1.8, 1.25, cols=2, frame=INOX, sill=None))
            floors_of(m, f, ground, floors - 1, floor, wall, spread(3 if f is not back else 2, f.half, 0.6), Window(1.3, 1.25, cols=2, frame=STONE, sill=STONE))
            for u in (-1.6, 0.4):
                m.tube([f.at(u, 0.4, 0.07), f.at(u, top, 0.07)], 0.04, tank if u > 0 else STONE, 5)
        m.balcony(back, 1.0, ground + 0.12, 2.6, 0.75, "bars", GRANITE, STONE, 0.12)
        ac_stack(m, back, -2.4, ground + 0.15, 2)
        green_roof(m, body, top, wall)
        z = top + 0.15
        hut = rect(x - 1.2 if i == 0 else x + 1.1, y + 2.2, 3.8, 3.8)
        for f in edges(hut):
            with m.facade(f, z, z + 2.4, PAPER if i == 0 else wall) as g:
                if f.degrees % 360 == 0:
                    g.door(-0.9, z + 0.02, 0.9, 1.95, Finish("smooth", 0x2F5B7A))
                    g.window(0.7, z + 0.85, Window(1.2, 1.0, cols=2, frame=INOX))
        m.slab(offset(hut, 0.25), z + 2.4, z + 2.55, STONE, GREEN_ROOF, STONE)
        tx = x + 2.2 if i == 0 else x - 2.4
        m.box(tx, y + 3.2, z, 1.7, 1.7, 0.7, GRANITE)
        m.lathe(tx, y + 3.2, [(0.72, z + 0.7), (0.85, z + 1.9), (0.8, z + 2.0), (0.3, z + 2.15), (0, z + 2.2)], tank, 14)
        laundry(m, front, -2.6, 1.2, z + 1.8, -1.6)
        for u in (-2.6, 1.2):
            p = front.at(u, 0, -1.58)
            m.post(p.x, p.y, z, z + 1.85, 0.05, INOX)
        m.box(front.at(1.6, 0, -2.0).x, front.at(1.6, 0, -2.0).y, z, 1.7, 1.5, 0.38, Finish("wood", 0xC79A5F))
        for n in range(3):
            p = front.at(-2.9 + n * 0.55, 0, -0.6)
            m.lathe(p.x, p.y, [(0.14, z), (0.24, z + 0.25), (0.16, z + 0.48), (0, z + 0.55)], Finish("ceramic", 0x5B3424), 10)
        aerial(m, x + 2.9 if i == 0 else x - 2.9, y - 1.0, z)
    lane = Frame((-0.4, y - d / 2 + 0.05, 0), 0)
    for k in range(9):
        m.bar(lane, -0.0, 0.72, 0, 0.33 * (k + 1), -0.32 * (k + 1), -0.32 * k, GRANITE, back=True)
    for a, b in ((-7.5, -3.2), (-1.0, 0.2), (7.0, 7.5)):
        m.bar(Frame((0, -6.3, 0), 0), a, b, 0, 1.4, -0.14, 0, VILLA_BRICK, back=True)
        m.bar(Frame((0, -6.3, 0), 0), a - 0.03, b + 0.03, 1.4, 1.5, -0.2, 0.06, GRANITE, back=True)
    m.railing([(-3.1, -6.25), (-1.1, -6.25)], 0.05, "bars", Finish("smooth", 0x2F5B7A), 1.7)
    car(m, 4.4, -5.4, z=0.08, small=True)
    tree(m, -5.9, -5.2, 3.0, 0.95)


def korea_shop(m):
    """A corner diner: loud signs, plastic tables and a green roof."""
    w, d, y, one, two = 11.6, 9.0, 1.8, 3.5, 6.6
    m.yard(0, 0, 14.6, 14.8, Finish("paving", 0xB0ABA0), 0.08)
    body = rect(-0.4, y, w, d)
    m.core(-0.4, y, w - 0.9, d - 0.9, 0, two)
    front, right, back, left = edges(body)
    with m.facade(front, 0, one, Finish("ceramic", 0xD9D2C2)) as g:
        g.shopfront(-2.9, 0.1, 5.0, 2.5, STONE, 5, door=2)
        g.shopfront(2.9, 0.1, 4.8, 2.5, Finish("metal", 0x35587E), 4, door=3)
    sign(m, front, -2.9, 2.7, 5.5, 1.15, TONES[0], TONES[1], 0.35)
    sign(m, front, 2.9, 2.7, 5.4, 1.15, TONES[2], STONE, 0.35)
    for i, f in enumerate(edges(body)):
        if i:
            with m.facade(f, 0, one, Finish("ceramic", 0xD9D2C2)) as g:
                if i == 1:
                    g.shopfront(-2.2, 0.1, 3.6, 2.5, STONE, 3)
                else:
                    g.row(spread(2, f.half, 0.8), 1.2, Window(1.0, 1.0, cols=2, frame=INOX))
        with m.facade(f, one, two, VILLA_BRICK) as g:
            g.row(spread(4 if i % 2 == 0 else 3, f.half, 0.4), one + 1.05, Window(1.6, 1.35, cols=3, frame=STONE, sill=STONE))
        m.bar(f, -f.half, f.half, two - 0.25, two, 0, 0.1, GRANITE)
    sign(m, right, -2.2, 2.7, 4.0, 1.0, TONES[0], TONES[1], 0.3)
    for k, u in enumerate((-1.45, 1.45)):
        # Lettering across the panes above.
        for n in range(3):
            glyph(m, front, u - 0.5 + n * 0.5, one + 1.45, 0.42, TONES[k * 2], 0.0)
    blade(m, front, -5.5, 3.0, 3.6, TONES[1], 1.2, RED, 0.22)
    blade(m, front, 5.5, 3.0, 3.6, TONES[3], 1.2, STONE, 0.22)
    green_roof(m, body, two, VILLA_BRICK)
    z = two + 0.15
    m.penthouse(2.6, y + 2.0, z, 3.4, 3.4, 2.4, VILLA_BRICK)
    m.lathe(-3.6, y + 2.4, [(0.75, z + 0.5), (0.9, z + 1.7), (0.3, z + 1.95), (0, z + 2.0)], Finish("metal", 0xAA9458), 14)
    m.box(-3.6, y + 2.4, z, 1.8, 1.8, 0.5, GRANITE)
    laundry(m, front, -4.6, -0.4, z + 1.8, -2.0)
    for u in (-4.6, -0.4):
        p = front.at(u, 0, -1.98)
        m.post(p.x, p.y, z, z + 1.85, 0.05, INOX)
    for k, x in enumerate((-4.6, -1.6, 2.2)):
        table(m, x, -5.2, 0.08, TONES[2] if k % 2 else TONES[0])
        if k != 1:
            parasol(m, x, -5.2, TONES[3] if k else TONES[0], 1.25, 0.08)
    for k in range(3):
        m.box(5.2, -3.6 + 0.0, 0.08 + k * 0.32, 0.8, 0.55, 0.3, TONES[3] if k % 2 else TONES[4])
    unit(m, right, 3.6, 3.7)


def korea_hall(m):
    """A sangga: classes, clinics and karaoke, each floor with its sign."""
    m.cladding = "panel"
    w, d, y, floor, floors = 14.6, 11.6, 0.8, 3.45, 6
    top = floors * floor + 0.5
    body = rect(0, y, w, d)
    front, right, back, left = edges(body)
    clad, frame = Finish("panel", 0xB8BCBA), Finish("metal", 0x4B555B)
    m.yard(0, 0, 15.8, 15.2, Finish("paving", 0xB0ABA0), 0.1)
    m.core(0, y, w - 0.9, d - 0.9, 0, top)
    with m.facade(front, 0, floor + 0.5, GRANITE) as g:
        for u, tone in ((-4.9, STONE), (-0.9, BLACK), (5.2, Finish("metal", 0x32694B))):
            g.shopfront(u, 0.12, 3.5, 2.6, tone, 3, door=1)
        g.door(2.3, 0.12, 1.7, 2.5, INOX, leaves=2, glazed=True)
    for f in (right, back, left):
        with m.facade(f, 0, floor + 0.5, GRANITE) as g:
            if f is right:
                g.shopfront(-3.2, 0.12, 4.4, 2.6, STONE, 4)
            else:
                g.row(spread(3, f.half, 1.0), 1.3, Window(1.3, 1.2, cols=2, frame=frame, sill=None))
    sets = [TONES[k] for k in (0, 2, 3, 1, 7, 4, 5)]
    for j, u in enumerate((-4.9, -0.9, 5.2)):
        sign(m, front, u, 2.8, 3.9 if j < 2 else 3.7, 0.95, sets[j * 2], None if j != 1 else TONES[1], 0.32)
    for k in range(1, floors):
        v = 0.5 + k * floor
        for i, f in enumerate(edges(body)):
            if i in (0, 1):
                h = f.half
                m.wall(f, -h, h, v, v + 1.2, clad)
                m.glazing(f, -h + 0.25, (1.25 if i == 0 else h - 0.25), v + 1.2, v + floor, -0.1, 7 if i == 0 else 8, 1, frame, 0.07, 0.07, 3)
                for u in ((-h, -h + 0.25), (h - 0.25, h)):
                    m.wall(f, *u, v + 1.2, v + floor, clad)
                if i == 0:
                    m.wall(f, 3.5, h - 0.25, v + 1.2, v + floor, clad)
            else:
                with m.facade(f, v, v + floor, clad) as g:
                    g.row(spread(5, f.half, 0.5), v + 1.1, Window(1.5, 1.5, cols=2, frame=frame, sill=None))
        # Two signs share the band under the windows.
        a, b = sets[(k * 2) % 7], sets[(k * 2 + 3) % 7]
        sign(m, front, -5.0, v + 0.14, 4.2, 0.95, a, STONE if a is not TONES[1] else RED, 0.18)
        sign(m, front, -0.75, v + 0.14, 3.9, 0.95, b, STONE if b is not TONES[1] else RED, 0.18)
        sign(m, right, -3.2 + (k % 2) * 1.5, v + 0.14, 4.4, 0.95, sets[(k * 3 + 1) % 7], STONE if (k * 3 + 1) % 7 != 3 else RED, 0.18)
        for n in range(4):
            glyph(m, front, -5.9 + n * 0.95 + (k % 2) * 2.4, v + 1.75, 0.68, sets[(k + 2) % 7], -0.03)
    # A glass stair tower, and a stack of signs beside it.
    m.glazing(front.moved(n=0.35), 1.25, 3.5, floor + 0.5, top + 1.6, 0, 3, 11, frame, 0.07, 0.07, 1)
    for u, turn in ((1.25, -90), (3.5, 90)):
        q = front.at(u, 0, 0.18)
        m.wall(Frame((q.x, q.y, 0), turn), -0.18, 0.18, floor + 0.5, top + 1.6, frame)
    for k in range(6):
        v = 4.6 + k * 2.75
        m.bar(front, 5.05, 7.0, v, v + 2.5, 0, 0.3, sets[(k * 2 + 1) % 7])
        for n in range(2):
            glyph(m, front, 6.03, v + 0.25 + n * 1.05, 0.9, STONE if (k * 2 + 1) % 7 != 3 else RED, 0.3)
    green_roof(m, body, top, clad, 1.1)
    z = top + 0.15
    m.penthouse(2.4, y + 2.4, z, 4.0, 4.4, 2.8, clad)
    for k in range(4):
        m.cooler(-5.4 + k * 1.6, y + 2.4, z, 1.2, 1.0, 1.5)
    front_board = front.moved(u=-3.4, n=-0.6)
    for u in (-3.2, 0, 3.2):
        m.bar(front_board, u - 0.06, u + 0.06, z, z + 3.6, -0.12, 0, STEEL, back=True)
    sign(m, front_board, 0, z + 1.2, 7.4, 2.2, TONES[0], TONES[1], 0.2)
    for x in (-6.6, -2.8, 6.6):
        m.planter(x, -6.6, 0.1, 1.5, 0.7, 0.45, GRANITE)


def korea_brick(m):
    """A 1980s-90s Korean brick house: elevated granite plinth, brick.wall
    stepped massing, green waterproof roof, upper terrace, persimmon tree and
    real parked car."""
    brick_w = Finish("brick.wall", 0xFFFFFF)
    x, y, base, floor = -0.3, 2.0, 0.78, 3.0
    low, up = rect(x, y, 10.6, 8.2), rect(x + 1.4, y + 0.7, 7.6, 6.6)
    m.core(x, y, 9.8, 7.4, 0, base + floor)
    m.core(x + 1.4, y + 0.7, 6.8, 5.8, base + floor, base + 2 * floor)
    frame = Finish("wood", 0x6B4630)
    for i, f in enumerate(edges(low)):
        m.wall(f, -f.half, f.half, 0, base, GRANITE)
        with m.facade(f, base, base + floor, brick_w) as g:
            if i == 0:
                g.window(-2.7, base + 0.5, Window(3.4, 1.95, cols=4, frame=frame, sill=GRANITE, head=GRANITE))
                g.door(1.1, base + 0.02, 1.45, 2.3, frame, leaves=2)
                g.window(3.7, base + 0.9, Window(1.45, 1.4, cols=2, frame=frame, sill=GRANITE, head=GRANITE))
            elif i == 2:
                g.door(-1.8, base + 0.04, 2.4, 2.15, frame, leaves=2, glazed=True)
                g.window(2.4, base + 0.9, Window(1.9, 1.35, cols=2, frame=frame, sill=GRANITE))
            else:
                g.row(spread(2, f.half, 0.8), base + 0.95, Window(1.3, 1.25, cols=2, frame=frame, sill=GRANITE))
    for i, f in enumerate(edges(up)):
        with m.facade(f, base + floor, base + 2 * floor, brick_w) as g:
            if i == 0:
                g.window(-1.6, base + floor + 0.6, Window(2.5, 1.7, cols=3, frame=frame, sill=GRANITE, head=GRANITE))
                g.door(2.1, base + floor + 0.16, 1.1, 2.1, frame, glazed=True)
            else:
                g.row(spread(2, f.half, 0.8), base + floor + 0.95, Window(1.25, 1.2, cols=2, frame=frame, sill=GRANITE))
    z = base + floor
    m.slab(offset(low, 0.65), z - 0.12, z + 0.14, STONE, GREEN_ROOF, STONE)
    rail = offset(low, 0.45)
    path = [rail[3], rail[0], rail[1], rail[2]]
    for a, b in zip(path, path[1:]):
        a, b = Vector(a), Vector(b)
        way, middle = b - a, (a + b) / 2
        f = Frame((middle.x, middle.y, 0), math.degrees(math.atan2(way.y, way.x)), way.length / 2)
        m.bar(f, -f.half, f.half, z + 0.85, z + 0.97, -0.09, 0.09, STONE, back=True)
        count = max(2, round(f.half * 2 / 0.45))
        for k in range(count + 1):
            p = f.at(-f.half + 2 * f.half * k / count, 0, 0)
            m.lathe(p.x, p.y, [(0.05, z + 0.14), (0.1, z + 0.35), (0.05, z + 0.6), (0.08, z + 0.85)], STONE, 6)
    top = base + 2 * floor
    m.slab(offset(up, 0.72), top - 0.1, top + 0.2, STONE, GREEN_ROOF, STONE)
    m.ring(offset(up, 0.72), [(0, top + 0.2), (0, top + 0.5), (-0.15, top + 0.5), (-0.15, top + 0.2)], STONE)
    m.lathe(x + 3.1, y + 2.3, [(0.68, top + 0.6), (0.8, top + 1.65), (0.28, top + 1.9), (0, top + 1.95)], TONES[2], 14)
    m.box(x + 3.1, y + 2.3, top + 0.2, 1.6, 1.6, 0.4, GRANITE)
    aerial(m, x + 0.2, y + 2.5, top + 0.2)
    front, right, back, left = edges(low)
    for u in (-0.05, 2.25):
        p = front.at(u, 0, 1.35)
        m.column(p.x, p.y, base - 0.1, z - 0.12, 0.16, STONE)
    m.bar(front, -0.4, 2.5, 0, base - 0.08, 0, 1.65, GRANITE)
    m.steps(front.moved(n=1.65), 1.05, 2.0, base - 0.08, 4, 0.32, GRANITE)
    porch_lamp(m, front, 0.05, base + 2.05, 0.02, BLACK)
    patio_deck(m, x - 1.4, y + 4.58, 4.2, 0.95, 0.45, PINEWOOD, GRANITE)
    ac_stack(m, left, 1.5, 0.1, 2)
    # Onggi jars on the sunny terrace.
    for n in range(4):
        p = front.at(-4.2 + n * 0.62, 0, 0.0)
        r = 0.26 + 0.05 * (n % 2)
        m.lathe(p.x, p.y + 0.35, [(r * 0.6, z + 0.14), (r, z + 0.14 + r), (r * 0.7, z + 0.14 + r * 2), (r * 0.2, z + 0.14 + r * 2.5), (0, z + 0.14 + r * 2.6)], Finish("ceramic", 0x5B3424), 10)
    # Brick yard wall, granite gatehouse, bordered driveway (real car!) & persimmon tree.
    driveway(m, 5.2, -4.3, 3.2, 5.4, Finish("paving", 0xB8B4A9), GRANITE, 0.06)
    car(m, 5.2, -4.4, z=0.06, small=True)
    walkway(m, 0.8, -6.9, -3.7, 1.45, GRANITE, stones=False, z=0.07)
    fence_wall(m, -7.2, -6.9, -0.3, -6.9, 1.65, brick_w, GRANITE)
    fence_wall(m, 2.2, -6.9, 3.4, -6.9, 1.65, brick_w, GRANITE)
    fence_wall(m, -7.2, -6.9, -7.2, 7.3, 1.55, brick_w, GRANITE)
    fence_wall(m, -7.2, 7.3, 7.2, 7.3, 1.5, brick_w, GRANITE)
    gate_post(m, -0.1, -6.9, 2.35, 0.48, GRANITE, Finish("tiles.roof"), lamp_top=True, mailbox=True)
    gate_post(m, 2.0, -6.9, 2.35, 0.48, GRANITE, Finish("tiles.roof"), lamp_top=True)
    m.railing([(0.16, -6.9), (1.74, -6.9)], 0.06, "bars", Finish("smooth.accent"), 1.9)
    tree(m, -5.2, -4.4, 3.5, 1.15)
    tree(m, -5.6, 5.6, 3.3, 1.05)
    for a, b, r in ((-2.4, -5.5, 0.5), (-1.1, -5.7, 0.42), (6.0, 5.6, 0.55)):
        m.blob(a, b, r * 0.8, r, SHRUB, 0.95, 1)


def korea_spire(m):
    """A tapering glass tower, split by a seam of light, with a media wall."""
    m.cladding = "panel"
    y, base, floor, floors = 0.4, 5.2, 3.3, 14
    white, dark = Finish("smooth", 0xE8ECED), Finish("smooth", 0x55666F)
    m.yard(0, 0, 15.4, 15.2, Finish("paving", 0xB9B6AE), 0.1)
    top = base + floors * floor

    def plan(k, out=0.0):
        s = 1 - 0.44 * (max(k, 0) / floors) ** 1.7
        return rounded(0, y, 13.4 * s + 2 * out, 12.4 * s + 2 * out, 3.3 * s + out, 4)

    for k in range(-1, floors):
        v, h = (0.1, base - 0.1) if k < 0 else (base + k * floor, floor)
        wide = max(p[0] for p in plan(k))
        if k < 0 or k % 3 == 0:
            rise = base if k < 0 else min(3, floors - k) * floor
            inner = max(p[0] for p in plan(min(k + 3, floors) if k >= 0 else 0))
            m.core(0, y, 2 * inner - 1.6, 1.85 * inner - 1.6, 0 if k < 0 else v, (0 if k < 0 else v) + rise, 0.5)
        for f in edges(plan(k)):
            m.glazing(f, -f.half, f.half, v + 0.05, v + h - 0.35, 0, max(1, round(f.half * 2 / 1.5)), 1 if h < 4 else 2, dark, 0.06, 0.05, rooms=max(1, round(f.half * 2 / 3.4)))
        m.ring(plan(k), [(-0.9, v + h - 0.35), (0.14, v + h - 0.35), (0.14, v + h + 0.08), (-0.9, v + h + 0.08)], white)
        # The seam runs up the front and the back.
        for f in edges(plan(k)):
            if f.degrees % 180 == 0 and f.half > 1:
                m.bar(f, -0.42, 0.42, v, v + h + 0.1, 0, 0.3, Finish("smooth", 0xF3D27A) if k >= 0 else white, under=k <= 0)
                for u in (-0.55, 0.55):
                    m.bar(f, u - 0.1, u + 0.1, v, v + h + 0.1, 0, 0.42, white, under=k <= 0)
    m.face([(a, b, top + 0.1) for a, b in plan(floors, -0.1)], DECK)
    # Two curved blades close over the roof and leave the seam open.
    clad = white._replace(material="panel")
    crown = plan(floors)
    reach = max(p[0] for p in crown)
    for (a, b), (c, d) in zip(crown, crown[1:] + crown[:1]):
        high = [5.2 * (abs(x) / reach) ** 0.8 for x in (a, c)]
        p, q = Vector((a, b, top)), Vector((c, d, top))
        r, s = q + UP * max(high[1], 0.6), p + UP * max(high[0], 0.6)
        m.face([p, q, r, s], clad)
        inward = lambda t: Vector((t.x * 0.95, y + (t.y - y) * 0.95, t.z))
        m.face([inward(q), inward(p), inward(s), inward(r)], clad)
        m.face([s, r, inward(r), inward(s)], white)
    m.far.append(("wall", 0, y, 2 * reach - 0.6, 1.8 * reach - 0.6, top, top + 3.0))
    m.cooler(-1.2, y, top + 0.1)
    m.cooler(1.2, y, top + 0.1)
    # The media wall: a picture made of coloured panels.
    front = Frame((0, y - 6.2, 0), 0)
    for s in (-1, 1):
        a, b = sorted((s * 0.85, s * 3.2))
        m.bar(front, a, b, base + 0.6, base + 11.4, 0.1, 0.4, BLACK, back=True)
        for i in range(5):
            for j in range(22):
                wave = math.sin((i * s + j) * 0.55) + math.sin(j * 0.31 + i * 0.4)
                tone = TONES[7] if wave > 0.8 else TONES[5] if wave > 0 else TONES[2] if wave > -0.9 else TONES[3]
                m.bar(front, a + 0.08 + i * 0.45, a + 0.47 + i * 0.45, base + 0.7 + j * 0.48, base + 1.12 + j * 0.48, 0.4, 0.43, tone, ends=False, under=False)
    m.bar(front, -3.4, 3.4, 3.5, 3.75, 0, 1.2, white)
    for x in (-5.6, 5.6):
        tree(m, x, -6.2, 3.0, 0.85)
    for x in (-3.4, 3.4):
        m.planter(x, -6.9, 0.1, 2.2, 0.7, 0.45, OLD)


def korea_modern(m):
    """A contemporary Korean detached house (Pangyo style): crisp gabled plaster
    volume resting over a dark brick base, slatted garage door, rooftop terrace,
    real driveway car and pine."""
    white, brick, seam = Finish("plaster.wall", 0xFFFFFF), Finish("brick", 0x524844), Finish("seam.roof", 0xFFFFFF)
    x, y, w, d, low = 0.2, 1.9, 12.6, 8.2, 3.2
    m.core(x, y, w - 0.8, d - 0.8, 0, low, 0.4)
    wide = Window(3.4, 2.4, cols=3, frame=BLACK, sill=None, inset=0.3)
    front, right, back, left = sides(x, y, w, d)
    for i, f in enumerate((front, right, back, left)):
        with m.facade(f, 0, low, brick) as g:
            if i == 0:
                g.window(-3.4, 0.35, wide)
                g.door(-0.1, 0.12, 1.3, 2.45, PINEWOOD, frame=BLACK)
                g.hole(3.8, 0.1, 4.2, 2.55)
            elif i == 2:
                g.door(-2.4, 0.18, 3.2, 2.3, BLACK, leaves=3, glazed=True)
                g.row([2.0, 4.4], 0.95, Window(1.6, 1.35, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-1.6, 1.6], 1.0, Window(1.25, 1.4, cols=1, frame=BLACK, sill=None))
    garage_door(m, front, 3.8, 0.1, 4.2, 2.55, PINEWOOD, panels=6, n=-0.32)
    porch_lamp(m, front, -1.0, 2.2, 0.02, BLACK)
    m.slab(rect(x, y, w + 0.3, d + 0.3), low, low + 0.25, STONE, Finish("wood", 0x9A7A58), STONE)
    ux, uy, uw, ud, high = -2.4, 1.2, 7.2, 9.0, 6.3
    m.core(ux, uy, uw - 0.8, ud - 0.8, low + 0.25, high, 0.4)
    m.slab(rect(ux, uy, uw, ud), low + 0.2, low + 0.3, white, None, PINEWOOD)
    for i, f in enumerate(sides(ux, uy, uw, ud)):
        with m.facade(f, low + 0.25, high, white) as g:
            if i == 0:
                g.window(-0.8, 3.8, Window(3.6, 2.15, cols=2, frame=BLACK, sill=None, inset=0.4))
                g.window(2.4, 3.8, Window(0.85, 2.15, cols=1, frame=BLACK, sill=None, inset=0.4))
            elif i == 1:
                g.door(-1.0, 3.5, 3.0, 2.3, BLACK, leaves=2, glazed=True)
                g.window(2.6, 4.2, Window(1.1, 1.3, cols=1, frame=BLACK, sill=None))
            else:
                g.row(spread(2, f.half, 0.8), 4.2, Window(1.3, 1.25, cols=1, frame=BLACK, sill=None))
    m.gable(ux, uy, ud, uw, high, 2.45, seam, white, "y", 0.14, 0.14, 0.2, BLACK)
    gable = sides(ux, uy, uw, ud)[0]
    lattice(m, gable, -0.9, 0.9, high + 0.15, high + 1.35, PINEWOOD, 0.02, 0.15, 1, 0.07)
    rail = [(ux + uw / 2 + 0.1, y - d / 2 + 0.05), (x + w / 2, y - d / 2 + 0.05), (x + w / 2, y + d / 2)]
    m.railing(rail, low + 0.25, "glass", INOX, 1.05)
    table(m, 4.1, 0.6, low + 0.25, WHITE)
    parasol(m, 4.1, 0.6, STONE, 1.25, low + 0.25)
    m.planter(5.7, 4.3, low + 0.25, 0.8, 2.9, 0.5, BLACK)
    patio_deck(m, x - 2.2, y + d / 2 + 0.50, 4.6, 0.98, 0.26, PINEWOOD, GRANITE)
    ac_stack(m, left, 1.8, 0.08, 2)
    # Bordered driveway with real parked car, stone entry walkway & rubble wall.
    driveway(m, 4.0, -4.8, 4.2, 5.2, Finish("paving", 0xB5B1A6), GRANITE, 0.06)
    car(m, 4.0, -4.8, z=0.06, small=False)
    walkway(m, 0.1, -7.1, -2.5, 1.6, GRANITE, stones=True, z=0.08)
    fence_wall(m, -7.2, -7.0, -1.4, -7.0, 1.15, RUBBLE, GRANITE)
    fence_wall(m, -7.2, -7.0, -7.2, 7.3, 1.2, RUBBLE, GRANITE)
    fence_wall(m, -7.2, 7.3, 7.2, 7.3, 1.2, RUBBLE, GRANITE)
    gate_post(m, -1.3, -7.0, 1.45, 0.36, RUBBLE, GRANITE, lamp_top=True, mailbox=True)
    garden_pine(m, -5.2, -5.0, 3.8)
    tree(m, 5.6, 5.8, 3.4, 1.1)
    for a, b, r in ((-6.4, -3.2, 0.4), (-5.6, -3.5, 0.32), (-6.7, -4.1, 0.28)):
        m.lathe(a, b, [(r * 0.6, 0.06), (r, 0.06 + r * 0.9), (r * 0.7, 0.06 + r * 1.7), (r * 0.8, 0.06 + r * 1.8), (0, 0.06 + r * 2.1)], Finish("ceramic", 0x4A342A), 10)
    m.hedge(-6.9, 2.0, 0.5, 6.4, 1.05)


def korea_hill(m):
    """A modern Bundang/Seoul L-shaped courtyard home: painted render and warm
    cedar cladding under split standing-seam roofs, timber deck and left carport."""
    wall = Finish("painted.wall", 0xFFFFFF)
    wood = Finish("wood", 0x8F5E3A)
    roof = Finish("seam.roof", 0xFFFFFF)
    one, top = 3.15, 6.2
    # Main back wing + forward right garden wing forming a sunlit L-court.
    mx, my, mw, md = 0.3, 2.4, 11.4, 6.6
    wx, wy, ww, wd = 3.5, -2.0, 5.0, 3.4
    m.core(mx, my, mw - 0.8, md - 0.8, 0, top)
    m.core(wx, wy, ww - 0.7, wd - 0.6, 0, top)
    front, right, back, left = sides(mx, my, mw, md)
    for i, f in enumerate((front, right, back, left)):
        m.wall(f, -f.half, f.half, 0, 0.35, GRANITE)
        with m.facade(f, 0.35, one, wall if i != 0 else wood) as g:
            if i == 0:
                g.door(-3.2, 0.38, 1.25, 2.35, PINEWOOD, frame=BLACK)
                g.door(-0.4, 0.38, 2.8, 2.25, BLACK, leaves=3, glazed=True)
            elif i == 2:
                g.door(-2.2, 0.38, 3.0, 2.2, BLACK, leaves=3, glazed=True)
                g.window(2.5, 1.0, Window(2.2, 1.5, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-1.5, 1.6], 1.0, Window(1.3, 1.4, cols=2, frame=BLACK, sill=None))
        with m.facade(f, one, top, wall) as g:
            if i == 0:
                g.window(-2.4, one + 0.7, Window(3.2, 1.7, cols=3, frame=BLACK, sill=None, inset=0.25))
            elif i == 2:
                g.row([-3.0, 0.4, 3.4], one + 0.85, Window(1.8, 1.45, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-1.5, 1.6], one + 0.9, Window(1.3, 1.35, cols=2, frame=BLACK, sill=None))
    # Forward right wing with large corner living glass + cedar accent soffit.
    wfront, wright, _, wleft = sides(wx, wy, ww, wd)
    for f, k in ((wfront, 0), (wright, 1), (wleft, 3)):
        m.wall(f, -f.half, f.half, 0, 0.35, GRANITE)
        with m.facade(f, 0.35, one, wall) as g:
            if k == 0:
                g.window(0, 0.55, Window(3.2, 2.1, cols=3, frame=BLACK, sill=None, inset=0.26))
            elif k == 3:
                g.door(0, 0.38, 2.2, 2.2, BLACK, leaves=2, glazed=True)
            else:
                g.window(0, 1.0, Window(1.5, 1.4, cols=2, frame=BLACK, sill=None))
        with m.facade(f, one, top, wood if k == 0 else wall) as g:
            if k == 0:
                g.window(0, one + 0.75, Window(2.8, 1.65, cols=2, frame=BLACK, sill=None, inset=0.25))
            else:
                g.window(0, one + 0.9, Window(1.3, 1.3, cols=1, frame=BLACK, sill=None))
    # Crisp split mono-pitch standing-seam roofs + gutters.
    m.shed((mx, my, mw, md), top, top + 1.65, roof, wall, 0.48, BLACK, 0.16)
    m.shed((wx, wy + 0.3, ww, wd + 0.8), top + 0.9, top - 0.05, roof, wood, 0.45, BLACK, 0.15)
    m.far.append(("roof", mx, my, mw * 0.88, md * 0.6, top, top + 1.1))
    gutter_eave(m, front, -mw / 2 - 0.4, mw / 2 + 0.4, top - 0.04, 0.48, BLACK, drop_u=-mw / 2 + 0.2)
    porch_lamp(m, front, -4.15, 2.15, 0.02, BLACK)
    visor(m, front, -3.2, 2.85, 1.9, 0.9, 0.10, BLACK)
    # Cozy courtyard deck nestled inside the L-angle + rear garden patio.
    patio_deck(m, -0.7, -2.2, 3.4, 2.6, 0.35, wood, GRANITE)
    patio_deck(m, mx - 2.0, my + md / 2 + 0.58, 4.4, 1.12, 0.32, wood, GRANITE)
    ac_stack(m, right, 1.5, 0.08, 2)
    # Left carport (real car!), walkway, stone wall & lush pines.
    carport(m, -5.3, -4.1, 3.2, 5.4, 2.48, BLACK, Finish("seam", 0x3A3F45), side="left", small=False)
    walkway(m, -2.5, -7.1, -1.2, 1.3, GRANITE, stones=True, z=0.07)
    fence_wall(m, -1.2, -7.0, 7.2, -7.0, 1.15, RUBBLE, GRANITE, slats=wood, base_h=0.55)
    fence_wall(m, 7.2, -7.0, 7.2, 7.1, 1.2, RUBBLE, GRANITE)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.2, RUBBLE, GRANITE)
    gate_post(m, -1.3, -7.0, 1.48, 0.36, RUBBLE, BLACK, lamp_top=True, mailbox=True)
    garden_bed(m, 3.5, -5.4, 4.4, 1.2, GRANITE)
    garden_pine(m, 5.8, -5.4, 3.6)
    tree(m, -5.8, 5.6, 3.6, 1.15)
    for a, b, r in ((1.0, -5.6, 0.48), (6.3, 1.8, 0.55), (-6.3, 2.2, 0.52)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def korea_stone(m):
    """An upscale Korean dressed-stone and concrete residence: cantilevered
    eyebrow slabs, vertical pinewood louvers, glass living room, green roof
    terrace and right-side driveway."""
    stone_w = Finish("stone.wall", 0xFFFFFF)
    conc = Finish("concrete", 0xBBB8B0)
    wood = Finish("wood", 0x865A38)
    one, top = 3.3, 6.55
    x, y, w, d = -1.0, 1.6, 10.6, 8.4
    m.core(x, y, w - 0.8, d - 0.8, 0, top)
    front, right, back, left = sides(x, y, w, d)
    for i, f in enumerate((front, right, back, left)):
        with m.facade(f, 0, one, stone_w) as g:
            if i == 0:
                g.door(-2.2, 0.16, 3.8, 2.45, BLACK, leaves=4, glazed=True)
                g.door(2.4, 0.16, 1.4, 2.5, wood, leaves=2, frame=BLACK)
            elif i == 2:
                g.door(-1.8, 0.18, 3.2, 2.35, BLACK, leaves=3, glazed=True)
                g.window(2.4, 0.85, Window(2.2, 1.6, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-1.9, 1.9], 0.9, Window(1.5, 1.6, cols=2, frame=BLACK, sill=None))
        with m.facade(f, one, top, stone_w) as g:
            if i == 0:
                g.door(-1.8, one + 0.16, 3.6, 2.35, BLACK, leaves=3, glazed=True)
                g.window(2.8, one + 0.65, Window(2.4, 1.9, cols=2, frame=BLACK, sill=None, inset=0.28))
            elif i == 2:
                g.row([-2.6, 2.4], one + 0.8, Window(2.4, 1.55, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-1.9, 1.9], one + 0.9, Window(1.4, 1.45, cols=2, frame=BLACK, sill=None))
    # Deep cantilevered architectural concrete slabs with warm cedar soffits.
    m.slab(rect(x + 0.3, y - 0.5, w + 1.4, d + 1.6), one - 0.18, one + 0.18, conc, Finish("paving", 0xB8B4AC), wood)
    m.slab(rect(x, y - 0.3, w + 1.6, d + 1.4), top - 0.12, top + 0.22, conc, GREEN_ROOF, wood)
    m.ring(rect(x, y - 0.3, w + 1.6, d + 1.4), [(0, top + 0.22), (0, top + 0.72), (-0.22, top + 0.72), (-0.22, top + 0.22)], conc)
    m.railing([(x - w / 2 - 0.3, y - d / 2 - 1.1), (x + w / 2 + 0.8, y - d / 2 - 1.1)], one + 0.18, "glass", BLACK, 1.0)
    lattice(m, front, 1.4, 4.1, one + 0.22, top - 0.16, wood, 0.28, 0.16, 1, 0.05)
    porch_lamp(m, front, 1.4, 2.25, 0.02, BLACK)
    porch_lamp(m, front, 3.35, 2.25, 0.02, BLACK)
    m.pergola(x - 1.2, y + 0.4, top + 0.22, 5.2, 3.8, 2.35, wood, 7)
    m.solar(x + 2.8, y + 1.2, top + 0.22, 3, 2, 12)
    patio_deck(m, x - 2.0, y - d / 2 - 0.95, 4.6, 1.8, 0.18, wood, GRANITE)
    patio_deck(m, x - 1.6, y + d / 2 + 0.52, 4.6, 1.0, 0.20, wood, GRANITE)
    ac_stack(m, left, 2.0, 0.08, 2)
    # Right-side open paved driveway with real car, stone wall & sculpted pine.
    driveway(m, 5.65, -3.4, 3.3, 6.8, Finish("paving", 0xBAB6AE), GRANITE, 0.06)
    car(m, 5.65, -3.6, z=0.06, small=False)
    walkway(m, 1.4, -7.1, -2.8, 1.4, GRANITE, stones=True, z=0.07)
    fence_wall(m, -7.2, -7.0, 0.3, -7.0, 1.25, conc, GRANITE)
    fence_wall(m, 2.4, -7.0, 3.7, -7.0, 1.25, conc, GRANITE)
    fence_wall(m, -7.2, -7.0, -7.2, 7.1, 1.25, conc, GRANITE)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.25, conc, GRANITE)
    gate_post(m, 0.45, -7.0, 1.55, 0.38, stone_w, BLACK, lamp_top=True, mailbox=True)
    gate_post(m, 2.3, -7.0, 1.55, 0.38, stone_w, BLACK, lamp_top=True)
    garden_pine(m, -5.2, -5.2, 3.7)
    tree(m, 5.6, 5.6, 3.5, 1.15)
    for a, b, r in ((-2.6, -5.8, 0.5), (-6.3, -2.8, 0.52), (-6.3, 3.2, 0.58)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def korea_gabled(m):
    """A warm Korean suburban countryside home (Jeonwon Jutaek): clapboard &
    brick wainscot, steep shingle cross-gable with dormer, covered timber front
    porch deck, chimney and left-side driveway."""
    wall = Finish("clapboard.wall", 0xFFFFFF)
    wainscot = Finish("brick", 0x8F513D)
    roof = Finish("shingle.roof", 0xFFFFFF)
    trim = Finish("smooth", 0xF0EDE4)
    one, top = 3.05, 5.95
    x, y, w, d = 0.8, 1.8, 10.6, 7.8
    m.core(x, y, w - 0.8, d - 0.8, 0, top)
    front, right, back, left = sides(x, y, w, d)
    pane = Window(1.45, 1.35, cols=2, rows=2, frame=trim, sill=GRANITE, head=trim)
    for i, f in enumerate((front, right, back, left)):
        m.wall(f, -f.half, f.half, 0, 0.35, GRANITE)
        with m.facade(f, 0.35, one, wainscot) as g:
            if i == 0:
                g.door(-2.2, 0.38, 2.8, 2.15, trim, leaves=3, glazed=True)
                g.door(1.6, 0.38, 1.15, 2.25, Finish("wood.accent"), frame=trim)
                g.window(3.7, 1.1, pane.but(w=1.35))
            elif i == 2:
                g.door(-1.8, 0.38, 2.6, 2.1, trim, leaves=2, glazed=True)
                g.window(2.4, 1.1, pane.but(w=1.8))
            else:
                g.row([-1.7, 1.7], 1.1, pane.but(w=1.3))
        with m.facade(f, one, top, wall) as g:
            if i == 0:
                g.row([-2.8, 1.6, 3.8], one + 0.75, pane.but(w=1.35))
            elif i == 2:
                g.row([-2.8, 0.4, 3.2], one + 0.8, pane.but(w=1.5))
            else:
                g.row([-1.7, 1.7], one + 0.8, pane.but(w=1.3))
        m.bar(f, -f.half, f.half, one - 0.08, one + 0.08, 0, 0.08, GRANITE)
    # Wide covered front timber veranda deck with posts & wooden railing.
    patio_deck(m, x - 0.4, y - d / 2 - 1.1, 8.8, 2.2, 0.35, PINEWOOD, GRANITE)
    m.shed((x - 0.4, y - d / 2 - 1.15, 9.0, 2.3), one - 0.15, one + 0.65, roof, wall, 0.25, trim, 0.12)
    for u in (-4.4, -1.8, 0.6, 3.8):
        m.post(x - 0.4 + u, y - d / 2 - 2.05, 0.35, one - 0.12, 0.14, trim)
    m.railing([(x - 4.8, y - d / 2 - 2.05), (x + 0.6, y - d / 2 - 2.05)], 0.35, "bars", trim, 0.88)
    m.steps(front.moved(n=2.15), 1.6, 1.9, 0.35, 2, 0.32, PINEWOOD)
    porch_lamp(m, front, 2.45, 2.15, 0.02, BLACK)
    # Steep shingle gable roof with dormer, brick chimney & gutters.
    m.gable(x, y, w, d, top, 2.85, roof, wall, "x", over=0.65, verge=0.45, thick=0.16, trim=trim)
    m.dormer(front.moved(u=-1.8, n=-1.1), 0, top + 0.65, Window(1.2, 1.0, cols=2, frame=trim, sill=trim), 1.9, wall, roof, 0.55)
    m.chimney(x + 3.4, y + 1.2, top + 1.1, top + 3.6, wainscot, 0.85, 0.7, 1)
    gutter_eave(m, front, -w / 2 - 0.45, w / 2 + 0.45, top - 0.04, 0.65, trim, drop_u=w / 2 - 0.2)
    gutter_eave(m, back, -w / 2 - 0.45, w / 2 + 0.45, top - 0.04, 0.65, trim, drop_u=-w / 2 + 0.2)
    patio_deck(m, x - 1.6, y + d / 2 + 0.58, 4.4, 1.12, 0.34, PINEWOOD, GRANITE)
    ac_stack(m, right, 1.8, 0.08, 1)
    # Left-side open driveway (real car!), stepping-stone walk, cozy picket/slat fence & pine.
    driveway(m, -5.5, -3.4, 3.2, 6.6, Finish("paving", 0xBDB8AD), GRANITE, 0.06)
    car(m, -5.5, -3.6, z=0.06, small=False)
    walkway(m, 2.4, -7.1, -4.3, 1.35, GRANITE, stones=True, z=0.07)
    fence_wall(m, -3.5, -7.0, 1.3, -7.0, 1.05, wainscot, trim, slats=trim, base_h=0.4)
    fence_wall(m, 3.5, -7.0, 7.2, -7.0, 1.05, wainscot, trim, slats=trim, base_h=0.4)
    fence_wall(m, 7.2, -7.0, 7.2, 7.1, 1.15, wainscot, trim, slats=PINEWOOD, base_h=0.4)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.15, wainscot, trim, slats=PINEWOOD, base_h=0.4)
    gate_post(m, 1.4, -7.0, 1.38, 0.34, wainscot, trim, lamp_top=True, mailbox=True)
    gate_post(m, 3.4, -7.0, 1.38, 0.34, wainscot, trim, lamp_top=False)
    garden_bed(m, -1.0, -5.7, 3.6, 1.0, GRANITE)
    garden_pine(m, 5.4, -5.4, 3.6)
    tree(m, -5.8, 5.5, 3.7, 1.2)
    for a, b, r in ((4.0, -5.8, 0.48), (6.4, 1.5, 0.55), (-6.3, 2.2, 0.55)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def korea_terrace(m):
    """Modern Korean Pangyo/Dongtan three-unit brick-and-zinc townhouses:
    street-facing seam gables, recessed upper decks, compact car bays and
    detailed rear wooden patios."""
    wide, d, y, count = 5.05, 8.2, 1.5, 3
    one, two = 3.0, 5.95
    roof = Finish("seam.roof", 0xFFFFFF)
    walls = [Finish("brick.wall", 0xFFFFFF), Finish("plaster.wall", 0xFFFFFF), Finish("brick.wall", 0xD8BFA8)]
    for i in range(count):
        x = (i - 1) * wide
        dy = -0.35 if i == 1 else 0.0
        top = two + (0.35 if i == 1 else 0.0)
        body = rect(x, y + dy, wide - 0.08, d)
        front, right, back, left = edges(body)
        m.core(x, y + dy, wide - 1.0, d - 1.0, 0, top)
        for j, f in enumerate((front, right, back, left)):
            with m.facade(f, 0, one, GRANITE if j == 0 else walls[i]) as g:
                if j == 0:
                    g.door(-1.15, 0.12, 1.1, 2.25, PINEWOOD, frame=BLACK)
                    g.window(1.1, 0.85, Window(1.8, 1.55, cols=2, frame=BLACK, sill=None))
                elif j == 2:
                    g.door(0.0, 0.14, 2.4, 2.1, BLACK, leaves=2, glazed=True)
                elif (j == 3 and i == 0) or (j == 1 and i == 2):
                    g.row([-1.6, 1.8], 1.0, Window(1.05, 1.2, cols=1, frame=BLACK, sill=None))
            with m.facade(f, one, top, walls[i]) as g:
                if j == 0:
                    g.door(0.35, one + 0.12, 2.3, 2.1, BLACK, leaves=2, glazed=True)
                    g.window(-1.45, one + 0.85, Window(0.95, 1.3, cols=1, frame=BLACK, sill=GRANITE))
                elif j == 2:
                    g.row([-1.25, 1.25], one + 0.85, Window(1.4, 1.3, cols=2, frame=BLACK, sill=GRANITE))
                elif (j == 3 and i == 0) or (j == 1 and i == 2):
                    g.row([-1.6, 1.8], one + 0.9, Window(1.05, 1.15, cols=1, frame=BLACK, sill=None))
            m.bar(f, -f.half, f.half, one - 0.08, one + 0.08, 0, 0.08, GRANITE)
        visor(m, front, -1.15, 2.72, 1.6, 0.68, 0.08, BLACK)
        porch_lamp(m, front, -0.35, 2.1, 0.02, BLACK)
        m.balcony(front, 0.35, one + 0.12, 2.8, 1.05, "glass", GRANITE, BLACK, 0.14)
        patio_deck(m, x, y + dy + d / 2 + 0.65, 3.2, 1.2, 0.28, PINEWOOD, GRANITE)
        ac_stack(m, back, -1.7, 0.08, 1)
        # Street-facing standing-seam zinc gables give unmistakable Pangyo terrace silhouette.
        m.gable(x, y + dy, d, wide - 0.08, top, 2.1, roof, walls[i], "y", over=0.22, verge=0.45, thick=0.14, trim=BLACK)
        if i in (0, 2):
            driveway(m, x + (0.55 if i == 2 else -0.55), -5.0, 2.75, 4.6, Finish("paving", 0xB8B4AA), GRANITE, 0.06)
            car(m, x + (0.55 if i == 2 else -0.55), -5.0, z=0.06, small=True)
            walkway(m, x + (-1.3 if i == 2 else 1.3), -7.1, -2.7, 1.0, GRANITE, stones=True, z=0.06)
        else:
            walkway(m, x - 0.7, -7.1, -2.9, 1.25, GRANITE, stones=False, z=0.06)
            garden_bed(m, x + 1.0, -5.4, 1.8, 1.1, GRANITE)
            gate_post(m, x - 1.6, -7.0, 1.4, 0.32, GRANITE, BLACK, lamp_top=True, mailbox=True)
    fence_wall(m, -7.4, 7.1, 7.4, 7.1, 1.2, RUBBLE, GRANITE, slats=PINEWOOD, base_h=0.45)
    for a in (-4.8, 0.0, 4.8):
        m.blob(a, 6.5, 0.45, 0.5, SHRUB, 0.85)
    tree(m, -6.5, 6.2, 3.1, 0.85)
    tree(m, 6.5, 6.2, 3.0, 0.85)


def korea_pilotis(s):
    """One-room flats over a car park on stilts: pale stone in front, dark
    brick at the sides, and a green roof."""
    floor, base = 2.85, 3.2
    s.heights(base, floor)
    w, d, y = 14.0, 10.8, 1.5
    stone, dark, wood = Finish("stone.wall"), Finish("brick", 0x5E5753), Finish("wood", 0xA9743F)
    body = rect(0, y, w, d)
    inside = lambda m, high: m.core(0, y, w - 0.9, d - 0.9, 0, high)
    m = s.base()
    m.yard(0, 0, 15.6, 15.0, Finish("concrete", 0xB3AEA3), 0.08)
    m.core(0, y + 1.6, w - 5.6, d - 4.0, 0, base, 0.5)
    for x in (-6.6, -3.4, 3.4, 6.6):
        for b in (-3.5, 0.9, 6.5):
            m.post(x, b, 0, base, 0.5, GRANITE)
    m.slab(body, base - 0.35, base, stone, None, OLD)
    hall = Frame((0, -2.0, 0), 0, 2.2)
    with m.facade(hall, 0, base - 0.35, wood) as g:
        g.door(0, 0.08, 1.8, 2.4, BLACK, leaves=2, glazed=True)
    for e, turn in ((1, 90), (-1, -90)):
        m.wall(Frame((e * 2.2, 1.0, 0), turn), -3.0, 3.0, 0, base - 0.35, wood)
    car(m, -5.0, -1.2, Finish("smooth", 0x2B3138))
    car(m, 5.0, -1.4, Finish("smooth", 0xB33A32))
    car(m, 5.0, 3.6, Finish("smooth", 0xE8EAE6), 0, True)
    sign(m, edges(body)[0], 0, base - 0.32, 3.2, 0.3, BLACK, STONE, 0.1)
    for x in (-6.7, 6.7):
        tree(m, x, -6.1, 2.8, 0.75)
    for x in (-2.0, 2.0):
        m.planter(x, -6.6, 0.08, 2.0, 0.8, 0.45, GRANITE)
    # Post boxes and a shed for sorting waste.
    m.box(2.95, -2.6, 0.5, 0.9, 0.3, 1.1, INOX)
    m.box(-7.0, 5.9, 0, 1.2, 1.8, 1.4, Finish("corrugated", 0x5E8F7A))
    for k, m in s.floors(3):
        inside(m, floor)
        front, right, back, left = edges(body)
        bays = [[-5.3, -1.9, 1.9, 5.3], [-5.3, -2.3, 1.5, 5.3], [-4.9, -1.5, 2.3, 5.3]][k]
        with m.facade(front, 0, floor, stone) as g:
            for q, u in enumerate(bays):
                g.window(u, 0.55, Window(1.9 if (q + k) % 3 else 1.5, 1.8, cols=2, frame=BLACK, sill=None, inset=0.22))
        for q, u in enumerate(bays):
            if (q + k) % 2 == 0:
                # Frames of steel stand out around some of the windows.
                for a, b, c, e in ((u - 1.12, u - 1.0, 0.4, 2.5), (u + 1.0, u + 1.12, 0.4, 2.5), (u - 1.12, u + 1.12, 2.4, 2.52), (u - 1.12, u + 1.12, 0.36, 0.48)):
                    m.bar(front, a, b, c, e, 0, 0.35, BLACK)
        with m.facade(back, 0, floor, stone) as g:
            g.row(spread(5, back.half, 0.4), 0.9, Window(1.2, 1.2, cols=2, frame=BLACK, sill=None))
        for f, us in ((right, [-2.6, 0.8]), (left, [2.6, -0.8])):
            with m.facade(f, 0, floor, dark) as g:
                g.row(us, 0.95, Window(1.0, 1.3, cols=1, frame=BLACK, sill=None))
        gaps = [(a + b) / 2 for a, b in zip(bays, bays[1:])]
        for q, u in enumerate(gaps):
            if (q + k) % 2:
                m.bar(front, u - 0.32, u + 0.32, 0, floor, 0, 0.1, wood, under=False)
            else:
                unit(m, front, u, 0.12)
                m.bar(front, u - 0.5, u + 0.5, 0.05, 0.12, 0, 0.45, BLACK)
        m.band(body, -0.07, STONE, 0.06, 0.16)
        downpipe(m, right, 4.6, floor)
        for u in (-3.6, 0.4, 4.4):
            unit(m, back, u, 0.12)
    m = s.top()
    green_roof(m, body, 0, stone, 1.0)
    m.far.append(("wall", 0, y, w, d, 0, 1.0))
    # A flat put up on the roof later, and the tank.
    m.core(-3.4, y + 1.8, 5.2, 4.2, 0.15, 2.7, 0.3)
    for i, f in enumerate(sides(-3.4, y + 1.8, 5.8, 4.8)):
        with m.facade(f, 0.15, 2.7, dark) as g:
            if i == 0:
                g.door(1.7, 0.2, 0.9, 2.0, Finish("smooth", 0x3E5563))
                g.window(-0.9, 0.95, Window(1.9, 1.1, cols=2, frame=INOX, sill=STONE))
            elif i == 1:
                g.window(0, 0.95, Window(1.2, 1.1, cols=2, frame=INOX, sill=STONE))
    m.slab(offset(rect(-3.4, y + 1.8, 5.8, 4.8), 0.3), 2.7, 2.9, STONE, GREEN_ROOF, STONE)
    m.lathe(3.6, y + 2.8, [(0.95, 0.55), (1.05, 2.0), (0.4, 2.25), (0, 2.3)], TONES[2], 14)
    m.box(3.6, y + 2.8, 0.15, 2.1, 2.1, 0.4, GRANITE)
    front = Frame((0, y - 3.6, 0), 0)
    laundry(m, front, 0.6, 5.6, 1.9, 0.0)
    for u in (0.6, 5.6):
        p = front.at(u, 0, 0)
        m.post(p.x, p.y, 0.15, 1.95, 0.06, INOX)
    m.box(-4.6, y - 2.9, 0.15, 2.4, 1.6, 0.42, wood)
    pots(m, front, (-2.6, -2.0, -1.4), 0.15, 0.2, 0.26)


def korea_officetel(s):
    """Studios over shops: a tight grid of windows in dark and light panels,
    and signs up to the second floor."""
    s.cladding = "panel"
    floor, base = 2.9, 6.6
    s.heights(base, floor)
    w, d, y = 13.6, 10.6, 1.4
    panel, dark = Finish("smooth.wall"), Finish("smooth", 0x4A5054)
    body = rect(0, y, w, d)
    inside = lambda m, high: m.core(0, y, w - 0.9, d - 0.9, 0, high)
    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.6, 15.0, Finish("paving", 0xB5B1A6), 0.1)
    for i, f in enumerate(edges(body)):
        n = 4 if i % 2 == 0 else 3
        for v0, v1 in ((0.1, 3.0), (3.5, 6.2)):
            m.glazing(f, -f.half + 0.3, f.half - 0.3, v0, v1, -0.12, n * 2, 1, BLACK, 0.08, 0.08, rooms=n)
        m.wall(f, -f.half, f.half, 3.0, 3.5, GRANITE)
        m.wall(f, -f.half, f.half, 6.2, base, GRANITE)
        for e in (-1, 1):
            a, b = sorted((e * f.half, e * (f.half - 0.3)))
            m.wall(f, a, b, 0, 6.2, GRANITE)
        if i in (0, 1):
            for k, u in enumerate(spread(n, f.half, 0.3)):
                sign(m, f, u, 3.0, 2.9 if i == 0 else 3.0, 0.62, TONES[(k * 3 + i) % 8], STONE if (k * 3 + i) % 8 != 6 else BLACK, 0.16)
                if (k + i) % 2 == 0:
                    sign(m, f, u, 5.55, 2.6, 0.55, TONES[(k + 2 + i) % 6], STONE, 0.1)
    front, right, *_ = edges(body)
    for k in range(4):
        blade(m, front, -front.half + 0.25, 3.7 + k * 0.72, 0.62, TONES[(k * 2 + 1) % 6], 1.0)
    for x in (-5.4, 0, 5.4):
        tree(m, x, -6.2, 3.4, 0.85)
    for k in range(4):
        m.cylinder(-6.4 + k * 0.9, -5.0, 0.1, 0.75, 0.12, INOX, 8)
    for k, m in s.floors(3):
        inside(m, floor)
        for i, f in enumerate(edges(body)):
            n = 6 if i % 2 == 0 else 4
            us = spread(n, f.half, 0.25)
            pitch = us[1] - us[0]
            with m.facade(f, 0, floor, panel) as g:
                g.row(us, 0.5, Window(pitch * 0.66, 2.0, cols=2, rows=1, frame=BLACK, sill=None, inset=0.24))
            for q, u in enumerate(us):
                # Panels change places from floor to floor.
                e = 1 if (q + k + i) % 2 else -1
                a, b = sorted((u + e * pitch * 0.34, u + e * pitch * 0.5))
                m.bar(f, a, b, 0.05, floor - 0.05, 0, 0.09, dark, under=False)
                if (q * 2 + k + i) % 5 == 0:
                    m.bar(f, u - pitch * 0.36, u + pitch * 0.36, 0.44, 0.5, 0, 0.42, dark)
                    unit(m, f, u, 0.5)
            m.bar(f, -f.half, f.half, -0.06, 0.06, 0, 0.12, dark, ends=False)
    m = s.top()
    m.flat_roof(body, 0, panel, 1.1, dark, GREEN_ROOF, 0.22)
    m.far.append(("wall", 0, y, w, d, 0, 1.1))
    m.core(1.6, y + 0.9, 6.2, 5.0, 0.15, 3.4, 0.0)
    for f in sides(1.6, y + 0.9, 6.2, 5.0):
        m.wall(f, -f.half, f.half, 0.15, 3.4, dark)
        lattice(m, f, -f.half + 0.2, f.half - 0.2, 0.9, 3.3, INOX, 0.03, 0.3)
    m.slab(rect(1.6, y + 0.9, 6.5, 5.3), 3.4, 3.6, STONE, DECK)
    sign(m, Frame((1.6, y - 1.6, 0), 0), 0, 1.5, 4.6, 1.3, Finish("smooth.accent"), STONE, 0.14)
    m.box(-4.6, y + 3.0, 0.15, 2.0, 2.0, 2.0, Finish("smooth", 0xDCE2E0))
    for x in (-5.0, -3.4):
        m.cooler(x, y - 1.6, 0.15)
    m.pergola(-4.2, y - 3.6, 0.15, 3.0, 1.8, 2.2, PINEWOOD, 7)


def korea_estate(s):
    """A slab of an apartment estate: glazed balconies from side to side, a
    painted stripe, the builder's name on the end walls and a winged crown."""
    floor, base = 2.8, 3.4
    s.heights(base, floor)
    w, d, y = 15.6, 8.8, 1.0
    white, grey = Finish("smooth.wall"), Finish("smooth", 0xC4C8C8)
    stripe = Finish("smooth.accent")
    body = rect(0, y, w, d)
    homes = [-5.85, -1.95, 1.95, 5.85]
    inside = lambda m, high: m.core(0, y, w - 0.9, d - 0.9, 0, high)
    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.9, 15.0, Finish("paving", 0xB5B1A6), 0.06)
    m.box(0, -5.8, 0, 15.8, 3.2, 0.1, Finish("grass", 0x7E9E4C))
    m.box(0, -5.0, 0, 2.6, 4.8, 0.14, Finish("paving", 0xC9BFAE))
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, GRANITE) as g:
            if i == 0:
                for u in (-3.9, 3.9):
                    g.door(u, 0.1, 1.8, 2.4, BLACK, leaves=2, glazed=True)
                g.row([-6.6, -1.4, 1.4, 6.6], 1.0, Window(1.3, 1.5, cols=2, frame=INOX, sill=None))
            elif i == 2:
                g.row(spread(8, f.half, 0.3), 1.0, Window(1.1, 1.2, cols=2, frame=INOX, sill=None))
    front = edges(body)[0]
    for u in (-3.9, 3.9):
        m.bar(front, u - 1.5, u + 1.5, 2.75, 3.0, 0, 1.9, grey)
        m.bar(front, u - 1.45, u - 1.3, 0, 2.75, 1.6, 1.8, stripe, back=True)
        m.bar(front, u + 1.3, u + 1.45, 0, 2.75, 1.6, 1.8, stripe, back=True)
    for x in (-6.4, -2.9, 2.9, 6.3):
        tree(m, x, -5.7, 3.4, 0.95, PINE if abs(x) > 4 else HEDGE)
    for x in (-4.7, 4.7):
        m.hedge(x, -7.1, 5.0, 0.5, 0.6, 0.1)
    # A bench by the path.
    m.box(1.9, -4.0 - 0.3, 0.1, 0.5, 1.6, 0.42, PINEWOOD)
    for k, m in s.floors(3):
        inside(m, floor)
        front, right, back, left = edges(body)
        m.wall(front, -w / 2, w / 2, 0, 0.95, white)
        m.wall(front, -w / 2, w / 2, 2.55, floor, white)
        for q, u in enumerate(homes):
            m.glazing(front, u - 1.75, u + 0.75, 0.95, 2.55, -0.08, 4 if (q + k) % 2 else 3, 1, INOX, 0.06, 0.06, 1)
            m.glazing(front, u + 0.95, u + 1.75, 0.95, 2.55, -0.08, 1, 1, INOX, 0.06, 0.06, 1)
            m.bar(front, u + 0.72, u + 0.98, 0.95, 2.55, -0.08, 0.02, white, under=False)
            for n in range(9):
                x = u - 1.7 + n * 0.3
                m.bar(front, x - 0.015, x + 0.015, 0.95, 1.45, 0.05, 0.08, INOX, under=False)
            m.bar(front, u - 1.75, u + 0.75, 1.43, 1.48, 0.05, 0.09, INOX)
            if (q * 2 + k) % 3 == 0:
                unit(m, front, u - 0.4, 0.2)
        for u in [homes[0] - 1.95] + [h + 1.95 for h in homes]:
            u = max(-w / 2 + 0.2, min(w / 2 - 0.2, u))
            m.bar(front, u - 0.2, u + 0.2, 0, floor, -0.08, 0.22, white, under=False)
        for u in (-3.9, 3.9):
            m.bar(front, u - 0.5, u + 0.5, 0, floor, 0.22, 0.34, stripe, under=False)
        m.bar(front, -w / 2, w / 2, -0.05, 0.07, 0, 0.1, grey)
        with m.facade(back, 0, floor, white) as g:
            g.row(spread(8, back.half, 0.3), 0.95, Window(1.1, 1.2, cols=2, frame=INOX, sill=None))
        for u in (-5.8, -1.9, 3.9):
            unit(m, back, u, 0.15)
        for f in (right, left):
            flank(m, f, floor, white, grey, (), (white, 2.6, d / 2), (-1.9,) if f is right else (2.1,), 0.18)
            m.bar(f, -d / 2, -d / 2 + 1.5, 0, floor, 0, 0.05, stripe, under=False)
            m.bar(f, -d / 2 + 1.7, -d / 2 + 2.0, 0, floor, 0, 0.05, stripe, under=False)
    m = s.top()
    front, right, back, left = edges(body)
    m.flat_roof(body, 0, white, 1.1, grey, GREEN_ROOF, 0.24)
    m.far.append(("wall", 0, y, w, d, 0, 1.1))
    for f in (right, left):
        for n in range(3):
            glyph(m, f, 0.9, -3.4 - n * 2.4, 1.9, stripe, 0.0)
    for x in (-3.9, 3.9):
        # Lift houses under a winged crown.
        m.box(x, y + 0.6, 0.15, 4.2, 4.8, 3.1, white, DECK)
        m.far.append(("wall", x, y + 0.6, 4.2, 4.8, 0.2, 3.2))
        m.bar(Frame((x, y - 1.8, 0), 0), -2.1, 2.1, 1.15, 2.05, 0, 0.08, stripe)
        for e in (-1, 1):
            for b in (-2.2, 3.2):
                m.tube([(x + e * 1.9, y + b, 3.25), (x + e * 2.7, y + b, 4.15), (x + e * 3.4, y + b, 4.45)], 0.14, grey, 5)
            m.box(x + e * 2.75, y + 0.5, 4.15, 1.5, 6.0, 0.14, grey)


def korea_highrise(s):
    """A landmark residence: three wings of glass around a core, white fins up
    to a glowing crown."""
    s.cladding = "panel"
    floor, base = 3.0, 6.4
    s.heights(base, floor)
    cx, cy = 0.0, 0.6
    turn = lambda a: (math.cos(math.radians(a)), math.sin(math.radians(a)))

    def plan(reach, half):
        """A star with three blunt arms, one of them to the back."""
        points = []
        for a in (-30, 90, 210):
            (ax, ay), (bx, by) = turn(a), turn(a + 90)
            points += [(cx + ax * reach - bx * half, cy + ay * reach - by * half), (cx + ax * reach + bx * half, cy + ay * reach + by * half)]
            inner = half / math.cos(math.radians(30))
            c = turn(a + 60)
            points.append((cx + c[0] * inner, cy + c[1] * inner))
        return points

    body = plan(6.2, 3.0)
    white, glass, fin = Finish("smooth.wall"), Finish("smooth", 0x51656F), Finish("smooth", 0xE8EBEB)

    def inside(m, high):
        m.slab(plan(5.6, 2.4), 0, high, INSIDE, INSIDE)
        m.far.append(("wall", cx, cy - 1.6, 11.4, 5.4, 0, high))
        m.far.append(("wall", cx, cy + 2.8, 5.8, 6.6, 0, high))

    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.6, 15.6, Finish("paving", 0xBDBAB2), 0.1)
    for f in edges(body):
        n = max(1, round(f.half * 2 / 1.5))
        m.glazing(f, -f.half, f.half, 0.1, base - 0.6, -0.3, n, 2, BLACK, 0.08, 0.08)
        m.bar(f, -f.half, f.half, base - 0.6, base, -0.35, 0.05, GRANITE)
        for e in (-1, 1):
            a, b = sorted((e * f.half, e * (f.half - 0.35)))
            m.bar(f, a, b, 0, base - 0.6, -0.35, 0.05, GRANITE)
    m.slab(rect(cx, cy - 4.4, 5.6, 3.4), 3.6, 3.85, fin, DECK, PINEWOOD)
    for x in (-2.5, 2.5):
        m.post(cx + x, cy - 5.9, 0, 3.6, 0.2, BLACK)
    m.box(0, -6.7, 0.1, 4.4, 1.0, 0.35, GRANITE, Finish("smooth", 0x6FA0B0))
    for x in (-5.9, 5.9):
        tree(m, x, 5.4, 3.8, 1.1, PINE)
        tree(m, x * 0.98, -6.0, 3.3, 0.95)
    for k, m in s.floors(3):
        inside(m, floor)
        for i, f in enumerate(edges(body)):
            tip = i % 3 == 0
            n = 4 if tip else max(2, round(f.half * 2 / 1.25))
            m.glazing(f, -f.half, f.half, 0.55, floor - 0.1, 0, n, 1, BLACK, 0.06, 0.05, rooms=max(1, round(f.half / 1.4)))
            m.bar(f, -f.half, f.half, -0.1, 0.55, -0.05, 0.08, white, ends=False)
            if tip:
                # Balconies at the end of each arm move from side to side.
                u = (-0.9, 0.0, 0.9)[(k + i // 3) % 3]
                m.balcony(f, u, 0.05, 3.2, 1.0, "glass", fin, fin, 0.14)
                if (k + i) % 2:
                    pots(m, f, (u - 1.1, u + 1.0), 0.05, 0.65, 0.22)
            else:
                for t in range(1, n):
                    if (t + k) % 2 == 0:
                        u = -f.half + 2 * f.half * t / n
                        m.bar(f, u - 0.05, u + 0.05, 0.55, floor - 0.1, 0.04, 0.24, fin, under=False)
            for e in (-1, 1):
                u = e * (f.half - 0.12)
                m.bar(f, u - 0.14, u + 0.14, -0.1, floor - 0.1, 0, 0.34, white, under=False)
    m = s.top()
    m.slab(body, -0.1, 0.5, white, DECK)
    m.slab(plan(5.3, 2.3), 0.5, 3.6, glass, DECK)
    for f in edges(body):
        n = max(2, round(f.half * 2 / 0.8))
        for t in range(n + 1):
            u = -f.half + 2 * f.half * t / n
            m.bar(f, u - 0.07, u + 0.07, -0.1, 5.2, -0.1, 0.3, fin, under=False, back=True)
        m.bar(f, -f.half, f.half, 4.7, 4.95, -0.16, 0.16, Finish("smooth", 0xF4E3B0), back=True)
        m.bar(f, -f.half, f.half, 2.4, 2.55, -0.12, 0.12, fin, back=True)
    m.far.append(("wall", cx, cy - 1.6, 11.0, 5.0, 0, 4.9))
    m.far.append(("wall", cx, cy + 2.8, 5.4, 6.2, 0, 4.9))
    m.lathe(cx, cy, [(1.7, 3.6), (1.7, 6.2), (1.4, 6.4), (0, 6.5)], white, 16)
    m.tube([(cx, cy, 6.4), (cx, cy, 11.0)], 0.12, INOX, 6)


DESIGNS = [
    korea_house,
    korea_brick,
    korea_modern,
    korea_hill,
    korea_stone,
    korea_gabled,
    korea_row,
    korea_terrace,
    korea_shop,
    korea_hall,
    korea_spire,
]
STACKS = [korea_pilotis, korea_officetel, korea_estate, korea_highrise]
