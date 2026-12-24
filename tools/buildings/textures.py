"""Our own tileable building materials, computed from noise and patterns.

Each material is two 512 px RGBA images in the layout the client uploads:
  <name>_color.png    sRGB colour, ambient occlusion in alpha
  <name>_surface.png  normal x and y (y up), roughness, tint mask

Tinted texels average TEXTURE_MEAN in linear light, so a face's own colour is
the colour it shows on average. Where the mask is zero the texture keeps its
own colour, as mortar does between painted bricks.
"""
import struct
import zlib
from pathlib import Path

import numpy as np

SIDE = 512
TEXTURE_MEAN = 0.5
# Layer order is shared with apps/client/src/material_maps.rs, which also lists
# the leaves of tools/plants. The number is how many metres one repeat covers.
METRES = {
    "smooth": 2.0,
    "plaster": 3.0,
    "brick": 2.0,
    "stone": 3.2,
    "concrete": 3.6,
    "wood": 2.0,
    "tiles": 2.4,
    "slate": 2.0,
    "seam": 2.0,
    "corrugated": 2.0,
    "gravel": 2.4,
    "paving": 2.4,
    "leaves": 1.6,
    "solar": 1.0,
    "rubble": 2.4,
    "ceramic": 1.6,
    "cast": 3.0,
    "grass": 5.0,
    "asphalt": 5.0,
    "painted": 3.0,
    "panel": 3.0,
    "felt": 4.0,
    "granite": 3.2,
    "travertine": 3.2,
    "glazed": 1.6,
    "ribbed": 2.4,
    "plating": 6.0,
    "container": 2.4,
    "yard": 10.0,
    "girder": 3.0,
    "plaza": 6.4,
    # Sidewalks, one for each country.
    "flags": 2.4,
    "herringbone": 1.6,
    "setts": 1.6,
    "washed": 2.4,
}

Y, X = np.mgrid[0:SIDE, 0:SIDE].astype(np.float64)


def spectrum(seed, low, high, power=1.0, stretch=(1.0, 1.0)):
    """Seamless noise in 0..1 with `low` to `high` waves per side. `stretch`
    draws the pattern out along x or y."""
    white = np.fft.fft2(np.random.default_rng(seed).standard_normal((SIDE, SIDE)))
    f = np.fft.fftfreq(SIDE, 1 / SIDE)
    r = np.hypot(f[None, :] * stretch[0], f[:, None] * stretch[1])
    keep = (r >= low) & (r <= high)
    out = np.fft.ifft2(white * np.where(keep, 1 / np.maximum(r, 1) ** power, 0)).real
    a, b = np.percentile(out, [1, 99])
    return np.clip((out - a) / (b - a), 0, 1)


def soften(a, radius):
    """Seamless Gaussian blur."""
    f = np.fft.fftfreq(SIDE)
    g = np.exp(-2 * (np.pi * radius) ** 2 * (f[None, :] ** 2 + f[:, None] ** 2))
    return np.fft.ifft2(np.fft.fft2(a) * g).real


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def bond(columns, rows, seed, offset=0.5):
    """Running bond. Gives the distance to the nearest joint in pixels and a
    few random numbers per block."""
    w, h = SIDE / columns, SIDE / rows
    row = np.floor(Y / h).astype(int)
    x = (X + (row % 2) * offset * w) % SIDE
    column = np.floor(x / w).astype(int)
    across, down = x - column * w, Y - row * h
    edge = np.minimum(np.minimum(across, w - 1 - across), np.minimum(down, h - 1 - down))
    pick = np.random.default_rng(seed).random((4, rows, columns))[:, row, column]
    return edge, pick, across / w, down / h


