"""Faces, hair, hands, clothes and things to carry. Each function puts pieces on a
`Person`. Heights in here are for a grown man of 1.76 m unless a joint is named,
and shrink with the body."""
import numpy as np

from flesh import (
    LEFT_ARM, LEFT_LEG, RIGHT_ARM, RIGHT_LEG, above, ball, below, blend, block, bone, both, chain, grown, linear, loft, mirrored,
    step, where, without,
)

WHITE, BLACK = 0xF1EFE9, 0x1B1B1D


def box(body, low, high, wide=0.36, deep=0.26):
    s = body.scale
    return (-wide * s, -deep * s, low), (wide * s, deep * s, high)


def strip(x0, x1, z0, z1, back=False):
    """What lies before the body, or behind it, between two sides and heights."""
    way = -1 if back else 1
    return where(lambda x, y, z: np.maximum.reduce([x0 - x, x - x1, z0 - z, z - z1, way * y]))


def laid(field, lift, region):
    """A thin patch that follows a surface."""
    return both(0.0025, grown(field, lift), region)


def sides(limb_left, along):
    """Follow a limb of either side."""
    return lambda p: (np.where(p[:, 0] > 0, limb_left, limb_left + 1), np.full(len(p), float(along)))


# Heads


class Head:
    """Places on a head: metres from the middle, and up from the chin."""

    def __init__(self, body):
        self.h, self.chin, self.body = body.head_size, body.chin, body
        jaw, h = body.jaw, self.h
        self.skull = self.ball((0, 0.008, 0.133), (0.0745, 0.0925, 0.099))
        face = blend(
            0.030 * h,
            self.skull,
            self.ball((0, -0.024, 0.056), (0.0565 * jaw, 0.064, 0.056)),
            self.ball((0, -0.066, 0.021), 0.0225 * (0.55 + 0.45 * jaw)),
            mirrored(self.ball((0.037, -0.047, 0.079), 0.033)),
        )
        face = blend(0.016 * h, face, self.ball((0, -0.072, 0.124), (0.050, 0.021, 0.012)))
        nose = blend(0.010 * h, bone(self.at(0, -0.086, 0.106), self.at(0, -0.1040, 0.076), 0.0064 * h, 0.0098 * h), mirrored(self.ball((0.0092, -0.0940, 0.0725), 0.0072)))
        face = without(0.014 * h, face, mirrored(self.ball((0.0315, -0.1035, 0.106), (0.020, 0.020, 0.0135))))
        self.face = blend(0.010 * h, face, nose)
        r = body.neck_radius
        neck = bone(self.at(0, 0.020, -0.090), self.at(0, 0.012, 0.055), r * 1.06, r * 0.98)
        ears = mirrored(self.ball((0.0775, 0.012, 0.096), (0.0085, 0.019, 0.030)))
        self.flesh = blend(0.006 * h, blend(0.024 * h, self.face, neck), ears)

    def at(self, x, y, z):
        return np.array([x * self.h, y * self.h, self.chin + z * self.h])

    def ball(self, centre, radii):
        return ball(self.at(*centre), np.array(radii, float) * self.h)

    def local(self, p):
        q = p / self.h
        q[:, 2] = (p[:, 2] - self.chin) / self.h
        return q

    def turn(self, q):
        """Degrees round the head from the nose."""
        return np.degrees(np.arctan2(np.abs(q[:, 0]), -(q[:, 1] - 0.008)))

    @property
    def box(self):
        h = self.h
        return (-0.15 * h, -0.19 * h, self.chin - 0.34 * h), (0.15 * h, 0.23 * h, self.chin + 0.33 * h)

    def cap(self, thick, line, strands=0.0016, flow="down"):
        """Hair over the skull down to a line: `[(degrees from the nose, height)]`."""
        marks, heights = zip(*line)
        shell = self.ball((0, 0.012, 0.128), (0.0755, 0.0925, 0.099))

        def f(p):
            q = self.local(p.copy())
            by = thick(q) if callable(thick) else thick
            wave = q[:, 0] * 420 if flow == "back" else self.turn(q) * 0.55
            by = by + strands * np.sin(wave + 9 * q[:, 2])
            edge = (np.interp(self.turn(q), marks, heights) - q[:, 2]) * self.h * 0.8
            d = shell(p) - by * self.h
            k = 0.008
            return np.maximum(d, edge) + np.maximum(k - np.abs(d - edge), 0) ** 2 / (4 * k)

        return f


