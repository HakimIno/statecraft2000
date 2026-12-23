"""Tall buildings of unusual shape, and buildings with video walls."""
from china import LACQUER
from details import *

CHAMPAGNE = Finish("smooth", 0xC9AE7C)
GRAPHITE = Finish("panel", 0x4A5258)
PEARL = Finish("panel", 0xE6E8E6)


def around(count, radius, turn=0.0, x=0.0, y=0.0):
    """A footprint from a radius for each angle."""
    angles = [2 * math.pi * i / count for i in range(count)]
    return [(x + radius(a) * math.cos(a + turn), y + radius(a) * math.sin(a + turn)) for a in angles]


def split(footprint, parts):
    """The same outline with each side cut into equal bays."""
    out = []
    for i, a in enumerate(footprint):
        b = footprint[(i + 1) % len(footprint)]
        out += [(a[0] + (b[0] - a[0]) * k / parts, a[1] + (b[1] - a[1]) * k / parts) for k in range(parts)]
    return out


def ribbon(m, low, high, way, wide=0.3, out=0.1, start=0.0):
    """A line of light from one point to another. Returns the metres so far."""
    low, high = Vector(low), Vector(high)
    n, h = way.cross(high - low).normalized() * out, way * (wide / 2)
    end = start + (high - low).length
    m.screen([low - h + n, low + h + n, high + h + n, high - h + n], [(0, start), (1, start), (1, end), (0, end)], RIBBON)
    return end


def halo(m, x, y, z, radius, high=0.35, steps=32):
    """A line of light around something round."""
    ring = [(x + radius * math.cos(2 * math.pi * k / steps), y + radius * math.sin(2 * math.pi * k / steps)) for k in range(steps + 1)]
    run = 0.0
    for a, b in zip(ring, ring[1:]):
        end = run + math.dist(a, b)
        m.screen([(*a, z), (*b, z), (*b, z + high), (*a, z + high)], [(0, run), (0, end), (1, end), (1, run)], RIBBON)
        run = end


def helix(m):
    """A glass tower of three lobes that turns as it rises, with a line of
    light up each groove and a crown that is cut at a slant."""
    m.cladding = "panel"
    count, floors, floor, base = 36, 30, 3.5, 6.0
    size = lambda t: 6.7 - 2.5 * t**1.15
    turn = lambda t: math.radians(135) * t
    lobes = lambda r: lambda a: r * (1 + 0.125 * math.cos(3 * a))
    outline_ = lambda t: around(count, lobes(size(t)), turn(t))
    m.yard(0, 0, 15.6, 15.6, Finish("paving", 0xC4C1B8), 0.1)
    rings = [(base + k * floor, outline_(k / floors)) for k in range(floors + 1)]
    top = rings[-1][0]
    grooves = [6, 18, 30]
    m.curtain(rings, Finish("seam", 0x8FA3AD), Finish("smooth", 0xE9ECEC), 0.16, 3, None, 0.22, 1)
    for g in grooves:
        run = 0.0
        for (z, low), (y, high) in zip(rings, rings[1:]):
            way = (Vector((*low[(g + 1) % count], 0)) - Vector((*low[g - 1], 0))).normalized()
            run = ribbon(m, (*low[g], z), (*high[g], y), way, 0.75, 0.3, run)
    # A tall lobby behind a ring of columns.
    lobby = around(count, lobes(size(0) - 1.0))
    m.curtain([(0.1, lobby), (base, lobby)], DARK, STEEL, 0.03, 3, None, 0.08, 2)
    m.face([(x, y, base) for x, y in rings[0][1]][::-1], PEARL)
    for k in range(12):
        x, y = around(12, lobes(size(0) - 0.35))[k]
        m.cylinder(x, y, 0.1, base, 0.2, WHITE, 8)
    halo(m, 0, 0, base - 0.45, size(0) - 0.85, 0.25, count)
    # The crown stands open to the sky and rises toward one side.
    last = rings[-1][1]
    slant = [top + 3.6 + 3.0 * math.cos(2 * math.pi * i / count) for i in range(count)]
    for i in range(count):
        j = (i + 1) % count
        a, b = Vector((*last[i], top)), Vector((*last[j], top))
        c, d = Vector((*last[j], slant[j])), Vector((*last[i], slant[i]))
        skin = Finish("seam", 0xC7D3D8)
        m.face([a, b, c, d], skin)
        m.fin(a, d + UP * 0.25, (b - a).normalized(), 0.22, Finish("smooth", 0xE9ECEC))
    m.tube([Vector((*p, z)) for p, z in zip(last + last[:1], slant + slant[:1])], 0.16, WHITE, 5)
    m.face([(x, y, top + 0.1) for x, y in last], DECK)
    m.cooler(-1.2, 1.0, top + 0.1)
    m.cooler(1.2, -1.0, top + 0.1)
    # The block inside keeps clear of the grooves at the top of each part.
    for a, b, wide in ((0, 0.34, 11.6), (0.34, 0.67, 10.2), (0.67, 1, 8.4)):
        block = 1.17 * size(b)
        m.core(0, 0, block, block, a * top, b * top, (wide - block) / 2)
    m.far.append(("wall", 0, 0, 6.4, 6.4, top, top + 3.2))


