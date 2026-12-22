"""Apartment houses and towers, for eight households and more."""
from kit import *

FLOOR = 3.1
SASH = Window(1.1, 1.75, cols=2, rows=2, head=LIMESTONE, sill=LIMESTONE)


def rooftop(m, x, y, z, wall=PALE, tank=True, solar=0):
    """What stands on most flat roofs."""
    m.penthouse(x + 1.6, y + 2.0, z, 3.2, 2.8, 2.5, wall)
    m.cooler(x - 2.2, y + 2.4, z)
    m.cooler(x - 3.6, y + 2.4, z)
    if tank:
        m.tank(x - 2.9, y - 1.8, z, 0.85, 1.6, 1.5, WALNUT if tank == "wood" else STEEL)
    if solar:
        m.solar(x + 1.4, y - 2.0, z, solar, 2)


def walkup(m):
    """Five brick floors on a stone base, with a stoop and a deep cornice."""
    body = rect(0, 0.5, 13, 12)
    base, top = 3.7, 3.7 + 4 * FLOOR
    brick = Finish("brick", 0x9C5A45)
    m.core(0, 0.5, 12.2, 11.2, 0, top)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, LIMESTONE) as wall:
            if i == 0:
                wall.door(0, 0.55, 1.7, 2.3, ACCENT, fanlight=0.55, leaves=2)
                wall.row([-4.9, -2.6, 2.6, 4.9], 1.1, SASH.but(w=1.3, h=1.9, head=None))
            else:
                wall.row(spread(4, f.half, 0.6), 1.1, SASH.but(w=1.3, h=1.9, head=None))
        bays = [-4.9, -2.6, 0, 2.6, 4.9] if i % 2 == 0 else spread(4, f.half, 0.6)
        for k in range(4):
            v = base + k * FLOOR
            with m.facade(f, v, v + FLOOR, brick) as wall:
                arch = 0.3 if k == 3 else 0
                style = SASH.but(arch=arch, head=None, surround=LIMESTONE) if k == 3 else SASH
                wall.row(bays, v + 0.7, style)
        for u in [(a + b) / 2 for a, b in zip(bays, bays[1:])]:
            m.bar(f, u - 0.18, u + 0.18, base + 0.25, top - 0.25, 0, 0.07, brick)
    m.band(body, base - 0.1, LIMESTONE, 0.14, 0.3)
    m.band(body, base + 3 * FLOOR, LIMESTONE, 0.09, 0.2)
    m.quoins(body, base + 0.2, top - 0.1, LIMESTONE)
    m.dentils(body, top - 0.12, LIMESTONE, 0.6, 0.22, 0.26)
    m.cornice(body, top + 0.1, LIMESTONE, 0.6, 0.6)
    m.flat_roof(body, top + 0.3, brick, 0.9, LIMESTONE)
    front = edges(body)[0]
    m.steps(front, 0, 2.6, 0.55, 3, 0.32, LIMESTONE)
    for s in (-1, 1):
        m.column(s * 1.2, front.origin.y - 0.75, 0.55, 3.15, 0.15, LIMESTONE)
    m.bar(front, -1.6, 1.6, 3.15, 3.5, 0, 1.05, LIMESTONE)
    for k in (1, 3):
        for u in (-4.9, 4.9):
            m.balcony(front, u, base + (k - 1) * FLOOR + 0.62, 1.9, 0.55, "bars", LIMESTONE, DARK, 0.12)
    rooftop(m, 0, 0.5, top + 0.45, brick, "wood")
    for x in (-5.6, 5.6):
        m.chimney(x, 5.0, top + 0.4, top + 2.6, brick, 0.6, 1.2, 1)


