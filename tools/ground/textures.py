"""What the land is made of, seen from above or, for rock, from the side.

    python textures.py [NAME ..] [--preview FILE]

Each layer is 1024 px square, seamless, and two RGBA images in assets/runtime/ground:
  <name>_color.png    sRGB colour as it is in nature, height in alpha
  <name>_surface.png  normal x and y (y up), roughness, ambient occlusion

The heights decide what shows where two layers meet: grass stands between stones
instead of fading over them. Order and size in metres match `ground.rs`. It needs
NumPy alone. The layers do not depend on each other and are made in parallel.
"""
import argparse
import math
import multiprocessing
import struct
import sys
import zlib
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/runtime/ground"
SIDE = 1024
# How many metres one repeat covers. Matches `LAYERS` in ground.rs.
METRES = {
    "turf": 4.0,
    "meadow": 56.0,
    "litter": 5.0,
    "crag": 26.0,
    "scree": 9.0,
    "sand": 7.0,
    "canopy": 110.0,
    "earth": 6.0,
}
Y, X = np.mgrid[0:SIDE, 0:SIDE].astype(np.float32)


# Noise and shapes, all seamless


def noise(seed, low, high, power=1.0, stretch=(1.0, 1.0)):
    """From 0 to 1 with `low` to `high` waves per side."""
    white = np.fft.rfft2(np.random.default_rng(seed).standard_normal((SIDE, SIDE)))
    fx, fy = np.fft.rfftfreq(SIDE, 1 / SIDE), np.fft.fftfreq(SIDE, 1 / SIDE)
    r = np.hypot(fx[None, :] * stretch[0], fy[:, None] * stretch[1])
    keep = (r >= low) & (r <= high)
    out = np.fft.irfft2(white * np.where(keep, 1 / np.maximum(r, 1) ** power, 0), s=(SIDE, SIDE))
    a, b = np.percentile(out[::4, ::4], [1, 99])
    return np.clip((out - a) / (b - a), 0, 1).astype(np.float32)


def soften(a, radius):
    fx, fy = np.fft.rfftfreq(SIDE), np.fft.fftfreq(SIDE)
    g = np.exp(-2 * (np.pi * radius) ** 2 * (fx[None, :] ** 2 + fy[:, None] ** 2))
    return np.fft.irfft2(np.fft.rfft2(a) * g, s=(SIDE, SIDE)).astype(np.float32)


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    t = np.asarray(t)
    return a + (b - a) * (t[..., None] if np.ndim(a) == 3 or np.ndim(b) == 3 or np.shape(a) == (3,) else t)


def read(a, x, y):
    """`a` at places between its pixels."""
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    u, v = x - x0, y - y0
    x0, y0, x1, y1 = x0 % SIDE, y0 % SIDE, (x0 + 1) % SIDE, (y0 + 1) % SIDE
    return (a[y0, x0] * (1 - u) + a[y0, x1] * u) * (1 - v) + (a[y1, x0] * (1 - u) + a[y1, x1] * u) * v


def shards(count, seed, stretch=1.0, warp=None):
    """Broken stone: every cell is a plane of its own that leans some way. Returns
    the planes, from about -1 to 1, and how far the next cell is, in cells."""
    random = np.random.default_rng(seed)
    nx, ny = count, max(1, round(count * stretch))
    ox, oy, lean, turn, lift = random.random((5, ny, nx))
    x, y = (X, Y) if warp is None else (X + warp[0], Y + warp[1])
    gx, gy = x * nx / SIDE, y * ny / SIDE
    cx, cy = np.floor(gx).astype(int), np.floor(gy).astype(int)
    best = np.full((SIDE, SIDE), 9.0, np.float32)
    second, plane = best.copy(), np.zeros_like(best)
    for j in (-1, 0, 1):
        for i in (-1, 0, 1):
            kx, ky = (cx + i) % nx, (cy + j) % ny
            dx = gx - (cx + i + 0.1 + 0.8 * ox[ky, kx])
            dy = gy - (cy + j + 0.1 + 0.8 * oy[ky, kx])
            d = np.hypot(dx, dy)
            a, tilt = turn[ky, kx] * math.tau, 0.35 + 0.9 * lean[ky, kx]
            own = (lift[ky, kx] - 0.5) * 1.3 + tilt * (dx * np.cos(a) + dy * np.sin(a))
            near = d < best
            second = np.where(near, best, np.minimum(second, d))
            plane = np.where(near, own, plane)
            best = np.where(near, d, best)
    return plane.astype(np.float32), (second - best).astype(np.float32)


