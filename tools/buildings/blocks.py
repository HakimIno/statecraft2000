"""Apartment houses and towers, for eight households and more."""
from kit import *

FLOOR = 3.1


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


# Modern blocks that suit every nation, and Western styles that none uses yet.
DESIGNS = [crescent, twin, tower]
