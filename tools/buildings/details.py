"""Parts that the four countries' designs share: swept roofs and street life."""
from kit import *

STONE = Finish("cast", 0xCEC9BE)
INOX = Finish("metal", 0xA2A9AC)
RED = Finish("wood", 0x7E322A)
GOLD = Finish("metal", 0xA8843C)
BLACK = Finish("metal", 0x25292D)
TIN = Finish("corrugated", 0x9CA2A2)
SHUTTER = Finish("corrugated", 0xAEB2B0)
GREY_TILE = Finish("tiles", 0x555C60)
OLD = Finish("concrete", 0xB4B0A4)
PINE = Finish("leaves", 0x3E5834)
# Washing: natural muted cottons and linens.
CLOTHES = [Finish("smooth", c) for c in (0xD6D3CB, 0xCFD2D4, 0xC2C8CE, 0xD6D3CB, 0x95A4B4, 0x54667B, 0xB5A796, 0xC9B0AC, 0x7F8A7D, 0x96453D, 0x344B66)]
# Calmed urban accents (signs, awnings, canopies, stalls) without neon toy glare.
TONES = [Finish("painted", c) for c in (0x993B32, 0xB8933C, 0x355C8A, 0x346E4E, 0xAA6234, 0xA65C74, 0xD2CFC7, 0x5A4878)]


def swept_roof(m, x, y, w, d, z, rise, roof=GREY_TILE, trim=RED, over=1.0, lift=0.45, end=0.45, along="x", ridge=None, gable=STONE, horn=0.0):
    """A hip-and-gable roof whose slopes sag and whose corners rise. `w` runs
    along the ridge. The hips climb `end` of the way, then a gable stands."""
    ridge = ridge or roof
    a0, b0 = w / 2 + over, d / 2 + over
    top = a0 - b0 * end
    turn = 0 if along == "x" else 90
    if w * d > 24:
        size = (w * 0.9, d * 0.5) if along == "x" else (d * 0.5, w * 0.9)
        m.far.append(("roof", x, y, *size, z, z + rise * 0.8))
    thick = 0.16
    out = lambda t: (max(a0 - b0 * t, top), b0 * (1 - t))
    high = lambda s, t: z + rise * (0.52 * t + 0.48 * t * t) + lift * abs(s) ** 4 * (1 - t) ** 2
    levels = [end * k / 3 for k in range(3)] + [end + (1 - end) * k / 3 for k in range(4)]
    # Tiles run on over the bends: `down` is the way up the slope so far.
    scale, down = METRES[roof.material.split(".")[0]], {0: 0.0}
    for t, q in zip(levels, levels[1:]):
        down[q] = down[t] + math.hypot(b0 * (q - t), high(0, q) - high(0, t))
    marks = [-1, -0.82, -0.55, 0, 0.55, 0.82, 1]
    for quarter in range(4):
        f = Frame((x, y, 0), turn + 90 * quarter)
        flat = quarter % 2 == 0
        size = lambda t: out(t) if flat else out(t)[::-1]
        for t, q in zip(levels, levels[1:]):
            if not flat and q > end + 1e-6:
                break
            for s, r in zip(marks, marks[1:]):
                (ua, na), (ub, nb) = size(t), size(q)
                corners = [f.at(s * ua, high(s, t) + thick, na), f.at(r * ua, high(r, t) + thick, na), f.at(r * ub, high(r, q) + thick, nb), f.at(s * ub, high(s, q) + thick, nb)]
                m.face(corners, roof, uv=[(u / scale, down[c] / scale) for u, c in ((s * ua, t), (r * ua, t), (r * ub, q), (s * ub, q))])
        # Fascia and soffit.
        ua, na = size(0)
        wall = (w / 2, d / 2) if flat else (d / 2, w / 2)
        for s, r in zip(marks, marks[1:]):
            p, q = f.at(s * ua, high(s, 0), na), f.at(r * ua, high(r, 0), na)
            m.face([p, q, q + UP * thick, p + UP * thick], trim)
            m.face([f.at(s * wall[0], z, wall[1]), f.at(r * wall[0], z, wall[1]), q, p][::-1], trim)
        if not flat:
            # The gable stands a little inside the edge of the roof.
            n = top - 0.28
            h = b0 * (1 - end)
            shape = [(-h, high(0, end)), (h, high(0, end))] + [(b0 * (1 - t), high(0, t) + 0.02) for t in levels[4:]] + [(-b0 * (1 - t), high(0, t) + 0.02) for t in levels[4:-1][::-1]]
            m.face([f.at(u, v, n) for u, v in shape], gable)
            m.face([f.at(-h, high(0, end) + thick, n), f.at(-h, high(0, end) + thick, top), f.at(h, high(0, end) + thick, top), f.at(h, high(0, end) + thick, n)], roof)
            for s in (-1, 1):
                m.tube([f.at(s * b0 * (1 - t), high(0, t) + thick + 0.06, top - 0.08) for t in levels[3:]], 0.1, ridge, 5)
        # Hips.
        m.tube([f.at(size(t)[0], high(1, t) + thick + 0.05, size(t)[1]) for t in levels[:4]], 0.1, ridge, 5)
        if horn:
            u, n = size(0)
            way = (f.u + f.n).normalized()
            tip = f.at(u, high(1, 0) + thick, n)
            m.tube([tip, tip + way * 0.3 * horn + UP * 0.16 * horn, tip + way * 0.45 * horn + UP * 0.5 * horn], 0.07, ridge, 5)
    f = Frame((x, y, 0), turn)
    peak = z + rise + thick
    m.bar(f, -top, top, peak - 0.05, peak + 0.3, -0.13, 0.13, ridge, back=True)
    for s in (-1, 1):
        a, b = sorted((s * top, s * (top - 0.35)))
        m.bar(f, a, b, peak + 0.3, peak + 0.62, -0.13, 0.13, ridge, back=True)
    return peak