def head(m, makeup=False, wrinkles=False, glasses=False):
    b = m.body
    hd = Head(b)
    m.head = hd
    h = hd.h
    low = b.shoulder[2] - 0.10 * b.scale
    # The neck runs on into the chest, for open collars.
    flesh = blend(0.02 * b.scale, hd.flesh, b.trunk(-0.002, low=low))

    def tint(p):
        q = hd.local(p.copy())
        x, y, z = np.abs(q[:, 0]), q[:, 1], q[:, 2]
        near = lambda cx, cy, cz, r: np.exp(-((x - cx) ** 2 + (y - cy) ** 2 + (z - cz) ** 2) / (r * r))
        warm = 0.55 * near(0.044, -0.060, 0.074, 0.022) + 0.45 * near(0, -0.108, 0.072, 0.014) + 0.5 * near(0.080, 0.012, 0.096, 0.02)
        dark = 0.30 * near(0.031, -0.085, 0.108, 0.016) + 0.25 * step(0.0, -0.05, z) * step(-0.02, -0.08, y)
        out = np.ones((len(p), 3))
        out *= 1 - warm[:, None] * np.array([0.02, 0.30, 0.28])
        return out * (1 - dark[:, None] * np.array([0.55, 0.70, 0.72]))

    zone = (hd.box[0][0] * 1.0, hd.box[0][1], low), (hd.box[1][0], hd.box[1][1] * 0.8, hd.box[1][2] - 0.06 * h)
    m.wear(flesh, "skin", zone, 720, tint, size=0.0060 * h, follow=b.fixed(0), far=84)
    eye = lambda x, y, z, r: mirrored(hd.ball((x, y, z), r))
    m.wear(eye(0.0312, -0.0775, 0.1055, (0.0140, 0.0112, 0.0092)), "own", ((-0.06 * h, -0.10 * h, hd.at(0, 0, 0.09)[2]), (0.06 * h, -0.05 * h, hd.at(0, 0, 0.12)[2])), 56, 0xE9E3DA, size=0.0026 * h, follow=b.fixed(0), far=0, cover=False)
    m.wear(eye(0.0302, -0.0832, 0.1058, (0.0086, 0.0066, 0.0089)), "own", ((-0.06 * h, -0.10 * h, hd.at(0, 0, 0.09)[2]), (0.06 * h, -0.05 * h, hd.at(0, 0, 0.12)[2])), 40, 0x1A110C, size=0.0020 * h, follow=b.fixed(0), far=0, cover=False)
    face_box = ((-0.075 * h, -0.125 * h, hd.at(0, 0, 0.02)[2]), (0.075 * h, -0.03 * h, hd.at(0, 0, 0.15)[2]))
    thick = 0.0042 if b.sex == "man" else 0.0028
    brow = mirrored(chain([hd.at(0.0165, -0.092, 0.1300), hd.at(0.033, -0.088, 0.1335), hd.at(0.050, -0.072, 0.1275)], [thick * h, thick * h, 0.0022 * h], 0.002))
    m.wear(laid(hd.face, 0.0034 * h, brow), "hair", face_box, 44, 0xFFFFFF, size=0.0024 * h, follow=b.fixed(0), far=0, cover=False)
    lash = mirrored(chain([hd.at(0.0165, -0.0850, 0.1090), hd.at(0.0310, -0.0890, 0.1140), hd.at(0.0465, -0.0760, 0.1085)], [0.0014 * h, 0.0022 * h, 0.0020 * h], 0.001))
    m.wear(lash, "own", face_box, 40, 0x17100D, size=0.0018 * h, follow=b.fixed(0), far=0, cover=False)
    mouth = mirrored(chain([hd.at(0, -0.098, 0.0445), hd.at(0.011, -0.095, 0.0452), hd.at(0.0225, -0.086, 0.0492)], [0.0066 * h, 0.0056 * h, 0.0024 * h], 0.002))
    m.wear(laid(hd.face, 0.0034 * h, mouth), "skin", face_box, 64, 0xD97870 if makeup else 0xE6A99C, size=0.0024 * h, follow=b.fixed(0), far=0, cover=False)
    if glasses:
        ring = lambda p: np.abs(np.hypot((np.abs(p[:, 0]) - 0.0325 * h) / 1.12, p[:, 2] - hd.at(0, 0, 0.103)[2]) - 0.0205 * h) - 0.0016 * h
        frame = both(0.001, ring, lambda p: np.abs(p[:, 1] + 0.1015 * h) - 0.0018 * h)
        bridge = bone(hd.at(-0.011, -0.1015, 0.107), hd.at(0.011, -0.1015, 0.107), 0.0016 * h, 0.0016 * h)
        arms = mirrored(chain([hd.at(0.0555, -0.1010, 0.106), hd.at(0.0740, -0.070, 0.106), hd.at(0.0800, 0.012, 0.108)], [0.0017 * h] * 3, 0.001))
        zone = ((-0.09 * h, -0.115 * h, hd.at(0, 0, 0.07)[2]), (0.09 * h, 0.03 * h, hd.at(0, 0, 0.135)[2]))
        m.wear(blend(0.001, frame, bridge, arms), "own", zone, 260, 0x241E1B, size=0.0021 * h, follow=b.fixed(0), far=0, cover=False)


def hair(m, field, count=460, far=72, size=0.0065, shade=0xFFFFFF, finish="hair", low=None):
    hd = m.head
    zone = hd.box if low is None else ((hd.box[0][0], hd.box[0][1], low), hd.box[1])
    m.wear(field, finish, zone, count, shade, size=size * hd.h, follow=m.body.fixed(0), far=far)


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
    hair(m, hd.cap(thick, line, strands=0.0030))


def grey_crop(m):
    """What is left at the sides, combed over a high forehead."""
    hd = m.head
    line = ((0, 0.214), (30, 0.206), (52, 0.172), (72, 0.112), (84, 0.082), (100, 0.090), (118, 0.062), (180, 0.036))
    hair(m, hd.cap(lambda q: 0.0075 + 0.004 * step(0.16, 0.21, q[:, 2]), line, flow="back"), count=360)


def long_hair(m, down=0.20, parted=0.012, fringe=False):
    hd, h = m.head, m.head.h
    front = ((0, 0.140), (30, 0.136), (46, 0.128), (58, 0.090)) if fringe else ((0, 0.200), (20, 0.186), (42, 0.158), (58, 0.112))
    cap = hd.cap(lambda q: 0.012 + 0.008 * step(0.08, 0.18, q[:, 2]), (*front, (74, 0.050), (100, 0.020), (180, 0.0)), strands=0.0026)
    z = lambda v: hd.at(0, 0, v)[2]
    rows = [(z(0.170), 0.078 * h, 0.052 * h, 0.040 * h), (z(0.08), 0.089 * h, 0.050 * h, 0.048 * h), (z(0.0), 0.094 * h, 0.042 * h, 0.058 * h),
            (z(-0.10), 0.098 * h, 0.032 * h, 0.082 * h), (z(-down), 0.076 * h, 0.020 * h, 0.092 * h)]
    fall = grown(loft(rows, 2.2, 0.010), lambda p: 0.0022 * h * np.sin(p[:, 0] / h * 190 + 2 * np.sin(p[:, 2] * 30)))
    locks = mirrored(chain([hd.at(0.064, -0.034, 0.165), hd.at(0.084, -0.022, 0.085), hd.at(0.086, -0.022, 0.0), hd.at(0.082, -0.050, -0.080), hd.at(0.074, -0.074, -0.80 * down)],
                           [0.013 * h, 0.019 * h, 0.020 * h, 0.017 * h, 0.007 * h], 0.010))
    hair(m, blend(0.014 * h, cap, fall, locks), count=620, far=64, low=z(-down) - 0.03)


def bob(m, fringe=True):
    hd, h = m.head, m.head.h
    front = ((0, 0.141), (30, 0.138), (44, 0.130), (54, 0.080), (62, 0.026)) if fringe else ((0, 0.200), (20, 0.186), (40, 0.154), (54, 0.088), (62, 0.026))
    thick = lambda q: 0.014 + 0.010 * step(0.10, 0.18, q[:, 2]) + 0.014 * step(0.11, 0.04, q[:, 2])
    cap = hd.cap(thick, (*front, (100, 0.012), (180, 0.002)), strands=0.0026)
    z = lambda v: hd.at(0, 0, v)[2]
    rows = [(z(0.140), 0.082 * h, 0.082 * h, 0.018 * h), (z(0.070), 0.092 * h, 0.082 * h, 0.022 * h), (z(0.018), 0.088 * h, 0.076 * h, 0.022 * h)]
    skirt = without(0.012 * h, loft(rows, 2.2, 0.012), where(lambda x, y, z_: np.maximum(y + 0.030 * h, np.abs(x) - 0.072 * h)), hd.ball((0, -0.07, 0.05), (0.068, 0.085, 0.11)))
    hair(m, blend(0.012 * h, cap, skirt), count=540, far=56)


