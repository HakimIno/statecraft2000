"""The ships that call at the harbour. They sail, so each is a model by itself.

A ship floats at zero, its bow looks along X and its left side to the back. It
lies evenly about zero, since the client turns it about its middle."""
from details import *
from harbour import CONTAINERS, NAVY, ORANGE, RUBBER, SAFETY, SHIP_RED, SNOW, TEAK, container, even, sized, toward

GREY_DECK = Finish("girder", 0x77867F)
GREEN_DECK = Finish("girder", 0x5F7F6E)
RED_DECK = Finish("girder", 0x8E4A3C)
CANVAS = Finish("smooth", 0xE9E6DC)


class Hull:
    """A hull through `[(x, half width at the water, half width and height of
    the deck), ...]` from the stern to the bow, drawn as one smooth skin."""

    # Heights below the water in parts of the draught, and how wide it is there.
    BELOW = ((-1.0, 0.0), (-0.98, 0.55), (-0.80, 0.88), (-0.45, 0.985), (0.0, 1.0))
    STEPS = 5

    def __init__(self, stations, draught, line=0.42, flare=1.6, forefoot=3.0, rake=1.2):
        """The stem leans forward by `rake` metres at the deck."""
        self.stations, self.draught, self.line, self.flare, self.rake = stations, draught, line, flare, rake
        self.x0, self.x1 = stations[0][0], stations[-1][0]
        self.forefoot = forefoot

    def at(self, x):
        """Half width at the water, and that and the height of the deck."""
        s = self.stations
        i = next((k for k in range(len(s) - 2) if x < s[k + 1][0]), len(s) - 2)
        a, b = s[i], s[i + 1]
        t = min(1, max(0, (x - a[0]) / (b[0] - a[0])))
        slope = lambda k, c: 0.0 if k in (0,) else (s[min(k + 1, len(s) - 1)][c] - s[k - 1][c]) / (s[min(k + 1, len(s) - 1)][0] - s[k - 1][0])
        out = []
        for c in (1, 2, 3):
            wide = b[0] - a[0]
            h = (2 * t**3 - 3 * t * t + 1, t**3 - 2 * t * t + t, 3 * t * t - 2 * t**3, t**3 - t * t)
            out.append(max(0.03, h[0] * a[c] + h[1] * wide * slope(i, c) + h[2] * b[c] + h[3] * wide * slope(i + 1, c)))
        return out

    def half(self, x, z):
        """Half width at a height above the water."""
        water, wide, high = self.at(x)
        t = min(1, max(0, z / high))
        return water + (wide - water) * t**self.flare

    def deck(self, x):
        return self.at(x)[2]

    def lean(self, x, z):
        """Where a point of the side really lies along the ship."""
        near = max(0.0, (x - self.x1 + 11) / 11) ** 2
        return x + self.rake * near * max(0.0, z) / self.deck(x)

    def frame(self, x, side):
        """A plane against the side at `x`. Its `u` runs to the right of who
        looks at it, and `v` counts from the water."""
        z = self.deck(x) * 0.6
        slope = (self.half(x + 0.4, z) - self.half(x - 0.4, z)) / 0.8
        turn = math.degrees(math.atan(slope))
        return Frame((self.lean(x, z), side * self.half(x, z), 0), -turn if side < 0 else 180 + turn)

    def rows(self, count):
        out = []
        for i in range(count + 1):
            # Closer together where the bow curves in.
            t = i / count
            x = self.x0 + (self.x1 - self.x0) * (t + 0.10 * math.sin(math.pi * t) * t)
            water, wide, high = self.at(x)
            # The keel comes up to the stem.
            up = max(0.0, (x - (self.x1 - self.forefoot)) / self.forefoot) ** 2 * 0.75
            aft = max(0.0, (self.x0 + 5 - x) / 5) ** 1.5 * 0.55
            deep = self.draught * (1 - max(up, aft))
            row = [(x, water * w, deep * d) for d, w in self.BELOW]
            row.append((x, self.half(x, self.line), self.line))
            for k in range(1, self.STEPS):
                z = self.line + (high - self.line) * k / (self.STEPS - 1)
                row.append((x, self.half(x, z), z))
            row = [(self.lean(x, z), y, z) for _, y, z in row]
            out.append(row)
        return out

    def skin(self, m, bottom, boot, side, deck, count=34, strake=None):
        """`strake` colours the top of the side."""
        rows = self.rows(count)
        scale = METRES["plating"]
        paint = lambda f: f._replace(material=f.material.replace("smooth", "plating"))
        levels = len(rows[0])
        kinds = [bottom] * 4 + [boot] + [side] * (levels - 6)
        if strake:
            kinds[-1] = strake
        for s in (-1, 1):
            start = len(m.points)
            m.points.extend(Vector((x, s * y, z)) for row in rows for x, y, z in row)
            for i in range(len(rows) - 1):
                for k in range(levels - 1):
                    quad = [(i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)]
                    quad = quad if s < 0 else quad[::-1]
                    uv = [(rows[a][b][0] / scale, rows[a][b][2] / scale) for a, b in quad]
                    m.faces.append(([start + a * levels + b for a, b in quad], paint(kinds[k]), True, uv, None, False))
        for row, way in ((rows[0], -1), (rows[-1], 1)):
            for k in range(1, levels - 1):
                quad = [(p[0], q * p[1], p[2]) for p, q in ((row[k], -1), (row[k], 1), (row[k + 1], 1), (row[k + 1], -1))]
                toward(m, quad, paint(kinds[k]), (way, 0, 0))
        for a, b in zip(rows, rows[1:]):
            p, q = a[-1], b[-1]
            toward(m, [(p[0], -p[1], p[2]), (q[0], -q[1], q[2]), (q[0], q[1], q[2]), (p[0], p[1], p[2])], deck, (0, 0, 1))

    def path(self, x0, x1, inset=0.0, count=12):
        """Points along the edge of the deck: x, half width and height."""
        xs = [x0 + (x1 - x0) * k / count for k in range(count + 1)]
        return [(self.lean(x, self.deck(x)), max(0.05, self.at(x)[1] - inset), self.deck(x)) for x in xs]

    def bulwark(self, m, x0, x1, high, finish, cap, count=12):
        """A steel wall around a deck, with a rail on it and ribs inside."""
        outer, inner = self.path(x0, x1, 0.0, count), self.path(x0, x1, 0.12, count)
        for s in (-1, 1):
            for (a, p), (b, q) in zip(zip(outer, inner), zip(outer[1:], inner[1:])):
                up = lambda c, by: (c[0], s * c[1], c[2] + by)
                toward(m, [up(a, 0), up(b, 0), up(b, high), up(a, high)], finish, (0, s, 0))
                toward(m, [up(p, 0), up(q, 0), up(q, high), up(p, high)], finish, (0, -s, 0))
                toward(m, [up(a, high), up(b, high), up(q, high), up(p, high)], cap, (0, 0, 1))
            m.tube([(x, s * (y - 0.05), z + high + 0.02) for x, y, z in outer], 0.07, cap, 5)
            for x, y, z in inner[1:-1]:
                m.box(x, s * (y - 0.12), z, 0.06, 0.24, high * 0.9, finish)

    def rubbing(self, m, x0, x1, z, r=0.12, finish=RUBBER, count=16):
        """A bar along the side that takes the knocks of the quay."""
        for s in (-1, 1):
            xs = [x0 + (x1 - x0) * k / count for k in range(count + 1)]
            m.tube([(self.lean(x, z), s * (self.half(x, z) + r * 0.4), z) for x in xs], r, finish, 6)

    def line_of(self, m, x0, x1, z0, z1, finish, count=16):
        """A painted line along the side."""
        xs = [x0 + (x1 - x0) * k / count for k in range(count + 1)]
        for s in (-1, 1):
            for a, b in zip(xs, xs[1:]):
                quad = [(self.lean(x, z), s * (self.half(x, z) + 0.05), z) for x, z in ((a, z0), (b, z0), (b, z1), (a, z1))]
                toward(m, quad, finish, (0, s, 0))

    def ports(self, m, xs, z, r=0.2):
        for x in xs:
            for s in (-1, 1):
                f = self.frame(x, s).moved(n=self.half(x, z) - self.half(x, self.deck(x) * 0.6))
                port(m, f, 0, z, r)

    def marks_of_depth(self, m, x):
        """Numbers at the bow and stern that tell how deep she lies."""
        for s in (-1, 1):
            f = self.frame(x, s)
            for k in range(6):
                z = 0.5 + 0.22 * k
                out = self.half(x, z) - self.half(x, self.deck(x) * 0.6) + 0.02
                m.bar(f, -0.09, 0.09 if k % 2 else 0.0, z, z + 0.1, out, out + 0.02, SNOW, ends=False, under=False)

    def name(self, m, x, z, size, count, ink):
        for s in (-1, 1):
            for k in range(count):
                at = x + (k - (count - 1) / 2) * size * 1.3
                f = self.frame(at, s)
                # The side flares, so what is flat stands clear at its top.
                out = self.half(at, z + size) - self.half(at, self.deck(at) * 0.6)
                glyph(m, f, 0, z, size, ink, out + 0.05)

    def anchor(self, m, x, z, size=1.0):
        """In its pipe, with the plate that the flukes lie against."""
        for s in (-1, 1):
            f = self.frame(x, s)
            n = self.half(x, z) - self.half(x, self.deck(x) * 0.6)
            ring = lambda r, d: [f.at(r * math.cos(k * math.pi / 6), z + r * math.sin(k * math.pi / 6), n + d) for k in range(12)]
            m.face(ring(0.42 * size, 0.05), BLACK)
            m.tube([f.at(0, z + 0.1 * size, n), f.at(0, z - 0.75 * size, n + 0.16)], 0.09 * size, DARK, 6)
            for q in (-1, 1):
                m.tube([f.at(0, z - 0.75 * size, n + 0.16), f.at(q * 0.48 * size, z - 0.6 * size, n + 0.2), f.at(q * 0.58 * size, z - 0.12 * size, n + 0.2)], 0.1 * size, DARK, 6)


