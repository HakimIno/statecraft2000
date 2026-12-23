"""Japan: tiled houses, timber town houses, flats with futons, sign towers."""
from details import *

KAWARA = Finish("tiles", 0x4B5358)
CEDAR = Finish("wood", 0x5A3D2A)
HINOKI = Finish("wood", 0xB58A57)
BLOCK = Finish("concrete", 0xB3B2AB)
TILE = Finish("ceramic", 0xA3765A)
MACHINE = [Finish("smooth", c) for c in (0xD63B32, 0xE9ECEE, 0x2A63AE)]


def futon(m, f, u, v, n, tone):
    """Bedding aired over a balcony rail."""
    m.bar(f, u - 0.55, u + 0.55, v - 0.85, v + 0.06, n, n + 0.13, tone)
    m.bar(f, u - 0.55, u + 0.55, v - 0.5, v + 0.06, n - 0.22, n - 0.1, tone, back=True)


def vending(m, x, y, tone, turn=0, z=0.0):
    f = Frame((x, y, z), turn)
    m.bar(f, -0.5, 0.5, 0, 1.85, -0.7, 0, tone, back=True)
    m.bar(f, -0.4, 0.4, 0.95, 1.7, 0, 0.03, Finish("smooth", 0xDDE8EC))
    for a in range(5):
        for b in range(2):
            m.bar(f, -0.36 + a * 0.15, -0.26 + a * 0.15, 1.03 + b * 0.33, 1.27 + b * 0.33, 0.03, 0.06, TONES[(a * 2 + b) % 6])
    m.bar(f, -0.3, 0.3, 0.3, 0.52, 0, 0.03, BLACK)


def noren(m, f, u, v, w, tone, drop=0.75, n=0.12):
    """A split shop curtain."""
    m.bar(f, u - w / 2 - 0.1, u + w / 2 + 0.1, v, v + 0.04, n, n + 0.04, CEDAR, back=True)
    parts = max(2, round(w / 0.55))
    for k in range(parts):
        a = u - w / 2 + w * k / parts
        m.cloth(f, a + 0.02, a + w / parts - 0.02, v - drop, v + 0.01, tone, n=n + 0.045)
        if k % 2 == parts // 2 % 2:
            cloth_glyph(m, f, a + w / parts / 2, v - drop * 0.75, w / parts * 0.62, STONE, (a + 0.02, v + 0.01), "hung", n + 0.045)


def japan_house(m):
    """A two-storey house with a tiled roof, a block wall and a pruned pine."""
    m.yard(0, 0, 15.4, 15.0, Finish("gravel", 0xB5B0A3), 0.06)
    walls, low = Finish("plaster.wall", 0xFFF9EE), Finish("wood", 0x7A5A40)
    x, y, w, d = 1.2, 1.9, 9.6, 7.6
    m.core(x, y, w - 0.9, d - 0.9, 0, 3.0)
    pane = Window(1.7, 1.2, cols=2, frame=BRONZE, sill=STONE)
    for i, f in enumerate(sides(x, y, w, d)):
        with m.facade(f, 0, 0.45, BLOCK):
            pass
        with m.facade(f, 0.45, 3.0, low) as g:
            if i == 0:
                # Tall sliding panes open on the garden.
                g.door(-2.6, 0.5, 3.4, 2.05, BRONZE, leaves=4, glazed=True)
                g.window(3.7, 1.2, pane.but(w=1.1))
            else:
                g.row(spread(2, f.half, 0.6), 1.2, pane.but(w=1.2))
    skirt_roof(m, rect(x, y, w - 0.8, d - 0.8), 2.95, 1.25, 0.75, KAWARA, CEDAR, 0.0)
    ux, uy, uw, ud = x + 0.5, y + 0.5, 7.2, 5.8
    m.core(ux, uy, uw - 0.9, ud - 0.9, 3.0, 6.1)
    for i, f in enumerate(sides(ux, uy, uw, ud)):
        with m.facade(f, 3.2, 6.1, walls) as g:
            if i == 0:
                g.door(-1.3, 3.75, 2.6, 2.0, INOX, leaves=2, glazed=True)
                g.window(2.3, 4.4, pane.but(w=1.3))
            else:
                g.row(spread(2, f.half, 0.6), 4.3, pane.but(w=1.2))
        for u in (-f.half + 0.07, f.half - 0.07):
            m.bar(f, u - 0.07, u + 0.07, 3.6, 6.1, 0, 0.04, CEDAR)
        m.bar(f, -f.half, f.half, 5.9, 6.1, 0, 0.04, CEDAR)
    swept_roof(m, ux, uy, uw, ud, 6.1, 2.2, KAWARA, CEDAR, 0.85, 0.06, 0.5, gable=STONE)
    front = sides(ux, uy, uw, ud)[0]
    m.balcony(front, -1.3, 3.75, 4.0, 1.15, "bars", STONE, INOX, 0.14)
    futon(m, front, -2.3, 4.8, 1.1, STONE)
    futon(m, front, -1.0, 4.8, 1.1, Finish("smooth", 0xA9C4DA))
    laundry(m, front, -0.2, 0.6, 5.7, 0.8)
    # The porch.
    porch = sides(x, y, w, d)[0]
    m.box(2.6, -2.9, 0, 2.3, 2.0, 0.3, GREY_STONE)
    m.bar(porch.moved(u=1.35), -0.85, 0.85, 0.3, 2.5, 0.0, 0.12, HINOKI)
    lattice(m, porch.moved(u=1.35), -0.8, 0.8, 0.35, 2.4, CEDAR, 0.12, 0.16)
    m.gable(2.55, -2.7, 2.3, 2.0, 2.7, 0.75, KAWARA, HINOKI, "y", 0.3, 0.25, 0.12, CEDAR)
    for s in (-1, 1):
        m.post(2.55 + s * 0.95, -3.55, 0.3, 2.7, 0.13, HINOKI)
    # Block wall with a tiled cap, a gate and a carport.
    street = Frame((0, -7.1, 0), 0)
    for a, b in ((-7.5, 1.5), (3.6, 4.2)):
        m.bar(street, a, b, 0, 1.45, -0.16, 0, BLOCK, back=True)
        m.bar(street, a - 0.04, b + 0.04, 1.45, 1.58, -0.26, 0.1, KAWARA, back=True)
    for u in (-6.2, -3.4, -0.6):
        breeze(m, street, u - 0.3, u + 0.3, 0.75, 1.15, STONE, 0.2)
    m.bar(Frame((-7.5, 0, 0), -90), -7.0, 7.0, 0, 1.45, 0, 0.14, BLOCK, back=True)
    for a in (1.6, 3.5):
        m.post(a, -7.0, 0, 1.6, 0.2, BLOCK)
    m.railing([(1.7, -7.0), (3.4, -7.0)], 0.05, "bars", BLACK, 1.2)
    for a, b in ((7.3, -6.6), (7.3, -2.8), (4.6, -6.6)):
        m.post(a, b, 0, 2.4, 0.1, INOX)
    m.box(5.95, -4.7, 2.4, 3.1, 4.8, 0.08, Finish("smooth", 0x9FB3B8))
    car(m, 5.95, -4.7, Finish("smooth", 0xE8EAE6), 0.0, True)
    garden_pine(m, -5.7, -4.9, 3.6)
    for a, b, r in ((-3.6, -5.6, 0.55), (-2.4, -6.1, 0.42), (-6.6, -2.2, 0.6), (-6.4, 1.6, 0.7), (-6.3, 5.0, 0.7)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.8)
    m.lathe(-4.2, -4.2, [(0.28, 0), (0.12, 0.2), (0.12, 0.85), (0.3, 0.95), (0.22, 1.3), (0.42, 1.38), (0.1, 1.65), (0, 1.75)], GREY_STONE, 6, False)
    unit(m, sides(x, y, w, d)[1], 2.0, 0.1)
    aerial(m, ux + 1.5, uy + 0.8, 7.6)