def ponytail(m, high=0.165):
    hd, h = m.head, m.head.h
    cap = hd.cap(lambda q: 0.0085 + 0.006 * step(0.13, 0.2, q[:, 2]), TIED, flow="back")
    tail = chain([hd.at(0, 0.088, high), hd.at(0, 0.130, high - 0.008), hd.at(0, 0.150, high - 0.060), hd.at(0, 0.142, high - 0.140), hd.at(0, 0.120, high - 0.205)],
                 [0.014 * h, 0.021 * h, 0.028 * h, 0.022 * h, 0.006 * h], 0.012)
    loose = mirrored(chain([hd.at(0.052, -0.066, 0.172), hd.at(0.074, -0.042, 0.120), hd.at(0.078, -0.034, 0.066)], [0.009 * h, 0.007 * h, 0.003 * h], 0.004))
    hair(m, blend(0.008 * h, cap, tail, loose), count=560, far=60)
    band = hd.ball((0, 0.107, high), (0.019, 0.010, 0.019))
    hair(m, band, count=36, far=0, finish="own", shade=0xB4423C)


def bun(m):
    hd, h = m.head, m.head.h
    cap = hd.cap(lambda q: 0.0085 + 0.007 * step(0.13, 0.2, q[:, 2]), TIED, flow="back")
    knot = grown(hd.ball((0, 0.108, 0.150), (0.037, 0.031, 0.034)), lambda p: 0.002 * h * np.sin(p[:, 2] / h * 260))
    hair(m, blend(0.008 * h, cap, knot), count=480, far=56)


def curls(m):
    """The short permanent wave of a grandmother."""
    hd = m.head

    def thick(q):
        return 0.020 + 0.010 * step(0.10, 0.2, q[:, 2]) + 0.0045 * np.sin(q[:, 0] * 150) * np.sin(q[:, 1] * 150 + 1) * np.sin(q[:, 2] * 150)

    line = ((0, 0.176), (30, 0.170), (50, 0.146), (68, 0.098), (90, 0.066), (118, 0.040), (180, 0.022))
    hair(m, hd.cap(thick, line, strands=0.0), count=560, far=52)


def pigtails(m):
    hd, h = m.head, m.head.h
    cap = hd.cap(lambda q: 0.010 + 0.006 * step(0.13, 0.2, q[:, 2]), ((0, 0.143), (28, 0.140), (46, 0.130), (62, 0.100), (100, 0.090), (125, 0.052), (180, 0.030)), strands=0.0026)
    tails = mirrored(chain([hd.at(0.074, 0.040, 0.128), hd.at(0.104, 0.050, 0.110), hd.at(0.112, 0.046, 0.050), hd.at(0.104, 0.030, -0.020)], [0.012 * h, 0.021 * h, 0.022 * h, 0.006 * h], 0.010))
    hair(m, blend(0.006 * h, cap, tails), count=560, far=60)
    hair(m, mirrored(hd.ball((0.087, 0.045, 0.122), (0.009, 0.015, 0.015))), count=48, far=0, finish="own", shade=0xE26A72)


def baseball_cap(m, colour=0x2B3A55, finish="own"):
    hd, h = m.head, m.head.h
    line = ((0, 0.166), (60, 0.160), (120, 0.148), (180, 0.140))
    crown = hd.cap(lambda q: 0.0165 + 0.006 * step(0.16, 0.24, q[:, 2]), line, strands=0.0)
    peak = both(0.004, hd.ball((0, -0.112, 0.150), (0.066, 0.078, 0.026)), grown(lambda p: -hd.ball((0, -0.112, 0.143), (0.074, 0.088, 0.027))(p), 0), above(hd.at(0, 0, 0.150)[2]))
    hair(m, blend(0.004, crown, peak), count=380, far=44, finish=finish, shade=colour, size=0.005)
    # What shows of the hair under it.
    hair(m, hd.cap(0.0075, ((0, 0.23), (60, 0.20), (70, 0.112), (84, 0.080), (100, 0.090), (118, 0.060), (180, 0.034)), flow="back"), count=170, far=20)


def flat_cap(m, colour=0x6A6256):
    hd, h = m.head, m.head.h
    line = ((0, 0.172), (60, 0.166), (120, 0.150), (180, 0.136))
    crown = hd.cap(lambda q: 0.021 - 0.005 * step(0.18, 0.24, q[:, 2]), line, strands=0.0)
    wide = hd.ball((0, -0.012, 0.196), (0.094, 0.116, 0.032))
    peak = hd.ball((0, -0.112, 0.176), (0.058, 0.034, 0.009))
    hair(m, blend(0.014 * h, crown, wide, peak), count=340, far=40, finish="own", shade=colour)


def helmet(m, colour=0xF0B323):
    """A builder's."""
    hd, h = m.head, m.head.h
    crown = hd.cap(lambda q: 0.026, ((0, 0.158), (180, 0.146)), strands=0.0)
    rim = both(0.003, hd.ball((0, -0.004, 0.158), (0.116, 0.146, 0.024)), above(hd.at(0, 0, 0.150)[2]))
    ridge = both(0.003, hd.cap(lambda q: 0.034, ((0, 0.158), (180, 0.158)), strands=0.0), lambda p: np.abs(p[:, 0]) - 0.018 * h)
    hair(m, blend(0.006, crown, rim, ridge), count=420, far=44, finish="own", shade=colour)
    hair(m, hd.cap(0.0075, ((0, 0.23), (60, 0.20), (70, 0.112), (84, 0.080), (100, 0.090), (118, 0.060), (180, 0.034)), flow="back"), count=150, far=0)


