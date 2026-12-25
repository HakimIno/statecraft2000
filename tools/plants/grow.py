"""Grow a plant out of limbs, clumps of twigs, fronds and pots.

Every plant is made three times from the same skeleton: in detail, with fewer
and larger cards, and as a plain shape for the distance. Lengths are metres and
z is up. Corners hold what the client's shader needs:

  leaf <layer>  cards cut out of a picture of `leaves.py`
  crown <layer> the plain shape of leaves, inside a clump or in the distance
  bark, pot     solid parts in a colour of their own
  rock          stone, which the client covers with its picture of a cliff

The colour of leaves is left to the client. Red is how bright a corner is, one
half on average, green the share of petals in a crown, and blue how far a card
turns from the colour of its plant. Alpha is how open it is to the sky.
"""
import math
from collections import defaultdict

import numpy as np

from leaves import PLACES

FINE, PLAIN, FAR = 0, 1, 2


def unit(v):
    v = np.asarray(v, float)
    return v / max(np.linalg.norm(v), 1e-9)


def linear(colour):
    return tuple(((colour >> s & 255) / 255) ** 2.2 for s in (16, 8, 0))


def curve(points, count):
    """A smooth line through the points."""
    p = np.asarray(points, float)
    if len(p) < 3:
        return [p[0] + (p[-1] - p[0]) * t for t in np.linspace(0, 1, count)]
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for t in np.linspace(0, len(p) - 1, count):
        i = min(int(t), len(p) - 2)
        u, (a, b, c, d) = t - i, q[i : i + 4]
        out.append(0.5 * (2 * b + (c - a) * u + (2 * a - 5 * b + 4 * c - d) * u * u + (3 * b - a - 3 * c + d) * u**3))
    return out


def around(count, first=0.0):
    """Evenly spread directions."""
    for i in range(count):
        z = 1 - 2 * (i + 0.5) / count
        a, r = first + i * 2.399963, math.sqrt(max(0, 1 - z * z))
        yield np.array([r * math.cos(a), r * math.sin(a), z])


