"""The plants of the game's four countries, in metres.

Each function grows one plant at any level of detail. The client scales it to
the height it wants, gives its leaves and flowers their colours, and decides
where it stands ([flora.rs](../../apps/client/src/flora.rs)).
"""
import math

import numpy as np

from grow import FAR, FINE, curve, unit

GREY, BROWN, DARK, PALE = 0x7C7064, 0x6B4E38, 0x4A382C, 0x8A8272


def spread(p, count, low, high, out, size, first=0.0, loose=0.12):
    """Clumps up a crown, turning by the golden angle. `out` and `size` tell for a
    share of the height how far out they are and how large."""
    clumps = []
    for i in range(count):
        t = (i + 0.5) / count
        a = first + i * 2.399963 + p.random.normal() * 0.12
        r = out(t) * (1 + p.random.normal() * loose)
        s = np.asarray(size(t), float) * p.random.uniform(0.88, 1.12)
        clumps.append((np.array([r * math.cos(a), r * math.sin(a), low + (high - low) * t]), np.broadcast_to(s, 3)))
    return clumps


def boughs(p, stem, clumps, colour, thick=0.09, steep=0.75, lowest=0.3, sag=0.12):
    """A bough from the stem to every clump."""
    line = curve(stem, 30)
    top = line[-1][2]
    for c, _ in clumps:
        away = math.hypot(*(c[:2] - np.interp(c[2], [q[2] for q in line], [q[0] for q in line]) * np.array([1, 0])))
        z = max(lowest * top, min(c[2] - steep * away, top * 0.97))
        root = min(line, key=lambda q: abs(q[2] - z))
        if np.linalg.norm(c - root) < 0.3:
            continue
        middle = (root + c) / 2 + np.array([0, 0, -sag * away])
        own = thick * (1.25 - 0.75 * z / top)
        p.limb([root, middle, c], own, own * 0.28, colour, 4)


# Trees


def camphor(p):
    """A broad evergreen with a rounded crown on several boughs."""
    stem = [(0, 0, 0), (0.08, 0.05, 1.6), (-0.10, 0.10, 3.4), (0.05, 0, 6.4)]
    p.limb(stem, 0.27, 0.09, GREY, 7, flare=0.55)
    clumps = spread(p, 17, 3.3, 8.3, lambda t: 2.95 * math.sin(math.pi * (0.20 + 0.76 * t)) ** 0.7, lambda t: np.array([1.42, 1.42, 1.02]) * (1 - 0.22 * t))
    boughs(p, stem, clumps, GREY, 0.11)
    for c, s in clumps:
        p.clump(c, s, "broad", 0.64, 1.25, body=(0, 0, 4.6))
    p.hull(rings=7, sides=10)


def plane(p):
    """The tree of Chinese avenues: a tall pale trunk and an open crown."""
    stem = [(0, 0, 0), (0.05, 0, 3.2), (-0.12, 0.08, 6.0), (0, 0, 9.0)]
    p.limb(stem, 0.24, 0.08, PALE, 7, flare=0.35)
    clumps = spread(p, 15, 4.3, 10.4, lambda t: 2.5 * math.sin(math.pi * (0.22 + 0.72 * t)) ** 0.8, lambda t: np.array([1.25, 1.25, 1.12]) * (1 - 0.25 * t), loose=0.2)
    boughs(p, stem, clumps, PALE, 0.10, 0.95)
    for c, s in clumps:
        p.clump(c, s, "maple", 0.68, 1.45, heart=0.48, body=(0, 0, 6.2))
    p.hull(rings=7, sides=9)


def ginkgo(p):
    """Upright and pointed, with boughs that reach upward."""
    stem = [(0, 0, 0), (0.04, 0.02, 4), (0, 0, 10.6)]
    p.limb(stem, 0.20, 0.03, GREY, 6, flare=0.4)
    clumps = spread(p, 19, 2.6, 10.6, lambda t: 1.75 * (1 - t) ** 0.75 * min(1, 0.55 + 3 * t), lambda t: np.array([0.98, 0.98, 1.05]) * (1 - 0.52 * t))
    boughs(p, stem, clumps, GREY, 0.07, 1.3)
    for c, s in clumps:
        p.clump(c, s, "ginkgo", 0.54, 1.2, body=(0, 0, 5.4))
    p.hull(rings=8, sides=8)


def cherry(p):
    """Low forks, a wide crown and clouds of flowers."""
    p.limb([(0, 0, 0), (0.12, 0.02, 0.8), (0.05, 0.05, 1.5)], 0.21, 0.15, DARK, 4, flare=0.5)
    clumps = spread(p, 17, 2.5, 5.6, lambda t: 2.85 * math.cos(math.pi * 0.5 * t ** 1.5) + 0.15, lambda t: np.array([1.05, 1.05, 0.66]) * (1 - 0.1 * t), loose=0.16)
    for k in range(5):
        a = k * math.tau / 5 + 0.3
        way = np.array([math.cos(a), math.sin(a), 0])
        p.limb([(0.05, 0.05, 1.4), way * 0.9 + (0, 0, 2.5), way * 1.9 + (0, 0, 3.7)], 0.12, 0.05, DARK, 5)
    boughs(p, [(0, 0, 1.2), (0, 0, 4.6)], clumps, DARK, 0.06, 0.5)
    for c, s in clumps:
        p.clump(c, s, "blossom", 0.49, 1.45, body=(0, 0, 2.6), petals=0.85, dark=0.30, tone=0.52)
    p.hull(petals=0.86, rings=6, sides=10)


