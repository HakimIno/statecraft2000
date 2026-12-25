"""Pictures of twigs and flowers, photographed from modelled leaves.

A plant is made of cards that carry these pictures, cut out by their mask. Each
layer holds four pictures of 256 px in the layout that the client uploads:
  <layer>_color.png    how much leaf, petal and wood there is, in place of red,
                       green and blue, each about one half where it is alone;
                       ambient occlusion in alpha
  <layer>_surface.png  normal x and y (y up), roughness, mask

The client paints them: it multiplies the first channel by the colour of the
plant's leaves, the second by that of its petals and the third by a pale wood.
"""
import math
import struct
import zlib

import bpy
import numpy as np
from mathutils import Matrix, Vector

SIDE = 256
# Rendered this much larger, for soft edges.
FINE = 2
# Pixels between a picture and the next one.
MARGIN = 6
LEAF, PETAL, WOOD = 0, 1, 2


class Press:
    """Leaves and flowers laid out on a square from -1 to 1, seen from above.
    Up in the picture is y."""

    def __init__(self, seed):
        self.points, self.faces, self.tones = [], [], []
        self.random = np.random.default_rng(seed)

    def grid(self, rows, tones):
        """Join rows of points into a sheet."""
        start, wide = len(self.points), len(rows[0])
        for row, own in zip(rows, tones):
            self.points += row
            self.tones += own
        for j in range(len(rows) - 1):
            for i in range(wide - 1):
                a = start + j * wide + i
                self.faces.append((a, a + 1, a + wide + 1, a + wide))

    def leaf(self, at, heading, length, width, tone=1.0, kind=LEAF, shape="oval", pitch=0.25, roll=0.0, curl=0.25, fold=0.35):
        """One leaf from its stalk at `at`. `heading` turns from the right."""
        turn = Matrix.Rotation(heading, 3, "Z") @ Matrix.Rotation(-pitch, 3, "Y") @ Matrix.Rotation(roll, 3, "X")
        at, rows, tones = Vector(at), [], []
        for t in np.linspace(0, 1, 8):
            w = {
                "oval": lambda: math.sin(math.pi * t**0.78) ** 0.85,
                "lance": lambda: math.sin(math.pi * t**0.55) ** 0.9 * (1 - 0.25 * t),
                "round": lambda: math.sqrt(max(0, 1 - (2 * t - 1) ** 2)),
                "petal": lambda: math.sin(math.pi * min(1, 0.12 + 0.80 * t)) ** 0.7,
                "blade": lambda: (1 - t) ** 0.55 * (0.7 + 0.3 * t),
            }[shape]()
            row, own = [], []
            for s in (-1, -0.5, 0, 0.5, 1):
                side = s * w * width / 2
                local = Vector((t * length, side, abs(side) * fold - curl * length * t * t))
                row.append(at + turn @ local)
                value = tone * (0.86 + 0.20 * t) * (1.10 if s == 0 and kind == LEAF else 1.0 - 0.06 * abs(s))
                own.append(tuple(value if k == kind else 0.0 for k in range(3)))
            rows.append(row)
            tones.append(own)
        self.grid(rows, tones)

    def fan(self, at, heading, size, tone, roll=0.0, pitch=0.2):
        """A ginkgo leaf: a fan with a notch."""
        turn = Matrix.Rotation(heading, 3, "Z") @ Matrix.Rotation(-pitch, 3, "Y") @ Matrix.Rotation(roll, 3, "X")
        at, rows, tones = Vector(at), [], []
        for r in (0.0, 0.35, 0.7, 1.0):
            row, own = [], []
            for k in range(13):
                a = math.radians(-62 + 124 * k / 12)
                reach = 1 - 0.34 * math.exp(-((k - 6) / 0.8) ** 2) - 0.05 * (k % 2)
                far = size * (0.30 + 0.70 * r * reach)
                row.append(at + turn @ Vector((far * math.cos(a), far * math.sin(a), 0.05 * size * math.cos(a * 6) * r)))
                own.append((tone * (0.85 + 0.25 * r) * (0.94 + 0.12 * (k % 2)), 0, 0))
            rows.append(row)
            tones.append(own)
        self.grid(rows, tones)
        self.stem([at, at + turn @ Vector((size * 0.32, 0, 0))], 0.012, LEAF, tone)

    def star(self, at, heading, size, tone, roll=0.0, pitch=0.2):
        """A maple leaf: lobes from one point."""
        for turn, long in ((0, 1.0), (0.62, 0.92), (-0.62, 0.92), (1.3, 0.72), (-1.3, 0.72), (2.05, 0.42), (-2.05, 0.42)):
            self.leaf(at, heading + turn, size * long, size * 0.36, tone * (1 - 0.05 * abs(turn)), LEAF, "lance", pitch, roll, 0.12, 0.2)

    def stem(self, points, radius, kind=WOOD, tone=0.8):
        """A thin strip along a line."""
        points = [Vector(p) for p in points]
        rows = []
        for i, p in enumerate(points):
            way = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
            side = Vector((-way.y, way.x, 0)) * radius * (1 - 0.6 * i / max(1, len(points) - 1))
            rows.append([p - side, p + Vector((0, 0, radius)), p + side])
        own = tuple(tone if k == kind else 0.0 for k in range(3))
        self.grid(rows, [[own] * 3 for _ in rows])

    def flower(self, at, size, tone=1.0, petals=5, lean=(0.0, 0.0), shape="petal", wide=0.95, cup=0.35, eye=0.2):
        at = Vector(at)
        first = self.random.random() * math.tau
        for k in range(petals):
            a = first + math.tau * k / petals
            pitch = cup + lean[0] * math.cos(a) + lean[1] * math.sin(a)
            self.leaf(at, a, size, size * wide * 5 / max(petals, 4), tone * self.random.uniform(0.92, 1.06), PETAL, shape, pitch, 0, 0.15, 0.15)
        if eye:
            for k in range(6):
                a = math.tau * k / 6
                self.leaf(at + Vector((0, 0, size * 0.16)), a, size * eye, size * eye, 1.6, WOOD, "round", 0.3, 0, 0, 0)