def china_gate(m):
    """A slab with a round opening high up, after the moon gates of Chinese
    gardens, and a wide video wall over its door."""
    m.cladding = "panel"
    half, deep, y, floor, base = 7.5, 8.4, 0.5, 3.5, 7.0
    stone, metal = Finish("stone", 0xC2A78C), CHAMPAGNE
    bays = [(-half, y - deep / 2), (half, y - deep / 2), (half, y + deep / 2), (-half, y + deep / 2)]
    # Ten bays along the fronts and six along the ends.
    ring = []
    for i, a in enumerate(bays):
        b, n = bays[(i + 1) % 4], 10 if i % 2 == 0 else 6
        ring += [(a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n) for k in range(n)]
    ends = [*range(10, 16), *range(26, 32)]
    low, square = base + 11 * floor, 15.0
    high, top = low + square, low + square + 3 * floor
    m.yard(0, 0, 15.6, 15.6, Finish("paving", 0xB9AF9F), 0.1)
    m.curtain([(base + k * floor, ring) for k in range(12)], stone, stone, 0.24, 2, None, 0.3)
    m.curtain([(high + k * floor, ring) for k in range(4)], stone, stone, 0.24, 2, None, 0.3)
    storeys = [low + square * k / 4 for k in range(5)]
    m.curtain([(z, ring) for z in storeys], stone, stone, 0.24, 2, ends, 0.3)
    m.core(0, y, 2 * half - 1.2, deep - 1.2, 0, low, 0.6)
    m.core(0, y, 2 * half - 1.2, deep - 1.2, high, top, 0.6)
    for s in (-1, 1):
        m.far.append(("wall", s * 6.4, y, 2.2, deep, low, high))
    # Panes run outward from the opening like rays, to the edge of the slab.
    count, hole, rim, middle = 48, 5.7, 6.6, low + square / 2
    angles = [2 * math.pi * k / count for k in range(count + 1)]
    edge = lambda a: half / max(abs(math.cos(a)), abs(math.sin(a)))
    for f in (Frame((0, y - deep / 2, 0), 0), Frame((0, y + deep / 2, 0), 180)):
        at = lambda a, r, n: f.at(r * math.cos(a), middle + r * math.sin(a), n)
        for a, b in zip(angles, angles[1:]):
            half_a, half_b = (rim + (edge(t) - rim) * 0.5 for t in (a, b))
            for (p, q), (r, s) in (((rim, rim), (half_a, half_b)), ((half_a, half_b), (edge(a), edge(b)))):
                corners = [at(a, p, 0), at(a, r, 0), at(b, s, 0), at(b, q, 0)]
                size = max(0.8, (corners[1] - corners[0]).length)
                pick = m.random.randrange(256) / 255
                m.face(corners, Finish(GLASS), [(0, 0), (0, 1), (1, 1), (1, 0)], (pick, min(1.2 / 16, 1), min(size / 16, 1)))
            # A ray of metal between the panes.
            way = (at(a + 0.01, 10, 0) - at(a, 10, 0)).normalized() * 0.06
            p, q, out = at(a, rim, 0), at(a, edge(a), 0), f.n * 0.2
            m.face([p + out + way, p + out - way, q + out - way, q + out + way], metal)
            m.face([p - way, q - way, q - way + out, p - way + out], metal)
            m.face([q + way, p + way, p + way + out, q + way + out], metal)
            # The golden rim, with a line of light on its inner edge.
            for r, s, n, t in ((hole + 0.32, rim + 0.1, 0.45, 0.45), (rim + 0.1, rim + 0.1, 0.45, 0.0)):
                m.face([at(a, r, n), at(a, s, t), at(b, s, t), at(b, r, n)], metal)
            m.screen([at(a, hole, 0.45), at(a, hole + 0.32, 0.45), at(b, hole + 0.32, 0.45), at(b, hole, 0.45)], [(0, a * hole), (1, a * hole), (1, b * hole), (0, b * hole)], RIBBON)
    front = Frame((0, y - deep / 2, 0), 0)
    inner = lambda a, n: front.at(hole * math.cos(a), middle + hole * math.sin(a), n)
    for a, b in zip(angles, angles[1:]):
        for n, o in ((0.45, -deep / 2), (-deep / 2, -deep - 0.45)):
            m.face([inner(b, n), inner(b, o), inner(a, o), inner(a, n)], Finish("panel", 0xD9BC83))
    for z in (low, high):
        m.band([*bays], z - 0.25, metal, 0.34, 0.5)
    # A sky garden on the floor of the opening.
    for u, r in ((-1.6, 0.55), (0.2, 0.75), (1.8, 0.5)):
        m.blob(u, y, middle - hole + 0.55 + r * 0.4, r, HEDGE)
    # The roof line curls up at both ends.
    curl = lambda u: top + 1.0 + 3.4 * abs(u / half) ** 2.6
    marks = [-half + 2 * half * k / 12 for k in range(13)]
    for f in (front, Frame((0, y + deep / 2, 0), 180)):
        for a, b in zip(marks, marks[1:]):
            m.face([f.at(a, top), f.at(b, top), f.at(b, curl(b)), f.at(a, curl(a))], Finish("panel", 0xD9BC83))
            m.face([f.at(b, top, -0.4), f.at(a, top, -0.4), f.at(a, curl(a), -0.4), f.at(b, curl(b), -0.4)], PEARL)
            m.face([f.at(a, curl(a), 0.25), f.at(b, curl(b), 0.25), f.at(b, curl(b), -0.5), f.at(a, curl(a), -0.5)], metal)
            m.face([f.at(a, curl(a) - 0.4, 0.25), f.at(b, curl(b) - 0.4, 0.25), f.at(b, curl(b), 0.25), f.at(a, curl(a), 0.25)], metal)
    for s in (-1, 1):
        f = Frame((s * half, y, 0), 90 * s, deep / 2)
        m.bar(f, -f.half, f.half, top, curl(half), -0.4, 0.0, Finish("panel", 0xD9BC83), back=True)
    m.face([(a, b, top + 0.2) for a, b in rect(0, y, 2 * half - 0.8, deep - 0.8)], DECK)
    m.cooler(-2.0, y, top + 0.2)
    m.cooler(0.4, y, top + 0.2)
    # Red columns and a deep glazed lobby.
    hall = rect(0, y + 0.4, 2 * half - 2.2, deep - 1.6)
    for f in edges(hall):
        m.glazing(f, -f.half, f.half, 0.1, base, 0, round(f.half * 2 / 1.6), 2, metal, 0.09, rooms=2)
    m.face([(a, b, base) for a, b in bays][::-1], LACQUER)
    for u in (-6.6, -3.4, 3.4, 6.6):
        for n in (-0.55, -deep + 0.55):
            p = front.at(u, 0, n)
            m.cylinder(p.x, p.y, 0.1, base, 0.34, LACQUER, 14)
            m.box(p.x, p.y, 0.1, 1.0, 1.0, 0.35, GREY_STONE)
    m.bar(front, -3.0, 3.0, 4.6, 5.0, -0.6, 2.2, metal)
    m.display(front, -5.8, 5.8, base + 0.9, base + 0.9 + 11.6 * 9 / 16, 0.2, 0.4, BLACK)
    for x in (-5.8, 5.8):
        m.planter(x, -6.6, 0.1, 2.8, 0.9, 0.55, GREY_STONE)


