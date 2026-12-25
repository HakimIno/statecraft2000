"""What ships are made of: a hull of welded plates, decks, windows with rubber round
them, rails of pipe, boats, masts and the gear that holds a ship to its quay.

A ship floats at zero, its bow looks along X and its left side to the back."""
from mathutils import noise

from details import *
from harbour import RUBBER, SAFETY, toward
from weather import HEMP, OLD_IRON, TARRED, chain, coil, smooth, tone, tyre

# Paint that is renewed every few years, and has been at sea since.
WHITE_PLATE = Finish("plating", 0xE2E0D8)
PALE_PLATE = Finish("plating", 0xCFCFC8)
LINER = Finish("plating.accent")
BOTTOM = Finish("plating", 0x86382D)
BOOT = Finish("plating", 0x2B2F33)
DECK_GREEN = Finish("plating", 0x5C7268)
DECK_RED = Finish("plating", 0x83493C)
DECK_GREY = Finish("plating", 0x7D8583)
# The same on slim parts.
WHITE_IRON = Finish("rusted", 0xDFDDD5)
GREY_IRON = Finish("rusted", 0x8C9492)
GREEN_IRON = Finish("rusted", 0x4F6A5E)
DARK_IRON = Finish("rusted", 0x3B4145)
YELLOW_IRON = Finish("rusted", 0xC9982F)
RESCUE = Finish("rusted", 0xCB6231)
CANISTER = Finish("limewash", 0xE4E2DA)
ALUMINIUM = Finish("metal", 0xA9AFB0)
LENS = Finish("smooth", 0xF4EFDC)
PORT_LIGHT, STAR_LIGHT = Finish("smooth", 0xA8322B), Finish("smooth", 0x2E8A5A)
SEAT = Finish("driftwood", 0xA58A62)