def scatter(p, count, reach=0.86, lift=0.5, boughs=11):
    """Places on twigs that spread over a disc, from the back to the front: x, y,
    z, a direction outward and how far forward the place is. Twigs differ in length
    and thin out toward their ends, so sky shows between them."""
    first = p.random.random() * math.tau
    ways = [first + math.tau * (k + p.random.uniform(-0.3, 0.3)) / boughs for k in range(boughs)]
    long = p.random.uniform(0.68, 1.12, boughs)
    for i in range(count):
        level = i / count
        k = p.random.integers(boughs)
        t = p.random.random() ** 0.70
        r = min(reach * long[k] * t, 0.88)
        a = ways[k] + p.random.normal() * 0.075 / max(t, 0.16) * (1.15 - 0.55 * t)
        yield r * math.cos(a), r * math.sin(a), lift * level, a, level


def tone(p, level, low=0.62, high=1.12):
    return (low + (high - low) * level) * p.random.uniform(0.88, 1.12)


def twigs(p, count, reach=0.7, kind=WOOD):
    for k in range(count):
        a = math.tau * k / count + p.random.normal() * 0.2
        bend = p.random.normal() * 0.25
        p.stem([(r * math.cos(a + bend * r), r * math.sin(a + bend * r), -0.05) for r in np.linspace(0, reach, 5)], 0.016, kind, 0.55)


# The pictures


def broad(p):
    twigs(p, 9)
    for x, y, z, a, level in scatter(p, 520, 0.92, boughs=15):
        p.leaf((x, y, z), a + p.random.normal() * 0.9, p.random.uniform(0.085, 0.130), 0.052, tone(p, level), pitch=p.random.normal() * 0.35, roll=p.random.normal() * 0.5)


def fine(p):
    twigs(p, 9)
    for x, y, z, a, level in scatter(p, 640, 0.94, boughs=17):
        p.leaf((x, y, z), a + p.random.normal() * 1.0, p.random.uniform(0.070, 0.105), 0.042, tone(p, level), pitch=p.random.normal() * 0.4, roll=p.random.normal() * 0.6)


def needles(p):
    """A bough of a cedar that grows upward, in flat sprays."""
    p.stem([(0, -0.93, 0), (0.02, 0, 0.05), (0, 0.9, 0)], 0.03, WOOD, 0.5)
    for i in range(34):
        t = i / 34
        side = 1 if i % 2 else -1
        a = math.pi / 2 - side * (1.05 - 0.35 * t)
        long = 0.86 * (1 - t) ** 0.7 + 0.12
        root = Vector((0, -0.86 + 1.62 * t, 0.02 + 0.10 * t))
        way = Vector((math.cos(a), math.sin(a), 0))
        for k in range(int(26 * long) + 6):
            u = k / (26 * long + 6)
            at = root + way * long * u + Vector((0, -0.10 * u * u, 0.05 * math.sin(u * 3)))
            for s in (-1, 1):
                p.leaf(at, a + s * (0.75 - 0.3 * u), 0.105 * (1.15 - 0.5 * u), 0.020, tone(p, 0.35 + 0.6 * u), LEAF, "blade", 0.15, 0, 0.1, 0)