def china_beacon(m):
    """A slender lantern: straight steel tubes that cross around a waist, a
    video skin that glows between them, and a mast."""
    m.cladding = "panel"
    count, tall, low, high, twist = 22, 92.0, 7.25, 4.9, math.radians(128)
    white = Finish("smooth", 0xEDEFEE)
    foot = lambda a, z=0.4: Vector((low * math.cos(a), low * math.sin(a), z))
    head = lambda a: Vector((high * math.cos(a), high * math.sin(a), tall))
    waist = lambda z: foot(0).lerp(head(twist), (z - 0.4) / (tall - 0.4)).xy.length
    m.yard(0, 0, 15.6, 15.6, Finish("paving", 0xC4C1B8), 0.1)
    for k in range(count):
        a = 2 * math.pi * k / count
        for s in (-1, 1):
            ends = foot(a), head(a + s * twist)
            # Cut in lengths, so that shade in the corners stays local.
            m.tube([ends[0].lerp(ends[1], t / 5) for t in range(6)], 0.17 if s > 0 else 0.13, white, 5)
    ring = lambda z, r, thick, finish, steps=28: m.tube([(r * math.cos(2 * math.pi * k / steps), r * math.sin(2 * math.pi * k / steps), z) for k in range(steps + 1)], thick, finish, 5)
    for z in range(8, int(tall), 7):
        ring(z, waist(z) - 0.12, 0.1, STEEL)
    ring(tall, high, 0.3, white)
    m.cylinder(0, 0, 0, tall, 1.55, Finish("panel", 0xB9C0C2), 14)

    def drum(z, y, radius, bays=28):
        """A round room of glass."""
        skin = [(v, around(bays, lambda a: radius)) for v in [z + (y - z) * k / max(1, round((y - z) / 3.6)) for k in range(max(1, round((y - z) / 3.6)) + 1)]]
        m.curtain(skin, Finish("seam", 0x8FA3AD), white, 0.14, 2, None, 0.08, 2)
        m.lathe(0, 0, [(1.4, z - 0.25), (radius + 0.12, z - 0.25), (radius + 0.12, z + 0.05)], white, bays)
        m.lathe(0, 0, [(radius + 0.12, y - 0.05), (radius + 0.12, y + 0.25), (1.4, y + 0.25)], white, bays)

    drum(0.4, 8.0, 5.7)
    drum(45.0, 49.0, waist(47) - 0.55, 20)
    drum(76.0, 88.0, 3.75)
    m.cylinder(0, 0, 88.2, 90.5, 2.6, white, 16)
    # The clip runs twice around the skin.
    for a0, b0 in ((12.0, 42.0), (52.0, 73.0)):
        steps, rows = 28, 8
        for k in range(rows):
            z, y = (a0 + (b0 - a0) * r / rows for r in (k, k + 1))
            for i in range(steps):
                a, b = (2 * math.pi * j / steps for j in (i, i + 1))
                p, q = waist(z) - 0.75, waist(y) - 0.75
                u, v = 2 * i / steps, 2 * (i + 1) / steps
                quad = [(p * math.cos(a), p * math.sin(a), z), (p * math.cos(b), p * math.sin(b), z), (q * math.cos(b), q * math.sin(b), y), (q * math.cos(a), q * math.sin(a), y)]
                m.screen(quad, [(u, k / rows), (v, k / rows), (v, (k + 1) / rows), (u, (k + 1) / rows)], TALL)
        for z in (a0, b0):
            m.lathe(0, 0, [(1.4, z - 0.12), (waist(z) - 0.7, z - 0.12), (waist(z) - 0.7, z + 0.12), (1.4, z + 0.12)], GRAPHITE, 28)
        wide = (waist(a0) + waist(b0)) - 1.0
        for f in sides(0, 0, wide, wide):
            m.shows(f, -f.half, f.half, a0, b0, 0.1)
    for z in (8.4, 90.6):
        halo(m, 0, 0, z, 5.9 if z < 20 else 2.7, 0.35, 28)
    m.lathe(0, 0, [(1.1, 90.5), (0.7, 96), (0.62, 96), (0.42, 104), (0.34, 104), (0.16, 113), (0.05, 116), (0, 116)], white, 10)
    for z, r in ((96, 0.95), (104, 0.6)):
        m.lathe(0, 0, [(r, z - 0.2), (r, z + 0.15), (0.3, z + 0.15)], TONES[0], 10)
    m.far += [("wall", 0, 0, 11, 11, 0, 9), ("wall", 0, 0, 7, 7, 9, 52), ("wall", 0, 0, 6.4, 6.4, 52, 92), ("roof", 0, 0, 1.4, 1.4, 92, 112)]
    for k in range(4):
        t = math.pi * (k / 2 + 0.25)
        m.planter(10.2 * math.cos(t), 10.2 * math.sin(t), 0.1, 1.0, 1.0, 0.5, GREY_STONE)