def skirt_roof(m, footprint, z, out, rise, roof=GREY_TILE, trim=RED, lift=0.35):
    """A narrow roof around a wall between two floors, with raised corners."""
    outer = offset(footprint, out)
    for i, f in enumerate(edges(footprint)):
        a, b = Vector((*outer[i], z)), Vector((*outer[(i + 1) % len(outer)], z))
        c, e = Vector((*footprint[(i + 1) % len(outer)], z + rise)), Vector((*footprint[i], z + rise))
        marks = [0, 0.12, 0.3, 0.7, 0.88, 1]
        curl = lambda k: UP * (lift * abs(2 * k - 1) ** 5)
        for k, j in zip(marks, marks[1:]):
            p, q = a.lerp(b, k) + curl(k), a.lerp(b, j) + curl(j)
            top = [p + UP * 0.14, q + UP * 0.14, e.lerp(c, j) + UP * 0.14, e.lerp(c, k) + UP * 0.14]
            scale = METRES[roof.material.split(".")[0]]
            m.face(top, roof, uv=[(point.dot(f.u) / scale, h * math.hypot(out, rise) / scale) for point, h in zip(top, (0, 0, 1, 1))])
            m.face([p, q, q + UP * 0.14, p + UP * 0.14], trim)
            m.face([q, p, e.lerp(c, k) - UP * rise, e.lerp(c, j) - UP * rise], trim)
        m.tube([a + curl(0) + UP * 0.2, e + UP * 0.2], 0.09, roof, 5)


def sign(m, f, u, v, w, h, tone, ink=None, out=0.2, upright=False):
    """A shop sign. Strokes of different lengths stand for the lettering."""
    ink = ink or STONE
    m.bar(f, u - w / 2, u + w / 2, v, v + h, 0, out, tone)
    if upright:
        size = w * 0.62
        for k in range(int(h / (size * 1.35))):
            y = v + h - (k + 1) * size * 1.35
            glyph(m, f, u, y, size, ink, out)
        return
    size = h * 0.62
    count = max(1, int(w * 0.86 / (size * 1.25)))
    for k in range(count):
        glyph(m, f, u + (k - (count - 1) / 2) * size * 1.25, v + h * 0.19, size, ink, out)


def glyph(m, f, u, v, size, ink, n):
    """A square of strokes that reads as a character without being one."""
    t = size * 0.13
    for y in m.random.sample((0.02, 0.28, 0.55, 0.85), 3):
        a = m.random.choice((0, 0, 0.2))
        m.bar(f, u - size * (0.5 - a), u + size * (0.5 - a), v + size * y, v + size * y + t, n, n + 0.025, ink, ends=False, under=False)
    for x in m.random.sample((-0.45, -0.1, 0.1, 0.32), 2):
        m.bar(f, u + size * x, u + size * x + t, v, v + size, n, n + 0.028, ink, ends=False, under=False)