def port(m, f, u, v, r=0.2, n=0.0):
    """A round window in a brass rim."""
    ring = lambda q: [(u + q * math.cos(k * math.pi / 5), v + q * math.sin(k * math.pi / 5)) for k in range(10)]
    m.face([f.at(a, b, n + 0.05) for a, b in ring(r * 1.32)], INOX)
    m.pane(f, ring(r), n + 0.07)


def prow(x0, x1, half, nose, steps=5):
    """The outline of a storey with a round front."""
    front = [(x1 - nose + nose * math.sin(a), half * math.cos(a) ** 0.7) for a in (math.pi / 2 * k / steps for k in range(steps))]
    tip = [(x1, 0.0)] if nose > half * 1.3 else [(x1, half * 0.35)]
    right = [(x, -y) for x, y in front + tip]
    left = [(x, y) for x, y in reversed(front + (tip if tip[0][1] else []))]
    return [(x0, -half)] + right + left + [(x0, half)]


def storey(m, shape, z, high, wall, style, gap=1.9, sill=0.95, over=0.25, deck=GREY_DECK, doors=()):
    """A deck of a ship: walls with a window in each bay under a deck that
    stands out. The faces of a round front get one wide window each. `doors`
    are at these x on both sides."""
    for f in edges(shape):
        wide = 2 * f.half
        with m.facade(f, z, z + high, wall) as g:
            if wide < 0.9:
                continue
            count = 1 if wide < 3.2 else max(1, round((wide - 0.6) / gap))
            for u in spread(count, f.half, 0.0 if count == 1 else 0.3):
                x = f.at(u, 0).x
                if any(abs(x - d) < gap * 0.55 for d in doors) and abs(f.n.y) > 0.9:
                    g.hole(u, z + 0.04, 0.85, 2.0, 0.0)
                    m.bar(f, u - 0.43, u + 0.43, z + 0.04, z + 2.04, -0.12, -0.06, NAVY, ends=False)
                    port(m, f, u, z + 1.55, 0.15, -0.06)
                    m.bar(f, u + 0.24, u + 0.32, z + 0.85, z + 1.15, -0.06, 0.02, INOX)
                    continue
                w = style.w if count > 1 else min(style.w * 1.4, wide - 0.3)
                g.window(u, z + sill, style.but(w=w))
    m.slab(offset(shape, over), z + high, z + high + 0.13, SNOW, deck, SNOW)