class Heap:
    """Things thrown on the ground. The highest shows."""

    def __init__(self, height, colour):
        self.height, self.colour = height.astype(np.float32).copy(), colour.astype(np.float32).copy()

    def window(self, x, y, reach):
        xs = np.arange(int(x - reach), int(x + reach) + 2)
        ys = np.arange(int(y - reach), int(y + reach) + 2)
        return np.ix_(ys % SIDE, xs % SIDE), xs[None, :] - x, ys[:, None] - y

    def drop(self, at, height, colour, inside):
        own = self.height[at]
        over = inside & (height > own)
        self.height[at] = np.where(over, height, own)
        paint = np.broadcast_to(colour, (*over.shape, 3))
        self.colour[at] = np.where(over[..., None], paint, self.colour[at])

    def stone(self, random, x, y, r, tall, colour, sides=7):
        """A broken stone: a dome that planes cut."""
        at, dx, dy = self.window(x, y, r * 1.35)
        turn, flat = random.random() * math.tau, random.uniform(0.6, 1.0)
        u = (dx * math.cos(turn) + dy * math.sin(turn)) / r
        v = (dy * math.cos(turn) - dx * math.sin(turn)) / (r * flat)
        rim = np.full(np.broadcast_shapes(u.shape, v.shape), 9.0)
        for k in range(sides):
            a = (k + random.uniform(-0.3, 0.3)) * math.tau / sides
            rim = np.minimum(rim, random.uniform(0.75, 1.05) - (u * math.cos(a) + v * math.sin(a)))
        a = random.random() * math.tau
        top = 0.62 + 0.34 * (u * math.cos(a) + v * math.sin(a))
        shape = np.minimum(np.clip(rim, 0, None) * random.uniform(1.6, 2.8), np.clip(top, 0.2, 1))
        base = self.height[int(y) % SIDE, int(x) % SIDE]
        self.drop(at, base * 0.6 + tall * shape, np.asarray(colour) * (0.86 + 0.24 * shape[..., None]), rim > 0)

    def streaks(self, x, y, turn, long, wide, base, rise, colour, bend, points=22):
        """Many blades or twigs at once, each thicker at its foot."""
        t = np.linspace(0, 1, points)[None, :]
        a = turn[:, None] + bend[:, None] * t
        px = x[:, None] + long[:, None] * t * np.cos(a)
        py = y[:, None] + long[:, None] * t * np.sin(a)
        for side in np.linspace(-1, 1, 5):
            reach = wide[:, None] * side * (1 - 0.85 * t**1.5)
            qx = np.round(px - np.sin(a) * reach).astype(int) % SIDE
            qy = np.round(py + np.cos(a) * reach).astype(int) % SIDE
            own = base[:, None] + rise[:, None] * t * (1 - 0.35 * t) - 0.0012 * abs(side)
            order = np.argsort(own, axis=None)
            flat = (qy * SIDE + qx).ravel()[order]
            level = own.ravel()[order]
            shade = (0.55 + 0.6 * t) * (1 - 0.18 * (side + 1) / 2)
            paint = (colour[:, None, :] * shade[..., None]).reshape(-1, 3)[order]
            # Later writes win, so the highest of each pixel stays.
            best = np.full(SIDE * SIDE, -9.0, np.float32)
            best[flat] = level
            hue = np.zeros((SIDE * SIDE, 3), np.float32)
            hue[flat] = paint
            over = best > self.height.ravel()
            self.height.ravel()[over] = best[over]
            self.colour.reshape(-1, 3)[over] = hue[over]


