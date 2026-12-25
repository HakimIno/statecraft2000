"""The ships that call at the harbour. They sail, so each is a model by itself, made of
the parts in `shipyard.py`: a ferry for cars and people as they cross to the islands, a
feeder that carries containers along the coast, and a boat that fishes at night.

A ship floats at zero, its bow looks along X and its left side to the back. It lies
evenly about zero, since the client turns it about its middle. The client knows its size
and where a crane may put containers: `build` and `SLOTS` in `ships.rs`."""
from shipyard import *

from harbour import CONTAINERS, container, even, sized
from weather import fish_box

GLOW = Finish("lamp", 0xF7EBC4)


@even
@sized(56, 12)
def ferry(m):
    """A ferry for cars and people: a ramp at the stern, a deck for cars behind openings
    in the side, two decks of saloons with a promenade around them, the bridge with its
    wings, and two slim funnels, so that the cars have the middle of the ship."""
    m.sparing = True
    h = Hull(
        [(-27.0, 4.5, 5.15, 4.9), (-23, 5.05, 5.4, 4.9), (-12, 5.25, 5.45, 4.9), (4, 5.2, 5.45, 4.9), (12, 4.2, 5.3, 5.0), (18, 2.75, 4.6, 5.35), (22.5, 1.3, 3.4, 5.85), (25.6, 0.36, 1.65, 6.4), (27.0, 0.04, 0.22, 6.75)],
        2.3, flare=1.75, forefoot=5.0, rake=0.9,
    )
    stripe = Finish("plating", 0xD8D5CB)
    h.plates = [(0.38, BOTTOM), (0.62, BOOT), (2.45, LINER), (2.62, stripe), (2.80, LINER), (None, WHITE_PLATE)], DECK_GREEN, 84
    h.bar_along(m, -26.6, 14.5, 2.62, 0.10, DARK_IRON, 26)
    h.bar_along(m, -26.6, 12.0, 1.15, 0.13, RUBBER, 26)
    h.bulwark(m, 12.6, 26.6, 1.05, WHITE_PLATE, WHITE_IRON, 12, open_=(15.0, 17.6, 20.0))
    h.anchor(m, 21.4, 4.05, 0.85)
    h.name(m, 17.9, 4.35, 0.52, 4, Finish("smooth", 0x2C4A66))
    h.depths(m, 24.0)
    h.depths(m, -25.6)
    h.load_line(m, 0.0, 1.62)
    # Where the thruster is, below the water: a ring with a cross.
    for s in (-1, 1):
        f = h.frame(19.4, s, 1.45)
        m.tube([f.at(0.26 * math.cos(t), 1.45 + 0.26 * math.sin(t), 0.0) for t in (math.tau * k / 14 for k in range(15))], 0.03, WHITE_IRON, 4)
        for a in (-1, 1):
            m.tube([f.at(-0.18, 1.45 - 0.18 * a, 0.0), f.at(0.18, 1.45 + 0.18 * a, 0.0)], 0.025, WHITE_IRON, 3)
        # The openings of the deck for cars, with a rail in each, and scuttles before them.
        for x in (-23.6, -20.0, -16.4, -12.8):
            f = h.panel(x, s, 3.8)
            shape = soft_rect(0, 3.15, 2.5, 1.25, 0.34, 3)
            m.face([f.at(u, v, 0.035) for u, v in shape], INSIDE)
            rim(m, f, shape, 0.09, 0.10, WHITE_IRON)
            for v in (3.5, 3.85):
                m.tube([f.at(-1.2, v, 0.06), f.at(1.2, v, 0.06)], 0.022, YELLOW_IRON, 4)
            h.runs.append((x + 0.95, s, 3.08, 1.2, 0.26, 0.40))
        for k in range(11):
            scuttle(m, h.panel(-9.4 + 2.05 * k, s, 3.75), 0, 3.75, 0.19)
        for x in (-8.0, 2.4, 9.0):
            # Water from inside leaves through a pipe and marks the side.
            f = h.frame(x, s, 2.05)
            m.tube([f.at(0, 2.05, -0.05), f.at(0, 2.02, 0.10)], 0.085, DARK_IRON, 8)
            h.runs.append((x, s, 1.98, 1.4, 0.22, 0.55))
        # A door for the pilot, with the plate that keeps his ladder off the paint.
        f = h.panel(11.6, s, 3.8)
        hatchway(m, f, 0, 2.86, WHITE_IRON, 0.9, 1.5, False)
    # The ramp, folded up against the stern, in its frame.
    f = Frame((-27.0, 0, 0), 270)
    m.bar(f, -3.5, 3.5, 0.95, 4.85, -0.05, 0.03, INSIDE)
    m.bar(f, -3.2, 3.2, 1.05, 4.75, 0.03, 0.20, Finish("plating", 0x9BA3A2))
    for u in (-3.0, -1.8, -0.6, 0.6, 1.8, 3.0):
        m.bar(f, u - 0.05, u + 0.05, 1.15, 4.7, 0.20, 0.33, GREY_IRON)
    for v in (1.6, 2.6, 3.6, 4.55):
        m.bar(f, -3.15, 3.15, v, v + 0.09, 0.20, 0.30, GREY_IRON, ends=False)
    for k in range(10):
        m.bar(f, -3.0 + 0.6 * k, -2.7 + 0.6 * k, 1.08, 1.36, 0.205, 0.215, SAFETY if k % 2 else DARK_IRON, ends=False, under=False)
    for s in (-1, 1):
        m.bar(f, s * 3.62 - 0.16, s * 3.62 + 0.16, 0.8, 5.25, -0.05, 0.36, WHITE_IRON)
        m.tube([f.at(s * 3.62, 5.1, 0.25), f.at(s * 3.0, 3.0, 0.38)], 0.085, GREY_IRON, 6)
        m.tube([f.at(s * 3.45, 4.0, 0.33), f.at(s * 3.0, 2.95, 0.38)], 0.05, ALUMINIUM, 6)
        glyph(m, f, s * 4.35, 3.6, 0.5, Finish("smooth", 0x2C4A66), 0.01)

    # Between the decks: posts along the edge, and lamps under what they carry.
    deck, second, sun = 4.9, 7.55, 10.15
    lower, upper = prow(-19.6, 16.0, 4.2, 4.6), prow(-14.8, 13.0, 4.1, 3.8)
    storey(m, lower, deck, 2.5, WHITE_PLATE, (1.12, 0.86, 1.62), 0.98, doors=(-17.6, -6.2, 6.6))
    level(m, prow(-22.6, 17.0, 5.42, 5.6), second)
    storey(m, upper, second, 2.45, WHITE_PLATE, (1.12, 0.86, 1.62), 0.95, doors=(-13.2, 2.2))
    # A line in the colour of the company runs around the upper saloon.
    m.slab(prow(-14.79, 13.014, 4.114, 3.8), second + 0.28, second + 0.52, LINER)
    level(m, prow(-17.6, 13.9, 5.0, 4.6), sun)
    around = prow(-22.5, 16.9, 5.34, 5.55)
    m_edge = [(*p, second + 0.05) for p in around]
    rails(m, m_edge + m_edge[:1], 1.05, WHITE_IRON, 4, 1.5, SEAT)
    for s in (-1, 1):
        rails(m, [(x, s * (y - 0.1), z) for x, y, z in h.path(-26.8, 12.4, 0, 10)], 1.05, WHITE_IRON, 4, 1.6, SEAT)
        for k in range(8):
            x = -21.4 + 4.35 * k
            m.tube([(x, s * 5.18, deck), (x, s * 5.18, second - 0.16)], 0.075, WHITE_IRON, 8)
            for a in (-1, 1):
                m.tube([(x, s * 5.18, second - 0.62), (x + a * 0.42, s * 5.18, second - 0.17)], 0.035, WHITE_IRON, 4)
            m.box(x + 2.1, s * 4.75, second - 0.23, 0.5, 0.14, 0.06, LENS)
        for k in range(6):
            x = -16.4 + 4.6 * k
            m.tube([(x, s * 4.82, second), (x, s * 4.82, sun - 0.16)], 0.06, WHITE_IRON, 8)
        f = Frame((0, s * 4.2, 0), 0 if s < 0 else 180)
        for x in (-12.2, 1.0):
            lifebuoy(m, f, x * f.u.x, deck + 1.9 - 0.45, 0.07)
        # Benches along the promenade.
        for x in (-10.6, -3.6, 4.2, 10.0):
            for q in range(3):
                m.box(x, s * (4.42 + 0.14 * q), deck + 0.42, 1.7, 0.11, 0.04, SEAT)
            for a in (-0.7, 0.7):
                m.box(x + a, s * 4.56, deck, 0.06, 0.4, 0.42, GREY_IRON)
        # From the deck at the stern up to the next one, and on to the sun deck.
        stairs(m, (-25.6, s * 3.6, deck), (-22.5, s * 3.6, second), 0.9)
        stairs(m, (-19.9, s * 3.9, second), (-17.5, s * 3.9, sun), 0.8)
        bitts(m, -25.9, s * 4.45, deck, 0, 0.9, s < 0)
        fairlead(m, -26.75, s * 3.95, deck, 90)
    # The open deck behind the upper saloon: seats back to back, and lockers for vests.
    for k in range(2):
        for y in (-1.9, 0.0, 1.9):
            x = -17.0 - 2.6 * k
            for q in range(4):
                m.box(x - 0.26 + 0.17 * q, y, second + 0.43, 0.14, 1.6, 0.04, SEAT)
                m.box(x + 0.40 - 0.005 * q, y, second + 0.52 + 0.14 * q, 0.04, 1.6, 0.11, SEAT)
            for a in (-0.65, 0.65):
                m.box(x, y + a, second, 0.6, 0.06, 0.43, GREY_IRON)
    m.box(-15.4, -1.6, second, 0.7, 2.4, 0.75, WHITE_IRON, RESCUE)
    m.box(-15.4, 1.6, second, 0.7, 2.4, 0.75, WHITE_IRON, RESCUE)

    # The bridge, a cabin behind it, and wings from which one sees along the side.
    wheel = [(6.0, -3.7), (10.2, -3.7), (11.4, -2.5), (11.75, 0.0), (11.4, 2.5), (10.2, 3.7), (6.0, 3.7)]
    storey(m, rect(3.2, 0, 5.6, 6.2), sun, 2.35, WHITE_PLATE, (0.72, 0.72, 1.5), 1.0, doors=(1.2,), front=False)
    level(m, rect(3.1, 0, 6.0, 6.7), sun + 2.5)
    roof = bridge(m, wheel, sun, WHITE_PLATE)
    for s in (-1, 1):
        wing = rect(9.0, s * 4.72, 2.2, 2.06)
        m.slab(wing, sun - 0.16, sun + 0.02, WHITE_PLATE, DECK_GREEN, WHITE_PLATE)
        for a, b in (((10.1, 3.7), (10.1, 5.72)), ((10.1, 5.72), (7.9, 5.72)), ((7.9, 5.72), (7.9, 4.6))):
            way = (a[0] + b[0] - 18.0, s * (a[1] + b[1] - 9.4))
            for d in (0, 1):
                p, q = ((x - 0.05 * d * (1 if way[0] > 0 else -1) * (abs(way[0]) > 1), s * (y - 0.05 * d * (abs(way[0]) <= 1))) for x, y in (a, b))
                toward(m, [(*p, sun), (*q, sun), (*q, sun + 1.05), (*p, sun + 1.05)], WHITE_PLATE, (*(c * (1 - 2 * d) for c in way), 0))
        m.tube([(10.1, s * 3.7, sun + 1.05), (10.1, s * 5.72, sun + 1.05), (7.9, s * 5.72, sun + 1.05), (7.9, s * 4.6, sun + 1.05)], 0.05, SEAT, 6)
        m.tube([(9.0, s * 5.5, sun - 0.15), (9.0, s * 4.2, second + 1.2)], 0.07, WHITE_IRON, 6)
        m.box(9.6, s * 5.3, sun, 0.4, 0.4, 1.12, GREY_IRON)
        m.box(8.2, s * 5.735, sun + 0.45, 0.8, 0.03, 0.4, INSIDE)
        lamp_box(m, 8.2, s * 5.70, sun + 0.5, PORT_LIGHT if s > 0 else STAR_LIGHT)
        f = Frame((7.6, s * 3.7, 0), 0 if s < 0 else 180)
        hatchway(m, f, 1.0 if s > 0 else -1.0, sun)
        # Boats at their davits, and rafts that float free by themselves.
        x, y = -3.4, s * 4.45
        shell(m, lambda p, x=x, y=y: (p.x + x, p.y * 0.98 + y, p.z + sun + 0.95), 5.0, 1.9, 2.1)
        davits(m, x, y, sun, s, 5.0, 3.1, 1.45)
        for a in (-1.2, 1.2):
            m.box(x + a, y, sun, 0.12, 1.3, 1.0, GREY_IRON)
        for k in range(4):
            canister(m, -9.4 - 1.65 * k, s * 4.45, sun)
        rails(m, [(7.8, s * 4.9, sun + 0.05), (0.2, s * 4.9, sun + 0.05)], 1.05, WHITE_IRON, 3)
        rails(m, [(-7.0, s * 4.9, sun + 0.05), (-17.5, s * 4.9, sun + 0.05), (-17.5, s * 4.35, sun + 0.05)], 1.05, WHITE_IRON, 3)
        funnel(m, -8.6, s * 2.55, sun, 3.3, 1.35, 4.1, ((WHITE_PLATE, 0.40), (LINER, 0.80), (WHITE_PLATE, 0.86), (BOOT, 1.0)), 0.16, 2)
        f = Frame((-9.0, s * (2.55 + 0.69), 0), 0 if s < 0 else 180)
        disc = lambda r, n: [f.at(r * math.cos(k * math.pi / 8), sun + 2.45 + r * math.sin(k * math.pi / 8), n - 0.03) for k in range(16)]
        m.face(disc(0.46, 0.05), WHITE_IRON)
        m.face(disc(0.30, 0.06), RESCUE)
    rails(m, [(-17.5, -3.4, sun + 0.05), (-17.5, 3.4, sun + 0.05)], 1.05, WHITE_IRON, 3)
    # Between the funnels: the hatch of the engine room and its fans.
    m.box(-8.6, 0, sun, 4.4, 3.2, 1.15, WHITE_PLATE, DECK_GREY)
    for x, y in ((-9.8, -0.7), (-9.8, 0.7), (-7.6, 0.0)):
        mushroom(m, x, y, sun + 1.15, 0.7, 0.3)
    fan(m, -5.4, 0.0, sun, 1.2, 1.5, 1.35, WHITE_IRON, 90)
    fan(m, -12.6, -0.9, sun, 1.1, 1.0, 1.2, WHITE_IRON, 0)
    fan(m, -12.6, 0.9, sun, 1.1, 1.0, 1.2, WHITE_IRON, 180)
    m.box(-15.2, 0, sun, 2.6, 2.0, 0.62, WHITE_IRON, SEAT)
    # On top of the bridge.
    mast(m, 6.9, roof, 5.6, 3.0)
    rails(m, [(10.6, -3.1, roof), (6.1, -3.8, roof), (6.1, 3.8, roof), (10.6, 3.1, roof)], 0.95, WHITE_IRON, 2, 1.8)
    dome(m, 4.4, 1.9, sun + 2.5, 0.55)
    dome(m, 9.2, -1.7, roof, 0.3)
    for y in (-2.6, 2.6):
        whip(m, 6.6, y, roof, 3.6, 0.2)
        floodlight(m, 11.6, y * 0.9, roof, 90)
    m.lathe(11.0, 0, [(0.07, roof), (0.07, roof + 0.5), (0.2, roof + 0.55), (0.2, roof + 0.85), (0, roof + 0.95)], GREY_IRON, 10)
    m.tube([(9.8, 0.9, roof + 0.25), (10.7, 0.9, roof + 0.25), (10.9, 0.9, roof + 0.25)], 0.10, YELLOW_IRON, 8)
    # The deck before the house.
    fore = lambda x: h.deck(x) + 0.09
    for s in (-1, 1):
        windlass(m, 20.9, s * 1.45, fore(20.9), 0.72, GREEN_IRON, (22.9, s * 1.5, fore(22.6)))
        bitts(m, 18.7, s * 3.35, fore(18.7) - 0.05, 18 * -s, 0.85, s > 0)
        bitts(m, 23.6, s * 1.35, fore(23.6) - 0.05, 28 * -s, 0.7)
        gooseneck(m, 17.6, s * 2.2, fore(17.6), 0.8, 90 * s)
    mushroom(m, 18.3, 0.0, fore(18.3), 0.9, 0.3)
    m.box(19.2, 0, fore(19.2) - 0.05, 0.9, 0.9, 0.42, GREEN_IRON)
    coil(m, 17.6, -0.9, fore(17.6), 0.42, 4, 0.032, HEMP)
    m.tube([(24.9, 0, fore(24.9)), (25.0, 0, fore(24.9) + 3.2)], 0.055, WHITE_IRON, 6)
    lamp_box(m, 25.0, 0, fore(24.9) + 3.2)
    coil(m, -24.6, 0.9, deck + 0.06, 0.45, 4, 0.035, HEMP)
    flag(m, -26.4, 0, deck, 3.0, 1.7, 1.15, 0.2)
    for x, y, z, turn in ((-18.4, 2.9, second, 200), (-7.2, 4.75, deck, 170), (8.4, -4.75, deck, 0), (-24.2, 0.2, deck, 270), (9.2, -4.6, sun, 0)):
        m.mark("person stand", x, y, z, turn)
    h.aged(m)
    m.far.append(("wall", -1, 0, 50, 10.2, -2.3, 4.9))
    m.far.append(("wall", -2.5, 0, 35, 9.4, 4.9, 10.2))
    m.far.append(("wall", 6.0, 0, 11, 7.4, 10.2, 12.8))
    m.far.append(("roof", -8.7, 0, 3.4, 6.4, 10.2, 14.3))