def boat(m, x, y, z, long=5.2, tone=ORANGE):
    """A lifeboat with a roof, that hangs from two davits."""
    s = 1 if y > 0 else -1
    n, h = 10, long / 2
    rings = []
    for k in range(9):
        t = -1 + k / 4
        r = (1 - abs(t) ** 2.6) ** 0.5 * 0.98 + 0.02
        rings.append([(x + t * h, y + 1.0 * r * math.cos(2 * math.pi * j / n), z + (0.85 if math.sin(2 * math.pi * j / n) < 0 else 0.7) * r * math.sin(2 * math.pi * j / n)) for j in range(n)])
    start = len(m.points)
    m.points.extend(Vector(p) for ring in rings for p in ring)
    for i in range(8):
        for j in range(n):
            q = (j + 1) % n
            low = math.sin(2 * math.pi * (j + 0.5) / n) < 0
            m.faces.append(([start + i * n + j, start + i * n + q, start + (i + 1) * n + q, start + (i + 1) * n + j], tone if not low else SNOW, True, None, None, False))
    m.box(x + h * 0.35, y, z + 0.6, long * 0.16, 0.9, 0.35, tone)
    m.tube([(x - h * 0.8, y + s * 0.97, z), (x + h * 0.8, y + s * 0.97, z)], 0.045, BLACK, 4)
    for a in (-h * 0.62, h * 0.62):
        m.tube([(x + a, y - s * 1.35, z - 1.1), (x + a, y - s * 1.35, z + 0.6), (x + a, y - s * 0.9, z + 1.35), (x + a, y, z + 1.45)], 0.09, SNOW, 6)
        m.tube([(x + a, y, z + 1.45), (x + a, y, z + 0.6)], 0.03, DARK, 4)


def bollards(m, x, y, z, turn=0):
    m.box(x, y, z, 1.0 if not turn else 0.4, 0.4 if not turn else 1.0, 0.07, DARK)
    for a in (-0.3, 0.3):
        dx, dy = (a, 0) if not turn else (0, a)
        m.cylinder(x + dx, y + dy, z + 0.07, z + 0.5, 0.12, DARK, 8, tip=0.13)


def winch(m, x, y, z, size=1.0, tone=GREEN_DECK):
    """A drum with its rope between two frames, and the motor beside it."""
    a = size
    m.box(x, y, z, 1.1 * a, 2.4 * a, 0.12, DARK)
    for s in (-1, 1):
        m.box(x, y + s * 0.62 * a, z + 0.1, 0.8 * a, 0.1, 0.85 * a, tone)
    m.tube([(x, y - 0.58 * a, z + 0.6 * a), (x, y + 0.58 * a, z + 0.6 * a)], 0.32 * a, Finish("smooth", 0xBFA877), 10)
    m.tube([(x, y - 1.15 * a, z + 0.6 * a), (x, y - 0.62 * a, z + 0.6 * a)], 0.17 * a, DARK, 8)
    m.box(x, y + 0.95 * a, z + 0.12, 0.6 * a, 0.5 * a, 0.7 * a, tone)


def raft(m, x, y, z, along=True):
    """A life raft in its white drum."""
    a, b = ((x - 0.55, y), (x + 0.55, y)) if along else ((x, y - 0.55), (x, y + 0.55))
    m.tube([(*a, z + 0.42), (*b, z + 0.42)], 0.32, SNOW, 10)
    m.box(x, y, z, 0.7 if along else 0.3, 0.3 if along else 0.7, 0.14, STEEL)