def sun_hat(m, colour=0xE4D3AE, ribbon=0x7A4B3A):
    hd, h = m.head, m.head.h
    thick = 0.0055 if m.fine else 0.011
    crown = hd.cap(lambda q: 0.026, ((0, 0.164), (180, 0.156)), strands=0.0)
    wide = where(lambda x, y, z: np.maximum(np.hypot(x, y - 0.006 * h) - 0.165 * h, np.abs(z - hd.at(0, 0, 0.166)[2] + 0.30 * np.maximum(np.hypot(x, y) - 0.09 * h, 0)) - thick * h))
    zone = ((-0.20 * h, -0.20 * h, hd.at(0, 0, 0.10)[2]), (0.20 * h, 0.20 * h, hd.at(0, 0, 0.27)[2]))
    m.wear(blend(0.010 * h, crown, wide), "own", zone, 420, colour, size=0.0062 * h, follow=m.body.fixed(0), far=60, hidden=False)
    m.wear(laid(crown, 0.0065 * h, where(lambda x, y, z: np.abs(z - hd.at(0, 0, 0.180)[2]) - 0.011 * h)), "own", zone, 90, ribbon, size=0.005 * h, follow=m.body.fixed(0), far=0)


# Hands and feet


def hands(m, count=300):
    b = m.body
    w, k = b.wrist, b.hand_size
    at = lambda x, y, z: w + np.array([x, y, z]) * k
    parts = [bone(at(0, 0, 0.03), at(0, -0.004, -0.02), b.arm_radii[4] * 1.02, 0.0225 * k, 0.86), ball(at(0.002, -0.006, -0.055), np.array([0.0145, 0.037, 0.046]) * k)]
    for y, long, r in ((-0.032, 0.150, 0.0088), (-0.013, 0.162, 0.0092), (0.006, 0.154, 0.0088), (0.023, 0.132, 0.0078)):
        parts.append(chain([at(0.003, y * 0.95, -0.075), at(0.001, y - 0.004, -0.112), at(-0.010, y - 0.008, -long)], [r * 1.05 * k, r * k, r * 0.80 * k], 0.002))
    parts.append(chain([at(-0.002, -0.026, -0.030), at(-0.008, -0.050, -0.062), at(-0.012, -0.056, -0.096)], [0.0125 * k, 0.0100 * k, 0.0078 * k], 0.004))
    x, y, z = w
    zone = (-x - 0.05 * k, y - 0.09 * k, z - 0.19 * k), (x + 0.05 * k, y + 0.06 * k, z + 0.05 * k)
    m.wear(mirrored(blend(0.005 * k, *parts)), "skin", zone, count, size=0.0058 * k, follow=sides(LEFT_ARM, 2), far=44, cover=False)


def bare_arms(m, start=0.4):
    b = m.body
    s = b.scale
    zone = box(b, b.wrist[2] - 0.02 * s, b.shoulder[2] + 0.08 * s, 0.32, 0.12)
    m.wear(b.arm(0.0, 2.0), "skin", zone, 200, size=0.009 * s, follow=lambda p: arms_only(b, p), far=64)


def arms_only(b, p):
    limb, along = b.follow(p)
    arm = np.where(p[:, 0] > 0, LEFT_ARM, RIGHT_ARM)
    z = p[:, 2]
    e = b.elbow[2]
    return arm, 1 + step(e + 0.05 * b.scale, e - 0.05 * b.scale, z)


def bare_legs(m, top, colour=0xFFFFFF, finish="skin", grow=0.0, count=300, far=84, low=None):
    """Legs up to a height, in skin, tights or socks."""
    b = m.body
    zone = box(b, b.ankle[2] - 0.05 * b.scale if low is None else low, top, 0.24, 0.18)
    m.wear(both(0.004, b.leg(grow), below(top)), finish, zone, count, colour, follow=lambda p: legs_only(b, p), far=far)


def legs_only(b, p):
    s, z = b.scale, p[:, 2]
    k, a = b.knee[2], b.ankle[2]
    return np.where(p[:, 0] > 0, LEFT_LEG, RIGHT_LEG), 1 + step(k + 0.065 * s, k - 0.065 * s, z) + step(a + 0.035 * s, a - 0.015 * s, z)


def shoes(m, upper=0xF0EEE8, sole=0xF7F5F0, kind="sneaker"):
    b = m.body
    k = b.foot_size
    x, y0, z0 = b.ankle
    # Toes point out a little.
    at = lambda x_, y, z: np.array([x + (x_ - 0.10 * (y + 0.0)) * k, y0 + (y - 0.018) * k, z * k])
    r = lambda *v: np.array(v) * k
    high = {"sneaker": 0.090, "leather": 0.082, "boot": 0.215, "heel": 0.070, "flat": 0.060}[kind]
    slim = 0.88 if kind in ("heel", "flat") else 1.0
    lift = 0.034 if kind == "heel" else 0.0
    toe = {"leather": 0.150, "heel": 0.150}.get(kind, 0.136)
    foot = blend(
        0.030 * k,
        ball(at(0, -toe, 0.026), r(0.043 * slim, 0.072, 0.036 if kind != "flat" else 0.028)),
        ball(at(0, -0.062, 0.036 + lift * 0.5), r(0.040 * slim, 0.070, 0.044)),
        ball(at(0, 0.024, 0.040 + lift), r(0.036 * slim, 0.044, 0.048)),
        bone(at(0, 0.018, 0.055 + lift), np.array([x, y0, high * k]), 0.040 * k * slim, (0.047 if kind == "boot" else 0.042) * k * slim),
    )
    parts = [foot, above(0.012 * k), below(high * k)]
    if kind in ("heel", "flat"):
        # The back of the foot stays bare.
        parts[0] = without(0.004, foot, ball(at(0, -0.035, 0.092 + lift), r(0.040, 0.075, 0.046)))
    zone = (-x - 0.09 * k, y0 - 0.26 * k, -0.01), (x + 0.09 * k, y0 + 0.09 * k, (high + 0.02) * k)
    m.wear(mirrored(both(0.004, *parts)), "own", zone, 230 if kind != "boot" else 280, upper, size=0.0075 * k, follow=sides(LEFT_LEG, 3), far=52)
    tall = 0.024 if kind == "sneaker" else 0.014
    print_ = blend(0.030 * k, ball(at(0, -toe, 0), r(0.046 * slim, 0.077, 0.6)), ball(at(0, -0.055, 0), r(0.038 * slim, 0.080, 0.6)), ball(at(0, 0.022, 0), r(0.039 * slim, 0.049, 0.6)))
    ground = both(0.003, print_, below(tall * k), above(0.0005))
    if kind == "heel":
        heel = both(0.002, ball(at(0, 0.044, 0), r(0.016, 0.016, 0.6)), below((lift + 0.02) * k), above(0.0005))
        ground = np_union(without(0.004, ground, where(lambda x_, y, z: -(y - at(0, -0.055, 0)[1]))), heel)
    m.wear(mirrored(ground), "own", zone, 110, sole, size=0.0065 * k, follow=sides(LEFT_LEG, 3), far=0 if kind != "sneaker" else 32, cover=False, hidden=False)


