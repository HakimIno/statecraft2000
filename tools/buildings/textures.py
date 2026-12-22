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
# Layer order is shared with apps/client/src/material_maps.rs. The number is
# how many metres one repeat covers.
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
    "gravel": 3.0,
    "paving": 2.4,
    "leaves": 1.6,
    "solar": 1.0,
    "rubble": 2.4,
    "ceramic": 1.2,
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


def smooth():
    v = 0.97 + 0.06 * spectrum(1, 1, 6)
    return grey(v), 0.0004 * spectrum(2, 20, 120, 0.4), 0.42 + 0.1 * spectrum(3, 2, 20), 1.0


def plaster():
    fine, patch = spectrum(11, 30, 230, 0.3), spectrum(12, 1, 7)
    runs = spectrum(13, 2, 60, 0.8, (1, 9))
    v = 0.9 + 0.1 * patch + 0.06 * fine - 0.07 * step(0.62, 1.0, runs)
    return hue(v, 0.02 * (patch - 0.5)), 0.003 * fine + 0.004 * patch, 0.86 + 0.08 * fine, 1.0


def brick():
    edge, (tone, warm, burnt, tilt), _, _ = bond(8, 32, 21)
    rough = spectrum(22, 25, 220, 0.4)
    face = step(0.4, 2.2, edge + 0.9 * (rough - 0.5))
    v = 0.78 + 0.4 * tone + 0.16 * (rough - 0.5)
    v = np.where(burnt > 0.9, v * 0.62, v)
    clay = hue(v, 0.14 * (warm - 0.5))
    mortar = np.array([0.50, 0.47, 0.42]) * (0.85 + 0.3 * rough[..., None])
    colour = np.where(face[..., None] > 0.5, clay * TEXTURE_MEAN, mortar)
    height = 0.007 * face + 0.0016 * rough + 0.002 * tilt * face
    return colour, height, 0.95 - 0.12 * face, step(0.3, 0.7, face)


def stone():
    edge, (tone, warm, _, tilt), _, _ = bond(4, 8, 31)
    grain, veins = spectrum(32, 20, 200, 0.5), spectrum(33, 2, 30, 1.2, (1, 2.5))
    joint = step(0.6, 2.6, edge)
    v = (0.88 + 0.16 * tone + 0.12 * (veins - 0.5) + 0.08 * (grain - 0.5)) * (0.55 + 0.45 * joint)
    return hue(v, 0.05 * (warm - 0.5)), 0.01 * joint + 0.0014 * grain + 0.002 * tilt, 0.78 + 0.1 * grain, 1.0


def concrete():
    cloud, grain = spectrum(41, 1, 9), spectrum(42, 30, 240, 0.3)
    runs = spectrum(43, 2, 50, 0.9, (1, 12))
    edge, (tone, _, _, _), across, down = bond(2, 3, 44, offset=0)
    joint = step(0.4, 1.8, edge)
    v = 0.86 + 0.14 * cloud + 0.06 * grain + 0.07 * tone - 0.12 * step(0.55, 1.0, runs)
    px, py = across * SIDE / 2, down * SIDE / 3
    tie = np.ones_like(v)
    for tx in (0.2, 0.8):
        for ty in (0.22, 0.78):
            tie *= step(1.8, 3.4, np.hypot(px - tx * SIDE / 2, py - ty * SIDE / 3))
    v = v * (0.62 + 0.38 * joint) * (0.66 + 0.34 * tie)
    return hue(v, 0.02 * (cloud - 0.5)), 0.005 * joint + 0.004 * tie + 0.001 * grain, 0.84, 1.0


def wood():
    boards = 16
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
    v = (0.74 + 0.3 * tone + 0.42 * (grain - 0.5)) * (0.25 + 0.75 * gap)
    return hue(v, 0.10 * (warm - 0.5)), 0.008 * gap + 0.0012 * grain, 0.72 + 0.12 * grain, 1.0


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
    lap = step(0.0, 0.10, v)
    height = 0.045 * crown - 0.02 * pan + 0.022 * v + 0.001 * grain
    shade = (0.45 + 0.55 * lap) * (0.62 + 0.38 * step(0.0, 0.5, crown))
    value = (0.82 + 0.34 * tone + 0.12 * (grain - 0.5)) * shade
    value = np.where(moss > 0.93, value * 0.74, value)
    return hue(value, 0.12 * (warm - 0.5)), height, 0.8 + 0.1 * grain, 1.0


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
    w = SIDE / 4
    u = (X % w) / w
    rib = 1 - step(0.018, 0.034, np.abs(u - 0.5))
    pan, runs = spectrum(81, 1, 6), spectrum(82, 2, 60, 0.9, (1, 10))
    shade = 1 - 0.3 * (1 - step(0.03, 0.09, np.abs(u - 0.5))) * (1 - rib)
    v = (0.94 + 0.08 * pan - 0.06 * runs) * shade + 0.1 * rib
    return grey(v), 0.024 * rib + 0.003 * pan, 0.36 + 0.14 * runs, 1.0


def corrugated():
    wave = 0.5 + 0.5 * np.cos(2 * np.pi * X * 16 / SIDE)
    runs = spectrum(91, 2, 70, 0.8, (1, 10))
    sheet = step(0.0, 3.0, Y % (SIDE / 2))
    v = (0.80 + 0.26 * wave - 0.12 * step(0.5, 1.0, runs)) * (0.72 + 0.28 * sheet)
    return grey(v), 0.018 * wave + 0.003 * sheet, 0.45 + 0.2 * runs, 1.0


def gravel():
    near, second, index = cells(2600, 101)
    tone = np.random.default_rng(102).random(2600)[index]
    patch = spectrum(103, 1, 8)
    dome = step(0.0, 5.0, second - near)
    v = (0.68 + 0.5 * tone) * (0.7 + 0.3 * dome) * (0.86 + 0.2 * patch)
    return hue(v, 0.06 * (tone - 0.5)), 0.012 * dome, 0.95, 1.0


def paving():
    edge, (tone, warm, _, tilt), _, _ = bond(4, 4, 111, offset=0)
    grain, patch = spectrum(112, 30, 230, 0.3), spectrum(113, 1, 8)
    joint = step(0.5, 2.2, edge)
    v = (0.84 + 0.16 * tone + 0.08 * (grain - 0.5) + 0.1 * (patch - 0.5)) * (0.5 + 0.5 * joint)
    return hue(v, 0.05 * (warm - 0.5)), 0.006 * joint + 0.001 * grain, 0.86, 1.0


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
    edge, (tone, warm, _, _), _, down = bond(2, 8, 151)
    joint = step(0.6, 3.0, edge)
    grain = spectrum(152, 10, 200, 0.5)
    v = (0.84 + 0.2 * tone + 0.05 * (grain - 0.5)) * (0.42 + 0.58 * joint) * (1.04 - 0.1 * down)
    return hue(v, 0.06 * (warm - 0.5)), 0.012 * joint, 0.5 + 0.1 * grain, 1.0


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