class Hull:
    """A hull through `[(x, half width at the water, half width and height of the
    deck), ...]` from the stern to the bow, drawn as one smooth skin."""

    # Heights below the water in parts of the draught, and how wide it is there.
    BELOW = ((-1.0, 0.0), (-0.98, 0.60), (-0.86, 0.86), (-0.60, 0.965), (-0.3, 0.99))

    def __init__(self, stations, draught, flare=1.6, forefoot=3.0, rake=1.2, tuck=0.55):
        """The stem leans forward by `rake` metres at the deck. `tuck` is how much of
        the draught is gone at the stern."""
        self.stations, self.draught, self.flare, self.rake, self.tuck = stations, draught, flare, rake, tuck
        self.x0, self.x1 = stations[0][0], stations[-1][0]
        self.forefoot = forefoot
        # Where water ran down the side: x, side, from and to, how wide and dark.
        self.runs = []
        # What `skin` is drawn with.
        self.plates = None

    def at(self, x):
        """Half width at the water, and that and the height of the deck."""
        s = self.stations
        i = next((k for k in range(len(s) - 2) if x < s[k + 1][0]), len(s) - 2)
        a, b = s[i], s[i + 1]
        t, wide, out = min(1, max(0, (x - a[0]) / (b[0] - a[0]))), b[0] - a[0], []

        def slope(k, c):
            if k == 0:
                return 0.0
            p, q = s[k - 1], s[min(k + 1, len(s) - 1)]
            return (q[c] - p[c]) / (q[0] - p[0])

        for c in (1, 2, 3):
            h = (2 * t**3 - 3 * t * t + 1, t**3 - 2 * t * t + t, 3 * t * t - 2 * t**3, t**3 - t * t)
            out.append(max(0.03, h[0] * a[c] + h[1] * wide * slope(i, c) + h[2] * b[c] + h[3] * wide * slope(i + 1, c)))
        return out

    def half(self, x, z):
        water, wide, high = self.at(x)
        if z <= 0:
            return water
        return water + (wide - water) * min(1, z / high) ** self.flare

    def deck(self, x):
        return self.at(x)[2]

    def lean(self, x, z):
        """Where a point of the side really lies along the ship."""
        near = max(0.0, (x - self.x1 + 11) / 11) ** 2
        return x + self.rake * near * max(0.0, z) / self.deck(x)

    def frame(self, x, side, z=None):
        """A plane against the side at `x`. Its `u` runs to the right of who looks at it,
        and `v` counts from the water. It touches the side at `z`."""
        z = self.deck(x) * 0.6 if z is None else z
        slope = (self.half(x + 0.4, z) - self.half(x - 0.4, z)) / 0.8
        turn = math.degrees(math.atan(slope))
        return Frame((self.lean(x, z), side * self.half(x, z), 0), -turn if side < 0 else 180 + turn)

    def rise(self, x, z):
        """How far the side leans out for each metre up."""
        return (self.half(x, z + 0.15) - self.half(x, z - 0.15)) / 0.3

    def panel(self, x, side, z):
        """As `frame`, for what is larger: it leans out as the side does at `z`."""
        ahead = (self.lean(x, z + 0.15) - self.lean(x, z - 0.15)) / 0.3
        return Slope(self.frame(x, side, z), 1.0, z, (ahead, side * self.rise(x, z), 0))

    def skin(self, m, bands, deck, count=80, camber=0.10):
        """`bands` are pairs of a height up to which a finish goes. The last one goes up
        to the deck. It has a row of corners wherever something ran down the side, so all
        `runs` must be known."""
        fixed, kinds = [], []
        low = 0.0
        for top, finish in bands[:-1]:
            parts = max(1, round((top - low) / (0.3 if top < 1.3 else 0.6)))
            fixed += [low + (top - low) * (k + 1) / parts for k in range(parts)]
            kinds += [finish] * parts
            low = top
        last, scale = 6, METRES["plating"]
        kinds = [bands[0][1]] * len(self.BELOW) + kinds + [bands[-1][1]] * last
        xs = [self.x0 + (self.x1 - self.x0) * (t + 0.10 * math.sin(math.pi * t) * t) for t in (i / count for i in range(count + 1))]
        extra = {round(run[0] + run[4] * e, 3) for run in self.runs for e in (-1, -0.45, 0, 0.45, 1)}
        extra = [x for x in sorted(extra) if self.x0 + 0.05 < x < self.x1 - 0.4]
        xs = sorted([x for x in xs if all(abs(x - e) > 0.09 for e in extra)] + [a for a, b in zip(extra, extra[1:] + [1e9]) if b - a > 0.03])
        rows = []
        for x in xs:
            water, _, high = self.at(x)
            up = max(0.0, (x - (self.x1 - self.forefoot)) / self.forefoot) ** 2 * 0.75
            aft = max(0.0, (self.x0 + 6 - x) / 6) ** 1.5 * self.tuck
            deep = self.draught * (1 - max(up, aft))
            row = [(water * w, deep * d) for d, w in self.BELOW] + [(water, 0.0)]
            row += [(self.half(x, z), z) for z in fixed]
            row += [(self.half(x, z), z) for z in (low + (high - low) * (k + 1) / last for k in range(last))]
            rows.append([(self.lean(x, z), y, z) for y, z in row])
        levels = len(rows[0])
        # How far along the plates each corner lies. Around the stem they turn away from x.
        far = [[p[0] for p in row] for row in rows]
        turns = [self.stem(a, b) for a, b in zip(rows[-2], rows[-1])]
        for row in zip(*turns):
            far.append([f + math.dist(a[:2], b[:2]) for f, a, b in zip(far[-1], rows[-1], row)])
            rows.append(list(row))
        count = len(rows) - 1
        for s in (-1, 1):
            points = [(x, s * y, z) for row in rows for x, y, z in row]
            faces, finishes, uv = [], [], []
            for i in range(count):
                for k in range(levels - 1):
                    quad = [(i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)]
                    quad = quad if s < 0 else quad[::-1]
                    faces.append([a * levels + b for a, b in quad])
                    finishes.append(kinds[k])
                    uv.append([(far[a][b] / scale + 0.37 * s, rows[a][b][2] / scale) for a, b in quad])
            start = len(m.points)
            m.points.extend(Vector(p) for p in points)
            m.faces += [([start + v for v in f], kind, True, at, None, False) for f, kind, at in zip(faces, finishes, uv)]
        row = rows[0]
        for k in range(1, levels - 1):
            quad = [(p[0], q * p[1], p[2]) for p, q in ((row[k], -1), (row[k], 1), (row[k + 1], 1), (row[k + 1], -1))]
            toward(m, quad, kinds[k], (-1, 0, 0))
        # The deck sheds water to its sides.
        across = 6
        points, faces = [], []
        for row in rows:
            x, y, z = row[-1]
            points += [(x, y * (2 * j / across - 1), z + camber * (1 - (2 * j / across - 1) ** 2)) for j in range(across + 1)]
        for i in range(count):
            for j in range(across):
                a = i * (across + 1) + j
                faces.append((a, a + across + 1, a + across + 2, a + 1))
        m.mesh(points, faces, deck, True, [[(points[k][0] / scale, points[k][1] / scale) for k in f] for f in faces])

    def stem(self, a, b, steps=4):
        """From `b`, the last corner of a side, round to the middle of the ship. It leaves
        the side the way that it runs from `a` to `b`, so the bow has no edge there."""
        turn = min(math.radians(88), max(math.radians(25), math.atan2(b[0] - a[0], max(1e-6, a[1] - b[1]))))
        r = b[1] / math.sin(turn)
        angles = [turn * (1 - (k + 1) / steps) for k in range(steps)]
        return [(b[0] + r * (math.cos(t) - math.cos(turn)), r * math.sin(t), b[2]) for t in angles]

    def path(self, x0, x1, inset=0.0, count=12):
        """Points along the edge of the deck: x, half width and height."""
        xs = [x0 + (x1 - x0) * k / count for k in range(count + 1)]
        return [(self.lean(x, self.deck(x)), max(0.05, self.at(x)[1] - inset), self.deck(x)) for x in xs]

    def bulwark(self, m, x0, high, finish, cap, count=12, open_=()):
        """A steel wall around a deck from `x0` to the stem and round it, with a rail on
        it, stays inside, and ports at its foot (`open_`) through which a sea runs off again."""
        scale, stem = METRES["plating"], 4
        # The side bends most near the bow, so more plates stand there. Every second joint has
        # a stay. The foot stands a little out, or the edge of the deck shows between two joints.
        count *= 2
        xs = [x0 + (self.x1 - x0) * (1 - (1 - k / count) ** 1.35) for k in range(count + 1)]

        def edge(inset, up):
            """Half of the wall at one height, from aft to the middle of the bow."""
            points = []
            for x in xs:
                _, wide, z = self.at(x)
                out, ahead = 0.85 * min(0.5, self.rise(x, z - 0.15)), self.lean(x, z) - self.lean(x, z - 1)
                points.append((self.lean(x, z) + ahead * up, max(0.05, wide - inset) + out * up, z + up))
            return points + self.stem(points[-2], points[-1], stem)

        foot, top, back, inner = edge(-0.015, 0.0), edge(0.0, high), edge(0.06, 0.0), edge(0.06, high)
        far = [foot[0][0]]
        for p, q in zip(foot, foot[1:]):
            far.append(far[-1] + (q[0] - p[0] if len(far) <= count else math.dist(p, q)))
        over = lambda p, s: (p[0], s * p[1], p[2])
        rail = [(p[0], p[1] - 0.03, p[2]) for p in top[:-1]] + [(top[-1][0] - 0.03, 0.0, top[-1][2])]
        m.tube([over(p, -1) for p in rail[:-1]] + [over(p, 1) for p in rail[::-1]], 0.065, cap, 6)
        # A plate across the corner of the bow holds both sides together.
        for z, way in ((0.93, 1), (0.89, -1)):
            tie = [over(p, s) for s, part in ((-1, inner[-stem - 2:]), (1, inner[-stem - 2:-1][::-1])) for p in part]
            toward(m, [(x - 0.01, y, h - high * (1 - z)) for x, y, h in tie], finish, (0, 0, way))
        for s in (-1, 1):
            start = len(m.points)
            m.points.extend(Vector(over(p, s)) for pair in zip(foot, top) for p in pair)
            for i in range(len(foot) - 1):
                quad, at = [2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1], [(far[i], foot[i]), (far[i + 1], foot[i + 1]), (far[i + 1], top[i + 1]), (far[i], top[i])]
                uv = [(f / scale + 0.37 * s, p[2] / scale) for f, p in at]
                m.faces.append(([start + k for k in (quad if s < 0 else quad[::-1])], finish, True, uv if s < 0 else uv[::-1], None, False))
                toward(m, [over(p, s) for p in (back[i], back[i + 1], inner[i + 1], inner[i])], finish, (-0.5 if i >= count else 0, -s, 0))
            for p, q in list(zip(back, inner))[2:count:2]:
                if p[1] < 0.6:
                    continue
                at = lambda t: tuple(a + (b - a) * t for a, b in zip(p, q))
                high_ = at(0.9)
                stay = [p, (p[0], p[1] - 0.34, p[2]), (high_[0], high_[1] - 0.06, high_[2]), high_]
                toward(m, [over(c, s) for c in stay], finish, (1, 0, 0))
                toward(m, [(c[0] - 0.02, s * c[1], c[2]) for c in stay], finish, (-1, 0, 0))
            for x in open_:
                z = self.deck(x)
                f = Slope(self.frame(x, s, z), 1.0, z, (0, s * 0.85 * min(0.5, self.rise(x, z - 0.15)), 0))
                m.bar(f, -0.42, 0.42, self.deck(x) + 0.05, self.deck(x) + 0.34, 0.0, 0.035, INSIDE, ends=False, under=False)
                m.bar(f, -0.42, 0.42, self.deck(x) + 0.17, self.deck(x) + 0.21, 0.035, 0.05, finish, ends=False, under=False)
                self.runs.append((self.lean(x, self.deck(x)), s, self.deck(x) + 0.05, 1.5, 0.30, 0.4))

    def bar_along(self, m, x0, x1, z, r=0.1, finish=RUBBER, count=24, steps=6):
        """A bar along the side that takes the knocks of the quay."""
        xs = [x0 + (x1 - x0) * k / count for k in range(count + 1)]
        for s in (-1, 1):
            ends = lambda x: -1.6 * r if x in (xs[0], xs[-1]) else 0.35 * r
            m.tube([(self.lean(x, z), s * (self.half(x, z) + ends(x)), z) for x in xs], r, finish, steps)

    def depths(self, m, x, top=1.9):
        """Numbers at the bow, the stern and the middle that tell how deep she lies."""
        for s in (-1, 1):
            for k in range(int((top - 0.35) / 0.2)):
                z = 0.35 + 0.2 * k
                f = self.frame(x, s, z + 0.05)
                m.bar(f, -0.09, 0.09 if k % 2 else -0.01, z, z + 0.1, 0.004, 0.014, WHITE_IRON, ends=False, under=False)

    def load_line(self, m, x, z=0.75):
        """The ring with a line through it that no water may cover."""
        for s in (-1, 1):
            f = self.frame(x, s, z)
            around = [f.at(0.24 * math.cos(math.tau * k / 16), z + 0.24 * math.sin(math.tau * k / 16), 0.0) for k in range(17)]
            m.tube(around, 0.022, WHITE_IRON, 4)
            m.bar(f, -0.4, 0.4, z - 0.025, z + 0.025, 0.004, 0.03, WHITE_IRON, ends=False, under=False)
            for k in range(4):
                m.bar(f, 0.75, 1.0, z - 0.3 + 0.18 * k, z - 0.26 + 0.18 * k, 0.004, 0.02, WHITE_IRON, ends=False, under=False)

    def name(self, m, x, z, size, count, ink):
        for s in (-1, 1):
            for k in range(count):
                at = x + (k - (count - 1) / 2) * size * 1.3
                glyph(m, self.panel(at, s, z + size / 2), 0, z, size, ink, 0.03)

    def anchor(self, m, x, z, size=1.0):
        """In its pocket, with the pipe that its chain runs through."""
        for s in (-1, 1):
            f = self.frame(x, s, z)
            ring_ = lambda r, d: [f.at(r * math.cos(k * math.tau / 16), z + 1.12 * r * math.sin(k * math.tau / 16), d) for k in range(16)]
            m.face(ring_(0.62 * size, 0.015), INSIDE)
            m.tube(ring_(0.64 * size, 0.03) + [ring_(0.64 * size, 0.03)[0]], 0.07 * size, DARK_IRON, 6)
            m.tube([f.at(0, z + 0.42 * size, 0.02), f.at(0, z - 0.72 * size, 0.18)], 0.085 * size, DARK_IRON, 6)
            m.tube([f.at(-0.5 * size, z - 0.70 * size, 0.18), f.at(0.5 * size, z - 0.70 * size, 0.18)], 0.12 * size, DARK_IRON, 6)
            for q in (-1, 1):
                a, b = f.at(q * 0.40 * size, z - 0.72 * size, 0.2), f.at(q * 0.46 * size, z + 0.10 * size, 0.24)
                side = f.u * 0.13 * size
                for d, way in ((0.05, f.n), (-0.05, -f.n)):
                    toward(m, [a - side + f.n * d, a + side + f.n * d, b + f.n * d], DARK_IRON, way)
            self.runs.append((self.lean(x, z), s, z - 0.6 * size, 1.9, 0.5, 0.75))

    def bulb(self, m, x, long=3.2, r=1.0, z=-1.2, finish=BOTTOM):
        """What makes the bow wave smaller. Its back shows in calm water."""
        turned(m, (x - long * 0.5, 0, z), (x + long * 0.5, 0, z + 0.25), ((0, r), (0.35, r), (0.62, 0.92 * r), (0.82, 0.68 * r), (0.95, 0.34 * r), (1.0, 0.02)), finish, 14)

    def aged(self, m):
        """Draw the skin, now that all `runs` are known, and say what the sea has done: a dark line where the water stands, pale salt,
        runs below each opening."""
        self.skin(m, *self.plates)
        runs = {}
        for run in self.runs:
            for k in range(math.floor(run[0] - run[4]), math.ceil(run[0] + run[4]) + 1):
                runs.setdefault((k, run[1]), []).append(run)

        def stain(p, material, colour):
            if not material.startswith("plating"):
                return colour
            broad = noise.noise(p * 0.22) + 0.5 * noise.noise(p * 0.9)
            c = Vector(colour) * (1 + 0.055 * broad)
            s = 1 if p.y > 0 else -1
            if p.z < 1.6 and (abs(p.y) > 0.02 or p.x > self.x1 - 1):
                wet = smooth(0.75, 0.10, p.z + 0.35 * noise.noise(Vector((p.x * 0.6, s, 0))))
                salt = smooth(1.6, 0.9, p.z) * (1 - wet) * smooth(-0.1, 0.5, noise.noise(Vector((p.x * 0.9, s * 7, p.z * 0.4))))
                c = times(c, (0.40, 0.42, 0.30), 0.85 * wet)
                c = c.lerp(Vector((0.52, 0.52, 0.49)), 0.16 * salt)
            for x, _, top, long, wide, dark in runs.get((round(p.x), s), ()):
                if top - long - 0.02 < p.z < top + 0.02:
                    t = (top - p.z) / long
                    q = (p.x - x) / wide
                    c = times(c, (0.42, 0.28, 0.17), dark * max(0, 1 - q * q) * max(0, 1 - t) ** 1.1)
            return tuple(c)

        m.stain = stain