def japan_row(m):
    """Machiya: timber town houses with lattice fronts and split curtains."""
    wide, d, y, count = 5.2, 10.8, 1.2, 3
    m.yard(0, -0.2, 15.8, 14.8, Finish("paving", 0xA9A79F), 0.1)
    tones = [Finish("smooth", 0x2B3F66), Finish("smooth", 0x7A2B2B), Finish("smooth", 0x4F6B3A)]
    clay = [Finish("plaster", 0xD9C49A), Finish("plaster", 0xEDE7D8), Finish("plaster", 0xC98F6A)]
    for i in range(count):
        x = (i - 1) * wide
        eaves = 5.6 + (0.35 if i == 1 else 0)
        front, right, back, left = sides(x, y, wide, d)
        m.core(x, y, wide - 0.6, d - 0.9, 0, eaves, 0.25)
        with m.facade(front, 0, 3.0, CEDAR) as g:
            g.hole(-1.0, 0.45, 2.8, 2.0)
            g.door(1.55, 0.08, 1.4, 2.3, HINOKI, leaves=2, glazed=True)
        m.pane(front, [(-2.4, 0.45), (0.4, 0.45), (0.4, 2.45), (-2.4, 2.45)], -0.15)
        lattice(m, front, -2.4, 0.4, 0.45, 2.45, CEDAR, -0.02, 0.13)
        noren(m, front, 1.55, 2.35, 1.5, tones[i])
        # A curved bamboo fender keeps carts and dogs off the wall.
        for k in range(14):
            u = -2.35 + k * 0.205
            m.tube([front.at(u, 0.62, 0.02), front.at(u, 0.4, 0.3), front.at(u, 0.08, 0.42)], 0.025, HINOKI, 4)
        m.shed((x, y - d / 2 - 0.5, wide - 0.1, 1.0), 2.85, 3.25, KAWARA, CEDAR, 0.12, CEDAR, 0.1)
        with m.facade(front, 3.0, eaves, clay[i]) as g:
            g.window(0, 3.75, Window(3.6, 1.25, cols=2, frame=CEDAR, sill=CEDAR))
        lattice(m, front, -1.8, 1.8, 3.75, 5.0, CEDAR, 0.02, 0.15 if i != 1 else 0.3)
        for u in (-wide / 2 + 0.1, wide / 2 - 0.1):
            m.bar(front, u - 0.1, u + 0.1, 0, eaves, 0, 0.1, CEDAR)
        # A little wall with its own roof parts the neighbours.
        m.bar(front, wide / 2 - 0.12, wide / 2 + 0.02, 3.2, eaves - 0.1, 0, 0.75, STONE)
        for f in (right, left):
            with m.facade(f, 0, eaves, Finish("wood", 0x4C3A2E)) as g:
                if abs(x) > 1:
                    g.row([-2.0, 2.4], 3.7, Window(1.0, 1.0, cols=2, frame=CEDAR, sill=None))
        with m.facade(back, 0, eaves, clay[i]) as g:
            g.row([-1.2, 1.2], 1.0, Window(1.1, 1.2, cols=2, frame=CEDAR))
            g.row([-1.2, 1.2], 3.6, Window(1.1, 1.2, cols=2, frame=CEDAR))
        m.gable(x, y, wide - 0.02, d, eaves, 2.7, KAWARA, clay[i], over=0.85, verge=0.04, thick=0.18, trim=CEDAR)
        peak = eaves + 2.7 + 0.18
        m.bar(Frame((x, y, 0), 0), -wide / 2, wide / 2, peak - 0.05, peak + 0.3, -0.14, 0.14, KAWARA, back=True)
        p = front.at(0.75, 0, 0.55)
        lantern(m, p.x, p.y, 2.5, 0.2, TONES[6] if i != 1 else TONES[0], 1.5)
        blade(m, front, -2.2, 3.4, 1.5, HINOKI, 0.75, BLACK, 0.1)
        pots(m, front, (-2.1, -1.5, 2.45), 0.1, 0.75, 0.2)
    m.box(-0.2, -5.8, 0.1, 1.5, 0.45, 0.42, HINOKI)
    m.box(5.0, -5.8, 0.1, 1.5, 0.45, 0.42, HINOKI)


def lived_in(m, f, u, depth, gap, mark):
    """What one household keeps on its balcony."""
    unit(m, f, u + gap - 0.6, 0.02, 0.35)
    if mark in (0, 3):
        futon(m, f, u - 0.35, 1.08, depth, STONE if mark else Finish("smooth", 0xA9C4DA))
        if mark:
            futon(m, f, u + 0.8, 1.08, depth, Finish("smooth", 0xE3C9A8))
    elif mark in (1, 4):
        for s in (u - gap + 0.35, u + gap - 0.35):
            m.bar(f, s - 0.03, s + 0.03, 2.1, 2.16, 0, depth - 0.35, INOX, back=True)
        laundry(m, f, u - gap + 0.35, u + gap - 0.4, 2.1, depth - 0.45)
    if mark in (2, 4):
        pots(m, f, (u - gap + 0.45, u - gap + 0.95), 0.02, depth - 0.4, 0.2)


def balcony_floor(m, f, floor, bays, wall, rail, kind, depth=1.35, seed=0, ends=True):
    """One floor of balconies from side to side: sliding panes, partitions,
    outdoor units, bedding and washing."""
    half = f.half
    gap = (bays[1] - bays[0]) / 2
    with m.facade(f, 0, floor, wall) as g:
        for u in bays:
            g.door(u, 0.1, gap * 1.45, 2.15, INOX, leaves=2 if gap < 1.7 else 4, glazed=True)
    m.bar(f, -half, half, -0.18, 0, 0, depth, STONE)
    m.bar(f, -half, half, -0.24, -0.18, depth - 0.12, depth - 0.04, INOX, ends=False)
    if kind == "glass":
        path = [f.at(*p) for p in ((-half + 0.05, 0, 0.1), (-half + 0.05, 0, depth - 0.07), (half - 0.05, 0, depth - 0.07), (half - 0.05, 0, 0.1))]
        m.railing([(p.x, p.y) for p in path], 0, "glass", rail)
        for u in spread(max(2, round(half * 2 / 1.5)), half):
            m.bar(f, u - 0.025, u + 0.025, 0, 1.05, depth - 0.11, depth - 0.03, INOX, back=True, under=False)
    elif kind == "solid":
        m.bar(f, -half, half, 0, 0.7, depth - 0.16, depth, rail, back=True)
        m.bar(f, -half, half, 0.7, 1.12, depth - 0.11, depth - 0.06, Finish("smooth", 0xBFD0D0), back=True)
        m.bar(f, -half, half, 1.12, 1.17, depth - 0.13, depth - 0.03, INOX, back=True)
    else:
        m.bar(f, -half, half, 0, 0.62, depth - 0.14, depth, rail, back=True)
        m.bar(f, -half, half, 1.02, 1.08, depth - 0.1, depth - 0.04, INOX, back=True)
        for n in range(int(half * 2 / 0.9)):
            u = -half + 0.45 + n * 0.9
            m.bar(f, u - 0.02, u + 0.02, 0.62, 1.02, depth - 0.09, depth - 0.05, INOX, back=True)
    marks = [bays[0] - gap] + [b + gap for b in bays]
    for n, u in enumerate(marks):
        if not ends and n in (0, len(marks) - 1):
            continue
        u = max(-half + 0.05, min(half - 0.05, u))
        m.bar(f, u - 0.04, u + 0.04, 0, floor - 0.18, 0, depth - 0.1, STONE, under=False)
    for j, u in enumerate(bays):
        lived_in(m, f, u, depth, gap, (seed * 7 + j * 3) % 5)