def cloth_glyph(m, f, u, v, size, ink, held, hold="banner", n=0.0):
    """A character painted on a sheet that hangs from `held`. It shows on both
    sides."""
    strokes = [(-0.5 + a, 0.5 - a, y, y + 0.13) for y in m.random.sample((0.02, 0.28, 0.55, 0.85), 3) for a in (m.random.choice((0, 0, 0.2)),)]
    strokes += [(x, x + 0.13, 0, 1) for x in m.random.sample((-0.45, -0.1, 0.1, 0.32), 2)]
    for a, b, low, high in strokes:
        for side in (-0.007, 0.007):
            span = (u + size * a, u + size * b)
            # Away from the pole, like the banner.
            span = span if held[0] < u else span[::-1]
            m.cloth(f, *span, v + size * low, v + size * high, ink, hold, n + side, held, 0.12)


def blade(m, f, u, v, h, tone, out=1.05, ink=None, wide=0.16):
    """A sign that sticks out over the pavement."""
    m.bar(f, u - wide / 2, u + wide / 2, v, v + h, 0.1, out, tone, back=True)
    size = (out - 0.1) * 0.62
    for s in (-1, 1):
        side = Frame(f.at(u + s * wide / 2, 0, (0.1 + out) / 2), f.degrees + 90 * s)
        for k in range(int(h / (size * 1.35))):
            glyph(m, side, 0, v + h - (k + 1) * size * 1.35, size, ink or STONE, 0)


def unit(m, f, u, v, n=0.0):
    """An air conditioner's outdoor unit with brushed metal casing and louvered grille."""
    m.bar(f, u - 0.42, u + 0.42, v, v + 0.6, n + 0.03, n + 0.4, Finish("metal", 0xB8B6AF), back=True)
    m.bar(f, u - 0.34, u + 0.14, v + 0.07, v + 0.53, n + 0.4, n + 0.42, Finish("grille", 0x6E7276))


def grille(m, f, u, v, w, h, finish=INOX, n=0.1, out=0.0):
    """Bars over a window. With `out` they form a cage."""
    count = max(2, round(w / 0.24))
    for k in range(count + 1):
        x = u - w / 2 + w * k / count
        m.bar(f, x - 0.014, x + 0.014, v, v + h, n + out, n + out + 0.025, finish, under=False)
    for y in (0.02, 0.5, 0.97):
        m.bar(f, u - w / 2, u + w / 2, v + h * y - 0.014, v + h * y + 0.014, n + out, n + out + 0.03, finish, ends=False)
    if out:
        for y in (0, h):
            m.bar(f, u - w / 2, u + w / 2, v + y - 0.02, v + y + 0.02, 0, n + out, finish)


def lattice(m, f, u0, u1, v0, v1, finish, n=0.0, gap=0.17, rows=1, wide=0.05):
    """Close upright timber bars."""
    count = max(1, round((u1 - u0) / gap))
    for k in range(count + 1):
        x = u0 + (u1 - u0) * k / count
        m.bar(f, x - wide / 2, x + wide / 2, v0, v1, n, n + 0.06, finish, under=False)
    for k in range(rows + 1):
        y = v0 + (v1 - v0) * k / rows
        m.bar(f, u0, u1, y - 0.04, y + 0.04, n, n + 0.08, finish, ends=False)


def breeze(m, f, u0, u1, v0, v1, finish, size=0.36):
    """A screen of pierced concrete blocks."""
    m.face([f.at(u0, v0, 0.02), f.at(u1, v0, 0.02), f.at(u1, v1, 0.02), f.at(u0, v1, 0.02)], Finish("smooth", 0x3A3F40))
    across, up = max(1, round((u1 - u0) / size)), max(1, round((v1 - v0) / size))
    for k in range(across + 1):
        x = u0 + (u1 - u0) * k / across
        m.bar(f, x - 0.045, x + 0.045, v0, v1, 0.02, 0.17, finish, under=False)
    for k in range(up + 1):
        y = v0 + (v1 - v0) * k / up
        m.bar(f, u0, u1, y - 0.045, y + 0.045, 0.02, 0.165, finish, ends=False)