def times(c, by, share):
    return Vector(a * (1 + (b - 1) * share) for a, b in zip(c, by))


class Slope(Frame):
    """A plane that leans by `rise` metres for each metre up, out of the frame or some
    other `way`. It meets the frame at the height `zero`."""

    def __init__(self, f, rise, zero=0.0, way=None):
        super().__init__(f.origin, f.degrees, f.half)
        self.zero = zero
        self.way = (self.n if way is None else Vector(way)) * rise

    def at(self, u, v, n=0.0):
        return super().at(u, v, n) + self.way * (v - self.zero)

    def moved(self, u=0.0, v=0.0, n=0.0, half=None):
        out = Slope(self, 0.0, self.zero, self.way)
        out.way, out.origin = self.way, self.origin + self.u * u + self.n * n
        return out


class Quad(Frame):
    """A plane through two level edges, of which the upper one may lie farther out."""

    def __init__(self, a, b, c, d):
        """From the lower left corner on, counter-clockwise as seen from outside."""
        a, b, c, d = (Vector(p) for p in (a, b, c, d))
        self.corners, self.high = (a, b, c, d), d.z - a.z
        way = b - a
        super().__init__((a + b) / 2, math.degrees(math.atan2(way.y, way.x)), way.length / 2)

    def at(self, u, v, n=0.0):
        a, b, c, d = self.corners
        t = v / self.high
        left, right = a.lerp(d, t), b.lerp(c, t)
        return left.lerp(right, 0.5 + 0.5 * u / self.half) + self.n * n


