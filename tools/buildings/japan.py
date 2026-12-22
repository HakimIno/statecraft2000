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
        m.bar(f, a + 0.02, a + w / parts - 0.02, v - drop, v, n + 0.01, n + 0.03, tone, back=True)
        if k % 2 == parts // 2 % 2:
            glyph(m, f, a + w / parts / 2, v - drop * 0.75, w / parts * 0.62, STONE, n + 0.03)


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


def balconies(m, f, low, floors, floor, bays, wall, rail, kind, depth=1.35):
    """Continuous balconies with partitions, units and bedding."""
    half = f.half
    gap = (bays[1] - bays[0]) / 2
    for k in range(floors):
        v = low + k * floor
        with m.facade(f, v, v + floor, wall) as g:
            for u in bays:
                g.door(u, v + 0.1, gap * 1.45, 2.15, INOX, leaves=2 if gap < 1.7 else 4, glazed=True)
        m.bar(f, -half, half, v - 0.18, v, 0, depth, STONE)
        if kind == "glass":
            path = [f.at(*p) for p in ((-half + 0.05, 0, 0.1), (-half + 0.05, 0, depth - 0.07), (half - 0.05, 0, depth - 0.07), (half - 0.05, 0, 0.1))]
            m.railing([(p.x, p.y) for p in path], v, "glass", rail)
        else:
            m.bar(f, -half, half, v, v + 0.62, depth - 0.14, depth, rail, back=True)
            m.bar(f, -half, half, v + 1.02, v + 1.08, depth - 0.1, depth - 0.04, INOX, back=True)
            for n in range(int(half * 2 / 0.9)):
                u = -half + 0.45 + n * 0.9
                m.bar(f, u - 0.02, u + 0.02, v + 0.62, v + 1.02, depth - 0.09, depth - 0.05, INOX, back=True)
        for u in [bays[0] - gap] + [b + gap for b in bays]:
            u = max(-half + 0.05, min(half - 0.05, u))
            m.bar(f, u - 0.04, u + 0.04, v, v + floor - 0.18, 0, depth - 0.1, STONE, under=False)
        for j, u in enumerate(bays):
            mark = (k * 7 + j * 3) % 5
            unit(m, f, u + gap - 0.55, v + 0.02, 0.45)
            if mark in (0, 3):
                futon(m, f, u - 0.4, v + 1.08, depth, STONE if mark else Finish("smooth", 0xA9C4DA))
            elif mark == 1:
                laundry(m, f, u - gap + 0.2, u + 0.6, v + 2.2, depth - 0.5)


def japan_block(m):
    """A public housing slab: white balconies, stair heads and its number."""
    w, d, y, floor, floors = 15.0, 7.6, 1.9, 2.85, 5
    base = 0.7
    top = base + floors * floor
    wall, rail = Finish("plaster", 0xEDEAE0), Finish("smooth.accent", 0xF2EFE6)
    body = rect(0, y, w, d)
    front, right, back, left = edges(body)
    m.yard(0, 0, 15.8, 15.0, Finish("concrete", 0xAFADA5), 0.06)
    m.core(0, y, w - 0.9, d - 0.9, 0, top)
    for f in edges(body):
        m.wall(f, -f.half, f.half, 0, base, BLOCK)
    balconies(m, front, base, floors, floor, spread(5, front.half), wall, Finish("smooth", 0xDCE3E2), "panel")
    for f in (right, left):
        floors_of(m, f, base, floors, floor, wall, [1.6], Window(0.8, 1.0, cols=1, frame=INOX))
    floors_of(m, back, base, floors, floor, wall, spread(7, back.half, 0.3), Window(1.1, 1.1, cols=2, frame=INOX))
    m.bar(right, -3.0, -0.4, base, top, 0, 0.05, TILE)
    m.bar(front, -w / 2, w / 2, top - 0.15, top, 0, 1.35, STONE)
    m.flat_roof(body, top, wall, 0.7, STONE, Finish("concrete", 0x9C9B94), 0.2)
    z = top + 0.15
    for x in (-3.6, 3.6):
        m.penthouse(x, y + 1.6, z, 2.6, 2.8, 2.3, wall)
    m.lathe(0, y + 1.4, [(1.1, z + 0.5), (1.1, z + 2.0), (0.6, z + 2.35), (0, z + 2.4)], Finish("smooth", 0xD5DCDC), 16)
    m.box(0, y + 1.4, z, 2.4, 2.4, 0.5, BLOCK)
    aerial(m, 6.6, y + 2.4, z)
    aerial(m, -6.4, y + 2.4, z)
    # A cycle shed, a playground horse and cherry trees in front.
    m.box(-4.6, -5.8, 2.0, 5.0, 1.7, 0.08, Finish("corrugated", 0x7FA59A))
    for x in (-6.9, -4.6, -2.3):
        m.post(x, -5.2, 0, 2.0, 0.08, INOX)
    for k in range(6):
        x = -6.5 + k * 0.75
        for b in (-6.2, -5.4):
            m.tube([(x, b + 0.3 * math.cos(t * math.pi / 3), 0.36 + 0.3 * math.sin(t * math.pi / 3)) for t in range(7)], 0.025, BLACK, 4)
        m.tube([(x, -6.2, 0.36), (x, -5.95, 0.8), (x, -5.4, 0.36)], 0.03, TONES[k % 5], 4)
    blossom = Finish("leaves", 0xE9B7C6)
    tree(m, 2.0, -5.4, 3.2, 1.25, blossom)
    tree(m, 5.8, -5.2, 3.4, 1.35, blossom)