def mansard(m):
    """Pale stone, iron balconies and a steep zinc roof full of dormers."""
    body = rounded(0, 0.2, 13.4, 13, 2.2, 3, (0, 1, 0, 0))
    base, floors, zinc = 4.0, 4, Finish("seam", 0x6D7A84)
    top = base + floors * FLOOR
    m.core(-0.3, 0.6, 11.8, 11.4, 0, top, 0.75)
    m.far.append(("roof", 0, 0.2, 11.8, 11.4, top, top + 3.6))
    tall = Window(1.05, 2.1, cols=2, rows=3, surround=PALE, sill=None)
    for f in edges(body):
        count = max(1, round(2 * f.half / 2.15))
        with m.facade(f, 0, base, LIMESTONE) as wall:
            if f.half < 1:
                wall.hole(0, 0.05, 2 * f.half - 0.1, 3.0)
                m.pane(f, outline(0, 0.05, 2 * f.half - 0.1, 3.0), -0.15)
            else:
                bays = max(1, round(2 * f.half / 3.3))
                for k, u in enumerate(spread(bays, f.half, 0.25)):
                    wall.shopfront(u, 0.06, 2 * (f.half - 0.25) / bays - 0.55, 3.05, WALNUT, 3, door=1 if k % 2 == 0 else None)
        for k in range(floors):
            v = base + k * FLOOR
            with m.facade(f, v, v + FLOOR, LIMESTONE) as wall:
                if f.half < 1:
                    wall.window(0, v + 0.55, tall.but(w=0.75))
                else:
                    wall.row(spread(count, f.half, 0.2), v + 0.4, tall.but(shutters=WHITE if k in (1, 2) else None, w=0.95))
    m.band(body, base - 0.18, LIMESTONE, 0.2, 0.32)
    for k in (0, 3):
        z = base + k * FLOOR + 0.2
        m.ring(body, [(0, z - 0.12), (0.75, z - 0.12), (0.75, z), (0, z)], LIMESTONE)
        rail = offset(body, 0.68)
        m.railing(rail + rail[:1], z, "bars", DARK, 0.95)
    for k in (1, 2):
        for f in edges(body):
            if f.half > 1:
                for u in spread(max(1, round(2 * f.half / 2.15)), f.half, 0.2):
                    m.bar(f, u - 0.6, u + 0.6, base + k * FLOOR + 0.35, base + k * FLOOR + 0.42, 0, 0.2, DARK, back=True)
                    m.bar(f, u - 0.6, u + 0.6, base + k * FLOOR + 1.2, base + k * FLOOR + 1.27, 0.14, 0.2, DARK, back=True)
    m.cornice(body, top - 0.1, LIMESTONE, 0.5, 0.55)
    # Steep lower slope, shallow cap.
    z = top + 0.4
    m.ring(body, [(0.1, z), (-0.35, z + 1.5), (-1.25, z + 3.1)], zinc)
    m.ring(body, [(-1.2, z + 3.05), (-1.12, z + 3.2), (-1.45, z + 3.25), (-2.1, z + 3.5)], zinc)
    m.face([(x, y, z + 3.5) for x, y in offset(body, -2.1)], zinc)
    for f in edges(body):
        if f.half < 1:
            continue
        for u in spread(max(1, round(2 * f.half / 2.6)), f.half, 0.6):
            m.dormer(f.moved(n=0.16), u, z + 0.25, Window(0.95, 1.55, cols=2, rows=2, arch=0.3, inset=0.08), 1.6, WHITE, zinc, 0.35)
    for x, y in ((-5.2, 1.0), (5.0, 1.4), (-1.5, 5.0)):
        m.chimney(x, y, z + 1.5, z + 5.0, LIMESTONE, 0.7, 1.7, 1)
        for k in (-0.5, 0.5):
            m.cylinder(x, y + k, z + 5.0, z + 5.5, 0.13, Finish("smooth", 0xA7603F), 8)
    for u in (-3.6, -0.3):
        m.awning(edges(body)[0], u - 0.4, 3.35, 2.9, 1.1, 0.5, ACCENT, True)


def garden(m):
    """Terraces stepping back floor by floor, each with its own garden."""
    cedar = Finish("wood", 0x9C6A42)
    floors, step_ = 5, 1.75
    back = 7.2
    for k in range(floors):
        v = k * FLOOR
        w = 15.0 - (1.1 * k if k > 1 else 0)
        front = -5.8 + k * step_
        d = back - front
        y = (front + back) / 2
        x = 0.35 * (k % 2) - (0.5 * k if k > 1 else 0)
        body = rect(x, y, w, d)
        m.core(x, y, w - 1.2, d - 1.2, v, v + FLOOR)
        for i, f in enumerate(edges(body)):
            with m.facade(f, v, v + FLOOR, RENDER if k % 2 == 0 else cedar) as wall:
                if i == 0:
                    bays = 3 if k < 3 else 2
                    for j, u in enumerate(spread(bays, f.half, 0.35)):
                        wall.shopfront(u, v + 0.2, 2 * (f.half - 0.35) / bays - 0.7, 2.4, DARK, 4, door=j % 4, inset=0.35, base=0.0)
                else:
                    wall.row(spread(max(2, round(f.half / 1.9)), f.half), v + 0.85, Window(1.5, 1.55, cols=2, frame=DARK, sill=None))
        m.ring(body, [(0, v + FLOOR - 0.16), (0.32, v + FLOOR - 0.16), (0.32, v + FLOOR + 0.1), (-0.1, v + FLOOR + 0.1)], PALE)
        m.face([(a, b, v + FLOOR + 0.05) for a, b in body], Finish("leaves", 0x7C9450))
        if k:
            # The roof of the floor below is this home's garden.
            edge = front - step_ - 0.05
            m.face([(a, b, v + 0.12) for a, b in rect(x, front - step_ / 2, w, step_)], Finish("wood", 0xB08A62))
            m.railing([(x - w / 2, front), (x - w / 2, edge + 0.1), (x + w / 2, edge + 0.1), (x + w / 2, front)], v + 0.1, "glass")
            for u in spread(3, w / 2):
                m.planter(x + u, edge + 0.42, v + 0.1, w / 3 - 0.9, 0.5, 0.45, CONCRETE, SHRUB if k % 2 else HEDGE)
            m.blob(x + w / 2 - 0.7, front - 0.75, v + 1.35, 0.72, Finish("leaves", 0x55803A))
            m.post(x + w / 2 - 0.7, front - 0.75, v + 0.1, v + 0.9, 0.1, WALNUT)
    top = floors * FLOOR
    last = rect(x, y, w, d)
    m.flat_roof(last, top, RENDER, 0.35, PALE, Finish("leaves", 0x7C9450))
    m.solar(x - 1.4, y + 0.6, top + 0.15, 4, 1, 18)
    m.penthouse(x + 3.0, y + 0.9, top + 0.15, 2.4, 2.2, 2.2, cedar)
    for u in (-5.4, 0.2, 5.4):
        m.planter(u, -6.6, 0, 3.6, 0.8, 0.5, CONCRETE)