def frond(p):
    """A palm leaf that grows to the right, for a strip along its rib."""
    p.stem([(-0.97, 0, 0.1), (0.62, 0, 0.1)], 0.026, LEAF, 1.05)
    for i in range(104):
        t = (i // 2) / 52
        side = 1 if i % 2 else -1
        long = 0.90 * math.sin(math.pi * min(0.10 + 0.86 * t, 1)) ** 0.55
        a = side * (1.28 - 0.72 * t) + p.random.normal() * 0.03
        p.leaf((-0.93 + 1.50 * t, 0, 0.02 * (i % 3)), a, long, 0.055, tone(p, p.random.random(), 0.8, 1.1), LEAF, "lance", 0, 0.5 * side, 0.02, 0.4)


def maple(p):
    twigs(p, 7)
    for x, y, z, a, level in scatter(p, 250, 0.90, boughs=14):
        p.star((x, y, z), a + p.random.normal() * 0.8, p.random.uniform(0.075, 0.115), tone(p, level), p.random.normal() * 0.4, p.random.normal() * 0.3)


def ginkgo(p):
    twigs(p, 6)
    for x, y, z, a, level in scatter(p, 330, 0.90, boughs=14):
        p.fan((x, y, z), a + p.random.normal() * 0.8, p.random.uniform(0.075, 0.110), tone(p, level), p.random.normal() * 0.4, p.random.normal() * 0.3)


def blossom(p):
    """Cherry flowers along twigs, with a few young leaves."""
    twigs(p, 8, 0.85)
    for x, y, z, a, level in scatter(p, 16, 0.8, 0.2):
        p.leaf((x, y, z), a, 0.20, 0.08, 0.9)
    for x, y, z, _, level in scatter(p, 150, 0.80, 0.55):
        lean = p.random.normal(size=2) * 0.45
        p.flower((x, y, z), p.random.uniform(0.075, 0.105), tone(p, level, 0.82, 1.08), 5, lean)


def tuft(p):
    """Pine needles in brushes at the ends of twigs, with sky between them."""
    twigs(p, 8, 0.62)
    for x, y, z, a, level in scatter(p, 46, 0.84, boughs=12):
        long = p.random.uniform(0.15, 0.24)
        for _ in range(26):
            # Most point the way the twig grows.
            b = a + p.random.normal() * 0.95
            p.leaf((x, y, z), b, long * p.random.uniform(0.7, 1.1), 0.016, tone(p, level, 0.60, 1.15), LEAF, "blade", p.random.uniform(0.0, 0.7), 0, 0.05, 0)


def willow(p):
    """Strands that hang down from the top."""
    for k in range(13):
        x = -0.84 + 1.68 * k / 12 + p.random.normal() * 0.03
        long = p.random.uniform(1.45, 1.86)
        sway = p.random.normal() * 0.05
        line = [(x + sway * math.sin(t * 3), 0.93 - long * t, 0.1 * (k % 3)) for t in np.linspace(0, 1, 9)]
        p.stem(line, 0.010, LEAF, 0.8)
        for i in range(46):
            t = i / 46
            side = 1 if i % 2 else -1
            at = (x + sway * math.sin(t * 3), 0.93 - long * t, 0.02 + 0.1 * (k % 3))
            p.leaf(at, -math.pi / 2 + side * p.random.uniform(0.25, 0.75), p.random.uniform(0.13, 0.19), 0.036, tone(p, p.random.random(), 0.7, 1.15), LEAF, "lance", 0, side * 0.4)


def bamboo(p):
    for k in range(11):
        a = p.random.random() * math.tau
        r = 0.55 * math.sqrt(p.random.random())
        cx, cy, z = r * math.cos(a), r * math.sin(a), 0.4 * k / 11
        p.stem([(0, 0, 0), (cx, cy, z)], 0.012, LEAF, 0.8)
        first = p.random.random() * math.tau
        for i in range(6):
            p.leaf((cx, cy, z + 0.01 * i), first + i * 0.62 + p.random.normal() * 0.15, p.random.uniform(0.30, 0.44), 0.062, tone(p, k / 11), LEAF, "lance", 0.1, p.random.normal() * 0.3, 0.25)


def azalea(p):
    """Small leaves under open flowers."""
    twigs(p, 7)
    for x, y, z, a, level in scatter(p, 210, 0.80, 0.35):
        p.leaf((x, y, z), a + p.random.normal() * 0.9, p.random.uniform(0.12, 0.17), 0.066, tone(p, level), pitch=p.random.normal() * 0.3, roll=p.random.normal() * 0.4)
    for x, y, z, _, level in scatter(p, 40, 0.76, 0.25):
        p.flower((x, y, 0.38 + z), p.random.uniform(0.105, 0.14), tone(p, level, 0.85, 1.1), 5, p.random.normal(size=2) * 0.35)


def plume(p):
    """Silver grass: blades from the foot and feathers above them."""
    for i in range(70):
        level = i / 70
        a = math.pi / 2 + p.random.normal() * 0.34
        x = p.random.normal() * 0.10
        p.leaf((x, -0.95, 0.2 * level), a, p.random.uniform(0.9, 1.55), 0.030, tone(p, level, 0.6, 1.1), LEAF, "blade", 0, 0, 0, 0)
    for k in range(9):
        a = math.pi / 2 + (k - 4) * 0.115
        way = Vector((math.cos(a), math.sin(a), 0))
        foot, long = Vector((0, -0.9, 0.3)), p.random.uniform(1.35, 1.75)
        p.stem([foot, foot + way * long], 0.010, WOOD, 0.8)
        for i in range(60):
            t = i / 60
            at = foot + way * long * (0.68 + 0.32 * t)
            side = 1 if i % 2 else -1
            p.leaf(at, a + side * (0.42 - 0.2 * t), 0.17 * (1.1 - 0.6 * t), 0.022, p.random.uniform(0.85, 1.15), PETAL, "blade", 0, 0, 0.1 * side, 0)


def hydrangea(p):
    for x, y, z, a, level in scatter(p, 46, 0.70, 0.2):
        p.leaf((x, y, z), a + p.random.normal() * 0.4, p.random.uniform(0.30, 0.38), 0.20, tone(p, level), pitch=0.1)
    for cx, cy, size in ((-0.38, 0.36, 0.40), (0.42, 0.30, 0.37), (0.02, -0.40, 0.42), (-0.60, -0.28, 0.27), (0.62, -0.30, 0.28)):
        for i in range(70):
            r, a = math.sqrt(i / 70), i * 2.39996
            x, y = r * math.cos(a), r * math.sin(a)
            dome = math.sqrt(max(0, 1 - r * r))
            p.flower((cx + size * 0.88 * x, cy + size * 0.88 * y, 0.35 + size * 0.7 * dome), 0.062, (0.62 + 0.46 * dome) * p.random.uniform(0.9, 1.1), 4, (-x * 0.5, -y * 0.5), "round", 0.80, 0.1, 0)


def feather(p):
    """Leaves of many leaflets, as on a rain tree."""
    for k in range(17):
        a = math.tau * k / 17 * 2.0 + p.random.normal() * 0.2
        level = k / 17
        r = p.random.uniform(0.0, 0.32)
        cx, cy, z = r * math.cos(a), r * math.sin(a), 0.35 * level
        long = p.random.uniform(0.48, 0.60)
        way, own = Vector((math.cos(a), math.sin(a), 0)), tone(p, level)
        p.stem([Vector((cx, cy, z)), Vector((cx, cy, z)) + way * long], 0.009, LEAF, own)
        for i in range(24):
            t = (i // 2 + 1) / 12.5
            side = 1 if i % 2 else -1
            p.leaf(Vector((cx, cy, z)) + way * long * t, a + side * 1.05, 0.145 * (1.1 - 0.5 * abs(t - 0.45)), 0.060, own * p.random.uniform(0.9, 1.1), LEAF, "oval", 0, side * 0.4, 0.05)


def tropic(p):
    """One large leaf that grows upward, split along its veins."""
    p.stem([(0, -0.96, 0.02), (0, 0.80, 0.02)], 0.030, LEAF, 1.25)
    for i in range(26):
        t = (i // 2) / 13
        side = 1 if i % 2 else -1
        long = 0.80 * math.sin(math.pi * min(0.16 + 0.80 * t, 1)) ** 0.7 + 0.05
        a = math.pi / 2 - side * (1.45 - 0.95 * t)
        p.leaf((0, -0.70 + 1.42 * t, 0.002 * i), a, long, 0.165, tone(p, p.random.random(), 0.82, 1.1), LEAF, "lance", 0, side * 0.35, 0.05, 0.35)


def spears(p):
    """Stiff upright blades with a pale edge."""
    for i in range(15):
        x = -0.5 + (i * 0.618 % 1.0)
        a = math.pi / 2 - x * 0.75
        long = p.random.uniform(1.35, 1.82) * (1 - 0.35 * abs(x))
        for wide, own, z in ((0.17, 1.35, 0.0), (0.115, tone(p, p.random.random(), 0.6, 0.95), 0.012)):
            p.leaf((x * 0.45, -0.95, 0.03 * i + z), a, long * (1 - z), wide, own, LEAF, "blade", 0, 0, 0, 0.25)


def tulip(p):
    """Flowers on stalks, from the side."""
    for i in range(24):
        x = p.random.uniform(-0.72, 0.72)
        p.leaf((x, -0.96, 0.01 * i), math.pi / 2 + p.random.normal() * 0.22, p.random.uniform(0.7, 1.15), 0.11, tone(p, i / 24, 0.6, 1.05), LEAF, "lance", 0, p.random.normal() * 0.4, 0, 0.4)
    for k in range(8):
        x = -0.74 + 1.48 * k / 7 + p.random.normal() * 0.03
        top = p.random.uniform(0.30, 0.62)
        p.stem([(x, -0.95, 0.3), (x + 0.02, top, 0.3)], 0.014, LEAF, 0.95)
        for turn, own in ((0.32, 0.72), (-0.32, 0.78), (0.0, 1.0), (0.17, 0.92), (-0.17, 0.95)):
            p.leaf((x + 0.02, top - 0.02, 0.32 + own * 0.1), math.pi / 2 + turn, 0.32, 0.17, own, PETAL, "oval", 0, 0, -0.05, 0.5)


def lavender(p):
    for i in range(90):
        level = i / 90
        p.leaf((p.random.uniform(-0.6, 0.6), -0.96, 0.1 * level), math.pi / 2 + p.random.normal() * 0.35, p.random.uniform(0.45, 0.85), 0.034, tone(p, level), LEAF, "blade", 0, 0, 0, 0)
    for k in range(17):
        x = -0.62 + 1.24 * k / 16
        a = math.pi / 2 - x * 0.35 + p.random.normal() * 0.04
        way = Vector((math.cos(a), math.sin(a), 0))
        foot, long = Vector((x * 0.8, -0.9, 0.2)), p.random.uniform(1.35, 1.78)
        p.stem([foot, foot + way * long], 0.009, LEAF, 0.9)
        for i in range(30):
            t = i / 30
            side = (-1, 1, 0)[i % 3]
            p.leaf(foot + way * long * (0.60 + 0.40 * t) + Vector((0, 0, 0.02 * (i % 3))), a + side * 0.75, 0.075, 0.050, p.random.uniform(0.75, 1.2), PETAL, "oval", 0.2)


def daisy(p):
    """A carpet of round flowers from above."""
    for x, y, z, a, level in scatter(p, 190, 0.80, 0.25):
        p.leaf((x, y, z), a + p.random.normal(), p.random.uniform(0.14, 0.22), 0.085, tone(p, level), pitch=0.2, roll=p.random.normal() * 0.3)
    for i in range(44):
        r, a = 0.76 * math.sqrt((i + 0.5) / 44), i * 2.39996
        p.flower((r * math.cos(a), r * math.sin(a), 0.34 + 0.05 * p.random.random()), p.random.uniform(0.105, 0.135), p.random.uniform(0.85, 1.12), 11, p.random.normal(size=2) * 0.2, "petal", 0.95, 0.12, 0.34)


def cabbage(p):
    """A head of leaves from above."""
    for i in range(30):
        level = i / 30
        a = i * 2.39996
        p.leaf((0.05 * math.cos(a), 0.05 * math.sin(a), 0.3 * level), a, 0.92 * (1 - 0.72 * level), 0.72 * (1 - 0.6 * level), (0.72 + 0.62 * level) * p.random.uniform(0.94, 1.06), LEAF, "round", 0.1 + 0.9 * level, 0, 0.1, 0.45)


def bare(p, boughs, reach, spread_, forks=(5, 4, 3), sag=0.0, thick=0.020):
    """What is left of a clump in winter: boughs that fork down to fine twigs."""

    def grow(at, heading, long, radius, level):
        points, a = [at], heading
        steps = 6 if level < 2 else 4
        for _ in range(steps):
            a += p.random.normal() * 0.13 - sag * math.cos(a) * 0.1
            x, y, z = points[-1]
            x, y = x + long / steps * math.cos(a), y + long / steps * math.sin(a)
            if math.hypot(x, y) > 0.93:
                break
            points.append((x, y, z + 0.004))
        if len(points) < 2:
            return
        p.stem(points, max(radius, 0.0052), WOOD, p.random.uniform(0.70, 0.95) * (0.8 + 0.12 * level))
        if level == len(forks):
            return
        side = p.random.choice([-1, 1])
        for k in range(forks[level]):
            t = 0.28 + 0.72 * (k + p.random.uniform(0.2, 0.8)) / forks[level]
            i = min(int(t * (len(points) - 1)), len(points) - 2)
            u = t * (len(points) - 1) - i
            root = tuple(q + (r - q) * u for q, r in zip(points[i], points[i + 1]))
            side = -side
            grow(root, a + side * p.random.uniform(0.45, 0.95) * spread_, long * p.random.uniform(0.44, 0.66), radius * 0.56, level + 1)

    first = p.random.random() * math.tau
    for k in range(boughs):
        a = first + math.tau * (k + p.random.uniform(-0.3, 0.3)) / boughs
        grow((0.0, 0.0, 0.01 * k), a, reach * p.random.uniform(0.75, 1.05), thick, 0)


def twig_broad(p):
    bare(p, 8, 0.80, 1.0)


def twig_fine(p):
    bare(p, 11, 0.86, 0.8, (5, 4, 4), 0.0, 0.015)


def twig_upright(p):
    """Twigs that sweep to one side, as they do near the top of a crown."""
    bare(p, 9, 0.84, 0.7, (6, 4, 3), 0.8, 0.017)


def twig_hanging(p):
    """Bare strands of a willow."""
    for k in range(30):
        x = -0.86 + 1.72 * k / 29 + p.random.normal() * 0.02
        long, sway = p.random.uniform(1.2, 1.86), p.random.normal() * 0.06
        p.stem([(x + sway * math.sin(t * 3), 0.93 - long * t, 0.01 * (k % 5)) for t in np.linspace(0, 1, 10)], 0.0085, WOOD, p.random.uniform(0.7, 1.05))


def tuft_of(p, blades, tall, wide, foot=0.13, green=LEAF):
    """Blades that rise from one foot and arch out to all sides."""
    for i in range(blades):
        level = i / blades
        x = p.random.normal() * foot
        out = np.clip(x / foot * 0.5 + p.random.normal() * 0.7, -2, 2)
        a, long = math.pi / 2 - out * 0.30, tall * p.random.uniform(0.45, 1.0) * (1.08 - 0.30 * level)
        bend = -out * p.random.uniform(0.15, 0.75)
        own = tone(p, level, 0.60, 1.12)
        at, points = Vector((x, -0.95, 0.15 * level)), []
        for _ in range(8):
            points.append(tuple(at))
            at = at + Vector((math.cos(a), math.sin(a), 0)) * long / 8
            at.x = max(-0.95, min(0.95, at.x))
            a += bend / 8
        rows, tones = [], []
        for k, q in enumerate(points):
            t = k / 7
            half = wide * p.random.uniform(0.8, 1.2) * (1 - t) ** 0.6 / 2 + 0.003
            rows.append([Vector(q) - Vector((half, 0, 0)), Vector(q) + Vector((0, 0, 0.004)), Vector(q) + Vector((half, 0, 0))])
            # Its foot lies in the shade of the others, and its tip is dry.
            value = own * (0.45 + 0.75 * t)
            tones.append([tuple(value if c == green else 0.0 for c in range(3))] * 3)
        p.grid(rows, tones)


def panicle(p, count, tall):
    """Stalks with loose, drooping seed heads."""
    for i in range(count):
        x, a = p.random.normal() * 0.10, math.pi / 2 + p.random.normal() * 0.22
        a -= x * 1.2
        long, bend, own = tall * p.random.uniform(0.75, 1.0), p.random.normal() * 0.35, p.random.uniform(0.8, 1.15)
        at, line = Vector((x, -0.95, 0.2 + 0.004 * i)), []
        for _ in range(12):
            line.append(tuple(at))
            at = at + Vector((math.cos(a), math.sin(a), 0)) * long / 12
            a += bend / 12
        p.stem(line, 0.0065, PETAL, own)
        for k in range(26):
            t = 0.70 + 0.30 * k / 26
            u = t * 11
            n = min(int(u), 10)
            root = Vector(line[n]).lerp(Vector(line[n + 1]), u - n)
            side = 1 if k % 2 else -1
            p.leaf(root, a + side * p.random.uniform(0.35, 0.8), 0.10 * (1.25 - t) / 0.55, 0.009, own * p.random.uniform(0.85, 1.15), PETAL, "blade", 0, 0, side * 0.1, 0)


def sward(p):
    """A tuft of long grass from the side."""
    tuft_of(p, 230, 1.72, 0.022)
    panicle(p, 5, 1.7)


def straw(p):
    """A tuft that has flowered, with old stalks above its green."""
    tuft_of(p, 90, 1.25, 0.020)
    tuft_of(p, 90, 1.45, 0.016, green=PETAL)
    panicle(p, 17, 1.78)


def bramble(p):
    """Leaves of undergrowth, small and large, with gaps and a few bare canes."""
    for k in range(9):
        a = math.tau * k / 9 + p.random.normal() * 0.2
        p.stem([(r * math.cos(a + 0.4 * r), r * math.sin(a + 0.4 * r), 0.3 * r) for r in np.linspace(0, 0.9, 6)], 0.010, WOOD, 0.75)
    for x, y, z, a, level in scatter(p, 760, 0.95, boughs=23):
        size = p.random.uniform(0.06, 0.135)
        p.leaf((x, y, z), a + p.random.normal() * 1.0, size, size * p.random.uniform(0.42, 0.62), tone(p, level, 0.5, 1.15), pitch=p.random.normal() * 0.45, roll=p.random.normal() * 0.6)


def bracken(p):
    """Fronds that spread from the middle, and herbs between them."""
    for i in range(150):
        a, r = p.random.random() * math.tau, 0.85 * math.sqrt(p.random.random())
        p.leaf((r * math.cos(a), r * math.sin(a), 0), a + p.random.normal(), p.random.uniform(0.07, 0.12), 0.05, tone(p, 0.1), pitch=p.random.normal() * 0.3)
    for k in range(13):
        a = math.tau * k / 13 * 2 + p.random.normal() * 0.2
        long, own = p.random.uniform(0.62, 0.92), tone(p, k / 13, 0.7, 1.1)
        way = Vector((math.cos(a), math.sin(a), 0))
        root = Vector((0, 0, 0.1 + 0.02 * k))
        p.stem([root, root + way * long], 0.008, LEAF, own)
        for i in range(44):
            t = (i // 2 + 2) / 24
            side = 1 if i % 2 else -1
            p.leaf(root + way * long * t, a + side * 1.05, 0.21 * (1.12 - t) + 0.02, 0.034, own * p.random.uniform(0.88, 1.12), LEAF, "lance", 0, side * 0.3, 0.05)


# Four to a layer: the upper ones first, from the left. A card whose leaves fall
# takes the picture at the same place in `twigs`.
LAYERS = {
    "sprigs": (broad, fine, needles, frond),
    "boughs": (maple, ginkgo, blossom, tuft),
    "strands": (plume, bamboo, azalea, willow),
    "blooms": (hydrangea, feather, tropic, spears),
    "beds": (tulip, lavender, daisy, cabbage),
    "twigs": (twig_broad, twig_fine, twig_upright, twig_hanging),
    "wild": (sward, straw, bramble, bracken),
}
PLACES = {f.__name__: (layer, k) for layer, own in LAYERS.items() for k, f in enumerate(own)}


def shoot(press, samples=20):
    """The picture as channels, normals and mask, from the top down."""
    scene = bpy.context.scene
    mesh = bpy.data.meshes.new("leaves")
    mesh.from_pydata([tuple(p) for p in press.points], [], press.faces)
    tint = mesh.color_attributes.new("Tone", "FLOAT_COLOR", "POINT")
    tint.data.foreach_set("color", [c for t in press.tones for c in (*t, 1.0)])
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    thing = bpy.data.objects.new("leaves", mesh)
    scene.collection.objects.link(thing)
    material = bpy.data.materials.new("leaves")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    out, glow = nodes.new("ShaderNodeOutputMaterial"), nodes.new("ShaderNodeEmission")
    links.new(glow.outputs[0], out.inputs["Surface"])
    mesh.materials.append(material)
    tone_, shade = nodes.new("ShaderNodeVertexColor"), nodes.new("ShaderNodeAmbientOcclusion")
    tone_.layer_name = "Tone"
    shade.samples, shade.inputs["Distance"].default_value = 6, 0.28
    dim = nodes.new("ShaderNodeMapRange")
    dim.inputs["To Min"].default_value, dim.inputs["To Max"].default_value = 0.30, 1.0
    links.new(shade.outputs["AO"], dim.inputs["Value"])
    mix = nodes.new("ShaderNodeVectorMath")
    mix.operation = "MULTIPLY"
    links.new(tone_.outputs["Color"], mix.inputs[0])
    links.new(dim.outputs["Result"], mix.inputs[1])
    half = nodes.new("ShaderNodeVectorMath")
    half.operation = "SCALE"
    half.inputs["Scale"].default_value = 0.5
    links.new(mix.outputs[0], half.inputs[0])
    place = nodes.new("ShaderNodeNewGeometry")
    code = nodes.new("ShaderNodeVectorMath")
    code.operation = "MULTIPLY_ADD"
    code.inputs[1].default_value = code.inputs[2].default_value = (0.5, 0.5, 0.5)
    links.new(place.outputs["Normal"], code.inputs[0])

    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    camera.data.type, camera.location = "ORTHO", (0, 0, 10)
    camera.data.ortho_scale = 2 * SIDE / (SIDE - 2 * MARGIN)
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = samples, False, 0
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = SIDE * FINE
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    shots = []
    for source in (half, code):
        links.new(source.outputs[0], glow.inputs["Color"])
        path = bpy.app.tempdir + "shot.exr"
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(path, check_existing=False)
        image.colorspace_settings.name = "Non-Color"
        pixels = np.empty((SIDE * FINE) ** 2 * 4, np.float32)
        image.pixels.foreach_get(pixels)
        bpy.data.images.remove(image)
        shots.append(pixels.reshape(SIDE * FINE, SIDE * FINE, 4)[::-1])
    for o in (thing, camera):
        bpy.data.objects.remove(o)
    small = [s.reshape(SIDE, FINE, SIDE, FINE, 4).mean(axis=(1, 3)) for s in shots]
    mask = small[0][..., 3]
    # What lies beyond the edge takes the nearest colour, so that the small
    # copies of the picture stay as bright as the leaves.
    paint, normal = (bleed(s[..., :3], mask) for s in small)
    return paint, normal * 2 - 1, mask


def bleed(paint, mask):
    """Undo the mask, then spread the colour over what it leaves out."""
    own = paint / np.maximum(mask, 1e-3)[..., None]
    total, weight = np.zeros_like(paint), np.zeros(mask.shape)
    held, share, size = paint.copy(), mask.copy(), 1
    while size < SIDE:
        size *= 2
        blocks = SIDE // size
        near = held.reshape(blocks, size, blocks, size, 3).sum(axis=(1, 3))
        much = share.reshape(blocks, size, blocks, size).sum(axis=(1, 3))
        wide = np.repeat(np.repeat(near / np.maximum(much, 1e-6)[..., None], size, 0), size, 1)
        known = np.repeat(np.repeat(much > 0.02, size, 0), size, 1) & (weight == 0)
        total[known], weight[known] = wide[known], 1
    fill = np.clip(mask * 4, 0, 1)[..., None]
    return own * fill + total * (1 - fill)


def bake(layer):
    """The two images of a layer as uint8 RGBA."""
    colour, surface = np.zeros((2 * SIDE, 2 * SIDE, 4)), np.zeros((2 * SIDE, 2 * SIDE, 4))
    for k, draw in enumerate(LAYERS[layer]):
        press = Press(sum(map(ord, draw.__name__)))
        draw(press)
        paint, normal, mask = shoot(press)
        # Each channel averages one half where it is alone.
        for c in range(3):
            alone = (paint[..., c] > 0.8 * paint.sum(axis=2)) & (mask > 0.8)
            if c != WOOD and alone.sum() > 200:
                paint[..., c] *= 0.5 / paint[..., c][alone].mean()
        x, y = k % 2 * SIDE, k // 2 * SIDE
        colour[y : y + SIDE, x : x + SIDE, :3] = np.clip(paint, 0, 1) ** (1 / 2.2)
        colour[y : y + SIDE, x : x + SIDE, 3] = 1
        surface[y : y + SIDE, x : x + SIDE] = np.dstack((normal[..., :2] * 0.5 + 0.5, np.full(mask.shape, 0.6), mask))
    return [(np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8) for a in (colour, surface)]


def write_png(path, pixels):
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    height, width, _ = pixels.shape
    rows = b"".join(b"\0" + row.tobytes() for row in pixels)
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def save(layer, folder):
    for kind, pixels in zip(("color", "surface"), bake(layer)):
        write_png(folder / f"{layer}_{kind}.png", pixels)