class Plant:
    def __init__(self, name, level):
        self.name, self.level = name, level
        seed = sum(ord(c) * 31**i for i, c in enumerate(name)) % 2**32
        # The skeleton is the same at every level, and cards never change it.
        self.random = np.random.default_rng(seed)
        self.toss = np.random.default_rng(seed + 1)
        self.points, self.normals, self.uvs, self.tints, self.opens = [], [], [], [], []
        self.faces = defaultdict(list)
        # Ellipsoids of leaves: they hold back the light from each other.
        self.clumps = []

    # Corners and faces

    def corner(self, at, normal, uv=(0, 0), tint=(0.5, 0, 0.5), open_=None):
        self.points.append(np.asarray(at, float))
        self.normals.append(unit(normal))
        self.uvs.append(uv)
        self.tints.append(tint)
        self.opens.append(open_)
        return len(self.points) - 1

    def tube(self, points, radii, colour, sides=7, material="bark", rough=0.0):
        rings = []
        paint = np.array(linear(colour))
        for i, (p, r) in enumerate(zip(points, radii)):
            way = unit(np.subtract(points[min(i + 1, len(points) - 1)], points[max(i - 1, 0)]))
            side = unit(np.cross(way, (0.31, 0.95, 0.05) if abs(way[2]) > 0.6 else (0, 0, 1)))
            up = np.cross(side, way)
            ring = []
            for j in range(sides):
                a = math.tau * j / sides
                n = side * math.cos(a) + up * math.sin(a)
                own = r * (1 + rough * math.sin(3 * a + i))
                ring.append(self.corner(np.asarray(p) + n * own, n, (j / sides, i * 0.5), tuple(paint)))
            rings.append(ring)
        for a, b in zip(rings, rings[1:]):
            for j in range(sides):
                k = (j + 1) % sides
                self.faces[material].append((a[j], b[j], b[k], a[k]))

    def limb(self, points, r0, r1, colour, joints=5, flare=0.0):
        """A trunk or a bough. Thin ones are left out from afar."""
        if self.level == FAR and r0 < 0.05 or self.level == PLAIN and r0 < 0.025:
            return
        joints = max(2, [joints, (joints + 1) // 2 + 1, 2][self.level])
        line = curve(points, joints)
        radii = [r0 + (r1 - r0) * t ** 0.8 for t in np.linspace(0, 1, joints)]
        if flare:
            line.insert(1, line[0] + (line[1] - line[0]) * 0.12)
            radii.insert(1, r0 * 1.02)
            radii[0] = r0 * (1 + flare)
        sides = [8 if r0 > 0.12 else 6 if r0 > 0.05 else 4, 5 if r0 > 0.08 else 3, 4][self.level]
        self.tube(line, radii, colour, sides, rough=0.06 if r0 > 0.12 else 0)

    def card(self, at, normal, up, size, picture, light, tone=0.5, hue=0.5, wide=1.0, foot=False):
        """A picture on a square about `at`, or standing on it with `foot`."""
        layer, k = PLACES[picture]
        n = unit(normal)
        side = np.cross(up, n)
        side = unit(side) if np.linalg.norm(side) > 1e-3 else unit(np.cross((1, 0.1, 0), n))
        up = np.cross(n, side)
        # Pictures keep apart from their neighbours.
        u0, v0 = 0.25 + 0.5 * (k % 2), 0.25 + 0.5 * (k // 2)
        ring = []
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            rise = v + 1 if foot else v
            # Folded along a diagonal, a twig never looks like a sheet of paper.
            fold = 0 if foot else 0.22 * u * v
            place = np.asarray(at) + side * u * size * wide + up * rise * size + n * fold * size
            own = light(place) if callable(light) else light
            ring.append(self.corner(place, own, (u0 + 0.247 * u, v0 - 0.247 * v), (tone, 0, hue)))
        self.faces[f"leaf {layer}"].append(tuple(ring))

    # Leaves

    def clump(self, center, size, picture, card, cover=1.25, heart=0.56, tone=0.5, body=None, flat=0.0, petals=0.0, dark=0.22, neat=False):
        """An ellipsoid of twigs. `card` is half as wide as one of them. `body` is
        the middle of the whole crown, which bends the light on it. A `neat` one
        is clipped."""
        center, size = np.asarray(center, float), np.broadcast_to(np.asarray(size, float), 3).copy()
        self.picture = picture
        self.clumps.append((center, size))
        if self.level == FAR:
            return
        body = center if body is None else np.asarray(body, float)
        a, b, c = size
        surface = 4 * math.pi * (((a * b) ** 1.6 + (a * c) ** 1.6 + (b * c) ** 1.6) / 3) ** (1 / 1.6)
        grow = 1.0 if self.level == FINE else 1.85
        spread = card * grow
        count = max(3, round(cover * (1.2 if self.level == FINE else 1.1) * surface / (3.0 * spread * spread)))
        if heart and neat:
            # It stops the view through what is clipped.
            self.lump(center, size * heart, dark, petals, 1 if self.level == FINE and max(size) > 0.5 else 0)
        elif heart:
            # Twigs in the shade do so in a crown. They go with its leaves in winter,
            # when a solid heart would hang in the boughs.
            inner = max(2, round(count * 0.34))
            for out in around(inner, self.toss.random() * 6):
                at = center + out * size * self.toss.uniform(0.15, 0.62)
                face = unit(out + self.toss.normal(size=3) * 0.5)
                own = unit(out + np.array([0, 0, 0.3]))
                self.card(at, face, unit(self.toss.normal(size=3)), spread * 1.08, picture, own, tone * self.toss.uniform(0.50, 0.68), self.toss.random())
        for i, out in enumerate(around(count, self.toss.random() * 6)):
            at = center + out * size * (self.toss.uniform(0.88, 0.96) if neat else self.toss.uniform(0.62, 1.04))
            face = unit(out / size * size.mean() + self.toss.normal(size=3) * (0.14 if neat else 0.45) + np.array([0, 0, flat]))
            turn = unit(self.toss.normal(size=3))
            crown = unit((at - body) * np.array([1, 1, 1.25]))
            glow = unit(0.55 * out + 0.60 * crown + np.array([0, 0, 0.22]))
            self.card(at, face, turn, spread * self.toss.uniform(0.82, 1.18), picture,
                      lambda p, glow=glow, at=at: glow + 0.35 * (p - at) / spread,
                      tone * self.toss.uniform(0.86, 1.14), self.toss.random())

    def lump(self, center, size, tone, petals=0.0, detail=1, open_=None, warp=0.10):
        """A plain ball of leaves."""
        points, faces = ball(detail)
        first = len(self.points)
        for p in points:
            own = p * (1 + warp * math.sin(5 * p[0] + 7 * p[1] + center[0] * 9) * math.cos(4 * p[2] + center[1] * 7))
            self.corner(center + own * size, p / size, self.leafy(p), (tone, petals, 0.5), open_)
        self.faces[self.crown()] += [tuple(first + k for k in f) for f in faces]

    # What clumps are made of. A plain shape shows the same leaves, uncut.
    picture = "fine"

    def crown(self):
        return f"crown {PLACES[self.picture][0]}"

    def leafy(self, way):
        k = PLACES[self.picture][1]
        return 0.25 + 0.5 * (k % 2) + 0.17 * (way[0] + 0.5 * way[2]), 0.25 + 0.5 * (k // 2) + 0.17 * (way[1] - 0.5 * way[2])

    def hull(self, petals=0.0, rings=6, sides=9, tone=0.42, grow=1.06, parts=None):
        """The outline of all clumps in one plain shape, for the distance."""
        if self.level != FAR:
            return
        clumps = parts or self.clumps
        low = min(c[2] - s[2] for c, s in clumps)
        high = max(c[2] + s[2] for c, s in clumps)
        weight = np.array([s[0] * s[1] * s[2] for _, s in clumps])
        middle = sum(c * w for (c, _), w in zip(clumps, weight)) / weight.sum()
        middle = np.array([middle[0], middle[1], (low + high) / 2])

        def reach(way):
            best = 0.08 * (high - low)
            for c, s in clumps:
                s = s * grow
                d, o = way / s, (middle - c) / s
                k, h = d @ d, d @ o
                root = h * h - k * (o @ o - 1)
                if root > 0:
                    best = max(best, (-h + math.sqrt(root)) / k)
            return middle + way * best

        rows = []
        for i in range(rings + 1):
            t = math.pi * i / rings
            row = []
            for j in range(sides if 0 < i < rings else 1):
                a = math.tau * (j + 0.5 * (i % 2)) / sides
                # Drawn out, so that flat crowns keep their edge.
                way = unit(np.array([math.sin(t) * math.cos(a), math.sin(t) * math.sin(a), math.cos(t)]) * np.array([1, 1, 0.8]))
                row.append(self.corner(reach(way), way + np.array([0, 0, 0.25]), self.leafy(way), (tone, petals, 0.5)))
            rows.append(row)
        for i in range(rings):
            a, b = rows[i], rows[i + 1]
            for j in range(sides):
                k = (j + 1) % sides
                if i == 0:
                    face = (a[0], b[j], b[k])
                elif i == rings - 1:
                    face = (a[j], b[0], a[k])
                else:
                    face = (a[j], b[j], b[k], a[k])
                self.faces[self.crown()].append(face)

    def pads(self, petals=0.0, tone=0.42, most=7):
        """The largest clumps as plain balls, for crowns with gaps."""
        if self.level != FAR:
            return
        for c, s in sorted(self.clumps, key=lambda o: -o[1].prod())[:most]:
            self.lump(c, s * 1.06, tone, petals, 0)

    def frond(self, foot, turn, long, rise, drop, wide, picture="frond", joints=6, tone=0.5, fold=0.35, start=0.0):
        """A leaf that arches out from a foot, in two halves along its rib. The
        picture grows to the right, or upward when it is not that of a palm."""
        layer, k = PLACES[picture]
        joints = max(2, [joints, max(3, joints // 2), 2][self.level])
        way = np.array([math.cos(turn), math.sin(turn), 0])
        side = np.array([-way[1], way[0], 0])
        rows, hue = [], self.toss.random()
        u0, v0 = 0.25 + 0.5 * (k % 2), 0.25 + 0.5 * (k // 2)
        for j in range(joints + 1):
            t = j / joints
            at = np.asarray(foot) + way * long * (start + (1 - start) * t) + np.array([0, 0, rise * t - drop * t * t])
            slope = unit(way * long + np.array([0, 0, rise - 2 * drop * t]))
            normal = np.cross(slope, side)
            row = []
            for s in (-1, 0, 1):
                place = at + side * s * wide - np.array([0, 0, abs(s) * wide * fold])
                along, across = 0.247 * (2 * t - 1), 0.247 * s
                uv = (u0 + along, v0 - across) if picture == "frond" else (u0 + across, v0 - along)
                row.append(self.corner(place, normal * (1 if normal[2] > 0 else -1) + side * s * 0.45 + np.array([0, 0, 0.3]), uv, (tone, 0, hue)))
            rows.append(row)
        for a, b in zip(rows, rows[1:]):
            for s in (0, 1):
                self.faces[f"leaf {layer}"].append((a[s], b[s], b[s + 1], a[s + 1]))

    def rosette(self, center, size, picture, dome, tone=0.5, sides=8):
        """A picture on a flat cone, seen from above."""
        layer, k = PLACES[picture]
        u0, v0 = 0.25 + 0.5 * (k % 2), 0.25 + 0.5 * (k // 2)
        middle = self.corner(center, (0, 0, 1), (u0, v0), (tone, 0, 0.5))
        ring = []
        for j in range(sides):
            x, y = math.cos(math.tau * j / sides), math.sin(math.tau * j / sides)
            ring.append(self.corner(np.asarray(center) + (x * size, y * size, -dome), (x, y, 0.8), (u0 + 0.245 * x, v0 - 0.245 * y), (tone, 0, 0.5)))
        for j in range(sides):
            self.faces[f"leaf {layer}"].append((middle, ring[j], ring[(j + 1) % sides]))

    # Pots

    def lathe(self, profile, paint, sides=14, material="pot", at=(0, 0), square=False):
        """Turn a profile of radius and height round. `paint` gives a colour for a
        height and the number of a side, or is one."""
        sides = 4 if square else [sides, 8, 6][self.level]
        if self.level == FAR and len(profile) > 4:
            profile = [profile[0], profile[len(profile) // 2], profile[-2], profile[-1]]
        first = math.pi / 4 if square else 0.0
        grow = math.sqrt(2) if square else 1.0
        for (r0, z0), (r1, z1) in zip(profile, profile[1:]):
            slope = unit((z1 - z0, r0 - r1))
            for j in range(sides):
                ring, middle = [], first + math.tau * (j + 0.5) / sides
                for r, z, k in ((r0, z0, 0), (r0, z0, 1), (r1, z1, 1), (r1, z1, 0)):
                    a = first + math.tau * (j + k) / sides
                    b = middle if square else a
                    colour = linear(paint((z0 + z1) / 2, j) if callable(paint) else paint)
                    ring.append(self.corner((at[0] + r * grow * math.cos(a), at[1] + r * grow * math.sin(a), z),
                                            (math.cos(b) * slope[0], math.sin(b) * slope[0], slope[1]), (a, z), colour))
                self.faces[material].append(tuple(ring))

    # Stones

    def stone(self, center, size, sides=13, layers=0.0, detail=3, flat=0.62):
        """A block that broke off along planes. `layers` are the ledges of its beds,
        as a share of its size, and `flat` is how sharp its edges are."""
        center, size = np.asarray(center, float), np.broadcast_to(np.asarray(size, float), 3)
        ways = self.random.normal(size=(sides, 3))
        ways /= np.linalg.norm(ways, axis=1)[:, None]
        far = self.random.uniform(0.62, 0.95, sides)
        bump = self.random.uniform(2.0, 5.5, (4, 3)) * self.random.choice([-1, 1], (4, 3))
        phase = self.random.uniform(0, math.tau, 4)
        points, faces = ball(max(0, detail - self.level))
        placed = []
        for p in points:
            along = ways @ p
            out = np.where(along > 0.05, far / np.maximum(along, 0.05), 9.0).min()
            out = min(out, 1.0) * (1 + 0.045 * np.sin(bump @ p * 1.6 + phase).sum())
            own = p * out
            if layers:
                bed = own[2] / layers + 0.35 * math.sin(own[0] * 2.1 + phase[0])
                part = bed - math.floor(bed)
                own = own * np.array([1 + 0.15 * (part - 0.5), 1 + 0.15 * (part - 0.5), 1])
            placed.append(center + own * size)
        middle = center
        tone = self.random.uniform(0.44, 0.56)
        for face in faces:
            a, b, c = (placed[k] for k in face)
            plane = unit(np.cross(b - a, c - a))
            if plane @ ((a + b + c) / 3 - middle) < 0:
                plane = -plane
            ring = []
            for q in (a, b, c):
                round_ = unit((q - middle) / size)
                # Its foot stands in soil or water, where less of the sky is seen.
                open_ = 0.55 + 0.45 * min(1, max(0, q[2]) / (0.45 * size[2]))
                ring.append(self.corner(q, plane * flat + round_ * (1 - flat), (q[0], q[2]), (tone, 0, 0.5), open_ * (0.86 + 0.14 * plane[2])))
            self.faces["rock"].append(tuple(ring))

    def blade(self, foot, lean, long, wide, tone):
        """A blade of grass that bends over, of plain corners."""
        lean = np.asarray(lean, float)
        side = unit(np.cross((0, 0, 1), lean + (1e-3, 0, 0))) * wide / 2
        joints = (3, 2, 1)[self.level]
        rows = []
        for j in range(joints + 1):
            t = j / joints
            at = np.asarray(foot) + np.array([0, 0, long * t * (1 - 0.22 * t)]) + lean * long * t * t
            own = tone * (0.55 + 0.60 * t)
            up = unit(np.array([0, 0, 1.0]) + lean * 0.5)
            ends = (0,) if j == joints else (-1, 1)
            rows.append([self.corner(at + side * k * (1 - 0.45 * t), up + side * k * 4, self.leafy(up), (own, 0, 0.5), 0.45 + 0.55 * t) for k in ends])
        for a, b in zip(rows, rows[1:]):
            self.faces[self.crown()].append((a[0], a[1], b[1], b[0]) if len(b) == 2 else (a[0], a[1], b[0]))

    # Light

    def shade(self, sky=26):
        """How much of the sky each corner sees past the leaves."""
        points = np.array(self.points)
        normals = np.array(self.normals)
        light = np.ones(len(points))
        if self.clumps:
            centers = np.array([c for c, _ in self.clumps])
            sizes = np.array([s for _, s in self.clumps]) * 0.92
            ways = np.array([w for w in around(sky * 2) if w[2] > 0.02])
            total = np.zeros(len(points))
            weight = np.zeros(len(points))
            for way in ways:
                d = way / sizes
                k = (d * d).sum(1)
                o = (points[:, None, :] - centers) / sizes
                h = (o * d).sum(2)
                root = h * h - k * ((o * o).sum(2) - 1)
                hit = np.sqrt(np.maximum(root, 0))
                near, far = np.maximum((-h - hit) / k, 0), np.maximum((-h + hit) / k, 0)
                # Long ways through leaves let little light pass.
                depth = np.where(root > 0, far - near, 0) / sizes.mean(1)
                clear = np.exp(-1.15 * depth.sum(1))
                own = np.maximum(normals @ way, 0) + 0.25
                total += clear * own
                weight += own
            light = total / weight
        light = 0.22 + 0.78 * np.clip(light, 0, 1) ** 0.75
        return [float(l) if o is None else o for l, o in zip(light, self.opens)]


def ball(detail):
    """An icosphere."""
    if detail in BALLS:
        return BALLS[detail]
    g = (1 + math.sqrt(5)) / 2
    points = [unit(p) for p in ((-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g), (0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1))]
    faces = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
    for _ in range(detail):
        middle, more = {}, []

        def half(a, b):
            key = (min(a, b), max(a, b))
            if key not in middle:
                points.append(unit(points[a] + points[b]))
                middle[key] = len(points) - 1
            return middle[key]

        for a, b, c in faces:
            x, y, z = half(a, b), half(b, c), half(c, a)
            more += [(a, x, z), (b, y, x), (c, z, y), (x, y, z)]
        faces = more
    BALLS[detail] = points, faces
    return BALLS[detail]


BALLS = {}
