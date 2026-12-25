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
    """A classic two-storey Wafu house: curved kawara tiled roof, cedar siding,
    plaster upper floor, rear engawa veranda, block wall and a real carport."""
    walls = Finish("plaster.wall", 0xFFFFFF)
    roof = Finish("tiles.roof", 0xFFFFFF)
    low = Finish("wood", 0x6F4F36)
    x, y, w, d = -1.1, 1.7, 9.2, 7.6
    # Landscaped front Zen gravel court + stepping stones + bordered driveway.
    m.box(-2.4, -4.6, 0, 7.8, 4.6, 0.05, Finish("gravel", 0xBEB8AA))
    walkway(m, 0.8, -6.9, -2.5, 1.25, Finish("stone", 0xA8A49B), stones=True, z=0.07)
    m.core(x, y, w - 0.8, d - 0.8, 0, 3.0)
    pane = Window(1.65, 1.2, cols=2, frame=BRONZE, sill=STONE, inset=0.18)
    front, right, back, left = sides(x, y, w, d)
    for i, f in enumerate((front, right, back, left)):
        with m.facade(f, 0, 0.45, BLOCK):
            pass
        with m.facade(f, 0.45, 3.0, low) as g:
            if i == 0:
                g.door(-2.2, 0.48, 3.2, 2.08, BRONZE, leaves=4, glazed=True)
                g.window(3.3, 1.2, pane.but(w=1.15))
            elif i == 2:
                # Rear engawa glazed sliding doors + kitchen window.
                g.door(-1.4, 0.48, 3.0, 2.08, BRONZE, leaves=3, glazed=True)
                g.window(2.8, 1.25, pane.but(w=1.4))
            else:
                g.row(spread(2, f.half, 0.7), 1.2, pane.but(w=1.25))
        if i in (1, 3):
            visor(m, f, spread(2, f.half, 0.7)[0], 2.48, 1.5, 0.42, 0.06, DARK, brackets=False)
    # Rear engawa wooden deck overlooking the back garden.
    patio_deck(m, x + 0.6, y + d / 2 + 0.65, 4.4, 1.3, 0.42, HINOKI, BLOCK)
    skirt_roof(m, rect(x, y, w - 0.7, d - 0.7), 2.95, 1.15, 0.72, roof, CEDAR, 0.0)
    ux, uy, uw, ud = x + 0.3, y + 0.4, 7.2, 5.8
    m.core(ux, uy, uw - 0.8, ud - 0.8, 3.0, 6.1)
    ufront, uright, uback, uleft = sides(ux, uy, uw, ud)
    for i, f in enumerate((ufront, uright, uback, uleft)):
        with m.facade(f, 3.2, 6.1, walls) as g:
            if i == 0:
                g.door(-1.1, 3.72, 2.6, 2.02, BRONZE, leaves=2, glazed=True)
                g.window(2.2, 4.35, pane.but(w=1.35))
            elif i == 2:
                g.row([-1.8, 1.6], 4.3, pane.but(w=1.45))
            else:
                g.row(spread(2, f.half, 0.65), 4.3, pane.but(w=1.2))
        for u in (-f.half + 0.07, f.half - 0.07):
            m.bar(f, u - 0.07, u + 0.07, 3.55, 6.1, 0, 0.045, CEDAR)
        m.bar(f, -f.half, f.half, 5.9, 6.1, 0, 0.045, CEDAR)
        if i == 2:
            visor(m, f, -1.8, 5.58, 1.75, 0.45, 0.06, CEDAR, brackets=False)
            visor(m, f, 1.6, 5.58, 1.75, 0.45, 0.06, CEDAR, brackets=False)
    swept_roof(m, ux, uy, uw, ud, 6.1, 2.25, roof, CEDAR, 0.88, 0.08, 0.48, gable=STONE)
    gutter_eave(m, ufront, -uw / 2 - 0.7, uw / 2 + 0.7, 6.1, 0.88, DARK, drop_u=uw / 2 - 0.15, v_low=3.2)
    gutter_eave(m, uback, -uw / 2 - 0.7, uw / 2 + 0.7, 6.1, 0.88, DARK, drop_u=-uw / 2 + 0.15, v_low=3.2)
    m.balcony(ufront, -1.1, 3.72, 3.8, 1.15, "bars", STONE, DARK, 0.14)
    futon(m, ufront, -2.1, 4.78, 1.1, STONE)
    futon(m, ufront, -0.8, 4.78, 1.1, Finish("smooth.accent"))
    laundry(m, ufront, -0.1, 0.7, 5.65, 0.8)
    # Recessed timber entry porch with lattice screen & warm sconce.
    m.box(0.85, -2.95, 0, 2.4, 2.0, 0.34, GREY_STONE)
    porch = front.moved(u=1.95)
    m.bar(porch, -0.85, 0.85, 0.34, 2.52, 0.0, 0.12, HINOKI)
    lattice(m, porch, -0.8, 0.8, 0.38, 2.42, CEDAR, 0.12, 0.16)
    porch_lamp(m, porch, 1.05, 1.85, 0.02, BLACK)
    m.gable(0.85, -2.75, 2.4, 2.0, 2.72, 0.78, roof, HINOKI, "y", 0.32, 0.25, 0.12, CEDAR)
    for s in (-1, 1):
        m.post(0.85 + s * 0.98, -3.6, 0.34, 2.72, 0.13, HINOKI)
    # Block garden wall with kawara tile cap, illuminated gate & real carport.
    fence_wall(m, -7.4, -7.1, -0.2, -7.1, 1.45, BLOCK, roof)
    fence_wall(m, 2.0, -7.1, 3.5, -7.1, 1.45, BLOCK, roof)
    fence_wall(m, -7.4, -7.1, -7.4, 7.2, 1.4, BLOCK, roof)
    fence_wall(m, -7.4, 7.2, 7.2, 7.2, 1.25, BLOCK, CEDAR, slats=CEDAR, base_h=0.55)
    gate_post(m, -0.1, -7.1, 1.55, 0.36, BLOCK, roof, lamp_top=True, mailbox=True)
    gate_post(m, 1.9, -7.1, 1.55, 0.36, BLOCK, roof, lamp_top=False)
    m.railing([(0.12, -7.1), (1.68, -7.1)], 0.06, "bars", DARK, 1.22)
    carport(m, 5.55, -4.3, 3.2, 5.2, 2.45, DARK, Finish("smooth", 0x98AFB8), side="right", small=True)
    garden_pine(m, -5.2, -4.7, 3.7)
    tree(m, -5.4, 5.4, 3.5, 1.1)
    for a, b, r in ((-3.2, -5.6, 0.55), (-1.9, -6.0, 0.42), (-6.3, -1.8, 0.58), (-6.2, 2.2, 0.65), (5.5, 5.2, 0.65)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.8)
    m.lathe(-3.6, -4.1, [(0.28, 0), (0.12, 0.2), (0.12, 0.85), (0.3, 0.95), (0.22, 1.3), (0.42, 1.38), (0.1, 1.65), (0, 1.75)], GREY_STONE, 6, False)
    ac_stack(m, right, 1.8, 0.08, 2)
    meter_box(m, left, -1.8, 1.1)
    aerial(m, ux + 1.5, uy + 0.8, 7.6)