def maple(p):
    """A small tree in layers, as in a garden of Kyoto."""
    p.limb([(0, 0, 0), (0.22, 0, 0.8), (0.05, 0.12, 1.7), (0.3, 0.05, 3.2)], 0.13, 0.04, DARK, 6, flare=0.45)
    clumps = []
    for i, (z, r, n, s) in enumerate(((1.75, 1.65, 6, 0.95), (2.6, 1.35, 5, 0.92), (3.4, 0.85, 4, 0.85), (4.05, 0.0, 1, 0.85))):
        for k in range(n):
            a = k * math.tau / n + i * 0.7
            clumps.append((np.array([r * math.cos(a), r * math.sin(a), z + p.random.normal() * 0.12]), np.array([s, s, 0.36]) * p.random.uniform(0.9, 1.15)))
    boughs(p, [(0, 0, 0.6), (0.05, 0.12, 1.7), (0.3, 0.05, 3.4)], clumps, DARK, 0.045, 0.35)
    for c, s in clumps:
        p.clump(c, s, "maple", 0.42, 1.6, body=(0, 0, 1.4), flat=0.9)
    p.hull(rings=6, sides=10)


def zelkova(p):
    """A broom: boughs that fan out from one place."""
    p.limb([(0, 0, 0), (0.03, 0, 2.4)], 0.22, 0.16, GREY, 4, flare=0.45)
    clumps = spread(p, 17, 5.0, 9.0, lambda t: 3.0 * math.cos(math.pi * 0.5 * t ** 1.7) * (0.80 + 0.2 * t), lambda t: np.array([1.18, 1.18, 0.92]), loose=0.15)
    for k in range(8):
        a = k * math.tau / 8
        way = np.array([math.cos(a), math.sin(a), 0]) * (1.0 if k % 2 else 0.55)
        p.limb([(0.03, 0, 2.2), way * 0.75 + (0, 0, 4.0), way * 2.2 + (0, 0, 6.6)], 0.10, 0.035, GREY, 5)
    for c, s in clumps:
        p.clump(c, s, "fine", 0.56, 1.3, body=(0, 0, 5.2))
    p.hull(rings=7, sides=10)


def willow(p):
    """Curtains of thin twigs that hang almost to the ground."""
    stem = [(0, 0, 0), (0.25, 0, 1.4), (0.05, 0.15, 3.0), (0.2, 0, 5.2)]
    p.limb(stem, 0.25, 0.07, BROWN, 6, flare=0.4)
    clumps = spread(p, 9, 5.0, 6.9, lambda t: 1.9 * math.cos(math.pi * 0.5 * t ** 2), lambda t: np.array([1.25, 1.25, 0.72]))
    boughs(p, stem, clumps, BROWN, 0.09, 0.5)
    for c, s in clumps:
        p.clump(c, s, "fine", 0.54, 1.1, body=(0, 0, 4), tone=0.52)
    if p.level != FAR:
        count = 62 if p.level == FINE else 20
        for i in range(count):
            a, ring = i * 2.399963, i % 3
            r = (2.75, 2.1, 1.35)[ring] * p.toss.uniform(0.9, 1.1)
            top = (5.1, 5.9, 6.3)[ring] + p.toss.normal() * 0.25
            long = p.toss.uniform(1.35, 1.85) * (1.0 if ring else 0.95)
            out = np.array([math.cos(a), math.sin(a), 0])
            at = out * r + np.array([0, 0, top - long])
            wide = 0.36 if p.level == FINE else 0.72
            p.card(at, out + p.toss.normal(size=3) * 0.25 * (1, 1, 0), (0, 0, 1), long, "willow",
                   unit(out + (0, 0, 0.35)), p.toss.uniform(0.42, 0.58), p.toss.random(), wide)
    p.clumps.append((np.array([0, 0, 4.1]), np.array([2.75, 2.75, 2.5]) * 0.9))
    p.hull(rings=7, sides=10)


def pine(p):
    """A leaning trunk with red bark and flat clouds of needles."""
    stem = [(0, 0, 0), (0.55, 0.1, 1.9), (0.25, 0.3, 3.9), (0.85, 0.1, 5.8), (0.7, 0, 7.4)]
    p.limb(stem, 0.20, 0.06, 0x6F5242, 8, flare=0.4)
    clumps = [(np.array(c, float), np.array([r, r, 0.42 + 0.12 * r]) * p.random.uniform(0.95, 1.1)) for c, r in (
        ((2.2, 0.6, 3.6), 1.05), ((-1.5, 0.9, 4.3), 1.10), ((0.5, -1.9, 4.6), 0.95), ((2.5, -0.6, 5.3), 1.10), ((-0.9, -0.9, 5.7), 1.0),
        ((0.7, 1.7, 5.6), 1.05), ((1.7, 0.7, 6.6), 1.0), ((-0.2, 0.4, 6.9), 1.05), ((0.8, -0.3, 7.6), 1.15))]
    boughs(p, stem, clumps, 0x5E463A, 0.07, 0.15, sag=0.05)
    for c, s in clumps:
        p.clump(c, s, "tuft", 0.44, 1.75, body=c - (0, 0, 0.9), flat=0.6, heart=0.62)
    p.pads(most=9)