def tones(random, count, colours, shares, loose=0.18):
    """A colour for each of many things, picked by share and varied a little."""
    pick = random.choice(len(colours), count, p=np.array(shares) / sum(shares))
    own = np.array(colours, np.float32)[pick]
    return own * random.uniform(1 - loose, 1 + loose, (count, 1)) * random.uniform(0.98, 1.02, (count, 3))


# The layers. Each gives colours in linear light, heights in metres and roughness.


def turf():
    """Grass from a man's height: blades, dead ones among them, and clover."""
    random = np.random.default_rng(11)
    clumps, bare = noise(12, 3, 22, 0.8), noise(13, 2, 12)
    soil = mix(np.array([0.040, 0.030, 0.017]), np.array([0.075, 0.056, 0.032]), noise(14, 20, 300, 0.4))
    heap = Heap(0.004 * noise(15, 30, 300, 0.5), soil)
    pixel = METRES["turf"] / SIDE
    for part in range(3):
        n = 26000
        x, y = random.random((2, n)) * SIDE
        thick = clumps[y.astype(int), x.astype(int)]
        keep = random.random(n) < 0.35 + 0.85 * thick
        x, y, thick = x[keep], y[keep], thick[keep]
        n = len(x)
        colour = tones(random, n, [(0.085, 0.125, 0.026), (0.115, 0.145, 0.036), (0.062, 0.100, 0.024), (0.185, 0.165, 0.062), (0.235, 0.190, 0.095)],
                       [34, 24, 22, 13, 7], 0.25)
        long = random.uniform(0.05, 0.13, n) * (0.7 + 0.6 * thick) / pixel
        heap.streaks(x, y, random.random(n) * math.tau, long, random.uniform(0.7, 1.5, n), 0.004 + 0.012 * part * thick,
                     random.uniform(0.02, 0.06, n) * (0.5 + thick), colour, random.normal(0, 0.6, n))
    # Clover and small weeds.
    for _ in range(900):
        x, y = random.random(2) * SIDE
        if bare[int(y), int(x)] < 0.62:
            continue
        for k in range(3):
            a = k * math.tau / 3 + random.random()
            at, dx, dy = heap.window(x + 3.4 * math.cos(a), y + 3.4 * math.sin(a), 4)
            d = np.hypot(dx, dy)
            heap.drop(at, 0.045 + 0.004 * (1 - d / 4), np.array([0.060, 0.120, 0.030]) * random.uniform(0.8, 1.25) * (0.8 + 0.08 * d[..., None]), d < random.uniform(2.6, 3.8))
    return heap.colour, heap.height, 0.86