def np_union(a, b):
    return lambda p: np.minimum(a(p), b(p))


# Clothes


def folds(size, at, reach, pace=95.0):
    """Creases across a limb, about a height."""
    return lambda p: size * np.sin(p[:, 2] * pace + 7 * np.sin(p[:, 0] * 21) + 5 * p[:, 1] * 9) * np.exp(-(((p[:, 2] - at) / reach) ** 2))


def loose_legs(b):
    """Cloth hangs from the shin and does not tilt with the foot."""

    def f(p):
        limb, along = b.follow(p)
        return limb, np.where((limb == LEFT_LEG) | (limb == RIGHT_LEG), np.minimum(along, 2), along)

    return f


def trousers(m, cut="straight", low=0.026, finish="bottom", colour=0xFFFFFF, count=560, cuffs=None):
    b = m.body
    s = b.scale
    grow = {"slim": (0.012, 0.010, 0.008, 0.010, 0.012), "straight": (0.016, 0.018, 0.020, 0.021, 0.030), "wide": (0.022, 0.036, 0.052, 0.062, 0.082), "skin": (0.004,) * 5}[cut]
    grow = [g * s for g in grow]
    waist = b.hip[2] + 0.115 * s
    legs = b.leg(grow, low=low * s)
    seat = b.trunk(0.016 * s, high=waist)
    f = blend(0.030 * s, legs, seat)
    if cut != "skin":
        k = b.knee[2]
        f = grown(f, folds(0.0042 * s, k - 0.02 * s, 0.10 * s))
        f = grown(f, folds(0.0052 * s if cut != "wide" else 0.002, low * s + 0.07 * s, 0.07 * s, 120))
        # The crease of the lap.
        f = grown(f, lambda p: -0.005 * s * np.exp(-(((p[:, 2] - b.hip[2] + 0.05 * s + 0.35 * np.abs(p[:, 0])) / (0.012 * s)) ** 2)) * step(0, -0.04 * s, p[:, 1]))
    m.trousers = f
    m.wear(f, finish, box(b, low * s - 0.012, waist + 0.02, 0.26, 0.20), count, colour, size=0.0095 * s, follow=loose_legs(b), far=170)
    if cuffs is not None:
        hem = laid(f, 0.004 * s, below(low * s + 0.035 * s))
        m.wear(hem, "own", box(b, low * s - 0.012, low * s + 0.05 * s, 0.26, 0.20), 90, cuffs, size=0.008 * s, follow=loose_legs(b), far=0)


def shorts(m, finish="bottom", colour=0xFFFFFF, low=None):
    b = m.body
    s = b.scale
    low = b.knee[2] + 0.055 * s if low is None else low
    waist = b.hip[2] + 0.115 * s
    legs = b.leg([g * s for g in (0.022, 0.030, 0.040, 0.04, 0.04)], low=low)
    f = blend(0.030 * s, legs, b.trunk(0.012 * s, high=waist))
    f = grown(f, folds(0.004 * s, low + 0.08 * s, 0.08 * s, 80))
    m.trousers = f
    m.wear(f, finish, box(b, low - 0.02, waist + 0.02, 0.26, 0.20), 340, colour, follow=b.follow, far=120)


def belt(m, colour=0x2A211B, buckle=0xB9B4A6):
    b = m.body
    s = b.scale
    z = b.hip[2] + 0.098 * s
    ring = laid(m.trousers, 0.010 * s, where(lambda x, y, z_: np.abs(z_ - z) - 0.017 * s))
    m.wear(ring, "own", box(b, z - 0.03, z + 0.03, 0.24, 0.19), 150, colour, size=0.0075 * s, far=0)
    m.wear(laid(m.trousers, 0.015 * s, strip(-0.018 * s, 0.018 * s, z - 0.014 * s, z + 0.014 * s)), "own", box(b, z - 0.03, z + 0.03, 0.05, 0.17), 16, buckle, size=0.006 * s, far=0)


class Top:
    """What someone wears on the trunk, to lay patches on."""

    def __init__(self, field, low, high, zone, trunk):
        self.field, self.low, self.high, self.box, self.trunk = field, low, high, zone, trunk