def mast(m, x, z, high, tone=SNOW, wide=3.0):
    """Two legs with yards, lights and a radar that looks ahead."""
    for s in (-1, 1):
        m.tube([(x - 0.5, s * 0.75, z), (x - 0.1, s * 0.16, z + high)], 0.09, tone, 6)
    m.tube([(x + 0.7, 0, z), (x, 0, z + high)], 0.09, tone, 6)
    for k, t in enumerate((0.42, 0.68, 0.9)):
        y = z + high * t
        m.box(x - 0.05, 0, y, 0.14, wide * (1 - 0.25 * k), 0.1, tone)
        for s in (-1, 1):
            m.lathe(x - 0.05, s * wide * (1 - 0.25 * k) / 2, [(0, y + 0.1), (0.09, y + 0.14), (0.09, y + 0.32), (0, y + 0.36)], (RED, SAFETY, SNOW)[k], 6)
    m.box(x + 0.55, 0, z + high * 0.5, 0.9, 0.7, 0.08, tone)
    m.cylinder(x + 0.65, 0, z + high * 0.5 + 0.08, z + high * 0.5 + 0.42, 0.16, tone, 8)
    m.box(x + 0.65, 0, z + high * 0.5 + 0.42, 0.24, 2.1, 0.2, tone)
    m.post(x, 0, z + high, z + high + 1.5, 0.05, tone)
    for s in (-1, 1):
        m.tube([(x - 0.2, s * 0.9, z + high * 0.68), (x - 0.4, s * 0.95, z + high * 1.35)], 0.02, tone, 4)


def funnel(m, x, z, long, wide, high, bands, lean=0.12):
    """An oval funnel: `bands` are pairs of its colours and where they end."""
    steps = 20
    ring = lambda h: [(x - lean * h + long / 2 * (1 - 0.06 * h / high) * math.cos(a), wide / 2 * (1 - 0.06 * h / high) * math.sin(a), z + h) for a in (2 * math.pi * k / steps for k in range(steps))]
    low = 0.0
    for tone, upto in bands:
        a, b = ring(low * high), ring(upto * high)
        quads = [(k, (k + 1) % steps, steps + (k + 1) % steps, steps + k) for k in range(steps)]
        m.mesh(a + b, quads, tone, True)
        low = upto
    m.face(ring(high), BLACK)
    top = z + high
    for dx, dy, r, up in ((0.5, 0.3, 0.2, 0.75), (0.5, -0.3, 0.2, 0.75), (-0.35, 0, 0.28, 0.95)):
        m.cylinder(x - lean * high + dx * long / 3, dy * wide / 2, top - 0.05, top + up, r, STEEL, 10, top=BLACK)
    # Louvres on both sides.
    for s, turn in ((-1, 0), (1, 180)):
        f = Frame((x - lean * high * 0.2, s * wide / 2, z), turn)
        for k in range(5):
            m.bar(f, -long * 0.17, long * 0.17, 0.35 + 0.2 * k, 0.45 + 0.2 * k, -0.02, 0.06, DARK)