def meadow():
    """Wild grassland from the air: tussocks that the wind combed one way, old straw
    among green, thin places with soil, and low weeds. Its colours are those of a
    summer; `land.wgsl` dries it by the place and the season."""
    random = np.random.default_rng(21)
    broad, middle = noise(22, 2, 8, 1.0), noise(23, 6, 34, 0.9)
    thin = step(0.66, 0.92, 0.55 * noise(24, 4, 26, 0.9) + 0.45 * noise(25, 30, 160, 0.6))
    soil = mix(np.array([0.052, 0.046, 0.022]), np.array([0.098, 0.076, 0.042]), noise(26, 40, 420, 0.4))
    heap = Heap(0.05 * middle + 0.02 * noise(27, 60, 400, 0.4), soil)
    pixel = METRES["meadow"] / SIDE
    # The wind turns a little from place to place.
    wind = 0.55 + 1.5 * (soften(noise(28, 1, 5, 1.2), 24) - 0.5)
    green = [(0.074, 0.098, 0.022), (0.104, 0.120, 0.028), (0.054, 0.074, 0.018)]
    straw = [(0.196, 0.156, 0.050), (0.150, 0.130, 0.040), (0.240, 0.186, 0.076)]
    for part in range(4):
        # Tussocks of many blades each. The later ones stand higher.
        n = 7200
        x, y = random.random((2, n)) * SIDE
        at = (y.astype(int), x.astype(int))
        keep = random.random(n) > 0.86 * thin[at] + 0.10
        x, y = x[keep], y[keep]
        n, at = len(x), (y.astype(int), x.astype(int))
        old = random.random(n) < 0.10 + 0.46 * step(0.35, 0.85, 0.5 * middle[at] + 0.5 * broad[at])
        paint = np.where(old[:, None], tones(random, n, straw, [5, 4, 2], 0.22), tones(random, n, green, [5, 3, 4], 0.22))
        size = random.uniform(0.20, 0.62, n) * (0.75 + 0.5 * middle[at])
        blades = 13
        spin = np.repeat(wind[at] * math.tau * 0.5, blades) + random.normal(0, 0.55, n * blades)
        spread = np.repeat(size, blades) * 0.34 / pixel
        foot = random.normal(0, 1, (2, n * blades)) * spread
        long = np.repeat(size, blades) * random.uniform(0.7, 1.5, n * blades) / pixel
        tall = np.repeat(size, blades) * random.uniform(0.35, 0.8, n * blades)
        base = np.repeat(0.05 * part + 0.10 * middle[at], blades)
        colour = np.repeat(paint, blades, 0) * random.uniform(0.80, 1.20, (n * blades, 1))
        heap.streaks(np.repeat(x, blades) + foot[0], np.repeat(y, blades) + foot[1], spin, long, random.uniform(0.35, 0.85, n * blades),
                     base, tall, colour, random.normal(0, 0.35, n * blades), 16)
    # Low weeds and seedlings of shrubs, darker than the grass, in loose swarms.
    swarm, rough = noise(31, 3, 14), noise(32, 90, 460, 0.25)
    for _ in range(1500):
        x, y = random.random(2) * SIDE
        if swarm[int(y), int(x)] < random.uniform(0.55, 1.05):
            continue
        r = random.uniform(3.0, 9.0) * random.uniform(0.5, 1.0)
        at, dx, dy = heap.window(x, y, r * 1.3)
        own = rough[at] - 0.5
        d = np.hypot(dx, dy) / r + 1.3 * own
        dome = np.sqrt(np.clip(1 - d * d, 0, 1))
        tone = np.array([0.040, 0.058, 0.016]) * random.uniform(0.8, 1.5)
        heap.drop(at, heap.height[int(y), int(x)] + 0.045 * r * dome, tone * (0.50 + 0.65 * dome[..., None] + 0.9 * own[..., None]), d < 1)
    # Between the tussocks less light comes down.
    low = np.clip(soften(heap.height, 5) - heap.height, 0, None)
    return heap.colour * np.clip(1.16 - 2.3 * low, 0.35, 1.16)[..., None], heap.height, 0.92


def litter():
    """The floor of a forest: leaves of last year, twigs, moss and needles."""
    random = np.random.default_rng(41)
    moss, patch_ = noise(42, 3, 30, 0.9), noise(43, 2, 14)
    ground = mix(np.array([0.030, 0.021, 0.012]), np.array([0.060, 0.042, 0.024]), noise(44, 20, 300, 0.4))
    heap = Heap(0.01 * noise(45, 5, 60), ground)
    browns = [(0.120, 0.072, 0.034), (0.165, 0.105, 0.052), (0.080, 0.050, 0.027), (0.210, 0.150, 0.082), (0.100, 0.085, 0.035)]
    paint = tones(random, 15000, browns, [30, 25, 25, 9, 11], 0.3)
    for own in paint:
        x, y = random.random(2) * SIDE
        long, wide, turn = random.uniform(5, 11), random.uniform(0.35, 0.6), random.random() * math.tau
        at, dx, dy = heap.window(x, y, long)
        u = (dx * math.cos(turn) + dy * math.sin(turn)) / long
        v = (dy * math.cos(turn) - dx * math.sin(turn)) / (long * wide)
        rim = 1 - np.abs(u) ** 1.6 - v * v
        lean = random.normal(0, 0.007, 2)
        height = 0.012 + random.random() * 0.02 + lean[0] * u + lean[1] * v
        vein = 1 - 0.22 * (np.abs(v) < 0.12)
        heap.drop(at, height, own * ((0.80 + 0.25 * np.abs(v)) * vein)[..., None], rim > 0)
    n = 420
    x, y = random.random((2, n)) * SIDE
    heap.streaks(x, y, random.random(n) * math.tau, random.uniform(20, 90, n), random.uniform(0.8, 2.4, n), np.full(n, 0.034),
                 np.full(n, 0.006), tones(random, n, [(0.070, 0.050, 0.034), (0.12, 0.095, 0.070)], [2, 1]), random.normal(0, 0.4, n), 90)
    # Moss creeps between the leaves, and never ends in a clean line.
    green = step(0.62, 0.90, moss + 0.62 * (noise(46, 40, 300, 0.3) - 0.5) - 6.0 * (heap.height - 0.02))
    c = mix(heap.colour, np.array([0.055, 0.082, 0.020]) * (0.6 + 0.8 * noise(47, 60, 400, 0.2))[..., None], 0.85 * green)
    return c * (0.8 + 0.4 * patch_)[..., None], heap.height + 0.008 * green, 0.90