def laundry(m, f, u0, u1, v, n):
    m.bar(f, u0, u1, v, v + 0.03, n, n + 0.03, STEEL, back=True)
    x = u0 + 0.1
    while x < u1 - 0.35:
        w, drop = m.random.uniform(0.28, 0.5), m.random.uniform(0.45, 0.8)
        m.cloth(f, x, x + w, v - drop, v + 0.02, m.random.choice(CLOTHES), n=n + 0.035)
        x += w + 0.08


def pots(m, f, us, v=0.0, n=0.35, r=0.26):
    for u in us:
        p = f.at(u, v, n)
        turn = 360 * m.random.random()
        # Large ones stand in pairs beside a door, and small ones as they come.
        kind = DOORS[m.flora] if r >= 0.3 else m.garden.choice(POTS[m.flora])
        high = {"kumquat_pot": 1.3, "boxwood_pot": 1.0, "bonsai_pot": 0.62, "areca_pot": 1.05}.get(kind, 0.8)
        m.plant(kind, p.x, p.y, p.z, high * min(1, r / 0.26), 0, turn, m.bloom(kind))


def lantern(m, x, y, z, r=0.24, tone=None, tall=0.9):
    """Hangs down from `z`."""
    h = r * 2 * tall
    m.lathe(x, y, [(0, z - h), (r * 0.5, z - h), (r, z - h * 0.65), (r, z - h * 0.35), (r * 0.5, z), (0, z)], tone or TONES[0], 10)
    m.cylinder(x, y, z, z + 0.05, r * 0.5, GOLD, 8)
    m.cylinder(x, y, z - h - 0.05, z - h, r * 0.5, GOLD, 8)


def tree(m, x, y, high=4.2, r=1.5, finish=HEDGE, z=0.0):
    """`high` is the middle of its crown."""
    turn, *_ = [360 * m.random.random() for _ in range(4)]
    if is_green(finish.colour):
        kind = "pine" if finish == PINE else m.garden.choice(TREES[m.flora])
        petal = m.bloom(kind)
    else:
        kind, petal = "cherry", finish.colour
    m.plant(kind, x, y, z, high + r * 0.9, r * 1.35, turn, petal)


def garden_pine(m, x, y, high=3.4):
    """A pruned pine: flat clouds of needles on a leaning trunk."""
    turn, *_ = [360 * m.random.random() for _ in range(4)]
    m.plant("pine", x, y, 0, high + 0.4, 0, turn)


def palm(m, x, y, high=4.5, z=0.0):
    m.plant(m.garden.choice(("coconut", "royalpalm")), x, y, z, high + 0.7, 1.9, 360 * m.garden.random())


def parasol(m, x, y, tone, r=1.2, z=0.0):
    m.post(x, y, z, z + 2.3, 0.06, STEEL)
    for k in range(8):
        a, b = (2 * math.pi * i / 8 for i in (k, k + 1))
        rim = [(x + r * math.cos(t), y + r * math.sin(t), z + 2.05) for t in (a, b)]
        m.face([rim[0], rim[1], (x, y, z + 2.6)], tone if k % 2 else STONE)
        m.face([rim[1], rim[0], (x, y, z + 2.55)], tone)


def table(m, x, y, z=0.0, tone=None, seats=4):
    m.cylinder(x, y, z + 0.66, z + 0.72, 0.45, STONE, 10)
    m.post(x, y, z, z + 0.66, 0.08, STEEL)
    for k in range(seats):
        a = 2 * math.pi * (k + 0.5) / seats
        m.box(x + 0.75 * math.cos(a), y + 0.75 * math.sin(a), z, 0.34, 0.34, 0.42, tone or TONES[0])


def car(m, x, y, tone=None, z=0.0, small=False, turn=0.0):
    """A real parked vehicle drawn by the client. `turn=0` faces the street (-Y)."""
    m.mark("car small" if small else "car", x, y, z, turn)


WARM_LAMP = Finish("lamp", 0xFFE0A8)


def porch_lamp(m, f, u, v, n=0.0, frame=BLACK):
    """A small architectural wall sconce that glows softly after dark."""
    m.bar(f, u - 0.08, u + 0.08, v, v + 0.24, n, n + 0.06, frame)
    m.bar(f, u - 0.06, u + 0.06, v + 0.04, v + 0.20, n + 0.06, n + 0.13, WARM_LAMP)
    m.bar(f, u - 0.09, u + 0.09, v + 0.20, v + 0.25, n, n + 0.15, frame)