@even
@sized(56, 12)
def ferry(m):
    """The ship that brings people: a white ferry of three decks with a round
    bridge, a sun deck and a funnel in the colour of its owner."""
    m.cladding = "plating"
    blue, red = ACCENT, Finish("smooth", 0xC93A2E)
    h = Hull([(-26.8, 3.9, 4.9, 2.95), (-23, 4.7, 5.2, 2.9), (-12, 5.1, 5.35, 2.9), (2, 5.1, 5.35, 2.9), (11, 4.6, 5.25, 3.05), (17, 3.3, 4.8, 3.45), (22, 1.7, 3.6, 4.0), (25.2, 0.55, 1.8, 4.5), (26.8, 0.04, 0.2, 4.85)], 2.3, forefoot=5.0)
    h.skin(m, SHIP_RED, BLACK, SNOW, GREY_DECK, 52)
    h.line_of(m, -26.0, 25.8, 2.18, 2.62, blue, 52)
    h.line_of(m, -26.0, 25.8, 1.98, 2.08, red, 52)
    h.rubbing(m, -26.0, 14.0, 1.25)
    h.ports(m, [-17.5 + 2.1 * k for k in range(15)], 1.66, 0.17)
    h.bulwark(m, 16.6, 26.4, 0.95, SNOW, blue, 10)
    h.anchor(m, 21.6, 2.75, 0.85)
    h.name(m, 19.0, 2.85, 0.5, 4, NAVY)
    h.marks_of_depth(m, 23.6)
    h.marks_of_depth(m, -25.0)
    # The ramp at the stern, with its warning stripes.
    f = Frame((-26.8, 0, 0), 270)
    m.bar(f, -2.9, 2.9, 0.75, 3.9, 0, 0.16, Finish("girder", 0xB9C2C6))
    for k in range(9):
        m.bar(f, -2.6 + 0.62 * k, -2.32 + 0.62 * k, 0.8, 1.1, 0.16, 0.19, SAFETY if k % 2 else BLACK, ends=False, under=False)
    for u in (-2.0, 0, 2.0):
        m.bar(f, u - 0.07, u + 0.07, 1.2, 3.85, 0.16, 0.26, STEEL)
    for u in (-3.6, 3.6):
        glyph(m, f, u, 1.35, 0.6, NAVY, 0.03)
    # Two decks of saloons.
    wide = Window(1.35, 1.05, cols=1, inset=0.07, bar=0.05, frame=DARK, sill=None)
    first, second = prow(-21.5, 16.6, 4.75, 5.0), prow(-19.0, 13.6, 4.5, 4.2)
    storey(m, first, 2.92, 2.55, SNOW, wide, doors=(-14.2, 3.2), over=0.3)
    storey(m, second, 5.6, 2.45, SNOW, wide, doors=(-16.2,), over=0.3)
    for s in (-1, 1):
        # A blue line under the windows of the upper saloon.
        f = Frame((-2.7, s * 4.5, 0), 0 if s < 0 else 180)
        m.bar(f, -12.0, 12.0, 5.75, 6.1, 0, 0.03, blue, ends=False, under=False)
        # Stairs from the deck at the stern.
        for k in range(9):
            m.box(-24.3 + 0.32 * k, s * 3.6, 2.95 + 0.27 * k, 0.34, 1.0, 0.07, STEEL)
        for q in (-0.5, 0.5):
            m.tube([(-24.5, s * 3.6 + q, 3.9), (-21.7, s * 3.6 + q, 6.3)], 0.035, SNOW, 5)
    top = 8.18
    # The bridge, with wings that reach over the side.
    bridge = prow(2.6, 11.6, 3.9, 2.6)
    m.slab(bridge, top, top + 0.95, SNOW)
    m.slab(offset(bridge, 0.22), top + 2.3, top + 2.62, SNOW, GREY_DECK, SNOW)
    for f in edges(bridge):
        if f.half < 0.35:
            continue
        m.glazing(f, -f.half, f.half, top + 0.95, top + 2.3, -0.03, max(1, round(f.half * 1.3)), 1, SNOW, 0.09, 0.05, rooms=1)
    m.core(6.2, 0, 5.0, 5.0, top, top + 0.9, 0)
    m.far.pop()
    for s in (-1, 1):
        m.box(8.4, s * 4.75, top - 0.02, 2.1, 1.9, 0.14, SNOW)
        m.railing([(9.4, s * 3.9), (9.4, s * 5.65), (7.4, s * 5.65), (7.4, s * 3.9)], top + 0.12, "solid", SNOW, 0.95)
        m.box(8.9, s * 5.3, top + 0.12, 0.35, 0.35, 1.05, STEEL)
        m.lathe(8.6, s * 5.65, [(0, top + 0.5), (0.13, top + 0.55), (0.13, top + 0.8), (0, top + 0.85)], RED if s > 0 else Finish("smooth", 0x2F9A5E), 8)
        # Boats, rafts and rails along the sun deck.
        for x in (-14.4, -8.2):
            boat(m, x, s * 4.75, top + 1.35)
        for k in range(3):
            raft(m, -3.8 + 1.5 * k, s * 4.2, top)
        m.railing([(2.6, s * 4.55), (-5.0, s * 4.55)], top, "bars", SNOW, 1.05)
        m.railing([(-17.6, s * 4.55), (-19.0, s * 4.55)], top, "bars", SNOW, 1.05)
        m.railing([(x, s * (y - 0.12)) for x, y, _ in h.path(-26.6, -21.8, 0, 3)], 2.95, "bars", SNOW, 1.05)
    m.railing([(-19.1, -4.55), (-19.1, 4.55)], top, "bars", SNOW, 1.05)
    m.railing([(-26.6, -2.9), (-26.6, -4.7)], 2.95, "bars", SNOW, 1.05)
    m.railing([(-26.6, 2.9), (-26.6, 4.7)], 2.95, "bars", SNOW, 1.05)
    funnel(m, -2.6, top, 3.9, 2.3, 4.3, ((blue, 0.62), (SNOW, 0.74), (red, 0.82), (NAVY, 1.0)))
    for s, turn in ((-1, 0), (1, 180)):
        f = Frame((-2.9, s * 1.13, 0), turn)
        disc = lambda r, n: [f.at(r * math.cos(k * math.pi / 8), top + 1.95 + r * math.sin(k * math.pi / 8), n) for k in range(16)]
        m.face(disc(0.55, 0.05), SNOW)
        m.face(disc(0.36, 0.07), red)
    # A sail over the seats at the stern, and rows of seats.
    for x in (-18.2, -13.6, -9.0):
        for s in (-1, 1):
            m.post(x, s * 2.7, top, top + 2.35, 0.08, SNOW)
    m.slab(rect(-13.6, 0, 9.8, 6.0), top + 2.35, top + 2.45, CANVAS, CANVAS, CANVAS)
    for k in range(5):
        m.box(-13.6, -2.94 + 1.47 * k, top + 2.45, 9.8, 0.08, 0.07, blue)
    for k in range(6):
        for y in (-1.75, 1.75):
            m.box(-17.4 + 1.5 * k, y, top + 0.38, 0.5, 2.2, 0.07, blue)
            m.box(-17.63 + 1.5 * k, y, top + 0.45, 0.07, 2.2, 0.45, blue)
            for q in (-0.9, 0.9):
                m.box(-17.4 + 1.5 * k, y + q, top, 0.4, 0.06, 0.38, STEEL)
    mast(m, 5.6, top + 2.6, 4.6)
    m.lathe(3.6, 1.9, [(0.3, top + 2.62), (0.3, top + 2.9), (0.75, top + 3.2), (0.75, top + 3.6), (0.4, top + 4.15), (0, top + 4.25)], SNOW, 12)
    for x, y in ((9.2, -1.6), (9.2, 1.6), (4.0, -2.4)):
        m.box(x, y, top + 2.62, 0.5, 0.5, 0.45, STEEL)
    # The deck before the house.
    for s in (-1, 1):
        winch(m, 20.8, s * 1.25, h.deck(20.8), 0.72)
        bollards(m, 18.6, s * 3.4, h.deck(18.6))
        bollards(m, -25.2, s * 3.9, 2.95)
    m.cylinder(24.0, 0, h.deck(24.0), h.deck(24.0) + 2.6, 0.07, SNOW, 6)
    m.lathe(18.4, 0, [(0.35, 3.5), (0.35, 4.1), (0.55, 4.3), (0, 4.55)], SNOW, 10)
    m.tube([(-26.4, 0, 2.95), (-26.75, 0, 6.2)], 0.05, SNOW, 6)
    m.cloth(Frame((-26.6, 0, 0), 90), 0.05, 1.7, 4.9, 6.05, red, "flag", step=0.3)
    for x, y, turn in ((-16.0, 0.0, 200), (-7.4, 1.4, 20), (0.6, -3.6, 0), (-24.4, 0.6, 270)):
        m.mark("person stand", x, y, top if x > -20 else 2.95, turn)
    m.far.append(("wall", -1, 0, 50, 9.8, -2.3, 2.95))
    m.far.append(("wall", -2.5, 0, 36, 9.2, 2.95, 8.2))
    m.far.append(("wall", 7.0, 0, 8.4, 7.6, 8.2, 10.8))
    m.far.append(("roof", -2.8, 0, 3.8, 2.2, 8.2, 12.4))