def japan_row(m):
    """Machiya: traditional timber townhouses with koshido lattices, noren
    curtains, stepped udatsu firewalls and detailed rear engawa gardens."""
    wide, d, y, count = 5.2, 10.2, 0.6, 3
    m.yard(0, -1.0, 15.8, 12.6, Finish("paving", 0xA6A39B), 0.08)
    roof = Finish("tiles.roof", 0xFFFFFF)
    tones = [Finish("smooth.accent"), Finish("smooth", 0x2B3F66), Finish("smooth", 0x7A2B2B)]
    clay = [Finish("plaster.wall", 0xFFF7E6), Finish("plaster.wall", 0xEEDFC0), Finish("plaster", 0xD4B694)]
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
        porch_lamp(m, front, 0.72, 2.05, 0.02, CEDAR)
        # Curved bamboo inuyarai fender along street base.
        for k in range(14):
            u = -2.35 + k * 0.205
            m.tube([front.at(u, 0.62, 0.02), front.at(u, 0.4, 0.3), front.at(u, 0.08, 0.42)], 0.025, HINOKI, 4)
        m.shed((x, y - d / 2 - 0.5, wide - 0.1, 1.0), 2.85, 3.25, roof, CEDAR, 0.12, CEDAR, 0.1)
        with m.facade(front, 3.0, eaves, clay[i]) as g:
            g.window(0, 3.75, Window(3.6, 1.25, cols=2, frame=CEDAR, sill=CEDAR))
        lattice(m, front, -1.8, 1.8, 3.75, 5.0, CEDAR, 0.02, 0.15 if i != 1 else 0.28)
        for u in (-wide / 2 + 0.1, wide / 2 - 0.1):
            m.bar(front, u - 0.1, u + 0.1, 0, eaves, 0, 0.1, CEDAR)
        # Stepped plaster udatsu firewall separating neighbours.
        m.bar(front, wide / 2 - 0.12, wide / 2 + 0.02, 3.2, eaves - 0.1, 0, 0.75, STONE)
        for f in (right, left):
            with m.facade(f, 0, eaves, Finish("wood", 0x4C3A2E)) as g:
                if abs(x) > 1:
                    g.row([-2.0, 2.4], 3.7, Window(1.0, 1.0, cols=2, frame=CEDAR, sill=None))
        # Richly detailed rear elevation: cedar base, sliding garden doors, rear hisashi eave, veranda & timber accents.
        with m.facade(back, 0, 3.0, CEDAR) as g:
            g.door(-0.6, 0.32, 2.2, 2.0, HINOKI, leaves=2, glazed=True)
            g.window(1.5, 1.25, Window(1.05, 1.1, cols=2, frame=CEDAR, sill=CEDAR))
        with m.facade(back, 3.0, eaves, clay[i]) as g:
            g.window(-0.8, 3.65, Window(2.1, 1.25, cols=2, frame=CEDAR, sill=CEDAR))
            g.window(1.5, 3.75, Window(1.0, 1.05, cols=1, frame=CEDAR, sill=CEDAR))
        for u in (-wide / 2 + 0.09, wide / 2 - 0.09):
            m.bar(back, u - 0.09, u + 0.09, 0, eaves, 0, 0.07, CEDAR)
        m.bar(back, -wide / 2, wide / 2, 2.95, 3.12, 0, 0.08, CEDAR)
        # Rear lower pent roof over the backyard engawa veranda.
        m.shed((x, y + d / 2 + 0.45, wide - 0.12, 0.9), 2.75, 3.18, roof, CEDAR, 0.1, CEDAR, 0.09)
        patio_deck(m, x - 0.4, y + d / 2 + 0.55, 2.8, 1.0, 0.30, HINOKI, BLOCK)
        if i == 1:
            m.balcony(back, -0.8, 3.55, 2.4, 0.85, "bars", CEDAR, DARK, 0.12)
            laundry(m, back, -1.7, 0.1, 5.2, 0.6)
        ac_stack(m, back, 1.85, 0.08, 1)
        gutter_eave(m, back, -wide / 2 + 0.05, wide / 2 - 0.05, eaves, 0.78, DARK, drop_u=wide / 2 - 0.25 if i != 1 else None)
        m.gable(x, y, wide - 0.02, d, eaves, 2.65, roof, clay[i], over=0.82, verge=0.04, thick=0.18, trim=CEDAR)
        peak = eaves + 2.65 + 0.18
        m.bar(Frame((x, y, 0), 0), -wide / 2, wide / 2, peak - 0.05, peak + 0.3, -0.14, 0.14, roof, back=True)
        p = front.at(0.75, 0, 0.55)
        lantern(m, p.x, p.y, 2.5, 0.2, TONES[6] if i != 1 else TONES[0], 1.5)
        blade(m, front, -2.2, 3.4, 1.5, HINOKI, 0.75, BLACK, 0.1)
        pots(m, front, (-2.1, -1.5, 2.45), 0.1, 0.75, 0.2)
    # Rear bamboo courtyard fence + backyard maples/shrubs so rear views are lush.
    fence_wall(m, -7.6, 7.3, 7.6, 7.3, 1.45, BLOCK, CEDAR, slats=HINOKI, base_h=0.45)
    tree(m, -5.2, 6.4, 3.1, 0.9)
    tree(m, 5.4, 6.5, 3.0, 0.9)
    for a in (-1.8, 1.5, 3.4):
        m.blob(a, 6.7, 0.42, 0.48, SHRUB, 0.85)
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
    """A modern Japanese house-maker home: horizontal clapboard and dark ceramic
    siding, mono-pitch seam roof with solar panels, rear deck and carport."""
    light = Finish("clapboard.wall", 0xFFFFFF)
    dark = Finish("ceramic", 0x454341)
    roof = Finish("seam.roof", 0xFFFFFF)
    x, y, w, d, one, top = -0.8, 1.4, 10.2, 7.6, 2.95, 5.95
    body = rect(x, y, w, d)
    m.core(x, y, w - 0.8, d - 0.8, 0, top)
    front, right, back, left = edges(body)
    slot = Window(0.62, 1.55, cols=1, frame=BLACK, sill=None, inset=0.18)
    wide = Window(1.8, 1.35, cols=2, frame=BLACK, sill=STONE, inset=0.18)
    for i, f in enumerate(edges(body)):
        m.wall(f, -f.half, f.half, 0, 0.42, BLOCK)
        for k, (a, b) in enumerate(((0.42, one), (one, top))):
            if i == 0:
                parts = [(-f.half, 0.8, light), (0.8, f.half, dark)]
            elif i == 1:
                parts = [(-f.half, f.half, dark)]
            else:
                parts = [(-f.half, f.half, light)]
            for u0, u1, wall in parts:
                with m.facade(f, a, b, wall, u0, u1) as g:
                    if i == 0 and wall is light:
                        g.door(-2.2, a + 0.04 if k == 0 else a + 0.12, 3.2, 2.12, BLACK, leaves=3, glazed=True)
                    elif i == 0:
                        if k == 0:
                            g.door(2.1, 0.44, 1.12, 2.25, Finish("wood", 0x8F5E38), frame=BLACK)
                        g.row([3.55, 4.35], a + (0.75 if k == 0 else 0.85), slot)
                        if k:
                            g.window(2.1, a + 0.85, slot.but(w=0.95))
                    elif i == 2:
                        # Rich rear facade: sliding terrace doors + wide bedroom windows.
                        if k == 0:
                            g.door(-1.8, 0.46, 3.0, 2.1, BLACK, leaves=3, glazed=True)
                            g.window(2.4, 1.15, wide)
                        else:
                            g.window(-2.2, a + 0.85, wide.but(w=2.1))
                            g.window(2.2, a + 0.85, wide.but(w=1.6))
                    else:
                        g.row([-1.7, 1.6], a + 0.95, Window(1.1, 1.15, cols=2, frame=BLACK, sill=STONE))
    # Front balcony + cantilevered entry canopy + warm porch lamp.
    m.balcony(front, -2.2, one + 0.12, 4.8, 1.35, "solid", light, dark, 0.16)
    m.bar(front, -4.6, 0.2, one + 1.05, one + 1.12, 1.28, 1.42, BLACK, back=True)
    futon(m, front, -3.3, one + 1.15, 1.35, STONE)
    laundry(m, front, -2.3, -0.3, one + 2.2, 0.85)
    visor(m, front, 2.1, 2.82, 2.3, 1.35, 0.12, BLACK, brackets=False)
    m.post(front.at(3.15, 0, 1.25).x, front.at(3.15, 0, 1.25).y, 0.06, 2.82, 0.10, BLACK)
    porch_lamp(m, front, 1.35, 2.15, 0.02, BLACK)
    m.steps(front, 2.1, 1.8, 0.42, 2, 0.35, GREY_STONE)
    # Rear wooden deck, patio visor, gutters & side utilities.
    patio_deck(m, x + 1.2, y + d / 2 + 0.72, 5.4, 1.4, 0.42, HINOKI, BLOCK)
    visor(m, back, -1.8, 2.75, 3.4, 1.05, 0.10, BLACK)
    visor(m, back, 2.4, 2.65, 2.1, 0.45, 0.07, BLACK, brackets=False)
    # Mono-pitch standing-seam roof facing the sun with clean solar array.
    rise = 1.85
    m.shed((x, y, w, d), top, top + rise, roof, light, 0.55, BLACK, 0.18)
    m.far.append(("roof", x, y, w * 0.9, d * 0.6, top, top + rise * 0.6))
    gutter_eave(m, front, -w / 2 - 0.5, w / 2 + 0.5, top - 0.04, 0.55, DARK, drop_u=-w / 2 + 0.15)
    slope = rise / d
    for a in range(6):
        for b in range(3):
            px, py = x - 3.9 + a * 1.32, y - 2.5 + b * 1.72
            at = lambda s, t: Vector((px + s, py + t, top + (py + t - y + d / 2) * slope + 0.28))
            q = [at(0, 0), at(1.24, 0), at(1.24, 1.64), at(0, 1.64)]
            m.face(q, SOLAR, [(0, 0), (1, 0), (1, 1), (0, 1)])
            m.face([p - UP * 0.07 for p in q], STEEL)
    ac_stack(m, right, 1.8, 0.06, 2)
    meter_box(m, left, -1.8, 1.15)
    # Landscaped front: walkway, timber-slat fence, gate pillar, carport with real car.
    walkway(m, 1.3, -7.1, -2.5, 1.3, Finish("paving", 0xB8B4AA), stones=True, z=0.06)
    fence_wall(m, -7.2, -6.9, 0.2, -6.9, 1.32, BLOCK, GREY_STONE, slats=HINOKI, base_h=0.52)
    fence_wall(m, -7.2, -6.9, -7.2, 7.1, 1.25, BLOCK, GREY_STONE, slats=HINOKI, base_h=0.45)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.25, BLOCK, GREY_STONE, slats=HINOKI, base_h=0.45)
    gate_post(m, 0.35, -6.9, 1.5, 0.36, BLOCK, BLACK, lamp_top=True, mailbox=True)
    carport(m, 5.45, -4.2, 3.2, 5.4, 2.45, BLACK, Finish("smooth", 0x9BB2BC), side="right", small=False)
    garden_bed(m, -3.5, -5.6, 3.2, 1.0, GREY_STONE)
    tree(m, -5.8, -3.8, 3.4, 1.15)
    tree(m, -5.6, 5.6, 3.3, 1.1)
    for a, b, r in ((-6.3, -5.7, 0.45), (-1.4, -5.8, 0.42), (-6.4, 1.4, 0.55), (5.6, 5.8, 0.58)):
        m.blob(a, b, r * 0.75, r, SHRUB, 0.9, 1)