def visor(m, f, u, v, w, out=0.55, thick=0.08, finish=BLACK, brackets=True):
    """A sleek rain hood / hisashi canopy over a window or doorway."""
    m.bar(f, u - w / 2, u + w / 2, v, v + thick, 0, out, finish)
    m.bar(f, u - w / 2 - 0.03, u + w / 2 + 0.03, v + thick, v + thick + 0.03, 0, out + 0.03, finish)
    if brackets and out >= 0.45:
        for s in (-1, 1):
            x = u + s * (w / 2 - 0.14)
            m.tube([f.at(x, v - out * 0.48, 0.02), f.at(x, v + 0.01, out * 0.85)], 0.028, finish, 4)


def gutter_eave(m, f, u0, u1, v, n=0.45, finish=DARK, drop_u=None, v_low=0.06):
    """Rain gutter along an eave with optional vertical downspout to the ground."""
    m.bar(f, u0, u1, v - 0.09, v, n - 0.09, n + 0.02, finish, back=True)
    if drop_u is not None:
        m.tube([f.at(drop_u, v - 0.06, n - 0.03), f.at(drop_u, v - 0.28, 0.08), f.at(drop_u, v_low, 0.08)], 0.038, finish, 5)
        for h in (v_low + 0.9, v * 0.55):
            if h < v - 0.4:
                m.bar(f, drop_u - 0.06, drop_u + 0.06, h, h + 0.04, 0, 0.12, finish, ends=False)


def driveway(m, x, y, w, d, finish=PAVING, curb=GREY_STONE, z=0.05):
    """A bordered residential driveway pad that sits cleanly on the lawn, with
    an approach mark so the client connects it seamlessly to the street."""
    y_front = y - d / 2
    if y_front <= -5.0:
        new_front = min(y_front, -7.2)
        y_back = y + d / 2
        y = (new_front + y_back) / 2
        d = y_back - new_front
        m.mark(f"approach {w + 0.16:.2f}", x, new_front + 0.35)
    m.box(x, y, 0, w, d, z, finish)
    if curb:
        for s in (-1, 1):
            m.box(x + s * (w / 2 + 0.07), y, 0, 0.14, d, z + 0.04, curb)


def walkway(m, x, y0, y1, w=1.15, finish=PAVING, stones=False, z=0.06):
    """A neat garden path or stepping-stone trail from gate to porch, with an
    approach mark so the client connects it seamlessly to the street."""
    lo, hi = sorted((y0, y1))
    if lo <= -5.5:
        m.mark(f"approach {w:.2f}", x, lo + 0.25)
    if not stones:
        m.box(x, (lo + hi) / 2, 0, w, hi - lo, z, finish)
        return
    count = max(2, round((hi - lo) / 0.72))
    for k in range(count):
        py = lo + (hi - lo) * (k + 0.5) / count
        px = x + (0.08 if k % 2 else -0.08)
        m.box(px, py, 0, w * 0.78, 0.48, z, finish)


def carport(m, x, y, w=3.2, d=5.2, h=2.45, post_fin=DARK, roof_fin=None, side="right", small=False, z=0.06, turn=0.0):
    """A crisp cantilevered residential carport with a real parked car mark."""
    roof_fin = roof_fin or Finish("smooth", 0x9BB2BA)
    driveway(m, x, y, w, d + 0.8, Finish("concrete", 0xBAB6AC), GREY_STONE, z)
    px = x + (w / 2 - 0.12) * (1 if side == "right" else -1)
    for sy in (-d * 0.36, 0.0, d * 0.36):
        m.post(px, y + sy, z, h, 0.11, post_fin)
        m.box(x, y + sy, h - 0.10, w - 0.12, 0.10, 0.10, post_fin)
    m.box(x, y, h, w + 0.12, d + 0.15, 0.07, post_fin, roof_fin)
    # Wheel stop block near the rear of the bay.
    m.box(x, y + d * 0.34, z, w * 0.62, 0.16, 0.11, CONCRETE)
    car(m, x, y - 0.15, z=z, small=small, turn=turn)