def china_mall(m):
    """A shopping centre whose round corner is one great video wall."""
    m.cladding = "panel"
    w, d, y, radius = 14.8, 14.0, 0.35, 5.4
    body = rounded(0, y, w, d, radius, 12, (0, 1, 0, 0))
    ground, floor, floors = 5.4, 4.5, 4
    top = ground + floors * floor
    white, red = Finish("panel", 0xE9E7E1), Finish("smooth", 0xB5241C)
    m.yard(0, 0, 15.6, 15.6, Finish("paving", 0xBDB6A9), 0.1)
    m.core(-0.2, y + 0.2, w - 2.4, d - 2.4, 0, top, 1.0)
    outer = edges(body)
    for f in outer:
        bays = max(1, round(f.half * 2 / 1.7))
        m.glazing(f.moved(n=-0.35), -f.half, f.half, 0.1, ground - 0.7, 0, bays, 1, BLACK, 0.08, 0.07)
        m.bar(f, -f.half, f.half, ground - 0.7, ground, -0.35, 0.05, white, ends=False)
    m.slab(body, ground, top, white)
    # Folded fins on the two quiet sides.
    for f in (e for e in outer if e.degrees % 360 > 135):
        count = round(f.half * 2 / 0.9)
        for k, u in enumerate(spread(count, f.half, 0.2)):
            for s in range(floors):
                v = ground + s * floor
                lean = 0.42 if (k + s) % 3 else 0.2
                m.bar(f, u - 0.09, u + 0.09, v + 0.15, v + floor - 0.15, 0, lean, CHAMPAGNE if (k + 2 * s) % 5 == 0 else white)
        for s in range(floors):
            m.bar(f, -f.half, f.half, ground + s * floor - 0.1, ground + s * floor + 0.12, 0, 0.3, white)
    # The clip runs along the front, round the corner and down the side.
    low, high, out = ground + 1.3, top - 1.4, 0.3
    front, side = -5.2, 5.4
    path = [(front, y - d / 2 - out)] + [p for p in offset(body, out) if p[0] > 0 and p[1] < y + d / 2 - 1] + [(w / 2 + out, side)]
    run = [0.0]
    for a, b in zip(path, path[1:]):
        run.append(run[-1] + math.dist(a, b))
    shape = run[-1] / (high - low) * 9 / 16
    a_, b_ = min(1, shape) / 2, min(1, 1 / shape) / 2
    for a, b, s, t in zip(path, path[1:], run, run[1:]):
        us = [0.5 - a_ + 2 * a_ * r / run[-1] for r in (s, t)]
        m.screen([(*a, low), (*b, low), (*b, high), (*a, high)], [(us[0], 0.5 - b_), (us[1], 0.5 - b_), (us[1], 0.5 + b_), (us[0], 0.5 + b_)], WIDE)
        for z, r in ((low - 0.25, low), (high, high + 0.25)):
            m.face([(*a, z), (*b, z), (*b, r), (*a, r)], BLACK)
            m.face([(*a, r), (*b, r), (*[c * 0.94 for c in b], r), (*[c * 0.94 for c in a], r)], BLACK)
    for p in (path[0], path[-1]):
        m.box(p[0], p[1], low - 0.25, 0.36, 0.36, high - low + 0.5, BLACK)
    m.shows(Frame((0, y - d / 2, 0), 0), front, w / 2 - 1.6, low, high, out)
    m.shows(Frame((w / 2, 0, 0), 90), y - d / 2 + 1.6, side, low, high, out)
    # A line of light under the canopy, which follows the pavement.
    m.ring(body, [(0.05, ground - 0.75), (0.42, ground - 0.7), (0.42, ground - 0.1), (0.05, ground)], GRAPHITE)
    lit = offset(body, 0.45)
    run = 0.0
    for a, b in zip(lit, lit[1:] + lit[:1]):
        end = run + math.dist(a, b)
        m.screen([(*a, ground - 0.58), (*b, ground - 0.58), (*b, ground - 0.24), (*a, ground - 0.24)], [(0, run), (0, end), (1, end), (1, run)], RIBBON)
        run = end
    face = Frame((0, y - d / 2, 0), 0)
    for k, u in enumerate((-6.7, -5.9)):
        sign(m, face, u, ground + 0.6, 0.62, top - ground - 1.4 - 3.0 * k, (red, TONES[1])[k], (GOLD, STONE)[k], 0.4, True)
    # The name stands on the roof edge, and trees behind it.
    m.flat_roof(body, top, white, 0.8, WHITE, PAVING)
    name = face.moved(n=-0.7)
    for k in range(4):
        u = -5.4 + k * 2.6
        m.box(name.at(u, 0).x, name.at(0, 0).y + 0.2, top + 0.15, 0.1, 0.1, 1.2, STEEL)
        glyph(m, name, u, top + 1.2, 2.0, red, 0.0)
        glyph(m, name, u, top + 1.2, 2.0, red, -0.12)
    for x, z in ((-4.8, 4.6), (-1.6, 5.2), (4.9, 4.2)):
        tree(m, x, z, 3.0, 1.2, HEDGE, top + 0.15)
    pavilion = rect(1.0, 1.4, 6.0, 4.6)
    for f in edges(pavilion):
        m.glazing(f, -f.half, f.half, top + 0.15, top + 3.2, 0, 4, 1, DARK)
    m.slab(offset(pavilion, 0.6), top + 3.2, top + 3.45, white, DECK, white)
    m.cooler(-5.4, 0.6, top + 0.15)
    m.cooler(-5.4, 2.2, top + 0.15)