# Where the middle of the third bay lies before `even` moves it to that of the client.
BAY, LAYERS, ROWS = -2.5, (5.42, 8.03, 10.64), (-3.81, -1.27, 1.27, 3.81)


@even
@sized(62, 14)
def freighter(m):
    """A feeder that brings containers from the large ports: a raised bow behind a
    breakwater, hatches with lashing frames between them, and at the stern the house,
    its funnel and a boat on a slide."""
    m.sparing = True
    h = Hull(
        [(-33.0, 4.4, 5.6, 4.9), (-29.5, 5.7, 6.3, 4.65), (-20.5, 6.3, 6.45, 4.4), (2, 6.3, 6.45, 4.4), (10, 5.3, 6.35, 4.75), (17.4, 3.1, 5.25, 5.7), (21.9, 1.4, 3.7, 6.6), (24.7, 0.42, 1.8, 7.25), (26.1, 0.04, 0.24, 7.6)],
        3.2, flare=1.9, forefoot=4.5, rake=1.05,
    )
    white = Finish("plating", 0xD5D2C8)
    h.plates = [(0.95, BOTTOM), (1.05, white), (None, LINER)], DECK_RED, 90
    h.bulb(m, 24.4, 4.6, 0.98, -1.0)
    h.bar_along(m, -32.4, 13.0, 3.55, 0.09, DARK_IRON, 26)
    h.bulwark(m, 12.4, 25.8, 1.10, LINER, WHITE_IRON, 13, open_=(14.2, 16.6, 19.0))
    h.anchor(m, 20.5, 4.75, 1.05)
    h.name(m, 16.9, 4.75, 0.66, 5, WHITE_IRON)
    h.name(m, -3.4, 1.72, 1.25, 6, WHITE_IRON)
    h.depths(m, 23.4, 2.6)
    h.depths(m, -31.8, 2.6)
    h.depths(m, -10.4, 2.4)
    h.load_line(m, -8.6, 1.75)
    for s in (-1, 1):
        for x in (-29.6, -24.0, -15.2, -8.0, 0.0, 6.8, 12.0):
            # Scuppers: what rains on the deck leaves here.
            f = h.panel(x, s, h.deck(x) - 0.14)
            v = h.deck(x)
            m.bar(f, -0.16, 0.16, v - 0.20, v - 0.08, 0.0, 0.012, INSIDE, ends=False, under=False)
            h.runs.append((x, s, v - 0.2, 2.4, 0.24, 0.65))
        for x in (-27.4, -21.0):
            f = h.frame(x, s, 1.7)
            m.tube([f.at(0, 1.72, -0.05), f.at(0, 1.68, 0.12)], 0.12, DARK_IRON, 8)
            h.runs.append((x, s, 1.6, 1.4, 0.3, 0.6))

    # The house: wide decks below, narrower ones above, and the bridge across it all.
    base, tall, z = 4.5, 2.55, 4.5
    plan = [(-29.6, -20.9, 5.55), (-29.2, -21.1, 4.75), (-28.8, -21.2, 4.65), (-28.4, -21.3, 4.55)]
    for k, (x0, x1, w) in enumerate(plan):
        shape = rounded((x0 + x1) / 2, 0, x1 - x0, 2 * w, 0.35, 2)
        storey(m, shape, z, tall - 0.16, WHITE_PLATE, (0.62, 0.72, 1.42), 1.05, doors=(x0 + 1.1,), front=False, r=0.12)
        f = Frame((x1, 0, 0), 90)
        for u in spread(5 if k else 6, w, 0.7):
            light(m, f, u, z + 1.05, 0.66, 0.74, 0.12)
        z += tall
        edge = plan[k + 1][2] + 0.95 if k < 3 else 4.9
        level(m, rounded((x0 + x1) / 2 - 0.35, 0, x1 - x0 + 1.5, 2 * max(edge, w * 0.99), 0.3, 2), z)
        if k < 3:
            for s in (-1, 1):
                rails(m, [(x1 + 0.35, s * (edge - 0.08), z + 0.05), (x0 - 1.0, s * (edge - 0.08), z + 0.05), (x0 - 1.0, s * 2.2, z + 0.05)], 1.0, WHITE_IRON, 3)
        # Outside stairs, one flight on each deck, to and fro.
        s = 1 if k % 2 else -1
        stairs(m, (x0 - 0.55, -0.9 * s - 1.4, z - tall), (x0 - 0.55, 1.1 * s - 1.4, z), 0.7)
    wheel = [(-27.6, -4.4), (-22.6, -4.4), (-21.5, -3.4), (-21.1, 0), (-21.5, 3.4), (-22.6, 4.4), (-27.6, 4.4)]
    roof = bridge(m, wheel, z, WHITE_PLATE, 0.32)
    for s in (-1, 1):
        # The wings, closed below and open above.
        m.slab(rect(-23.6, s * 5.52, 2.1, 2.3), z - 0.16, z + 0.02, WHITE_PLATE, DECK_GREEN, WHITE_PLATE)
        for a, b, way in (((-22.55, 4.4), (-22.55, 6.62), (1, 0, 0)), ((-22.55, 6.62), (-24.65, 6.62), (0, s, 0)), ((-24.65, 6.62), (-24.65, 5.2), (-1, 0, 0))):
            for d in (0, 1):
                p, q = ((x - 0.05 * d * way[0], s * y - 0.05 * d * way[1]) for x, y in (a, b))
                toward(m, [(*p, z), (*q, z), (*q, z + 1.05), (*p, z + 1.05)], WHITE_PLATE, [c * (1 - 2 * d) for c in way])
        m.tube([(-22.55, s * 4.4, z + 1.05), (-22.55, s * 6.62, z + 1.05), (-24.65, s * 6.62, z + 1.05), (-24.65, s * 5.2, z + 1.05)], 0.05, WHITE_IRON, 6)
        for x in (-22.9, -24.3):
            m.tube([(x, s * 6.4, z - 0.12), (x, s * 4.55, z - 2.1)], 0.07, WHITE_IRON, 6)
        m.box(-22.9, s * 6.2, z, 0.35, 0.45, 1.1, GREY_IRON)
        m.box(-23.6, s * 6.64, z + 0.35, 0.9, 0.03, 0.45, INSIDE)
        lamp_box(m, -23.6, s * 6.60, z + 0.42, PORT_LIGHT if s > 0 else STAR_LIGHT)
        hatchway(m, Frame((-24.9, s * 4.4, 0), 0 if s < 0 else 180), 0, z)
        f = Frame((-26.0, s * (4.4 + 0.01), 0), 0 if s < 0 else 180)
        for k in range(2):
            canister(m, -28.3 + 1.7 * k, s * 4.95, base + tall, True)
        f = Frame((-24.2, s * 4.75, 0), 0 if s < 0 else 180)
        lifebuoy(m, f, 0.0, base + tall + 1.35, 0.07)
        whip(m, -26.9, s * 3.4, roof, 3.8, 0.3)
        floodlight(m, -21.4, s * 3.2, roof, 90)
        floodlight(m, -20.7, s * 3.9, z - 0.1, 90)
    rails(m, [(-21.6, -3.6, roof), (-22.7, -4.5, roof), (-27.8, -4.5, roof), (-27.8, 4.5, roof), (-22.7, 4.5, roof), (-21.6, 3.6, roof)], 0.95, WHITE_IRON, 3, 1.7)
    mast(m, -24.6, roof, 5.0, 3.4)
    dome(m, -26.4, -2.0, roof, 0.55)
    dome(m, -26.6, 1.8, roof, 0.3)
    m.lathe(-22.2, 0, [(0.07, roof), (0.07, roof + 0.55), (0.22, roof + 0.6), (0.22, roof + 0.92), (0, roof + 1.0)], GREY_IRON, 10)
    # The casing of the engines behind it, with fans, and the funnel on top.
    m.slab(rounded(-31.0, 1.7, 2.2, 3.8, 0.3, 2), base, 11.4, WHITE_PLATE, DECK_GREEN)
    for v in (5.6, 8.4):
        f = Frame((-32.1, 1.7, 0), 270)
        m.bar(f, -1.3, 1.3, v, v + 1.7, 0, 0.01, INSIDE, ends=False, under=False)
        for k in range(8):
            m.face([f.at(-1.3, v + 0.21 * k, 0.10), f.at(1.3, v + 0.21 * k, 0.10), f.at(1.3, v + 0.21 * k + 0.17, 0.02), f.at(-1.3, v + 0.21 * k + 0.17, 0.02)], WHITE_IRON)
    ochre = Finish("plating", 0xC79A38)
    funnel(m, -31.0, 1.7, 11.4, 2.2, 2.7, 4.2, ((ochre, 0.42), (LINER, 0.76), (ochre, 0.84), (BOOT, 1.0)), 0.05)
    # The boat that falls free, on its slide over the stern.
    a = math.radians(32)
    slide = lambda p: (-31.1 - (p.x * math.cos(a)) - p.z * math.sin(a), -2.75 - p.y, 8.3 - p.x * math.sin(a) + p.z * math.cos(a))
    shell(m, slide, 4.6, 1.9, 2.0)
    for s in (-0.62, 0.62):
        top, foot = Vector((-29.0, -2.75 + s, 9.35)), Vector((-33.2, -2.75 + s, 6.75))
        m.tube([top, foot], 0.10, WHITE_IRON, 6)
        for x, up in ((-29.2, 9.2), (-32.6, 7.1)):
            m.tube([(x, -2.75 + s, base), (x, -2.75 + s, up)], 0.08, WHITE_IRON, 6)
        m.tube([(-29.2, -2.75 + s, 5.0), (-32.6, -2.75 + s, 7.0)], 0.05, WHITE_IRON, 4)
    # A small crane for stores.
    m.tube([(-29.9, 4.6, 7.1), (-29.9, 4.6, 9.4)], 0.17, ochre, 10)
    m.box(-29.9, 4.6, 9.4, 0.7, 0.55, 0.5, ochre)
    m.tube([(-29.9, 4.6, 9.8), (-32.4, 4.9, 10.6)], 0.09, ochre, 6)
    m.tube([(-32.4, 4.9, 10.6), (-32.4, 4.9, 9.0)], 0.015, DARK_IRON, 3)

    # The hatches, the frames that hold the load, and the load, lower toward the bow. The
    # third bay has room on top for what the crane of a harbour moves.
    counts = [(2, 3, 3, 2), (2, 3, 3, 2), (1, 1, 1, 1), (2, 3, 3, 2)]
    coaming, frame = Finish("plating", 0x737C7C), Finish("girder", 0x8A9493)
    last = None
    for bay in range(4):
        x = BAY + 7.1 * (bay - 2)
        m.slab(rect(x, 0, 6.5, 10.6), base - 0.1, base + 0.78, coaming)
        m.slab(rect(x, 0, 6.7, 10.8), base + 0.78, base + 0.9, DECK_RED, DECK_RED, coaming)
        for k in range(6):
            for s in (-1, 1):
                f = Frame((x - 2.9 + 1.16 * k, s * 5.3, 0), 0 if s < 0 else 180)
                m.bar(f, -0.04, 0.04, base - 0.05, base + 0.76, 0, 0.2, coaming, under=False)
        for q in (-1, 1) if bay == 0 else (1,):
            e = x + q * 3.55
            for y in (-5.25, -2.54, 0.0, 2.54, 5.25):
                m.box(e, y, base, 0.2, 0.2, 5.0 if bay < 3 or q < 0 else 3.4, frame)
            for up in (base + 1.0, base + 3.35):
                if bay == 3 and up > base + 3:
                    continue
                m.box(e, 0, up, 0.62, 10.9, 0.07, frame)
                rails(m, [(e, -5.4, up + 0.07), (e, 5.4, up + 0.07)], 0.95, YELLOW_IRON, 2, 1.8)
            for s in (-1, 1):
                m.tube([(e, s * 5.2, base + 0.2), (e, s * 2.6, base + 3.2)], 0.05, frame, 4)
        for row, y in enumerate(ROWS):
            for up in range(counts[bay][row]):
                paint = m.random.choice([c for c in CONTAINERS if c != last])
                last = paint
                beside = [counts[bay][r] if 0 <= r < 4 else 0 for r in (row - 1, row + 1)]
                if up < min(beside) and up < counts[bay][row] - 1:
                    # Between others only its ends show.
                    m.box(x, y, LAYERS[up], 6.0, 2.38, 2.59, tone(m, paint, 0.14))
                    continue
                container(m, x, y, LAYERS[up], paint, doors=bay in (0, 3) or up == counts[bay][row] - 1, near=False)
    for s in (-1, 1):
        # The way along the side: pipes, vents of the tanks, boxes with hoses.
        rails(m, [(x, s * (y - 0.12), z_ + 0.02) for x, y, z_ in h.path(-20.4, 12.2, 0, 10)], 1.0, WHITE_IRON, 3, 1.7)
        rails(m, [(x, s * (y - 0.12), z_ + 0.02) for x, y, z_ in h.path(-32.7, -29.9, 0, 3)], 1.0, WHITE_IRON, 3, 1.4)
        for q, r in ((5.52, 0.05), (5.64, 0.035)):
            m.tube([(-20.4, s * q, base + 0.22), (11.6, s * q, base + 0.22)], r, (GREY_IRON, RESCUE)[r < 0.04], 5)
        for x in (-19.9, -12.9, -5.9, 1.3, 8.2):
            gooseneck(m, x, s * 6.05, base - 0.05, 0.75, 90 if x > 0 else -90, 0.055)
        for x in (-13.6, 0.6):
            m.box(x, s * 5.98, base - 0.05, 0.6, 0.32, 0.8, RESCUE)
        for x, turn in ((-31.2, 0), (-19.2, 0), (13.4, -14 * s)):
            bitts(m, x, s * (h.at(x)[1] - 0.75), h.deck(x) + 0.02, turn, 0.95, x < -30)
        fairlead(m, -32.7, s * 3.6, h.deck(-32.7), 90, 0.7)
    rails(m, [(-32.8, -5.3, h.deck(-32.8)), (-32.8, 5.3, h.deck(-32.8))], 1.0, WHITE_IRON, 3)
    windlass(m, -32.0, 4.0, h.deck(-32.0) + 0.05, 0.6, GREEN_IRON)
    # The gangway, folded up along the side.
    f = Frame((-17.0, -6.52, 0), 0)
    for v in (3.95, 4.5):
        m.tube([f.at(-3.2, base + v - 4.1, 0.10), f.at(3.2, base + v - 4.1, 0.10)], 0.035, ALUMINIUM, 4)
    for k in range(17):
        m.bar(f, -3.1 + 0.385 * k, -3.04 + 0.385 * k, base - 0.12, base + 0.42, 0.06, 0.14, ALUMINIUM)
    # The bow: a wall against the seas that come over it, winches, hatches and the mast.
    fore = lambda x: h.deck(x) + 0.09
    for s in (-1, 1):
        a_, b_ = Vector((14.9, 0, fore(14.9) - 0.1)), Vector((12.6, s * 5.2, h.deck(12.6)))
        for d, way in ((0.0, 1), (-0.06, -1)):
            toward(m, [a_ + Vector((d, 0, 0)), b_ + Vector((d, 0, 0)), b_ + Vector((d + 0.25, 0, 1.0)), a_ + Vector((d + 0.25, 0, 1.45))], LINER, (way, 0, 0))
        m.tube([a_ + Vector((0.22, 0, 1.45)), b_ + Vector((0.22, 0, 1.0))], 0.05, WHITE_IRON, 5)
        windlass(m, 18.6, s * 1.75, fore(18.6), 0.95, GREEN_IRON, (20.9, s * 1.85, fore(20.8)))
        bitts(m, 17.3, s * 4.35, fore(17.3) - 0.06, 24 * -s, 0.95, s < 0)
        bitts(m, 22.3, s * 2.3, fore(22.3) - 0.06, 32 * -s, 0.85)
        gooseneck(m, 16.0, s * 3.1, fore(16.0), 0.9, 180, 0.07)
        mushroom(m, 15.9, s * 1.6, fore(15.9), 0.95, 0.3)
    m.box(16.6, 0, fore(16.6) - 0.06, 1.1, 1.1, 0.5, GREEN_IRON)
    coil(m, 15.6, -0.3, fore(15.6), 0.5, 5, 0.04, HEMP)
    m.lathe(20.0, 0, [(0.20, fore(20.0)), (0.16, fore(20.0) + 3.2), (0.10, fore(20.0) + 6.2)], WHITE_IRON, 10)
    ladder(m, Frame((19.84, 0, 0), 270), 0, fore(20.0), fore(20.0) + 4.6, 0.12)
    for up, w in ((3.6, 1.7), (5.2, 1.0)):
        m.tube([(20.0, -w, fore(20.0) + up), (20.0, w, fore(20.0) + up)], 0.045, WHITE_IRON, 5)
    for y in (-1.5, 1.5):
        floodlight(m, 19.95, y, fore(20.0) + 3.62, 270)
    lamp_box(m, 20.15, 0, fore(20.0) + 6.2)
    flag(m, -32.75, -0.6, h.deck(-32.8), 3.2, 1.8, 1.2, 0.12)
    m.mark("person stand", 17.4, 2.9, fore(17.4), 90)
    m.mark("person stand", -19.6, -5.9, base, 200)
    m.mark("person stand", -23.4, 5.3, z, 90)
    h.aged(m)
    m.far.append(("wall", -4.5, 0, 54, 12, -3.2, 4.5))
    m.far.append(("wall", -25.3, 0, 8.6, 9.6, 4.5, roof))
    m.far.append(("roof", -6.0, 0, 28, 10.2, 4.5, 11.8))