def top(m, grow=0.014, sleeve=0.55, low=0.10, neck=0.016, arm=None, finish="top", colour=0xFFFFFF, count=680, far=230, flare=0.0, creases=0.0035, extra=(), open_=None, hold=0.0, size=0.0095, collar_drop=0.0, skirt=None, most=0.6, quilt=0.0):
    """A shirt, jumper or jacket. `sleeve` counts joints, `low` is metres below
    the hips, `neck` the gap round the neck."""
    b = m.body
    s = b.scale
    hem = b.hip[2] - low * s
    waist = b.hip[2] + 0.16 * s
    wide = lambda z: grow * s + flare * s * step(waist, hem, z) - hold * s * np.exp(-(((z - waist) / (0.07 * s)) ** 2))
    arm = arm if arm is not None else (grow + 0.004, grow + 0.006, grow + 0.004, grow + 0.004, grow + 0.004)
    trunk = b.trunk(wide, low=hem)
    x, y, z = b.shoulder
    e = b.elbow[2]

    def cloth(f):
        if creases:
            f = grown(f, lambda p: creases * s * np.sin(p[:, 2] * 75 + 26 * np.abs(p[:, 0]) + 4 * np.sin(p[:, 1] * 30)) * (0.45 + np.exp(-(((p[:, 2] - e) / (0.08 * s)) ** 2)) + np.exp(-(((p[:, 2] - waist) / (0.06 * s)) ** 2))) * 0.7)
        if quilt:
            f = grown(f, lambda p: quilt * s * np.sqrt(np.abs(np.sin((p[:, 2] - hem) * np.pi / (0.088 * s)))))
        return f

    f = apart = cloth(trunk)
    if sleeve:
        arm = cloth(b.arm([a * s for a in arm], sleeve, pair=False))
        f, apart = blend(0.024 * s, f, mirrored(arm)), blend(0.024 * s, f, b.apart(arm))
    more = [(0.016, *extra)] if extra else []
    over = getattr(m, "trousers", None)
    if over is not None and low > 0:
        more.append((0.020, both(0.004, grown(over, 0.009 * s), above(hem), below(waist - 0.02 * s))))
    throat = bone((0, 0.016 * s, b.chin - 0.16 * s), (0, 0.004 * s, b.chin + 0.10 * s), b.neck_radius + neck * s, b.neck_radius + (neck + 0.03) * s)
    holes = [throat]
    if collar_drop:
        # A round or pointed neckline that shows some chest.
        holes.append(ball((0, -0.11 * s, z + 0.035 * s), (0.060 * s, 0.075 * s, collar_drop * s)))
    if open_ is not None:
        holes.append(open_)

    def sewn(f):
        for soft, *others in more:
            f = blend(soft * s, f, *others)
        f = without(0.005 * s, f, *holes)
        # One garment down to the hem.
        return f if skirt is None else blend(0.030 * s, f, skirt[0])

    follow, hides, deep = (lambda p: b.follow(p, bool(sleeve))), 0.006, 0.25
    if skirt is not None:
        hem = skirt[1]
        follow, hides, deep = b.hang(hem, most, bool(sleeve)), 0.012, 0.34
    zone = box(b, hem - 0.02, z + 0.12 * s, 0.36, deep)
    f, wide = sewn(f), box(b, hem - 0.02, z + 0.12 * s, 0.60, deep)
    m.wear(f, finish, zone, count, colour, size=size * s, follow=follow, far=far, hides=hides, apart=(sewn(apart), wide) if sleeve else None)
    m.top = Top(f, hem, z, zone, trunk)
    return f


def patch(m, region, lift=0.009, finish="own", colour=BLACK, count=40, far=0, size=0.0065, on=None, zone=None, follow=None):
    f = on or m.top.field
    m.wear(laid(f, lift * m.body.scale, region), finish, zone or m.top.box, count, colour, size=size * m.body.scale, follow=follow, far=far, cover=False)


def front(m, z0, z1, width=0.005, colour=BLACK, lift=0.006, finish="own", at=0.0):
    """A zip or a row of buttons down the front."""
    s = m.body.scale
    patch(m, strip((at - width) * s, (at + width) * s, z0, z1), lift, finish, colour, 26, size=0.0045)


def collar(m, finish="own", colour=WHITE, high=0.040, thick=0.012, gap=0.35, count=190, far=0):
    """A collar that stands round the neck and opens in front."""
    b = m.body
    s = b.scale
    foot = b.chin - 0.075 * s
    slant = lambda p: p[:, 2] - 0.34 * p[:, 1]
    ring = lambda p: np.abs(np.hypot(p[:, 0], (p[:, 1] - 0.016 * s) * 0.94) - b.neck_radius - (0.010 + 0.35 * (foot + high * s - p[:, 2]).clip(0) / s * 0.8) * s) - thick * 0.5 * s
    band = where(lambda x, y, z: np.maximum(foot - (z - 0.34 * y), (z - 0.34 * y) - foot - high * s))
    slit = where(lambda x, y, z: np.maximum(y + 0.02 * s, np.abs(x) - gap * np.maximum(foot + high * s + 0.01 * s - (z - 0.34 * y), 0) - 0.003 * s))
    gap_ = where(lambda x, y, z: np.maximum(y + 0.02 * s, np.abs(x) - gap * np.maximum(z - 0.34 * y - foot, 0) - 0.003 * s))
    f = without(0.002 * s, both(0.003 * s, ring, band), gap_ if gap else slit)
    zone = box(b, foot - 0.09 * s, foot + high * s + 0.06 * s, 0.13, 0.14)
    m.wear(f, finish, zone, count, colour, size=0.0046 * s, follow=b.fixed(0), far=far, cover=False)


def shirt_front(m, colour=WHITE, tie=None, low=0.0):
    """What shows of a shirt in an open jacket."""
    b = m.body
    s = b.scale
    f = b.trunk(0.012 * s, low=max(low - 0.025 * s, b.hip[2] + 0.05 * s))
    f = without(0.004, f, bone((0, 0.018 * s, b.chin - 0.085 * s), (0, 0.006 * s, b.chin + 0.1 * s), b.neck_radius + 0.007 * s, b.neck_radius + 0.02 * s))
    zone = box(b, b.hip[2], b.shoulder[2] + 0.09 * s, 0.15, 0.22)
    region = where(lambda x, y, z: np.minimum(np.maximum(y + 0.02 * s, np.abs(x) - 0.115 * s), np.maximum(b.shoulder[2] + 0.005 * s - z, np.abs(x) - 0.100 * s)))
    m.wear(both(0.003, f, region), "own", zone, 230, colour, size=0.0075 * s, follow=b.fixed(0), far=10, cover=False)
    collar(m, "own", colour, 0.040, 0.012, gap=0.32)
    if tie is not None:
        knot = b.chin - 0.092 * s
        wide = lambda z: (0.013 + 0.020 * step(knot, knot - 0.30 * s, z)) * s
        blade = where(lambda x, y, z: np.maximum.reduce([np.abs(x) - wide(z), z - knot, low + 0.03 * s - z, y]))
        m.wear(laid(f, 0.007 * s, blade), "own", zone, 48, tie, size=0.0065 * s, follow=b.fixed(0), far=6, cover=False)
        m.wear(ball((0, -b.neck_radius - 0.026 * s, knot + 0.006 * s), np.array([0.017, 0.013, 0.017]) * s), "own", zone, 40, tie, size=0.005 * s, follow=b.fixed(0), far=0, cover=False)


def lapels(m, low, wide=0.30, broad=0.050, finish="top", colour=0xD8D8D8, notch=True):
    """The turned edges of an opening that `opening` cut."""
    b = m.body
    s = b.scale
    z1 = b.shoulder[2] + 0.055 * s
    edge = lambda z: wide * np.maximum(z - low, 0)
    full = lambda z: broad * s * step(low, low + 0.20 * s, z) + 0.004 * s
    region = where(lambda x, y, z: np.maximum.reduce([edge(z) - np.abs(x), np.abs(x) - edge(z) - full(z), low - z, z - z1, y + 0.0 * x]))
    if notch:
        cut = z1 - 0.075 * s
        gap = where(lambda x, y, z: np.maximum(np.abs(z - cut - 0.35 * (np.abs(x) - edge(z))) - 0.005 * s, edge(z) + 0.026 * s - np.abs(x)))
        region = without(0.001, region, gap)
    patch(m, region, 0.010, finish, colour, 170, size=0.0055)