def fence_wall(m, x0, y0, x1, y1, h=1.35, base=CONCRETE, cap=GREY_STONE, slats=None, base_h=None, thick=0.16):
    """A residential boundary wall: solid masonry base, optional timber/metal
    privacy slats above, and a stone or tile coping cap."""
    a, b = Vector((x0, y0, 0)), Vector((x1, y1, 0))
    way = b - a
    if way.length < 0.15:
        return
    mid = (a + b) / 2
    f = Frame((mid.x, mid.y, 0), math.degrees(math.atan2(way.y, way.x)), way.length / 2)
    solid_h = h if slats is None else (base_h if base_h is not None else h * 0.48)
    m.bar(f, -f.half, f.half, 0, solid_h, -thick / 2, thick / 2, base, back=True, under=False)
    if cap and slats is None:
        m.bar(f, -f.half - 0.03, f.half + 0.03, solid_h, solid_h + 0.10, -thick / 2 - 0.06, thick / 2 + 0.06, cap, back=True)
    elif slats is not None:
        if cap:
            m.bar(f, -f.half, f.half, solid_h, solid_h + 0.06, -thick / 2 - 0.03, thick / 2 + 0.03, cap, back=True)
        posts = max(2, round(way.length / 1.8))
        for k in range(posts + 1):
            u = -f.half + 2 * f.half * k / posts
            m.bar(f, u - 0.035, u + 0.035, solid_h, h, -0.035, 0.035, DARK, back=True, under=False)
        rows = max(2, round((h - solid_h - 0.08) / 0.16))
        for r in range(rows):
            v = solid_h + 0.10 + (h - solid_h - 0.12) * r / rows
            m.bar(f, -f.half + 0.03, f.half - 0.03, v, v + 0.10, -0.02, 0.025, slats, back=True, ends=False)


def gate_post(m, x, y, h=1.55, w=0.38, finish=STONE, cap=DARK, lamp_top=True, mailbox=False):
    """A residential gate pillar with coping cap, optional warm gate lantern and mailbox."""
    m.box(x, y, 0, w, w, h, finish)
    m.box(x, y, h, w + 0.08, w + 0.08, 0.09, cap)
    if lamp_top:
        m.box(x, y, h + 0.09, 0.14, 0.14, 0.18, WARM_LAMP)
        m.box(x, y, h + 0.27, 0.18, 0.18, 0.04, cap)
    if mailbox:
        m.box(x, y - w / 2 - 0.04, h * 0.56, 0.26, 0.08, 0.18, INOX)
        m.box(x, y - w / 2 - 0.03, h * 0.74, 0.16, 0.06, 0.08, BLACK)


def patio_deck(m, x, y, w, d, h=0.28, wood=OAK, border=GREY_STONE):
    """A timber garden deck or engawa veranda with low masonry footing."""
    m.box(x, y, 0, w - 0.14, d - 0.14, h - 0.07, border)
    m.box(x, y, h - 0.07, w, d, 0.07, wood, wood)


def garage_door(m, f, u, v, w, h, finish=OAK, panels=5, n=-0.24):
    """A recessed sectional/slatted residential garage door with crisp shadow lines."""
    m.face([f.at(u - w / 2, v, n), f.at(u + w / 2, v, n), f.at(u + w / 2, v + h, n), f.at(u - w / 2, v + h, n)], finish)
    step_h = h / panels
    for k in range(panels):
        y0 = v + k * step_h + 0.025
        y1 = v + (k + 1) * step_h - 0.025
        m.bar(f, u - w / 2 + 0.04, u + w / 2 - 0.04, y0, y1, n, n + 0.04, finish, ends=False)


def ac_stack(m, f, u, v=0.08, count=1, n=0.0):
    """Outdoor AC unit(s) with vertical conduit casing running up the wall."""
    for k in range(count):
        y = v + k * 0.72
        unit(m, f, u, y, n)
    m.bar(f, u + 0.44, u + 0.54, v + 0.15, v + count * 0.72 + 1.5, n, n + 0.07, STONE, ends=False)


def meter_box(m, f, u, v=1.05):
    """Electric/gas meter box and slim conduit pipe for side/rear elevation realism."""
    m.bar(f, u - 0.18, u + 0.18, v, v + 0.42, 0, 0.14, STONE)
    m.tube([f.at(u - 0.06, 0.05, 0.05), f.at(u - 0.06, v + 0.02, 0.05)], 0.022, STEEL, 4)


def garden_bed(m, x, y, w, d, border=GREY_STONE, z=0.05):
    """Low stone-bordered planting bed with seasonal flowers and shrubs."""
    m.planter(x, y, z, w, d, 0.24, border)