def japan_tower(m):
    """A tiled apartment tower with glass balconies and an outdoor stair."""
    w, d, y, floor, floors, base = 12.4, 9.6, 1.2, 2.95, 11, 3.8
    top = base + floors * floor
    body = rect(-0.9, y, w, d)
    front, right, back, left = edges(body)
    brown = Finish("ceramic", 0x8B5E47)
    m.yard(0, 0, 15.4, 14.8, Finish("paving", 0xB0ADA5), 0.1)
    m.core(-0.9, y, w - 0.9, d - 0.9, 0, top)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, Finish("stone", 0x6F6A66)) as g:
            if i == 0:
                g.shopfront(-3.4, 0.12, 4.2, 2.6, BLACK, 4, door=3)
                g.door(1.0, 0.12, 2.0, 2.5, INOX, leaves=2, glazed=True)
                g.shopfront(4.2, 0.12, 2.6, 2.6, BLACK, 2)
    sign(m, front, -3.4, 2.85, 4.4, 0.75, TONES[3], out=0.14)
    m.bar(front, -0.2, 2.2, 2.75, 2.95, 0, 1.3, BLACK)
    balconies(m, front, base, floors, floor, spread(4, front.half), Finish("ceramic", 0xE6DFD0), STONE, "glass", 1.3)
    for f in (left, right):
        floors_of(m, f, base, floors, floor, brown, [-1.6, 2.2], Window(0.9, 1.15, cols=2, frame=INOX, sill=None))
    floors_of(m, back, base, floors, floor, brown, spread(5, back.half, 0.4), Window(1.2, 1.2, cols=2, frame=INOX, sill=None))
    for u in (-front.half + 0.3, front.half - 0.3):
        m.bar(front, u - 0.3, u + 0.3, base, top + 0.8, 0, 1.42, brown)
    zigzag(m, right, 0.2, 0.05, base, floors, floor, Finish("smooth", 0x8E9A9C), 3.4, 1.35)
    m.bar(front, -w / 2, w / 2, top - 0.18, top, 0, 1.42, STONE)
    m.flat_roof(body, top, brown, 0.9, STONE, DECK, 0.22)
    z = top + 0.15
    m.penthouse(1.6, y + 1.8, z, 4.0, 3.4, 2.9, brown)
    m.box(-4.0, y + 2.0, z, 2.8, 2.8, 0.6, BLOCK)
    m.box(-4.0, y + 2.0, z + 0.6, 2.4, 2.4, 2.0, Finish("smooth", 0xDDE3E0))
    # A mast in red and white bands.
    for k in range(5):
        m.cylinder(1.6, y + 1.8, z + 3.0 + k, z + 4.0 + k, 0.1 - k * 0.012, TONES[0] if k % 2 == 0 else STONE, 8)
    vending(m, 6.4, -4.4, MACHINE[0])
    for x in (-6.4, -4.6, 3.2):
        m.planter(x, -6.6, 0.1, 1.5, 0.7, 0.45, BLOCK)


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
        m.tube([(x, -6.4, 0), (x, -6.4, 2.7)], 0.03, INOX, 4)
        flag = Frame((x, -6.4, 0), 0)
        m.bar(flag, 0.02, 0.6, 0.8, 2.6, -0.015, 0.015, TONES[0] if k else TONES[1], back=True)
        for j in range(3):
            glyph(m, flag, 0.31, 2.05 - j * 0.55, 0.38, STONE if k else RED, 0.015)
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


DESIGNS = [japan_house, japan_prefab, japan_row, japan_block, japan_tower, japan_shop, japan_hall, japan_spire]