def cells(count, seed):
    """Seamless Voronoi pattern: distances to the two nearest points and the
    index of the nearest."""
    points = np.random.default_rng(seed).random((count, 2)) * SIDE
    near = np.full((SIDE, SIDE), 1e9)
    second = near.copy()
    index = np.zeros((SIDE, SIDE), int)
    # Points further than a few mean spacings cannot be among the nearest two.
    reach = int(min(SIDE // 2 - 1, 5 * SIDE / count**0.5))
    span = np.arange(-reach, reach + 1)
    for i, (px, py) in enumerate(points):
        x, y = int(px) + span, int(py) + span
        at = np.ix_(y % SIDE, x % SIDE)
        d = np.hypot(x[None, :] - px, y[:, None] - py)
        old, runner = near[at], second[at]
        closer = d < old
        second[at] = np.where(closer, old, np.minimum(runner, d))
        index[at] = np.where(closer, i, index[at])
        near[at] = np.where(closer, d, old)
    return near, second, index


def grey(value):
    return np.repeat(np.asarray(value, float)[..., None], 3, axis=2)


def hue(value, warm):
    """Grey shifted toward warm (positive) or cool (negative)."""
    return grey(value) * (1 + warm[..., None] * np.array([1.0, 0.0, -1.0]))


# Each recipe returns linear colour, height in metres, roughness and tint mask.


def drips(seed, high=70, long=14):
    """Where rain has run down a wall: narrow, upright and only here and there."""
    return step(0.60, 0.98, spectrum(seed, 3, high, 0.6, (1, long))) * step(0.35, 0.8, spectrum(seed + 1, 1, 5))


def cracks(seed, count, wide=1.3):
    """Hairlines along the edges of large cells, broken up."""
    near, second, _ = cells(count, seed)
    wander = 7 * (spectrum(seed + 1, 5, 70, 0.8) - 0.5)
    return (1 - step(0.2, wide, np.abs(second - near + wander))) * step(0.55, 0.75, spectrum(seed + 2, 1, 6))


def smooth():
    """Paint on metal or timber, for slim parts: brush marks and a few scuffs."""
    brush, patch = spectrum(1, 8, 200, 0.5, (1, 6)), spectrum(3, 1, 12)
    scuff = step(0.90, 0.99, spectrum(4, 10, 160, 0.5))
    v = 0.94 + 0.09 * patch + 0.07 * (brush - 0.5) - 0.12 * scuff
    return grey(v), 0.0006 * brush, 0.40 + 0.12 * patch + 0.2 * scuff, 1.0


def plaster():
    """Trowelled render: sweeps of the trowel, mended patches and hairlines."""
    fine, sweep = spectrum(11, 40, 240, 0.2), spectrum(12, 4, 44, 0.9, (1, 1.8))
    broad = spectrum(14, 1, 5)
    # A few places were mended with a mix that dried to another tone.
    near, second, index = cells(16, 15)
    mend = (np.random.default_rng(16).random(16)[index] > 0.80) * step(1.0, 5.0, second - near + 6 * (sweep - 0.5))
    crack, run = cracks(17, 9), drips(13)
    v = 0.90 + 0.06 * broad + 0.15 * (sweep - 0.5) + 0.12 * (fine - 0.5)
    v = v * (1 - 0.07 * mend) * (1 - 0.34 * crack) * (1 - 0.12 * run)
    height = 0.0035 * fine + 0.010 * sweep + 0.002 * mend - 0.004 * crack
    return hue(v, 0.02 * (broad - 0.5) + 0.03 * run), height, 0.86 + 0.1 * fine, 1.0


def brick():
    edge, (tone, warm, burnt, tilt), _, _ = bond(8, 32, 21)
    rough = spectrum(22, 25, 220, 0.4)
    face = step(0.9, 2.1, edge + 0.7 * (rough - 0.5))
    # Fired bricks differ a lot, and pale mortar draws every course.
    v = 0.66 + 0.62 * tone + 0.14 * (rough - 0.5)
    v = np.where(burnt > 0.88, v * 0.55, v)
    clay = hue(v, 0.20 * (warm - 0.5))
    mortar = np.array([0.60, 0.57, 0.52]) * (0.88 + 0.24 * rough[..., None])
    colour = np.where(face[..., None] > 0.5, clay * TEXTURE_MEAN, mortar)
    height = 0.009 * face + 0.0016 * rough + 0.002 * tilt * face
    return colour, height, 0.95 - 0.14 * face, step(0.3, 0.7, face)


def stone():
    """Sawn slabs, 80 by 40 cm, with fine open joints."""
    edge, (tone, warm, _, tilt), _, _ = bond(4, 8, 31)
    grain, veins = spectrum(32, 20, 200, 0.5), spectrum(33, 2, 30, 1.2, (1, 2.5))
    joint = step(0.5, 1.7, edge)
    v = (0.84 + 0.26 * tone + 0.14 * (veins - 0.5) + 0.08 * (grain - 0.5)) * (0.38 + 0.62 * joint)
    return hue(v, 0.07 * (warm - 0.5)), 0.008 * joint + 0.0014 * grain + 0.002 * tilt, 0.72 + 0.1 * grain, 1.0


def concrete():
    cloud, grain = spectrum(41, 1, 9), spectrum(42, 30, 240, 0.3)
    runs = spectrum(43, 2, 50, 0.9, (1, 12))
    edge, (tone, _, _, _), across, down = bond(2, 3, 44, offset=0)
    joint = step(0.4, 1.8, edge)
    v = 0.82 + 0.14 * cloud + 0.06 * grain + 0.14 * tone - 0.12 * step(0.55, 1.0, runs)
    px, py = across * SIDE / 2, down * SIDE / 3
    tie = np.ones_like(v)
    for tx in (0.2, 0.8):
        for ty in (0.22, 0.78):
            tie *= step(1.8, 3.4, np.hypot(px - tx * SIDE / 2, py - ty * SIDE / 3))
    v = v * (0.62 + 0.38 * joint) * (0.66 + 0.34 * tie)
    return hue(v, 0.02 * (cloud - 0.5)), 0.005 * joint + 0.004 * tie + 0.001 * grain, 0.84, 1.0


def wood():
    boards = 14
    w = SIDE / boards
    board = np.floor(X / w).astype(int)
    across = X - board * w
    edge = np.minimum(across, w - 1 - across)
    tone, warm, shift = np.random.default_rng(51).random((3, boards))[:, board]
    grain = spectrum(52, 6, 220, 0.6, (1, 14))
    # Each board is cut from another part of the tree.
    rows = (Y + np.floor(shift * SIDE)).astype(int) % SIDE
    grain = grain[rows, X.astype(int)]
    gap = step(0.3, 1.9, edge)
    v = (0.74 + 0.3 * tone + 0.42 * (grain - 0.5)) * (0.18 + 0.82 * gap)
    return hue(v, 0.08 * (warm - 0.5)), 0.008 * gap + 0.0012 * grain, 0.72 + 0.12 * grain, 1.0


def tiles():
    columns, rows = 12, 8
    w, h = SIDE / columns, SIDE / rows
    column, row = np.floor(X / w).astype(int), np.floor(Y / h).astype(int)
    u, v = X / w - column, Y / h - row
    tone, warm, moss = np.random.default_rng(61).random((3, rows, columns))[:, row, column]
    grain = spectrum(62, 12, 200, 0.6)
    crown = np.sin(np.pi * np.clip(u * 1.28, 0, 1)) ** 0.8
    pan = 0.25 * np.sin(np.pi * np.clip((u - 0.78) / 0.22, 0, 1))
    # Every course laps over the one below it, at the bottom of the row.
    lap = step(0.0, 0.13, v)
    height = 0.045 * crown - 0.02 * pan + 0.022 * v + 0.001 * grain
    shade = (0.32 + 0.68 * lap) * (0.46 + 0.54 * step(0.0, 0.5, crown))
    value = (0.72 + 0.56 * tone + 0.12 * (grain - 0.5)) * shade
    value = np.where(moss > 0.93, value * 0.66, value)
    return hue(value, 0.18 * (warm - 0.5)), height, 0.74 + 0.12 * grain, 1.0


def slate():
    edge, (tone, warm, dark, tilt), across, down = bond(8, 8, 71)
    grain = spectrum(72, 10, 200, 0.7, (1, 1.6))
    lap = step(0.0, 0.09, down)
    side = step(0.4, 1.8, np.minimum(across, 1 - across) * SIDE / 8)
    value = (0.74 + 0.42 * tone + 0.16 * (grain - 0.5)) * (0.42 + 0.58 * lap) * (0.6 + 0.4 * side)
    value = np.where(dark > 0.88, value * 0.8, value)
    height = 0.010 * down * lap + 0.003 * side + 0.003 * tilt * across + 0.0012 * grain
    return hue(value, 0.08 * (warm - 0.5)), height, 0.62 + 0.18 * grain, 1.0


def seam():
    """Standing seams with a cross lap in each sheet, higher in one than the next."""
    w = SIDE / 4
    sheet = np.floor(X / w).astype(int)
    u = X / w - sheet
    # The rib runs at the joint between two sheets, half a sheet from the edge.
    pan = np.floor((X + w / 2) / w).astype(int) % 4
    rib = 1 - step(0.018, 0.034, np.abs(u - 0.5))
    lap = np.abs((Y - np.array([0.12, 0.62, 0.37, 0.87])[pan] * SIDE + SIDE / 2) % SIDE - SIDE / 2)
    cross = (1 - step(0.6, 2.2, lap)) * (1 - rib)
    bulge, runs = spectrum(81, 1, 7), drips(82)
    tone = np.random.default_rng(84).random(4)[pan]
    shade = 1 - 0.42 * (1 - step(0.03, 0.10, np.abs(u - 0.5))) * (1 - rib)
    v = (0.86 + 0.13 * tone + 0.12 * (bulge - 0.5) - 0.12 * runs) * shade * (1 - 0.45 * cross) + 0.14 * rib
    return grey(v), 0.024 * rib + 0.008 * bulge - 0.003 * cross, 0.34 + 0.2 * runs, 1.0


def corrugated():
    wave = 0.5 + 0.5 * np.cos(2 * np.pi * X * 16 / SIDE)
    runs = spectrum(91, 2, 70, 0.8, (1, 10))
    sheet = step(0.0, 3.0, Y % (SIDE / 2))
    v = (0.80 + 0.26 * wave - 0.12 * step(0.5, 1.0, runs)) * (0.72 + 0.28 * sheet)
    return grey(v), 0.018 * wave + 0.003 * sheet, 0.45 + 0.2 * runs, 1.0


def gravel():
    """A flat roof: felt under fine chippings, with darker damp patches."""
    near, second, index = cells(9000, 101)
    tone = np.random.default_rng(102).random(9000)[index]
    patch, broad = spectrum(103, 2, 12), spectrum(104, 1, 4)
    dome = step(0.0, 2.4, second - near)
    v = (0.80 + 0.32 * tone) * (0.82 + 0.18 * dome) * (0.80 + 0.22 * patch + 0.12 * broad)
    return hue(v, 0.05 * (tone - 0.5)), 0.004 * dome, 0.95, 1.0


def paving():
    edge, (tone, warm, _, tilt), _, _ = bond(6, 6, 111, offset=0)
    grain, patch = spectrum(112, 30, 230, 0.3), spectrum(113, 1, 8)
    joint = step(0.4, 1.6, edge)
    v = (0.80 + 0.28 * tone + 0.10 * (grain - 0.5) + 0.12 * (patch - 0.5)) * (0.45 + 0.55 * joint)
    return hue(v, 0.06 * (warm - 0.5)), 0.006 * joint + 0.001 * grain, 0.86, 1.0


def leaves():
    rng = np.random.default_rng(121)
    height = np.zeros((SIDE, SIDE))
    value = np.full((SIDE, SIDE), 0.22)
    warm = np.zeros((SIDE, SIDE))
    for i in range(1500):
        cx, cy = rng.random(2) * SIDE
        a, length = rng.random() * np.pi * 2, 17 + rng.random() * 15
        span = np.arange(-int(length), int(length) + 1)
        near = np.ix_((int(cy) + span) % SIDE, (int(cx) + span) % SIDE)
        dx, dy = span[None, :], span[:, None]
        u = (dx * np.cos(a) + dy * np.sin(a)) / (length * 0.5)
        v = (-dx * np.sin(a) + dy * np.cos(a)) / (length * 0.2)
        inside = u * u + v * v < 1 + 0.25 * u
        level = i / 1500
        rib = 1 - 0.18 * np.exp(-((v * 5) ** 2))
        tone = (0.35 + 0.85 * level) * (0.86 + 0.28 * rng.random()) * rib * (1 - 0.18 * u * u)
        for target, amount in (
            (value, tone),
            (height, 0.02 * level + 0.006 * (1 - v * v)),
            (warm, np.full(u.shape, 0.22 * (rng.random() - 0.35))),
        ):
            old = target[near]
            target[near] = np.where(inside, amount, old)
    return hue(value, warm), height, 0.62, 1.0


def solar():
    count = 6
    w = SIDE / count
    u, v = X % w, Y % w
    edge = np.minimum(np.minimum(u, w - 1 - u), np.minimum(v, w - 1 - v))
    cell = step(0.8, 2.0, edge)
    corner = np.minimum(u, w - 1 - u) + np.minimum(v, w - 1 - v) < w * 0.12
    bus = np.minimum(np.abs(u - w * 0.33), np.abs(u - w * 0.67)) < 0.9
    tone = np.random.default_rng(131).random((count, count))
    tone = tone[np.floor(Y / w).astype(int), np.floor(X / w).astype(int)]
    dark = np.array([0.010, 0.022, 0.060]) * (0.8 + 0.6 * tone[..., None])
    line = np.array([0.28, 0.32, 0.36])
    colour = np.where(((cell < 0.5) | corner | bus)[..., None], line * 0.6, dark)
    frame = np.minimum(np.minimum(X, SIDE - 1 - X), np.minimum(Y, SIDE - 1 - Y)) < 9
    colour = np.where(frame[..., None], np.array([0.42, 0.44, 0.46]), colour)
    return colour, 0.012 * frame, 0.18 + 0.3 * frame, 0.0


def rubble():
    near, second, index = cells(150, 141)
    tone, warm = np.random.default_rng(142).random((2, 150))[:, index]
    grain = spectrum(143, 12, 200, 0.5)
    gap = second - near + 4 * (grain - 0.5)
    face = step(2.0, 6.5, gap)
    v = 0.72 + 0.46 * tone + 0.2 * (grain - 0.5)
    mortar = np.array([0.42, 0.39, 0.34]) * (0.8 + 0.3 * grain[..., None])
    colour = np.where(face[..., None] > 0.4, hue(v, 0.16 * (warm - 0.5)) * TEXTURE_MEAN, mortar)
    height = 0.03 * step(2.0, 16.0, gap) + 0.004 * grain
    return colour, height, 0.9, step(0.2, 0.6, face)


def ceramic():
    """Small glazed tiles, 10 by 5 cm, laid in sheets of slightly different
    batches as they are on a real facade."""
    edge, (tone, warm, odd, _), _, down = bond(16, 32, 151, offset=0)
    sheet = np.random.default_rng(153).random((4, 4))[(Y // (SIDE / 4)).astype(int), (X // (SIDE / 4)).astype(int)]
    joint = step(0.3, 1.5, edge)
    grain = spectrum(152, 10, 200, 0.5)
    # Sheets differ more than tiles: from a street away single tiles run
    # together, and strong ones would only look like grit.
    v = (0.84 + 0.12 * tone + 0.24 * sheet + 0.04 * (grain - 0.5)) * (0.58 + 0.42 * joint) * (1.03 - 0.08 * down)
    v = np.where(odd > 0.97, v * 0.88, v)
    return hue(v, 0.05 * (warm - 0.5)), 0.006 * joint, 0.30 + 0.12 * grain, 1.0


def granite():
    """Polished granite, slabs of 1.6 by 0.8 m: crystals of three kinds, and
    every slab from another part of the block."""
    edge, (tone, warm, lean, _), _, _ = bond(2, 4, 241)
    _, _, index = cells(26000, 242)
    kind, light = np.random.default_rng(243).random((2, 26000))[:, index]
    cloud, vein = spectrum(244, 1, 10), spectrum(245, 2, 24, 1.1, (1, 2.2))
    joint = step(0.6, 2.0, edge)
    crystal = np.where(kind < 0.18, 0.66 + 0.2 * light, np.where(kind < 0.75, 0.96 + 0.12 * light, 1.14 + 0.14 * light))
    v = crystal * (0.80 + 0.26 * tone + 0.12 * (cloud - 0.5) + 0.12 * (vein - 0.5)) * (0.34 + 0.66 * joint)
    height = 0.007 * joint + 0.0016 * lean + 0.0002 * light
    return hue(v, 0.10 * (warm - 0.5) + 0.05 * (kind - 0.5)), height, 0.20 + 0.10 * (1 - joint) + 0.10 * (kind < 0.20), 1.0


def travertine():
    """Honed travertine, slabs of 1.07 by 0.53 m, cut across the layers in which
    it grew, with rows of small open pores."""
    edge, (tone, warm, slip, tilt), _, _ = bond(3, 6, 251)
    rows = (Y + np.floor(slip * SIDE)).astype(int) % SIDE
    lines = spectrum(252, 6, 120, 0.7, (5, 1))[rows, X.astype(int)]
    broad = spectrum(253, 2, 18, 0.9, (4, 1))[rows, X.astype(int)]
    pores = spectrum(254, 30, 220, 0.3, (3.2, 1))[rows, X.astype(int)]
    pit = step(0.80, 0.93, pores) * step(0.45, 0.75, broad)
    joint = step(0.5, 1.7, edge)
    v = (0.86 + 0.18 * tone + 0.22 * (lines - 0.5) + 0.20 * (broad - 0.5)) * (1 - 0.34 * pit) * (0.42 + 0.58 * joint)
    height = 0.007 * joint - 0.003 * pit + 0.0015 * tilt
    return hue(v, 0.06 * (warm - 0.5) + 0.10 * (broad - 0.5)), height, 0.52 + 0.12 * lines + 0.25 * pit, 1.0


def glazed():
    """Glazed terracotta: upright half-round bars, 10 by 40 cm. The glaze pools
    in the hollows and breaks to a lighter tone on the crown."""
    columns = 16
    edge, (tone, warm, odd, _), across, down = bond(columns, 4, 261, offset=0)
    crown = np.sin(np.pi * np.clip(across, 0, 1))
    pool, craze = spectrum(262, 3, 40, 0.8, (1, 3)), cracks(263, 240, 0.9)
    joint = step(0.2, 1.6, np.minimum(down, 1 - down) * SIDE / 4)
    v = (0.62 + 0.42 * crown**1.6 + 0.24 * tone + 0.18 * (pool - 0.5)) * (0.40 + 0.60 * joint) * (1 - 0.06 * craze)
    v = np.where(odd > 0.94, v * 0.82, v)
    return hue(v, 0.10 * (warm - 0.5) + 0.05 * (crown - 0.5)), 0.026 * crown + 0.004 * joint, 0.14 + 0.10 * pool + 0.3 * (1 - joint), 1.0


def ribbed():
    """Metal in upright folds 30 cm wide, in sheets of 2.4 m, with the slight
    clouds of anodizing and dust in the folds."""
    folds = 8
    w = SIDE / folds
    u = (X % w) / w
    rib = step(0.0, 0.10, u) * (1 - step(0.46, 0.56, u))
    fold = np.floor(X / w).astype(int)
    tone = np.random.default_rng(271).random(folds)[fold]
    cloud, brushed = spectrum(272, 1, 10, 0.9, (1, 3)), spectrum(273, 20, 220, 0.4, (1, 9))
    seam_ = 1 - step(0.8, 2.4, np.minimum(Y, SIDE - 1 - Y))
    run = drips(274, 80, 18)
    v = (0.70 + 0.30 * rib + 0.10 * tone + 0.14 * (cloud - 0.5) + 0.06 * (brushed - 0.5)) * (1 - 0.5 * seam_) * (1 - 0.10 * run)
    return hue(v, 0.04 * (cloud - 0.5)), 0.030 * rib - 0.004 * seam_, 0.26 + 0.14 * cloud + 0.2 * run, 1.0


def cast():
    """Concrete without panels, for columns, rails, planters and trims: the
    lines of each pour, the holes that air left and marks of rain."""
    cloud, grain = spectrum(161, 1, 9), spectrum(162, 30, 240, 0.3)
    near, _, index = cells(700, 163)
    hole = np.random.default_rng(164).random(700)[index]
    pores = 1 - step(0.5, 1.4, near / (0.6 + 2.2 * hole**3))
    h = SIDE / 5
    pour = Y / h + 0.03 * (spectrum(165, 1, 12, 1.0, (1, 4)) - 0.5)
    line = 1 - step(0.004, 0.022, np.abs(pour - np.round(pour)))
    layer = np.random.default_rng(166).random(5)[np.floor(pour).astype(int) % 5]
    run = drips(167)
    v = 0.84 + 0.14 * cloud + 0.10 * (grain - 0.5) + 0.07 * layer
    v = v * (1 - 0.42 * pores) * (1 - 0.16 * line) * (1 - 0.14 * run)
    return hue(v, 0.03 * (cloud - 0.5)), 0.001 * grain - 0.003 * pores - 0.002 * line, 0.84, 1.0


def painted():
    """The outside of flats: masonry paint over render, with a groove around
    every panel of 3 by 1.5 m, and marks of rain below the grooves."""
    fine, roller = spectrum(201, 50, 240, 0.2), spectrum(202, 6, 60, 0.8)
    broad = spectrum(203, 1, 5)
    edge, (tone, warm, _, _), _, down = bond(1, 2, 204, offset=0)
    groove = 1 - step(1.6, 4.0, edge)
    # Dust settles in a groove and rain draws it down the panel below.
    run = drips(205, 90, 18) * (1 - 0.75 * step(0.0, 0.8, down)) + 0.35 * drips(208)
    crack = cracks(211, 7, 1.1)
    v = 0.88 + 0.09 * broad + 0.10 * (roller - 0.5) + 0.08 * (fine - 0.5) + 0.15 * tone
    v = v * (1 - 0.64 * groove) * (1 - 0.26 * run) * (1 - 0.26 * crack)
    height = 0.002 * fine + 0.003 * roller - 0.010 * groove - 0.002 * crack
    return hue(v, 0.04 * (warm - 0.5) + 0.04 * run), height, 0.70 + 0.12 * fine, 1.0


def panel():
    """Metal cladding: sheets of 1.5 by 0.75 m over open joints. No sheet hangs
    quite true or bulges like the next, so each catches the sky its own way."""
    edge, (tone, warm, lean, tilt), across, down = bond(2, 4, 221, offset=0)
    joint = 1 - step(1.6, 3.4, edge)
    lip = (1 - step(3.4, 6.5, edge)) * (1 - joint)
    bulge, brushed = spectrum(222, 2, 9), spectrum(223, 20, 200, 0.4, (1, 8))
    px, py = np.minimum(across, 1 - across) * SIDE / 2, np.minimum(down, 1 - down) * SIDE / 4
    fixing = 1 - step(1.0, 2.2, np.hypot(px - 11, py - 11))
    run = drips(224, 80, 18)
    v = (0.82 + 0.28 * tone + 0.06 * (bulge - 0.5) + 0.05 * (brushed - 0.5)) * (1 - 0.10 * run)
    v = v * (1 - 0.72 * joint) * (1 + 0.10 * lip) * (1 - 0.4 * fixing)
    height = 0.012 * (1 - joint) + 0.014 * (lean - 0.5) * across + 0.010 * (tilt - 0.5) * down + 0.006 * bulge - 0.001 * fixing
    return hue(v, 0.04 * (warm - 0.5)), height, 0.30 + 0.12 * tone + 0.4 * joint, 1.0


def felt():
    """A flat roof: rolls of felt a metre wide, lapped and sealed, with mended
    places, grit, and dark patches where water stood."""
    w = SIDE / 4
    roll = np.floor(X / w).astype(int)
    across = X - roll * w
    tones, ends = np.random.default_rng(231).random((2, 4))
    end = np.abs((Y - ends[roll] * SIDE + SIDE / 2) % SIDE - SIDE / 2)
    wave = 1.6 * (spectrum(232, 2, 24, 1.0) - 0.5)
    lap = np.minimum(np.minimum(across, w - across) + wave, end + wave)
    seal = 1 - step(1.2, 4.2, lap)
    grit, broad = spectrum(233, 60, 250, 0.1), spectrum(234, 1, 5)
    pool = step(0.50, 0.95, spectrum(235, 2, 24, 1.1))
    patch = np.zeros((SIDE, SIDE))
    for x, y, a, b in ((60, 90, 46, 30), (300, 210, 34, 52), (420, 420, 56, 28)):
        near = np.maximum(np.abs(X - x) - a, np.abs(Y - y) - b) + wave
        patch = np.maximum(patch, 1 - step(-1.0, 1.0, near))
    v = 0.80 + 0.16 * tones[roll] + 0.16 * (grit - 0.5) + 0.12 * (broad - 0.5)
    v = v * (1 - 0.42 * seal) * (1 - 0.18 * patch) * (1 - 0.13 * pool)
    height = 0.002 * grit + 0.005 * seal + 0.004 * patch
    return hue(v, 0.05 * (broad - 0.5)), height, 0.92 - 0.25 * seal - 0.1 * pool, 1.0


def blades(seed, count, long, base):
    """Short strokes laid over each other, from dark to light."""
    rng = np.random.default_rng(seed)
    value, height = np.full((SIDE, SIDE), base), np.zeros((SIDE, SIDE))
    warm = np.zeros((SIDE, SIDE))
    lean = rng.normal(np.pi / 2, 0.9, count)
    for i in range(count):
        level = i / count
        x, y, reach = rng.random() * SIDE, rng.random() * SIDE, long * (0.6 + 0.8 * rng.random())
        t = np.arange(0, reach, 0.7)
        bend = lean[i] + 0.03 * t * rng.normal()
        px, py = (x + np.cos(bend) * t).astype(int) % SIDE, (y - np.sin(bend) * t).astype(int) % SIDE
        tone = (0.45 + 0.75 * level) * (0.8 + 0.4 * rng.random())
        value[py, px] = tone * (0.72 + 0.4 * t / reach)
        warm[py, px] = 0.5 * (rng.random() - 0.42)
        height[py, px] = 0.02 * level + 0.01 * t / reach
    return value, height, warm


def grass():
    value, height, warm = blades(171, 26000, 13, 0.3)
    patch, broad = spectrum(172, 2, 14), spectrum(173, 1, 4)
    clover = step(0.72, 0.9, spectrum(174, 5, 26, 0.6))
    value = value * (0.74 + 0.36 * patch + 0.16 * broad) * (1 - 0.22 * clover)
    # Drier where it is lighter.
    dry = np.dstack([1 + 0.34 * warm + 0.22 * (patch - 0.5), np.ones_like(warm), 1 - 0.3 * warm - 0.25 * (patch - 0.5)])
    return grey(value) * dry, height, 0.92, 1.0


def asphalt():
    near, second, index = cells(9000, 181)
    tone = np.random.default_rng(182).random(9000)[index]
    stone = step(0.6, 2.4, second - near)
    patch, broad = spectrum(183, 2, 16, 0.8), spectrum(184, 1, 4)
    # Hairline cracks follow the edges of large cells.
    far, next_, _ = cells(14, 185)
    wander = 5 * (spectrum(186, 6, 60, 0.8) - 0.5)
    crack = 1 - step(0.3, 1.6, np.abs(next_ - far + wander))
    crack = crack * step(0.45, 0.7, spectrum(187, 1, 6))
    v = (0.70 + 0.46 * tone * stone) * (0.82 + 0.22 * patch + 0.12 * broad) * (1 - 0.2 * crack)
    return grey(v), 0.004 * stone - 0.003 * crack, 0.92 - 0.1 * patch, 1.0


def plating():
    """The side of a ship: welded plates of 3 by 2 m under many coats of paint.
    Between its frames the steel has sunk in a little, and rust runs from some
    of the seams."""
    edge, (tone, warm, _, _), across, down = bond(2, 3, 241)
    seam = 1 - step(0.8, 2.6, edge)
    dent = np.sin(np.pi * ((X / SIDE * 8) % 1)) ** 2 * np.sin(np.pi * down) ** 2
    roll, fine = spectrum(242, 2, 20, 1.0), spectrum(243, 40, 230, 0.3)
    # A run begins at a seam and fades on its way down.
    start = step(0.66, 0.95, spectrum(244, 6, 90, 0.5, (1, 40)))
    run = start * (1 - step(0.05, 0.75, down)) * step(0.45, 0.75, spectrum(245, 1, 6))
    scuff = step(0.86, 0.99, spectrum(246, 6, 160, 0.6, (5, 1))) * step(0.5, 0.8, spectrum(247, 1, 5))
    v = 0.92 + 0.05 * tone + 0.07 * (roll - 0.5) + 0.04 * (fine - 0.5) - 0.13 * seam - 0.09 * scuff
    colour = hue(v * (1 - 0.30 * run), 0.02 * (warm - 0.5) + 0.26 * run)
    height = 0.004 * seam - 0.012 * dent + 0.0004 * fine
    return colour, height, 0.36 + 0.10 * roll + 0.30 * run + 0.12 * scuff, 1.0


def container():
    """The wall of a container: folds every 30 cm with flat backs and slopes
    between them, scratched by its neighbours."""
    u = (X / SIDE * 8) % 1
    # Out, slope, in, slope.
    fold = step(0.0, 0.16, u) - step(0.50, 0.66, u)
    slope = np.where((u < 0.16) | ((u > 0.50) & (u < 0.66)), 1.0, 0.0)
    dirt, fine = drips(251, 90, 20), spectrum(252, 30, 220, 0.3)
    rub = step(0.80, 0.97, spectrum(253, 4, 150, 0.6, (7, 1))) * fold
    chip = step(0.955, 0.985, spectrum(254, 12, 120, 0.3) - 0.10 * (1 - step(0.72, 0.92, spectrum(255, 1, 7)))) * fold
    v = (0.80 + 0.20 * fold - 0.07 * slope) * (1 - 0.14 * dirt) + 0.05 * (fine - 0.5) + 0.10 * rub
    colour = np.where(chip[..., None] > 0.5, np.array([0.30, 0.15, 0.09]), hue(v, 0.10 * dirt) * TEXTURE_MEAN)
    return colour, 0.036 * fold + 0.0006 * fine, 0.46 + 0.16 * dirt + 0.1 * rub, 1 - step(0.4, 0.6, chip)


def yard():
    """Where cargo lies: slabs of 5 m with tarred joints, dark with tyres and
    oil, and mended here and there."""
    edge, (tone, warm, _, _), _, _ = bond(2, 2, 261, offset=0)
    wave = 1.2 * (spectrum(262, 3, 40, 0.9) - 0.5)
    joint = 1 - step(0.8, 2.2, edge + wave)
    grain, cloud = spectrum(263, 50, 250, 0.1), spectrum(264, 1, 9)
    # Lorries keep to their lanes, which run along the quay.
    wheel = np.zeros((SIDE, SIDE))
    for y, bend, phase, dark in ((70, 9, 0.4, 1.0), (108, 9, 0.4, 0.9), (236, 15, 2.0, 0.6), (274, 15, 2.0, 0.7), (401, 6, 4.0, 1.0), (439, 6, 4.0, 0.8)):
        path = y + bend * np.sin(2 * np.pi * X / SIDE + phase)
        wheel = np.maximum(wheel, dark * np.exp(-(((Y - path) / 6.5) ** 2)))
    wheel = wheel * (0.35 + 0.65 * step(0.25, 0.8, spectrum(265, 2, 60, 0.7, (1, 5))))
    oil = step(0.84, 1.0, spectrum(266, 3, 26, 1.1)) * step(0.4, 0.75, spectrum(268, 1, 5))
    crack = cracks(267, 12, 1.1)
    mended = np.zeros((SIDE, SIDE))
    for x, y, a, b in ((390, 170, 44, 30), (120, 350, 26, 48)):
        mended = np.maximum(mended, 1 - step(-1.0, 1.0, np.maximum(np.abs(X - x) - a, np.abs(Y - y) - b) + wave))
    v = 0.90 + 0.13 * (tone - 0.5) + 0.20 * (cloud - 0.5) + 0.16 * (grain - 0.5) + 0.10 * mended
    v = v * (1 - 0.34 * wheel) * (1 - 0.34 * oil) * (1 - 0.40 * crack) * (1 - 0.62 * joint)
    height = 0.003 * grain - 0.010 * joint - 0.004 * crack + 0.003 * mended
    return hue(v, 0.05 * (warm - 0.5) + 0.03 * oil), height, 0.90 - 0.22 * oil - 0.10 * wheel, 1.0


def girder():
    """Painted steel of a crane or a mast: plates welded every 3 m, a splice
    with its rows of bolts, and paint that has chipped down to the primer."""
    weld = np.abs((Y - 0.25 * SIDE + SIDE / 2) % SIDE - SIDE / 2)
    seam = 1 - step(0.8, 2.4, weld)
    # The splice lies half a repeat away from the weld.
    from_splice = np.abs(Y - 0.75 * SIDE)
    plate = 1 - step(40, 42, from_splice)
    pitch = SIDE / 16
    near = np.hypot((X + pitch / 2) % pitch - pitch / 2, np.minimum(np.abs(from_splice - 13), np.abs(from_splice - 29)))
    bolt = 1 - step(3.4, 5.0, near)
    brush, fine = spectrum(271, 3, 30, 0.9), spectrum(272, 30, 220, 0.3)
    run = drips(273, 80, 16)
    chip = step(0.965, 0.99, spectrum(274, 8, 130, 0.35) - 0.10 * (1 - step(0.74, 0.92, spectrum(275, 1, 6))))
    v = 0.93 + 0.07 * (brush - 0.5) + 0.04 * (fine - 0.5) - 0.12 * seam - 0.10 * run + 0.05 * plate
    v = v * (1 - 0.22 * (plate * (1 - step(38, 40, from_splice)) < 0.5) * plate) * (1 - 0.18 * step(5.0, 3.4, near) * (1 - bolt))
    colour = np.where(chip[..., None] > 0.5, np.array([0.26, 0.13, 0.08]), hue(v, 0.12 * run) * TEXTURE_MEAN)
    height = 0.004 * seam + 0.008 * plate + 0.012 * bolt + 0.0005 * fine
    return colour, height, 0.42 + 0.1 * brush + 0.2 * run, 1 - step(0.4, 0.6, chip)


def plaza():
    """Sawn granite for a large square: 128 slabs of 0.8 by 0.4 m before any comes
    again. They are close in tone, since it is seen from far above."""
    edge, (tone, warm, lean, dark), _, _ = bond(8, 16, 281)
    grain, cloud = spectrum(282, 40, 250, 0.15), spectrum(283, 1, 6)
    joint = step(0.2, 1.5, edge)
    # Feet and rain leave a few soft stains, and some slabs come from another block.
    stain = step(0.72, 1.0, spectrum(284, 2, 14, 1.0))
    v = 0.92 + 0.13 * (tone - 0.5) - 0.10 * (dark > 0.93) + 0.09 * (grain - 0.5) + 0.07 * (cloud - 0.5) - 0.07 * stain
    height = 0.004 * joint + 0.0012 * lean + 0.0005 * grain
    return hue(v * (0.62 + 0.38 * joint), 0.045 * (warm - 0.5)), height, 0.74 - 0.12 * stain + 0.06 * grain, 1.0


def flags():
    """Sawn granite of 60 by 30 cm, grey with a few warm stones among them."""
    edge, (tone, warm, pick, _), _, _ = bond(4, 8, 301)
    fine, speck = spectrum(302, 60, 250, 0.1), spectrum(303, 24, 120, 0.3)
    patch = spectrum(304, 1, 7)
    joint = step(0.5, 1.9, edge)
    pink = step(0.72, 0.78, pick)
    v = (0.80 + 0.20 * tone + 0.26 * (fine - 0.5) + 0.12 * (speck - 0.5) + 0.12 * (patch - 0.5))
    v = v * (1 - 0.13 * pink) * (0.40 + 0.60 * joint)
    return hue(v, 0.05 * (warm - 0.5) + 0.17 * pink), 0.005 * joint + 0.0006 * fine, 0.80, 1.0


def herringbone():
    """Concrete blocks of 20 by 10 cm that lie in turns along and across."""
    count = 16
    w = SIDE / count
    i, j = np.floor(X / w).astype(int), np.floor(Y / w).astype(int)
    u, v = X - i * w, Y - j * w
    turn = (i - j) % 4
    flat = turn < 2
    # Where its block begins, and the way within it.
    i0, j0 = np.where(turn == 1, i - 1, i) % count, np.where(turn == 2, j - 1, j) % count
    long = np.where(flat, u + w * (turn == 1), v + w * (turn == 2))
    wide = np.where(flat, v, u)
    edge = np.minimum(np.minimum(long, 2 * w - 1 - long), np.minimum(wide, w - 1 - wide))
    tone, warm = np.random.default_rng(311).random((2, count, count))[:, j0, i0]
    fine, patch = spectrum(312, 50, 240, 0.2), spectrum(313, 1, 7)
    joint = step(0.2, 1.7, edge)
    rounded = step(0.0, 4.5, edge)
    v = (0.72 + 0.36 * tone + 0.20 * (fine - 0.5) + 0.12 * (patch - 0.5)) * (0.42 + 0.58 * joint)
    return hue(v, 0.10 + 0.22 * (warm - 0.5)), 0.004 * rounded + 0.0006 * fine, 0.88, 1.0


def setts():
    """Blocks of 20 by 10 cm in rows, in three greys that are thrown together."""
    edge, (tone, warm, pick, _), _, _ = bond(8, 16, 321)
    fine, patch = spectrum(322, 50, 240, 0.2), spectrum(323, 1, 7)
    joint = step(0.2, 1.7, edge)
    shade = np.select([pick < 0.30, pick < 0.72], [0.56, 0.86], 1.10)
    v = (shade + 0.08 * (tone - 0.5) + 0.18 * (fine - 0.5) + 0.10 * (patch - 0.5)) * (0.42 + 0.58 * joint)
    return hue(v, 0.03 * (warm - 0.5)), 0.004 * step(0.0, 4.5, edge) + 0.0006 * fine, 0.88, 1.0


def washed():
    """Pebbles in washed concrete, between smooth bands every 1.2 m."""
    edge, (tone, _, _, _), _, _ = bond(2, 2, 331, offset=0)
    near, second, index = cells(5200, 332)
    own, warm = np.random.default_rng(333).random((2, 5200))[:, index]
    stone = step(0.5, 2.6, second - near)
    band = 1 - step(15, 17, edge)
    joint = step(0.6, 1.8, edge)
    patch, fine = spectrum(334, 1, 8), spectrum(335, 40, 230, 0.2)
    rough = (0.56 + 0.62 * own * stone)
    v = rough * (1 - band) + (0.94 + 0.08 * (fine - 0.5)) * band
    v = v * (0.94 + 0.08 * tone + 0.14 * (patch - 0.5)) * (0.42 + 0.58 * joint)
    tint = (0.05 + 0.30 * (warm - 0.45)) * (1 - band)
    return hue(v, tint), 0.004 * joint + 0.0022 * stone * (1 - band), 0.86, 1.0


def bake(name):
    """The two images of a material as uint8 RGBA."""
    colour, height, rough, tint = globals()[name]()
    full = lambda a: np.broadcast_to(np.asarray(a, float), (SIDE, SIDE))
    height, rough, tint = full(height), full(rough), full(tint)
    mean = (colour.mean(axis=2) * tint).sum() / max(tint.sum(), 1)
    if tint.any():
        # Only tinted texels are levelled: mortar keeps its own brightness.
        colour = colour * (1 + tint[..., None] * (TEXTURE_MEAN / mean - 1))
    pixel = METRES[name] / SIDE
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * pixel)
    up = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / (2 * pixel)
    length = np.sqrt(dx * dx + up * up + 1)
    hollow = soften(height, 5) - height
    ao = np.clip(1 - 14 * np.clip(hollow, 0, None), 0.45, 1)
    srgb = np.clip(colour, 0, 1) ** (1 / 2.2)
    pack = lambda *c: (np.clip(np.dstack(c), 0, 1) * 255 + 0.5).astype(np.uint8)
    return (
        pack(srgb, ao),
        pack(0.5 - 0.5 * dx / length, 0.5 - 0.5 * up / length, rough, tint),
    )


def write_png(path, pixels):
    chunk = lambda kind, data: (
        struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    )
    height, width, _ = pixels.shape
    rows = b"".join(b"\0" + row.tobytes() for row in pixels)
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    Path(path).write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    )


def save(name, folder):
    for kind, pixels in zip(("color", "surface"), bake(name)):
        write_png(Path(folder) / f"{name}_{kind}.png", pixels)