def villas(m):
    """A Mediterranean house: loggias, shutters, tiled roofs and a belvedere."""
    base, floor = 3.8, 3.2
    body = rect(-0.4, 1.4, 12.6, 9.6)
    eaves = base + 2 * floor
    m.core(-0.4, 2.5, 11.8, 6.6, 0, eaves)
    tall = Window(1.05, 1.8, cols=2, rows=3, shutters=ACCENT, surround=PALE, frame=CREAM)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, RENDER) as wall:
            if i == 0:
                # An open loggia with a second wall behind it.
                for u in spread(5, 5.6):
                    wall.hole(u, 0.25, 1.62, 2.95, 0.81)
                    shape = outline(u, 0.25, 1.62, 2.95, 0.81)
                    for a, b in zip(shape, shape[1:] + shape[:1]):
                        m.face([f.at(*a, 0), f.at(*b, 0), f.at(*b, -0.45), f.at(*a, -0.45)], PALE)
                    m.surround(f, u, 0.25, Window(1.62, 2.95, arch=0.81, surround=PALE), 0.14, 0.05)
                inner = f.moved(n=-1.7)
                with m.facade(inner, 0, base, Finish("plaster", 0xD9A878)) as rear:
                    rear.door(0, 0.25, 1.5, 2.3, OAK, leaves=2, fanlight=0.4)
                    rear.row([-4.4, -2.2, 2.2, 4.4], 0.9, tall.but(shutters=None))
                # Just above the arches' own sills, which would show through.
                m.face([f.at(-6.2, 0.28, -0.02), f.at(6.2, 0.28, -0.02), f.at(6.2, 0.28, -1.7), f.at(-6.2, 0.28, -1.7)], PAVING)
            else:
                wall.row(spread(5 if i == 2 else 3, f.half, 0.4), 1.0, tall.but(shutters=None))
        for k in range(2):
            v = base + k * floor
            with m.facade(f, v, v + floor, RENDER) as wall:
                us = spread(5 if i % 2 == 0 else 3, 5.6 if i == 0 else f.half, 0 if i == 0 else 0.4)
                for u in us:
                    if i == 0 and k == 0 and abs(u) < 3:
                        wall.door(u, v + 0.2, 1.05, 2.3, CREAM, leaves=2, glazed=True)
                    else:
                        wall.window(u, v + 0.65, tall.but(arch=0.4 if k else 0, shutters=None if k else ACCENT))
        m.bar(f, -f.half, f.half, 0, 0.45, 0, 0.06, RUBBLE, under=False)
    front = edges(body)[0]
    m.band(body, base - 0.12, PALE, 0.12, 0.24)
    m.band(body, base + floor - 0.1, PALE, 0.07, 0.16)
    m.balcony(front, 0, base + 0.2, 6.8, 1.2, "bars", PALE, DARK, 0.2, PALE)
    for f in edges(body):
        for u in spread(int(f.half * 2 / 0.8), f.half):
            m.bar(f, u - 0.07, u + 0.07, eaves - 0.24, eaves - 0.03, 0, 0.5, WALNUT)
    m.hip(-0.4, 1.4, 12.6, 9.6, eaves, 2.4, CLAY, 0.75)
    # Belvedere.
    tx, ty, tw = 3.4, 3.0, 3.8
    high = eaves + 4.4
    m.core(tx, ty, tw - 0.8, tw - 0.8, eaves - 0.5, high - 0.3)
    for f in sides(tx, ty, tw, tw):
        with m.facade(f, eaves, high, RENDER) as wall:
            wall.row([-0.95, 0.0, 0.95], eaves + 2.0, Window(0.66, 1.75, cols=1, rows=2, arch=0.33, surround=PALE, frame=CREAM, sill=None))
        m.bar(f, -1.7, 1.7, eaves + 1.8, eaves + 1.98, 0, 0.12, PALE)
    m.hip(tx, ty, tw, tw, high, 1.3, CLAY, 0.5)
    m.lathe(tx, ty, [(0.1, high + 1.4), (0.16, high + 1.6), (0.05, high + 1.8), (0, high + 2.5)], DARK, 8)
    m.chimney(-4.4, 3.4, eaves + 0.6, eaves + 3.0, RENDER, 0.9, 0.7, 2)
    m.yard(-0.4, -5.3, 11.4, 3.8, Finish("paving", 0xC79A72))
    for x in (-5.9, 5.2):
        m.cypress(x, -5.4, 5.6)
        m.cypress(x + (0.9 if x < 0 else -0.9), -6.1, 4.3, radius=0.45)
    for x in (-3.0, 2.2):
        m.planter(x, -4.6, 0, 0.8, 0.8, 0.6, Finish("smooth", 0xB0623F))