@even
@sized(62, 14)
def freighter(m):
    """A coaster that carries containers, with its house at the stern."""
    m.cladding = "plating"
    side, red = ACCENT, Finish("smooth", 0xC93A2E)
    h = Hull([(-33, 4.6, 5.7, 5.0), (-29.5, 5.8, 6.3, 4.8), (-20.5, 6.3, 6.45, 4.4), (2, 6.3, 6.45, 4.4), (10, 5.4, 6.3, 4.6), (17.4, 3.4, 5.3, 5.5), (21.9, 1.7, 3.8, 6.4), (24.7, 0.5, 1.9, 7.0), (26.1, 0.04, 0.22, 7.3)], 3.2, line=0.9, forefoot=4.5)
    h.skin(m, SHIP_RED, Finish("smooth", 0x8E3026), side, RED_DECK, 56)
    h.line_of(m, -32.4, 25.1, 0.92, 1.04, SNOW, 56)
    h.rubbing(m, -31.0, 13.0, 3.4, 0.13, DARK)
    h.bulwark(m, 14.4, 25.7, 1.05, side, SNOW, 12)
    h.anchor(m, 20.9, 4.3, 1.15)
    h.name(m, 17.6, 4.7, 0.72, 4, SNOW)
    h.name(m, -3.5, 2.05, 1.15, 5, SNOW)
    h.marks_of_depth(m, 22.5)
    h.marks_of_depth(m, -31.4)
    # The bulb under the bow just breaks the water.
    points = [(22.9, 0.95), (24.9, 0.95), (26.3, 0.7), (26.9, 0.05)]
    start = len(m.points)
    m.points.extend(Vector((x, r * math.cos(k * math.pi / 5), -1.05 + r * math.sin(k * math.pi / 5))) for x, r in points for k in range(10))
    for i in range(3):
        for k in range(10):
            j = (k + 1) % 10
            m.faces.append(([start + 10 * i + k, start + 10 * i + 10 + k, start + 10 * i + 10 + j, start + 10 * i + j][::-1], SHIP_RED, True, None, None, False))
    # The house: four decks and the bridge.
    square = Window(0.62, 0.75, cols=1, inset=0.07, bar=0.05, frame=STEEL, sill=None)
    z = 4.45
    for k in range(4):
        x0, x1, w = -29.6 + 0.45 * k, -21.0 - 0.25 * k, 5.3 - 0.25 * k
        storey(m, rect((x0 + x1) / 2, 0, x1 - x0, 2 * w), z, 2.5, SNOW, square, 1.55, 1.1, 0.55 if k else 0.3, GREEN_DECK, doors=(-28.0 + 0.45 * k,))
        if k:
            for s in (-1, 1):
                m.railing([(x1 + 0.5, s * (w + 0.45)), (x0 - 0.45, s * (w + 0.45))], z + 0.02, "bars", SNOW, 1.0)
            m.railing([(x0 - 0.45, -w - 0.45), (x0 - 0.45, w + 0.45)], z + 0.02, "bars", SNOW, 1.0)
        z += 2.63
    house = rect(-24.6, 0, 5.6, 9.0)
    m.slab(house, z, z + 1.0, SNOW)
    m.slab(offset(house, 0.35), z + 2.35, z + 2.65, SNOW, GREEN_DECK, SNOW)
    for f in edges(house):
        m.glazing(f, -f.half, f.half, z + 1.0, z + 2.35, -0.03, max(2, round(f.half * 1.5)), 1, SNOW, 0.1, 0.05, rooms=1)
    m.core(-24.6, 0, 3.6, 7.0, z, z + 0.95, 0)
    m.far.pop()
    for s in (-1, 1):
        m.box(-23.2, s * 5.4, z - 0.02, 1.9, 2.0, 0.16, SNOW)
        m.railing([(-22.3, s * 4.5), (-22.3, s * 6.35), (-24.1, s * 6.35), (-24.1, s * 4.5)], z + 0.14, "solid", SNOW, 0.95)
        m.tube([(-23.2, s * 6.2, z - 0.1), (-23.2, s * 4.7, z - 1.9)], 0.08, SNOW, 5)
        m.lathe(-22.3, s * 6.3, [(0, z + 0.5), (0.14, z + 0.55), (0.14, z + 0.85), (0, z + 0.9)], RED if s > 0 else Finish("smooth", 0x2F9A5E), 8)
        raft(m, -27.6, s * 4.2, 4.45 + 2.63 * 2, True)
        raft(m, -26.1, s * 4.2, 4.45 + 2.63 * 2, True)
        # Walkways beside the load.
        m.railing([(x, s * (y - 0.1)) for x, y, _ in h.path(-20.6, 13.7, 0, 8)], 4.45, "bars", STEEL, 1.0)
        bollards(m, -31.4, s * 4.6, h.deck(-31.4))
        bollards(m, 16.3, s * 4.4, h.deck(16.3))
        winch(m, 19.3, s * 1.6, h.deck(19.3), 1.0)
        winch(m, -31.2, s * 1.9, h.deck(-31.2), 0.75)
    mast(m, -24.4, z + 2.65, 4.8, SNOW, 3.6)
    # Funnel casing behind the house, with the stripes of the line.
    tone = Finish("smooth", 0xE3B23C)
    m.box(-30.4, 0, 4.9, 2.6, 4.0, 7.6, SNOW, GREEN_DECK)
    funnel(m, -30.3, 12.4, 2.3, 2.9, 3.6, ((tone, 0.45), (side, 0.72), (tone, 0.8), (NAVY, 1.0)), 0.06)
    # A lifeboat that falls free, on its slide.
    for s in (-1, 1):
        m.tube([(-31.6, s * 0.75 - 3.6, 8.2), (-33.4, s * 0.75 - 3.6, 5.9)], 0.09, SNOW, 6)
        m.tube([(-31.6, s * 0.75 - 3.6, 5.0), (-31.6, s * 0.75 - 3.6, 8.2)], 0.09, SNOW, 6)
    capsule = [((-31.3 - 2.0 * t), 8.75 - 2.3 * t) for t in (0.0, 0.25, 0.6, 0.85, 1.0)]
    for (a, r), (b, q) in zip(zip(capsule, (0.35, 0.8, 0.85, 0.6, 0.12)), zip(capsule[1:], (0.8, 0.85, 0.6, 0.12))):
        ring = lambda p, e: [(p[0] + 0.55 * e * math.sin(k * math.pi / 5), -3.6 + e * math.cos(k * math.pi / 5), p[1] + 0.8 * e * math.sin(k * math.pi / 5)) for k in range(10)]
        o, i = ring(a, r), ring(b, q)
        for k in range(10):
            j = (k + 1) % 10
            way = (0.55 * math.sin((k + 0.5) * math.pi / 5), math.cos((k + 0.5) * math.pi / 5), 0.8 * math.sin((k + 0.5) * math.pi / 5))
            toward(m, [o[k], o[j], i[j], i[k]], ORANGE, way)
    # Hatches, the frames that hold the load, and the load: lower toward the bow. The
    # third bay has room on top for what the crane of a harbour moves.
    last = None
    for bay in range(4):
        x = -16.7 + 7.1 * bay
        m.box(x, 0, 4.4, 6.5, 10.6, 1.0, Finish("girder", 0x6E7A80))
        for k in range(5):
            m.box(x - 2.8 + 1.4 * k, 0, 4.42, 0.12, 10.9, 0.85, STEEL)
        for s in (-1, 1):
            for y in (-5.15, -2.58, 0.0, 2.58, 5.15):
                m.box(x + s * 3.36, y, 4.4, 0.16, 0.16, 4.6, Finish("girder", 0x8C979C))
            for up in (7.75, 8.9):
                m.box(x + s * 3.36, 0, up, 0.12, 10.3, 0.12, Finish("girder", 0x8C979C))
        for row in range(4):
            count = (3, 3, 1, 3)[bay] - (row in (0, 3) and bay in (1, 3))
            for up in range(count):
                tone_ = m.random.choice([c for c in CONTAINERS if c != last])
                last = tone_
                container(m, x, -3.81 + 2.54 * row, 5.42 + 2.61 * up, tone_, doors=up == count - 1 or bay in (0, 3))
    # A small crane before the load, with its jib at rest.
    m.cylinder(9.6, -4.7, 4.5, 8.6, 0.42, tone, 12)
    m.box(9.6, -4.7, 8.6, 1.3, 1.2, 1.3, tone)
    m.tube([(9.6, -4.5, 9.6), (9.8, 3.4, 11.2)], 0.17, tone, 6)
    m.tube([(9.6, -4.5, 10.4), (9.8, 3.2, 11.3)], 0.035, DARK, 4)
    m.tube([(9.8, 3.4, 11.2), (9.8, 3.4, 7.4)], 0.03, DARK, 4)
    m.box(9.8, 3.4, 7.0, 0.4, 0.3, 0.45, SAFETY)
    # The forecastle.
    m.box(13.1, 0, 4.6, 1.4, 5.0, 1.3, SNOW, GREEN_DECK)
    m.tube([(16.5, 0, h.deck(16.5)), (16.5, 0, 13.2)], 0.17, SNOW, 8)
    m.box(16.5, 0, 11.6, 0.14, 2.0, 0.12, SNOW)
    m.box(16.7, 0, 12.5, 0.4, 0.4, 0.35, DARK)
    m.lathe(13.3, 1.6, [(0.3, 5.9), (0.3, 6.5), (0.5, 6.7), (0, 6.95)], SNOW, 10)
    m.tube([(-32.6, 0, 5.0), (-32.95, 0, 8.4)], 0.05, SNOW, 6)
    m.cloth(Frame((-32.8, 0, 0), 90), 0.05, 1.8, 7.0, 8.2, red, "flag", step=0.3)
    m.mark("person stand", 17.9, 2.6, h.deck(17.9), 90)
    m.mark("person stand", 11.2, 1.0, 4.6, 200)
    m.far.append(("wall", -4.5, 0, 54, 12, -3.2, 4.5))
    m.far.append(("wall", -25.3, 0, 8.6, 10.2, 4.5, z + 2.6))
    m.far.append(("roof", -6.0, 0, 28, 10.2, 4.5, 11.8))