def crag():
    """The face of a cliff, seen from the side: beds of stone that weather back at
    different rates, broken into buttresses by upright joints, with stains that run
    down, lichen and moss."""
    warp = 60 * (noise(51, 1, 5) - 0.5) + 22 * (noise(52, 5, 26, 1.2) - 0.5) + 5 * (noise(53, 26, 200, 1.2) - 0.5)
    # Beds of unequal thickness, a little aslant. Whole waves keep them seamless.
    y = (Y + warp + 44 * np.sin(math.tau * X / SIDE)) % SIDE

    def beds(count, seed):
        random = np.random.default_rng(seed)
        edges = np.concatenate([[0], np.cumsum(random.uniform(0.3, 1.9, count))])
        edges = edges / edges[-1] * SIDE
        bed = np.clip(np.searchsorted(edges, y, side="right") - 1, 0, count - 1)
        within = (y - edges[bed]) / (edges[bed + 1] - edges[bed])
        return within, *random.random((3, count))[:, bed]

    within, jut, tone, warm = beds(13, 54)
    thin, slip, shade, _ = beds(64, 55)
    # A bed stands out most at its top, and is hollow where it meets the next.
    lip = step(0.0, 0.07, within) * (1 - 0.75 * step(0.35, 1.0, within) ** 1.5)
    leaf = step(0.0, 0.22, thin) * (1 - 0.6 * step(0.5, 1.0, thin))
    # Ridges that run down, wide ones and narrow ones, each cut off by the beds.
    offset = (SIDE * jut).astype(int)
    rows, columns = Y.astype(int), X.astype(int)
    upright = noise(56, 3, 60, 1.35, stretch=(1.0, 3.2))[rows, (columns + offset) % SIDE]
    narrow = noise(57, 10, 200, 1.25, stretch=(1.0, 2.6))[rows, (columns + 3 * offset) % SIDE]
    buttress, rib = 1 - np.abs(2 * upright - 1), 1 - np.abs(2 * narrow - 1)
    rough = noise(58, 6, 500, 1.35)
    bend = (30 * (noise(59, 6, 60, 1.2) - 0.5), 30 * (noise(60, 6, 60, 1.2) - 0.5))
    block, gap = shards(11, 61, 0.8, warp=bend)
    chip, _ = shards(38, 62, 0.8, warp=bend)
    broken = step(0.45, 0.75, noise(63, 2, 12))
    height = 0.95 * buttress + 0.60 * jut + 0.42 * lip + 0.34 * rib + 0.16 * leaf * (0.4 + slip)
    height += 0.75 * rough + broken * (0.30 * block + 0.10 * chip)
    # Few cracks go right through.
    crack = (1 - step(0.0, 0.035, gap)) * step(0.55, 0.80, noise(64, 3, 24))
    height -= 0.35 * crack
    fine = noise(65, 60, 500, 0.5)
    grey, tan, dark = np.array([0.222, 0.210, 0.190]), np.array([0.275, 0.232, 0.175]), np.array([0.128, 0.120, 0.110])
    c = mix(grey, tan, np.clip(0.75 * warm * noise(66, 2, 14) + 0.20 * shade - 0.05, 0, 1))
    c = mix(c, dark, 0.38 * (tone > 0.62) * step(0.2, 0.5, rough) + 0.20 * step(0.55, 0.9, noise(67, 3, 40, 1.2)))
    c = c * (0.62 + 0.34 * rough + 0.16 * leaf + 0.22 * fine)[..., None]
    # Water stains the rock below ledges, and rust with it.
    runs = noise(68, 8, 180, 0.7, stretch=(1.0, 9.0))
    c = c * (1 - 0.36 * step(0.62, 0.97, runs) * step(0.3, 0.7, noise(69, 2, 10)))[..., None]
    c = mix(c, np.array([0.250, 0.150, 0.080]), 0.26 * step(0.80, 0.99, noise(70, 5, 90, 0.8, stretch=(1.0, 7.0))))
    lichen = step(0.70, 0.90, 0.7 * noise(71, 8, 90, 0.9) + 0.3 * fine)
    c = mix(c, np.array([0.330, 0.325, 0.255]), 0.34 * lichen)
    moss = step(0.66, 0.92, 0.65 * noise(72, 4, 60, 1.1) + 0.40 * (1 - lip))
    c = mix(c, np.array([0.072, 0.086, 0.030]), 0.50 * moss)
    # Dust and shade gather in what lies back.
    hollow = height - soften(height, 26)
    c = c * np.clip(0.88 + 0.55 * hollow, 0.5, 1.25)[..., None]
    return c * (1 - 0.45 * crack)[..., None], height, 0.82