def cedar(p):
    """A tall dark cone: the forests of Japan and the avenues to its shrines."""
    p.limb([(0, 0, 0), (0, 0, 6), (0, 0, 12.6)], 0.24, 0.03, 0x634838, 6, flare=0.5)
    whorls = 15
    for k in range(whorls):
        t = k / whorls
        z, r = 1.7 + 11.0 * t, 1.95 * (1 - t) ** 0.8 + 0.22
        p.clumps.append((np.array([0, 0, z]), np.array([r, r, 0.75])))
        if p.level == FAR or p.level != FINE and k % 2:
            continue
        p.lump(np.array([0, 0, z]), np.array([r * 0.62, r * 0.62, 0.62 if p.level == FINE else 1.0]), 0.2, detail=0)
        count = (6 + int(5 * r)) if p.level == FINE else 5
        for j in range(count):
            a = math.tau * (j + p.toss.random() * 0.5) / count + k
            out = np.array([math.cos(a), math.sin(a), 0])
            size = (0.40 * r + 0.24) * (1 if p.level == FINE else 1.35)
            slope = unit(out + (0, 0, 0.18 - 0.35 * (1 - t)))
            at = np.array([0, 0, z]) + out * (r * p.toss.uniform(0.82, 1.08) - size) + (0, 0, p.toss.normal() * 0.18)
            p.card(at, (*(-out[:2] * 0.5), 1.0), slope, size, "needles", unit(out + (0, 0, 0.8)), p.toss.uniform(0.42, 0.58), p.toss.random(), 1.05)
            if p.level == FINE:
                p.card(at - (0, 0, 0.12), (-out[1], out[0], 0.25), slope, size * 0.85, "needles", unit(out + (0, 0, 0.3)), p.toss.uniform(0.38, 0.5), p.toss.random(), 0.8)
    if p.level != FAR:
        for a in (0, math.pi / 2):
            p.card((0, 0, 12.7), (math.cos(a), math.sin(a), 0), (0, 0, 1), 0.55, "needles", (0, 0, 1), 0.55, 0.5, 0.6)
    p.hull(rings=6, sides=8)


def bamboo(p):
    """A grove of culms whose tips lean out."""
    for k in range(19 if p.level == FINE else 10 if p.level else 4):
        a, r = k * 2.399963, 0.95 * math.sqrt(k / 17)
        foot = np.array([r * math.cos(a), r * math.sin(a), 0])
        way = np.array([math.cos(a), math.sin(a), 0])
        high = 7.6 * p.random.uniform(0.75, 1.0) * (1 - 0.12 * r)
        line = [foot, foot + way * 0.12 + (0, 0, high * 0.5), foot + way * 0.55 + (0, 0, high * 0.86), foot + way * 1.35 + (0, 0, high)]
        colour = (0x66793A, 0x737F42, 0x566B33)[k % 3]
        p.limb(line, 0.055, 0.012, colour, 7)
        tips = curve(line, 9)
        for i in (2, 3, 4, 5, 6, 7, 8):
            c = tips[i] + way * (0.12 + 0.05 * (8 - i))
            size = np.array([0.66, 0.66, 0.52]) * (0.72 + 0.07 * i)
            p.clump(c, size, "bamboo", 0.46, 0.54 if p.level == FINE else 1.0, heart=0.0, body=(0, 0, 4.6), flat=0.3)
    if p.level == FAR:
        p.clumps = [(np.array([0, 0, 5.2]), np.array([2.0, 2.0, 2.5])), (np.array([0, 0, 2.6]), np.array([1.4, 1.4, 2.4]))]
    p.hull(rings=6, sides=8)


def raintree(p):
    """The umbrella over the roads of Singapore."""
    p.limb([(0, 0, 0), (0.1, 0, 1.4), (0, 0.1, 2.9)], 0.38, 0.26, GREY, 4, flare=0.6)
    clumps = []
    for i, (z, r, n, s) in enumerate(((6.0, 4.6, 11, 1.45), (6.9, 3.0, 8, 1.55), (7.6, 1.4, 5, 1.5), (7.9, 0, 1, 1.6))):
        for k in range(n):
            a = k * math.tau / n + i * 0.8 + p.random.normal() * 0.06
            clumps.append((np.array([r * math.cos(a), r * math.sin(a), z + p.random.normal() * 0.16]), np.array([s, s, 0.72]) * p.random.uniform(0.9, 1.12)))
    for k in range(7):
        a = k * math.tau / 7 + 0.2
        way = np.array([math.cos(a), math.sin(a), 0])
        p.limb([(0, 0.05, 2.7), way * 1.5 + (0, 0, 4.4), way * 3.6 + (0, 0, 5.9)], 0.19, 0.06, GREY, 6)
    for c, s in clumps:
        p.clump(c, s, "feather", 0.76, 1.0, body=(0, 0, 3.0), flat=0.7)
    p.hull(rings=6, sides=11, parts=clumps)


def magnolia(p):
    """Upright boughs with large pale cups before the leaves."""
    stem = [(0, 0, 0), (0.05, 0, 1.5), (0, 0.05, 4.8)]
    p.limb(stem, 0.13, 0.03, GREY, 5, flare=0.4)
    clumps = spread(p, 13, 1.9, 5.4, lambda t: 1.35 * math.sin(math.pi * (0.28 + 0.62 * t)), lambda t: np.array([0.70, 0.70, 0.74]) * (1 - 0.25 * t))
    boughs(p, stem, clumps, GREY, 0.05, 1.3)
    for c, s in clumps:
        p.clump(c, s, "azalea", 0.40, 1.5, body=(0, 0, 2.6), petals=0.6)
    p.hull(petals=0.6, rings=7, sides=8)


def poplar(p):
    """A slim flame along the roads of the country."""
    stem = [(0, 0, 0), (0, 0, 5), (0, 0, 12.2)]
    p.limb(stem, 0.17, 0.03, PALE, 5, flare=0.35)
    clumps = spread(p, 15, 1.9, 12.0, lambda t: 0.42 * math.sin(math.pi * (0.2 + 0.7 * t)), lambda t: np.array([0.86, 0.86, 1.05]) * (1.0 - 0.55 * t * t) * min(1, 0.7 + 1.5 * t))
    boughs(p, stem, clumps, PALE, 0.05, 1.6)
    for c, s in clumps:
        p.clump(c, s, "fine", 0.50, 1.2, body=(0, 0, 6.5))
    p.hull(rings=8, sides=7)