def deco(m):
    """Buff brick piers that rise through stepped setbacks to a crown."""
    buff, accent = Finish("brick", 0xC4A273), Finish("ceramic.accent")
    base, floors = 4.2, 6
    body = rect(0, 0.3, 14, 13)
    top = base + floors * FLOOR
    steel = Window(1.35, 1.8, cols=3, rows=2, frame=DARK, sill=None, inset=0.22)

    def shaft(f, low, count, bays, margin):
        us = spread(bays, f.half, margin)
        for k in range(count):
            v = low + k * FLOOR
            with m.facade(f, v, v + FLOOR, buff) as wall:
                wall.row(us, v + 0.85, steel)
            for u in us:
                m.bar(f, u - 0.68, u + 0.68, v + 0.12, v + 0.78, 0, 0.03, accent)
        gap = (us[1] - us[0]) / 2 if len(us) > 1 else 1.2
        for u in [us[0] - gap] + [u + gap for u in us]:
            m.bar(f, u - 0.2, u + 0.2, low, low + count * FLOOR + 0.75, 0, 0.24, buff)
            m.bar(f, u - 0.26, u + 0.26, low + count * FLOOR + 0.75, low + count * FLOOR + 1.0, 0, 0.3, LIMESTONE)

    m.core(0, 0.3, 13, 12, 0, top)
    for i, f in enumerate(edges(body)):
        with m.facade(f, 0, base, LIMESTONE) as wall:
            if i == 0:
                wall.shopfront(-4.5, 0.06, 3.6, 3.1, BRONZE, 3)
                wall.shopfront(4.5, 0.06, 3.6, 3.1, BRONZE, 3)
                wall.shopfront(0, 0.06, 2.6, 3.3, BRONZE, 2, door=0, base=0.0, inset=0.6)
            else:
                for u in spread(3, f.half, 0.6):
                    wall.shopfront(u, 0.06, 3.0, 3.1, BRONZE, 3, base=0.8)
        shaft(f, base, floors, 5 if i % 2 == 0 else 5, 0.75)
    m.band(body, base - 0.2, LIMESTONE, 0.3, 0.35)
    front = edges(body)[0]
    m.bar(front, -2.0, 2.0, 3.55, 3.85, 0, 1.6, BRONZE)
    for k in range(3):
        m.bar(front, -0.9 + k * 0.28, 0.9 - k * 0.28, 4.3 + k * 0.55, 4.85 + k * 0.55, 0.2, 0.34 + 0.06 * (3 - k), LIMESTONE)
    m.flat_roof(body, top, buff, 0.8, LIMESTONE)
    second = rect(0, 0.6, 10.2, 9.4)
    m.core(0, 0.6, 9.4, 8.6, top, top + FLOOR)
    for f in edges(second):
        shaft(f, top, 1, 4, 0.5)
    crown = top + FLOOR
    m.flat_roof(second, crown, buff, 0.8, LIMESTONE)
    third = rect(0, 0.8, 5.6, 5.2)
    for f in edges(third):
        with m.facade(f, crown, crown + 2.7, buff) as wall:
            wall.row(spread(3, f.half, 0.3), crown + 0.8, Window(0.7, 1.4, cols=1, rows=2, frame=DARK, sill=None))
    m.ring(third, [(0.16, crown + 2.7), (0.16, crown + 3.0), (-0.7, crown + 3.0), (-0.7, crown + 3.7), (-1.3, crown + 3.7), (-1.3, crown + 4.3)], LIMESTONE)
    m.face([(x, y, crown + 4.3) for x, y in offset(third, -1.3)], COPPER)
    m.lathe(0, 0.8, [(0.5, crown + 4.3), (0.32, crown + 5.0), (0.1, crown + 5.4), (0.05, crown + 8.0), (0, crown + 8.1)], COPPER, 8)
    for x, y in ((-5.9, -4.9), (4.7, -4.9)):
        m.planter(x + 0.6, y, top + 0.15, 2.6, 0.7, 0.5, CONCRETE)
    m.cooler(-5.9, 3.4, top + 0.15)
    m.cooler(5.9, 3.4, top + 0.15)