def scree():
    """Stones that fell from a cliff, of all sizes, with grit between them."""
    random = np.random.default_rng(71)
    c = mix(np.array([0.105, 0.090, 0.070]), np.array([0.180, 0.158, 0.125]), noise(72, 30, 420, 0.3))
    heap = Heap(0.02 * noise(73, 4, 60) + 0.006 * noise(74, 100, 400, 0.2), c)
    colours = [(0.225, 0.212, 0.190), (0.165, 0.155, 0.140), (0.285, 0.245, 0.190), (0.130, 0.122, 0.112), (0.250, 0.235, 0.215)]
    for count, low, high in ((3800, 3.0, 7), (900, 7, 17), (130, 17, 40), (22, 40, 74)):
        paint = tones(random, count, colours, [34, 30, 12, 14, 10], 0.12)
        for own in paint:
            x, y = random.random(2) * SIDE
            r = random.uniform(low, high)
            heap.stone(random, x, y, r, r * METRES["scree"] / SIDE * random.uniform(0.6, 1.0), own, random.integers(5, 9))
    c = heap.colour * (0.74 + 0.52 * noise(75, 60, 480, 0.3))[..., None]
    lichen = step(0.72, 0.88, 0.75 * noise(76, 6, 50) + 0.25 * noise(77, 100, 400, 0.2))
    return mix(c, np.array([0.260, 0.265, 0.185]), 0.28 * lichen), heap.height, 0.86


def sand():
    """A beach: ripples of the wind, grains, a few shells and pebbles."""
    warp = 46 * (noise(81, 2, 8) - 0.5) + 10 * (noise(82, 8, 40) - 0.5)
    phase = math.tau * (22 * (Y + warp) / SIDE + 6 * X / SIDE)
    ripple = 0.5 + 0.5 * np.sin(phase + 0.55 * np.sin(phase))
    strong = step(0.25, 0.75, noise(83, 2, 9))
    grain, patch_ = noise(84, 120, 512, 0.0), noise(85, 3, 40, 0.8)
    height = 0.011 * ripple * strong + 0.014 * patch_ + 0.0012 * grain
    c = mix(np.array([0.360, 0.285, 0.180]), np.array([0.500, 0.415, 0.285]), 0.5 * patch_ + 0.5 * grain)
    c = c * (0.90 + 0.14 * ripple * strong)[..., None]
    random = np.random.default_rng(86)
    heap = Heap(height, c)
    colours = [(0.30, 0.27, 0.23), (0.62, 0.56, 0.48), (0.17, 0.155, 0.14), (0.42, 0.33, 0.25)]
    for own in tones(random, 620, colours, [3, 3, 2, 2]):
        x, y = random.random(2) * SIDE
        r = random.uniform(1.2, 4.6)
        heap.stone(random, x, y, r, 0.004 + r * 0.0035, own)
    return heap.colour, heap.height, 0.90