def coconut(p):
    """A palm that leans over the beach."""
    line = [(0, 0, 0), (0.35, 0, 1.7), (0.95, 0, 4.4), (1.25, 0, 7.6)]
    p.limb(line, 0.17, 0.10, 0x8B7A63, 9, flare=0.55)
    top = np.array([1.27, 0, 7.6])
    leaves = (24, 14, 9)[p.level]
    for k in range(leaves):
        rank = k / leaves
        p.frond(top + (0, 0, 0.12 * (1 - rank)), k * 2.399963, 2.7 + 0.5 * math.sin(k * 2.1), 1.9 * (1 - 1.25 * rank), 1.55 + 0.9 * rank, 0.62 if p.level == FINE else 0.80, "frond", 7, 0.56 - 0.16 * rank, 0.5)
    if p.level == FINE:
        for k in range(6):
            a = k * math.tau / 6
            p.lump(top + (0.24 * math.cos(a), 0.24 * math.sin(a), -0.22), np.array([0.13, 0.13, 0.16]), 0.40, detail=0)


def royalpalm(p):
    """A straight grey column under a tight crown."""
    p.limb([(0, 0, 0), (0, 0, 2.2), (0, 0, 7.0)], 0.21, 0.14, 0xB3AB9B, 7, flare=0.35)
    p.limb([(0, 0, 6.9), (0, 0, 7.5), (0, 0, 8.3)], 0.15, 0.08, 0x7C9A4A, 4)
    leaves = (18, 11, 8)[p.level]
    for k in range(leaves):
        rank = k / leaves
        p.frond((0, 0, 8.2), k * 2.399963, 2.35, 2.2 * (1 - 0.95 * rank), 1.35 + 0.75 * rank, 0.52 if p.level == FINE else 0.7, "frond", 7, 0.56 - 0.12 * rank, 0.45)


# Shrubs


def bush(p):
    """A loose shrub of the country."""
    clumps = spread(p, 7, 0.35, 0.95, lambda t: 0.62 * (1 - t) ** 0.6, lambda t: np.array([0.50, 0.50, 0.40]) * (1 - 0.15 * t))
    boughs(p, [(0, 0, 0), (0, 0, 0.7)], clumps, BROWN, 0.028, 0.9, 0.05)
    for c, s in clumps:
        p.clump(c, s, "fine", 0.21, 1.7, body=(0, 0, 0.2))
    p.hull(rings=4, sides=8)


def boxwood(p):
    """Clipped into a ball."""
    p.clump((0, 0, 0.46), (0.5, 0.5, 0.48), "fine", 0.12, 2.0, heart=0.84, neat=True)
    p.hull(rings=5, sides=9)


def azalea(p):
    """A low mound under flowers."""
    clumps = [(np.array([0.42 * math.cos(a), 0.42 * math.sin(a), 0.28]), np.array([0.36, 0.36, 0.30])) for a in np.linspace(0, math.tau, 6)[:-1]]
    clumps.append((np.array([0, 0, 0.42]), np.array([0.42, 0.42, 0.34])))
    for c, s in clumps:
        p.clump(c, s, "azalea", 0.16, 2.0, body=(0, 0, 0), petals=0.4, flat=0.4, heart=0.74)
    p.hull(petals=0.5, rings=4, sides=9)


def hydrangea(p):
    clumps = [(np.array([0.36 * math.cos(a), 0.36 * math.sin(a), 0.42]), np.array([0.38, 0.38, 0.36])) for a in np.linspace(0, math.tau, 6)[:-1]]
    clumps.append((np.array([0, 0, 0.62]), np.array([0.40, 0.40, 0.36])))
    for c, s in clumps:
        p.clump(c, s, "hydrangea", 0.22, 1.9, body=(0, 0, 0.1), petals=0.2, flat=0.45, heart=0.7)
    p.hull(petals=0.55, rings=4, sides=9)


def silvergrass(p):
    """Tall blades with feathers, along the water and in dry gardens."""
    count = (13, 6, 3)[p.level]
    for i in range(count):
        a = i * 2.399963
        r = 0.22 * math.sqrt(i / count)
        out = np.array([math.cos(a), math.sin(a), 0])
        size = 0.80 * p.toss.uniform(0.82, 1.08)
        p.card(out * r, unit(np.array([-out[1], out[0], 0]) + out * 0.2), unit(out * (0.12 + 0.75 * r) + (0, 0, 1)), size, "plume", unit(out * 0.4 + (0, 0, 1)), p.toss.uniform(0.44, 0.56), p.toss.random(), 0.95, True)
    p.clumps.append((np.array([0, 0, 0.35]), np.array([0.35, 0.35, 0.4])))


def strelitzia(p):
    """Large leaves of the tropics on long stalks."""
    count = (15, 9, 6)[p.level]
    for i in range(count):
        a, t = i * 2.399963, i / count
        p.frond((0, 0, 0.02), a, 0.30 + 0.72 * t, 1.75 - 0.75 * t, 0.55 * t + 0.10, 0.20 if p.level == FINE else 0.26, "tropic", 5, p.toss.uniform(0.42, 0.58), 0.3)
    p.clumps.append((np.array([0, 0, 0.5]), np.array([0.5, 0.5, 0.5])))


def fern(p):
    count = (16, 9, 6)[p.level]
    for i in range(count):
        a, t = i * 2.399963, i / count
        p.frond((0, 0, 0.03), a, 0.52 + 0.12 * math.sin(i * 3.0), 0.75 - 0.45 * t, 0.55 - 0.1 * t, 0.14 if p.level == FINE else 0.2, "needles", 5, p.toss.uniform(0.44, 0.6), 0.2)