def crescent(m):
    """Sweeping round balconies in white bands, with a garden on the roof."""
    floors, base = 8, 3.6
    shell = rounded(0, 0.4, 11.6, 10.6, 3.0, 5)
    m.core(0, 0.4, 8.6, 7.6, 0, base + (floors - 1) * FLOOR, 2.2)
    band = Finish("smooth.wall")
    lobby = rounded(0, 0.4, 10.6, 9.6, 2.6, 5)
    rooms = lambda f: max(1, round(2 * f.half / 3))
    for f in edges(lobby):
        m.glazing(f, -f.half, f.half, 0.05, base - 0.2, 0, cols=max(1, round(f.half * 2 / 1.3)), rows=1, bar=BRONZE, rooms=rooms(f))
    for a in range(8):
        t = math.pi * (a + 0.5) / 4
        m.cylinder(5.6 * math.cos(t), 0.4 + 5.1 * math.sin(t), 0, base, 0.24, WHITE, 10)
    for k in range(floors - 1):
        v = base + k * FLOOR
        # Each floor turns its deep side a little further round.
        shift = 0.55 * math.sin(k * 0.9)
        deck = rounded(shift * 0.8, 0.2 - 0.35 * math.cos(k * 0.9), 14.2, 13.2, 4.4, 6)
        m.slab(deck, v - 0.24, v + 0.1, WHITE, Finish("wood", 0xA9825A), PALE, True)
        m.ring(offset(deck, -0.05), [(0, v + 0.1), (0, v + 0.62), (-0.1, v + 0.62), (-0.1, v + 0.1)], band, True)
        m.ring(offset(deck, -0.08), [(0, v + 0.98), (0.03, v + 1.06), (-0.05, v + 1.06), (-0.05, v + 0.98)], STEEL, True)
        for i, f in enumerate(edges(shell)):
            wide = f.half > 1
            m.glazing(f, -f.half, f.half, v + 0.1, v + FLOOR - 0.24, 0, cols=4 if wide else 1, rows=1, bar=DARK, rooms=rooms(f))
            if wide:
                for u in (-f.half + 0.1, 0.0, f.half - 0.1):
                    m.bar(f, u - 0.32, u + 0.32, v + 0.1, v + FLOOR - 0.24, 0, 0.1, OAK, under=False)
        for t in (0.6 + k * 1.1, 2.6 + k * 0.7, 4.4 + k * 0.9):
            m.blob(shift * 0.8 + 5.9 * math.cos(t), 0.2 + 5.5 * math.sin(t), v + 0.62, 0.42)
    top = base + (floors - 1) * FLOOR
    roof = rounded(0, 0.2, 13.4, 12.4, 4.0, 6)
    m.slab(roof, top - 0.24, top + 0.15, WHITE, PAVING, PALE, True)
    m.ring(offset(roof, -0.1), [(0, top + 0.15), (0, top + 0.75), (-0.12, top + 0.75), (-0.12, top + 0.15)], band, True)
    m.penthouse(1.6, 3.0, top + 0.15, 4.4, 3.0, 2.6, PALE)
    m.pergola(-1.6, -2.2, top + 0.15, 6.0, 3.8, 2.4, OAK, 11)
    for x, y, w, d in ((3.6, -2.4, 1.0, 4.0), (-5.0, 1.2, 1.0, 3.2), (-1.5, -4.9, 4.4, 0.7)):
        m.planter(x, y, top + 0.15, w, d, 0.5, CONCRETE)
    m.cooler(-2.4, 3.8, top + 0.15)


def twin(m):
    """Two slim slabs of different height, joined by a glazed stair."""
    m.cladding = "panel"
    left_, right_ = 9, 7
    for s, floors, x, y, panel in ((-1, left_, -3.9, 1.2, ACCENT), (1, right_, 3.9, -0.9, Finish("wood", 0xA9743F))):
        body = rect(x, y, 6.4, 11.0)
        top = floors * FLOOR + 0.6
        m.core(x, y, 5.4, 9.8, 0, top)
        front, east, north, west = edges(body)
        for k in range(floors):
            v = 0.0 if k == 0 else k * FLOOR + 0.6
            h = FLOOR + 0.6 if k == 0 else FLOOR
            wall_finish = CONCRETE if k == 0 else RENDER
            with m.facade(front, v, v + h, wall_finish) as f:
                if k == 0:
                    f.shopfront(0, 0.06, 5.2, 3.0, DARK, 4, door=1, base=0.0)
                else:
                    f.shopfront(0, v + 0.12, 5.3, 2.55, DARK, 4, door=k % 4, inset=0.2, base=0.0)
            for i, side in enumerate((east, north, west)):
                with m.facade(side, v, v + h, wall_finish) as f:
                    if i == 1:
                        f.row([-1.6, 1.6], v + 0.9, Window(1.5, 1.5, cols=2, frame=DARK, sill=None))
                    else:
                        f.row([-3.9, -1.3, 1.3, 3.9], v + 0.75, Window(1.25, 1.75, cols=2, frame=DARK, sill=None))
                        if k:
                            for u in (-2.6, 2.6):
                                m.bar(side, u - 0.62, u + 0.62, v + 0.75, v + 2.5, 0, 0.045, panel)
            if k:
                m.balcony(front, 0, v + 0.1, 6.0, 1.45, "bars", PALE, DARK)
                m.bar(front, -2.93 if k % 2 else 0.6, -0.6 if k % 2 else 2.93, v + 0.1, v + 1.1, 1.36, 1.44, panel, back=True)
                for u in (-2.98, 2.98):
                    m.bar(front, u - 0.06, u + 0.06, v + 0.1, v + FLOOR - 0.08, 0, 1.4, RENDER)
        m.flat_roof(body, top, RENDER, 0.7, WHITE)
        m.solar(x, y - 1.4, top + 0.15, 4, 2)
        m.cooler(x - 1.4, y + 3.6, top + 0.15)
        m.penthouse(x + 1.2, y + 3.2, top + 0.15, 2.4, 2.4, 2.3, CONCRETE)
    high = left_ * FLOOR + 1.6
    f = Frame((0, -3.2, 0), 0, 0.72)
    m.glazing(f, -0.72, 0.72, 0.05, high, 0, cols=1, rows=left_ * 2, bar=DARK, rooms=1)
    b = Frame((0, 5.0, 0), 180, 0.72)
    m.glazing(b, -0.72, 0.72, 0.05, high, 0, cols=1, rows=left_, bar=DARK, rooms=1)
    m.box(0, 0.9, high, 1.5, 8.3, 0.2, DARK)
    for x, low, turn in ((0.71, right_, 90), (-0.71, left_, 270)):
        m.glazing(Frame((x, 0.9, 0), turn, 4.1), -4.1, 4.1, low * FLOOR + 0.6, high, 0, cols=6, rows=2, bar=DARK, rooms=2)
    m.bar(f, -0.72, 0.72, 3.0, 3.2, 0, 1.7, ACCENT)
    m.planter(-3.9, -6.3, 0, 5.0, 0.8, 0.5, CONCRETE)