def vision(m):
    """An office tower that wears its video wall high up in a white frame, with
    a roof that slopes up toward the street."""
    m.cladding = "panel"
    w, d, y, floor, base, floors = 12.4, 11.4, 0.9, 3.5, 5.2, 13
    body = rect(0, y, w, d)
    ring = split(body, 8)
    top = base + floors * floor
    m.yard(0, 0, 15.4, 15.4, Finish("paving", 0xB7B9B6), 0.1)
    m.core(0, y, w - 1.4, d - 1.4, 0, top, 0.7)
    rings = [(base + k * floor, ring) for k in range(floors + 1)]
    m.curtain(rings, GRAPHITE, STEEL, 0.22, 2, None, 0.18)
    front, right, back, left = edges(body)
    for f in (front, right, back, left):
        m.glazing(f.moved(n=-0.5), -f.half, f.half, 0.1, base, 0, 6, 1, DARK, 0.08, rooms=2)
        m.bar(f, -f.half, f.half, base - 0.35, base + 0.1, -0.5, 0.35, PEARL)
    # The frame climbs both edges of the front and folds over the roof.
    peak = lambda n: top + 1.6 + 5.4 * (1 + n / d)
    for s in (-1, 1):
        a, b = sorted((s * (w / 2 + 0.75), s * (w / 2 + 0.05)))
        m.bar(front, a, b, 0.1, peak(0), -1.0, 1.1, PEARL, back=True)
        f = (right if s > 0 else left)
        q = [f.at(-f.half, top), f.at(f.half, top)]
        near = lambda p: peak(-(p.y - front.origin.y))
        shape = [q[0], q[1], Vector((q[1].x, q[1].y, near(q[1]))), Vector((q[0].x, q[0].y, near(q[0])))]
        m.face(shape, PEARL)
    a, b = w / 2 + 0.75, w / 2
    m.bar(front, -a, a, peak(0) - 0.7, peak(0), -1.0, 1.1, PEARL, back=True)
    rows = 9
    for k in range(rows):
        n = -1.2 - (d - 1.4) * k / (rows - 1)
        m.bar(front, -b, b, peak(n) - 0.35, peak(n), n - 0.2, n + 0.2, CHAMPAGNE if k % 3 == 1 else PEARL, back=True)
    m.bar(back, -b, b, top, peak(-d), -0.2, 0.05, PEARL, back=True)
    m.face([(x, z, top + 0.1) for x, z in body], DECK)
    m.cooler(-2.4, y + 1.0, top + 0.1)
    m.cooler(0.2, y + 1.0, top + 0.1)
    m.cooler(2.8, y + 1.0, top + 0.1)
    tall = 10.4 * 16 / 9
    m.display(front, -5.2, 5.2, top - tall - 0.4, top - 0.4, 0.15, 0.45, BLACK)
    m.display(right, -4.9, 4.9, top - 6.2, top - 6.2 + 9.8 * 9 / 16, 0.1, 0.4, BLACK)
    m.display(left, -4.9, 4.9, top - 6.2, top - 6.2 + 9.8 * 9 / 16, 0.1, 0.4, BLACK)
    # A thin line of light runs down the frame to the door.
    for s in (-1, 1):
        ribbon(m, front.at(s * (w / 2 + 0.4), 0.1, 1.1), front.at(s * (w / 2 + 0.4), peak(0), 1.1), Vector((1, 0, 0)), 0.16, 0.03)
    m.bar(front, -3.2, 3.2, base - 1.4, base - 1.1, 0, 1.6, ACCENT)
    for x in (-4.6, 4.6):
        m.planter(x, -6.7, 0.1, 3.2, 0.9, 0.5, CONCRETE)
    m.far.append(("roof", 0, front.origin.y + 1.6, w, 3.4, top, top + 6.0))