# Solids


def turned(m, a, b, profile, finish, steps=12):
    """A solid turned about the way from one point to another. `profile` has parts of
    that way and radii."""
    a, b = Vector(a), Vector(b)
    axis = (b - a).normalized()
    u = axis.cross(UP if abs(axis.z) < 0.9 else Vector((1, 0, 0))).normalized()
    v = axis.cross(u)
    points = [a.lerp(b, t) + (u * math.cos(w) + v * math.sin(w)) * r for t, r in profile for w in (math.tau * k / steps for k in range(steps))]
    faces = [(i * steps + k, i * steps + (k + 1) % steps, (i + 1) * steps + (k + 1) % steps, (i + 1) * steps + k) for i in range(len(profile) - 1) for k in range(steps)]
    faces += [tuple(range(steps))[::-1], tuple((len(profile) - 1) * steps + k for k in range(steps))]
    m.mesh(points, faces, small(finish), True)


def soft_rect(u, v, w, h, r, steps=2):
    """A rectangle with round corners on a wall, from its middle and its lowest point."""
    out = []
    for i, (a, b) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        x, y = u + a * (w / 2 - r), v + h / 2 + b * (h / 2 - r)
        out += [(x + r * math.cos(t), y + r * math.sin(t)) for t in (math.pi / 2 * (i + k / steps) for k in range(steps + 1))]
    return out


def rim(m, f, shape, wide, out, finish, low=0.0):
    """A soft bead round an opening."""
    count = len(shape)
    cu, cv = (sum(p[a] for p in shape) / count for a in (0, 1))
    grown = []
    for (a, b), (c, d), (e, g) in zip(shape[-1:] + shape[:-1], shape, shape[1:] + shape[:1]):
        way = Vector((e - a, g - b)).normalized()
        grown.append((c + way.y * wide, d - way.x * wide))
    rings = [[f.at(u, v, low) for u, v in grown], [f.at(u, v, out) for u, v in grown], [f.at(u, v, out) for u, v in shape], [f.at(u, v, low) for u, v in shape]]
    faces = [(i * count + k, i * count + (k + 1) % count, (i + 1) * count + (k + 1) % count, (i + 1) * count + k) for i in range(3) for k in range(count)]
    m.mesh([p for ring_ in rings for p in ring_], faces, finish, True)


def light(m, f, u, v, w=0.9, h=0.75, r=0.14, finish=RUBBER, out=0.035):
    """A window of a ship: glass in rubber, with round corners."""
    shape = soft_rect(u, v, w, h, r)
    m.pane(f, shape, 0.012)
    rim(m, f, shape, 0.055, out, finish)


def scuttle(m, f, u, v, r=0.17, finish=GREY_IRON):
    """A round window, with the lip over it that keeps drips off."""
    shape = [(u + r * math.cos(math.tau * k / 12), v + r * math.sin(math.tau * k / 12)) for k in range(12)]
    m.pane(f, shape, 0.012)
    rim(m, f, shape, 0.05, 0.05, finish)
    m.tube([f.at(u + (r + 0.09) * math.cos(t), v + (r + 0.09) * math.sin(t), 0.03) for t in (math.pi * (0.15 + 0.7 * k / 5) for k in range(6))], 0.016, finish, 4)


def hatchway(m, f, u, v, finish=WHITE_IRON, w=0.72, h=1.8, glass=True):
    """A steel door with round corners over a high sill, its wheel and its window."""
    shape = soft_rect(u, v + 0.18, w, h, 0.16)
    m.face([f.at(a, b, 0.045) for a, b in shape], finish)
    rim(m, f, shape, 0.06, 0.06, GREY_IRON)
    if glass:
        scuttle(m, f.moved(n=0.045), u, v + 1.55, 0.13)
    m.tube([f.at(u + w * 0.3, v + 0.95, 0.09), f.at(u + w * 0.3, v + 1.2, 0.09)], 0.018, DARK_IRON, 4)
    for z in (0.5, 1.6):
        m.bar(f, u - w / 2 - 0.05, u - w / 2 + 0.06, v + z, v + z + 0.09, 0.03, 0.09, GREY_IRON)


def rails(m, path, high=1.05, finish=WHITE_IRON, lines=3, gap=1.5, top=None):
    """Pipes between posts, along a path of points on a deck."""
    path = [Vector(p) for p in path]
    for k in range(lines):
        up = UP * (high * (k + 1) / lines)
        last = k == lines - 1
        m.tube([p + up for p in path], 0.027 if last else 0.014, (top or finish) if last else finish, 5 if last else 3)
    for i, (a, b) in enumerate(zip(path, path[1:])):
        count = max(1, round((b - a).length / gap))
        for k in range(0 if i == 0 else 1, count + 1):
            p = a.lerp(b, k / count)
            m.tube([p, p + UP * high], 0.022, finish, 4)


def ladder(m, f, u, v0, v1, n=0.16, finish=WHITE_IRON, cage=False):
    """Rungs up a wall."""
    for s in (-0.2, 0.2):
        m.tube([f.at(u + s, v0, n), f.at(u + s, v1 + 0.9, n)], 0.02, finish, 4)
    for k in range(int((v1 - v0) / 0.3) + 1):
        m.tube([f.at(u - 0.2, v0 + 0.15 + 0.3 * k, n), f.at(u + 0.2, v0 + 0.15 + 0.3 * k, n)], 0.013, finish, 3)
    if cage:
        for k in range(int((v1 - v0 - 2.0) / 0.8) + 1):
            z = v0 + 2.2 + 0.8 * k
            m.tube([f.at(u + 0.34 * math.cos(t), z, n + 0.36 * math.sin(t) + 0.05) for t in (math.pi * j / 6 for j in range(7))], 0.012, finish, 3)