@even
@sized(14, 5)
def harbour_boat(m):
    """A boat that fishes for squid at night: a bow that rises high against the waves, a
    low deck to haul nets over, two rows of lamps, and floats with flags."""
    m.sparing = True
    h = Hull([(-6.2, 1.45, 1.82, 1.12), (-4.4, 1.78, 2.0, 0.98), (-1.0, 1.9, 2.08, 1.02), (1.6, 1.68, 2.06, 1.28), (3.6, 1.12, 1.82, 1.78), (5.1, 0.48, 1.20, 2.38), (6.2, 0.04, 0.20, 2.95)], 0.8, flare=1.9, forefoot=2.6, rake=0.55, tuck=0.35)
    hull = Finish("plating", 0xDEDBD0)
    h.plates = [(0.16, BOTTOM), (0.24, BOOT), (0.62, LINER), (None, hull)], Finish("driftwood", 0x9C8769), 46, 0.05
    h.bulwark(m, -6.1, 6.0, 0.48, hull, SEAT, 18)
    h.bar_along(m, -6.0, 5.0, 0.86, 0.055, SEAT, 18, 5)
    h.name(m, 3.55, 1.28, 0.32, 4, Finish("smooth", 0x2C4A66))
    h.name(m, -4.9, 0.98, 0.20, 5, Finish("smooth", 0x2C4A66))
    for s in (-1, 1):
        for x in (-5.2, -3.2, -0.6, 1.8):
            f = h.panel(x, s, h.deck(x))
            m.bar(f, -0.16, 0.16, h.deck(x) + 0.03, h.deck(x) + 0.12, 0.0, 0.01, INSIDE, ends=False, under=False)
            h.runs.append((x, s, h.deck(x) + 0.03, 0.75, 0.16, 0.6))
        for x in (-4.0, -1.6, 0.9):
            y, z = h.half(x, 0.62) + 0.10, 0.62
            tyre(m, x, s * y, z, 0.27, (0, 1, 0), 0.17)
            m.tube([(x, s * y, z + 0.2), (x, s * (h.at(x)[1] - 0.02), h.deck(x) + 0.5)], 0.018, HEMP, 4)
    # The wheelhouse, a little behind the middle.
    floor = 1.02
    house = [(-3.1, -1.12), (-0.75, -1.12), (-0.35, -0.75), (-0.25, 0.0), (-0.35, 0.75), (-0.75, 1.12), (-3.1, 1.12)]
    roof = bridge(m, house, floor, hull, 0.16, 1.12, 0.72, 0.22, Finish("plating", 0x7E9088), 0.62)
    f = Frame((-3.1, 0, 0), 270)
    m.bar(f, -0.42, 0.34, floor + 0.05, floor + 1.72, 0, 0.03, SEAT)
    m.tube([f.at(0.24, floor + 0.8, 0.06), f.at(0.24, floor + 1.0, 0.06)], 0.015, DARK_IRON, 4)
    for s in (-1, 1):
        m.tube([(-0.9, s * 1.14, floor + 1.02), (-2.9, s * 1.14, floor + 1.02)], 0.02, WHITE_IRON, 4)
        rails(m, [(-0.7, s * 1.12, roof), (-3.0, s * 1.12, roof)], 0.36, WHITE_IRON, 2, 0.8)
        lamp_box(m, -0.55, s * 1.12, roof, PORT_LIGHT if s > 0 else STAR_LIGHT)
    f = Frame((-2.2, -1.12, 0), 0)
    lifebuoy(m, f, 0, floor + 0.62, 0.05, 0.24)
    canister(m, -2.3, 0.55, roof - 0.05, True, 0.21, 0.85)
    radar(m, -1.2, 0.0, roof, 0.9, 30)
    m.lathe(-0.6, 0.0, [(0.03, roof), (0.03, roof + 0.18), (0.11, roof + 0.20), (0.11, roof + 0.38), (0, roof + 0.42)], GREY_IRON, 8)
    m.tube([(-2.85, -0.7, roof - 0.1), (-2.85, -0.7, roof + 0.85), (-2.98, -0.7, roof + 0.98), (-3.12, -0.7, roof + 1.0)], 0.07, OLD_IRON, 8)
    whip(m, -2.6, 0.9, roof, 2.6, 0.15)
    whip(m, -1.7, -0.95, roof, 2.0, 0.1)
    # Two masts, stays between them, a boom, and the lamps that call the squid.
    m.lathe(-3.35, 0, [(0.075, floor), (0.06, 5.0), (0.035, 6.4)], WHITE_IRON, 8)
    m.lathe(3.75, 0, [(0.08, h.deck(3.75)), (0.06, 4.0), (0.04, 5.0)], WHITE_IRON, 8)
    m.tube([(-6.0, 0, 1.6), (-3.35, 0, 6.2), (3.75, 0, 4.9), (6.05, 0, 3.3)], 0.012, DARK_IRON, 3)
    m.tube([(3.7, 0, 2.6), (1.4, 0.35, 4.5)], 0.045, YELLOW_IRON, 6)
    m.tube([(1.4, 0.35, 4.5), (3.75, 0, 4.85)], 0.010, DARK_IRON, 3)
    m.tube([(1.4, 0.35, 4.5), (1.4, 0.35, 2.7)], 0.010, DARK_IRON, 3)
    m.box(1.4, 0.35, 2.52, 0.12, 0.1, 0.2, YELLOW_IRON)
    lamp_box(m, -3.35, 0, 6.4)
    for s in (-1, 1):
        y, z = s * 1.05, 4.05
        m.tube([(-5.4, y, z - 0.05), (3.75, y, z)], 0.028, WHITE_IRON, 5)
        m.tube([(-5.4, y, z + 0.28), (3.75, y, z + 0.33)], 0.018, WHITE_IRON, 4)
        for x in (-5.4, -3.35, 3.75):
            m.tube([(x, 0 if x > -5 else y, z + 0.15), (x, y, z + 0.15)], 0.025, WHITE_IRON, 4)
        m.tube([(-5.4, y, 1.4), (-5.4, y, z + 0.28)], 0.032, WHITE_IRON, 5)
        for k in range(12):
            x = -5.0 + 0.72 * k
            m.lathe(x, y, [(0.045, z - 0.02), (0.05, z - 0.10)], DARK_IRON, 7)
            m.lathe(x, y, [(0.05, z - 0.10), (0.095, z - 0.19), (0.105, z - 0.28), (0.075, z - 0.37), (0, z - 0.41)][::-1], GLOW, 9)
        wire = [(-5.4 + 0.4 * k, y, z + 0.27 - 0.05 * math.sin(math.pi * (k % 4) / 4)) for k in range(24)]
        m.tube(wire, 0.010, DARK_IRON, 3)
    # An awning over the stern, faded and a little slack.
    cloth = Finish("smooth", 0x5F7F92)
    grid = [(-5.3 + 0.46 * i, -1.0 + 0.5 * j, 3.36 + 0.10 * (1 - (0.5 * j - 1) ** 2) - 0.05 * math.sin(math.pi * i / 4)) for i in range(5) for j in range(5)]
    faces = [(i * 5 + j, i * 5 + 5 + j, i * 5 + 6 + j, i * 5 + 1 + j) for i in range(4) for j in range(4)]
    m.mesh(grid, faces, cloth, True)
    m.mesh([(x, y, z - 0.02) for x, y, z in grid], [q[::-1] for q in faces], cloth, True)
    # The hauler at the side, the drum with the net, and what else lies about.
    turned(m, (-4.55, -0.72, 1.62), (-4.55, 0.72, 1.62), ((0, 0.44), (0.05, 0.44), (0.06, 0.30), (0.5, 0.33), (0.94, 0.30), (0.95, 0.44), (1, 0.44)), Finish("felt", 0x3B7A72), 14)
    for s in (-1, 1):
        m.box(-4.55, s * 0.82, 1.0, 0.3, 0.10, 0.75, GREY_IRON)
    turned(m, (0.4, -1.98, 1.72), (1.9, -2.0, 1.86), ((0, 0.10), (0.1, 0.13), (0.9, 0.13), (1, 0.10)), GREY_IRON, 10)
    for x, z in ((0.35, 1.25), (1.95, 1.4)):
        m.box(x, -1.92, z, 0.1, 0.16, 0.5, GREY_IRON)
    deck = lambda x: h.deck(x) + 0.05
    for x, y in ((0.75, 0.0), (2.1, 0.0)):
        # Lids over the hold.
        m.box(x, y, deck(x) - 0.08, 1.05, 1.25, 0.24, hull, SEAT)
        for s in (-1, 1):
            m.tube([(x - 0.12, s * 0.35, deck(x) + 0.17), (x - 0.08, s * 0.35, deck(x) + 0.22), (x + 0.08, s * 0.35, deck(x) + 0.22), (x + 0.12, s * 0.35, deck(x) + 0.17)], 0.012, GREY_IRON, 4)
    fish_box(m, 0.6, 1.1, deck(0.6), 4, 0x4F7F9C, False)
    fish_box(m, 1.35, 1.12, deck(1.3), -6, 0xB9B4A4, Finish("smooth", 0xA9B4B8))
    fish_box(m, 0.62, 1.08, deck(0.6) + 0.27, 9, 0x4F7F9C, False)
    coil(m, 3.1, 0.75, deck(3.1), 0.28, 4, 0.024, HEMP)
    coil(m, 4.35, -0.25, deck(4.35), 0.22, 3, 0.022, Finish("felt", 0x3F7890))
    windlass(m, 4.3, 0.3, deck(4.3), 0.36, GREEN_IRON)
    m.tube([(5.2, 0, h.deck(5.2) + 0.5), (6.35, 0, h.deck(6.1) + 0.52)], 0.05, GREY_IRON, 6)
    m.tube([(6.2, 0.02, 3.42), (6.42, 0.02, 2.62)], 0.035, DARK_IRON, 5)
    for q in (-1, 1):
        m.tube([(6.42, 0.02, 2.62), (6.30, q * 0.22, 2.74), (6.24, q * 0.30, 2.96)], 0.035, DARK_IRON, 5)
    for k, (x, y) in enumerate(((-5.75, -1.1), (-5.62, -0.72), (-5.8, 0.95), (-5.6, 1.25))):
        m.blob(x, y, 1.30, 0.19, RESCUE if k % 2 else Finish("rusted", 0xD9B13C), 1, 2)
    # Floats for the lines, each a pole with a flag, tied in the corner.
    for k in range(4):
        x, y, lean = -5.72 + 0.10 * k, 1.35 - 0.10 * k, 0.10 + 0.07 * k
        m.tube([(x, y, 1.1), (x - lean, y + 0.1 * lean, 3.3 + 0.12 * k)], 0.016, SEAT, 4)
        m.blob(x - lean * 0.35, y, 1.9 + 0.05 * k, 0.10, Finish("smooth", 0xD8D2C0), 1.4, 1)
        paint = (0xC2492F, 0x2F6E94, 0xD0A534, 0xC2492F)[k]
        m.cloth(Frame((x - lean * 0.97, y, 0), 0), 0.02, 0.38, 2.98 + 0.12 * k, 3.26 + 0.12 * k, Finish("smooth", paint), "flag", step=0.15)
    m.mark("person stand", 2.95, -0.55, deck(2.95), 90)
    m.mark("person stand", -3.8, 0.85, floor + 0.05, 200)
    h.aged(m)
    m.far.append(("wall", -0.4, 0, 11.4, 3.6, -0.8, 1.5))
    m.far.append(("roof", -1.8, 0, 2.8, 2.4, 1.5, 3.1))


DESIGNS = [ferry, freighter, harbour_boat]