BLOSSOM = Finish("leaves", 0xE9B7C6)


def japan_danchi(s):
    """A public housing slab of cast concrete, painted white. As wide as its
    lot, so an estate joins up into long blocks. The end wall shows its number."""
    floor, base = 2.8, 0.75
    s.heights(base, floor)
    # A finger short of the lot, for the joint between two blocks.
    w, d, y = 15.84, 7.8, 1.9
    wall, rail = Finish("concrete", 0xE9E6DB), Finish("concrete", 0xDDE2DE)
    body = rect(0, y, w, d)
    inside = lambda m, high: m.core(0, y, w - 0.9, d - 0.9, 0, high)
    m = s.base()
    m.yard(0, 0, 15.98, 15.0, Finish("concrete", 0xAFADA5), 0.06)
    inside(m, base)
    for f in edges(body):
        m.wall(f, -f.half, f.half, 0, base, BLOCK)
        for u in spread(5, f.half):
            m.bar(f, u - 0.3, u + 0.3, 0.25, 0.5, 0, 0.02, BLACK)
    front, right, back, left = edges(body)
    for u in (-5.3, 5.3):
        # Stair doors on the shady side.
        m.bar(back, u - 1.3, u + 1.3, 2.35, 2.5, 0, 1.3, STONE, back=True)
        m.steps(back.moved(n=0.05), u, 1.8, 0.6, 3, 0.3, GREY_STONE)
    m.box(-4.9, -5.8, 2.0, 5.4, 1.7, 0.08, Finish("corrugated", 0x7FA59A))
    for x in (-7.4, -4.9, -2.4):
        m.post(x, -5.2, 0, 2.0, 0.08, INOX)
    cycles(m, -7.0, -6.2, 6)
    tree(m, 1.6, -5.4, 3.3, 1.3, BLOSSOM)
    tree(m, 6.0, -5.3, 3.5, 1.35, BLOSSOM)
    # A slide and a sand pit.
    m.box(3.8, -6.0, 0, 1.9, 1.9, 0.16, BLOCK, Finish("gravel", 0xD9C79A))
    m.tube([(3.2, -4.3, 0), (3.2, -4.3, 1.5), (3.7, -4.6, 1.6), (4.4, -5.4, 0.3)], 0.07, TONES[0], 5)
    m.hedge(-0.3, -7.2, 1.6, 0.5, 0.7)
    for k, m in s.floors(4):
        inside(m, floor)
        front, right, back, left = edges(body)
        balcony_floor(m, front, floor, spread(5, front.half), wall, rail, "panel", 1.35, k)
        with m.facade(back, 0, floor, wall) as g:
            for u in (-7.0, -3.6, -1.6, 1.6, 3.6, 7.0):
                g.window(u, 0.95, Window(1.25, 1.15, cols=2, frame=INOX, sill=STONE))
            for u in (-5.3, 5.3):
                g.window(u, 1.35, Window(1.5, 1.0, cols=3, frame=BLACK, sill=None))
        for u in (-6.1, -4.5, 4.5, 6.1):
            m.bar(back, u - 0.09, u + 0.09, 0, floor, 0, 0.22, wall, under=False)
        for u in (-2.6, 2.6):
            downpipe(m, back, u, floor)
            m.bar(back, u + 0.3, u + 0.62, 0.7, 1.3, 0, 0.24, Finish("smooth", 0xD6D9D4))
        for u in (-0.3, 0.3):
            unit(m, back, u * 3, 0.1)
        for f in (right, left):
            flank(m, f, floor, wall, STONE, (-2.6, 2.6) if f is right else (2.6, -2.6), out=0.07)
    m = s.top()
    front, right, back, left = edges(body)
    m.bar(front, -w / 2, w / 2, -0.15, 0, 0, 1.35, STONE)
    m.flat_roof(body, 0, wall, 0.7, STONE, Finish("concrete", 0x9C9B94), 0.2)
    m.far.append(("wall", 0, y, w, d, 0, 0.7))
    z = 0.15
    for x in (-5.3, 5.3):
        m.penthouse(x, y + 1.9, z, 2.6, 3.0, 2.3, wall)
    m.lathe(0, y + 1.4, [(1.1, z + 0.5), (1.1, z + 2.0), (0.6, z + 2.35), (0, z + 2.4)], Finish("smooth", 0xD5DCDC), 16)
    m.box(0, y + 1.4, z, 2.4, 2.4, 0.5, BLOCK)
    aerial(m, 7.2, y + 2.4, z)
    aerial(m, -2.6, y + 2.4, z)
    for k in range(6):
        m.box(-6.4 + k * 2.5, y - 2.2, z, 0.5, 0.5, 0.35, BLOCK)
    # The number of the block, painted on both ends.
    ink = Finish("smooth", 0x3C6E8F)
    for f in (right, left):
        glyph(m, f, 0.3 if f is right else -0.3, -3.2, 2.2, ink, 0.0)