def lofts(m):
    """A warehouse turned into homes: brick piers, steel windows, a tank."""
    brick = Finish("brick", 0x7E4636)
    body = rect(0, 0.2, 14.2, 13.2)
    floors, floor = 6, 3.5
    top = floors * floor + 0.5
    grid = Window(3.3, 2.55, cols=5, rows=3, frame=DARK, sill=GREY_STONE, inset=0.24, bar=0.09)
    m.core(0, 0.2, 13.2, 12.2, 0, top)
    for i, f in enumerate(edges(body)):
        bays = spread(3, f.half, 0.45)
        for k in range(floors):
            v = 0.5 + k * floor if k else 0
            with m.facade(f, v, 0.5 + (k + 1) * floor, brick) as wall:
                for j, u in enumerate(bays):
                    if k == 0:
                        wall.shopfront(u, 0.06, 3.4, 3.1, DARK, 4, door=1 if i == 0 and j == 1 else None)
                    elif k == floors - 1:
                        wall.window(u, v + 0.6, grid.but(arch=0.7, h=2.6))
                    else:
                        wall.window(u, v + 0.6, grid)
        gap = (bays[1] - bays[0]) / 2
        for u in [bays[0] - gap] + [u + gap for u in bays]:
            u = max(-f.half + 0.36, min(f.half - 0.36, u))
            m.bar(f, u - 0.36, u + 0.36, 0, top - 0.3, 0, 0.2, brick)
            m.bar(f, u - 0.42, u + 0.42, 0, 0.7, 0, 0.27, GREY_STONE, under=False)
        for k in range(1, floors):
            m.bar(f, -f.half, f.half, k * floor + 0.35, k * floor + 0.65, 0, 0.1, DARK if k == 1 else GREY_STONE)
        # Tie plates.
        for k in range(2, floors):
            for u in [u + gap for u in bays[:-1]]:
                m.bar(f, u - 0.16, u + 0.16, k * floor + 0.34, k * floor + 0.66, 0.2, 0.25, DARK)
    m.dentils(body, top - 0.35, brick, 0.5, 0.24, 0.3)
    m.cornice(body, top - 0.05, brick, 0.45, 0.45)
    m.flat_roof(body, top + 0.2, brick, 0.8, GREY_STONE)
    front = edges(body)[0]
    m.bar(front, -2.4, 2.4, 3.35, 3.5, 0, 1.5, DARK)
    for u in (-2.2, 2.2):
        m.tube([front.at(u, 4.9, 0.2), front.at(u, 3.5, 1.4)], 0.035, DARK, 4)
    z = top + 0.35
    # A recessed glass storey for the best home.
    pent = rect(1.4, 1.6, 8.6, 7.2)
    m.core(1.4, 1.6, 7.8, 6.4, z, z + 2.8)
    for f in edges(pent):
        m.glazing(f, -f.half, f.half, z, z + 2.9, 0, cols=round(f.half * 2 / 1.2), rows=2, bar=DARK)
    m.slab(rect(1.4, 1.4, 9.8, 8.4), z + 2.9, z + 3.2, DARK, DECK, PALE)
    m.tank(-5.0, 3.6, z, 1.15, 2.2, 2.8, WALNUT)
    m.planter(1.0, -4.6, z, 7.0, 0.7, 0.5, CORTEN)
    m.pergola(-4.6, -2.6, z, 3.2, 4.4, 2.4, DARK, 8)
    m.solar(1.4, 2.0, z + 3.2, 5, 2, 12)


CORTEN = Finish("smooth", 0x8C4F30)