def canopy():
    """A forest from the air: crowns that shade each other, some lighter ones."""
    random = np.random.default_rng(91)
    fine, leafy = noise(92, 90, 480, 0.25), noise(93, 40, 200, 0.4)
    heap = Heap(np.zeros((SIDE, SIDE)), np.broadcast_to(np.array([0.012, 0.018, 0.008]), (SIDE, SIDE, 3)))
    pixel = METRES["canopy"] / SIDE
    colours = [(0.044, 0.070, 0.019), (0.058, 0.086, 0.022), (0.034, 0.056, 0.020), (0.084, 0.104, 0.028), (0.070, 0.074, 0.026)]
    # In a loose grid, so that no hole is wider than a crown.
    across = 21
    places = [((i + random.uniform(-0.1, 1.1)) * SIDE / across, (j + random.uniform(-0.1, 1.1)) * SIDE / across) for j in range(across) for i in range(across)]
    places += [tuple(random.random(2) * SIDE) for _ in range(260)]
    paint = tones(random, len(places), colours, [30, 25, 24, 10, 11], 0.20)
    for own, (x, y) in zip(paint, places):
        r = random.uniform(2.2, 4.9) / pixel
        tall = random.uniform(8.0, 15.0)
        at, dx, dy = heap.window(x, y, r * 1.25)
        a = np.arctan2(dy, dx)
        lobes = 1 + 0.10 * np.sin(a * random.integers(4, 7) + random.random() * 6) + 0.06 * np.sin(a * random.integers(8, 13) + random.random() * 6)
        d = np.hypot(dx, dy) / (r * lobes) + 0.34 * (leafy[at] - 0.5) + 0.16 * (fine[at] - 0.5)
        dome = np.sqrt(np.clip(1 - d * d, 0, 1))
        height = tall - 3.6 * (1 - dome) + 1.1 * (leafy[at] - 0.5) + 0.55 * (fine[at] - 0.5)
        shade = 0.30 + 0.62 * dome + 0.55 * (leafy[at] - 0.5) + 0.45 * (fine[at] - 0.5)
        heap.drop(at, height, own * np.clip(shade, 0.12, 1.4)[..., None], d < 1)
    # What lies lower sees less sky.
    low = np.clip(soften(heap.height, 9) - heap.height, 0, None)
    return heap.colour * np.clip(1.12 - 0.16 * low, 0.25, 1.12)[..., None], heap.height, 0.95


def earth():
    """Bare ground: clods, cracks where it dried, grit and a little grass."""
    random = np.random.default_rng(101)
    clods, gap = shards(46, 102, warp=(16 * (noise(103, 8, 60) - 0.5), 16 * (noise(104, 8, 60) - 0.5)))
    patch_, fine = noise(105, 2, 18), noise(106, 60, 480, 0.3)
    height = 0.016 * patch_ + 0.006 * np.clip(clods, -1, 1) + 0.004 * fine - 0.008 * (1 - step(0, 0.10, gap)) * step(0.4, 0.7, patch_)
    c = mix(np.array([0.112, 0.078, 0.045]), np.array([0.205, 0.150, 0.092]), 0.6 * patch_ + 0.4 * fine)
    c = c * (0.82 + 0.10 * np.clip(clods, -1, 1) + 0.26 * fine)[..., None]
    heap = Heap(height, c)
    colours = [(0.22, 0.20, 0.17), (0.15, 0.13, 0.11), (0.28, 0.23, 0.17)]
    for own in tones(random, 1500, colours, [3, 2, 2]):
        x, y = random.random(2) * SIDE
        r = 1.4 + 5.5 * random.random() ** 3
        heap.stone(random, x, y, r, r * 0.0045, own)
    n = 5200
    x, y = random.random((2, n)) * SIDE
    keep = noise(107, 4, 30)[y.astype(int), x.astype(int)] > 0.66
    x, y = x[keep], y[keep]
    n = len(x)
    heap.streaks(x, y, random.random(n) * math.tau, random.uniform(9, 22, n), random.uniform(0.6, 1.2, n), np.full(n, 0.012), random.uniform(0.01, 0.03, n),
                 tones(random, n, [(0.095, 0.120, 0.034), (0.21, 0.175, 0.085)], [3, 2]), random.normal(0, 0.6, n))
    return heap.colour, heap.height, 0.92


