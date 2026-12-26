"""Faces, hair, clothes and things to carry. Each function puts pieces on a
`Person`. Lengths in here are for a grown man of 1.75 m and shrink with the body."""
import numpy as np

from bodies import bone as bone_of
from flesh import (
    above, ball, below, blend, block, bone, both, chain, grown, linear, loft, mirrored, skin, step, where, without,
)
from tailor import AROUND as AROUND_
from tailor import Net, drape, flip, hollows, nearest, pushed, smoothed, snapped, split, spread

WHITE, BLACK = 0xF1EFE9, 0x1B1B1D


def strip(x0, x1, z0, z1, back=False):
    """What lies before the body, or behind it, between two sides and heights."""
    way = -1 if back else 1
    return where(lambda x, y, z: np.maximum.reduce([x0 - x, x - x1, z0 - z, z - z1, way * y]))


def laid(field, lift, region):
    """A thin patch that follows a surface."""
    return both(0.0025, grown(field, lift), region)


def dimmed(colour, by):
    return sum(int((colour >> k & 255) * by) << k for k in (16, 8, 0))


# Heads


class Head:
    """Places on a head: metres on a grown man, from the middle, and up from the chin."""

    def __init__(self, m):
        b = m.body
        self.body, p = b, b.points
        self.mask = (b.share("head") > 0.5) & (b.part("ear") < 0.02)
        chin = p[np.argmax(b.part("chin"))]
        top = p[b.share("head") > 0.5].max(axis=0)
        skull = p[self.mask & (p[:, 2] > chin[2] + 0.55 * (top[2] - chin[2]))]
        low, high = skull.min(axis=0), skull.max(axis=0)
        self.chin = chin[2]
        self.size = np.array([(high[0] - low[0]) / 0.149, (high[1] - low[1]) / 0.187, (top[2] - chin[2]) / 0.232])
        self.middle = np.array([0, (low[1] + high[1]) / 2 - 0.004 * self.size[1], self.chin])
        self.h = float(self.size.mean())
        # The skull as cloth would span it, without the ears.
        t = (np.arange(420) + 0.5) / 420
        a, r = np.pi * (3 - np.sqrt(5)) * np.arange(420), np.sqrt(1 - (1 - 2 * t) ** 2)
        self.ways = np.column_stack([r * np.cos(a), r * np.sin(a), 1 - 2 * t])
        self.reach = (p[self.mask] @ self.ways.T).max(axis=0)

    def skull(self, p):
        out = np.empty(len(p))
        for part in np.array_split(np.arange(len(p)), max(1, len(p) // 20000)):
            out[part] = (p[part] @ self.ways.T - self.reach).max(axis=1)
        return out

    def at(self, x, y, z):
        return self.middle + np.array([x, y, z]) * self.size

    def ball(self, centre, radii):
        return ball(self.at(*centre), np.broadcast_to(np.array(radii, float), 3) * self.size)

    def local(self, p):
        return (p - self.middle) / self.size

    def turn(self, q):
        """Degrees round the head from the nose."""
        return np.degrees(np.arctan2(np.abs(q[:, 0]), -(q[:, 1] - 0.008)))

    @property
    def box(self):
        h = self.h
        return tuple(self.middle + np.array([-0.15, -0.19, -0.34]) * h), tuple(self.middle + np.array([0.15, 0.23, 0.33]) * h)

    def cap(self, thick, line, strands=0.0009, flow="down"):
        """Hair over the skull down to a line: `[(degrees from the nose, height)]`."""
        marks, heights = zip(*line)

        def f(p):
            q = self.local(p)
            by = thick(q) if callable(thick) else thick
            wave = q[:, 0] * 420 if flow == "back" else self.turn(q) * 0.55
            by = by + strands * np.sin(wave + 9 * q[:, 2])
            edge = (np.interp(self.turn(q), marks, heights) - q[:, 2]) * self.h * 0.8
            d = self.skull(p) - by * self.h
            k = 0.008
            return np.maximum(d, edge) + np.maximum(k - np.abs(d - edge), 0) ** 2 / (4 * k)

        return f


def ribbon(m, spots, widths, colour, finish, lift=0.0008):
    """A thin band over the face through points `(x, z)` on both sides."""
    hd, tree = m.head, m.skin_tree
    points, normals = [], []
    for (x, z), w in zip(spots, widths):
        for side in (-0.5, 0.5):
            q = hd.at(x, -0.2, z + side * w)
            spot, n, _, _ = tree.ray_cast(q.tolist(), (0, 1, 0))
            spot, n = np.array(spot), np.array(n)
            points.append(spot + n * lift + np.array([0, -lift, 0]))
            normals.append(n)
    points, normals = np.array(points), np.array(normals)
    n = len(spots)
    tris = np.array([t for k in range(n - 1) for a in [2 * k] for t in ((a, a + 2, a + 1), (a + 1, a + 2, a + 3))])
    a, b, c = points[tris[0]]
    if np.cross(b - a, c - a) @ normals[0] < 0:
        tris = tris[:, ::-1]
    for way in (1, -1):
        s = np.array([way, 1, 1])
        t = tris if way == 1 else tris[:, ::-1]
        m.add(Net(finish, points * s, t.copy(), m.fixed("head")(points), np.tile(linear(colour), (len(points), 1)), normals * s, layer=0.5, counts=(99, 0, 0)))


def eyes(m, iris=0x2A1A12):
    """The white of the eye, and the iris on it."""
    b = m.body
    for part in np.split(b.eyes, 2):
        middle = (part.min(axis=0) + part.max(axis=0)) / 2
        r = (part.max(axis=0) - part.min(axis=0)).mean() / 2
        rings = [(0.0, 0x120C0A), (0.24, 0x120C0A), (0.26, iris), (0.46, dimmed(iris, 0.7)), (0.50, 0xDAD3CB), (0.95, 0xCBC1B8), (1.35, 0xA89A92)]
        points, tint = [middle + [0, -r, 0]], [linear(rings[0][1])]
        around = 12
        for a, colour in rings[1:]:
            for k in range(around):
                t = 2 * np.pi * k / around
                points.append(middle + r * np.array([np.sin(a) * np.cos(t), -np.cos(a), np.sin(a) * np.sin(t)]))
                tint.append(linear(colour))
        tris = [(0, 1 + k, 1 + (k + 1) % around) for k in range(around)]
        for q in range(len(rings) - 2):
            s = 1 + q * around
            for k in range(around):
                n = (k + 1) % around
                tris += [(s + k, s + around + k, s + around + n), (s + k, s + around + n, s + n)]
        points = np.array(points)
        normals = (points - middle) / r
        m.add(Net("own", points, np.array(tris), m.fixed("head")(points), np.array(tint), normals, layer=0.2, counts=(999, 0, 0)))


def head(m, makeup=False, brows=0.0056, count=1750, chest=True):
    """The head, the neck and as much of the chest as a collar shows."""
    b = m.body
    m.head = hd = Head(m)
    p, s = b.points, m.s
    q = hd.local(p)
    x, y, z = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    lips = np.maximum(step(0.42, 0.80, b.part("upper-lip")), step(0.38, 0.80, b.part("lower-lip"))) * (0.85 if makeup else 0.50)
    spot = lambda cx, cz, r: np.exp(-((x - cx) ** 2 + (z - cz) ** 2) / (r * r)) * (y < -0.03)
    warm = 0.55 * step(0.2, 0.9, b.part("cheek")) + 0.5 * step(0.1, 0.9, b.part("ear")) + 0.45 * step(0.2, 0.9, b.part("nose"))
    eye = m.head.local((b.eyes[:72].min(axis=0) + b.eyes[:72].max(axis=0))[None] / 2)[0]
    m.eye = np.abs(eye[0]), eye[2]
    lids = spot(np.abs(eye[0]), eye[2] + 0.002, 0.017)
    under = 0.22 * step(0.0, -0.04, z) * step(0.02, -0.03, y)
    tint = np.ones((len(p), 3))
    tint *= 1 - warm[:, None] * np.array([0.02, 0.20, 0.20])
    tint *= 1 - lids[:, None] * (np.array([0.34, 0.46, 0.48]) if makeup else np.array([0.24, 0.32, 0.33]))
    tint *= 1 - under[:, None] * np.array([0.5, 0.65, 0.65])
    lip = np.array([0.78, 0.30, 0.31]) if makeup else np.array([0.78, 0.46, 0.43])
    tint = tint * (1 - lips[:, None]) + lip * lips[:, None]
    neck = b.share("head", "neck")
    arm = b.share(*(f"{n}_{side}" for n in ("upperarm", "forearm", "hand") for side in "lr"))
    shown = (neck > 0.4) | (chest & (arm < 0.5) & (p[:, 2] > m.fit.shoulder[2] - 0.13 * s))
    keep = shown[b.triangles].all(axis=1)
    m.add(Net("skin", p, b.triangles, b.weights, tint, layer=0, counts=(count, 420, 64)).kept(keep))
    eyes(m)
    ex, ez = m.eye
    ribbon(m, [(ex - 0.0175, ez + 0.0185), (ex - 0.006, ez + 0.0225), (ex + 0.008, ez + 0.0235), (ex + 0.022, ez + 0.0170)], [brows * 0.95, brows * 1.15, brows, brows * 0.35], 0xFFFFFF, "hair")
    ribbon(m, [(ex - 0.0150, ez + 0.0012), (ex - 0.007, ez + 0.0060), (ex + 0.004, ez + 0.0070), (ex + 0.0135, ez + 0.0040), (ex + 0.0185, ez + 0.0010)], [0.0008, 0.0018, 0.0022, 0.0022, 0.0010] if not makeup else [0.0012, 0.0026, 0.0032, 0.0034, 0.0016], 0x1C120E, "own", 0.0006)


def glasses(m, colour=0x241E1B):
    hd, h = m.head, m.head.h
    ex, ez = m.eye
    front = hd.local(np.array(m.skin_tree.ray_cast(hd.at(ex, -0.2, ez + 0.012).tolist(), (0, 1, 0))[0])[None])[0][1] - 0.012
    ring = lambda p: np.abs(np.hypot((np.abs(hd.local(p)[:, 0]) - ex) / 1.15, hd.local(p)[:, 2] - ez + 0.003) - 0.0200) * h - 0.0013 * h
    frame = both(0.001, ring, lambda p: np.abs(hd.local(p)[:, 1] - front) * h - 0.0016 * h)
    bridge = bone(hd.at(-0.012, front, ez + 0.003), hd.at(0.012, front, ez + 0.003), 0.0014 * h, 0.0014 * h)
    arms = mirrored(chain([hd.at(ex + 0.0225, front, ez + 0.004), hd.at(0.0745, front + 0.020, ez + 0.004), hd.at(0.0790, 0.012, ez + 0.004)], [0.0015 * h] * 3, 0.001))
    zone = tuple(hd.at(-0.09, front - 0.01, ez - 0.03)), tuple(hd.at(0.09, 0.03, ez + 0.03))
    m.wear(blend(0.001, frame, bridge, arms), "own", zone, 520, colour, size=0.0015 * h, follow=m.fixed("head"), mid=0, far=0)


def hair(m, field, count=900, far=44, size=0.0055, shade=0xFFFFFF, finish="hair", low=None, layer=7, fall=False, mid=None):
    hd = m.head
    zone = hd.box if low is None else ((*hd.box[0][:2], low), hd.box[1])
    if finish == "hair" and shade == 0xFFFFFF:
        # Strands catch the light and lose it.
        def shade(p):
            q = hd.local(p)
            wave = np.sin(hd.turn(q) * 0.9 + 3 * np.sin(q[:, 2] * 40)) * np.sin(hd.turn(q) * 0.37 + 1)
            return np.clip(1.0 + 0.16 * wave, 0.7, 1.2)[:, None] * np.ones(3)
    follow = m.fixed("head")
    if fall:
        # Long hair lies on the back, and does not turn with the head.
        def follow(p):
            q = hd.local(p)[:, 2]
            out = np.zeros((len(p), 21))
            top = step(-0.10, 0.02, q)
            out[:, bone_of("head")], out[:, bone_of("neck")] = top, (1 - top) * step(-0.24, -0.08, q)
            out[:, bone_of("chest")] = 1 - out.sum(axis=1)
            return out
    m.wear(field, finish, zone, count, shade, size=size * hd.h, follow=follow, layer=layer, mid=mid, far=far)


NAPE = ((0, 0.186), (28, 0.182), (50, 0.160), (72, 0.108), (84, 0.080), (100, 0.088), (118, 0.060), (180, 0.034))
# Tucked behind the ears, for hair that is tied back.
TIED = ((0, 0.188), (30, 0.180), (55, 0.150), (78, 0.112), (100, 0.092), (125, 0.052), (180, 0.030))


def short_hair(m, sweep=1):
    hd = m.head
    sides = lambda q: 0.0065 + 0.0155 * step(0.130, 0.205, q[:, 2]) + 0.002 * step(0.12, 0.02, q[:, 2])
    cap = hd.cap(sides, NAPE, flow="back")
    locks = [
        chain([hd.at(sweep * 0.034, -0.052, 0.214), hd.at(sweep * -0.004, -0.086, 0.213), hd.at(sweep * -0.036, -0.082, 0.190)], [0.022 * hd.h, 0.020 * hd.h, 0.010 * hd.h], 0.008),
        chain([hd.at(sweep * 0.046, -0.034, 0.208), hd.at(sweep * 0.050, -0.070, 0.196), hd.at(sweep * 0.050, -0.080, 0.176)], [0.020 * hd.h, 0.014 * hd.h, 0.006 * hd.h], 0.008),
        hd.ball((sweep * -0.016, -0.010, 0.222), (0.052, 0.070, 0.020)),
    ]
    hair(m, blend(0.010 * hd.h, cap, *locks))


def fringe_hair(m):
    """A soft cut that falls over the forehead."""
    hd = m.head
    line = ((0, 0.142), (24, 0.139), (44, 0.134), (60, 0.108), (74, 0.076), (90, 0.082), (118, 0.050), (180, 0.026))
    thick = lambda q: 0.013 + 0.013 * step(0.10, 0.20, q[:, 2])
    hair(m, hd.cap(thick, line, strands=0.0014))


def grey_crop(m):
    """What is left at the sides, combed over a high forehead."""
    hd = m.head
    line = ((0, 0.214), (30, 0.206), (52, 0.172), (72, 0.112), (84, 0.082), (100, 0.090), (118, 0.062), (180, 0.036))
    hair(m, hd.cap(lambda q: 0.0075 + 0.004 * step(0.16, 0.21, q[:, 2]), line, flow="back"), count=540)


def long_hair(m, down=0.20, parted=0.012, fringe=False):
    hd, h = m.head, m.head.h
    front = ((0, 0.140), (30, 0.136), (46, 0.128), (58, 0.090)) if fringe else ((0, 0.200), (20, 0.186), (42, 0.158), (58, 0.112))
    cap = hd.cap(lambda q: 0.012 + 0.008 * step(0.08, 0.18, q[:, 2]), (*front, (74, 0.050), (100, 0.020), (180, 0.0)), strands=0.0013)
    z = lambda v: hd.at(0, 0, v)[2]
    back = hd.middle[1]
    lie = lambda v, deep: max(m.top.points[(np.abs(m.top.points[:, 0]) < 0.07 * h) & (np.abs(m.top.points[:, 2] - z(v)) < 0.045 * h)][:, 1].max(initial=-1) + (deep + 0.004) * h, back + 0.05 * h)
    rows = [(z(0.170), 0.078 * h, 0.052 * h, back + 0.040 * h), (z(0.08), 0.089 * h, 0.050 * h, back + 0.048 * h), (z(0.0), 0.094 * h, 0.044 * h, 0.5 * (back + 0.058 * h) + 0.5 * lie(-0.055, 0.030)),
            (z(-0.055), 0.097 * h, 0.036 * h, lie(-0.055, 0.036)), (z(-0.10), 0.098 * h, 0.032 * h, lie(-0.10, 0.032)), (z(-down), 0.066 * h, 0.012 * h, lie(-down, 0.016))]
    fall = grown(loft(rows, 2.2, 0.010), lambda p: 0.0022 * h * np.sin(p[:, 0] / h * 190 + 2 * np.sin(p[:, 2] * 30)))
    locks = mirrored(chain([hd.at(0.064, -0.034, 0.165), hd.at(0.084, -0.022, 0.085), hd.at(0.086, -0.022, 0.0), hd.at(0.082, -0.050, -0.080), hd.at(0.074, -0.074, -0.80 * down)],
                           [0.013 * h, 0.019 * h, 0.020 * h, 0.017 * h, 0.007 * h], 0.010))
    hair(m, blend(0.014 * h, cap, fall, locks), count=930, far=60, low=z(-down) - 0.03, fall=True)


def bob(m, fringe=True):
    hd, h = m.head, m.head.h
    front = ((0, 0.141), (30, 0.138), (44, 0.130), (54, 0.080), (62, 0.026)) if fringe else ((0, 0.200), (20, 0.186), (40, 0.154), (54, 0.088), (62, 0.026))
    thick = lambda q: 0.014 + 0.010 * step(0.10, 0.18, q[:, 2]) + 0.014 * step(0.11, 0.04, q[:, 2])
    cap = hd.cap(thick, (*front, (100, 0.012), (180, 0.002)), strands=0.0013)
    z = lambda v: hd.at(0, 0, v)[2]
    back = hd.middle[1]
    rows = [(z(0.140), 0.082 * h, 0.082 * h, back + 0.018 * h), (z(0.070), 0.092 * h, 0.082 * h, back + 0.022 * h), (z(0.018), 0.088 * h, 0.076 * h, back + 0.022 * h)]
    skirt = without(0.012 * h, loft(rows, 2.2, 0.012), where(lambda x, y, z_: np.maximum(y - hd.middle[1] + 0.030 * h, np.abs(x) - 0.072 * h)), hd.ball((0, -0.07, 0.05), (0.068, 0.085, 0.11)))
    hair(m, blend(0.012 * h, cap, skirt), count=810, far=56)


def ponytail(m, high=0.165):
    hd, h = m.head, m.head.h
    cap = hd.cap(lambda q: 0.0085 + 0.006 * step(0.13, 0.2, q[:, 2]), TIED, flow="back")
    tail = chain([hd.at(0, 0.088, high), hd.at(0, 0.130, high - 0.008), hd.at(0, 0.150, high - 0.060), hd.at(0, 0.142, high - 0.140), hd.at(0, 0.120, high - 0.205)],
                 [0.014 * h, 0.021 * h, 0.028 * h, 0.022 * h, 0.006 * h], 0.012)
    loose = mirrored(chain([hd.at(0.052, -0.066, 0.172), hd.at(0.074, -0.042, 0.120), hd.at(0.078, -0.034, 0.066)], [0.009 * h, 0.007 * h, 0.003 * h], 0.004))
    hair(m, blend(0.008 * h, cap, tail, loose), count=840, far=60)
    band = hd.ball((0, 0.107, high), (0.019, 0.010, 0.019))
    hair(m, band, count=54, far=0, finish="own", shade=0xB4423C)


def bun(m):
    hd, h = m.head, m.head.h
    cap = hd.cap(lambda q: 0.0085 + 0.007 * step(0.13, 0.2, q[:, 2]), TIED, flow="back")
    knot = grown(hd.ball((0, 0.108, 0.150), (0.037, 0.031, 0.034)), lambda p: 0.002 * h * np.sin(p[:, 2] / h * 260))
    hair(m, blend(0.008 * h, cap, knot), count=720, far=56)


def curls(m):
    """The short permanent wave of a grandmother."""
    hd = m.head

    def thick(q):
        return 0.020 + 0.010 * step(0.10, 0.2, q[:, 2]) + 0.0045 * np.sin(q[:, 0] * 150) * np.sin(q[:, 1] * 150 + 1) * np.sin(q[:, 2] * 150)

    line = ((0, 0.176), (30, 0.170), (50, 0.146), (68, 0.098), (90, 0.066), (118, 0.040), (180, 0.022))
    hair(m, hd.cap(thick, line, strands=0.0), count=840, far=52)


def pigtails(m):
    hd, h = m.head, m.head.h
    cap = hd.cap(lambda q: 0.010 + 0.006 * step(0.13, 0.2, q[:, 2]), ((0, 0.143), (28, 0.140), (46, 0.130), (62, 0.100), (100, 0.090), (125, 0.052), (180, 0.030)), strands=0.0013)
    tails = mirrored(chain([hd.at(0.074, 0.040, 0.128), hd.at(0.104, 0.050, 0.110), hd.at(0.112, 0.046, 0.050), hd.at(0.104, 0.030, -0.020)], [0.012 * h, 0.021 * h, 0.022 * h, 0.006 * h], 0.010))
    hair(m, blend(0.006 * h, cap, tails), count=840, far=60)
    hair(m, mirrored(hd.ball((0.087, 0.045, 0.122), (0.009, 0.015, 0.015))), count=72, far=0, finish="own", shade=0xE26A72)


def baseball_cap(m, colour=0x2B3A55, finish="own"):
    hd, h = m.head, m.head.h
    line = ((0, 0.166), (60, 0.160), (120, 0.148), (180, 0.140))
    crown = hd.cap(lambda q: 0.0165 + 0.006 * step(0.16, 0.24, q[:, 2]), line, strands=0.0)
    peak = both(0.004, hd.ball((0, -0.112, 0.150), (0.066, 0.078, 0.026)), grown(lambda p: -hd.ball((0, -0.112, 0.143), (0.074, 0.088, 0.027))(p), 0), above(hd.at(0, 0, 0.150)[2]))
    hair(m, blend(0.004, crown, peak), count=570, far=44, finish=finish, shade=colour, size=0.005)
    # What shows of the hair under it.
    hair(m, hd.cap(0.0075, ((0, 0.23), (60, 0.20), (70, 0.112), (84, 0.080), (100, 0.090), (118, 0.060), (180, 0.034)), flow="back"), count=255, far=20)


def flat_cap(m, colour=0x6A6256):
    hd, h = m.head, m.head.h
    line = ((0, 0.172), (60, 0.166), (120, 0.150), (180, 0.136))
    crown = hd.cap(lambda q: 0.021 - 0.005 * step(0.18, 0.24, q[:, 2]), line, strands=0.0)
    wide = hd.ball((0, -0.012, 0.196), (0.094, 0.116, 0.032))
    peak = hd.ball((0, -0.112, 0.176), (0.058, 0.034, 0.009))
    hair(m, blend(0.014 * h, crown, wide, peak), count=510, far=40, finish="own", shade=colour)


def helmet(m, colour=0xF0B323):
    """A builder's."""
    hd, h = m.head, m.head.h
    crown = hd.cap(lambda q: 0.026, ((0, 0.158), (180, 0.146)), strands=0.0)
    rim = both(0.003, hd.ball((0, -0.004, 0.158), (0.116, 0.146, 0.024)), above(hd.at(0, 0, 0.150)[2]))
    ridge = both(0.003, hd.cap(lambda q: 0.034, ((0, 0.158), (180, 0.158)), strands=0.0), lambda p: np.abs(p[:, 0]) - 0.018 * h)
    hair(m, blend(0.006, crown, rim, ridge), count=630, far=44, finish="own", shade=colour)
    hair(m, hd.cap(0.0075, ((0, 0.23), (60, 0.20), (70, 0.112), (84, 0.080), (100, 0.090), (118, 0.060), (180, 0.034)), flow="back"), count=225, far=0)


def sun_hat(m, colour=0xE4D3AE, ribbon=0x7A4B3A):
    hd, h = m.head, m.head.h
    thick = 0.0055
    crown = hd.cap(lambda q: 0.026, ((0, 0.164), (180, 0.156)), strands=0.0)
    wide = where(lambda x, y, z: np.maximum(np.hypot(x, y - hd.middle[1] - 0.006 * h) - 0.165 * h, np.abs(z - hd.at(0, 0, 0.166)[2] + 0.30 * np.maximum(np.hypot(x, y - hd.middle[1]) - 0.09 * h, 0)) - thick * h))
    zone = (tuple(hd.at(-0.20, -0.20, 0.10)), tuple(hd.at(0.20, 0.20, 0.27)))
    m.wear(blend(0.010 * h, crown, wide), "own", zone, 700, colour, size=0.0062 * h, follow=m.fixed("head"), layer=8, far=40)
    m.wear(laid(crown, 0.0065 * h, where(lambda x, y, z: np.abs(z - hd.at(0, 0, 0.180)[2]) - 0.011 * h)), "own", zone, 90, ribbon, size=0.005 * h, follow=m.fixed("head"), layer=8.1, far=0)


# Skin and shoes


ARMS = [f"{n}_{side}" for n in ("upperarm", "forearm", "hand") for side in "lr"]
LEGS = [f"{n}_{side}" for n in ("thigh", "shin", "foot", "toe") for side in "lr"]


def arms(m, start=1.8, count=None):
    """Hands and what shows of the arms, from 1 at the elbow or 2 at the wrist."""
    b = m.body
    a, e, w = (b.joint(f"{n}_l")[2] for n in ("upperarm", "forearm", "hand"))
    top = a + (e - a) * start if start <= 1 else e + (w - e) * (start - 1)
    keep = ((b.share(*ARMS) > 0.5) & (b.points[:, 2] < top))[b.triangles].all(axis=1)
    # Knuckles a little redder than the rest.
    tips = step(w - 0.05 * m.s, w - 0.17 * m.s, b.points[:, 2])
    tint = 1 - tips[:, None] * np.array([0.02, 0.10, 0.11])
    count = count or (820 if start > 1.5 else 1050)
    m.add(Net("skin", b.points, b.triangles, b.weights, tint, layer=0, counts=(count, 210, 40)).kept(keep))


def legs(m, top, colour=None, finish="skin", count=620, sock=None, white=0xF4F2EC):
    """Legs up to a height, bare or in tights, and in socks up to another."""
    b = m.body
    keep = (b.share(*LEGS) > 0.3)[b.triangles].all(axis=1)
    tint = None if colour is None else np.tile(linear(colour), (len(b.points), 1))
    all_ = Net(finish, b.points, b.triangles, b.weights, tint, layer=0, counts=(count, 170, 50)).kept(keep)
    all_ = all_.clipped(all_.points[:, 2] - top)
    if sock is not None:
        foot = all_.clipped(all_.points[:, 2] - sock)
        all_ = all_.clipped(sock - all_.points[:, 2])
        foot.points = foot.points + foot.normals * 0.0025
        ribs = 1 - 0.10 * step(sock - 0.030 * m.s, sock - 0.024 * m.s, foot.points[:, 2])
        foot.finish, foot.tint, foot.counts = "own", linear(white) * ribs[:, None], (count // 2, 90, 30)
        m.add(foot)
    return m.add(all_)


def shoes(m, upper=0xF0EEE8, sole=0xF7F5F0, kind="sneaker"):
    """Shoes on the shape of the feet."""
    b, s = m.body, m.s
    x, y0, z0 = b.joint("foot_l")
    part = b.share("foot_l", "toe_l", "shin_l") > 0.8
    foot = b.points[part & (b.points[:, 2] < z0 + 0.012 * s)]
    toe, heel, low = foot[:, 1].min(), foot[:, 1].max(), foot[:, 2].min()
    k = (heel - toe) / 0.262
    ball_y = b.joint("toe_l")[1]
    n = 380
    t = (np.arange(n) + 0.5) / n
    a, r = np.pi * (3 - np.sqrt(5)) * np.arange(n), np.sqrt(1 - (1 - 2 * t) ** 2)
    ways = np.column_stack([r * np.cos(a), r * np.sin(a), 1 - 2 * t])
    fits = lambda points, ways: (lambda reach: lambda p: (p @ ways.T - reach).max(axis=1))((points @ ways.T).max(axis=0))
    grow, high = {"sneaker": (0.006, 0.088), "leather": (0.004, 0.092), "boot": (0.004, 0.225), "heel": (0.0025, 0.0), "flat": (0.003, 0.0)}[kind]
    # A front and a back part, so that the instep slopes.
    fore, rear = foot[foot[:, 1] < ball_y + 0.030 * k], foot[foot[:, 1] > ball_y - 0.004 * k]
    last = blend(0.030 * k, fits(fore, ways), fits(rear, ways))
    toes = fore[fore[:, 1] < toe + 0.05 * k]
    tip = np.array([toes[:, 0].mean(), toe + (0.018 if kind != "leather" else 0.010) * k, low + 0.018 * k])
    body = grown(blend(0.022 * k, last, ball(tip, np.array([0.032, 0.030, 0.020]) * k)), grow * k)
    if high:
        shaft = [b.joint("foot_l") + np.array([0, 0.006, -0.02]) * k, np.array([x, y0 + 0.012 * k, high * k])]
        if kind == "boot":
            shaft[1] = b.joint("foot_l") + (b.joint("shin_l") - b.joint("foot_l")) * 0.33 + np.array([0, 0.012, 0]) * k
        body = blend(0.030 * k, body, bone(*shaft, 0.043 * k, (0.056 if kind == "boot" else 0.046) * k))
        parts = [body, below(shaft[1][2])]
    else:
        # Low round the foot, and over the toes.
        rim = lambda p: low + (0.034 + 0.030 * step(ball_y + 0.012 * k, ball_y - 0.022 * k, p[:, 1]) + 0.016 * step(y0, heel, p[:, 1])) * k
        parts = [body, lambda p: p[:, 2] - rim(p) - (0.25 * np.maximum(y0 - p[:, 1], 0) if kind == "heel" else 0)]
        shaft = [None, np.array([0, 0, low + 0.09 * k])]
    parts.append(above(max(low - 0.012 * k, 0.004)))
    wide = np.abs(foot[:, 0] - x).max() + 0.03 * k
    zone = (-x - wide, toe - 0.04 * k, -0.01), (x + wide, heel + 0.05 * k, shaft[1][2] + 0.02 * k)

    def follow(p):
        # The ball of the foot bends.
        front = step(ball_y + 0.020 * k, ball_y - 0.020 * k, p[:, 1])[:, None]
        out = m.sided("foot")(p) * (1 - front) + m.sided("toe")(p) * front
        shin = step(z0 - 0.01 * s, z0 + 0.05 * s, p[:, 2])[:, None]
        return out * (1 - shin) + m.sided("shin")(p) * shin

    top_ = linear(upper)
    crease = lambda p: top_ * (1 - 0.20 * np.exp(-(((p[:, 1] - ball_y) / (0.010 * k)) ** 2)))[:, None]
    m.wear(mirrored(both(0.003, *parts)), "own", zone, 640 if kind != "boot" else 760, crease, size=0.0066 * k, follow=follow, layer=1, far=44, mid=150)
    m.nets[-1].high, m.nets[-1].whole = shaft[1][2], True
    flat = np.column_stack([AROUND_, np.zeros(len(AROUND_))])
    around = lambda points: fits(points, flat)
    print_ = grown(blend(0.03 * k, around(fore), around(rear), ball((tip[0], tip[1], 0), np.array([0.032, 0.030, 9.0]) * k)), (0.005 if kind == "sneaker" else 0.004) * k)
    tall = max(low + (0.006 if kind == "sneaker" else 0.002) * k, 0.012)
    ground = both(0.003, print_, below(tall), above(0.0005))
    if kind == "heel":
        # A thin sole that follows the arch, and the heel.
        under = both(0.002, grown(body, 0.003 * k), above(0.0005), lambda p: p[:, 2] - low - 0.004 * k - 0.50 * np.maximum(p[:, 1] - ball_y, 0))
        lift = foot[foot[:, 1] > heel - 0.03 * k][:, 2].min()
        spike = both(0.002, ball((x + 0.1 * (heel - y0), heel - 0.022 * k, 0), np.array([0.017, 0.017, 0.6]) * k), below(lift + 0.004 * k), above(0.0005))
        ground = lambda p: np.minimum(under(p), spike(p))
    if kind != "heel":
        slab(m, print_, (x, (toe + heel) / 2), tall, sole, follow)
        return
    m.wear(mirrored(ground), "own", zone, 260, sole, size=0.0045 * k, follow=follow, layer=1.1, mid=70, far=0)
    m.nets[-1].whole = True


def slab(m, outline, middle, tall, colour, follow, n=26):
    """A flat sole for each foot, with an edge as clean as a cut."""
    a = (np.arange(n) + 0.5) / n * 2 * np.pi
    way = np.column_stack([np.sin(a), np.cos(a)])
    near, far = np.zeros(n), np.full(n, 0.25)
    for _ in range(24):
        half = (near + far) / 2
        inside = outline(np.column_stack([np.array(middle) + way * half[:, None], np.full(n, 0.01)])) < 0
        near, far = np.where(inside, half, near), np.where(inside, far, half)
    ring = np.array(middle) + way * near[:, None]
    out = way / np.linalg.norm(way, axis=1)[:, None]
    p, q, tris = [], [], []
    at = lambda z, inward=0.0: np.column_stack([ring - out * inward, np.full(n, z)])
    side = np.column_stack([out, np.zeros(n)])
    # The edge, then the ledge round the shoe, then what is seen as the heel lifts.
    for points, normals in ((at(0.0005), side), (at(tall), side), (at(tall), np.tile([0, 0, 1.0], (n, 1))), (at(tall, 0.012), np.tile([0, 0, 1.0], (n, 1))), (at(0.0005), np.tile([0, 0, -1.0], (n, 1)))):
        p.append(points)
        q.append(normals)
    k = np.arange(n)
    j = (k + 1) % n
    # `a` runs from the back over the outside, which is clockwise from above.
    for low, high in ((0, n), (2 * n, 3 * n)):
        tris += [np.column_stack([low + j, low + k, high + k]), np.column_stack([low + j, high + k, high + j])]
    b = 4 * n
    pairs = [(b + i, b + n - 1 - i) for i in range(n // 2)]
    for (r0, l0), (r1, l1) in zip(pairs[:-1], pairs[1:]):
        tris.append(np.array([[r0, l0, l1], [r0, l1, r1]]))
    p, q, tris = np.concatenate(p), np.concatenate(q), np.concatenate(tris)
    flat = np.cross(p[tris[:, 1]] - p[tris[:, 0]], p[tris[:, 2]] - p[tris[:, 0]])
    wrong = (flat * q[tris[:, 0]]).sum(axis=1) < 0
    tris[wrong] = tris[wrong][:, ::-1]
    m_ = np.array([-1.0, 1, 1])
    points, normals = np.concatenate([p, p * m_]), np.concatenate([q, q * m_])
    tris = np.concatenate([tris, tris[:, ::-1] + len(p)])
    net = Net("own", points, tris, follow(points), np.tile(linear(colour), (len(points), 1)), normals, layer=1.1, counts=(len(tris), 90, 24))
    net.whole = True
    m.add(net)


# Clothes


def sew(m, field, cut, box, pins, finish, layer, counts, colour=0xFFFFFF, thick=0.004, over=(), tail=None, pitch=0.012, lip=0.008, tint=None, still=False, after=None, **cloth):
    """Cut a garment around the body with its arms away, and let it fall."""
    fit, s = m.fit, m.s
    rest, quads = skin(field, *box, pitch * max(s, 0.86))
    rest, quads = snapped(rest, quads, cut(rest))
    tris = split(quads)
    # Splinters that hang on nothing would fall off.
    p = rest if still else drape(fit, rest, quads, pins(rest), thick=thick * s, **cloth)
    p = smoothed(p, tris)
    if after:
        from tailor import corners_normals

        p = after(p, corners_normals(p, tris), rest)
    for inner, gap in over:
        p = pushed(p, inner, gap * s)
    net = Net(finish, p, tris, fit.weights(rest), rest=rest, layer=layer, cover=True, counts=counts, lip=lip * s)
    # Bones pull at cloth from further off than at skin.
    net.weights = spread(net.weights, tris, 28)
    move = lambda a, b, share=1.0: net.weights.__setitem__((slice(None), bone_of(b)), net.weights[:, bone_of(b)] + net.weights[:, bone_of(a)] * share)
    for side in "lr":
        for a, b in ((f"hand_{side}", f"forearm_{side}"), (f"toe_{side}", f"shin_{side}"), (f"foot_{side}", f"shin_{side}")):
            move(a, b)
            net.weights[:, bone_of(a)] = 0
    move("head", "neck")
    net.weights[:, bone_of("head")] = 0
    if tail:
        net.weights = tail(rest, net.weights)
    net.weights /= net.weights.sum(axis=1, keepdims=True)
    folds = hollows(p, tris, net.normals)
    base = colour(rest) if callable(colour) else np.tile(linear(colour), (len(p), 1))
    net.tint = base * np.where(folds > 0, 1 - 0.30 * folds, 1 - 0.07 * folds)[:, None]
    return m.add(net)


def hang(m, top, hem, most):
    """A skirt goes `most` as far as the thighs at its hem, one side after the other."""

    def f(p, w):
        s = m.s
        down = step(top, hem, p[:, 2])
        t = most * down
        left = step(-0.10 * s, 0.10 * s, p[:, 0])
        out = np.zeros_like(w)
        out[:, bone_of("pelvis")] = 1 - t
        out[:, bone_of("thigh_l")], out[:, bone_of("thigh_r")] = t * left, t * (1 - left)
        on = step(top + 0.06 * s, top - 0.02 * s, p[:, 2])[:, None]
        arm = w[:, [bone_of(n) for n in ARMS]].sum(axis=1)[:, None]
        on = on * (arm < 0.5)
        return w * (1 - on) + out * on

    return f


def quilted(m, deep, pitch=0.085):
    """Seams that go round, with down between them."""
    fit, s = m.fit, m.s
    a, e = fit.away.joint("upperarm_l"), fit.away.joint("forearm_l")
    way = (e - a) / np.linalg.norm(e - a)

    def f(p, n, rest):
        q = flip(rest)
        along = np.where((q - a) @ way > 0.03 * s, (q - a) @ way, rest[:, 2])
        return p + n * (deep * s * (np.sqrt(np.abs(np.sin(along * np.pi / (pitch * s)))) - 0.5))[:, None]

    return f


def throat(m):
    """The middle and the half widths of the foot of the neck."""
    b, s = m.body, m.s
    z = m.fit.neck[2] + 0.035 * s
    neck = b.points[(b.share("neck") > 0.5) & (np.abs(b.points[:, 2] - z) < 0.02 * s)]
    low, high = neck.min(axis=0), neck.max(axis=0)
    return (low[1] + high[1]) / 2, (high[0] - low[0]) / 2, (high[1] - low[1]) / 2


def neckline(m, gap=0.012, deep=0.0):
    """Zero along the edge of a collarless neck, and above zero inside. `gap` is
    the way from the neck, and `deep` how much further down it goes in front."""
    y0, rx, ry = throat(m)
    s = m.s
    r = max(rx, 0.86 * ry) + gap * s
    low = m.fit.neck[2] - (0.050 + 1.2 * deep) * s

    def f(p):
        y = p[:, 1] - y0 - 0.006 * s
        y = np.where(y < 0, y * r / (r + deep * s), y)
        near = r - np.hypot(p[:, 0], y)
        # Cloth does not climb the neck.
        up = p[:, 2] - m.fit.neck[2] - 0.020 * s - 0.45 * (p[:, 1] - y0)
        # Behind, it reaches up to the nape.
        nape = low + (m.fit.neck[2] + 0.012 * s - low) * step(-0.030 * s, 0.020 * s, p[:, 1] - y0)
        return np.where(np.abs(p[:, 0]) < 0.14 * s, np.minimum(np.maximum(near, up), p[:, 2] - nape), -1.0)

    return f


def opening(m, low, wide=0.30):
    """A pointed gap in the front of a jacket. Below zero inside."""
    y0 = m.fit.neck[1]
    return where(lambda x, y, z: np.maximum.reduce([y - y0, low - z, np.abs(x) - wide * np.maximum(z - low, 0)]))


def top(m, ease=0.016, sleeve=0.62, arm=(0.018, 0.026), low=0.02, neck=0.012, scoop=0.0, hang_=0.12, flare=0.0, waves=0, deep=0.0, open_=None, finish="top", layer=3, count=1700,
        colour=0xFFFFFF, thick=0.007, over=(), skirt=None, most=0.92, rib=True, quilt=0.0, waist=0.0, **cloth):
    """A shirt, jumper, jacket, dress or coat. `sleeve` counts joints and `low` is
    metres below the hips. `skirt` is the height of the hem of a dress."""
    fit, s = m.fit, m.s
    hem = fit.hip - low * s if skirt is None else skirt
    z = fit.neck[2]
    chest = fit.shoulder[2] - 0.13 * s
    middle = fit.hip + 0.17 * s
    loose = lambda h: (ease - waist * np.exp(-(((h - middle) / (0.075 * s)) ** 2))) * s
    trunk = fit.trunk(hem - 0.05, z + 0.08 * s).eased(loose).hung(hang_, start=chest)
    if flare:
        trunk = trunk.flared(middle if skirt is None else middle - 0.02 * s, hem, flare * s, waves, deep * s)
    f = lambda p: np.maximum(trunk.field(p), p[:, 2] - z - 0.07 * s)
    line = neckline(m, neck, scoop)
    cuts = [lambda p: hem - p[:, 2], line]
    if open_ is not None:
        cuts.append(lambda p: -open_(p))
    if sleeve:
        tube, cuff = fit.sleeve(lambda u: (arm[0] + (arm[1] - arm[0]) * min(u, sleeve) / sleeve) * s, sleeve)
        f = blend(0.05 * s, f, both(0.004, tube, lambda p: 0.10 * s - np.abs(p[:, 0])))
        cuts.append(cuff)
    else:
        edge = fit.shoulder[0] * 0.93
        cuts.append(lambda p: np.where(p[:, 2] > chest - 0.03 * s, np.abs(p[:, 0]) - edge, -1.0))
    wide = 0.62 * s if sleeve else 0.30 * s
    box = (-wide, -0.42 * s, hem - 0.03), (wide, 0.42 * s, z + 0.10 * s)
    pins = lambda p: np.where(line(p) > -0.014 * s, 1.0, 0.0)
    tail = hang(m, fit.hip + 0.03 * s, hem, most) if skirt is not None or low > 0.06 else None
    net = sew(m, f, lambda p: np.maximum.reduce([c(p) for c in cuts]), box, pins, finish, layer, (count, round(count * 0.26), round(count * 0.062)), colour, thick, over, tail,
              after=quilted(m, quilt) if quilt else None, **cloth)
    net.hem, net.line = hem, line
    if sleeve:
        net.cuff = cuff
    m.top = net
    if rib:
        m.patch(net, lambda p: -0.017 * s - line(p), 0.0025 * s, finish, 0xD9D9D9, 110)
    return net


def cuffs(m, net, broad=0.02, finish="top", colour=0xDCDCDC, hem=False):
    """Bands at the ends of the sleeves, and round the hem if asked."""
    s = m.s
    m.patch(net, lambda p: -broad * s - net.cuff(p), 0.003 * s, finish, colour, 130)
    if hem:
        m.patch(net, lambda p: p[:, 2] - net.hem - broad * 1.2 * s, 0.003 * s, finish, colour, 120)


def trousers(m, cut="straight", low=0.030, finish="bottom", colour=0xFFFFFF, count=1350, waist=0.115, turn_up=None, layer=2):
    fit, s = m.fit, m.s
    ease, hem_ease, slope = {"slim": (0.006, 0, 0.20), "straight": (0.010, 0, 0.105), "wide": (0.014, 0.036, 0.03), "skin": (0.0025, 0, 9.0), "short": (0.010, 0.020, 0.02)}[cut]
    hem = low * s if low < 0.3 else low
    high = fit.hip + waist * s
    c = fit.crotch
    leg = fit.leg(hem - 0.05, c + 0.10 * s).eased(ease * s).hung(slope, start=c - 0.02)
    if hem_ease > ease:
        leg = leg.flared(c - 0.05 * s, hem, (hem_ease - ease) * s)
    seat = fit.trunk(c - 0.04 * s, high + 0.05).eased(max(ease, 0.005) * 0.7 * s)
    gap = 0.004 * s
    tubes = lambda p: np.maximum.reduce([leg.field(flip(p)), gap - np.abs(p[:, 0]), p[:, 2] - c - 0.05 * s])
    hips = lambda p: np.maximum(seat.field(p), c - 0.010 * s - p[:, 2])
    box = (-0.36 * s, -0.32 * s, hem - 0.03), (0.36 * s, 0.32 * s, high + 0.03)
    feet = [n for n in m.nets if hasattr(n, "high")]

    def clear(p, n, rest):
        # Over the shoe, and not through it.
        for shoe in feet:
            for _ in range(3):
                d = shoe.field(p) - 0.004 * s
                way = slope_(shoe.field, p) * [1, 1, 0]
                size = np.maximum(np.linalg.norm(way, axis=1), 0.3)[:, None]
                p = p + np.where(d < 0, -d, 0)[:, None] * way / size
        return p

    net = sew(m, blend(0.03 * s, tubes, hips), lambda p: np.maximum(hem - p[:, 2], p[:, 2] - high), box, lambda p: np.where(p[:, 2] > high - 0.015 * s, 1.0, 0.0), finish, layer,
              (count, round(count * 0.26), round(count * 0.065)), colour, thick=0.0025, frames=32, after=clear, still=cut == "skin", stiff=15 if cut != "slim" else 25, bend=0.6)
    net.high, net.hem = None, hem
    del net.high
    m.trousers = net
    if turn_up is not None:
        m.patch(net, lambda p: p[:, 2] - hem - 0.030 * s, 0.004 * s, "own", turn_up, 120)
    return net


def slope_(field, p):
    from flesh import slope

    return slope(field, p, 0.002)


def tuck(m, net):
    """The end of a shirt goes inside what is worn round the waist."""
    s, outer = m.s, m.trousers
    high = outer.points[:, 2].max()
    # Sleeves hang lower than that.
    trunk = net.weights[:, [bone_of(n) for n in ARMS]].sum(axis=1) < 0.3
    for i in np.nonzero(trunk & (net.points[:, 2] < high + 0.012 * s))[0]:
        spot, n, _, _ = outer.tree.find_nearest(net.points[i].tolist(), 0.12)
        if spot is None:
            continue
        n = np.array(n) * [1, 1, 0]
        d = (net.points[i] - np.array(spot)) @ n
        # Cloth bulges a little above the waistband.
        want = -0.006 * s + 0.010 * s * step(high - 0.004 * s, high + 0.012 * s, net.points[i, 2:3])[0]
        if d > want:
            net.points[i] += n * (want - d)
    cut = net.clipped(np.where(trunk, high - 0.030 * s - net.points[:, 2], -1.0))
    net.points, net.tris, net.weights, net.tint, net.normals, net.rest = cut.points, cut.tris, cut.weights, cut.tint, cut.normals, cut.rest
    net.lip, net._tree = 0, None


def side_stripe(m, half):
    """A band down the outside of both legs."""
    spots = np.array([m.fit.away.joint(f"{n}_l") for n in ("thigh", "shin", "foot")])[::-1]

    def f(p):
        q = flip(p)
        x, y = (np.interp(q[:, 2], spots[:, 2], spots[:, k]) for k in (0, 1))
        return np.maximum(np.abs(q[:, 1] - y) - half * m.s, x + 0.012 * m.s - q[:, 0])

    return f


def belt(m, colour=0x2A211B, buckle=0xB9B4A6):
    z = m.fit.hip + 0.096 * m.s
    s = m.s
    m.patch(m.trousers, lambda p: np.abs(p[:, 2] - z) - 0.016 * s, 0.006 * s, "own", colour, 130)
    m.patch(m.trousers, strip(-0.018 * s, 0.018 * s, z - 0.014 * s, z + 0.014 * s), 0.010 * s, "own", buckle, 14)


def skirt(m, hem, flare=0.05, waves=8, deep=0.012, waist=0.13, finish="bottom", colour=0xFFFFFF, count=1200, ease=0.006, most=0.92, layer=2, over=(), **cloth):
    """From the waist to a height, wider toward its hem."""
    fit, s = m.fit, m.s
    high = fit.hip + waist * s
    tube = fit.trunk(hem - 0.05, high + 0.05).eased(ease * s).hung(0.02, start=fit.hip)
    tube = tube.flared(fit.hip + 0.06 * s, hem, flare * s, waves, deep * s)
    box = (-0.5 * s, -0.5 * s, hem - 0.03), (0.5 * s, 0.5 * s, high + 0.03)
    net = sew(m, tube.field, lambda p: np.maximum(hem - p[:, 2], p[:, 2] - high), box, lambda p: np.where(p[:, 2] > high - 0.03 * s, 1.0, 0.0), finish, layer,
              (count, round(count * 0.26), round(count * 0.07)), colour, over=over, tail=hang(m, fit.hip + 0.05 * s, hem, most), **{"thick": 0.003, "frames": 30, **cloth})
    net.hem = hem
    m.trousers = net
    return net


def shirt(m, low, colour=WHITE, tie=None, finish="own", ease=0.004, wide=0.30):
    """What shows of a shirt in an open jacket."""
    fit, s = m.fit, m.s
    trunk = fit.trunk(low - 0.05, fit.neck[2] + 0.08 * s).eased(ease * s)
    line = neckline(m, 0.004)
    f = lambda p: np.maximum(trunk.field(p), p[:, 2] - fit.neck[2] - 0.07 * s)
    cut = lambda p: np.maximum.reduce([low - 0.04 * s - p[:, 2], line(p), np.abs(p[:, 0]) - 0.125 * s, p[:, 1] - fit.neck[1] - 0.03 * s,
                                       np.abs(p[:, 0]) - wide * np.maximum(p[:, 2] - low, 0) - 0.034 * s])
    net = sew(m, f, cut, ((-0.2 * s, -0.3 * s, low - 0.08 * s), (0.2 * s, 0.2 * s, fit.neck[2] + 0.10 * s)), None, finish, 1, (330, 90, 16), colour, still=True, lip=0)
    # One also looks at it from the side, past the edge of the jacket.
    net.cover = net.whole = True
    collar(m, finish, colour)
    m.patch(net, lambda p: np.maximum(np.abs(p[:, 0]) - 0.0022 * s, p[:, 1]), 0.0015 * s, finish, dimmed(colour, 0.80), 20)
    if tie is not None:
        knot = fit.neck[2] - 0.040 * s
        wide = lambda z: (0.011 + 0.026 * step(knot, knot - 0.34 * s, z)) * s
        m.patch(net, where(lambda x, y, z: np.maximum.reduce([np.abs(x) - wide(z), z - knot, y])), 0.007 * s, "own", tie, 70, 24, 6)
        front = m.skin_tree.ray_cast((0, -0.5, knot + 0.008 * s), (0, 1, 0))[0]
        m.wear(ball((0, front[1] - 0.012 * s, knot + 0.006 * s), np.array([0.018, 0.013, 0.018]) * s), "own", ((-0.04 * s, front[1] - 0.05 * s, knot - 0.03 * s), (0.04 * s, front[1] + 0.03 * s, knot + 0.04 * s)), 60, tie, size=0.005 * s, follow=m.fixed("chest"), layer=5, mid=0, far=0)
    return net


def collar(m, finish="own", colour=WHITE, high=0.038, thick=0.009, gap=0.30, count=360, spread_=0.45, layer=3.5):
    """A collar that stands round the neck and opens in front."""
    s = m.s
    foot = m.fit.neck[2] + 0.012 * s
    y0, rx, ry = throat(m)
    r = max(rx, 0.86 * ry) + 0.004 * s
    slant = lambda p: p[:, 2] - 0.42 * (p[:, 1] - y0)
    ring = lambda p: np.abs(np.hypot(p[:, 0], (p[:, 1] - y0) * r / ry) - r - (0.007 * s + spread_ * (foot + high * s - slant(p)).clip(0))) - thick * 0.5 * s
    band = lambda p: np.maximum(foot - slant(p), slant(p) - foot - high * s)
    slit = lambda p: np.maximum(p[:, 1] - y0 + 0.02 * s, np.abs(p[:, 0]) - gap * np.maximum(slant(p) - foot, 0) - 0.003 * s)
    f = without(0.002 * s, both(0.003 * s, ring, band), slit)
    wide = r + 0.06 * s
    zone = (-wide, y0 - wide - 0.02 * s, foot - 0.09 * s), (wide, y0 + wide + 0.02 * s, foot + high * s + 0.07 * s)
    follow = lambda p: 0.5 * m.fixed("chest")(p) + 0.5 * m.fixed("neck")(p)
    m.wear(f, finish, zone, count, colour, size=0.0038 * s, follow=follow, layer=layer, mid=90, far=16)


def lapels(m, net, low, wide=0.30, broad=0.046, finish="top", colour=0xD8D8D8, notch=True):
    """The turned edges of an opening that `opening` cut."""
    s = m.s
    z1 = m.fit.neck[2] + 0.012 * s
    edge = lambda z: wide * np.maximum(z - low, 0)
    full = lambda z: broad * s * step(low, low + 0.18 * s, z) + 0.003 * s
    region = where(lambda x, y, z: np.maximum.reduce([np.abs(x) - edge(z) - full(z), low - z, z - z1, y - m.fit.neck[1]]))
    if notch:
        cut = z1 - 0.070 * s
        gap = where(lambda x, y, z: np.maximum(np.abs(z - cut - 0.35 * (np.abs(x) - edge(z))) - 0.004 * s, edge(z) + 0.024 * s - np.abs(x)))
        region = without(0.001, region, gap)
    m.patch(net, region, 0.007 * s, finish, colour, 260, 60, 0)


def front(m, net, z0, z1, width=0.004, colour=BLACK, lift=0.002, finish="own", at=0.0):
    """A zip or an edge down the front."""
    s, y0 = m.s, m.fit.neck[1]
    m.patch(net, where(lambda x, y, z: np.maximum.reduce([np.abs(x - at * s) - width * s, z0 - z, z - z1, y - y0])), lift * s, finish, colour, 50)


def buttons(m, net, places, colour=0x2A2320, size=0.0080):
    """Round buttons at `(x, z)`, on the front of a top."""
    y0 = m.fit.neck[1]
    for a, c in places:
        m.patch(net, where(lambda x, y, z: np.maximum(np.hypot(x - a, z - c) - size * m.s, y - y0)), 0.004 * m.s, "own", colour, 12)


def sash(m, net, z, colour, finish="own", broad=0.018, knot=True):
    """A belt of cloth over a coat or dress."""
    s = m.s
    arm = m.fit.shoulder[0] * 1.05
    m.patch(net, where(lambda x, y, z_: np.maximum(np.abs(z_ - z) - broad * s, np.abs(x) - arm)), 0.004 * s, finish, colour, 150, 40, 14)
    if knot:
        m.patch(net, strip(-0.020 * s, 0.020 * s, z - 0.024 * s, z + 0.024 * s), 0.009 * s, finish, dimmed(colour, 0.7), 20)


def vest(m, net, colour=0xF07A1E, band=0xE9ECE4):
    """A bright vest over a shirt, with strips that shine."""
    s, fit = m.s, m.fit
    line, gap = neckline(m, 0.040), opening(m, fit.shoulder[2] - 0.17 * s, 0.34)
    edge = fit.shoulder[0] * 0.98
    hem = net.hem - 0.002
    region = lambda p: np.maximum.reduce([line(p), -gap(p), np.abs(p[:, 0]) - edge])
    v = m.patch(net, region, 0.013 * s, "own", colour, 1050, 270, 74)
    v.cover, v.layer, v.lip = True, 4, 0.007 * s
    v.tint = v.tint / np.clip(v.tint.mean(axis=1, keepdims=True), 0.3, None) * linear(colour).mean() * np.clip(net_tint(net, v), 0.7, 1.05)
    for z in (hem + 0.10 * s, hem + 0.21 * s):
        m.patch(v, lambda p, z=z: np.abs(p[:, 2] - z) - 0.022 * s, 0.003 * s, "own", band, 150, 50, 18)
    m.patch(v, lambda p: np.maximum(np.abs(np.abs(p[:, 0]) - 0.105 * s) - 0.018 * s, hem + 0.21 * s - p[:, 2]), 0.003 * s, "own", band, 150, 40, 0)
    front(m, v, hem, fit.shoulder[2] - 0.17 * s, 0.004)
    return v


def net_tint(net, v):
    held, share = nearest(net.tree, net.points, net.tris, v.points)
    return (net.tint[held].mean(axis=2) * share).sum(axis=1)[:, None]


def hood(m, finish="top"):
    """A hood that lies on the back of the neck."""
    s = m.s
    x, y, z = m.fit.neck
    top_ = m.top
    points = [(0.0, y + 0.095 * s, z + 0.012 * s), (0.066 * s, y + 0.060 * s, z + 0.032 * s), (0.078 * s, y - 0.004 * s, z + 0.018 * s), (0.036 * s, y - 0.074 * s, z - 0.034 * s)]
    f = mirrored(chain(points, [0.036 * s, 0.031 * s, 0.022 * s, 0.011 * s], 0.014))
    zone = (-0.16 * s, y - 0.13 * s, z - 0.08 * s), (0.16 * s, y + 0.17 * s, z + 0.10 * s)
    m.wear(f, finish, zone, 420, 0xEDEDED, size=0.0080 * s, follow=m.fixed("chest"), layer=4, mid=110, far=26)


# Things to carry


def backpack(m, colour=0x39424E, trim=0x22272E, size=1.0):
    s, net = m.s, m.top
    z = m.fit.shoulder[2] - 0.150 * s
    near = net.points[(np.abs(net.points[:, 0]) < 0.10 * s) & (np.abs(net.points[:, 2] - z) < 0.15 * s)]
    y = near[:, 1].max() + 0.050 * s
    f = blend(0.02 * s, block((0, y, z), np.array([0.128, 0.062, 0.185]) * s * size, 0.045 * s), block((0, y + 0.050 * s, z - 0.065 * s), np.array([0.098, 0.034, 0.090]) * s * size, 0.028 * s))
    zone = (-0.18 * s, y - 0.09 * s, z - 0.23 * s), (0.18 * s, y + 0.13 * s, z + 0.23 * s)
    shade = lambda p: linear(colour) * (1 - 0.22 * step(0.02 * s, 0.0, np.abs(p[:, 2] - z - 0.075 * s) - 0.004 * s))[:, None]
    m.wear(f, "own", zone, 520, shade, size=0.0095 * s, follow=m.fixed("chest"), far=34)
    m.wear(laid(f, 0.003 * s, lambda p: np.abs(p[:, 2] - z - 0.075 * s * size) - 0.004 * s), "own", zone, 90, trim, size=0.006 * s, follow=m.fixed("chest"), layer=6.1, mid=0, far=0)
    y0, top_ = m.fit.neck[1], m.fit.shoulder[2]
    # Over the shoulder and down the chest, then under the arm to the foot of the bag.
    front = np.array([[0.094, -0.06], [0.096, -0.125], [0.122, -0.185], [0.175, -0.240]]) * s
    flank = np.array([[1.05, -0.215], [1.55, -0.262], [2.45, -0.300]]) * [0.155 * s, s]
    half = 0.0155 * s

    def along(q, line):
        near = np.full(len(q), 9.0)
        for a, b in zip(line[:-1], line[1:]):
            t = (((q - a) @ (b - a)) / ((b - a) @ (b - a))).clip(0, 1)[:, None]
            near = np.minimum(near, np.linalg.norm(q - a - (b - a) * t, axis=1))
        return near - half

    def bands(p):
        x, y, z_ = np.abs(p[:, 0]), p[:, 1] - y0 - 0.012 * s, p[:, 2] - top_
        over = np.maximum(np.abs(x - 0.094 * s) - half, -0.062 * s - z_)
        chest = np.maximum(along(np.column_stack([x, z_]), front), y)
        under = np.maximum(along(np.column_stack([np.arctan2(x, -y) * 0.155 * s, z_]), flank), z_ + 0.15 * s)
        return np.maximum(np.minimum.reduce([over, chest, under]), x - 0.185 * s)

    m.patch(net, bands, 0.007 * s, "own", trim, 420, 80, 0)


def shoulder_bag(m, colour=0x8A5A3C, side=-1):
    """A bag on the front of the hip, with its strap across the body."""
    s, net = m.s, m.top
    z = m.fit.hip + 0.050 * s
    near = net.points[(np.abs(net.points[:, 0] - side * 0.11 * s) < 0.05 * s) & (np.abs(net.points[:, 2] - z) < 0.06 * s)]
    at, turn = np.array([side * 0.120 * s, near[:, 1].min() - 0.022 * s, z]), (0, 0, side * 30)
    f = block(at, np.array([0.092, 0.028, 0.064]) * s, 0.018 * s, turn)
    flap = both(0.003, block(at + np.array([0, 0, 0.010 * s]), np.array([0.095, 0.032, 0.058]) * s, 0.018 * s, turn), above(z - 0.002 * s))
    zone = tuple(at - np.array([0.13, 0.10, 0.09]) * s), tuple(at + np.array([0.13, 0.11, 0.10]) * s)
    m.wear(f, "own", zone, 150, colour, size=0.009 * s, follow=m.fixed("pelvis"), far=16)
    m.wear(flap, "own", zone, 130, dimmed(colour, 0.80), size=0.009 * s, follow=m.fixed("pelvis"), layer=6.1, mid=36, far=0)
    # From the bag to the other shoulder.
    a, c = np.array([side * 0.175 * s, z + 0.04 * s]), np.array([-side * 0.070 * s, m.fit.neck[2]])
    way = (c - a) / np.linalg.norm(c - a)
    line = where(lambda x, y, z_: np.maximum(np.abs((x - a[0]) * way[1] - (z_ - a[1]) * way[0]) - 0.0085 * s, a[1] - 0.02 * s - z_))
    m.patch(net, line, 0.005 * s, "own", dimmed(colour, 0.7), 240, 60, 0)


def palm(m, side):
    """Where the fingers of a hand close, and the way the fingers point."""
    b = m.body
    name = "l" if side > 0 else "r"
    return (b.tail[f"middle_01_{name}"] * 0.6 + b.tail[f"middle_02_{name}"] * 0.4)


def held(m, field, zone, colour, side, count=160, far=14, size=0.007, mid=None, layer=6):
    m.wear(field, "own", zone, count, colour, size=size * m.s, follow=m.fixed("hand_l" if side > 0 else "hand_r"), layer=layer, mid=mid, far=far)


def briefcase(m, colour=0x2B211C, side=-1):
    s = m.s
    x, y, z = palm(m, side) + np.array([side * 0.012, 0, -0.004]) * s
    case = block((x, y, z - 0.150 * s), np.array([0.036, 0.170, 0.120]) * s, 0.016 * s)
    r = 0.0065 * s
    grip = blend(0.004, bone((x, y - 0.05 * s, z - 0.030 * s), (x, y - 0.045 * s, z), r, r), bone((x, y - 0.045 * s, z), (x, y + 0.045 * s, z), r * 1.15, r * 1.15), bone((x, y + 0.045 * s, z), (x, y + 0.05 * s, z - 0.030 * s), r, r))
    zone = (x - 0.06 * s, y - 0.22 * s, z - 0.32 * s), (x + 0.06 * s, y + 0.22 * s, z + 0.02 * s)
    held(m, case, zone, lambda p: linear(colour) * (1 - 0.35 * (np.abs(p[:, 2] - z + 0.075 * s) < 0.006 * s))[:, None], side, 190, 16, 0.010)
    held(m, grip, zone, dimmed(colour, 0.7), side, 80, 0, 0.0050, 0, 6.1)


def tote(m, colour=0xE6DDC8, side=-1, print_=0x3E5C4B):
    """A cloth bag in the hand, with its handles."""
    s = m.s
    x, y, z = palm(m, side) + np.array([side * 0.012, 0, -0.004]) * s
    long = min(0.40 * s, z - 0.16 * s)
    sack = loft([(z - long, 0.045 * s, 0.128 * s, y), (z - 0.72 * long, 0.056 * s, 0.134 * s, y), (z - 0.33 * long, 0.028 * s, 0.136 * s, y)], 3.0, 0.012 * s)
    sack_ = grown(lambda p: sack(p - np.array([x, 0, 0])), lambda p: 0.0014 * s * np.sin(p[:, 1] / s * 70 + 3 * np.sin(p[:, 2] / s * 18)))
    r = 0.0055 * s
    loops = blend(0.003, *(chain([(x + d * s, y - 0.06 * s, z - 0.34 * long), (x, y - 0.018 * s, z), (x, y + 0.018 * s, z), (x + d * s, y + 0.06 * s, z - 0.34 * long)], [r] * 4, 0.003) for d in (0.014, -0.014)))
    zone = (x - 0.08 * s, y - 0.17 * s, z - 0.44 * s), (x + 0.08 * s, y + 0.17 * s, z + 0.02 * s)
    held(m, sack_, zone, colour, side, 260, 18, 0.010)
    held(m, loops, zone, dimmed(colour, 0.85), side, 130, 0, 0.0050, 0, 6.1)
    mark = both(0.002, grown(sack_, 0.003 * s), where(lambda x_, y_, z_: np.maximum(np.hypot(y_ - y, z_ - z + 0.66 * long) - 0.050 * s, -side * (x_ - x))))
    held(m, mark, zone, print_, side, 50, 0, 0.008, 0, 6.2)


def phone(m, side=-1):
    """In the palm, with its screen to the face once the hand comes up."""
    s = m.s
    b = m.body
    name = "l" if side > 0 else "r"
    way = b.tail[f"middle_01_{name}"] - b.joint(f"hand_{name}")
    x, y, z = b.joint(f"hand_{name}") + way * 1.02 + np.array([-side * 0.026, 0, 0]) * s
    f = block((x, y, z), np.array([0.0050, 0.037, 0.075]) * s, 0.0035 * s)
    zone = (x - 0.03, y - 0.06, z - 0.1), (x + 0.03, y + 0.06, z + 0.1)
    held(m, f, zone, 0x15171A, side, 60, 0, 0.004, 0)
    shine = block((x - side * 0.0048 * s, y, z), np.array([0.0012, 0.033, 0.068]) * s, 0.0010 * s)
    held(m, shine, zone, 0xBFD6E8, side, 24, 0, 0.0018, 0, 6.1)