def japan_mansion(s):
    """Mid-rise flats clad in small tiles: three homes a floor and a lift tower
    of darker tiles beside them."""
    floor, base = 2.95, 3.6
    s.heights(base, floor)
    tiles, dark = Finish("ceramic.wall", 0xFFFFFF), Finish("ceramic", 0x5B4A42)
    homes, shaft = rect(-1.5, 1.6, 11.6, 9.4), rect(5.75, 0.6, 2.9, 8.6)
    slit = Window(0.5, 1.9, cols=1, frame=BLACK, sill=None)

    def inside(m, high):
        m.core(-1.5, 1.6, 10.7, 8.5, 0, high)
        m.core(5.6, 0.6, 2.2, 7.7, 0, high, 0.35)

    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.6, 15.0, Finish("paving", 0xB0ADA5), 0.1)
    for i, f in enumerate(edges(homes)):
        with m.facade(f, 0, base, Finish("stone", 0x77716A)) as g:
            if i == 0:
                for u in spread(3, f.half, 0.3):
                    g.shopfront(u, 0.12, 2.9, 2.6, BLACK, 3, door=1)
            elif i == 2:
                g.row(spread(4, f.half, 0.6), 1.2, Window(1.1, 1.0, cols=2, frame=INOX, sill=None))
    front = edges(homes)[0]
    sign(m, front, -2.0, 2.85, 6.6, 0.6, dark, STONE, 0.14)
    for i, f in enumerate(edges(shaft)):
        with m.facade(f, 0, base, dark) as g:
            if i == 0:
                g.door(0, 0.12, 1.7, 2.5, INOX, leaves=2, glazed=True)
    hall = edges(shaft)[0]
    m.bar(hall, -1.7, 1.7, 2.8, 2.98, 0, 1.6, BLACK)
    m.bar(hall, 1.05, 1.35, 0.9, 1.5, 0, 0.12, INOX)
    m.planter(5.6, -6.1, 0.1, 2.6, 0.9, 0.5, BLOCK)
    m.planter(-6.4, -6.2, 0.1, 1.6, 0.9, 0.5, BLOCK)
    vending(m, 2.9, -4.4, MACHINE[1])
    cycles(m, -4.6, -6.6, 5)
    tree(m, 6.4, -4.6, 3.4, 0.8, HEDGE)
    for k, m in s.floors(4):
        inside(m, floor)
        front, right, back, left = edges(homes)
        balcony_floor(m, front, floor, spread(3, front.half), tiles, tiles, "solid", 1.4, k + 1)
        with m.facade(left, 0, floor, tiles) as g:
            g.row([-2.4, 1.6], 0.95, Window(1.1, 1.25, cols=2, frame=INOX, sill=STONE))
        with m.facade(right, 0, floor, tiles) as g:
            g.window(3.4, 1.0, Window(0.8, 1.1, cols=1, frame=INOX, sill=None))
        # The way in to each home runs along the back.
        with m.facade(back, 0, floor, tiles) as g:
            for n, u in enumerate(spread(3, back.half)):
                g.door(u - 0.9, 0.05, 0.95, 2.1, [Finish("smooth", 0x6A4A3A), Finish("smooth", 0x3E5563)][(n + k) % 2])
                g.window(u + 0.7, 0.95, Window(1.2, 1.1, cols=2, frame=INOX, sill=None))
                grille(m, back, u + 0.7, 0.9, 1.3, 1.2, INOX, 0.02)
        m.bar(back, -back.half, back.half, -0.15, 0.0, 0, 1.25, STONE)
        m.bar(back, -back.half, back.half, 0.0, 1.05, 1.12, 1.25, tiles, back=True)
        for i, f in enumerate(edges(shaft)):
            with m.facade(f, 0, floor, dark) as g:
                if i == 0:
                    g.row([-0.75, 0.75], 0.55, slit)
                elif i == 1:
                    g.row([-2.6, 0.0, 2.6], 0.55, slit)
        m.band(shaft, -0.05, Finish("smooth", 0x7E6A5E), 0.04, 0.1)
        downpipe(m, left, 3.6, floor)
        for u in (-front.half + 0.2, front.half - 0.2):
            m.bar(front, u - 0.2, u + 0.2, 0, floor, 0, 1.46, tiles, under=False)
    m = s.top()
    front = edges(homes)[0]
    m.bar(front, -front.half, front.half, -0.16, 0.9, 0, 1.46, tiles)
    m.flat_roof(homes, 0, tiles, 0.9, STONE, DECK, 0.22)
    m.far.append(("wall", -1.5, 1.6, 11.6, 9.4, 0, 0.9))
    # The lift tower stands above the homes under a thin lid.
    for f in edges(shaft):
        m.wall(f, -f.half, f.half, 0, 3.4, dark)
    m.slab(offset(shaft, 0.35), 3.4, 3.6, BLACK, DECK, BLACK)
    m.far.append(("wall", 5.75, 0.6, 2.9, 8.6, 0, 3.5))
    glyph(m, edges(shaft)[0], 0, 1.5, 1.4, STONE, 0.02)
    m.box(-4.4, 3.4, 0.15, 2.4, 2.4, 0.5, BLOCK)
    m.box(-4.4, 3.4, 0.65, 2.1, 2.1, 1.7, Finish("smooth", 0xDDE3E0))
    m.solar(0.2, 2.6, 0.15, 4, 2)
    aerial(m, 2.9, 5.0, 0.15)


def japan_concrete(s):
    """An architect's flats of bare concrete: two shifted volumes, deep square
    windows, cedar screens and a spiral stair of black steel."""
    floor, base = 3.0, 3.3
    s.heights(base, floor)
    raw, cedar = Finish("concrete", 0xBDBBB4), Finish("wood", 0x9A6238)
    a, b = rect(-3.0, 1.3, 7.6, 10.4), rect(3.0, 2.6, 4.4, 8.4)
    big = Window(2.5, 2.2, cols=2, frame=BLACK, sill=None, inset=0.4)

    def inside(m, high):
        m.core(-3.0, 1.3, 6.4, 9.2, 0, high, 0.6)
        m.core(3.0, 2.6, 3.4, 7.4, 0, high, 0.5)

    def joints(m, f, high):
        # Board marks and the holes left by the formwork's ties.
        for u in spread(max(2, round(f.half / 0.9)), f.half):
            for v in (0.45, high - 0.55):
                m.bar(f, u - 0.03, u + 0.03, v, v + 0.06, 0, 0.004, Finish("smooth", 0x6C6B67), ends=False, under=False)

    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.2, 15.0, Finish("gravel", 0xA9A7A0), 0.08)
    m.box(0.8, -5.6, 0, 1.8, 4.0, 0.12, BLOCK)
    for i, f in enumerate(edges(a)):
        with m.facade(f, 0, base, raw) as g:
            if i == 0:
                g.shopfront(-0.4, 0.12, 5.8, 2.7, BLACK, 4, door=3)
            elif i == 3:
                g.window(1.0, 2.0, Window(5.0, 0.7, cols=4, frame=BLACK, sill=None))
    for i, f in enumerate(edges(b)):
        with m.facade(f, 0, base, raw) as g:
            if i == 0:
                g.door(-1.1, 0.12, 1.2, 2.5, cedar)
        joints(m, f, base)
    lattice(m, edges(b)[0], -0.3, 2.0, 0.12, base - 0.2, cedar, 0.02, 0.15)
    tree(m, 5.6, -4.6, 4.4, 1.25, Finish("leaves", 0x7E9A4A))
    for x, r in ((4.2, 0.4), (6.7, 0.45), (-6.9, 0.4)):
        m.blob(x, -5.6, r * 0.7, r, SHRUB, 0.8)
    sx, sy = 6.35, 2.2
    for k, m in s.floors(3):
        inside(m, floor)
        for i, f in enumerate(edges(a)):
            with m.facade(f, 0, floor, raw) as g:
                if i == 0:
                    g.window([-1.9, 1.9, -1.9][k], 0.35, big)
                    g.window([1.9, -1.9, 1.7][k], 0.35, big.but(w=2.5 if k < 2 else 3.0))
                elif i == 3:
                    g.window([-2.6, 2.4, 0.0][k], 0.9, Window(1.6, 1.4, cols=1, frame=BLACK, sill=None, inset=0.3))
                elif i == 2:
                    g.row([-2.0, 1.6], 0.9, Window(1.3, 1.3, cols=2, frame=BLACK, sill=None))
            joints(m, f, floor)
        front = edges(a)[0]
        # A screen of cedar slides over one of the two windows.
        u = [1.9, -1.9, -1.9][k]
        lattice(m, front, u - 1.3, u + (0.4 if k == 1 else 1.3), 0.3, 2.65, cedar, 0.04, 0.14, 1, 0.07)
        m.bar(front, -3.5, 3.5, 2.66, 2.74, 0, 0.12, BLACK)
        m.bar(front, -3.5, 3.5, 0.2, 0.27, 0, 0.12, BLACK)
        for i, f in enumerate(edges(b)):
            with m.facade(f, 0, floor, raw) as g:
                if i == 0:
                    g.door(0.0, 0.1, 3.2, 2.35, BLACK, leaves=2, glazed=True)
                elif i == 1:
                    g.window([-2.4, -2.0, -2.8][k], 0.1, Window(0.9, 2.2, cols=1, frame=BLACK, sill=None))
                elif i == 2:
                    g.window(0, 0.95, Window(1.3, 1.2, cols=2, frame=BLACK, sill=None))
            joints(m, f, floor)
        deck = edges(b)[0]
        m.bar(deck, -2.2, 2.2, -0.2, 0, 0, 1.5, raw)
        rail = [deck.at(p, 0, q) for p, q in ((-2.1, 1.4), (2.1, 1.4), (2.1, 0.05))]
        m.railing([(p.x, p.y) for p in rail], 0, "bars", BLACK, 1.05)
        pots(m, deck, (-1.7, 1.7) if k else (1.6,), 0.0, 1.0, 0.24)
        unit(m, edges(b)[2], -1.4, 0.1)
        # One turn of the stair.
        steps = 14
        m.cylinder(sx, sy, 0, floor, 0.09, BLACK, 8)
        for n in range(steps):
            t, q = (2 * math.pi * c / steps + math.pi for c in (n, n + 1))
            z = floor * (n + 1) / steps
            wedge = [(sx, sy), (sx + 1.15 * math.cos(t), sy + 1.15 * math.sin(t)), (sx + 1.15 * math.cos(q), sy + 1.15 * math.sin(q))]
            m.slab(wedge, z - 0.05, z, BLACK, BLACK, BLACK)
        m.tube([(sx + 1.15 * math.cos(2 * math.pi * n / steps + math.pi), sy + 1.15 * math.sin(2 * math.pi * n / steps + math.pi), floor * n / steps + 1.0) for n in range(steps + 1)], 0.035, BLACK, 4)
        m.box(5.35, sy, -0.06, 0.5, 0.9, 0.06, BLACK)
    m = s.top()
    m.flat_roof(a, 0, raw, 0.55, raw, DECK, 0.3)
    m.flat_roof(b, 0, raw, 0.55, raw, Finish("wood", 0x9A7A58), 0.3)
    m.far.append(("wall", -3.0, 1.3, 7.6, 10.4, 0, 0.5))
    # A glazed room at the back of the roof, with its own small garden.
    room = rect(-3.4, 3.6, 5.6, 4.8)
    m.core(-3.4, 3.6, 4.9, 4.1, 0, 2.7, 0.3)
    for i, f in enumerate(edges(room)):
        if i in (0, 1):
            m.glazing(f, -f.half, f.half, 0.15, 2.6, 0, round(f.half * 2 / 1.4), 1, BLACK)
        else:
            m.wall(f, -f.half, f.half, 0.15, 2.6, raw)
    m.slab(offset(room, 0.7), 2.6, 2.85, raw, DECK, cedar)
    m.planter(-3.2, -2.9, 0.15, 5.6, 0.9, 0.45, BLOCK)
    tree(m, 3.6, 4.6, 2.6, 0.9, HEDGE, 0.15)
    m.cylinder(sx, sy, 0, 0.9, 0.09, BLACK, 8)