def japan_gable(m):
    """A classic Japanese suburban two-storey gabled home (Kirizuma): cross
    shingle gables, textured ceramic base, plaster upper, recessed balcony and
    left-side carport."""
    wall = Finish("plaster.wall", 0xFFFFFF)
    base_tile = Finish("ceramic", 0x8F7F70)
    roof = Finish("shingle.roof", 0xFFFFFF)
    trim = Finish("smooth", 0x3A3D40)
    one, top = 2.95, 5.95
    # Main rectangular body + projecting right-front gable wing (L-plan).
    mx, my, mw, md = 0.7, 2.1, 10.6, 7.0
    wx, wy, ww, wd = 3.2, -2.2, 5.2, 2.8
    m.core(mx, my, mw - 0.8, md - 0.8, 0, top)
    m.core(wx, wy, ww - 0.8, wd - 0.6, 0, top)
    pane = Window(1.5, 1.25, cols=2, frame=BRONZE, sill=STONE, inset=0.18)
    front, right, back, left = sides(mx, my, mw, md)
    for i, f in enumerate((front, right, back, left)):
        m.wall(f, -f.half, f.half, 0, 0.42, BLOCK)
        with m.facade(f, 0.42, one, base_tile) as g:
            if i == 0:
                g.door(-2.5, 0.46, 1.15, 2.25, Finish("wood.accent"), frame=BRONZE)
                g.window(-4.2, 1.15, pane.but(w=1.1))
            elif i == 2:
                g.door(-2.0, 0.48, 3.0, 2.1, BRONZE, leaves=3, glazed=True)
                g.window(2.4, 1.2, pane.but(w=1.8))
            else:
                g.row([-1.5, 1.6], 1.2, pane.but(w=1.2))
        with m.facade(f, one, top, wall) as g:
            if i == 0:
                g.door(-2.4, one + 0.14, 2.6, 2.05, BRONZE, leaves=2, glazed=True)
            elif i == 2:
                g.row([-2.8, 0.4, 3.2], one + 0.9, pane.but(w=1.5))
            else:
                g.row([-1.5, 1.6], one + 0.95, pane.but(w=1.25))
        m.bar(f, -f.half, f.half, one - 0.08, one + 0.08, 0, 0.07, STONE)
    # Forward projecting living-room wing.
    wfront, wright, _, wleft = sides(wx, wy, ww, wd)
    for f, is_front in ((wfront, True), (wright, False), (wleft, False)):
        m.wall(f, -f.half, f.half, 0, 0.42, BLOCK)
        with m.facade(f, 0.42, one, base_tile) as g:
            if is_front:
                g.window(0, 0.95, Window(2.8, 1.55, cols=3, frame=BRONZE, sill=STONE, head=STONE))
            else:
                g.window(0, 1.2, pane.but(w=1.1))
        with m.facade(f, one, top, wall) as g:
            if is_front:
                g.window(0, one + 0.85, Window(2.4, 1.4, cols=3, frame=BRONZE, sill=STONE))
            else:
                g.window(0, one + 0.95, pane.but(w=1.0))
        m.bar(f, -f.half, f.half, one - 0.08, one + 0.08, 0, 0.07, STONE)
    # Cross shingle gables with gutters & attic vent.
    m.gable(mx, my, mw, md, top, 2.6, roof, wall, "x", over=0.6, verge=0.45, thick=0.16, trim=trim)
    m.gable(wx, wy + 0.6, wd + 2.2, ww, top, 2.05, roof, wall, "y", over=0.5, verge=0.42, thick=0.15, trim=trim)
    gutter_eave(m, front, -mw / 2 - 0.4, mw / 2 + 0.4, top - 0.05, 0.6, trim, drop_u=-mw / 2 + 0.2)
    gutter_eave(m, back, -mw / 2 - 0.4, mw / 2 + 0.4, top - 0.05, 0.6, trim, drop_u=mw / 2 - 0.2)
    # Front balcony + porch canopy + warm sconce.
    m.balcony(front, -2.4, one + 0.14, 4.2, 1.25, "glass", STONE, trim, 0.15)
    m.bar(front, -4.5, -0.3, one - 0.15, one, 0.0, 1.25, HINOKI)
    m.steps(front, -2.5, 1.8, 0.42, 2, 0.34, GREY_STONE)
    porch_lamp(m, front, -1.65, 2.1, 0.02, trim)
    # Rear engawa deck + visor + utilities.
    patio_deck(m, mx - 1.5, my + md / 2 + 0.62, 4.8, 1.2, 0.42, HINOKI, BLOCK)
    visor(m, back, -2.0, 2.75, 3.4, 0.95, 0.09, trim)
    ac_stack(m, right, 1.4, 0.08, 2)
    meter_box(m, left, 1.6, 1.1)
    # Left-side carport (real car!) + front walkway & landscaped low fence.
    carport(m, -5.5, -4.1, 3.2, 5.4, 2.45, trim, Finish("smooth", 0x9BB2BC), side="left", small=False)
    walkway(m, -1.8, -7.1, -1.5, 1.3, Finish("paving", 0xC4BCAF), stones=False, z=0.06)
    fence_wall(m, -0.4, -7.0, 7.2, -7.0, 1.15, BLOCK, GREY_STONE, slats=HINOKI, base_h=0.5)
    fence_wall(m, 7.2, -7.0, 7.2, 7.1, 1.2, BLOCK, GREY_STONE, slats=HINOKI, base_h=0.45)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.2, BLOCK, GREY_STONE, slats=HINOKI, base_h=0.45)
    gate_post(m, -0.5, -7.0, 1.45, 0.36, base_tile, trim, lamp_top=True, mailbox=True)
    garden_bed(m, 3.2, -5.6, 4.4, 1.1, GREY_STONE)
    tree(m, 5.9, -5.3, 3.5, 1.15)
    tree(m, -5.8, 5.3, 3.6, 1.2)
    for a, b, r in ((1.0, -5.8, 0.48), (6.4, 1.5, 0.55), (-6.3, 2.4, 0.55)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def japan_minimal(m):
    """A contemporary Japanese architect split-level cube home: fair-faced
    concrete base, cantilevered plaster & cedar living box, integrated covered
    carport below, rooftop deck and Zen gravel court."""
    wall = Finish("painted.wall", 0xFFFFFF)
    conc = Finish("concrete", 0xC4C2BA)
    cedar = Finish("wood", 0x8F633E)
    one, top = 3.1, 6.25
    # Ground floor concrete volume on the left; open cantilevered carport on the right.
    gx, gy, gw, gd = -2.2, 1.4, 8.6, 8.4
    m.core(gx, gy, gw - 0.8, gd - 0.8, 0, one)
    gfront, gright, gback, gleft = sides(gx, gy, gw, gd)
    for i, f in enumerate((gfront, gright, gback, gleft)):
        with m.facade(f, 0, one, conc) as g:
            if i == 0:
                g.window(-1.8, 0.35, Window(3.2, 2.35, cols=2, frame=BLACK, sill=None, inset=0.28))
                g.door(2.2, 0.14, 1.25, 2.45, cedar, frame=BLACK, inset=0.35)
            elif i == 2:
                g.door(-1.4, 0.24, 3.2, 2.3, BLACK, leaves=3, glazed=True)
                g.window(2.3, 1.1, Window(1.6, 1.3, cols=2, frame=BLACK, sill=None))
            elif i == 1:
                g.window(-1.2, 0.9, Window(1.8, 1.5, cols=2, frame=BLACK, sill=None))
            else:
                g.row([-2.0, 1.8], 1.15, Window(1.3, 1.3, cols=1, frame=BLACK, sill=None))
    porch_lamp(m, gfront, 3.15, 2.15, 0.02, BLACK)
    # Upper floor cantilevers right over the driveway to form a crisp integrated carport!
    ux, uy, uw, ud = 0.1, 1.0, 13.0, 7.6
    m.core(ux, uy, uw - 0.8, ud - 0.8, one, top)
    m.face([(a, b, one) for a, b in rect(ux, uy, uw, ud)][::-1], cedar)
    # Slender steel columns support the cantilevered right corner.
    for py in (uy - ud / 2 + 0.35, uy + ud / 2 - 0.35):
        m.post(ux + uw / 2 - 0.35, py, 0.06, one, 0.18, BLACK)
    ufront, uright, uback, uleft = sides(ux, uy, uw, ud)
    for i, f in enumerate((ufront, uright, uback, uleft)):
        if i == 0:
            with m.facade(f, one, top, wall, -f.half, 1.6) as g:
                g.window(-2.8, one + 0.65, Window(4.4, 1.9, cols=3, frame=BLACK, sill=None, inset=0.32))
            with m.facade(f, one, top, cedar, 1.6, f.half) as g:
                g.window(4.1, one + 0.65, Window(2.6, 1.9, cols=2, frame=BLACK, sill=None, inset=0.32))
            # Vertical timber privacy fins beside the living window.
            lattice(m, f, 0.2, 1.5, one + 0.35, top - 0.25, cedar, 0.06, 0.14, 1, 0.05)
        elif i == 2:
            with m.facade(f, one, top, wall) as g:
                g.row([-3.6, 0.4, 4.0], one + 0.85, Window(2.1, 1.55, cols=2, frame=BLACK, sill=None, inset=0.22))
        else:
            with m.facade(f, one, top, cedar if i == 1 else wall) as g:
                g.row([-1.6, 1.6], one + 0.9, Window(1.5, 1.45, cols=2, frame=BLACK, sill=None))
    # Crisp architectural flat roof with dark coping, rooftop timber deck & glass rail.
    m.flat_roof(rect(ux, uy, uw, ud), top, wall, 0.55, BLACK, Finish("gravel", 0xA8A59D), 0.22)
    m.box(ux - 2.6, uy + 0.4, top + 0.16, 5.4, 4.8, 0.10, cedar, cedar)
    m.railing([(ux - 5.4, uy - 2.2), (ux + 0.2, uy - 2.2), (ux + 0.2, uy + 2.8)], top + 0.26, "glass", BLACK, 1.0)
    m.pergola(ux - 2.6, uy + 0.5, top + 0.26, 4.6, 3.6, 2.2, cedar, 7)
    m.solar(ux + 3.4, uy + 0.6, top + 0.18, 3, 2, 12)
    # Integrated driveway + real car parked right beneath the cantilevered upper floor!
    driveway(m, 4.3, -2.0, 3.6, 9.8, Finish("concrete", 0xB8B5AD), GREY_STONE, 0.06)
    car(m, 4.3, -0.4, z=0.06, small=False)
    # Front Zen gravel court, stepping stones, concrete screen wall & maple.
    m.box(-3.0, -4.9, 0, 7.6, 4.2, 0.05, Finish("gravel", 0xC2BDB0))
    walkway(m, 0.1, -7.0, -2.8, 1.3, Finish("stone", 0xA4A097), stones=True, z=0.07)
    fence_wall(m, -7.2, -7.0, -1.2, -7.0, 1.35, conc, BLACK)
    fence_wall(m, -7.2, -7.0, -7.2, 7.1, 1.3, conc, BLACK)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.25, conc, BLACK)
    gate_post(m, -1.0, -7.0, 1.5, 0.36, conc, BLACK, lamp_top=True, mailbox=True)
    patio_deck(m, gx - 0.6, gy + gd / 2 + 0.62, 4.8, 1.2, 0.28, cedar, conc)
    ac_stack(m, gleft, 2.2, 0.06, 2)
    meter_box(m, gleft, -2.4, 1.1)
    garden_pine(m, -4.8, -5.1, 3.4)
    tree(m, -5.6, 5.8, 3.6, 1.1)
    for a, b, r in ((-2.4, -5.6, 0.45), (-6.3, -3.4, 0.52), (5.8, 5.6, 0.62)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def japan_cottage(m):
    """A low-slung Japanese Hiraya (single-storey bungalow) with broad tiled
    hipped eaves, wrap-around timber engawa deck, clapboard walls and garden."""
    wall = Finish("clapboard.wall", 0xFFFFFF)
    roof = Finish("tiles.roof", 0xFFFFFF)
    eaves = 3.25
    x, y, w, d = -0.8, 1.2, 10.6, 8.2
    m.core(x, y, w - 0.8, d - 0.8, 0, eaves)
    front, right, back, left = sides(x, y, w, d)
    pane = Window(1.55, 1.35, cols=2, frame=CEDAR, sill=HINOKI, inset=0.18)
    for i, f in enumerate((front, right, back, left)):
        m.wall(f, -f.half, f.half, 0, 0.46, RUBBLE)
        with m.facade(f, 0.46, eaves, wall) as g:
            if i == 0:
                g.door(-2.2, 0.50, 3.6, 2.15, CEDAR, leaves=4, glazed=True)
                g.door(2.4, 0.50, 1.25, 2.25, HINOKI, frame=CEDAR)
                g.window(4.1, 1.2, pane.but(w=1.05))
            elif i == 2:
                g.door(-1.8, 0.50, 3.0, 2.1, CEDAR, leaves=3, glazed=True)
                g.window(2.4, 1.2, pane.but(w=1.8))
            else:
                g.row([-1.9, 1.8], 1.2, pane.but(w=1.4))
    # Deep front & rear timber engawa verandas sheltered under broad tiled eaves.
    patio_deck(m, x - 2.1, y - d / 2 - 0.75, 4.8, 1.5, 0.46, HINOKI, RUBBLE)
    patio_deck(m, x + 1.5, y + d / 2 + 0.75, 4.2, 1.4, 0.46, HINOKI, RUBBLE)
    m.steps(front, 2.4, 1.9, 0.46, 2, 0.34, GREY_STONE)
    porch_lamp(m, front, 1.55, 2.15, 0.02, CEDAR)
    # Broad hipped tiled roof with generous overhanging soffit + clerestory dormer.
    m.hip(x, y, w, d, eaves, 2.55, roof, over=1.05, trim=CEDAR)
    m.dormer(front.moved(u=-1.4, n=-1.1), 0, eaves + 0.75, Window(1.4, 0.9, cols=2, frame=CEDAR, sill=None), 1.8, Finish("plaster.wall"), roof, 0.55)
    gutter_eave(m, front, -w / 2 - 0.95, w / 2 + 0.95, eaves - 0.02, 1.05, DARK, drop_u=-w / 2 + 0.15)
    gutter_eave(m, back, -w / 2 - 0.95, w / 2 + 0.95, eaves - 0.02, 1.05, DARK, drop_u=w / 2 - 0.15)
    # Side open paved parking bay (real compact car) + Zen gravel front + low wooden fence.
    driveway(m, 5.7, -3.2, 3.0, 6.2, Finish("gravel", 0xBDB7A8), GREY_STONE, 0.06)
    car(m, 5.7, -3.4, z=0.06, small=True)
    walkway(m, 1.6, -7.0, -3.2, 1.25, Finish("stone", 0xA9A59B), stones=True, z=0.07)
    fence_wall(m, -7.2, -7.0, 0.5, -7.0, 1.15, RUBBLE, CEDAR, slats=HINOKI, base_h=0.48)
    fence_wall(m, 2.7, -7.0, 4.0, -7.0, 1.15, RUBBLE, CEDAR, slats=HINOKI, base_h=0.48)
    fence_wall(m, -7.2, -7.0, -7.2, 7.1, 1.15, RUBBLE, CEDAR, slats=HINOKI, base_h=0.45)
    fence_wall(m, -7.2, 7.1, 7.2, 7.1, 1.15, RUBBLE, CEDAR, slats=HINOKI, base_h=0.45)
    gate_post(m, 0.65, -7.0, 1.4, 0.36, RUBBLE, CEDAR, lamp_top=True, mailbox=True)
    gate_post(m, 2.6, -7.0, 1.4, 0.36, RUBBLE, CEDAR, lamp_top=False)
    ac_stack(m, left, 1.6, 0.08, 1)
    meter_box(m, right, 2.4, 1.05)
    garden_pine(m, -4.6, -5.2, 3.5)
    tree(m, -5.5, 6.0, 3.8, 1.3)
    tree(m, 5.6, 5.6, 3.5, 1.2)
    m.lathe(-2.4, -5.4, [(0.26, 0), (0.11, 0.2), (0.11, 0.8), (0.28, 0.9), (0.2, 1.22), (0.38, 1.3), (0.09, 1.55), (0, 1.65)], GREY_STONE, 6, False)
    for a, b, r in ((-6.2, -5.4, 0.5), (-3.2, -6.1, 0.45), (5.8, 1.8, 0.55), (-6.3, 1.5, 0.6)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def japan_narrow(m):
    """A three-storey Tokyo/Osaka urban compact house (Kyosho Jutaku): built-in
    ground garage bay with real compact car, vertical timber privacy screen on
    the second floor, cantilevered third floor and pitched seam roof."""
    wall = Finish("painted.wall", 0xFFFFFF)
    dark = Finish("ceramic", 0x3D3E42)
    roof = Finish("seam.roof", 0xFFFFFF)
    one, two, top = 3.0, 5.95, 8.9
    x, y, w, d = 0.0, 1.0, 8.4, 8.8
    # Ground floor has a recessed open garage bay on the right (x: +0.3..+3.8) + entry alcove left.
    m.core(x - 1.9, y + 0.3, 4.0, d - 1.4, 0, one)
    m.core(x + 2.0, y + 2.8, 3.6, 2.8, 0, one)
    m.core(x, y, w - 0.8, d - 0.8, one, top)
    front, right, back, left = sides(x, y, w, d)
    # Ground floor: dark ceramic + open garage alcove for real compact car!
    driveway(m, 2.0, -3.5, 3.4, 7.4, Finish("concrete", 0xB8B5AD), GREY_STONE, 0.06)
    with m.facade(front, 0, one, dark, -f_half(w), 0.2) as g:
        g.door(-1.8, 0.16, 1.15, 2.25, HINOKI, frame=BLACK)
        g.window(-3.3, 1.1, Window(0.95, 1.3, cols=1, frame=BLACK, sill=None))
    # Steel portal beam framing the built-in garage opening.
    m.bar(front, 0.20, w / 2, one - 0.38, one, -4.8, 0.04, dark, back=True)
    m.bar(front, w / 2 - 0.38, w / 2, 0, one - 0.38, -4.8, 0.04, dark, back=True)
    m.bar(front, 0.20, 0.44, 0, one - 0.38, -4.8, 0.0, dark, back=True)
    m.face([front.at(0.44, 0.06, -4.8), front.at(w / 2 - 0.38, 0.06, -4.8), front.at(w / 2 - 0.38, one - 0.38, -4.8), front.at(0.44, one - 0.38, -4.8)], dark)
    m.face([front.at(0.44, one - 0.38, -4.8), front.at(w / 2 - 0.38, one - 0.38, -4.8), front.at(w / 2 - 0.38, one - 0.38, 0.0), front.at(0.44, one - 0.38, 0.0)], HINOKI)
    car(m, 2.0, -1.7, z=0.06, small=True)
    porch_lamp(m, front, -0.95, 2.05, 0.02, BLACK)
    m.steps(front, -1.8, 1.6, 0.16, 1, 0.4, GREY_STONE)
    # Sides & back of ground floor.
    with m.facade(right, 0, one, dark) as g:
        g.window(2.4, 1.2, Window(1.1, 1.1, cols=1, frame=BLACK, sill=None))
    with m.facade(left, 0, one, dark) as g:
        g.row([-1.6, 1.8], 1.15, Window(1.1, 1.15, cols=1, frame=BLACK, sill=None))
    with m.facade(back, 0, one, dark) as g:
        g.door(-1.8, 0.14, 2.0, 2.1, BLACK, leaves=2, glazed=True)
        g.window(1.8, 1.1, Window(1.6, 1.25, cols=2, frame=BLACK, sill=None))
    # 2nd & 3rd floors in crisp painted render with timber louver screen & cantilevered top box.
    for i, f in enumerate((front, right, back, left)):
        with m.facade(f, one, two, wall) as g:
            if i == 0:
                g.door(-1.6, one + 0.12, 3.0, 2.15, BLACK, leaves=3, glazed=True)
                g.window(2.3, one + 0.75, Window(1.8, 1.6, cols=2, frame=BLACK, sill=None))
            elif i == 2:
                g.row([-2.0, 1.8], one + 0.85, Window(1.6, 1.35, cols=2, frame=BLACK, sill=STONE))
            else:
                g.row([-2.0, 1.8], one + 0.9, Window(1.1, 1.2, cols=1, frame=BLACK, sill=None))
        with m.facade(f, two, top, wall if i != 0 else dark) as g:
            if i == 0:
                g.door(0.0, two + 0.12, 3.6, 2.15, BLACK, leaves=3, glazed=True)
            elif i == 2:
                g.row([-2.0, 1.8], two + 0.85, Window(1.5, 1.3, cols=2, frame=BLACK, sill=STONE))
            else:
                g.row([-1.8, 1.8], two + 0.9, Window(1.05, 1.15, cols=1, frame=BLACK, sill=None))
        m.bar(f, -f.half, f.half, two - 0.08, two + 0.08, 0, 0.06, BLACK)
    # 2nd floor front balcony with vertical hinoki privacy louvers + 3rd floor glass balcony.
    m.balcony(front, -1.6, one + 0.12, 4.2, 1.1, "bars", STONE, BLACK, 0.14)
    lattice(m, front, 1.3, 3.4, one + 0.55, two - 0.25, HINOKI, 0.18, 0.14, 1, 0.045)
    m.balcony(front, 0.0, two + 0.12, 4.6, 1.15, "glass", STONE, BLACK, 0.14)
    laundry(m, front, -1.4, 1.4, two + 2.15, 0.78)
    # Sloped standing-seam roof with gutters & rear balconies/utilities.
    m.shed((x, y, w, d), top, top + 1.55, roof, wall, 0.45, BLACK, 0.16)
    m.far.append(("roof", x, y, w * 0.9, d * 0.6, top, top + 1.0))
    gutter_eave(m, front, -w / 2 - 0.4, w / 2 + 0.4, top - 0.04, 0.45, BLACK, drop_u=-w / 2 + 0.15)
    m.balcony(back, -1.8, two + 0.12, 2.6, 0.85, "bars", STONE, BLACK, 0.12)
    ac_stack(m, left, 2.4, 0.08, 2)
    meter_box(m, left, -2.2, 1.1)
    # Urban street edge: sleek walkway, low block fence, bike stand, planters & side trees.
    walkway(m, -1.8, -7.2, -3.5, 1.25, Finish("paving", 0xB8B5AE), stones=False, z=0.06)
    fence_wall(m, -6.4, -7.0, -3.0, -7.0, 1.15, BLOCK, BLACK, slats=HINOKI, base_h=0.45)
    fence_wall(m, -6.4, -7.0, -6.4, 7.0, 1.2, BLOCK, BLACK)
    fence_wall(m, 6.4, -2.5, 6.4, 7.0, 1.2, BLOCK, BLACK)
    fence_wall(m, -6.4, 7.0, 6.4, 7.0, 1.2, BLOCK, BLACK)
    gate_post(m, -2.8, -7.0, 1.45, 0.34, dark, BLACK, lamp_top=True, mailbox=True)
    cycles(m, -5.6, -5.6, 2)
    tree(m, -5.2, 5.4, 3.4, 1.0)
    tree(m, 5.2, 5.8, 3.2, 0.95)
    for a, b, r in ((-5.4, -3.6, 0.45), (5.3, 1.4, 0.5), (-5.2, 1.8, 0.5)):
        m.blob(a, b, r * 0.7, r, SHRUB, 0.85)


def f_half(w):
    return w / 2


def japan_terrace(m):
    """Modern Japanese three-unit suburban terrace houses: staggered shingle
    and seam roofs, mixed clapboard and plaster fronts, balconies, compact car
    bays and cozy rear decks."""
    wide, d, y, count = 5.05, 8.2, 1.6, 3
    one = 2.9
    roof = Finish("shingle.roof", 0xFFFFFF)
    walls = [Finish("clapboard.wall", 0xFFFFFF), Finish("plaster.wall", 0xFFFFFF), Finish("clapboard.wall", 0xE8E2D5)]
    accents = [Finish("ceramic", 0x4E4A47), Finish("wood", 0x7A573C), Finish("ceramic", 0x42525C)]
    for i in range(count):
        x = (i - 1) * wide
        top = 5.85 + (0.35 if i == 1 else 0.0)
        dy = -0.35 if i == 1 else 0.0
        body = rect(x, y + dy, wide - 0.06, d)
        front, right, back, left = edges(body)
        m.core(x, y + dy, wide - 1.0, d - 1.0, 0, top)
        for j, f in enumerate((front, right, back, left)):
            m.wall(f, -f.half, f.half, 0, 0.38, BLOCK)
            with m.facade(f, 0.38, one, accents[i] if j == 0 else walls[i]) as g:
                if j == 0:
                    g.door(-1.2, 0.42, 1.05, 2.18, Finish("wood.accent") if i == 1 else HINOKI, frame=BLACK)
                    g.window(1.05, 1.1, Window(1.65, 1.35, cols=2, frame=BLACK, sill=STONE))
                elif j == 2:
                    g.door(0.2, 0.44, 2.4, 2.05, BLACK, leaves=2, glazed=True)
                    g.window(-1.55, 1.2, Window(0.95, 1.1, cols=1, frame=BLACK, sill=STONE))
                elif (j == 3 and i == 0) or (j == 1 and i == 2):
                    g.row([-1.6, 1.8], 1.15, Window(1.0, 1.1, cols=1, frame=BLACK, sill=None))
            with m.facade(f, one, top, walls[i]) as g:
                if j == 0:
                    g.door(0.4, one + 0.12, 2.2, 2.05, BLACK, leaves=2, glazed=True)
                    g.window(-1.45, one + 0.85, Window(0.95, 1.2, cols=1, frame=BLACK, sill=STONE))
                elif j == 2:
                    g.row([-1.2, 1.2], one + 0.85, Window(1.45, 1.25, cols=2, frame=BLACK, sill=STONE))
                elif (j == 3 and i == 0) or (j == 1 and i == 2):
                    g.row([-1.6, 1.8], one + 0.9, Window(1.0, 1.1, cols=1, frame=BLACK, sill=None))
        visor(m, front, -1.2, 2.75, 1.5, 0.65, 0.08, BLACK)
        porch_lamp(m, front, -0.45, 2.05, 0.02, BLACK)
        m.balcony(front, 0.4, one + 0.12, 2.8, 1.05, "glass" if i == 1 else "bars", STONE, BLACK, 0.14)
        if i == 0:
            futon(m, front, 0.2, one + 1.12, 1.02, STONE)
        elif i == 2:
            laundry(m, front, -0.6, 1.2, one + 2.15, 0.72)
        patio_deck(m, x + 0.2, y + dy + d / 2 + 0.65, 3.0, 1.2, 0.36, HINOKI, BLOCK)
        visor(m, back, 0.2, 2.65, 2.7, 0.6, 0.08, BLACK)
        ac_stack(m, back, -1.65, 0.08, 1)
        if i == 1:
            m.gable(x, y + dy, d, wide - 0.06, top, 1.8, roof, walls[i], "y", over=0.35, verge=0.45, thick=0.14, trim=BLACK)
        else:
            m.gable(x, y + dy, wide - 0.06, d, top, 1.85, roof, walls[i], "x", over=0.5, verge=0.1, thick=0.14, trim=BLACK)
        # Compact front car bays on end units + landscaped entry path on middle unit.
        if i in (0, 2):
            driveway(m, x + (0.6 if i == 2 else -0.6), -5.0, 2.7, 4.6, Finish("concrete", 0xBCB8AE), GREY_STONE, 0.06)
            car(m, x + (0.6 if i == 2 else -0.6), -5.0, z=0.06, small=True)
            walkway(m, x + (-1.3 if i == 2 else 1.3), -7.1, -2.5, 0.95, Finish("paving", 0xB8B4AA), stones=True, z=0.06)
        else:
            walkway(m, x - 0.8, -7.1, -2.8, 1.2, Finish("paving", 0xB8B4AA), stones=False, z=0.06)
            garden_bed(m, x + 1.1, -5.4, 1.8, 1.1, GREY_STONE)
            gate_post(m, x - 1.7, -7.0, 1.35, 0.32, BLOCK, BLACK, lamp_top=True, mailbox=True)
    fence_wall(m, -7.4, 7.2, 7.4, 7.2, 1.2, BLOCK, BLACK, slats=HINOKI, base_h=0.45)
    for a in (-4.8, 0.2, 4.8):
        m.blob(a, 6.7, 0.45, 0.5, SHRUB, 0.85)
    tree(m, -6.5, 6.4, 3.1, 0.85)
    tree(m, 6.5, 6.4, 3.0, 0.85)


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


DESIGNS = [
    japan_house,
    japan_prefab,
    japan_gable,
    japan_minimal,
    japan_cottage,
    japan_narrow,
    japan_row,
    japan_terrace,
    japan_shop,
    japan_hall,
    japan_spire,
]
STACKS = [japan_danchi, japan_mansion, japan_concrete, japan_tower, japan_highrise]