def stairs(m, a, b, wide=0.8, finish=GREY_IRON, rail=WHITE_IRON):
    """Steep steps from one deck to the next, between two hand rails."""
    a, b = Vector(a), Vector(b)
    way = Vector((b.x - a.x, b.y - a.y, 0))
    side = Vector((way.y, -way.x, 0)).normalized() * (wide / 2)
    count = max(3, round((b.z - a.z) / 0.23))
    ahead = way.normalized() * 0.13
    for k in range(count):
        p = a.lerp(b, (k + 0.6) / count)
        for z, up in ((0.0, UP), (-0.03, -UP)):
            toward(m, [p - side - ahead + UP * z, p + side - ahead + UP * z, p + side + ahead + UP * z, p - side + ahead + UP * z], finish, up)
        toward(m, [p - side - ahead, p + side - ahead, p + side - ahead - UP * 0.05, p - side - ahead - UP * 0.05], finish, -ahead)
    for s in (-1, 1):
        lift = UP * 0.12
        for d, w in ((side * s * 1.02, s), (side * s * 0.96, -s)):
            toward(m, [a + d - lift, b + d - lift, b + d + lift, a + d + lift], finish, side * w)
        toward(m, [a + side * s * 1.02 + lift, b + side * s * 1.02 + lift, b + side * s * 0.96 + lift, a + side * s * 0.96 + lift], finish, UP)
        m.tube([a + side * s + UP * 0.1, a + side * s + UP * 0.95, b + side * s + UP * 0.95, b + side * s + UP * 0.1], 0.02, rail, 4)
        m.tube([a + side * s + UP * 0.52, b + side * s + UP * 0.52], 0.012, rail, 3)


# Gear


def bitts(m, x, y, z, turn=0.0, size=1.0, rope=False):
    """Two posts on one plate, and the rope that was left on them."""
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    at = lambda a, b: (x + (a * c - b * s) * size, y + (a * s + b * c) * size)
    m.slab([at(*p) for p in ((-0.62, -0.2), (0.62, -0.2), (0.62, 0.2), (-0.62, 0.2))], z, z + 0.06, DARK_IRON, DARK_IRON)
    posts = [at(-0.32, 0), at(0.32, 0)]
    for px, py in posts:
        m.lathe(px, py, [(0.13 * size, z + 0.06), (0.12 * size, z + 0.5 * size), (0.165 * size, z + 0.53 * size), (0.165 * size, z + 0.58 * size), (0, z + 0.60 * size)], DARK_IRON, 10)
    if rope:
        path = []
        for k in range(4 * 12 + 1):
            t = math.tau * k / 12
            # An eight around both.
            u, v = 0.50 * math.sin(t / 2 + 0.01), 0.17 * math.sin(t)
            path.append((*at(u, v), z + 0.14 + 0.05 * k / 12))
        m.tube(path, 0.03, HEMP, 4)


def fairlead(m, x, y, z, turn=0.0, wide=0.6):
    """Two rollers in a frame on the edge of a deck, for a rope that goes ashore."""
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    at = lambda a, b: (x + a * c - b * s, y + a * s + b * c)
    m.slab([at(*p) for p in ((-wide / 2, -0.12), (wide / 2, -0.12), (wide / 2, 0.12), (-wide / 2, 0.12))], z, z + 0.08, DARK_IRON, DARK_IRON)
    for a in (-0.3, 0.3):
        m.lathe(*at(a * wide, 0), [(0.09, z + 0.08), (0.06, z + 0.16), (0.06, z + 0.26), (0.10, z + 0.34), (0, z + 0.36)], GREY_IRON, 8)


def windlass(m, x, y, z, size=1.0, tone_=GREEN_IRON, chained=None):
    """The winch that lifts an anchor: a wheel for the chain, a drum for a rope, and a
    motor with its gears. `chained` is where the chain goes down to the anchor."""
    a = size
    shaft, front = z + 0.62 * a, x
    for s in (-0.95, -0.28, 0.42, 1.0):
        cheek = [(front - 0.38 * a, z), (front + 0.38 * a, z), (front + 0.16 * a, z + 0.82 * a), (front - 0.16 * a, z + 0.82 * a)]
        for d, way in ((-0.05, -1), (0.05, 1)):
            toward(m, [(px, y + (s + d) * a, pz) for px, pz in cheek], tone_, (0, way, 0))
        for (px, pz), (qx, qz) in zip(cheek[1:], cheek[2:] + cheek[:1]):
            toward(m, [(px, y + (s - 0.05) * a, pz), (qx, y + (s - 0.05) * a, qz), (qx, y + (s + 0.05) * a, qz), (px, y + (s + 0.05) * a, pz)], tone_, (px + qx - 2 * front, 0, 0.3))
    turned(m, (front, y - 1.32 * a, shaft), (front, y - 1.0 * a, shaft), ((0, 0.24 * a), (0.15, 0.17 * a), (0.8, 0.15 * a), (1, 0.22 * a)), tone_, 12)
    turned(m, (front, y - 0.90 * a, shaft), (front, y - 0.33 * a, shaft), ((0, 0.42 * a), (0.06, 0.42 * a), (0.07, 0.27 * a), (0.93, 0.27 * a), (0.94, 0.42 * a), (1, 0.42 * a)), tone_, 14)
    turned(m, (front, y - 0.84 * a, shaft), (front, y - 0.39 * a, shaft), ((0, 0.34 * a), (0.25, 0.36 * a), (0.5, 0.34 * a), (0.75, 0.36 * a), (1, 0.33 * a)), HEMP, 12)
    turned(m, (front, y - 0.22 * a, shaft), (front, y + 0.36 * a, shaft), ((0, 0.40 * a), (0.22, 0.40 * a), (0.3, 0.26 * a), (0.7, 0.26 * a), (0.78, 0.40 * a), (1, 0.40 * a)), DARK_IRON, 12)
    m.box(front, y + 0.70 * a, z + 0.05, 0.62 * a, 0.42 * a, 0.95 * a, tone_)
    turned(m, (front - 0.15 * a, y + 0.94 * a, shaft + 0.1), (front - 0.15 * a, y + 1.45 * a, shaft + 0.1), ((0, 0.2 * a), (0.1, 0.23 * a), (0.9, 0.23 * a), (1, 0.16 * a)), GREY_IRON, 10)
    m.box(front, y + 0.1 * a, z, 1.0 * a, 2.7 * a, 0.06, DARK_IRON)
    # The hand wheel of the brake.
    wheel = [(front - 0.55 * a, y - 0.28 * a + 0.2 * a * math.cos(t), shaft + 0.2 * a * math.sin(t)) for t in (math.tau * k / 10 for k in range(11))]
    m.tube(wheel, 0.02 * a, SAFETY, 4)
    m.tube([(front - 0.55 * a, y - 0.28 * a, shaft), (front - 0.2 * a, y - 0.28 * a, shaft)], 0.025 * a, GREY_IRON, 4)
    if chained:
        chain(m, [(front, y + 0.07 * a, shaft + 0.40 * a), (front + 0.45 * a, y + 0.07 * a, shaft + 0.22 * a), chained], 0.10 * a, DARK_IRON)


def mushroom(m, x, y, z, high=0.7, r=0.24, finish=WHITE_IRON):
    """A vent with a cap over it."""
    m.lathe(x, y, [(r * 0.62, z), (r * 0.62, z + high * 0.72), (r * 1.15, z + high * 0.70), (r * 1.2, z + high * 0.82), (r * 0.7, z + high * 0.98), (0, z + high)], finish, 12)