def japan_tower(s):
    """A slender apartment tower in brown tiles with glass balconies and an
    outdoor steel stair."""
    floor, base = 2.95, 3.8
    s.heights(base, floor)
    w, d, y = 12.4, 9.8, 1.3
    body = rect(-0.9, y, w, d)
    brown, pale = Finish("ceramic.wall", 0xFFFFFF), Finish("ceramic", 0xE6DFD0)
    inside = lambda m, high: m.core(-0.9, y, w - 0.9, d - 0.9, 0, high)
    m = s.base()
    inside(m, base)
    m.yard(0, 0, 15.4, 14.8, Finish("paving", 0xB0ADA5), 0.1)
    front, right, back, left = edges(body)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, Finish("stone", 0x6F6A66)) as g:
            if i == 0:
                g.shopfront(-3.4, 0.12, 4.2, 2.6, BLACK, 4, door=3)
                g.door(1.0, 0.12, 2.0, 2.5, INOX, leaves=2, glazed=True)
                g.shopfront(4.2, 0.12, 2.6, 2.6, BLACK, 2)
    sign(m, front, -3.4, 2.85, 4.4, 0.75, TONES[3], out=0.14)
    m.bar(front, -0.2, 2.2, 2.75, 2.95, 0, 1.3, BLACK)
    vending(m, 6.4, -4.4, MACHINE[0])
    vending(m, 7.3, -4.4, MACHINE[2])
    for x in (-6.4, -4.6, 3.2):
        m.planter(x, -6.6, 0.1, 1.5, 0.7, 0.45, BLOCK)
    stair = Finish("smooth", 0x8E9A9C)
    for k, m in s.floors(4):
        inside(m, floor)
        front, right, back, left = edges(body)
        balcony_floor(m, front, floor, spread(4, front.half), pale, STONE, "glass", 1.3, k + 2)
        for f in (left, right):
            with m.facade(f, 0, floor, brown) as g:
                g.row([-1.6, 2.2] if f is right else [-2.4, 0.2, 2.8], 0.95, Window(0.9, 1.15, cols=2, frame=INOX, sill=None))
        with m.facade(back, 0, floor, brown) as g:
            g.row(spread(5, back.half, 0.4), 0.95, Window(1.2, 1.2, cols=2, frame=INOX, sill=STONE))
        for u in (-3.6, 1.2):
            unit(m, back, u, 0.1)
            downpipe(m, back, u + 0.7, floor)
        for u in (-front.half + 0.3, front.half - 0.3):
            m.bar(front, u - 0.3, u + 0.3, 0, floor, 0, 1.42, brown, under=False)
        m.band(body, -0.06, Finish("ceramic", 0x5E4438), 0.03, 0.12)
        # Two flights of the stair to each floor, so every floor is alike.
        half = floor / 2
        for q, (lo, turn) in enumerate(((0.0, 1), (half, -1))):
            n = 0.08 + q * 0.72
            x0, x1 = 0.2 - 1.45 * turn, 0.2 + 1.45 * turn
            for e in (n, n + 0.66):
                m.tube([right.at(x0, lo, e), right.at(x1, lo + half, e)], 0.045, stair, 4)
            for i in range(7):
                t = (i + 0.5) / 7
                x, v = x0 + (x1 - x0) * t, lo + half * t
                m.bar(right, x - 0.13, x + 0.13, v, v + 0.04, n, n + 0.66, stair, ends=False)
            m.tube([right.at(x0, lo + 0.95, n + 0.66), right.at(x1, lo + half + 0.95, n + 0.66)], 0.028, stair, 4)
            m.bar(right, *sorted((x1, x1 + 0.7 * turn)), lo + half - 0.08, lo + half, 0.05, 1.5, stair, back=True)
        for u in (-1.95, 2.35):
            for e in (0.08, 1.46):
                p = right.at(u, 0, e)
                m.post(p.x, p.y, 0, floor, 0.09, stair)
    m = s.top()
    front = edges(body)[0]
    m.bar(front, -w / 2, w / 2, -0.18, 0, 0, 1.42, STONE)
    m.flat_roof(body, 0, brown, 0.9, STONE, DECK, 0.22)
    m.far.append(("wall", -0.9, y, w, d, 0, 0.9))
    m.penthouse(1.6, y + 1.8, 0.15, 4.0, 3.4, 2.9, brown)
    m.box(-4.0, y + 2.0, 0.15, 2.8, 2.8, 0.6, BLOCK)
    m.box(-4.0, y + 2.0, 0.75, 2.4, 2.4, 2.0, Finish("smooth", 0xDDE3E0))
    for k in range(5):
        m.cylinder(1.6, y + 1.8, 3.15 + k, 4.15 + k, 0.1 - k * 0.012, TONES[0] if k % 2 == 0 else STONE, 8)
    m.cooler(-1.6, y + 3.2, 0.15)