def opening(b, low, wide=0.30):
    """A pointed gap in the front of a jacket."""
    return where(lambda x, y, z: np.maximum.reduce([y, low - z, np.abs(x) - wide * np.maximum(z - low, 0)]))


def skirt(m, hem, flare=0.05, pleats=0, waist=0.10, finish="bottom", colour=0xFFFFFF, count=460, grow=0.010, most=0.6, wave=0.006, wear=True):
    """From the waist to a height, wider toward its hem."""
    b = m.body
    s = b.scale
    z1 = b.hip[2] + waist * s
    rows = [(z, a + grow * s, d + grow * s, y) for z, a, d, y in b.rows if b.hip[2] - 0.03 * s < z < z1 + 0.05 * s]
    a, d, y = max(r[1] for r in rows), max(r[2] for r in rows), rows[0][3]
    long = rows[0][0] - hem
    rows += [(hem + long * (1 - t), a + flare * s * t**0.9, d + 0.9 * flare * s * t**0.9, y * (1 - t)) for t in (0.33, 0.66, 1.0)]
    f = both(0.004, loft(rows, 2.15, 0.004), below(z1))
    if pleats and m.fine:
        f = grown(f, lambda p: (wave + 0.004) * s * np.cos(np.arctan2(p[:, 0], -p[:, 1]) * pleats) * step(z1 - 0.03 * s, hem, p[:, 2]))
    else:
        f = grown(f, lambda p: wave * s * np.cos(np.arctan2(p[:, 0], -p[:, 1]) * 7 + 0.6) * step(b.hip[2], hem, p[:, 2]))
    if wear:
        m.wear(f, finish, box(b, hem - 0.02, z1 + 0.02, 0.36, 0.34), count, colour, size=0.0095 * s, follow=b.hang(hem, most), far=110, hides=0.09 * s)
    return f


# Things to carry


def backpack(m, colour=0x39424E, trim=0x22272E, size=1.0, straps=True):
    b = m.body
    s = b.scale
    back = max(y + d for _, _, d, y in b.rows if True)
    z = b.shoulder[2] - 0.175 * s
    y = back + 0.052 * s
    f = blend(0.02 * s, block((0, y, z), np.array([0.128, 0.062, 0.185]) * s * size, 0.045 * s), block((0, y + 0.050 * s, z - 0.065 * s), np.array([0.098, 0.034, 0.090]) * s * size, 0.028 * s))
    zone = ((-0.18 * s, y - 0.09 * s, z - 0.23 * s), (0.18 * s, y + 0.13 * s, z + 0.23 * s))
    m.wear(f, "own", zone, 240, colour, size=0.0095 * s, follow=b.fixed(0), far=34)
    seam = where(lambda x, y_, z_: np.abs(z_ - z - 0.075 * s * size) - 0.004 * s)
    m.wear(laid(f, 0.003 * s, seam), "own", zone, 60, trim, size=0.006 * s, follow=b.fixed(0), far=0, cover=False)
    if straps:
        bands = where(lambda x, y_, z_: np.maximum(np.abs(np.abs(x) - 0.098 * s) - 0.0145 * s, b.shoulder[2] - 0.26 * s - z_))
        m.wear(laid(blend(0.0, m.top.trunk, m.top.field), 0.012 * s, bands), "own", (m.top.box[0], m.top.box[1]), 170, trim, size=0.008 * s, follow=b.fixed(0), far=16, cover=False)


def shoulder_bag(m, colour=0x8A5A3C, side=-1, strap=True, low=0.0, on=None):
    """A bag on the front of the hip, with its strap across the body."""
    b = m.body
    s = b.scale
    z = b.hip[2] + (0.055 - low) * s
    at, turn = np.array([side * 0.105 * s, -0.172 * s, z]), (0, 0, side * 24)
    f = block(at, np.array([0.092, 0.030, 0.064]) * s, 0.020 * s, turn)
    flap = both(0.003, block(at + np.array([0, 0, 0.010 * s]), np.array([0.096, 0.035, 0.058]) * s, 0.020 * s, turn), above(z - 0.002 * s))
    zone = tuple(at - np.array([0.12, 0.08, 0.09]) * s), tuple(at + np.array([0.12, 0.10, 0.10]) * s)
    follow = b.fixed(0)
    m.wear(f, "own", zone, 80, colour, size=0.009 * s, follow=follow, far=16, cover=False)
    m.wear(flap, "own", zone, 70, dimmed(colour, 0.78), size=0.009 * s, follow=follow, far=0, cover=False)
    if strap:
        # From the bag to the other shoulder.
        a, c = np.array([side * 0.15 * s, z + 0.05 * s]), np.array([-side * 0.075 * s, b.shoulder[2] + 0.08 * s])
        way = (c - a) / np.linalg.norm(c - a)
        line = where(lambda x_, y, z_: np.maximum(np.abs((x_ - a[0]) * way[1] - (z_ - a[1]) * way[0]) - 0.010 * s, a[1] - 0.02 * s - z_))
        m.wear(laid(on or m.top.trunk, 0.013 * s, line), "own", m.top.box, 130, dimmed(colour, 0.7), size=0.0070 * s, follow=follow, far=12, cover=False)


def dimmed(colour, by):
    return sum(int((colour >> k & 255) * by) << k for k in (16, 8, 0))


def held(m, field, zone, colour, side, count=80, far=14, size=0.007):
    limb = LEFT_ARM if side > 0 else RIGHT_ARM
    m.wear(field, "own", zone, count, colour, size=size * m.body.scale, follow=m.body.fixed(limb, 2), far=far, cover=False, hidden=False)