def gooseneck(m, x, y, z, high=0.75, turn=0.0, r=0.06, finish=GREY_IRON):
    """The pipe through which a tank breathes."""
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    arc = [(0.0, 0.0), (0.0, high - 0.16), (0.05, high - 0.04), (0.16, high), (0.27, high - 0.04), (0.32, high - 0.16), (0.32, high - 0.26)]
    m.tube([(x + a * c, y + a * s, z + b) for a, b in arc], r, finish, 6)


def fan(m, x, y, z, w=1.0, d=0.9, h=1.1, finish=WHITE_IRON, turn=0):
    """The house of a fan with slats toward one side."""
    m.box(x, y, z, w, d, h, finish)
    f = Frame((x, y, z), turn)
    f = f.moved(n=(d if turn % 180 == 0 else w) / 2)
    half = (w if turn % 180 == 0 else d) / 2 - 0.1
    m.bar(f, -half, half, 0.2, h - 0.12, 0, 0.008, INSIDE, ends=False, under=False)
    for k in range(5):
        v = 0.24 + (h - 0.42) * k / 5
        m.face([f.at(-half, v, 0.07), f.at(half, v, 0.07), f.at(half, v + 0.13, 0.012), f.at(-half, v + 0.13, 0.012)], finish)


def canister(m, x, y, z, along=True, r=0.31, long=1.25):
    """A life raft in its white drum, tied down on a cradle that lets it go."""
    way = Vector((1, 0, 0)) if along else Vector((0, 1, 0))
    p = Vector((x, y, z + r + 0.16))
    a, b = p - way * long / 2, p + way * long / 2
    turned(m, a, b, ((0, r * 0.72), (0.04, r * 0.94), (0.1, r), (0.47, r), (0.475, r * 1.05), (0.525, r * 1.05), (0.53, r), (0.9, r), (0.96, r * 0.94), (1, r * 0.72)), CANISTER, 14)
    side = Vector((-way.y, way.x, 0))
    for t in (-0.28, 0.28):
        q = p + way * long * t
        m.tube([q + side * r * 1.1 - UP * (r + 0.16), q + side * r * 1.02 - UP * 0.05, q + UP * r * 1.02, q - side * r * 1.02 - UP * 0.05, q - side * r * 1.1 - UP * (r + 0.16)], 0.018, DARK_IRON, 4)
        m.box(q.x, q.y, z, 0.07 if along else 0.7, 0.7 if along else 0.07, 0.2, GREY_IRON)


def lifebuoy(m, f, u, v, n=0.06, r=0.29):
    """Orange, with four white bands."""
    steps = 16
    for k in range(steps):
        a, b = (math.tau * (k + e) / steps for e in (0, 1.02))
        m.tube([f.at(u + r * math.cos(t), v + r * math.sin(t), n) for t in (a, b)], 0.062, WHITE_IRON if k % 4 == 0 else RESCUE, 6)