def prism(m):
    """A crystal: a square that turns into another one, an eighth of a circle
    round, so that its walls are eight tall triangles."""
    m.cladding = "panel"
    floors, floor, base, y = 17, 3.5, 4.8, 0.1
    a = 7.35
    corner = [Vector(p) for p in ((-a, -a), (a, -a), (a, a), (-a, a))]
    middle = [(corner[i] + corner[(i + 1) % 4]) / 2 for i in range(4)]

    def section(t):
        points = []
        for i in range(4):
            points += [corner[i].lerp(middle[i - 1], t), corner[i].lerp(middle[i], t)]
        return [(p.x, p.y + y) for p in points]

    cut = lambda k: 0.03 + 0.94 * k / floors
    rings = [(base + k * floor, split(section(cut(k)), 4)) for k in range(floors + 1)]
    top = rings[-1][0]
    m.yard(0, 0, 15.6, 15.6, Finish("paving", 0xC4C1B8), 0.1)
    m.curtain(rings, Finish("seam", 0x7F97A3), None, 0.15, 2)
    # Steel follows the long edges, and light the ones that face the street.
    for i in range(8):
        path = [Vector((*section(cut(k))[i], base + k * floor)) for k in range(floors + 1)]
        m.tube([path[0].xy.to_3d() * 1.0 + UP * 0.1, *path], 0.17, WHITE, 5)
        way = (Vector((*section(0.5)[(i + 1) % 8], 0)) - Vector((*section(0.5)[i - 1], 0))).normalized()
        run = 0.0
        for p, q in zip(path[::2], path[2::2]):
            run = ribbon(m, p, q, way, 0.16, 0.2, run)
    lobby = rect(0, y, 12.4, 12.4)
    for f in edges(lobby):
        m.glazing(f, -f.half, f.half, 0.1, base, 0, 8, 1, STEEL, 0.08, rooms=2)
    m.face([(p, q, base) for p, q in section(cut(0))][::-1], PEARL)
    m.box(0, -6.9, 3.2, 5.0, 1.5, 0.2, WHITE)
    # An open steel crown with a lit edge.
    last = section(cut(floors))
    m.face([(p, q, top + 0.1) for p, q in last], DECK)
    halfway = offset(last, -0.5)
    for i, (p, q) in enumerate(last):
        r, s = halfway[i]
        m.tube([(p, q, top), (r, s, top + 4.6)], 0.14, WHITE, 5)
    m.tube([(*p, top + 4.6) for p in halfway + halfway[:1]], 0.17, WHITE, 5)
    m.tube([(*p, top + 2.3) for p in offset(last, -0.25) + offset(last, -0.25)[:1]], 0.1, WHITE, 5)
    m.cooler(-1.6, y, top + 0.1)
    m.cooler(1.2, y + 1.0, top + 0.1)
    m.tube([(0, y, top), (0, y, top + 11)], 0.09, STEEL, 5)
    m.core(0, y, 10.4, 10.4, 0, base + 0.5 * floors * floor, 1.4)
    # Higher up the cut corners come closer.
    for s, t, block in ((0.5, 0.75, 8.6), (0.75, 1, 6.9)):
        m.core(0, y, block, block, base + s * floors * floor, base + t * floors * floor, 0.9)
    m.far.append(("wall", 0, y, 7.4, 7.4, top, top + 4.4))