@even
@sized(14, 5)
def harbour_boat(m):
    """A fishing boat with lamps over its deck, a drum for the net and tyres
    along its side."""
    m.cladding = "plating"
    blue, red = ACCENT, Finish("smooth", 0xC93A2E)
    h = Hull([(-6.3, 1.35, 1.75, 1.35), (-4.5, 1.75, 2.0, 1.2), (0, 1.9, 2.1, 1.15), (3.2, 1.45, 1.95, 1.5), (5.2, 0.6, 1.25, 2.05), (6.3, 0.05, 0.2, 2.6)], 0.8, line=0.25, forefoot=2.5)
    h.skin(m, SHIP_RED, SNOW, blue, TEAK, 22, strake=SNOW)
    h.bulwark(m, -6.2, 6.1, 0.5, SNOW, red, 14)
    h.rubbing(m, -6.0, 4.8, 0.95, 0.07, WALNUT, 12)
    h.name(m, 3.6, 1.05, 0.34, 4, SNOW)
    # The wheelhouse, a little behind the middle.
    house = rect(-1.9, 0, 3.0, 2.5)
    m.slab(house, 1.15, 2.15, SNOW)
    m.slab(house, 2.95, 3.25, SNOW)
    m.slab(offset(house, 0.28), 3.25, 3.36, blue, blue, SNOW)
    for f in edges(house):
        m.glazing(f, -f.half, f.half, 2.15, 2.95, -0.04, max(2, round(f.half * 1.6)), 1, SNOW, 0.09, 0.05, rooms=1)
    m.core(-1.9, 0, 2.2, 1.7, 1.15, 2.1, 0)
    m.far.pop()
    f = Frame((-3.4, 0, 0), 270)
    m.bar(f, -0.36, 0.36, 1.2, 2.9, 0, 0.04, blue)
    m.lathe(-1.0, 0.7, [(0.09, 3.36), (0.09, 3.75), (0.14, 3.8), (0, 3.86)], SNOW, 8)
    m.cylinder(-2.8, -0.8, 3.36, 4.3, 0.09, STEEL, 8, top=BLACK)
    m.box(-1.6, 0, 3.36, 0.16, 1.1, 0.14, SNOW)
    raft(m, -2.4, 0.5, 3.36)
    # Two masts, a boom, and the lamps that call the squid.
    m.tube([(-0.6, 0, 3.3), (-0.6, 0, 6.6)], 0.07, SNOW, 6)
    m.tube([(3.7, 0, 1.6), (3.7, 0, 5.0)], 0.07, SNOW, 6)
    m.tube([(-5.2, 0, 1.2), (-5.2, 0, 4.4)], 0.06, SNOW, 6)
    m.tube([(-0.6, 0, 6.4), (3.7, 0, 4.9), (6.1, 0, 3.0)], 0.02, DARK, 4)
    m.tube([(-0.6, 0, 6.4), (-5.2, 0, 4.3)], 0.02, DARK, 4)
    m.tube([(-0.6, 0, 4.0), (2.9, 0, 5.6)], 0.05, SAFETY, 6)
    m.tube([(2.9, 0, 5.6), (2.9, 0, 3.2)], 0.018, DARK, 4)
    for s in (-1, 1):
        m.tube([(-0.6, s * 1.0, 4.35), (3.7, s * 1.0, 4.15)], 0.03, SNOW, 4)
        for x in (-0.6, 3.7):
            m.tube([(x, 0, 4.3), (x, s * 1.0, 4.25)], 0.03, SNOW, 4)
        for k in range(7):
            m.lathe(-0.3 + 0.62 * k, s * 1.0, [(0, 3.86), (0.12, 3.96), (0.13, 4.06), (0.04, 4.18)], Finish("smooth", 0xF6E7B0), 8)
        for x in (-4.6, -1.4, 1.8):
            y = h.half(x, 0.7) + 0.08
            ring = [(x + 0.27 * math.cos(k * math.pi / 5), s * y, 0.72 + 0.27 * math.sin(k * math.pi / 5)) for k in range(11)]
            m.tube(ring, 0.09, RUBBER, 5)
            m.tube([(x, s * y, 0.99), (x, s * (y - 0.06), 1.6)], 0.015, OAK, 4)
    # The net on its drum, floats, crates and a coil of rope.
    m.tube([(-4.7, -0.8, 1.75), (-4.7, 0.8, 1.75)], 0.4, Finish("cast", 0x3E8F7E), 10)
    for s in (-1, 1):
        m.tube([(-4.7, s * 0.86, 1.75), (-4.7, s * 0.93, 1.75)], 0.52, STEEL, 12)
        m.box(-4.7, s * 0.98, 1.2, 0.3, 0.1, 0.6, STEEL)
    for k, (x, y) in enumerate(((1.0, -1.1), (1.3, -0.75), (0.7, -0.7), (1.0, -0.9))):
        m.blob(x, y, 1.38 + 0.24 * (k == 3), 0.18, ORANGE, 1, 1)
    for x, y, z, tone in ((1.2, 0.75, 1.17, blue), (1.2, 0.75, 1.48, red), (2.1, 0.7, 1.22, SNOW), (0.35, 0.8, 1.16, SNOW)):
        m.box(x, y, z, 0.72, 0.5, 0.3, tone)
    m.lathe(4.3, 0, [(0.36, 1.75), (0.36, 1.92), (0.2, 1.95), (0.2, 1.78)], Finish("cast", 0xC9B587), 12)
    m.cloth(Frame((-6.1, 0, 0), 0), 0.05, 0.9, 2.6, 3.2, red, "flag", step=0.3)
    m.tube([(-6.1, 0, 1.4), (-6.1, 0, 3.25)], 0.035, OAK, 5)
    m.mark("person stand", 2.6, -0.3, 1.32, 90)
    m.far.append(("wall", -0.4, 0, 11.4, 3.6, -0.8, 1.5))
    m.far.append(("roof", -1.9, 0, 3.0, 2.5, 1.5, 3.4))


DESIGNS = [ferry, freighter, harbour_boat]