def japan_highrise(s):
    """A tower mansion: cut corners, white decks round every floor and a crown
    of steel around the landing pad on its roof."""
    s.cladding = "panel"
    floor, base = 3.15, 5.2
    s.heights(base, floor)
    y = 0.4
    cut = lambda size, c: [(-size + c, y - size), (size - c, y - size), (size, y - size + c), (size, y + size - c), (size - c, y + size), (-size + c, y + size), (-size, y + size - c), (-size, y - size + c)]
    body, deck = cut(5.6, 2.0), cut(6.9, 2.35)
    tile, white = Finish("ceramic.wall", 0xFFFFFF), Finish("smooth", 0xF1F0EA)
    inside = lambda m, high: m.core(0, y, 10.0, 7.2, 0, high, 0.6)

    def heart(m, high):
        inside(m, high)
        m.slab(rect(0, y, 7.2, 10.0), 0, high, INSIDE, INSIDE)

    m = s.base()
    heart(m, base)
    m.yard(0, 0, 15.8, 15.6, Finish("paving", 0xBDBAB2), 0.1)
    for f in edges(cut(5.4, 1.9)):
        m.glazing(f, -f.half, f.half, 0.1, base - 0.5, 0, max(1, round(f.half * 2 / 1.3)), 2, BLACK, 0.08, 0.08)
    for a, b in cut(6.5, 2.2):
        m.box(a, b, 0, 0.6, 0.6, base - 0.4, Finish("stone", 0x8C857C))
    m.slab(deck, base - 0.5, base - 0.18, white, None, Finish("wood", 0xA97C50))
    front = Frame((0, y - 6.9, 0), 0)
    m.bar(front, -2.2, 2.2, 3.0, 3.22, -1.2, 0.35, BLACK, back=True)
    for x in (-5.8, 5.8):
        tree(m, x, -6.4, 3.8, 0.95)
        m.planter(x * 0.62, -7.0, 0.1, 1.7, 0.8, 0.5, BLOCK)
    for k, m in s.floors(3):
        heart(m, floor)
        for i, f in enumerate(edges(body)):
            wide = i % 2 == 0
            if wide:
                n = 4
                bays = spread(n, f.half)
                with m.facade(f, 0, floor, tile) as g:
                    for j, u in enumerate(bays):
                        if (j + k + i) % 4 != 3:
                            g.door(u, 0.1, 1.45, 2.4, BLACK, leaves=2, glazed=True)
                        else:
                            g.window(u, 0.9, Window(1.1, 1.5, cols=1, frame=BLACK, sill=None))
            else:
                m.glazing(f, -f.half, f.half, 0.1, floor - 0.35, 0, 2, 1, BLACK, 0.07, 0.06, rooms=1)
        m.slab(deck, -0.22, 0.0, white, Finish("smooth", 0xC9C6BC), white)
        path = offset(deck, -0.07)
        m.railing([*path, path[0]], 0.0, "glass", INOX, 1.1)
        for i, f in enumerate(edges(deck)):
            if i % 2 == 0:
                # Thin blades part the neighbours' decks.
                for u in (-0.05, (-1) ** k * 2.3):
                    m.bar(f, u - 0.04, u + 0.04, 0, floor - 0.22, -1.25, -0.12, Finish("smooth", 0xDDE3E2), back=True, under=False)
                if (i // 2 + k) % 2 == 0:
                    pots(m, f, (1.4, 1.9, -2.6), 0.0, -0.45, 0.22)
                else:
                    unit(m, f, -1.7, 0.02, -1.15)
        for a, b in cut(6.5, 2.2):
            m.box(a, b, 0, 0.42, 0.42, floor - 0.22, white)
    m = s.top()
    m.core(0, y, 9.0, 6.4, 0, 2.9, 0.6)
    m.slab(deck, -0.22, 0.12, white, DECK, white)
    for f in edges(cut(5.0, 1.8)):
        m.wall(f, -f.half, f.half, 0.1, 2.9, Finish("corrugated", 0x8F999D))
    m.slab(cut(5.2, 1.9), 2.9, 3.1, white, DECK, white)
    # The crown: posts and two rings of steel.
    for a, b in cut(6.5, 2.2):
        m.box(a, b, 0.1, 0.34, 0.34, 4.9, white)
    m.ring(cut(6.5, 2.2), [(-0.2, 4.6), (0.22, 4.6), (0.22, 5.1), (-0.2, 5.1), (-0.2, 4.6)], white)
    m.ring(cut(6.5, 2.2), [(-0.12, 2.6), (0.12, 2.6), (0.12, 2.8), (-0.12, 2.8), (-0.12, 2.6)], white)
    m.far.append(("wall", 0, y, 12.6, 12.6, 4.4, 5.0))
    m.cylinder(0, y, 3.1, 3.5, 3.4, BLOCK, 24, Finish("smooth", 0x5E7F6D))
    ring = [2 * math.pi * k / 24 for k in range(25)]
    for p, q in zip(ring, ring[1:]):
        m.face([(r * math.cos(t), y + r * math.sin(t), 3.53) for r, t in ((2.6, p), (2.9, p), (2.9, q), (2.6, q))], STONE)
    for a, b, c, e in ((-0.9, -1.2, -0.6, 1.2), (0.6, -1.2, 0.9, 1.2), (-0.6, -0.15, 0.6, 0.15)):
        m.face([(a, y + b, 3.54), (c, y + b, 3.54), (c, y + e, 3.54), (a, y + e, 3.54)], STONE)


def japan_shop(m):
    """A noodle shop: curtain, red lanterns, drinks machines, a flat above."""
    w, d, y, one, two = 11.4, 8.8, 1.7, 3.5, 6.5
    m.yard(0, 0, 14.4, 14.6, Finish("paving", 0xA9A79F), 0.08)
    body = rect(-0.6, y, w, d)
    m.core(-0.6, y, w - 0.9, d - 0.9, 0, two)
    front, right, back, left = edges(body)
    with m.facade(front, 0, one, CEDAR) as g:
        g.door(-3.6, 0.1, 2.0, 2.2, HINOKI, leaves=2, glazed=True)
        g.window(-0.6, 1.0, Window(2.6, 1.4, cols=4, rows=1, frame=HINOKI, sill=HINOKI))
        g.shopfront(3.7, 0.1, 3.2, 2.3, BLACK, 3)
    lattice(m, front, -1.9, 0.7, 1.0, 2.4, HINOKI, 0.0, 0.2)
    noren(m, front, -3.6, 2.45, 2.2, Finish("smooth", 0x2B3F66), 0.8, 0.3)
    m.shed((-0.6, y - d / 2 - 0.55, w, 1.1), 2.65, 3.1, KAWARA, CEDAR, 0.15, CEDAR, 0.12)
    sign(m, front.moved(n=0.05), -1.4, 3.35, 7.6, 1.0, RED, STONE, 0.22)
    sign(m, front.moved(n=0.05), 4.3, 3.35, 2.4, 1.0, TONES[1], BLACK, 0.22)
    for k in range(5):
        p = front.at(-1.9 + k * 0.75, 0, 1.25)
        lantern(m, p.x, p.y, 2.55, 0.23, TONES[0], 1.35)
    pane = Window(1.7, 1.25, cols=2, frame=INOX, sill=None)
    for i, f in enumerate(edges(body)):
        wall = Finish("plaster.wall")
        if i:
            with m.facade(f, 0, one, wall) as g:
                g.row(spread(2, f.half, 0.8), 1.3, pane.but(w=1.1, h=0.9))
        with m.facade(f, one, two, wall) as g:
            if i == 0:
                g.door(-3.0, one + 0.95, 2.4, 1.9, INOX, leaves=2, glazed=True)
                g.row([0.4, 3.6], one + 1.35, pane)
            else:
                g.row(spread(2, f.half, 0.8), one + 1.2, pane.but(w=1.2))
    m.balcony(front, -3.0, one + 0.95, 3.6, 0.95, "bars", STONE, INOX, 0.12)
    futon(m, front, -3.8, one + 2.0, 0.92, STONE)
    unit(m, front, 1.95, one + 1.1)
    m.gable(-0.6, y, w, d, two, 2.5, KAWARA, Finish("plaster.wall"), over=0.6, verge=0.4, trim=CEDAR)
    blade(m, front, 5.45, 3.9, 3.0, STONE, 1.05, RED, 0.2)
    vending(m, 6.0, -2.55, MACHINE[0])
    vending(m, 6.0 + 1.05, -2.55, MACHINE[1])
    m.lathe(-6.3, -3.6, [(0.3, 0.08), (0.34, 0.6), (0.28, 0.95), (0, 0.95)], CEDAR, 10)
    m.box(-0.6, -4.7, 0.08, 1.6, 0.4, 0.42, HINOKI)
    m.box(1.6, -4.7, 0.08, 1.6, 0.4, 0.42, HINOKI)
    # A menu flag at the kerb.
    for k, x in enumerate((-6.6, -5.6)):
        m.tube([(x, -6.4, 0), (x, -6.4, 2.7)], 0.03, INOX, 6)
        m.tube([(x - 0.05, -6.4, 2.62), (x + 0.64, -6.4, 2.62)], 0.014, INOX, 4)
        flag = Frame((x, -6.4, 0), 0)
        m.cloth(flag, 0, 0.6, 0.8, 2.61, TONES[0] if k else TONES[1], "banner")
        for j in range(3):
            cloth_glyph(m, flag, 0.33, 2.05 - j * 0.55, 0.38, STONE if k else RED, (0, 2.61))
    pots(m, front, (-5.4, 1.2), 0.08, 0.6, 0.26)


def japan_hall(m):
    """Two thin buildings of bars and offices, hung with signs on every floor."""
    d, y = 11.2, 1.0
    m.yard(0, 0, 15.6, 15.2, Finish("paving", 0xA5A39C), 0.1)
    plots = [
        (-3.75, 6.9, 7, 3.35, Finish("ceramic", 0xD9D3C6), Finish("smooth", 0x3A4348)),
        (3.55, 7.2, 5, 3.45, Finish("concrete", 0xA9A9A4), Finish("smooth", 0x7F8A8E)),
    ]
    for i, (x, w, floors, floor, wall, bar) in enumerate(plots):
        top = floors * floor + 0.6
        body = rect(x, y, w, d)
        front, right, back, left = edges(body)
        m.core(x, y, w - 0.8, d - 0.9, 0, top)
        with m.facade(front, 0, floor + 0.6, Finish("stone", 0x55524F)) as g:
            g.shopfront(-0.9 if i == 0 else 0.9, 0.12, 4.4, 2.9, BLACK, 4, door=1)
            g.door(2.4 if i == 0 else -2.6, 0.12, 1.2, 2.4, INOX, glazed=True)
        sign(m, front, -0.9 if i == 0 else 0.9, 3.05, 4.6, 0.85, TONES[4 if i else 0], out=0.3)
        for k in range(1, floors):
            v = 0.6 + k * floor
            with m.facade(front, v, v + floor, wall) as g:
                g.hole(-0.5 if i == 0 else 0.4, v + 0.75, w - 2.4, 2.1)
            c = -0.5 if i == 0 else 0.4
            m.glazing(front, c - (w - 2.4) / 2, c + (w - 2.4) / 2, v + 0.75, v + 2.85, -0.12, 4, 1, bar, 0.07, 0.06, 2)
            if (k + i) % 3 != 2:
                # Letters stuck to the panes.
                for n in range(4):
                    glyph(m, front, c - 1.5 + n * 1.0, v + 1.35, 0.7, TONES[(k + i * 3) % 6], -0.05)
            m.bar(front, -w / 2, w / 2, v - 0.1, v + 0.12, 0, 0.12, bar)
        for f in (right, left, back):
            floors_of(m, f, 0, 1, floor + 0.6, wall, [], None)
            floors_of(m, f, floor + 0.6, floors - 1, floor, wall, spread(3, f.half, 0.8), Window(1.1, 1.3, cols=2, frame=INOX, sill=None))
        m.flat_roof(body, top, wall, 0.9, STONE, Finish("concrete", 0x9C9B94), 0.2)
        z = top + 0.15
        m.penthouse(x + 1.0, y + 2.6, z, 2.8, 3.4, 2.5, wall)
        for k in range(3):
            m.cooler(x - 2.0, y + 1.0 + k * 1.3, z, 1.0, 0.9, 1.2)
        # One sign for each floor, in a tall frame beside the windows.
        edge = 2.85 if i == 0 else -3.0
        for k in range(1, floors):
            v = 0.6 + k * floor
            tone = TONES[(k * 2 + i) % 6]
            m.bar(front, edge - 0.14, edge + 0.14, v + 0.1, v + floor - 0.15, 0.1, 1.5, tone, back=True)
            for s in (-1, 1):
                side = Frame(front.at(edge + s * 0.14, 0, 0.8), front.degrees + 90 * s)
                for n in range(2):
                    glyph(m, side, 0, v + 0.45 + n * 1.3, 0.95, STONE if (k * 2 + i) % 6 != 1 else RED, 0)
    # A billboard on the lower roof.
    front = edges(rect(3.55, y, 7.2, d))[0]
    z = 5 * 3.45 + 0.75
    for u in (-3.0, 0.0, 3.0):
        m.bar(front, u - 0.06, u + 0.06, z, z + 4.6, -1.3, -1.18, STEEL, back=True)
    sign(m, front.moved(n=-1.18), 0, z + 1.4, 6.8, 3.2, TONES[2], TONES[1], 0.2)
    vending(m, 7.0, -5.1, MACHINE[1])
    vending(m, 5.9, -5.1, MACHINE[0])
    for x in (-6.4, -5.4):
        m.box(x, -5.9, 0.1, 0.7, 0.5, 1.0, TONES[1] if x < -6 else TONES[3])


def japan_prefab(m):
    """A maker's house of the 2000s: two sidings, one slope, panels on top."""
    m.yard(0, 0, 15.0, 14.8, Finish("paving", 0xB3AFA5), 0.06)
    m.box(-5.0, -3.6, 0, 4.6, 7.0, 0.1, Finish("leaves", 0x6F9A44))
    light, dark = Finish("wood.wall", 0xFFFFFF), Finish("wood", 0x4A4541)
    x, y, w, d, one, top = 0.4, 1.8, 10.4, 7.8, 2.9, 5.9
    body = rect(x, y, w, d)
    m.core(x, y, w - 0.9, d - 0.9, 0, top)
    front, right, back, left = edges(body)
    slot = Window(0.55, 1.5, cols=1, frame=BLACK, sill=None)
    for i, f in enumerate(edges(body)):
        m.wall(f, -f.half, f.half, 0, 0.4, BLOCK)
        for k, (a, b) in enumerate(((0.4, one), (one, top))):
            split = 0.8 if i == 0 else None
            parts = [(-f.half, split, light), (split, f.half, dark)] if i == 0 else [(-f.half, f.half, light if i != 1 else dark)]
            for u0, u1, wall in parts:
                with m.facade(f, a, b, wall, u0, u1) as g:
                    if i == 0 and wall is light:
                        g.door(-2.4, a + 0.05 if k == 0 else a + 0.15, 3.0, 2.1, BLACK, leaves=2, glazed=True)
                    elif i == 0:
                        if k == 0:
                            g.door(1.9, 0.42, 1.1, 2.2, Finish("wood", 0x8A5A38))
                        g.row([3.4, 4.3], a + (0.75 if k == 0 else 0.85), slot)
                        if k:
                            g.window(1.9, a + 0.85, slot)
                    else:
                        g.row(spread(3, f.half, 0.5), a + 1.0, Window(0.9, 0.9, cols=1, frame=BLACK, sill=None))
    m.balcony(front, -2.4, one + 0.12, 4.6, 1.3, "solid", light, light, 0.16)
    futon(m, front, -3.4, one + 1.18, 1.3, STONE)
    laundry(m, front, -2.6, -0.4, one + 2.2, 0.85)
    m.bar(front, 1.0, 3.0, 2.75, 2.92, 0, 1.4, BLACK)
    m.post(front.at(2.85, 0, 1.3).x, front.at(2.85, 0, 1.3).y, 0, 2.75, 0.1, BLACK)
    m.steps(front, 1.9, 1.6, 0.4, 2, 0.35, GREY_STONE)
    # One slope toward the sun, covered with panels.
    rise = 1.9
    m.shed((x, y, w, d), top, top + rise, Finish("seam", 0x4D555A), light, 0.5, BLACK, 0.16)
    m.far.append(("roof", x, y, w * 0.9, d * 0.6, top, top + rise * 0.6))
    slope = rise / d
    for a in range(6):
        for b in range(3):
            px, py = x - 3.9 + a * 1.32, y - 2.6 + b * 1.75
            at = lambda s, t: Vector((px + s, py + t, top + (py + t - y + d / 2) * slope + 0.3))
            q = [at(0, 0), at(1.24, 0), at(1.24, 1.66), at(0, 1.66)]
            m.face(q, SOLAR, [(0, 0), (1, 0), (1, 1), (0, 1)])
            m.face([p - UP * 0.08 for p in q], STEEL)
    unit(m, right, 1.8, 0.1)
    m.box(front.at(4.6, 0, 0.4).x, front.at(4.6, 0, 0.4).y, 0.06, 0.6, 0.5, 1.7, STONE)
    # A low screen, a post box and the family car.
    for k in range(9):
        m.box(-7.2 + k * 0.32, -6.9, 0, 0.14, 0.14, 1.5, Finish("wood", 0x8A5A38))
    m.box(-2.6, -6.9, 0, 1.5, 0.22, 1.5, BLOCK)
    m.box(-2.6, -7.05, 0.95, 0.42, 0.1, 0.3, INOX)
    car(m, 4.9, -4.8, Finish("smooth.accent"), 0.0)
    m.post(7.2, -6.8, 0, 2.6, 0.1, INOX)
    tree(m, -5.4, -3.8, 3.3, 1.1)
    for a, b, r in ((-6.6, -5.6, 0.45), (-4.0, -5.8, 0.4), (-6.7, -1.4, 0.5)):
        m.blob(a, b, r * 0.75, r, SHRUB, 0.9, 1)


def japan_spire(m):
    """A broadcaster's offices under a red and white lattice mast."""
    m.cladding = "panel"
    y, w, d, base, floor, floors = 0.8, 13.0, 11.0, 4.4, 3.5, 7
    top = base + floors * floor
    body = rect(0, y, w, d)
    tile, fin = Finish("ceramic", 0xD5D3CC), Finish("smooth", 0xEDECE6)
    m.yard(0, 0, 15.4, 15.0, Finish("paving", 0xAFACA5), 0.1)
    m.core(0, y, w - 1.0, d - 1.0, 0, top, 0.5)
    front, right, back, left = edges(body)
    for i, f in enumerate(edges(body)):
        m.glazing(f, -f.half, f.half, 0.1, base - 0.6, 0, round(f.half * 2 / 1.6), 1, BLACK, 0.08, 0.08)
        m.wall(f, -f.half, f.half, base - 0.6, base, tile)
        for k in range(floors):
            v = base + k * floor
            m.wall(f, -f.half, f.half, v, v + 0.95, tile)
            m.glazing(f, -f.half, f.half, v + 0.95, v + 3.05, 0, round(f.half * 2 / 1.5), 1, BLACK, 0.06, 0.05)
            m.wall(f, -f.half, f.half, v + 3.05, v + floor, tile)
        # Close white fins shade the street side, pilasters the others.
        for u in spread(27 if i == 0 else 5, f.half, -0.4 if i == 0 else 0.0):
            if abs(u) < f.half:
                t = 0.05 if i == 0 else 0.22
                m.bar(f, u - t, u + t, base, top + 0.3, 0.1, 0.42 if i == 0 else 0.24, fin)
        m.bar(f, -f.half, f.half, base - 0.25, base + 0.05, 0.06, 0.6 if i == 0 else 0.2, fin)
    m.flat_roof(body, top, tile, 1.0, fin, Finish("concrete", 0x9C9B94), 0.24)
    # A long screen of moving pictures over the door.
    m.bar(front, -5.6, 1.2, base + 0.6, base + 5.0, 0.45, 0.75, BLACK, back=True)
    for a in range(12):
        for b in range(8):
            wave = math.sin(a * 0.7) + math.cos(b * 0.9 + a * 0.4)
            tone = TONES[2] if wave > 0.7 else TONES[5] if wave > -0.2 else TONES[1]
            m.bar(front, -5.45 + a * 0.55, -4.94 + a * 0.55, base + 0.74 + b * 0.52, base + 1.22 + b * 0.52, 0.75, 0.78, tone, under=False)
    blade(m, front, 5.9, base + 1.0, 9.0, TONES[0], 1.0)
    m.bar(front, 1.8, 5.2, 3.1, 3.35, 0.1, 1.5, fin)
    # The mast: four legs that sweep together, braced on every side.
    red, white = Finish("smooth", 0xE0532B), Finish("smooth", 0xF1EFE9)
    z, levels, step = top + 0.2, 11, 2.15
    spread_ = lambda k: 0.38 + 3.3 * (1 - k / levels) ** 2.1
    corner = lambda k, s, t: Vector((s * spread_(k), y + t * spread_(k), z + k * step))
    ring = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    for k in range(levels):
        tone = red if (k // 2) % 2 == 0 else white
        thick = 0.16 - 0.008 * k
        for n, (s, t) in enumerate(ring):
            p, q = ring[(n + 1) % 4]
            m.tube([corner(k, s, t), corner(k + 1, s, t)], thick, tone, 4)
            m.tube([corner(k + 1, s, t), corner(k + 1, p, q)], thick * 0.6, tone, 4)
            m.tube([corner(k, s, t), corner(k + 1, p, q)], thick * 0.5, tone, 4)
            m.tube([corner(k, p, q), corner(k + 1, s, t)], thick * 0.5, tone, 4)
    for s, t in ring:
        p = corner(0, s, t)
        m.box(p.x, p.y, top + 0.1, 0.9, 0.9, 0.5, OLD)
    for k, size in ((4, 1.75), (7, 0.95)):
        deck, v = rect(0, y, 2 * size, 2 * size), z + k * step
        m.slab(deck, v, v + 0.25, white, None, white)
        m.slab(offset(deck, -0.12), v + 0.25, v + 1.1, Finish("smooth", 0x2A343B))
        m.slab(offset(deck, 0.1), v + 1.1, v + 1.35, red, white, red)
    peak = z + levels * step
    m.tube([(0, y, peak - 0.2), (0, y, peak + 3.2)], 0.2, white, 6)
    m.tube([(0, y, peak + 3.2), (0, y, peak + 6.0)], 0.1, red, 6)
    m.far.append(("roof", 0, y, 3.4, 3.4, top, top + 16.0))
    m.far.append(("roof", 0, y, 1.0, 1.0, top + 16.0, peak + 3.0))
    m.penthouse(-4.6, 4.2, top + 0.2, 2.8, 2.4, 2.5, tile)
    for x in (3.0, 4.4):
        m.cooler(x, 4.6, top + 0.2)
    vending(m, 5.6, -5.6, TONES[0])
    for x in (-6.0, -4.0):
        m.planter(x, -6.5, 0.1, 1.6, 0.7, 0.5, OLD)


DESIGNS = [japan_house, japan_prefab, japan_row, japan_shop, japan_hall, japan_spire]
STACKS = [japan_danchi, japan_mansion, japan_concrete, japan_tower, japan_highrise]