def pixel(s):
    """A tower of homes like a pile of boxes: every floor is pushed another way,
    and the one below becomes its terrace."""
    ground, floor = 5.0, 3.3
    s.cladding = "panel"
    s.heights(ground, floor)
    oak = Finish("wood", 0xA9744A)
    skin = Finish("smooth.wall")

    def room(m, x, y, w, d, seed):
        """One box: thin slabs, end walls and glass between them."""
        box = rect(x, y, w, d)
        m.slab(box, 0, 0.22, skin, PAVING, PEARL)
        m.slab(box, floor - 0.2, floor, skin, PAVING, PEARL)
        for i, f in enumerate(edges(box)):
            if (i + seed) % 4 == 1:
                with m.facade(f, 0.22, floor - 0.2, skin) as wall:
                    wall.row(spread(max(1, round(f.half / 2.2)), f.half, 0.5), 0.75, Window(1.5, 1.9, cols=1, frame=DARK, sill=None, inset=0.25))
                continue
            inner = f.moved(n=-0.35)
            m.glazing(inner, -f.half + 0.3, f.half - 0.3, 0.22, floor - 0.2, 0, max(2, round(f.half * 2 / 1.7)), 1, DARK, 0.08, rooms=max(1, round(f.half / 2)))
            for e in (-1, 1):
                a, b = sorted((e * f.half, e * (f.half - 0.3)))
                m.bar(f, a, b, 0.22, floor - 0.2, -0.4, 0, oak if (i + seed) % 3 == 0 else skin, under=False)

    plans = [
        [(-1.6, 1.0, 11.4, 11.0), (4.6, -3.4, 5.6, 6.6)],
        [(1.8, 0.2, 11.0, 12.0), (-5.0, 3.6, 5.2, 6.4)],
        [(-0.6, -1.6, 12.0, 10.4), (2.2, 5.2, 7.2, 4.4)],
        [(0.6, 1.6, 13.4, 9.4), (-3.4, -5.0, 6.0, 4.8)],
        [(-2.2, -0.6, 10.4, 12.6), (5.0, 2.6, 5.0, 7.4)],
    ]
    base = s.base()
    base.yard(0, 0, 15.6, 15.6, Finish("paving", 0xBDB8AC), 0.1)
    base.core(0, 0, 11.0, 11.0, 0, ground, 0.8)
    for f in sides(0, 0, 12.4, 12.4):
        base.glazing(f, -f.half, f.half, 0.1, ground - 0.4, 0, 6, 1, DARK, 0.08, rooms=2)
    base.slab(rect(0, 0, 14.2, 14.2), ground - 0.4, ground, skin, PAVING, PEARL)
    for x in (-5.4, 5.4):
        base.planter(x, -7.1, 0.1, 3.4, 0.8, 0.5, CONCRETE)
    for k, m in s.floors(len(plans)):
        # The block inside stays behind the glass of the larger box.
        x, y, w, d = plans[k][0]
        west, east = max(-4.0, x - w / 2 + 0.7), min(4.0, x + w / 2 - 0.7)
        south, north = max(-4.0, y - d / 2 + 0.7), min(4.0, y + d / 2 - 0.7)
        m.core((west + east) / 2, (south + north) / 2, east - west, north - south, 0, floor, 2.1)
        for n, (x, y, w, d) in enumerate(plans[k]):
            room(m, x, y, w, d, k + n)
        x, y, w, d = plans[(k + 2) % len(plans)][1]
        m.planter(max(-6.4, min(6.4, x)), max(-6.4, min(6.4, y)), 0, 2.2, 0.7, 0.45, CONCRETE, SHRUB if k % 2 else HEDGE)
    top = s.top()
    room(top, -1.4, 0.8, 9.6, 9.0, 1)
    top.core(-1.4, 0.8, 8.0, 7.6, 0, floor, 0.7)
    body = rect(-1.4, 0.8, 9.6, 9.0)
    top.flat_roof(body, floor, skin, 0.7, WHITE, PAVING)
    top.railing([(3.4, 5.3), (7.0, 5.3), (7.0, -5.6), (3.4, -5.6)], 0.22, "glass")
    top.box(5.2, -0.2, 0, 3.8, 11.4, 0.22, skin, Finish("wood", 0xA9825A))
    top.pergola(0.8, -1.4, floor + 0.15, 3.6, 3.4, 2.4, OAK, 7)
    top.box(-3.0, 2.2, floor + 0.15, 4.2, 4.0, 2.9, skin, DECK)
    top.cooler(-0.4, 3.6, floor + 0.15)
    top.blob(5.6, 3.6, 1.0, 0.8)
    top.blob(5.6, -4.2, 0.95, 0.7, HEDGE)


DESIGNS = [helix, prism, vision, china_gate, china_beacon, china_mall]
STACKS = [pixel]