def bougainvillea(p):
    """Flowers that spill over an edge, toward the front."""
    clumps = [(np.array(c, float), np.array(s, float)) for c, s in (
        ((-0.28, 0.02, 0.72), (0.27, 0.22, 0.20)), ((0.26, 0.0, 0.74), (0.28, 0.22, 0.20)), ((0, -0.16, 0.57), (0.30, 0.20, 0.24)),
        ((-0.32, -0.20, 0.36), (0.20, 0.14, 0.26)), ((0.25, -0.22, 0.30), (0.22, 0.14, 0.30)))]
    for c, s in clumps:
        p.clump(c, s, "azalea", 0.125, 2.0, body=(0, 0.35, 0.42), petals=0.5, heart=0.72)
    p.pads(petals=0.7, most=5)


def hedge(p):
    """A clipped piece, one metre long, to set in a row."""
    size = np.array([0.5, 0.27, 0.42])
    p.clumps.append((np.array([0, 0, 0.42]), size * 1.05))
    inner = size * (1.0 if p.level == FAR else 0.90)
    for axis in range(3):
        for sign in (-1, 1):
            if axis == 2 and sign < 0:
                continue
            n = np.zeros(3)
            n[axis] = sign
            a, b = np.roll(np.eye(3), 1, 0)[axis], np.roll(np.eye(3), 2, 0)[axis]
            ring = [p.corner(np.array([0, 0, 0.42]) + inner * (n + a * i + b * j), n * 1.2 + a * i * 0.3 + b * j * 0.3, p.leafy((i, j, 0)), (0.40 if p.level == FAR else 0.30, 0, 0.5), 0.95 if axis == 2 else None) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            p.faces[p.crown()].append(tuple(ring))
            if p.level == FAR:
                continue
            step = 0.17 if p.level == FINE else 0.40
            wide, high = (2 * size[k] for k in ((1, 2) if axis == 0 else (0, 2) if axis == 1 else (0, 1)))
            across, up = np.eye(3)[1 if axis == 0 else 0], np.eye(3)[1 if axis == 2 else 2]
            for i in range(max(1, round(wide / step))):
                for j in range(max(1, round(high / step))):
                    u, v = (i + 0.5) / max(1, round(wide / step)) - 0.5, (j + 0.5) / max(1, round(high / step)) - 0.5
                    at = np.array([0, 0, 0.42]) + n * size * 0.97 + across * u * wide + up * v * high
                    p.card(at, unit(n + p.toss.normal(size=3) * 0.22), unit(p.toss.normal(size=3)), step * 0.86, "fine", unit(n + (0, 0, 0.35)), p.toss.uniform(0.42, 0.58), p.toss.random())


def hedgerow(p):
    """A clipped bed on a roof or a square, three metres long. Its edges are round
    and its top is not quite level, as shears leave it."""
    half = np.array([1.5, 0.58, 0.40])
    middle = np.array([0, 0, 0.40])

    def skin(way, share=1.0):
        """Where a ray from the middle leaves it. A high power keeps it a box."""
        way = np.asarray(way, float)
        reach = (np.abs(way / half) ** 7).sum() ** (-1 / 7)
        at = middle + way * reach * share
        wave = 0.030 * math.sin(3.1 * at[0] + 0.7) + 0.022 * math.sin(7.3 * at[0] + 4.1 * at[1])
        return at + np.array([0, wave * 0.8, wave if at[2] > 0.4 else 0])

    def out(at):
        d = (at - middle) / half
        return unit(np.sign(d) * np.abs(d) ** 6 / half)

    # Light is held back as by a row of balls.
    for x in np.linspace(-1.1, 1.1, 4):
        p.clumps.append((np.array([x, 0, 0.38]), np.array([0.62, 0.60, 0.42])))
    # A plain body stops the view through it.
    long, high, share = [(12, 8, 0.93), (8, 6, 0.90), (6, 6, 1.0)][p.level]
    rows = []
    for i in range(long + 1):
        x = math.cos(math.pi * i / long)
        row = []
        for j in range(high):
            a = math.tau * (j + 0.5) / high
            r = math.sqrt(max(0.0, 1 - x * x))
            at = skin(unit(np.array([x * 1.5, r * math.cos(a) * 0.62, r * math.sin(a) * 0.45]) + 1e-6), share)
            tone = 0.42 if p.level == FAR else 0.26
            row.append(p.corner(at, out(at) + (0, 0, 0.2), p.leafy((at[0], at[1], 0)), (tone, 0, 0.5)))
        rows.append(row)
    for a, b in zip(rows, rows[1:]):
        for j in range(high):
            k = (j + 1) % high
            p.faces[p.crown()].append((a[j], a[k], b[k], b[j]))
    if p.level == FAR:
        return
    step = 0.165 if p.level == FINE else 0.33
    for axis, sign in ((2, 1), (1, 1), (1, -1), (0, 1), (0, -1)):
        u, v = [k for k in range(3) if k != axis]
        columns, lines = (max(2, round(2 * half[k] / step)) for k in (u, v))
        for i in range(columns):
            for j in range(lines):
                way = np.zeros(3)
                way[axis] = sign * half[axis]
                way[u] = half[u] * (2 * (i + 0.5 + p.toss.normal() * 0.16) / columns - 1)
                way[v] = half[v] * (2 * (j + 0.5 + p.toss.normal() * 0.16) / lines - 1)
                at = skin(unit(way), p.toss.uniform(0.955, 1.0))
                n = out(at)
                # Young leaves on top are brighter than old ones at the foot.
                tone = 0.40 + 0.13 * at[2] / 0.8 + p.toss.normal() * 0.035
                p.card(at, unit(n + p.toss.normal(size=3) * 0.26), unit(p.toss.normal(size=3)), step * p.toss.uniform(0.76, 0.98), "fine", unit(n + (0, 0, 0.35)), tone, p.toss.random())


def border(p):
    """A bed that a gardener let grow: shrubs of several kinds and heights that lean
    into each other, flowers in front and grass between them."""
    kinds = (
        # place, size, picture, petals, brightness
        ((-1.12, 0.06, 0.40), (0.46, 0.44, 0.42), "fine", 0.0, 0.46),
        ((-0.62, -0.20, 0.27), (0.38, 0.32, 0.28), "azalea", 0.45, 0.52),
        ((-0.36, 0.20, 0.50), (0.44, 0.38, 0.50), "broad", 0.0, 0.44),
        ((0.16, -0.14, 0.30), (0.42, 0.36, 0.31), "fine", 0.0, 0.58),
        ((0.44, 0.24, 0.42), (0.40, 0.34, 0.42), "hydrangea", 0.25, 0.50),
        ((0.80, -0.18, 0.25), (0.36, 0.32, 0.26), "azalea", 0.45, 0.54),
        ((1.16, 0.08, 0.44), (0.44, 0.42, 0.46), "fine", 0.0, 0.43),
        ((-0.90, 0.34, 0.24), (0.34, 0.24, 0.25), "fine", 0.0, 0.56),
        ((0.06, 0.40, 0.25), (0.34, 0.22, 0.26), "fine", 0.0, 0.50),
    )
    for c, s, picture, petals, tone in kinds:
        card = {"fine": 0.150, "azalea": 0.150, "broad": 0.205, "hydrangea": 0.200}[picture]
        p.clump(c, s, picture, card, 1.55, body=(c[0] * 0.8, c[1] * 0.5, 0), petals=petals, flat=0.35, heart=0.72, tone=tone, dark=0.24)
    p.pads(petals=0.12, most=9)
    if p.level != FAR:
        for x, y, size in ((-0.02, 0.12, 0.44), (-1.42, -0.16, 0.36), (0.98, 0.34, 0.42), (-0.66, 0.38, 0.38)):
            for k in range(3 if p.level == FINE else 2):
                a = k * math.pi / 3 + x * 5
                p.card((x, y, 0.02), (math.cos(a), math.sin(a), 0), (0.1 * math.sin(a), 0.1, 1), size, "plume", (0, 0, 1), 0.52, p.toss.random(), 0.8, True)


# Flowers of a bed


def bed(p, picture, high, wide, count, petals, lean=0.12):
    """Cards that stand in a patch of about a metre."""
    if p.level == FAR:
        p.clumps = [(np.array([0, 0, high * 0.42]), np.array([0.52, 0.52, high * 0.5]))]
        p.lump(p.clumps[0][0], p.clumps[0][1], 0.44, petals, 0)
        return
    count = count if p.level == FINE else count // 3
    size = high / 2
    for i in range(count):
        a, r = i * 2.399963, 0.46 * math.sqrt((i + 0.5) / count)
        turn = p.toss.random() * math.pi
        grow = p.toss.uniform(0.85, 1.12)
        p.card((r * math.cos(a), r * math.sin(a), -0.02), (math.cos(turn), math.sin(turn), 0), unit((math.cos(a) * lean, math.sin(a) * lean, 1)),
               size * grow, picture, (0.15 * math.cos(a), 0.15 * math.sin(a), 1), p.toss.uniform(0.44, 0.58), p.toss.random(), wide / high * (1 if p.level == FINE else 1.5), True)


def tulips(p):
    bed(p, "tulip", 0.46, 0.44, 17, 0.45)


def lavender(p):
    bed(p, "lavender", 0.62, 0.56, 15, 0.55)


def daisies(p):
    """A carpet of round flowers."""
    if p.level != FAR:
        count = 14 if p.level == FINE else 5
        for i in range(count):
            a, r = i * 2.399963, 0.40 * math.sqrt((i + 0.4) / count)
            at = np.array([r * math.cos(a), r * math.sin(a), 0.17 + 0.05 * p.toss.random() - 0.08 * r])
            # Large cards lie flatter, or they would stand out above the rest.
            size, lean = (0.21, 1.0) if p.level == FINE else (0.36, 0.4)
            p.card(at, unit(((math.cos(a) * r * 0.9 + p.toss.normal() * 0.25) * lean, (math.sin(a) * r * 0.9 + p.toss.normal() * 0.25) * lean, 1)), (math.cos(i), math.sin(i), 0), size, "daisy", (math.cos(a) * r, math.sin(a) * r, 1), p.toss.uniform(0.46, 0.56), p.toss.random())
    p.clumps = [(np.array([0, 0, 0.08]), np.array([0.46, 0.46, 0.13]))]
    if p.level == FAR:
        # As high as the flowers stand.
        p.clumps = [(np.array([0, 0, 0.12]), np.array([0.52, 0.52, 0.24]))]
        p.lump(*p.clumps[0], 0.44, 0.55, 0, 0.8)
    else:
        p.lump(*p.clumps[0], 0.30, 0.10, 0, 0.8)


def cabbage(p):
    sides = 8 if p.level == FINE else 5
    p.clumps = [(np.array([0, 0, 0.09]), np.array([0.25, 0.25, 0.12]))]
    if p.level == FAR:
        p.rosette((0, 0, 0.18), 0.29, "cabbage", 0.17, 0.46, sides)
    else:
        # The outer leaves lie on the soil.
        p.rosette((0, 0, 0.11), 0.29, "cabbage", 0.10, 0.44, sides)
        p.rosette((0, 0, 0.21), 0.20, "cabbage", 0.09, 0.54, sides)


# In pots

CLAY, GLAZE, WHITE, SLATE, WOOD = 0xB0603C, 0x234E8C, 0xEDEBE4, 0x3A3F43, 0x7A5638
EARTH = 0x3B2A20


def round_pot(p, r, h, colour, foot=0.72, rim=0.05):
    p.lathe([(0, 0.002), (r * foot, 0.002), (r * 0.97, h - rim * 1.6), (r * 1.08, h - rim * 1.5), (r * 1.08, h), (r * 0.90, h)], colour)
    p.lathe([(r * 0.92, h - 0.03), (0, h - 0.015)], EARTH)


def geranium_pot(p):
    """Red flowers in clay."""
    round_pot(p, 0.20, 0.34, CLAY)
    for c, s in (((0.10, 0.02, 0.47), 0.19), ((-0.10, 0.06, 0.47), 0.19), ((0, -0.11, 0.46), 0.19), ((0, 0.01, 0.58), 0.18)):
        p.clump(c, (s, s, s * 0.85), "azalea", 0.10, 1.9, body=(0, 0, 0.35), petals=0.4, flat=0.3, heart=0.7)
    p.hull(petals=0.6, rings=4, sides=7)


def kumquat_pot(p):
    """A small orange tree in blue and white, for luck at the door."""

    def band(z, a):
        return GLAZE if z < 0.05 or z > 0.40 or 0.13 < z < 0.33 and (a + int(z / 0.06)) % 2 else WHITE

    r = 0.25
    line = curve([(r * 0.62, 0.0), (r * 0.80, 0.09), (r * 1.02, 0.21), (r * 1.0, 0.32), (r * 0.78, 0.40)], 11 if p.level == FINE else 4)
    p.lathe([(0, 0.002), *line, (r * 0.92, 0.44), (r * 0.76, 0.44)], band, 16)
    p.lathe([(r * 0.80, 0.41), (0, 0.42)], EARTH)
    p.limb([(0, 0, 0.4), (0.02, 0, 0.62), (0, 0.01, 0.8)], 0.022, 0.014, BROWN, 3)
    p.clump((0, 0, 0.98), (0.32, 0.32, 0.36), "fine", 0.095, 1.9, heart=0.78)
    if p.level != FAR:
        for i in range(20 if p.level == FINE else 8):
            a, z = i * 2.399963, 0.74 + 0.48 * (i + 0.5) / (20 if p.level == FINE else 8)
            r = 0.34 * math.sqrt(max(0, 1 - ((z - 0.98) / 0.38) ** 2))
            p.lathe([(0, z - 0.032), (0.032, z), (0, z + 0.032)], 0xF08A1D, 5, at=(r * math.cos(a), r * math.sin(a)))
    p.hull(rings=4, sides=7, petals=0.06)


def bonsai_pot(p):
    """An old pine, a forearm high."""
    p.lathe([(0, 0.02), (0.20, 0.02), (0.25, 0.13), (0.27, 0.15), (0.23, 0.15)], 0x5B3B32, 12)
    p.lathe([(0.24, 0.135), (0, 0.15)], 0x4F6B34)
    stem = [(0.06, 0, 0.13), (-0.04, 0, 0.26), (0.10, 0.02, 0.38), (0.02, 0, 0.54)]
    p.limb(stem, 0.035, 0.012, 0x6B4632, 6, flare=0.4)
    clumps = [(np.array(c), np.array([r, r, 0.055])) for c, r in (((0.24, 0.02, 0.36), 0.13), ((-0.16, 0.04, 0.42), 0.14), ((0.14, -0.10, 0.47), 0.12), ((0.02, 0.02, 0.60), 0.15))]
    boughs(p, stem, clumps, 0x6B4632, 0.012, 0.1)
    for c, s in clumps:
        p.clump(c, s, "tuft", 0.075, 1.5, body=c - (0, 0, 0.2), flat=0.8, heart=0.7)
    p.pads(most=4)


def boxwood_pot(p):
    """A clipped ball in a dark cube, beside an entrance."""
    p.lathe([(0, 0.002), (0.20, 0.002), (0.225, 0.42), (0.19, 0.42)], SLATE, square=True)
    p.lathe([(0.20, 0.40), (0, 0.41)], EARTH, square=True)
    p.clump((0, 0, 0.66), (0.27, 0.27, 0.27), "fine", 0.075, 2.0, heart=0.86, neat=True)
    p.hull(rings=4, sides=7)


def snake_pot(p):
    """Stiff blades in a white cylinder."""
    p.lathe([(0, 0.002), (0.15, 0.002), (0.165, 0.32), (0.14, 0.32)], WHITE)
    p.lathe([(0.145, 0.30), (0, 0.31)], EARTH)
    for i in range((6, 3, 2)[p.level]):
        a = i * 2.399963
        p.card((0.04 * math.cos(a), 0.04 * math.sin(a), 0.28), (math.cos(a * 1.3), math.sin(a * 1.3), 0), (0.10 * math.cos(a), 0.10 * math.sin(a), 1), 0.30, "spears", (0.3 * math.cos(a), 0.3 * math.sin(a), 1), p.toss.uniform(0.45, 0.6), p.toss.random(), 0.75, True)


def hydrangea_pot(p):
    """A half barrel full of flowers."""

    def staves(z, a):
        return 0x4B4038 if 0.05 < z < 0.10 or 0.24 < z < 0.29 else WOOD if a % 2 else 0x86603F

    p.lathe([(0, 0.002), (0.24, 0.002), (0.265, 0.05), (0.27, 0.10), (0.285, 0.24), (0.285, 0.29), (0.29, 0.34), (0.26, 0.34)], staves)
    p.lathe([(0.265, 0.32), (0, 0.33)], EARTH)
    for c, s in (((0.15, 0.02, 0.48), 0.24), ((-0.12, 0.10, 0.48), 0.24), ((-0.04, -0.15, 0.47), 0.24), ((0, 0, 0.62), 0.24)):
        p.clump(c, (s, s, s * 0.85), "hydrangea", 0.155, 1.9, body=(0, 0, 0.3), petals=0.3, flat=0.4, heart=0.7)
    p.hull(petals=0.6, rings=4, sides=7)


def areca_pot(p):
    """A feathery palm, as tall as a child."""
    round_pot(p, 0.23, 0.36, WHITE, 0.80, 0.03)
    for i in range((13, 8, 5)[p.level]):
        a, t = i * 2.399963, i / 13
        p.frond((0.04 * math.cos(a), 0.04 * math.sin(a), 0.34), a, 0.34 + 0.40 * t, 1.15 - 0.55 * t, 0.40 + 0.25 * t, 0.19 if p.level == FINE else 0.25, "frond", 5, p.toss.uniform(0.46, 0.6), 0.4)


# Stones and wild grass


def boulder(p):
    """A block that lies where it fell."""
    p.stone((0, 0, 0.55), (1.35, 1.1, 0.95), 15, 0.34)


def slab(p):
    """A bed of rock that comes out of the ground, in ledges."""
    p.stone((0, 0, 0.30), (2.6, 1.7, 0.75), 12, 0.42)
    p.stone((-0.5, 0.35, 0.62), (1.6, 1.15, 0.66), 11, 0.40, 2)


def stones(p):
    """What broke off a cliff, around a larger piece."""
    p.stone((0.1, 0, 0.30), (0.78, 0.62, 0.52), 13, 0, 2)
    for i in range(11):
        a, r = i * 2.399963, 0.75 + 1.25 * p.random.random()
        size = p.random.uniform(0.14, 0.42) * (1.15 - 0.3 * r / 2)
        if p.level < FAR or size > 0.27:
            p.stone((r * math.cos(a), r * math.sin(a), size * 0.45), (size, size * p.random.uniform(0.7, 1), size * 0.75), 9, 0, 1 + (p.level == FINE and size > 0.27))


def stack(p):
    """A pillar that the sea left standing, with its lower rocks."""
    p.stone((0, 0, 4.6), (2.9, 2.4, 7.2), 17, 0.17)
    p.stone((0.9, 0.5, 2.0), (2.7, 2.3, 4.0), 13, 0.26, 2)
    p.stone((-1.7, -0.8, 0.6), (1.9, 1.5, 1.9), 12, 0.35, 2)
    p.stone((2.7, -1.0, 0.2), (1.2, 1.0, 1.1), 11, 0.4, 2)


def thicket(p):
    """The undergrowth of a forest: shrubs, brambles and young trees that have grown
    into each other. One of them is as wide as the crown of a tree."""
    clumps = []
    for i in range(15):
        t = (i + 0.5) / 15
        a, r = i * 2.399963, 3.5 * math.sqrt(t) * p.random.uniform(0.85, 1.1)
        wide = p.random.uniform(0.85, 1.35) * (1.12 - 0.35 * t)
        tall = p.random.uniform(0.60, 1.25) * (1.15 - 0.55 * t)
        clumps.append((np.array([r * math.cos(a), r * math.sin(a), 0.62 * tall]), np.array([wide, wide * p.random.uniform(0.8, 1.1), tall])))
    # Young trees look out of it.
    for x, y, z in ((0.7, 0.5, 2.9), (-1.5, 1.1, 2.5), (0.4, -1.9, 2.3)):
        p.limb([(x * 0.85, y * 0.85, 0), (x, y, 1.4), (x * 1.05, y, z + 0.4)], 0.045, 0.015, BROWN, 4)
        clumps.append((np.array([x, y, z]), np.array([0.72, 0.72, 0.95]) * p.random.uniform(0.85, 1.1)))
    for i, (c, s) in enumerate(clumps):
        picture = ("bramble", "fine", "broad", "bramble")[i % 4]
        p.clump(c, s, picture, 0.42, 1.12, body=(0, 0, 0.3), tone=(0.46, 0.54, 0.50, 0.58, 0.44)[i % 5], heart=0.5)
    if p.level != FAR:
        # Ferns stand around its foot.
        for i in range(9 if p.level == FINE else 5):
            a = i * math.tau / (9 if p.level == FINE else 5) + 0.3
            at = np.array([3.5 * math.cos(a), 3.5 * math.sin(a), 0.32]) * (1, 1, p.toss.uniform(0.8, 1.3))
            p.card(at, (math.cos(a) * 0.5, math.sin(a) * 0.5, 1), (-math.sin(a), math.cos(a), 0), 0.72, "bracken", (math.cos(a) * 0.4, math.sin(a) * 0.4, 1), 0.52, p.toss.random())
    p.hull(rings=4, sides=9)


DESIGNS = [
    camphor, plane, ginkgo, cherry, maple, zelkova, willow, pine, cedar, bamboo, raintree, magnolia, poplar, coconut, royalpalm,
    bush, boxwood, azalea, hydrangea, silvergrass, strelitzia, fern, bougainvillea, hedge, hedgerow, border,
    tulips, lavender, daisies, cabbage,
    geranium_pot, kumquat_pot, bonsai_pot, boxwood_pot, snake_pot, hydrangea_pot, areca_pot,
    boulder, slab, stones, stack, thicket,
]