def briefcase(m, colour=0x2B211C, side=-1):
    b = m.body
    s = b.scale
    x, y, z = b.wrist * np.array([side, 1, 1]) + np.array([side * -0.004, -0.012, -0.135]) * s
    case = block((x, y, z - 0.150 * s), np.array([0.036, 0.170, 0.120]) * s, 0.016 * s)
    grip = blend(0.004, bone((x, y - 0.05 * s, z - 0.030 * s), (x, y - 0.045 * s, z), 0.007 * s, 0.007 * s), bone((x, y - 0.045 * s, z), (x, y + 0.045 * s, z), 0.008 * s, 0.008 * s), bone((x, y + 0.045 * s, z), (x, y + 0.05 * s, z - 0.030 * s), 0.007 * s, 0.007 * s))
    zone = ((x - 0.06 * s, y - 0.22 * s, z - 0.32 * s), (x + 0.06 * s, y + 0.22 * s, z + 0.02 * s))
    held(m, case, zone, colour, side, 90, 14, 0.012)
    held(m, grip, zone, dimmed(colour, 0.7), side, 40, 0, 0.0055)


def tote(m, colour=0xE6DDC8, side=-1, print_=0x3E5C4B):
    """A cloth bag in the hand, with its handles."""
    b = m.body
    s = b.scale
    x, y, z = b.wrist * np.array([side, 1, 1]) + np.array([side * 0.002, -0.012, -0.130]) * s
    sack = loft([(z - 0.40 * s, 0.050 * s, 0.135 * s, y), (z - 0.30 * s, 0.060 * s, 0.140 * s, y), (z - 0.13 * s, 0.030 * s, 0.140 * s, y)], 3.0, 0.012 * s)
    sack_ = lambda p: sack(p - np.array([x, 0, 0]))
    loops = blend(0.003, *(chain([(x + d * s, y - 0.06 * s, z - 0.135 * s), (x, y - 0.018 * s, z), (x, y + 0.018 * s, z), (x + d * s, y + 0.06 * s, z - 0.135 * s)], [0.0055 * s] * 4, 0.003) for d in (0.014, -0.014)))
    zone = ((x - 0.08 * s, y - 0.17 * s, z - 0.42 * s), (x + 0.08 * s, y + 0.17 * s, z + 0.02 * s))
    held(m, sack_, zone, colour, side, 110, 16, 0.012)
    held(m, loops, zone, dimmed(colour, 0.85), side, 70, 0, 0.0055)
    mark = both(0.002, grown(sack_, 0.003 * s), where(lambda x_, y_, z_: np.maximum(np.hypot(y_ - y, z_ - z + 0.27 * s) - 0.050 * s, -side * (x_ - x))))
    held(m, mark, zone, print_, side, 26, 0, 0.008)


def phone(m, side=-1):
    b = m.body
    s = b.hand_size
    x, y, z = b.wrist * np.array([side, 1, 1]) + np.array([side * -0.030, -0.030, -0.110]) * s
    f = block((x, y, z), np.array([0.037, 0.0055, 0.075]) * s, 0.004 * s)
    zone = ((x - 0.06, y - 0.02, z - 0.1), (x + 0.06, y + 0.02, z + 0.1))
    held(m, f, zone, 0x15171A, side, 28, 0, 0.004)
    # The lit screen, toward the face.
    shine = block((x, y - 0.0052 * s, z), np.array([0.033, 0.0012, 0.068]) * s, 0.0010 * s)
    held(m, shine, zone, 0xBFD6E8, side, 14, 0, 0.0018)


def hood(b):
    """A hood that lies on the back of the neck."""
    s, z = b.scale, b.shoulder[2]
    r = b.neck_radius / (0.054 * s)
    points = [(0.0, 0.098 * s, z + 0.040 * s), (0.066 * r * s, 0.062 * s, z + 0.066 * s), (0.074 * r * s, -0.004 * s, z + 0.058 * s), (0.034 * s, -0.082 * s, z + 0.006 * s)]
    return mirrored(chain(points, [0.038 * s, 0.032 * s, 0.024 * s, 0.012 * s], 0.014))


def vest(m, colour=0xF07A1E, band=0xE9ECE4):
    """A bright vest over a shirt, with strips that shine."""
    b = m.body
    s = b.scale
    hem = b.hip[2] - 0.04 * s
    f = both(0.004, b.trunk(0.034 * s, low=hem), where(lambda x, y, z: np.abs(x) - (0.128 * s + 0.35 * np.maximum(b.shoulder[2] - 0.10 * s - z, 0))))
    f = blend(0.012 * s, f, both(0.004, grown(m.top.field, 0.010 * s), where(lambda x, y, z: np.maximum.reduce([np.abs(x) - 0.112 * s, b.shoulder[2] - 0.10 * s - z]))))
    f = without(0.004, f, bone((0, 0.016 * s, b.chin - 0.16 * s), (0, -0.02 * s, b.chin + 0.1 * s), b.neck_radius + 0.026 * s, b.neck_radius + 0.07 * s), opening(b, b.shoulder[2] - 0.20 * s, 0.34))
    zone = box(b, hem - 0.02, b.shoulder[2] + 0.12 * s, 0.24, 0.22)
    m.wear(f, "own", zone, 420, colour, size=0.009 * s, follow=b.fixed(0), far=110, hides=0.006)
    m.wear(laid(f, 0.007 * s, where(lambda x, y, z: np.minimum(np.abs(z - hem - 0.10 * s), np.abs(z - hem - 0.20 * s)) - 0.019 * s)), "own", zone, 220, band, size=0.0085 * s, follow=b.fixed(0), far=60, cover=False)
    m.wear(laid(f, 0.007 * s, strip(-0.0035 * s, 0.0035 * s, hem, b.shoulder[2] - 0.20 * s)), "own", zone, 20, BLACK, size=0.0045 * s, follow=b.fixed(0), far=0, cover=False)


def buttons(m, places, colour=0x2A2320, size=0.0085):
    """Round buttons at `(x, z)`, on the front of a top."""
    s = m.body.scale
    dots = where(lambda x, y, z: np.maximum(np.minimum.reduce([np.hypot(x - a, z - c) for a, c in places]) - size * s, y))
    patch(m, dots, 0.010, "own", colour, 14 * len(places), size=0.0042)


def sash(m, z, colour, finish="own", broad=0.020, knot=True):
    """A belt of cloth over a coat or dress."""
    s = m.body.scale
    patch(m, where(lambda x, y, z_: np.maximum(np.abs(z_ - z) - broad * s, np.abs(x) - 0.19 * s)), 0.009, finish, colour, 130, far=26, size=0.008, on=m.top.trunk if m.top.trunk else None)
    if knot:
        patch(m, strip(-0.022 * s, 0.022 * s, z - 0.026 * s, z + 0.026 * s), 0.014, finish, dimmed(colour, 0.7), 24, size=0.007, on=m.top.trunk)