def aerial(m, x, y, z):
    m.tube([(x, y, z), (x, y, z + 2.4)], 0.03, STEEL, 4)
    for k in range(4):
        m.tube([(x - 0.5 + k * 0.08, y, z + 1.9 + k * 0.13), (x + 0.5 - k * 0.08, y, z + 1.9 + k * 0.13)], 0.02, STEEL, 4)


def floors_of(m, f, low, count, floor, wall, us, style, sill=0.95, skip=()):
    """The same row of windows on every floor of a wall."""
    for k in range(count):
        with m.facade(f, low + k * floor, low + (k + 1) * floor, wall) as g:
            if k not in skip:
                g.row(us, low + k * floor + sill, style)


def zigzag(m, f, u, n, low, floors, floor, finish=STEEL, w=2.6, d=1.3):
    """An outdoor steel stair: `u` is its middle and `n` the wall's distance."""
    for k in range(floors):
        a, b = low + k * floor, low + (k + 1) * floor
        left, right = u - w / 2, u + w / 2
        s = 1 if k % 2 == 0 else -1
        m.bar(f, left if s < 0 else right - 0.7, left + 0.7 if s < 0 else right, b - 0.1, b, n, n + d, finish, back=True)
        x0, x1 = (left + 0.3, right - 0.7) if s > 0 else (right - 0.3, left + 0.7)
        for q in (n + 0.08, n + d - 0.08):
            m.tube([f.at(x0, a, q), f.at(x1, b, q)], 0.06, finish, 4)
            m.tube([f.at(x0, a + 0.95, q), f.at(x1, b + 0.95, q)], 0.03, finish, 4)
        for i in range(9):
            t = (i + 0.5) / 9
            x = x0 + (x1 - x0) * t
            m.bar(f, x - 0.13, x + 0.13, a + (b - a) * t, a + (b - a) * t + 0.04, n + 0.08, n + d - 0.08, finish, ends=False)
    for x in (u - w / 2, u + w / 2):
        for q in (n + 0.05, n + d - 0.05):
            p = f.at(x, 0, q)
            m.post(p.x, p.y, 0, low + floors * floor + 0.9, 0.09, finish)


def cycles(m, x, y, count, step=0.72):
    """A row of parked bicycles."""
    for k in range(count):
        a = x + k * step
        for b in (y, y + 0.8):
            m.tube([(a, b + 0.3 * math.cos(t * math.pi / 3), 0.36 + 0.3 * math.sin(t * math.pi / 3)) for t in range(7)], 0.025, BLACK, 4)
        m.tube([(a, y, 0.36), (a, y + 0.25, 0.8), (a, y + 0.8, 0.36)], 0.03, TONES[k % 5], 4)


def downpipe(m, f, u, floor, finish=INOX):
    m.tube([f.at(u, 0, 0.09), f.at(u, floor, 0.09)], 0.045, finish, 5)
    m.bar(f, u - 0.08, u + 0.08, floor * 0.5, floor * 0.5 + 0.05, 0, 0.14, finish, ends=False)


def flank(m, f, floor, wall, trim, us=(), ribs=None, pipes=(), out=0.28):
    """One storey of an end wall, which has no balconies: a ledge at the floor,
    small windows under hoods, and pipes. `ribs` is a finish and the stretch of
    wall it stands on. Nothing comes further `out` than the lot allows."""
    with m.facade(f, 0, floor, wall) as g:
        g.row(us, 1.15, Window(0.8, 0.95, cols=1, frame=INOX, sill=None))
    if out > 0.2:
        for u in us:
            m.bar(f, u - 0.55, u + 0.55, 2.16, 2.23, 0, out, trim)
            m.bar(f, u - 0.5, u + 0.5, 1.05, 1.15, 0, 0.12, trim)
    m.bar(f, -f.half, f.half, -0.08, 0.08, 0, min(0.12, out), trim)
    if ribs:
        finish, low, high = ribs
        count = max(2, round((high - low) / 0.95))
        for k in range(count + 1):
            u = low + 0.07 + (high - low - 0.14) * k / count
            m.bar(f, u - 0.07, u + 0.07, 0.08, floor - 0.08, 0.04, min(0.18, out), finish, under=False)
    for u in pipes:
        downpipe(m, f, u, floor)