def timber(m):
    """A white frame filled with boards, deep loggias and hanging plants."""
    larch = Finish("wood", 0xB98452)
    floors, base = 7, 3.8
    w, d, y = 14.0, 11.4, 0.6
    body = rect(0, y, w, d)
    top = base + floors * FLOOR
    m.core(0, y, w - 4.0, d - 4.0, 0, top, 2.0)
    for i, f in enumerate(edges(body)):
        bays = 4 if i % 2 == 0 else 3
        size = 2 * f.half / bays
        for k in range(bays):
            u = -f.half + size * (k + 0.5)
            if i == 0 and k == 1:
                m.glazing(f.moved(n=-1.4), u - size / 2, u + size / 2, 0.05, base, 0, 3, 2, larch, rooms=1)
            else:
                m.glazing(f.moved(n=-0.5), u - size / 2, u + size / 2, 0.05, base, 0, 3, 1, DARK, rooms=1)
            for floor in range(floors):
                v = base + floor * FLOOR
                open_ = (k + floor * 2 + i) % 3 != 0
                rear = f.moved(n=-1.5 if open_ else -0.22)
                a, b = u - size / 2, u + size / 2
                with m.facade(rear, v, v + FLOOR, larch, a, b) as wall:
                    if open_:
                        wall.shopfront(u, v + 0.15, size - 0.9, 2.5, WHITE, 3, door=floor % 3, inset=0.1, base=0.0)
                    else:
                        wall.window(u - size * 0.2, v + 0.6, Window(size * 0.36, 2.0, cols=1, frame=DARK, sill=None))
                        wall.window(u + size * 0.24, v + 1.1, Window(size * 0.28, 1.5, cols=1, frame=DARK, sill=None))
                if open_:
                    for e, s in ((a, 1), (b, -1)):
                        q = [f.at(e, v, 0), f.at(e, v, -1.5), f.at(e, v + FLOOR, -1.5), f.at(e, v + FLOOR, 0)]
                        m.face(q if s < 0 else q[::-1], larch)
                    m.face([f.at(a, v + 0.13, 0), f.at(b, v + 0.13, 0), f.at(b, v + 0.13, -1.5), f.at(a, v + 0.13, -1.5)], PALE)
                    m.face([f.at(a, v + FLOOR - 0.13, -1.5), f.at(b, v + FLOOR - 0.13, -1.5), f.at(b, v + FLOOR - 0.13, 0), f.at(a, v + FLOOR - 0.13, 0)], larch)
                    p, q = f.at(a + 0.1, 0, -0.08), f.at(b - 0.1, 0, -0.08)
                    if (floor + k) % 2:
                        m.railing([(p.x, p.y), (q.x, q.y)], v + 0.1, "bars", DARK, 1.0)
                    else:
                        m.bar(f, a + 0.14, b - 0.14, v + 0.1, v + 0.75, -0.55, -0.05, WHITE, back=True)
                        for j in range(4):
                            c = f.at(a + size * (j + 0.7) / 4.4, v + 0.85, -0.22)
                            m.blob(*c, 0.36, SHRUB if j % 2 else HEDGE, 1.1)
        for k in range(bays + 1):
            u = max(-f.half + 0.14, min(f.half - 0.14, -f.half + size * k))
            m.bar(f, u - 0.14, u + 0.14, 0, top + 0.1, -0.5, 0.1, WHITE, under=False)
        for floor in range(floors + 1):
            v = base + floor * FLOOR
            m.bar(f, -f.half, f.half, v - 0.13, v + 0.13, -0.5, 0.085, WHITE, ends=False)
    m.flat_roof(body, top, WHITE, 0.6, WHITE, Finish("leaves", 0x86984E))
    m.solar(-1.6, 1.4, top + 0.2, 8, 3, 16)
    m.penthouse(4.9, 4.0, top + 0.15, 3.0, 3.0, 2.6, larch)
    for u in (-5.2, 1.7, 5.2):
        m.planter(u, -6.2, 0, 2.6, 0.8, 0.5, CONCRETE)