# Files


def bake(name):
    colour, height, rough = globals()[name]()
    pixel = METRES[name] / SIDE
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * pixel)
    up = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / (2 * pixel)
    # A blade of grass stands straight up. No normal needs to follow that.
    steep = np.hypot(dx, up)
    tame = 1.6 / np.maximum(steep, 1.6)
    dx, up = dx * tame, up * tame
    length = np.sqrt(dx * dx + up * up + 1)
    wide = np.percentile(height, 99) - np.percentile(height, 1)
    hollow = 0.6 * np.clip(soften(height, 3) - height, 0, None) + 0.6 * np.clip(soften(height, 11) - height, 0, None)
    ao = np.clip(1 - 1.9 * hollow / wide, 0.30, 1)
    level = np.clip((height - np.percentile(height, 1)) / wide, 0, 1)
    srgb = np.clip(colour, 0, 1) ** (1 / 2.2)
    # Coarser steps than eight bits do not show in noise, and halve the files.
    pack = lambda parts, bits: np.dstack([
        (np.round(np.clip(np.broadcast_to(p, (SIDE, SIDE)), 0, 1) * (2**b - 1)) * (255 / (2**b - 1)) + 0.5).astype(np.uint8)
        for p, b in zip(parts, bits)])
    return (
        pack([srgb[..., 0], srgb[..., 1], srgb[..., 2], level], (7, 7, 7, 5)),
        pack([0.5 - 0.5 * dx / length, 0.5 - 0.5 * up / length, rough, ao], (6, 6, 5, 5)),
    )


def write_png(path, pixels):
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    height, width, depth = pixels.shape
    rows = b"".join(b"\0" + row.tobytes() for row in pixels)
    head = struct.pack(">IIBBBBB", width, height, 8, {3: 2, 4: 6}[depth], 0, 0, 0)
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def make(name):
    images = bake(name)
    for kind, pixels in zip(("color", "surface"), images):
        write_png(OUT / f"{name}_{kind}.png", pixels)
    return name, images


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--preview", metavar="FILE", help="also write all of them, lit from the upper left, as one picture")
    options = parser.parse_args()
    names = options.names or list(METRES)
    if unknown := [n for n in names if n not in METRES]:
        parser.error(f"unknown: {', '.join(unknown)}. Layers: {', '.join(METRES)}")
    OUT.mkdir(parents=True, exist_ok=True)
    shown = []
    with multiprocessing.Pool(min(len(names), 6)) as pool:
        for name, (colour, surface) in pool.imap(make, names):
            size = sum((OUT / f"{name}_{k}.png").stat().st_size for k in ("color", "surface")) >> 10
            print(f"{name:<8} {METRES[name]:5} m  mean {np.round((colour[..., :3] / 255.0) ** 2.2, 3).mean((0, 1)).round(3)}  {size} KiB", flush=True)
            n = surface[..., :2] / 127.5 - 1
            up = np.sqrt(np.clip(1 - (n**2).sum(-1), 0, 1))
            lit = np.clip(-0.5 * n[..., 0] + 0.5 * n[..., 1] + 0.7 * up, 0, 2) * 1.25 + 0.3
            shown.append(np.clip(((colour[..., :3] / 255.0) ** 2.2 * (lit * surface[..., 3] / 255)[..., None] * 1.6), 0, 1) ** (1 / 2.2))
    if options.preview:
        while len(shown) % 4:
            shown.append(np.zeros((SIDE, SIDE, 3)))
        rows = [np.hstack(shown[i : i + 4]) for i in range(0, len(shown), 4)]
        write_png(options.preview, (np.vstack(rows)[::2, ::2] * 255).astype(np.uint8))
    return 0


if __name__ == "__main__":
    sys.exit(main())