def shell(m, place, long=5.2, wide=2.0, high=2.5, hull=RESCUE, top=RESCUE):
    """A closed lifeboat: a hull with a fender round it, a roof with round corners, a
    turret to steer from and small windows. `place` puts its points on the ship."""
    start = len(m.points)
    h, stations, ring_ = long / 2, 15, 16
    rows = []
    for i in range(stations):
        t = -1 + 2 * i / (stations - 1)
        full = max(0.02, 1 - abs(t) ** (3.2 if t > 0 else 5.5)) ** 0.55
        keel = 0.36 * max(0, t) ** 4
        row = []
        for k in range(ring_):
            a = math.tau * k / ring_ - math.pi / 2
            c, s = math.cos(a), math.sin(a)
            y = wide / 2 * full * math.copysign(abs(c) ** 0.72, c)
            # Lower half: a keel. Upper half: a roof that is flatter.
            z = high * (0.40 + (0.40 - keel) * s if s < 0 else 0.40 + 0.36 * full * abs(s) ** 0.62)
            row.append((t * h, y, z))
        rows.append(row)
    points = [p for row in rows for p in row]
    lower, upper = [], []
    for i in range(stations - 1):
        for k in range(ring_):
            j = (k + 1) % ring_
            quad = (i * ring_ + k, (i + 1) * ring_ + k, (i + 1) * ring_ + j, i * ring_ + j)
            (lower if k < ring_ // 4 or k >= ring_ * 3 // 4 else upper).append(quad)
    at = len(m.points)
    m.points.extend(Vector(p) for p in points)
    for faces, finish in ((lower, hull), (upper, top)):
        m.faces += [([at + v for v in q][::-1], finish, True, None, None, False) for q in faces]
    for i, way in ((0, 1), (stations - 1, -1)):
        ends = [at + i * ring_ + k for k in range(ring_)]
        m.faces.append((ends[::way], hull, True, None, None, False))
    band = [(x, y * 1.02, z) for x, y, z in (row[ring_ // 4] for row in rows)]
    m.tube(band, 0.055, DARK_IRON, 5)
    m.tube([(x, -y, z) for x, y, z in band], 0.055, DARK_IRON, 5)
    # The turret, its windows, and hatches on the sides.
    m.slab(rounded(-h * 0.52, 0, long * 0.2, wide * 0.52, 0.2, 3), high * 0.70, high * 0.94, top, top)
    for f in sides(-h * 0.52, 0, long * 0.2 + 0.01, wide * 0.52 + 0.01):
        m.pane(f, soft_rect(0, high * 0.78, f.half * 1.1, 0.24, 0.05, 1), 0.01)
    for s, turn in ((-1, 0), (1, 180)):
        for x in (-0.05, 0.28, 0.6):
            f = Slope(Frame((x * h, s * wide * 0.43, 0), turn), -0.55, high * 0.62)
            m.pane(f, soft_rect(0, high * 0.58, 0.34, 0.2, 0.07, 1), 0.03)
    m.tube([(-h * 0.98, 0, high * 0.12), (-h * 1.05, 0, high * 0.12)], 0.2, DARK_IRON, 8)
    for x in (-h * 0.72, h * 0.72):
        m.box(x, 0, high * 0.70, 0.16, 0.12, 0.14, DARK_IRON)
    for p in m.points[start:]:
        p[:] = place(p)


def davits(m, x, y, z, side, long, high=3.1, out=1.5, finish=WHITE_IRON):
    """Two bent arms that swing a boat over the side, and the falls it hangs from."""
    for a in (-long * 0.36, long * 0.36):
        foot = y - side * out
        arm = [(x + a, foot, z), (x + a, foot, z + high * 0.55), (x + a, foot + side * out * 0.25, z + high * 0.86), (x + a, foot + side * out * 0.62, z + high), (x + a, y, z + high)]
        for p, q in zip(arm, arm[1:]):
            m.tube([p, q], 0.10, finish, 6)
        m.box(x + a, foot, z, 0.42, 0.5, 0.1, finish)
        m.tube([(x + a, foot - side * 0.1, z + 0.1), (x + a, foot + side * out * 0.2, z + high * 0.5)], 0.05, finish, 4)
        turned(m, (x + a - 0.05, y, z + high - 0.12), (x + a + 0.05, y, z + high - 0.12), ((0, 0.13), (1, 0.13)), DARK_IRON, 8)
        m.tube([(x + a, y, z + high - 0.12), (x + a, y, z + high - 0.75)], 0.02, DARK_IRON, 3)


def radar(m, x, y, z, wide=2.0, turn=20.0, finish=WHITE_IRON):
    """A scanner on its motor."""
    m.lathe(x, y, [(0.20, z), (0.20, z + 0.22), (0.13, z + 0.32), (0.08, z + 0.36)], finish, 10)
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    shape = [(-wide / 2, -0.10), (wide / 2, -0.10), (wide / 2, 0.05), (wide * 0.2, 0.13), (-wide * 0.2, 0.13), (-wide / 2, 0.05)]
    m.slab([(x + a * c - b * s, y + a * s + b * c) for a, b in shape], z + 0.36, z + 0.52, CANISTER, CANISTER, CANISTER)


def dome(m, x, y, z, r=0.4):
    m.lathe(x, y, [(r * 0.45, z), (r * 0.45, z + 0.12), (r * 0.9, z + 0.16), (r, z + 0.16 + r * 0.55), (r * 0.9, z + 0.16 + r * 1.05), (r * 0.55, z + 0.16 + r * 1.45), (0, z + 0.16 + r * 1.6)], CANISTER, 14)


def whip(m, x, y, z, high=3.0, lean=0.0):
    m.tube([(x, y, z), (x, y, z + 0.5)], 0.03, CANISTER, 4)
    m.tube([(x, y, z + 0.5), (x - lean, y, z + high)], 0.012, CANISTER, 3)


def lamp_box(m, x, y, z, finish=LENS):
    """A lamp for sailing at night, in its housing."""
    m.lathe(x, y, [(0.08, z), (0.08, z + 0.05), (0.07, z + 0.06), (0.07, z + 0.2), (0.09, z + 0.21), (0.05, z + 0.28), (0, z + 0.29)], finish, 8)


def mast(m, x, z, high, wide=3.0, finish=WHITE_IRON, scanners=2):
    """A post that thins out, with yards, two platforms for the radars, lights above
    each other, and lines for flags."""
    m.lathe(x, 0, [(0.26, z), (0.22, z + high * 0.45), (0.13, z + high * 0.8), (0.08, z + high)], finish, 10)
    for s in (-1, 1):
        m.tube([(x - 1.0, s * 0.8, z), (x - 0.1, s * 0.1, z + high * 0.62)], 0.07, finish, 5)
    f = Frame((x - 0.24, 0, 0), 270)
    ladder(m, f, 0, z, z + high * 0.55, 0.14)
    for k, t in enumerate((0.34, 0.56)[:scanners]):
        y = z + high * t
        m.box(x + 0.62, 0, y, 1.2, 0.9, 0.06, finish)
        for s in (-0.3, 0.3):
            m.tube([(x + 1.1, s, y), (x + 0.12, s * 0.4, y - 0.62)], 0.03, finish, 4)
        rails(m, [(x + 0.1, -0.45, y + 0.05), (x + 1.2, -0.45, y + 0.05), (x + 1.2, 0.45, y + 0.05), (x + 0.1, 0.45, y + 0.05)], 0.6, finish, 2, 0.9)
        radar(m, x + 0.7, 0, y + 0.06, 2.3 - 0.8 * k, 24 + 70 * k)
    for t, w in ((0.70, 1.0), (0.86, 0.6)):
        y = z + high * t
        m.tube([(x, -wide / 2 * w, y), (x, wide / 2 * w, y)], 0.045, finish, 5)
        for s in (-1, 1):
            lamp_box(m, x, s * wide / 2 * w * 0.96, y + 0.04, (PORT_LIGHT, STAR_LIGHT)[s < 0] if w < 1 else LENS)
            m.tube([(x, s * wide / 2 * w * 0.8, y), (x, s * 0.08, y - 0.45)], 0.02, finish, 3)
    for k in range(3):
        lamp_box(m, x + 0.2, 0, z + high * (0.68 + 0.09 * k), (LENS, PORT_LIGHT, LENS)[k])
    whip(m, x, 0, z + high, 1.4)
    for s in (-1, 1):
        m.tube([(x, s * wide * 0.42, z + high * 0.70), (x - 0.9, s * wide * 0.40, z)], 0.008, TARRED, 3)


def funnel(m, x, y, z, long, wide, high, bands, lean=0.12, pipes=3):
    """A casing that is round in front and slim behind. `bands` are pairs of its paint
    and where that ends. The pipes of the engines look out of its black top."""
    steps = 20

    def ring_(h, by=1.0):
        out = []
        for k in range(steps):
            a = math.tau * k / steps
            c, s = math.cos(a), math.sin(a)
            r = 0.72 if c < 0 else 0.9
            out.append((x - lean * h + by * long / 2 * (1 - 0.05 * h / high) * math.copysign(abs(c) ** r, c), y + by * wide / 2 * (1 - 0.05 * h / high) * math.copysign(abs(s) ** r, s), z + h))
        return out

    low, scale = 0.0, METRES["plating"]
    around = math.pi * (long + wide) / 2
    for paint, upto in bands:
        parts = max(1, round((upto - low) * high / 0.8))
        for p in range(parts):
            a, b = (high * (low + (upto - low) * (p + e) / parts) for e in (0, 1))
            quads = [(k, (k + 1) % steps, steps + (k + 1) % steps, steps + k) for k in range(steps)]
            uv = [[(k * around / steps / scale, a / scale), ((k + 1) * around / steps / scale, a / scale), ((k + 1) * around / steps / scale, b / scale), (k * around / steps / scale, b / scale)] for k in range(steps)]
            m.mesh(ring_(a) + ring_(b), quads, paint, True, uv)
        low = upto
    m.tube(ring_(high) + ring_(high)[:1], 0.05, DARK_IRON, 5)
    m.face([(px, py, pz - 0.18) for px, py, pz in ring_(high, 0.96)], INSIDE)
    m.mesh(ring_(high, 0.97) + [(px, py, pz - 0.18) for px, py, pz in ring_(high, 0.96)], [(k, steps + k, steps + (k + 1) % steps, (k + 1) % steps) for k in range(steps)], INSIDE, True)
    top, mid = z + high, x - lean * high
    for k in range(pipes):
        px, r, up = mid + long * (0.24 - 0.24 * k), (0.17, 0.14, 0.11)[k % 3] * min(1.3, wide), (0.62, 0.5, 0.7)[k % 3]
        py = y + (0.16, -0.16, 0.05)[k % 3] * wide
        path = [(px, py, top - 0.2), (px, py, top + up * 0.6), (px - 0.12, py, top + up * 0.9), (px - 0.32, py, top + up)]
        m.tube(path, r, OLD_IRON, 9)
        m.face([(px - 0.325 - 0.02 * math.sin(t), py + r * 0.8 * math.cos(t), top + up + r * 0.8 * math.sin(t)) for t in (math.tau * j / 9 for j in range(9))][::-1], INSIDE)
    for s, turn in ((-1, 0), (1, 180)):
        f = Frame((x - lean * high * 0.25, y + s * wide / 2 * 0.985, z), turn)
        m.bar(f, -long * 0.22, long * 0.22, high * 0.10, high * 0.38, -0.05, 0.02, INSIDE, ends=False, under=False)
        for k in range(7):
            v = high * (0.11 + 0.038 * k)
            m.face([f.at(-long * 0.22, v, 0.10), f.at(long * 0.22, v, 0.10), f.at(long * 0.22, v + high * 0.03, 0.025), f.at(-long * 0.22, v + high * 0.03, 0.025)], bands[0][0])
    f = Frame((x - lean * high * 0.5 - long * 0.49, y, z), 270)
    ladder(m, f, 0, 0.1, high * 0.9, 0.12, GREY_IRON)


def flag(m, x, y, z, high=2.6, w=1.5, h=1.0, tilt=0.35, finish=Finish("smooth", 0xC93A2E)):
    """An ensign on a staff that leans out over the stern."""
    m.tube([(x, y, z), (x - tilt * high, y, z + high)], 0.03, SEAT, 5)
    m.lathe(x - tilt * high, y, [(0.05, z + high - 0.02), (0.06, z + high + 0.04), (0, z + high + 0.1)], GOLD, 6)
    m.cloth(Frame((x - tilt * high * 0.92, y, 0), 90), 0.03, w, z + high * 0.94 - h, z + high * 0.94, finish, "flag", step=0.3)


def floodlight(m, x, y, z, turn=0.0):
    """A lamp that lights a deck."""
    f = Frame((x, y, z), turn)
    m.tube([f.at(0, 0), f.at(0, 0.16)], 0.025, GREY_IRON, 4)
    m.bar(f, -0.17, 0.17, 0.14, 0.40, -0.12, 0.05, DARK_IRON, back=True)
    m.face([f.at(-0.14, 0.17, 0.056), f.at(0.14, 0.17, 0.056), f.at(0.14, 0.37, 0.056), f.at(-0.14, 0.37, 0.056)], LENS)


def prow(x0, x1, half, nose, steps=6, power=0.62):
    """The outline of a storey with a round front."""
    front = [(x1 - nose + nose * math.sin(a), half * math.cos(a) ** power) for a in (math.pi / 2 * k / steps for k in range(steps))]
    tip = (x1, front[-1][1] * 0.55)
    right = [(x, -y) for x, y in (*front, tip)]
    return [(x0, -half)] + right + [(x, -y) for x, y in reversed(right)] + [(x0, half)]


def storey(m, shape, z, high, wall, windows=(0.95, 0.78, 1.5), sill=1.0, doors=(), blank=(), front=True, r=0.14):
    """The walls of a deck house with a row of windows. `doors` are at these x on both
    sides, and between two x of `blank` there are no windows."""
    m.slab(shape, z, z + high, wall)
    w, h, gap = windows
    for f in edges(shape):
        wide = 2 * f.half
        side = abs(f.n.y) > 0.9
        if wide < 0.6 or (not side and not front) or f.n.x < -0.9:
            continue
        count = max(1, int((wide - 0.5) / gap)) if wide > gap + 0.5 else 1
        ends = [f.at(e * f.half, 0).x for e in (-1, 1)] if side else (0, 0)
        for d in doors if side else ():
            if min(ends) + 0.4 < d < max(ends) - 0.4:
                hatchway(m, f, (d - f.origin.x) * f.u.x, z + 0.04)
        for u in spread(count, f.half, 0.25 if count > 1 else 0):
            x = f.at(u, 0).x
            if side and (any(abs(x - d) < 0.42 + w / 2 for d in doors) or any(a - w / 2 < x < b + w / 2 for a, b in blank)):
                continue
            light(m, f, u, z + sill, min(w, wide - 0.28), h, r)


def level(m, shape, z, thick=0.16, top=DECK_GREEN, side=WHITE_PLATE, under=WHITE_PLATE):
    """A deck: `z` is where feet stand. Water collects behind the strip at its edge."""
    m.slab(shape, z - thick, z, side, top, under)
    inner = offset(shape, -0.09)
    count = len(shape)
    points = [(*p, z + 0.07) for p in shape] + [(*p, z + 0.07) for p in inner] + [(*p, z) for p in inner] + [(*p, z) for p in shape]
    faces = [(a * count + k, a * count + (k + 1) % count, b * count + (k + 1) % count, b * count + k) for a, b in ((3, 0), (0, 1), (1, 2)) for k in range(count)]
    m.mesh(points, faces, WHITE_IRON)


def bridge(m, shape, z, wall, front=0.30, sill=1.0, high=1.22, roof=0.35, top=DECK_GREEN, cols=1.05):
    """A wheelhouse: walls up to the sills, windows all around whose front leans out at
    the top so that no lamp shows in them, and a roof with a brow. Returns its height."""
    m.slab(shape, z, z + sill, wall)
    x1 = max(p[0] for p in shape)
    x0 = min(p[0] for p in shape)
    lean = lambda p: (p[0] + front * smooth(x0, x1, p[0]) ** 2, p[1] * (1 + 0.02 * smooth(x0, x1, p[0])))
    upper = [lean(p) for p in shape]
    count = len(shape)
    for i, a in enumerate(shape):
        j = (i + 1) % count
        q = Quad((*a, z + sill), (*shape[j], z + sill), (*upper[j], z + sill + high), (*upper[i], z + sill + high))
        if q.half < 0.2:
            m.face(list(q.corners), wall)
            continue
        panes = max(1, round(2 * q.half / cols))
        m.face([q.at(-q.half, 0, -0.02), q.at(q.half, 0, -0.02), q.at(q.half, high, -0.02), q.at(-q.half, high, -0.02)], DARK_IRON)
        for k in range(panes):
            u = -q.half + 2 * q.half * (k + 0.5) / panes
            light(m, q, u, 0.05, 2 * q.half / panes - 0.12, high - 0.1, 0.08, RUBBER, 0.03)
    brow = offset(upper, roof)
    z += sill + high
    m.slab(offset(upper, 0.03), z, z + 0.16, wall)
    level(m, brow, z + 0.30, 0.16, top)
    return z + 0.30