def tower(m):
    """Fourteen floors with round corners and balconies that shift in turn."""
    m.cladding = "panel"
    floors, base = 13, 4.4
    m.core(0, 0.4, 10.0, 9.8, 0, base + floors * FLOOR, 0.7)
    podium = rect(0, 0.2, 15, 14.4)
    for i, f in enumerate(edges(podium)):
        with m.facade(f, 0, base, GREY_STONE) as wall:
            for j, u in enumerate(spread(4, f.half, 0.3)):
                wall.shopfront(u, 0.06, 2.9, 3.4, BRONZE, 3, door=1 if i == 0 and j in (1, 2) else None, base=0.0)
    m.flat_roof(podium, base, GREY_STONE, 0.6, LIMESTONE, PAVING)
    front = edges(podium)[0]
    m.bar(front, -3.6, 3.6, 3.7, 3.9, 0, 0.75, BRONZE)
    shaft = rounded(0, 0.4, 11.4, 11.0, 1.8, 3)
    top = base + floors * FLOOR
    for k in range(floors):
        v = base + k * FLOOR
        for i, f in enumerate(edges(shaft)):
            if f.half < 1:
                m.glazing(f, -f.half, f.half, v + 0.12, v + FLOOR - 0.12, 0, 1, 1, DARK, rooms=1)
            else:
                with m.facade(f, v + 0.12, v + FLOOR - 0.12, RENDER) as wall:
                    wall.row([-2.45, 0, 2.45], v + 0.45, Window(1.75, 2.2, cols=2, frame=DARK, sill=None, inset=0.12))
        m.ring(shaft, [(0, v - 0.12), (0.12, v - 0.12), (0.12, v + 0.12), (0, v + 0.12)], WHITE)
        sides_ = [f for f in edges(shaft) if f.half > 1]
        if k:
            for i, f in enumerate(sides_):
                u = 1.9 if (k // 2 + i) % 2 else -1.9
                m.balcony(f, u, v + 0.12, 4.1, 1.35, "glass", WHITE, STEEL, 0.24)
                if k % 2:
                    p = f.at(u + 1.4, 0, 0.8)
                    m.blob(p.x, p.y, v + 0.6, 0.4)
    m.ring(shaft, [(0, top - 0.12), (0.4, top - 0.12), (0.4, top + 0.3), (-0.2, top + 0.3)], WHITE)
    m.flat_roof(shaft, top + 0.25, RENDER, 0.9, WHITE, PAVING)
    crown = rounded(0, 0.8, 7.4, 6.8, 1.4, 3)
    z = top + 0.4
    for f in edges(crown):
        m.glazing(f, -f.half, f.half, z, z + 3.0, 0, max(1, round(f.half * 2 / 1.1)), 1, DARK)
    m.slab(offset(crown, 0.5), z + 3.0, z + 3.4, WHITE, DECK, PALE)
    m.slab(rect(0.4, 1.4, 4.0, 3.2), z + 3.4, z + 5.4, ZINC, DECK)
    m.cooler(-1.9, -1.2, z + 3.4)
    m.tube([(1.4, 1.4, z + 5.4), (1.4, 1.4, z + 9.6)], 0.07, STEEL, 5)
    for x, y, w, d in ((-6.6, -3.2, 0.9, 5.2), (6.6, -3.2, 0.9, 5.2), (0, 6.6, 8.0, 0.8)):
        m.planter(x, y, base + 0.15, w, d, 0.55, CONCRETE)


def stacks(m):
    """Boxes of terracotta and glass, pulled apart by planted terraces."""
    rust, sand = Finish("ceramic", 0xB56A45), Finish("ceramic", 0xD8C3A0)
    parts = [(0.0, 0.0, 14.2, 13.2, 4, sand), (-0.9, 0.7, 11.8, 11.0, 5, rust), (0.9, 0.2, 11.0, 10.4, 5, sand)]
    z = 0.0
    for n, (x, y, w, d, floors, skin) in enumerate(parts):
        body = rect(x, y, w, d)
        m.core(x, y, w - 1.0, d - 1.0, z, z + floors * FLOOR)
        for i, f in enumerate(edges(body)):
            count = round(f.half * 2 / 2.3)
            for k in range(floors):
                v = z + k * FLOOR
                if n == 0 and k == 0:
                    m.glazing(f, -f.half, f.half, 0.05, FLOOR - 0.1, 0, count, 1, BRONZE)
                    continue
                us = spread(count, f.half, 0.2)
                with m.facade(f, v, v + FLOOR, skin) as wall:
                    for j, u in enumerate(us):
                        wide = 1.75 if (j + k) % 3 else 1.2
                        wall.window(u, v + 0.35, Window(wide, 2.35, cols=1 if wide < 1.5 else 2, frame=DARK, sill=None, inset=0.3))
                for j, u in enumerate(us):
                    if (j + k) % 3 == 0:
                        for q in range(3):
                            a = u + 0.72 + q * 0.16
                            m.bar(f, a - 0.04, a + 0.04, v + 0.25, v + 2.8, 0, 0.2, BRONZE)
                    if (j * 2 + k + i) % 5 == 1:
                        m.balcony(f, u, v + 0.3, 2.0, 0.9, "bars", PALE, DARK, 0.12)
            m.bar(f, -f.half, f.half, z + floors * FLOOR - 0.12, z + floors * FLOOR + 0.12, 0, 0.12, WHITE)
        z += floors * FLOOR
        m.flat_roof(body, z, skin, 0.7, WHITE, Finish("leaves", 0x7C9450) if n < 2 else DECK)
        if n < 2:
            # An open storey with a garden parts the boxes.
            up = parts[n + 1]
            for sx in (-1, 1):
                for sy in (-1, 1):
                    m.post(up[0] + sx * (up[2] / 2 - 0.6), up[1] + sy * (up[3] / 2 - 0.6), z, z + 2.9, 0.5, CONCRETE)
            hall = rect(up[0], up[1], up[2] - 4.5, up[3] - 4.5)
            for f in edges(hall):
                m.glazing(f, -f.half, f.half, z + 0.1, z + 2.9, 0, 4, 1, DARK, rooms=1)
            for a in range(9):
                t = a * 2 * math.pi / 9 + n
                px, py = x + (w / 2 - 1.0) * max(-1, min(1, 1.25 * math.cos(t))), y + (d / 2 - 1.0) * max(-1, min(1, 1.25 * math.sin(t)))
                m.blob(px, py, z + 0.75, 0.72, SHRUB if a % 2 else HEDGE, 1.2)
            z += 2.9
            m.face([(a, b, z) for a, b in rect(*up[:4])][::-1], PALE)
    x, y, w, d, *_ = parts[2]
    m.penthouse(x + 2.2, y + 2.2, z + 0.15, 3.6, 3.2, 2.7, sand)
    m.solar(x - 1.6, y + 0.8, z + 0.15, 4, 3, 16)
    m.cooler(x + 2.6, y - 2.4, z + 0.15)
    m.bar(sides(*parts[0][:4])[0], -2.4, 2.4, 2.85, 3.1, 0, 1.0, BRONZE)


# Modern blocks that suit every nation, and Western styles that none uses yet.
DESIGNS = [crescent, twin, tower]
SPARE = [walkup, mansard, garden, villas, deco, lofts, timber, stacks]
