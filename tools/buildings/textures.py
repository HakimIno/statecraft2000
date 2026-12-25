"""Our own tileable building materials, computed from noise and patterns.

Core architectural materials render at 1024 px (`HI`), and secondary/plant/road
materials at 512 px (`LO`), each as two RGBA images in the layout the client uploads:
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

LO_SIDE = 512
HI_SIDE = 1024
SIDE = LO_SIDE
TEXTURE_MEAN = 0.5

# Architectural, roof, masonry, timber and yard materials rendered at 1024 px.
# Keep in sync with `HI_MATERIALS` in `apps/client/src/material_maps.rs`.
HI_MATERIALS = frozenset(
    {
        "plaster",
        "brick",
        "stone",
        "concrete",
        "wood",
        "tiles",
        "slate",
        "seam",
        "corrugated",
        "gravel",
        "paving",
        "rubble",
        "ceramic",
        "cast",
        "grass",
        "painted",
        "panel",
        "felt",
        "granite",
        "travertine",
        "glazed",
        "ribbed",
        "clapboard",
        "shingle",
        "facing",
        "ashlar",
        "slat",
        "metal",
        "slab",
        "yard",
        "seawall",
        "limewash",
        "asphalt",
    }
)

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
    # Residential siding and modern architectural shingles.
    "clapboard": 2.0,
    "shingle": 2.0,
    # Glazed squares and sawn slabs on the walls of houses.
    "facing": 1.6,
    "ashlar": 3.2,
    # Horizontal timber/composite slats, anodized metal trim and louvered AC grilles.
    "slat": 2.0,
    "metal": 2.4,
    "grille": 0.6,
    # Poured broom-finished exterior concrete floor, driveway and courtyard slabs.
    "slab": 3.2,
    # What the sea and its wind have worn: the wall of a quay from 7 m below its top
    # to 1 m above it, painted masonry, steel, rock, planks and roofs of tin.
    "seawall": 8.0,
    "limewash": 4.8,
    "rusted": 2.4,
    "rock": 3.0,
    "driftwood": 2.0,
    "tinroof": 2.4,
    # Paint on the ground that wheels go over.
    "lines": 3.2,
}

Y, X = np.mgrid[0:SIDE, 0:SIDE].astype(np.float64)


def _set_side(side):
    global SIDE, X, Y
    if SIDE != side:
        SIDE = side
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
    return np.clip((out - a) / max(b - a, 1e-9), 0, 1)


def soften(a, radius):
    """Seamless Gaussian blur."""
    f = np.fft.fftfreq(SIDE)
    g = np.exp(-2 * (np.pi * radius) ** 2 * (f[None, :] ** 2 + f[:, None] ** 2))
    return np.fft.ifft2(np.fft.fft2(a) * g).real


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def bond(columns, rows, seed, offset=0.5):
    """Running bond. Gives the distance to the nearest joint in pixels, random
    numbers per block, and normalized coordinates within each block."""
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


def grid_cells(nx, ny, seed, jitter=0.82):
    """Fast vectorized seamless jittered-grid Voronoi in pixel units."""
    rng = np.random.default_rng(seed)
    ox = (0.5 - jitter * 0.5) + jitter * rng.random((ny, nx))
    oy = (0.5 - jitter * 0.5) + jitter * rng.random((ny, nx))
    gx = X * (nx / SIDE)
    gy = Y * (ny / SIDE)
    ix = np.floor(gx).astype(int)
    iy = np.floor(gy).astype(int)
    fx = gx - ix
    fy = gy - iy
    cw, ch = SIDE / nx, SIDE / ny
    near = np.full((SIDE, SIDE), 1e9)
    second = np.full((SIDE, SIDE), 1e9)
    cid = np.zeros((SIDE, SIDE), dtype=np.int32)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            jx = (ix + dx) % nx
            jy = (iy + dy) % ny
            px = (dx + ox[jy, jx] - fx) * cw
            py = (dy + oy[jy, jx] - fy) * ch
            d = np.hypot(px, py)
            closer = d < near
            second = np.where(closer, near, np.minimum(second, d))
            cid = np.where(closer, jy * nx + jx, cid)
            near = np.where(closer, d, near)
    return near, second, cid


def grey(value):
    return np.repeat(np.asarray(value, float)[..., None], 3, axis=2)


def hue(value, warm):
    """Grey shifted toward warm (positive) or cool (negative)."""
    return grey(value) * (1 + warm[..., None] * np.array([1.0, 0.0, -1.0]))


def drips(seed, high=90, long=14):
    """Where rain has run down a wall: narrow, upright and only here and there."""
    return step(0.62, 0.98, spectrum(seed, 3, high, 0.65, (1, long))) * step(0.38, 0.82, spectrum(seed + 1, 1, 5))


def cracks(seed, count, wide=1.3):
    """Hairlines along the edges of large cells, broken up cleanly without loops."""
    px = SIDE / 512.0
    near, second, _ = cells(count, seed)
    # Smooth low-frequency wobble bends the Voronoi ridge without doubling back.
    wander = 3.0 * px * (spectrum(seed + 1, 2, 18, 1.1) - 0.5)
    ridge = np.maximum(second - near + wander, 0.0)
    return (1 - step(0.15 * px, wide * px, ridge)) * step(0.56, 0.78, spectrum(seed + 2, 1, 6))


# Each recipe returns linear colour, height in metres, roughness and tint mask.


def smooth():
    """Matte-satin architectural paint on slim trims and props: avoids plastic glare."""
    brush, patch = spectrum(1, 8, 200, 0.5, (1, 6)), spectrum(3, 1, 12)
    scuff = step(0.90, 0.99, spectrum(4, 10, 160, 0.5))
    v = 0.94 + 0.08 * patch + 0.05 * (brush - 0.5) - 0.10 * scuff
    return grey(v), 0.0006 * brush, 0.56 + 0.14 * patch + 0.16 * scuff, 1.0


def plaster():
    """Hand-trowelled exterior cement render / sand-float stucco at 1024 px:
    tactile mineral sand grit, organic trowel arcs, subtle curing clouds,
    delicate hairline shrinkage crazing and rainwater seepage."""
    sand = spectrum(10, 130, 480, 0.15)
    fine = spectrum(11, 40, 210, 0.35)
    # Organic overlapping trowel sweeps and subtle cement floating ridges.
    sweep_a = spectrum(12, 4, 34, 0.95, (1.0, 2.3))
    sweep_b = spectrum(15, 6, 48, 0.90, (2.2, 1.0))
    sweep = 0.60 * sweep_a + 0.40 * sweep_b
    broad = spectrum(14, 1, 7, 1.05)
    patch = spectrum(17, 2, 16, 1.0)
    run = drips(13, high=110, long=16)
    craze = cracks(16, 9, wide=0.75)
    # Subtle micro-pitting where coarse sand grains popped during floating.
    near, _, idx = grid_cells(48, 48, 18, jitter=0.92)
    pick = np.random.default_rng(19).random(48 * 48)[idx]
    px = SIDE / 512.0
    pit = (1 - step(0.45 * px, 1.35 * px, near)) * (pick > 0.86)
    v = (
        0.92
        + 0.11 * (broad - 0.5)
        + 0.09 * (patch - 0.5)
        + 0.16 * (sweep - 0.5)
        + 0.12 * (fine - 0.5)
        + 0.09 * (sand - 0.5)
    )
    v = v * (1 - 0.13 * run) * (1 - 0.15 * craze) * (1 - 0.16 * pit)
    height = (
        0.0026 * sand
        + 0.0044 * fine
        + 0.0115 * sweep
        + 0.0020 * patch
        - 0.0024 * craze
        - 0.0018 * pit
    )
    warm = 0.045 * (broad - 0.5) + 0.03 * (sweep - 0.5) + 0.035 * run - 0.02 * (patch - 0.5)
    rough = 0.80 + 0.10 * sand + 0.06 * (1 - sweep) + 0.04 * run + 0.05 * craze
    return hue(v, warm), height, rough, 1.0


def brick():
    """Crisp fired architectural brickwork at 1024 px: 8 x 28 courses with
    organic edges, chamfered faces, subtle wire-cut texture, kiln tone range
    and deeply recessed granular mortar."""
    px = SIDE / 512.0
    cols, rows = 8, 28
    w, h = SIDE / cols, SIDE / rows
    row = np.floor(Y / h).astype(int)
    x = (X + (row % 2) * 0.5 * w) % SIDE
    col = np.floor(x / w).astype(int)
    across, down = x - col * w, Y - row * h
    edge_x = np.minimum(across, w - 1 - across)
    edge_y = np.minimum(down, h - 1 - down)
    edge = np.minimum(edge_x, edge_y)
    rng = np.random.default_rng(21)
    tone, warm, burnt, tilt, shift = rng.random((5, rows, cols))[:, row, col]
    # Per-brick micro-surface shifted per brick so grain never crosses joints.
    grain_map = spectrum(22, 60, 440, 0.35)
    wire_map = spectrum(23, 24, 300, 0.55, (0.35, 3.2))
    chip_map = spectrum(24, 6, 70, 0.9)
    sy = (Y + np.floor(shift * SIDE)).astype(int) % SIDE
    sx = (X + np.floor(tilt * SIDE)).astype(int) % SIDE
    grain = grain_map[sy, sx]
    wire = wire_map[sy, sx]
    # Clean architectural mortar edge with slight authentic hand-fired irregularity.
    wobble = 0.65 * px * (chip_map - 0.5) + 0.25 * px * (grain - 0.5)
    mortar_w = 1.75 * px
    face = step(mortar_w - 0.55 * px, mortar_w + 0.85 * px, edge + wobble)
    bevel = step(mortar_w + 0.35 * px, mortar_w + 3.4 * px, edge + wobble * 0.5)
    # Natural fired clay variation with subtle dark clinkers and warm shifts.
    v = 0.74 + 0.44 * tone + 0.14 * (wire - 0.5) + 0.10 * (grain - 0.5)
    v = np.where(burnt > 0.90, v * 0.84, v)
    # Subtle bright edge highlight on chamfer, dark recessed shadow near joint.
    v = v * (0.86 + 0.14 * bevel)
    clay = hue(v, 0.16 * (warm - 0.5) + 0.04 * (wire - 0.5))
    # Granular lime mortar, recessed and untinted so joints stay crisp.
    mortar_grain = spectrum(25, 90, 480, 0.2)
    mortar = np.array([0.56, 0.53, 0.48]) * (0.86 + 0.24 * mortar_grain[..., None])
    colour = np.where(face[..., None] > 0.5, clay * TEXTURE_MEAN, mortar)
    # Real height profile: deeply recessed mortar, beveled brick lip, subtle face camber.
    camber = 0.0018 * (tilt - 0.5) * (across / w - 0.5) + 0.0012 * (down / h - 0.5)
    height = (0.0075 * face + 0.0038 * bevel + camber * face
              + 0.0014 * wire * face + 0.0012 * grain * face
              + 0.0008 * mortar_grain * (1 - face))
    rough = 0.95 - 0.20 * face + 0.08 * (grain - 0.5) * face
    return colour, height, rough, step(0.35, 0.65, face)


def stone():
    """Dressed architectural ashlar stone slabs (80 x 40 cm) at 1024 px:
    crisp beveled chamfers, per-slab crystalline mineral veins and deep joints."""
    px = SIDE / 512.0
    cols, rows = 4, 8
    edge, (tone, warm, slip, tilt), across, down = bond(cols, rows, 31)
    sy = (Y + np.floor(slip * SIDE)).astype(int) % SIDE
    sx = (X + np.floor(tilt * SIDE)).astype(int) % SIDE
    fine = spectrum(32, 80, 480, 0.25)[sy, sx]
    vein = spectrum(33, 3, 42, 1.15, (1.0, 2.8))[sy, sx]
    speck = spectrum(34, 150, 500, 0.15)[sy, sx]
    joint = step(1.2 * px, 2.6 * px, edge)
    chamfer = step(2.0 * px, 6.2 * px, edge)
    v = 0.84 + 0.22 * tone + 0.14 * (vein - 0.5) + 0.08 * (fine - 0.5) + 0.06 * (speck - 0.5)
    v = v * (0.34 + 0.54 * joint + 0.12 * chamfer)
    height = 0.0065 * joint + 0.0032 * chamfer + 0.0012 * fine + 0.0018 * (tilt - 0.5) * across
    rough = 0.60 + 0.14 * fine + 0.24 * (1 - joint)
    return hue(v, 0.065 * (warm - 0.5) + 0.03 * (vein - 0.5)), height, rough, 1.0


def concrete():
    """Architectural fair-faced poured concrete (uchihanashi) at 1024 px:
    crisp formwork panel seams, recessed circular tie-rod cones, subtle
    formwork grain and natural micro-pitting."""
    px = SIDE / 512.0
    cloud = spectrum(41, 1, 10, 1.0)
    fine = spectrum(42, 70, 460, 0.25)
    runs = drips(43, high=85, long=14)
    edge, (tone, warm, _, _), across, down = bond(2, 3, 44, offset=0)
    joint = step(0.8 * px, 2.4 * px, edge)
    chamfer = step(2.0 * px, 5.0 * px, edge)
    # Recessed tie-rod cones (3x2 per panel or 2x2 classic Japanese layout).
    pw, ph = SIDE / 2, SIDE / 3
    px_c, py_c = across * pw, down * ph
    tie = np.ones_like(cloud)
    cone_depth = np.zeros_like(cloud)
    for tx in (0.20, 0.50, 0.80):
        for ty in (0.25, 0.75):
            r = np.hypot(px_c - tx * pw, py_c - ty * ph)
            t = step(2.6 * px, 4.4 * px, r)
            rim = 1 - step(4.4 * px, 6.2 * px, r)
            tie *= t
            cone_depth = np.maximum(cone_depth, (1 - t) * 0.0065 + rim * 0.001)
    # Tiny air pinholes.
    near, _, idx = grid_cells(38, 38, 45, jitter=0.92)
    pick = np.random.default_rng(46).random(38 * 38)[idx]
    pin = (1 - step(0.5 * px, 1.6 * px, near)) * (pick > 0.82)
    v = 0.85 + 0.10 * (cloud - 0.5) + 0.06 * (fine - 0.5) + 0.10 * (tone - 0.5) - 0.09 * runs
    v = v * (0.58 + 0.34 * joint + 0.08 * chamfer) * (0.54 + 0.46 * tie) * (1 - 0.28 * pin)
    height = 0.0045 * joint + 0.0015 * chamfer - cone_depth + 0.0009 * fine - 0.002 * pin
    rough = 0.78 + 0.08 * fine + 0.12 * (1 - joint)
    return hue(v, 0.025 * (warm - 0.5) + 0.02 * (cloud - 0.5)), height, rough, 1.0


def wood():
    """Architectural vertical timber planks (cedar / hinoki / teak) at 1024 px:
    12 tongue-and-groove boards with genuine domain-warped growth rings, fine
    wood pores, subtle knots and crisp V-groove bevels."""
    px = SIDE / 512.0
    boards = 12
    w = SIDE / boards
    board = np.floor(X / w).astype(int)
    across = X - board * w
    u = across / w
    edge = np.minimum(across, w - 1 - across)
    rng = np.random.default_rng(51)
    tone, warm, shift_y, freq_m, center_u, knot_y, has_knot = rng.random((7, boards))[:, board]
    # Smooth long-flowing vertical warp & fine wood fiber noise per board.
    warp_field = spectrum(52, 1, 8, 1.5, (2.2, 0.28))
    fiber_field = spectrum(53, 55, 460, 0.4, (1.0, 22.0))
    sy = (Y + np.floor(shift_y * SIDE)).astype(int) % SIDE
    ix = X.astype(int)
    warp = warp_field[sy, ix]
    fiber = fiber_field[sy, ix]
    # Gentle cathedral growth rings elongated naturally along each plank.
    du = (u - (0.15 + 0.70 * center_u)) * (1.8 + 1.6 * freq_m)
    dy = np.sin(2 * np.pi * (Y / SIDE + shift_y)) * 0.26
    # Subtle localized elliptical knot on ~25% of boards.
    kdy = ((Y / SIDE - knot_y + 0.5) % 1.0 - 0.5) * 7.5
    kdu = (u - (0.28 + 0.44 * center_u)) * 3.8
    kr = np.hypot(kdu, kdy)
    knot_pull = np.where(has_knot > 0.72, np.exp(-kr * kr * 4.0) * 0.7, 0.0)
    knot_dark = np.where(has_knot > 0.72, (1 - step(0.16, 0.48, kr)) * 0.26, 0.0)
    ring_phase = (np.hypot(du * 1.4, dy) + 0.42 * warp + knot_pull) * 7.5
    ring = 0.5 + 0.5 * np.sin(ring_phase)
    ring = ring ** 1.35
    # Crisp V-groove shadow gap and edge bevel between planks.
    gap = step(0.8 * px, 2.2 * px, edge)
    bevel = step(1.6 * px, 5.2 * px, edge)
    v = (0.76 + 0.24 * tone + 0.22 * (ring - 0.5) + 0.14 * (fiber - 0.5)) * (1 - knot_dark)
    v = v * (0.22 + 0.64 * gap + 0.14 * bevel)
    warmth = 0.09 * (warm - 0.5) + 0.06 * (ring - 0.5) + 0.04 * knot_dark
    height = 0.0055 * gap + 0.0028 * bevel + 0.0009 * ring + 0.0007 * fiber
    rough = 0.60 + 0.14 * (1 - ring) + 0.08 * fiber + 0.22 * (1 - gap)
    return hue(v, warmth), height, rough, 1.0


def clapboard():
    """Horizontal overlapping lap siding (timber or fiber-cement) at 1024 px:
    12 staggered courses with stepped 3D overlap shadows, fine horizontal grain
    and crisp butt joints."""
    px = SIDE / 512.0
    rows = 12
    h = SIDE / rows
    row = np.floor(Y / h).astype(int)
    down = (Y - row * h) / h  # 0 at top tucked edge, 1 at thick bottom lip
    rng = np.random.default_rng(341)
    # 2 planks per row horizontally with staggered butt joints.
    butt_shift = rng.random(rows)[row]
    x_shift = (X / SIDE + butt_shift) % 1.0
    plank = np.floor(x_shift * 2.0).astype(int)
    butt_dist = np.minimum(x_shift * 2.0 - plank, 1.0 - (x_shift * 2.0 - plank)) * (SIDE / 2.0)
    tone, warm, slip = rng.random((3, rows, 2))[:, row, plank]
    # Horizontal subtle grain + fine fiber-cement micro-texture.
    grain_map = spectrum(342, 35, 420, 0.5, (14.0, 1.0))
    fine_map = spectrum(343, 90, 480, 0.25)
    sx = (X + np.floor(slip * SIDE)).astype(int) % SIDE
    grain = grain_map[Y.astype(int), sx]
    fine = fine_map[Y.astype(int), sx]
    # Sharp cast-shadow ledge just below each board's bottom overlap (at top of next board).
    lip = step(0.0, 0.08, down)
    under_shadow = 0.36 + 0.64 * step(0.0, 0.14, down)
    butt = step(0.7 * px, 2.0 * px, butt_dist)
    # Board tilts outward toward bottom edge (0 -> 18 mm overlap step).
    ramp = 0.016 * down * lip
    v = (0.84 + 0.14 * tone + 0.10 * (grain - 0.5) + 0.06 * (fine - 0.5)) * under_shadow
    v = v * (0.58 + 0.42 * butt) * (0.94 + 0.10 * down)
    height = ramp + 0.002 * butt + 0.0007 * grain + 0.0005 * fine
    rough = 0.64 + 0.10 * fine + 0.18 * (1 - lip)
    return hue(v, 0.05 * (warm - 0.5)), height, rough, 1.0


def tiles():
    """Realistic overlapping curved clay / kawara / terracotta roof tiles at 1024 px:
    10 x 8 barrel-and-pan S-tiles with smooth curved wave normal relief, rounded
    drip-lip overlap shadows and natural subtle kiln variation (no noisy stripes)."""
    cols, rows = 10, 8
    w, h = SIDE / cols, SIDE / rows
    col = np.floor(X / w).astype(int)
    row = np.floor(Y / h).astype(int)
    u = (X - col * w) / w  # across tile
    v = (Y - row * h) / h  # downslope (0 = top tucked under upper course, 1 = bottom drip edge)
    rng = np.random.default_rng(61)
    tone, warm, age = rng.random((3, rows, cols))[:, row, col]
    clay_grain = spectrum(62, 50, 440, 0.4)
    weather = spectrum(63, 2, 16, 1.0)
    # Smooth S-tile cross-section: raised semi-cylindrical barrel + shallow concave pan.
    barrel_u = np.clip(u / 0.44, 0.0, 1.0)
    pan_u = np.clip((u - 0.44) / 0.56, 0.0, 1.0)
    barrel = np.where(u < 0.44, np.sin(np.pi * barrel_u) ** 0.82, 0.0)
    pan = np.where(u >= 0.44, -0.34 * np.sin(np.pi * pan_u), 0.0)
    profile = barrel + pan
    # Crisp bottom course lap step + subtle curved barrel drip lip.
    lap = step(0.0, 0.09, v)
    lip = step(0.86, 0.98, v)
    under_lap = 0.28 + 0.72 * step(0.0, 0.16, v)
    trough_shade = 0.74 + 0.26 * step(-0.30, 0.45, profile)
    val = (0.86 + 0.18 * (tone - 0.5) + 0.09 * (weather - 0.5) + 0.07 * (clay_grain - 0.5))
    val = val * under_lap * trough_shade * (1.0 + 0.07 * lip * (0.4 + 0.6 * barrel))
    val = np.where((age > 0.88) & (pan < -0.10), val * 0.82, val)
    height = (0.048 * barrel + 0.014 * pan + 0.024 * v * lap + 0.005 * lip + 0.0012 * clay_grain)
    # Fired ceramic/kawara sheen on exposed crowns, matte in shadowed valleys.
    rough = 0.52 + 0.22 * (1 - np.clip(barrel, 0, 1)) + 0.10 * clay_grain + 0.12 * (1 - lap)
    warmth = 0.10 * (warm - 0.5) + 0.04 * (weather - 0.5)
    return hue(val, warmth), height, rough, 1.0


def shingle():
    """Modern architectural flat roof shingles / Japanese slate-fiber tiles
    (ColoBest) at 1024 px: staggered tabs with sharp horizontal shadow lines,
    keyway slots, mineral granule texture and subtle tonal depth."""
    px = SIDE / 512.0
    cols, rows = 8, 12
    edge, (tone, warm, dark, tilt), across, down = bond(cols, rows, 351, offset=0.5)
    granule = spectrum(352, 90, 490, 0.2)
    streak = drips(353, high=80, long=12)
    # Crisp shadow along top of course (under overhanging course above) & vertical keyways.
    lap = step(0.0, 0.10, down)
    shadow = 0.34 + 0.66 * step(0.0, 0.18, down)
    side_px = np.minimum(across, 1.0 - across) * (SIDE / cols)
    keyway = step(1.0 * px, 2.5 * px, side_px)
    bevel = step(2.0 * px, 5.0 * px, side_px)
    val = (0.84 + 0.24 * (tone - 0.5) + 0.10 * (granule - 0.5) - 0.09 * streak)
    val = np.where(dark > 0.86, val * 0.86, val)
    val = val * shadow * (0.48 + 0.44 * keyway + 0.08 * bevel) * (0.94 + 0.08 * down)
    height = 0.011 * down * lap + 0.004 * keyway + 0.0015 * bevel + 0.0014 * granule + 0.0015 * (tilt - 0.5) * across
    rough = 0.68 + 0.14 * granule + 0.14 * (1 - lap)
    return hue(val, 0.07 * (warm - 0.5)), height, rough, 1.0


def slate():
    """Natural cleft roof slate at 1024 px: layered horizontal rock cleavage,
    slightly hand-dressed edges, crisp overlap shadows and subtle mineral glint."""
    px = SIDE / 512.0
    cols, rows = 8, 10
    edge, (tone, warm, dark, tilt), across, down = bond(cols, rows, 71)
    cleft = spectrum(72, 24, 340, 0.65, (0.6, 2.4))
    fine = spectrum(73, 100, 480, 0.25)
    wobble = 0.025 * (cleft - 0.5)
    lap = step(0.0, 0.09, down + wobble)
    side = step(0.8 * px, 2.4 * px, np.minimum(across, 1 - across) * (SIDE / cols))
    value = (0.80 + 0.30 * (tone - 0.5) + 0.16 * (cleft - 0.5) + 0.07 * (fine - 0.5))
    value = value * (0.36 + 0.64 * lap) * (0.56 + 0.44 * side)
    value = np.where(dark > 0.86, value * 0.82, value)
    height = 0.012 * down * lap + 0.004 * side + 0.003 * (tilt - 0.5) * across + 0.0018 * cleft + 0.0007 * fine
    rough = 0.52 + 0.18 * cleft + 0.08 * fine
    return hue(value, 0.06 * (warm - 0.5)), height, rough, 1.0


def seam():
    """Architectural standing-seam zinc/galvalume roofing at 1024 px: crisp
    folded double-lock ribs, subtle brushed metal grain and faint cross-laps."""
    px = SIDE / 512.0
    w = SIDE / 4
    sheet = np.floor(X / w).astype(int)
    u = X / w - sheet
    pan = np.floor((X + w / 2) / w).astype(int) % 4
    dist = np.abs(u - 0.5)
    rib_core = 1 - step(0.012, 0.024, dist)
    rib_flank = (1 - step(0.024, 0.048, dist)) * (1 - rib_core)
    lap = np.abs((Y - np.array([0.12, 0.62, 0.37, 0.87])[pan] * SIDE + SIDE / 2) % SIDE - SIDE / 2)
    cross = (1 - step(0.8 * px, 2.4 * px, lap)) * (1 - rib_core)
    bulge = spectrum(81, 1, 8, 1.1)
    brushed = spectrum(83, 40, 420, 0.4, (1.0, 12.0))
    runs = drips(82, high=90, long=16)
    tone = np.random.default_rng(84).random(4)[pan]
    shade = 1 - 0.34 * rib_flank
    v = (0.88 + 0.10 * (tone - 0.5) + 0.08 * (bulge - 0.5) + 0.05 * (brushed - 0.5) - 0.09 * runs)
    v = v * shade * (1 - 0.35 * cross) + 0.10 * rib_core
    height = 0.028 * rib_core + 0.008 * rib_flank + 0.005 * bulge - 0.0025 * cross + 0.0003 * brushed
    rough = 0.30 + 0.10 * brushed + 0.18 * runs
    return grey(v), height, rough, 1.0


def corrugated():
    """Industrial corrugated galvanized/coated steel sheeting at 1024 px: crisp
    sinusoidal ribs, overlapped sheet seams, spangle grain and weather streaks."""
    px = SIDE / 512.0
    wave = 0.5 + 0.5 * np.cos(2 * np.pi * X * 16 / SIDE)
    runs = drips(91, high=110, long=16)
    broad = spectrum(92, 1, 8, 1.0)
    fine = spectrum(93, 70, 460, 0.3)
    sheet = step(0.0, 2.8 * px, Y % (SIDE / 2))
    under_lap = 0.68 + 0.32 * step(0.0, 5.5 * px, Y % (SIDE / 2))
    v = (0.78 + 0.24 * wave + 0.08 * (broad - 0.5) + 0.05 * (fine - 0.5) - 0.14 * runs) * under_lap
    height = 0.020 * wave + 0.004 * sheet + 0.0005 * fine
    rough = 0.38 + 0.12 * broad + 0.24 * runs + 0.08 * (1 - wave)
    return hue(v, 0.03 * (broad - 0.5) + 0.06 * runs), height, rough, 1.0


def gravel():
    """Crisp faceted crushed stone gravel at 1024 px for Zen gardens, yards and
    flat roofs, with subtle moisture & mineral patches."""
    px = SIDE / 512.0
    nx = 128 if SIDE >= 1024 else 84
    near, second, index = grid_cells(nx, nx, 101, jitter=0.88)
    rng = np.random.default_rng(102)
    tone = rng.random(nx * nx)[index]
    warm = rng.random(nx * nx)[index]
    patch, broad = spectrum(103, 2, 14), spectrum(104, 1, 5)
    fine = spectrum(105, 120, 480, 0.2)
    damp = step(0.58, 0.94, spectrum(106, 2, 18, 1.1))
    dome = step(0.0, 2.4 * px, second - near)
    v = (0.74 + 0.38 * tone + 0.07 * (fine - 0.5)) * (0.64 + 0.36 * dome) * (0.80 + 0.22 * patch + 0.12 * broad) * (1 - 0.12 * damp)
    height = 0.0060 * dome + 0.0007 * fine
    return hue(v, 0.065 * (warm - 0.5)), height, 0.90 + 0.06 * (1 - dome) - 0.08 * damp, 1.0


def paving():
    """Weathered garden, forecourt & walkway stone pavers (40 x 30 cm) at 1024 px:
    chamfered edges with subtle wear, natural honed speckle, dusty sand-filled
    joints, faint cracks and spatially varied roughness."""
    px = SIDE / 512.0
    edge, (tone, warm, slip, tilt), _, _ = bond(6, 8, 111, offset=0.5)
    sy = (Y + np.floor(slip * SIDE)).astype(int) % SIDE
    grain = spectrum(112, 70, 480, 0.25)[sy, X.astype(int)]
    patch = spectrum(113, 1, 9)
    wear = spectrum(114, 2, 18, 1.0)
    wobble = 0.55 * px * (spectrum(115, 16, 140, 0.6) - 0.5)
    craze = cracks(116, 10, wide=0.85)
    joint = step(1.0 * px, 2.5 * px, edge + wobble)
    bevel = step(2.0 * px, 5.2 * px, edge + wobble * 0.6)
    grime = (1 - step(2.5 * px, 10.0 * px, edge)) * (0.35 + 0.65 * wear)
    v = 0.80 + 0.24 * (tone - 0.5) + 0.12 * (grain - 0.5) + 0.16 * (patch - 0.5) + 0.08 * (wear - 0.5)
    v = v * (0.34 + 0.54 * joint + 0.12 * bevel) * (1 - 0.12 * grime) * (1 - 0.22 * craze)
    height = 0.0062 * joint + 0.0026 * bevel + 0.0012 * grain + 0.0014 * (tilt - 0.5) - 0.0028 * craze
    rough = 0.72 + 0.12 * grain + 0.18 * (1 - joint) - 0.10 * wear + 0.06 * grime
    return hue(v, 0.065 * (warm - 0.5) + 0.03 * grime), height, rough, 1.0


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
    """Natural fitted split fieldstone wall masonry at 1024 px: irregular domed
    stones with fractured rock faces, deep recessed mortar and subtle moss."""
    px = SIDE / 512.0
    nx, ny = 12, 16
    near, second, index = grid_cells(nx, ny, 141, jitter=0.86)
    rng = np.random.default_rng(142)
    tone, warm, tilt = rng.random((3, nx * ny))[:, index]
    rock = spectrum(143, 24, 380, 0.55)
    fine = spectrum(144, 100, 480, 0.25)
    gap = second - near + 4.5 * px * (rock - 0.5)
    face = step(2.4 * px, 6.2 * px, gap)
    dome = step(2.4 * px, 17.0 * px, gap)
    v = (0.74 + 0.38 * tone + 0.18 * (rock - 0.5) + 0.08 * (fine - 0.5)) * (0.82 + 0.18 * dome)
    mortar = np.array([0.38, 0.36, 0.32]) * (0.82 + 0.28 * fine[..., None])
    colour = np.where(face[..., None] > 0.4, hue(v, 0.14 * (warm - 0.5)) * TEXTURE_MEAN, mortar)
    height = 0.028 * dome + 0.004 * rock * face + 0.0012 * fine
    rough = 0.88 - 0.10 * dome + 0.08 * fine
    return colour, height, rough, step(0.25, 0.65, face)


def ceramic():
    """Crisp East-Asian exterior architectural facade tiles (10 x 5 cm running
    bond) at 1024 px: pillowed glazed faces catching sky highlights, clean
    recessed grout and subtle batching."""
    px = SIDE / 512.0
    edge, (tone, warm, odd, _), across, down = bond(16, 32, 151, offset=0.5)
    sheet = np.random.default_rng(153).random((4, 4))[(Y // (SIDE / 4)).astype(int), (X // (SIDE / 4)).astype(int)]
    joint = step(0.8 * px, 2.2 * px, edge)
    pillow = step(1.6 * px, 5.2 * px, edge)
    grain = spectrum(152, 40, 380, 0.4)
    v = (0.86 + 0.12 * (tone - 0.5) + 0.16 * (sheet - 0.5) + 0.04 * (grain - 0.5))
    v = v * (0.50 + 0.42 * joint + 0.08 * pillow) * (1.02 - 0.05 * down)
    v = np.where(odd > 0.96, v * 0.88, v)
    grout = np.array([0.48, 0.47, 0.45]) * (0.92 + 0.14 * grain[..., None])
    colour = np.where(joint[..., None] > 0.45, hue(v, 0.045 * (warm - 0.5)) * TEXTURE_MEAN, grout)
    height = 0.0045 * joint + 0.0022 * pillow + 0.0004 * grain
    rough = 0.24 + 0.08 * grain + 0.60 * (1 - joint)
    return colour, height, rough, step(0.35, 0.65, joint)


def facing():
    """Glazed squares of 20 cm in straight rows, as they were laid by hand: each
    leans a little, so each mirrors another piece of the sky. Grey cement in the
    joints."""
    px = SIDE / 512.0
    edge, (tone, warm, lean, tilt), across, down = bond(8, 8, 351, offset=0)
    glaze, grain = spectrum(352, 4, 40, 1.0), spectrum(353, 90, 480, 0.2)
    face = step(0.9 * px, 1.9 * px, edge)
    round_ = step(1.6 * px, 4.6 * px, edge)
    v = 0.92 + 0.08 * (tone - 0.5) + 0.05 * (glaze - 0.5)
    cement = np.array([0.33, 0.32, 0.30]) * (0.80 + 0.40 * grain[..., None])
    colour = np.where(face[..., None] > 0.5, hue(v, 0.03 * (warm - 0.5)) * TEXTURE_MEAN, cement)
    height = (0.0030 * face + 0.0012 * round_ + 0.0002 * glaze
              + face * (0.0026 * (lean - 0.5) * (across - 0.5) + 0.0026 * (tilt - 0.5) * (down - 0.5)))
    return colour, height, 0.20 + 0.06 * glaze + 0.66 * (1 - face), step(0.35, 0.65, face)


def ashlar():
    """Sawn slabs of pale granite, 80 by 40 cm, with joints of 6 mm. Half the size it
    is a wall of cement blocks. Fine crystals, and a faint cloud in every slab."""
    px = SIDE / 512.0
    edge, (tone, warm, slip, tilt), across, down = bond(4, 8, 361)
    sy = (Y + np.floor(slip * SIDE)).astype(int) % SIDE
    sx = (X + np.floor(tilt * SIDE)).astype(int) % SIDE
    fine = spectrum(362, 90, 500, 0.1)[sy, sx]
    cloud = spectrum(363, 3, 26, 1.1, (1.0, 1.6))[sy, sx]
    pit = step(0.80, 0.95, spectrum(364, 60, 380, 0.3)[sy, sx])
    joint = step(0.35 * px, 1.05 * px, edge)
    lip = step(0.9 * px, 2.4 * px, edge)
    v = 0.92 + 0.07 * (tone - 0.5) + 0.10 * (cloud - 0.5) + 0.12 * (fine - 0.5) - 0.10 * pit
    v = v * (0.52 + 0.42 * joint + 0.06 * lip)
    height = 0.0040 * joint + 0.0010 * lip + 0.0009 * fine - 0.0010 * pit + 0.0012 * (tilt - 0.5) * across * joint
    return hue(v, 0.02 * (warm - 0.5) + 0.015 * (cloud - 0.5)), height, 0.66 + 0.12 * fine + 0.18 * (1 - joint), 1.0


def granite():
    """Architectural honed/flamed granite slabs (1.6 by 0.8 m) at 1024 px:
    vectorized mineral crystal speckle, beveled joints and per-slab variation."""
    px = SIDE / 512.0
    edge, (tone, warm, slip, tilt), across, _ = bond(2, 4, 241)
    sy = (Y + np.floor(slip * SIDE)).astype(int) % SIDE
    sx = (X + np.floor(tilt * SIDE)).astype(int) % SIDE
    nx = 160 if SIDE >= 1024 else 110
    _, _, index = grid_cells(nx, nx, 242, jitter=0.90)
    kind, light = np.random.default_rng(243).random((2, nx * nx))[:, index]
    kind = kind[sy, sx]
    light = light[sy, sx]
    cloud = spectrum(244, 1, 12)[sy, sx]
    vein = spectrum(245, 2, 34, 1.1, (1, 2.2))[sy, sx]
    fine = spectrum(246, 120, 490, 0.2)[sy, sx]
    joint = step(0.9 * px, 2.2 * px, edge)
    bevel = step(1.8 * px, 5.0 * px, edge)
    crystal = np.where(kind < 0.20, 0.66 + 0.18 * light, np.where(kind < 0.76, 0.95 + 0.12 * light, 1.12 + 0.12 * light))
    v = crystal * (0.80 + 0.24 * tone + 0.12 * (cloud - 0.5) + 0.12 * (vein - 0.5) + 0.06 * (fine - 0.5))
    v = v * (0.34 + 0.56 * joint + 0.10 * bevel)
    height = 0.0065 * joint + 0.0024 * bevel + 0.0014 * (tilt - 0.5) * across + 0.0006 * fine
    rough = 0.34 + 0.16 * (1 - joint) + 0.10 * (kind < 0.20) + 0.06 * fine
    return hue(v, 0.08 * (warm - 0.5) + 0.04 * (kind - 0.5)), height, rough, 1.0


def travertine():
    """Honed travertine slabs (1.07 by 0.53 m) at 1024 px: bedded sedimentary
    veins, open mineral pores, chamfered joints and crisp surface grain."""
    px = SIDE / 512.0
    edge, (tone, warm, slip, tilt), across, _ = bond(3, 6, 251)
    rows = (Y + np.floor(slip * SIDE)).astype(int) % SIDE
    cols = (X + np.floor(tilt * SIDE)).astype(int) % SIDE
    lines = spectrum(252, 8, 220, 0.7, (5.5, 1))[rows, cols]
    broad = spectrum(253, 2, 24, 0.9, (4.0, 1))[rows, cols]
    pores = spectrum(254, 45, 420, 0.3, (3.4, 1))[rows, cols]
    fine = spectrum(255, 120, 480, 0.2)[rows, cols]
    pit = step(0.79, 0.93, pores) * step(0.42, 0.75, broad)
    joint = step(0.8 * px, 2.0 * px, edge)
    bevel = step(1.6 * px, 4.4 * px, edge)
    v = (0.86 + 0.18 * tone + 0.20 * (lines - 0.5) + 0.18 * (broad - 0.5) + 0.05 * (fine - 0.5))
    v = v * (1 - 0.36 * pit) * (0.40 + 0.50 * joint + 0.10 * bevel)
    height = 0.0065 * joint + 0.0020 * bevel - 0.0032 * pit + 0.0014 * (tilt - 0.5) * across + 0.0005 * fine
    return hue(v, 0.055 * (warm - 0.5) + 0.09 * (broad - 0.5)), height, 0.56 + 0.12 * lines + 0.24 * pit, 1.0


def glazed():
    """Glazed terracotta upright half-round bars (10 by 40 cm) at 1024 px:
    rich glaze pooling, kiln speckle and sharp horizontal joints."""
    px = SIDE / 512.0
    columns = 16
    edge, (tone, warm, odd, _), across, down = bond(columns, 4, 261, offset=0)
    crown = np.sin(np.pi * np.clip(across, 0, 1))
    pool = spectrum(262, 4, 64, 0.8, (1, 3))
    fine = spectrum(264, 90, 460, 0.25)
    craze = cracks(263, 240, 0.9)
    joint = step(0.4 * px, 1.9 * px, np.minimum(down, 1 - down) * SIDE / 4)
    v = (0.64 + 0.40 * crown**1.6 + 0.22 * tone + 0.16 * (pool - 0.5) + 0.04 * (fine - 0.5))
    v = v * (0.38 + 0.62 * joint) * (1 - 0.06 * craze)
    v = np.where(odd > 0.94, v * 0.82, v)
    return hue(v, 0.09 * (warm - 0.5) + 0.04 * (crown - 0.5)), 0.026 * crown + 0.004 * joint + 0.0004 * fine, 0.20 + 0.10 * pool + 0.34 * (1 - joint), 1.0


def ribbed():
    """Architectural standing-rib metal cladding (30 cm folds) at 1024 px:
    crisp trapezoidal profile, brushed anodizing and weathered fold crevices."""
    px = SIDE / 512.0
    folds = 8
    w = SIDE / folds
    u = (X % w) / w
    rib = step(0.0, 0.09, u) * (1 - step(0.46, 0.55, u))
    fold = np.floor(X / w).astype(int)
    tone = np.random.default_rng(271).random(folds)[fold]
    cloud = spectrum(272, 1, 12, 0.9, (1, 3))
    brushed = spectrum(273, 40, 440, 0.38, (1, 12))
    seam_ = 1 - step(0.9 * px, 2.4 * px, np.minimum(Y, SIDE - 1 - Y))
    run = drips(274, 100, 18)
    v = (0.72 + 0.28 * rib + 0.10 * tone + 0.12 * (cloud - 0.5) + 0.06 * (brushed - 0.5)) * (1 - 0.48 * seam_) * (1 - 0.12 * run)
    return hue(v, 0.035 * (cloud - 0.5)), 0.030 * rib - 0.0045 * seam_ + 0.0004 * brushed, 0.30 + 0.12 * cloud + 0.22 * run, 1.0


def slat():
    """Horizontal architectural timber / composite cladding slats at 1024 px:
    16 narrow boards with deep shadow reveals, staggered butt joints and grain."""
    px = SIDE / 512.0
    rows = 16
    h = SIDE / rows
    row = np.floor(Y / h).astype(int)
    down = (Y - row * h) / h
    rng = np.random.default_rng(371)
    butt_shift = rng.random(rows)[row]
    x_shift = (X / SIDE + butt_shift) % 1.0
    plank = np.floor(x_shift * 2.0).astype(int)
    butt_px = np.minimum(x_shift * 2.0 - plank, 1.0 - (x_shift * 2.0 - plank)) * (SIDE / 2.0)
    tone, warm, slip = rng.random((3, rows, 2))[:, row, plank]
    grain_map = spectrum(372, 40, 440, 0.45, (16.0, 1.0))
    fine_map = spectrum(373, 110, 480, 0.25)
    sx = (X + np.floor(slip * SIDE)).astype(int) % SIDE
    iy = Y.astype(int)
    grain = grain_map[iy, sx]
    fine = fine_map[iy, sx]
    gap = step(0.10, 0.22, down) * (1 - step(0.92, 0.99, down))
    bevel = step(0.18, 0.34, down) * (1 - step(0.84, 0.95, down))
    butt = step(0.8 * px, 2.2 * px, butt_px)
    v = (0.78 + 0.26 * tone + 0.14 * (grain - 0.5) + 0.05 * (fine - 0.5)) * (0.24 + 0.64 * gap + 0.12 * bevel) * (0.62 + 0.38 * butt)
    height = 0.011 * gap + 0.0028 * bevel + 0.0012 * grain * gap + 0.0015 * butt
    rough = 0.64 + 0.14 * (1 - grain) + 0.20 * (1 - gap)
    return hue(v, 0.08 * (warm - 0.5)), height, rough, 1.0


def metal():
    """Anodized / brushed architectural metal panels, mullions and copings at
    1024 px: crisp folded cassette joints, subtle hairline grain and matte sheen."""
    px = SIDE / 512.0
    edge, (tone, warm, _, _), _, _ = bond(2, 4, 381, offset=0)
    joint = step(0.9 * px, 2.2 * px, edge)
    bevel = step(1.8 * px, 4.4 * px, edge)
    brush = spectrum(382, 45, 460, 0.35, (1.0, 14.0))
    cloud = spectrum(383, 1, 8, 1.0)
    run = drips(384, high=95, long=16)
    v = (0.88 + 0.10 * (tone - 0.5) + 0.06 * (cloud - 0.5) + 0.05 * (brush - 0.5) - 0.06 * run) * (0.56 + 0.36 * joint + 0.08 * bevel)
    height = 0.0045 * joint + 0.0012 * bevel + 0.0004 * brush
    rough = 0.30 + 0.10 * cloud + 0.06 * brush + 0.14 * run + 0.26 * (1 - joint)
    return hue(v, 0.025 * (warm - 0.5)), height, rough, 1.0


def cast():
    """Precast architectural concrete (columns, sills, trims, copings) at 1024 px."""
    px = SIDE / 512.0
    cloud = spectrum(161, 1, 10, 1.0)
    fine = spectrum(162, 80, 460, 0.25)
    near, _, idx = grid_cells(28, 28, 163, jitter=0.92)
    hole = np.random.default_rng(164).random(28 * 28)[idx]
    pores = (1 - step(0.5 * px, 1.6 * px, near / (0.6 + 1.8 * hole**3))) * (hole > 0.65)
    h = SIDE / 5
    pour = Y / h + 0.025 * (spectrum(165, 1, 12, 1.0, (1, 4)) - 0.5)
    line = 1 - step(0.004, 0.018, np.abs(pour - np.round(pour)))
    layer = np.random.default_rng(166).random(5)[np.floor(pour).astype(int) % 5]
    run = drips(167, high=90, long=16)
    v = 0.87 + 0.10 * (cloud - 0.5) + 0.08 * (fine - 0.5) + 0.05 * (layer - 0.5)
    v = v * (1 - 0.30 * pores) * (1 - 0.12 * line) * (1 - 0.10 * run)
    height = 0.0010 * fine - 0.0025 * pores - 0.0018 * line
    return hue(v, 0.025 * (cloud - 0.5)), height, 0.80 + 0.06 * fine, 1.0


def painted():
    """Weathered exterior painted render / stucco panels at 1024 px: subtle
    expansion-joint kerf grooves, tactile acrylic-stucco stipple, repaint
    patch clouds, faint crazing and natural vertical rain streaks."""
    px = SIDE / 512.0
    fine = spectrum(201, 95, 480, 0.2)
    roller = spectrum(202, 12, 110, 0.72)
    broad = spectrum(203, 1, 7, 1.0)
    edge, (tone, warm, _, _), _, down = bond(1, 2, 204, offset=0)
    groove = 1 - step(1.2 * px, 3.0 * px, edge)
    lip = (1 - step(2.8 * px, 5.8 * px, edge)) * (1 - groove)
    run = drips(205, 110, 18) * (1 - 0.72 * step(0.0, 0.78, down)) + 0.30 * drips(208, high=90, long=16)
    craze = cracks(209, 8, wide=0.7)
    v = 0.90 + 0.10 * (broad - 0.5) + 0.09 * (roller - 0.5) + 0.08 * (fine - 0.5) + 0.11 * (tone - 0.5)
    v = v * (1 - 0.44 * groove) * (1 + 0.04 * lip) * (1 - 0.22 * run) * (1 - 0.12 * craze)
    height = 0.0022 * fine + 0.0032 * roller - 0.008 * groove + 0.0010 * lip - 0.0018 * craze
    rough = 0.66 + 0.12 * fine + 0.08 * run + 0.06 * (1 - broad)
    return hue(v, 0.035 * (warm - 0.5) + 0.035 * run), height, rough, 1.0


def panel():
    """Metal rainscreen cladding cassettes (1.5 x 0.75 m) at 1024 px: crisp
    shadowed open joints, beveled cassette edges and fine satin brushed grain."""
    px = SIDE / 512.0
    edge, (tone, warm, lean, tilt), across, down = bond(2, 4, 221, offset=0)
    joint = 1 - step(1.4 * px, 3.0 * px, edge)
    lip = (1 - step(3.0 * px, 6.2 * px, edge)) * (1 - joint)
    bulge = spectrum(222, 2, 10, 1.0)
    brushed = spectrum(223, 40, 440, 0.35, (1, 10))
    px_c, py_c = np.minimum(across, 1 - across) * SIDE / 2, np.minimum(down, 1 - down) * SIDE / 4
    fixing = 1 - step(1.0 * px, 2.2 * px, np.hypot(px_c - 11 * px, py_c - 11 * px))
    run = drips(224, 90, 18)
    v = (0.85 + 0.20 * (tone - 0.5) + 0.05 * (bulge - 0.5) + 0.04 * (brushed - 0.5)) * (1 - 0.08 * run)
    v = v * (1 - 0.72 * joint) * (1 + 0.08 * lip) * (1 - 0.32 * fixing)
    height = (0.012 * (1 - joint) + 0.010 * (lean - 0.5) * across + 0.008 * (tilt - 0.5) * down
              + 0.004 * bulge - 0.001 * fixing)
    return hue(v, 0.03 * (warm - 0.5)), height, 0.28 + 0.10 * tone + 0.42 * joint, 1.0


def felt():
    """Flat roof waterproof membrane at 1024 px: crisp heat-welded 1 m roll
    laps, fine mineral granule finish, tar patches and subtle moisture pooling."""
    px = SIDE / 512.0
    w = SIDE / 4
    roll = np.floor(X / w).astype(int)
    across = X - roll * w
    tones, ends = np.random.default_rng(231).random((2, 4))
    end = np.abs((Y - ends[roll] * SIDE + SIDE / 2) % SIDE - SIDE / 2)
    wave = 1.4 * px * (spectrum(232, 2, 26, 1.0) - 0.5)
    lap = np.minimum(np.minimum(across, w - across) + wave, end + wave)
    seal = 1 - step(1.0 * px, 3.6 * px, lap)
    grit = spectrum(233, 110, 490, 0.15)
    broad = spectrum(234, 1, 6)
    pool = step(0.50, 0.94, spectrum(235, 2, 24, 1.1))
    patch = np.zeros((SIDE, SIDE))
    for x, y, a, b in ((60, 90, 46, 30), (300, 210, 34, 52), (420, 420, 56, 28)):
        near = np.maximum(np.abs(X - x * px) - a * px, np.abs(Y - y * px) - b * px) + wave
        patch = np.maximum(patch, 1 - step(-1.0 * px, 1.0 * px, near))
    v = 0.82 + 0.14 * (tones[roll] - 0.5) + 0.13 * (grit - 0.5) + 0.12 * (broad - 0.5)
    v = v * (1 - 0.40 * seal) * (1 - 0.18 * patch) * (1 - 0.16 * pool)
    height = 0.0020 * grit + 0.0048 * seal + 0.0036 * patch
    return hue(v, 0.045 * (broad - 0.5)), height, 0.88 - 0.24 * seal - 0.14 * pool, 1.0


def blades(seed, count, long, base):
    """Short strokes laid over each other, from dark to light."""
    rng = np.random.default_rng(seed)
    value, height = np.full((SIDE, SIDE), base), np.zeros((SIDE, SIDE))
    warm = np.zeros((SIDE, SIDE))
    lean = rng.normal(np.pi / 2, 0.9, count)
    # Vectorized in batches so 70,000 crisp grass blades at 1024 px finish in <0.3 s.
    x0 = rng.random(count) * SIDE
    y0 = rng.random(count) * SIDE
    reach = long * (0.6 + 0.8 * rng.random(count))
    bend_rate = 0.03 * rng.normal(size=count)
    tone_base = (0.45 + 0.75 * (np.arange(count) / count)) * (0.8 + 0.4 * rng.random(count))
    warm_base = 0.48 * (rng.random(count) - 0.42)
    level = np.arange(count) / count
    steps = int(np.ceil(long * 1.4 / 0.7))
    for s in range(steps):
        t = s * 0.7
        active = t < reach
        if not np.any(active):
            break
        b = lean[active] + bend_rate[active] * t
        px = (x0[active] + np.cos(b) * t).astype(int) % SIDE
        py = (y0[active] - np.sin(b) * t).astype(int) % SIDE
        frac = t / reach[active]
        value[py, px] = tone_base[active] * (0.72 + 0.4 * frac)
        warm[py, px] = warm_base[active]
        height[py, px] = 0.02 * level[active] + 0.01 * frac
    return value, height, warm


def grass():
    px = SIDE / 512.0
    value, height, warm = blades(171, int(34000 * px * px * 0.85), 11 * px, 0.34)
    tuft, fine = spectrum(175, 18, 95, 0.7), spectrum(176, 65, 220, 0.45)
    patch, broad = spectrum(172, 2, 14), spectrum(173, 1, 5)
    clover = step(0.70, 0.90, spectrum(174, 8, 36, 0.65))
    soil_peek = step(0.76, 0.94, 1 - tuft) * (1 - 0.55 * patch)
    value = value * (0.72 + 0.34 * patch + 0.14 * broad + 0.18 * (fine - 0.5))
    value = value * (1 - 0.20 * clover) * (1 - 0.32 * soil_peek)
    dry = np.dstack(
        [
            1 + 0.30 * warm + 0.16 * (patch - 0.5) + 0.22 * soil_peek,
            1 - 0.04 * soil_peek,
            1 - 0.28 * warm - 0.20 * (patch - 0.5) - 0.16 * soil_peek,
        ]
    )
    h = height * 1.65 + 0.014 * tuft + 0.005 * fine - 0.012 * soil_peek
    return grey(value) * dry, h, 0.93 - 0.08 * patch + 0.05 * soil_peek, 1.0


def grille():
    """Louvered HVAC / AC condenser grille: 24 angled slats per 0.6 m with vertical ribs."""
    u = (X / SIDE * 2) % 1
    v = (Y / SIDE * 24) % 1
    # Deep dark recessed airflow gap between tilted metal louver fins.
    fin = step(0.16, 0.26, v) * (1 - step(0.76, 0.88, v))
    top_catch = step(0.18, 0.28, v) * (1 - step(0.42, 0.56, v))
    rib = (1 - step(0.05, 0.09, np.minimum(u, 1 - u))) * 0.92
    frame = np.maximum(fin, rib)
    fine = spectrum(341, 45, 200, 0.35)
    dust = spectrum(342, 4, 28, 0.9)
    louver_v = 0.24 + 0.64 * fin + 0.22 * top_catch + 0.14 * rib * (1 - fin)
    louver_v = louver_v * (0.90 + 0.16 * (dust - 0.5)) + 0.04 * (fine - 0.5) * frame
    colour = hue(np.clip(louver_v, 0.10, 1.05), 0.03 * (dust - 0.5))
    height = 0.014 * (fin * (1.0 - 0.45 * v) + 0.95 * rib * (1 - fin)) + 0.0005 * fine
    rough = 0.36 + 0.22 * (1 - frame) + 0.14 * dust
    return colour, height, rough, 1.0


def asphalt():
    """Rolled tar: chips of stone of a centimetre or two in a dark binder. Wheels have
    bared most of them, the binder still fills the rest, and a few cracks were sealed."""
    px = SIDE / 512.0
    near, second, index = grid_cells(230, 230, 181, jitter=0.95)
    tone = np.random.default_rng(182).random(230 * 230)[index]
    stone_ = step(0.25 * px, 1.0 * px, second - near)
    patch, broad = spectrum(183, 2, 16, 0.8), spectrum(184, 1, 4)
    fine = spectrum(188, 60, 480, 0.1)
    # Where the binder still covers the chips it is darker and smoother.
    fat = step(0.55, 0.85, spectrum(189, 3, 40, 0.8))
    crack = fissures(185, 7, 0.9)[0] * step(0.62, 0.74, spectrum(187, 1, 6))
    sealed = fissures(191, 3, 5.5)[0] * step(0.55, 0.66, spectrum(192, 1, 5))
    chip = 0.76 + 0.36 * tone ** 1.4
    v = (0.60 + (chip - 0.60) * stone_ * (1 - 0.45 * fat)) * (0.90 + 0.12 * patch + 0.10 * broad + 0.10 * (fine - 0.5))
    v = v * (1 - 0.34 * crack) * (1 - 0.42 * sealed)
    colour = hue(v, 0.045 * (tone - 0.45) * stone_)
    height = 0.0016 * stone_ * (0.5 + tone) + 0.0006 * fine - 0.0040 * crack + 0.0010 * sealed
    return colour, height, 0.93 - 0.08 * fat - 0.30 * sealed - 0.05 * patch, 1.0


def lines():
    """Paint on the ground that wheels go over: chips of the tar have come through, most
    where the coat was thin. The paint takes the colour."""
    px = SIDE / 512.0
    near, second, index = grid_cells(120, 120, 401, jitter=0.95)
    tone = np.random.default_rng(402).random(120 * 120)[index]
    stone_ = step(0.3 * px, 1.4 * px, second - near)
    thin = 0.46 * spectrum(403, 3, 40, 0.8) + 0.38 * spectrum(404, 40, 220, 0.4) + 0.16 * (1 - tone) * stone_
    edge = np.quantile(thin, 0.955)
    off = step(edge - 0.012, edge + 0.012, thin)
    dust, cloud = spectrum(405, 40, 400, 0.3), spectrum(406, 1, 9)
    crack = fissures(407, 11, 0.8)[0] * step(0.45, 0.6, spectrum(408, 1, 6))
    v = (0.93 + 0.10 * (cloud - 0.5) + 0.08 * (dust - 0.5)) * (1 - 0.10 * step(0.72, 0.9, thin / edge)) * (1 - 0.35 * crack)
    paint = hue(v, 0.02 * (cloud - 0.5)) * TEXTURE_MEAN
    tar = grey((0.17 + 0.14 * tone * stone_) * (0.9 + 0.2 * dust))
    colour = paint * (1 - off[..., None]) + tar * off[..., None]
    height = 0.0011 * stone_ - 0.0014 * off - 0.003 * crack + 0.0004 * dust
    return colour, height, 0.72 + 0.20 * off + 0.06 * dust, 1 - off


def rust(seed):
    """The colour of old rust: dark brown to orange, in crusts."""
    crust, fine = spectrum(seed, 6, 70, 0.8), spectrum(seed + 1, 60, 240, 0.3)
    t = np.clip(0.55 * crust + 0.45 * fine, 0, 1)[..., None]
    return np.array([0.085, 0.036, 0.020]) * (1 - t) + np.array([0.33, 0.130, 0.045]) * t


def below(mask, long, seed):
    """Runs that start at a mask and fade within `long` pixels under it."""
    out, reach = np.zeros((SIDE, SIDE)), 1
    # Each pass looks twice as far up as the last one.
    out = mask.copy()
    while reach < long:
        out = np.maximum(out, np.roll(out, reach, 0) * (1 - reach / (1.6 * long)))
        reach *= 2
    return out * step(0.34, 0.80, spectrum(seed, 8, 150, 0.4, (1, 26)))


def worn(seed, share, fine=0.35):
    """Where a coat has come off, about `share` of it, with ragged edges."""
    n = (1 - fine) * spectrum(seed, 2, 26, 0.9) + fine * spectrum(seed + 1, 26, 220, 0.4)
    edge = np.quantile(n, 1 - share)
    return step(edge - 0.012, edge + 0.012, n), n - edge


def fissures(seed, count, wide=1.0, bend=26):
    """Cracks along the edges of large cells that no ruler has drawn, and how far a
    texel lies from them."""
    px = SIDE / 512.0
    near, second, index = cells(count, seed)
    sway = [(bend * px * (spectrum(seed + k, 1, 24, 1.1) - 0.5) + Z).astype(int) % SIDE for k, Z in ((1, Y), (2, X))]
    ridge = (second - near)[sway[0], sway[1]]
    return 1 - step(0.3 * px, (0.6 + wide) * px, ridge), ridge, index[sway[0], sway[1]]


def plating():
    """The side of a ship: welded plates of 3 by 2 m under many coats of paint."""
    edge, (tone, warm, _, _), across, down = bond(2, 3, 241)
    seam_ = 1 - step(0.8, 2.6, edge)
    dent = np.sin(np.pi * ((X / SIDE * 8) % 1)) ** 2 * np.sin(np.pi * down) ** 2
    roll, fine = spectrum(242, 2, 20, 1.0), spectrum(243, 40, 230, 0.3)
    bare, _ = worn(244, 0.0003, 0.25)
    rain = drips(245, 70, 40)
    run = np.maximum(below(bare, 150, 246), 0.8 * below(seam_ * step(0.62, 0.9, spectrum(248, 3, 30)), 70, 249))
    scuff = step(0.86, 0.99, spectrum(246, 6, 160, 0.6, (5, 1))) * step(0.5, 0.8, spectrum(247, 1, 5))
    v = 0.95 + 0.07 * (tone - 0.5) + 0.12 * (roll - 0.5) + 0.04 * (fine - 0.5) - 0.13 * seam_ - 0.05 * scuff - 0.07 * rain
    paint = hue(v * (1 - 0.10 * run), 0.02 * (warm - 0.5) + 0.08 * run + 0.03 * rain) * TEXTURE_MEAN
    colour = np.where(bare[..., None] > 0.5, rust(250), paint)
    height = 0.005 * seam_ - 0.018 * dent + 0.0004 * fine - 0.0004 * bare
    return colour, height, 0.40 + 0.12 * roll + 0.30 * run + 0.12 * scuff + 0.2 * bare, 1 - bare


def container():
    """The wall of a container: folds every 30 cm with flat backs and slopes, faded by
    the sun, scraped by its neighbours and rusty where the paint is gone."""
    u = (X / SIDE * 8) % 1
    fold = step(0.0, 0.16, u) - step(0.50, 0.66, u)
    slope = np.where((u < 0.16) | ((u > 0.50) & (u < 0.66)), 1.0, 0.0)
    dirt, fine, fade = drips(251, 90, 20), spectrum(252, 30, 220, 0.3), spectrum(256, 1, 6)
    rub = step(0.74, 0.96, spectrum(253, 4, 150, 0.6, (7, 1))) * fold
    chip = step(0.965, 0.985, 0.75 * spectrum(254, 10, 60, 0.7) + 0.25 * spectrum(260, 60, 200, 0.3) + 0.10 * step(0.55, 0.86, spectrum(255, 1, 7))) * (0.25 + 0.75 * fold)
    chip = np.maximum(chip, 0.6 * rub * step(0.93, 0.99, spectrum(257, 3, 40, 0.8)))
    run = below(step(0.4, 0.7, chip), 110, 258)
    v = (0.80 + 0.20 * fold - 0.09 * slope) * (1 - 0.11 * dirt) + 0.05 * (fine - 0.5) + 0.07 * rub + 0.11 * (fade - 0.5)
    paint = hue(v * (1 - 0.10 * run), 0.05 * dirt + 0.10 * run) * TEXTURE_MEAN
    chip = step(0.4, 0.6, chip)
    colour = paint * (1 - chip[..., None]) + rust(259) * chip[..., None]
    return colour, 0.036 * fold + 0.0006 * fine - 0.0008 * chip, 0.52 + 0.18 * dirt + 0.1 * rub + 0.2 * chip, 1 - chip


def yard():
    """Where cargo lies: slabs of 5 m that lorries have worn for decades. Cracks are
    filled with tar, holes with new concrete, and things grow in the joints."""
    px = SIDE / 512.0
    edge, (tone, warm, _, _), _, _ = bond(2, 2, 261, offset=0)
    wave = 1.6 * px * (spectrum(262, 3, 60, 0.9) - 0.5)
    joint = 1 - step(0.7 * px, 1.7 * px, edge + wave)
    lip = 1 - step(1.7 * px, 6.0 * px, edge + 3 * wave)
    grain, cloud = spectrum(263, 90, 480, 0.1), spectrum(264, 1, 9)
    near, second, index = grid_cells(150, 150, 269, jitter=0.9)
    pebble = np.random.default_rng(270).random(150 * 150)[index]
    # The skin of the concrete has come off in places, and its pebbles show.
    bare, _ = worn(276, 0.10, 0.4)
    stone_ = step(0.4 * px, 1.6 * px, second - near) * bare
    wheel = np.zeros((SIDE, SIDE))
    for y, bend, phase, dark in ((70, 9, 0.4, 1.0), (108, 9, 0.4, 0.9), (236, 15, 2.0, 0.6), (274, 15, 2.0, 0.7), (401, 6, 4.0, 1.0), (439, 6, 4.0, 0.8)):
        path = (y + bend * np.sin(2 * np.pi * X / SIDE + phase)) * px
        wheel = np.maximum(wheel, dark * np.exp(-(((Y - path) / (6.5 * px)) ** 2)))
    wheel = wheel * (0.25 + 0.75 * step(0.25, 0.8, spectrum(265, 2, 60, 0.7, (1, 5))))
    oil = step(0.78, 0.98, spectrum(266, 3, 34, 1.0)) * step(0.35, 0.72, spectrum(268, 1, 5))
    crack = fissures(267, 15, 1.4)[0] * step(0.50, 0.62, spectrum(275, 1, 7))
    tar = fissures(277, 6, 5.0)[0] * step(0.34, 0.46, spectrum(278, 1, 5))
    mended, dark_ = np.zeros((SIDE, SIDE)), np.zeros((SIDE, SIDE))
    for x, y, a, b, black in ((390, 170, 44, 30, 0), (120, 350, 26, 48, 0)):
        patch = 1 - step(-1.0 * px, 1.0 * px, np.maximum(np.abs(X - x * px) - a * px, np.abs(Y - y * px) - b * px) + wave)
        mended, dark_ = (mended, np.maximum(dark_, patch)) if black else (np.maximum(mended, patch), dark_)
    stain = step(0.80, 0.97, spectrum(279, 3, 60, 0.8)) * step(0.45, 0.75, spectrum(280, 1, 6))
    moss = lip * step(0.45, 0.78, spectrum(285, 2, 40, 0.8))
    v = 0.90 + 0.14 * (tone - 0.5) + 0.22 * (cloud - 0.5) + 0.12 * (grain - 0.5) + 0.05 * mended
    v = v * (1 - bare * 0.16) + 0.42 * (pebble - 0.42) * stone_
    v = v * (1 - 0.18 * wheel) * (1 - 0.18 * oil) * (1 - 0.16 * crack) * (1 - 0.62 * joint) * (1 - 0.10 * lip)
    v = v * (1 - 0.20 * tar) * (1 - 0.30 * dark_)
    colour = hue(v, 0.05 * (warm - 0.5) + 0.04 * oil + 0.05 * (cloud - 0.5))
    colour = colour * (1 + stain[..., None] * np.array([0.02, -0.05, -0.12]))
    colour = colour * (1 + moss[..., None] * np.array([-0.22, -0.13, -0.27]))
    height = 0.0016 * grain - 0.010 * joint - 0.004 * crack + 0.003 * mended + 0.004 * stone_ - 0.0035 * bare + 0.002 * tar + 0.004 * moss
    return colour, height, 0.90 - 0.30 * oil - 0.14 * wheel - 0.30 * tar - 0.06 * mended, 1.0


def girder():
    """Painted steel of a crane or a mast, after years by the sea: dull, streaked
    below its bolts and seams, and rusty where it was struck."""
    weld = np.abs((Y - 0.25 * SIDE + SIDE / 2) % SIDE - SIDE / 2)
    seam_ = 1 - step(0.8, 2.4, weld)
    from_splice = np.abs(Y - 0.75 * SIDE)
    plate = 1 - step(40, 42, from_splice)
    pitch = SIDE / 16
    near = np.hypot((X + pitch / 2) % pitch - pitch / 2, np.minimum(np.abs(from_splice - 13), np.abs(from_splice - 29)))
    bolt = 1 - step(3.4, 5.0, near)
    brush, fine, fade = spectrum(271, 3, 30, 0.9), spectrum(272, 30, 220, 0.3), spectrum(286, 1, 5)
    dirt = drips(273, 80, 16)
    old = np.random.default_rng(287).random(16)[(np.floor((X + pitch / 2) / pitch).astype(int)) % 16] > 0.93
    ring = (1 - step(3.0, 8.5, near)) * old * step(0.25, 0.6, spectrum(288, 8, 90))
    chip = step(0.970, 0.988, 0.75 * spectrum(274, 7, 50, 0.7) + 0.25 * spectrum(297, 50, 200, 0.3) + 0.08 * step(0.55, 0.88, spectrum(298, 1, 6)))
    chip = np.maximum(chip, seam_ * step(0.90, 0.97, spectrum(289, 3, 50)))
    chip = np.maximum(chip, step(0.45, 0.6, ring))
    run = below(step(0.4, 0.6, chip), 120, 290)
    v = 0.90 + 0.10 * (brush - 0.5) + 0.05 * (fine - 0.5) - 0.11 * seam_ - 0.08 * dirt + 0.05 * plate + 0.10 * (fade - 0.5)
    v = v * (1 - 0.22 * (plate * (1 - step(38, 40, from_splice)) < 0.5) * plate) * (1 - 0.18 * step(5.0, 3.4, near) * (1 - bolt))
    paint = hue(v * (1 - 0.12 * run), 0.05 * dirt + 0.10 * run) * TEXTURE_MEAN
    chip = step(0.4, 0.6, chip)
    colour = paint * (1 - chip[..., None]) + rust(291) * chip[..., None]
    height = 0.004 * seam_ + 0.008 * plate + 0.012 * bolt + 0.0005 * fine - 0.001 * chip
    return colour, height, 0.52 + 0.14 * brush + 0.2 * dirt + 0.2 * run + 0.2 * chip, 1 - chip


def plaza():
    """Sawn granite for a large square: 128 slabs of 0.8 by 0.4 m. Many feet and
    much rain have gone over them."""
    edge, (tone, warm, lean, dark), _, _ = bond(8, 16, 281)
    grain, cloud = spectrum(282, 40, 250, 0.15), spectrum(283, 1, 6)
    wobble = 0.8 * (spectrum(292, 8, 120, 0.7) - 0.5)
    joint = step(0.2, 1.7, edge + wobble)
    grime = (1 - step(1.5, 7.0, edge)) * step(0.35, 0.75, spectrum(293, 2, 30))
    stain = step(0.62, 0.98, spectrum(284, 2, 22, 0.9))
    gum = 1 - step(0.8, 2.2, grid_cells(26, 26, 294, jitter=0.95)[0])
    crack = cracks(295, 9, 0.9)
    v = 0.90 + 0.24 * (tone - 0.5) - 0.16 * (dark > 0.93) + 0.10 * (grain - 0.5) + 0.14 * (cloud - 0.5) - 0.07 * stain
    v = v * (1 - 0.09 * grime) * (1 - 0.07 * gum * (cloud > 0.4)) * (1 - 0.10 * crack)
    height = 0.004 * joint + 0.0016 * lean + 0.0005 * grain - 0.002 * crack
    return hue(v * (0.46 + 0.54 * joint), 0.06 * (warm - 0.5) + 0.05 * stain), height, 0.76 - 0.16 * stain + 0.06 * grain, 1.0


def seawall():
    """The wall of a quay from 1 m above its top down to 7 m below it: great blocks with
    worn edges, rust that runs from iron in them, then what the tide leaves: black and
    green slime, and barnacles below that."""
    z = 1.0 - 8.0 * Y / SIDE
    px = SIDE / 512.0
    edge, (tone, warm, _, tilt), _, _ = bond(4, 8, 351)
    wave = spectrum(352, 4, 90, 0.8) - 0.5
    chewed = step(0.60, 0.92, spectrum(353, 6, 60, 0.7))
    joint = 1 - step(0.8 * px, 2.8 * px, edge + 3.0 * px * wave - 3.0 * px * chewed)
    round_ = 1 - step(1.0 * px, 8.0 * px, edge + 3.0 * px * wave - 4.0 * px * chewed)
    grain, cloud = spectrum(354, 80, 480, 0.15), spectrum(355, 1, 9)
    pit = 1 - step(0.8 * px, 1.8 * px, grid_cells(80, 80, 356, 0.95)[0])
    pit = pit * (np.random.default_rng(357).random(6400)[grid_cells(80, 80, 356, 0.95)[2]] > 0.7)
    v = 0.42 + 0.08 * (tone - 0.5) + 0.12 * (cloud - 0.5) + 0.07 * (grain - 0.5) - 0.10 * pit
    v = v * (1 - 0.55 * joint) * (1 - 0.14 * round_)
    # Rain runs from the top, and iron in the wall bleeds.
    sooty = step(0.42, 0.86, spectrum(358, 4, 150, 0.5, (1, 22))) * step(-3.0, -0.1, z)
    v = v * (1 - 0.18 * sooty)
    colour = hue(v, 0.09 + 0.05 * (warm - 0.5))
    iron = 1 - step(0.8 * px, 2.6 * px, grid_cells(9, 14, 359, 0.95)[0])
    bleed = np.clip(below(iron, 190, 360) + 0.9 * iron, 0, 1) * step(-3.2, -1.6, z)
    colour = colour * (1 - 0.16 * bleed[..., None]) + rust(361) * 0.16 * bleed[..., None]
    # Lime comes out of the joints.
    lime = below(joint * step(0.6, 0.85, spectrum(362, 3, 40)), 46, 363) * step(-1.6, -0.6, z)
    colour = colour * (1 - 0.25 * lime[..., None]) + 0.62 * 0.25 * lime[..., None]
    rag = 0.55 * (spectrum(364, 2, 40, 0.8) - 0.5) + 0.28 * (spectrum(365, 20, 160, 0.4, (1, 5)) - 0.5)
    zone = lambda high, soft: 1 - step(high - soft, high + soft, z + rag)
    wet, slime, shells = zone(-1.15, 0.35), zone(-1.75, 0.28), zone(-2.35, 0.30)
    colour = colour * (1 - 0.48 * wet[..., None])
    weed = spectrum(366, 12, 200, 0.6, (1, 4))
    green = np.array([0.030, 0.044, 0.016]) * (0.55 + 1.1 * weed[..., None])
    black = np.array([0.020, 0.022, 0.017]) * (0.7 + 0.7 * weed[..., None])
    band = zone(-2.05, 0.22)[..., None]
    colour = colour * (1 - 0.90 * slime[..., None]) + (black * (1 - band) + green * band) * 0.90 * slime[..., None]
    near, second, index = grid_cells(170, 170, 367, 0.95)
    pick = np.random.default_rng(368).random(170 * 170)[index]
    cone = np.clip(1 - near / (2.7 * px), 0, 1)
    group = step(0.70, 0.84, spectrum(369, 3, 36, 0.9) + 0.18 * step(-2.6, -4.8, z))
    barnacle = step(0.05, 0.30, cone) * (pick > 0.35) * group * shells
    shade = np.array([0.24, 0.23, 0.18]) * (0.45 + 0.75 * pick[..., None]) * (1 - 0.6 * step(0.72, 0.95, cone)[..., None])
    colour = colour * (1 - 0.88 * barnacle[..., None]) + shade * 0.88 * barnacle[..., None]
    height = 0.002 * grain - 0.024 * joint - 0.010 * round_ - 0.004 * pit + 0.006 * tilt + 0.010 * weed * slime + 0.022 * np.minimum(cone, 0.72) * barnacle
    rough = 0.90 - 0.22 * wet - 0.30 * slime + 0.25 * barnacle
    return colour, height, rough, 0.0


def limewash():
    """Masonry by the sea under many coats of paint: blocks show through, and where salt
    has lifted the paint an older coat or the stone lies bare."""
    px = SIDE / 512.0
    edge, (tone, warm, _, tilt), _, _ = bond(6, 12, 371)
    wave = spectrum(372, 5, 90, 0.8) - 0.5
    joint = 1 - step(0.6 * px, 3.4 * px, edge + 2.6 * px * wave)
    brush, fine, cloud = spectrum(373, 10, 180, 0.5, (1, 5)), spectrum(374, 70, 480, 0.2), spectrum(375, 1, 8)
    flake = 0.80 * spectrum(376, 3, 34, 1.1) + 0.12 * spectrum(377, 30, 130, 0.8) + 0.12 * joint
    from_ = np.quantile(flake, 0.991)
    off, bare = step(from_ - 0.006, from_ + 0.006, flake), step(from_ + 0.045, from_ + 0.055, flake)
    rim = np.clip(soften(off, 2.2 * px) - 0.4 * off, 0, 1) * (1 - off)
    run = np.maximum(drips(378, 110, 20), 0.8 * below(off, 90, 380))
    iron = 1 - step(0.7 * px, 2.0 * px, grid_cells(6, 9, 381, 0.95)[0])
    bleed = below(iron, 210, 382)
    craze = fissures(383, 26, 0.7)[0] * step(0.5, 0.7, spectrum(384, 1, 6))
    v = 0.93 + 0.06 * (tone - 0.5) + 0.12 * (cloud - 0.5) + 0.06 * (brush - 0.5) + 0.04 * (fine - 0.5)
    v = v * (1 - 0.12 * run) * (1 - 0.09 * joint) * (1 - 0.05 * craze) * (1 + 0.08 * rim)
    paint = hue(v * (1 - 0.06 * bleed), 0.03 * run + 0.08 * bleed) * TEXTURE_MEAN
    under = hue(0.60 + 0.10 * (fine - 0.5) + 0.08 * (cloud - 0.5), np.full_like(fine, 0.10))
    stone_ = hue(0.40 + 0.10 * (tone - 0.5) + 0.14 * (fine - 0.5), 0.12 + 0.10 * (warm - 0.5)) * (1 - 0.45 * joint[..., None])
    colour = paint * (1 - off[..., None]) + (under * (1 - bare[..., None]) + stone_ * bare[..., None]) * off[..., None]
    height = 0.0030 * tilt - 0.010 * joint + 0.0012 * brush + 0.0005 * fine - 0.0022 * off - 0.0022 * bare
    return colour, height, 0.66 + 0.10 * fine + 0.18 * off + 0.08 * run, 1 - off


def rusted():
    """Iron under paint that is chipped here and there. The paint takes the colour."""
    off, depth = worn(391, 0.008, 0.3)
    fine, pits = spectrum(393, 50, 240, 0.25), spectrum(394, 20, 120, 0.5)
    rim = np.clip(soften(off, 3.0) - 0.35 * off, 0, 1) * (1 - off)
    run = below(off, 60, 395)
    v = 0.92 + 0.10 * (fine - 0.5) + 0.15 * (spectrum(396, 1, 10) - 0.5)
    paint = hue(v * (1 - 0.14 * run) * (1 - 0.12 * rim), 0.02 + 0.12 * run) * TEXTURE_MEAN
    crust = rust(397) * (0.72 + 0.75 * np.clip(depth * 2.6, 0, 1))[..., None]
    colour = paint * (1 - off[..., None]) + crust * off[..., None]
    height = 0.0012 * (1 - off) + 0.0026 * pits * off + 0.0010 * rim + 0.0005 * fine
    return colour, height, 0.62 + 0.26 * off + 0.1 * run, 1 - off


def rock():
    """Quarried stone on a breakwater: broken faces, cracks, and lichen in spots."""
    split, ridge, index = fissures(401, 9, 1.2, 34)
    own = np.random.default_rng(402).random((3, 9))[:, index]
    # Faces step down from the cracks, and small ones break off along them.
    plane = own[0] * step(0, 40, ridge)
    _, _, chip = fissures(411, 70, 0.5, 20)
    plane = plane + 0.35 * np.random.default_rng(412).random(70)[chip]
    broken = spectrum(403, 3, 60, 1.0, (1.0, 1.5))
    fine, speck = spectrum(404, 40, 250, 0.25), spectrum(405, 80, 250, 0.0)
    split = split * step(0.35, 0.6, spectrum(406, 1, 9))
    vein = step(0.90, 0.985, 1 - np.abs(2 * spectrum(407, 2, 24, 1.0, (0.5, 2.0)) - 1))
    spot, _ = worn(408, 0.13, 0.35)
    gold, _ = worn(410, 0.035, 0.45)
    v = 0.80 + 0.22 * (plane - 0.6) + 0.42 * (broken - 0.5) + 0.22 * (fine - 0.5) + 0.12 * (speck > 0.93) - 0.12 * (speck < 0.08)
    v = v * (1 - 0.50 * split) * (1 + 0.22 * vein)
    colour = hue(v, 0.06 + 0.10 * (own[1] - 0.5))
    colour = colour * (1 - 0.45 * spot[..., None]) + np.array([0.80, 0.86, 0.72]) * (0.8 + 0.3 * fine[..., None]) * 0.45 * spot[..., None]
    colour = colour * (1 - 0.7 * gold[..., None]) + np.array([1.05, 0.62, 0.12]) * 0.7 * gold[..., None]
    height = 0.050 * broken + 0.035 * plane + 0.004 * fine - 0.022 * split + 0.003 * spot
    return colour, height, 0.90 - 0.08 * vein, 1.0


def driftwood():
    """Planks of a jetty that sun and salt have turned grey: split along the grain,
    dark at their ends, held by nails that bleed. They run upward."""
    count = 12
    w = SIDE / count
    board = np.floor(X / w).astype(int)
    rng = np.random.default_rng(421)
    shift, tone, warm, lift = rng.random((4, count))[:, board]
    across = X - board * w
    y = (Y + shift * SIDE) % SIDE
    end = np.minimum(y, SIDE - y)
    wave = 0.9 * (spectrum(422, 3, 40, 0.8, (1, 0.3)) - 0.5)
    gap = 1 - step(1.0, 2.6, np.minimum(np.minimum(across, w - 1 - across) + wave, end * 1.4))
    slide = (Y + np.floor(shift * 977)).astype(int) % SIDE
    grain = spectrum(423, 24, 250, 0.35, (0.14, 5.0))[slide, X.astype(int)]
    broad = spectrum(424, 6, 60, 0.7, (0.3, 5.0))[slide, X.astype(int)]
    split = step(0.90, 0.985, spectrum(425, 14, 220, 0.5, (0.2, 9.0))) * step(0.40, 0.70, spectrum(426, 2, 14))
    foot = np.exp(-end / 26.0)
    nail = np.zeros((SIDE, SIDE))
    for at in (14, 14 + SIDE // 2):
        for off_ in (0.24, 0.76):
            nail = np.maximum(nail, 1 - step(1.0, 2.3, np.hypot(across - off_ * w, (y - at + SIDE / 2) % SIDE - SIDE / 2)))
    bleed = below(nail, 40, 427) * (1 - nail)
    damp = step(0.55, 0.95, spectrum(428, 1, 12))
    v = 0.84 + 0.26 * (tone - 0.5) + 0.36 * (grain - 0.5) + 0.20 * (broad - 0.5)
    v = v * (1 - 0.76 * gap) * (1 - 0.34 * split) * (1 - 0.14 * foot) * (1 - 0.12 * damp) * (1 - 0.60 * nail) * (1 - 0.12 * bleed)
    colour = hue(v, 0.10 * (warm - 0.35) + 0.20 * bleed + 0.06 * (broad - 0.5))
    height = 0.0045 * grain - 0.018 * gap - 0.007 * split + 0.003 * lift - 0.003 * foot
    return colour, height, 0.90 - 0.10 * damp, 1.0


def tinroof():
    """Folded sheets of zinc on a shed: laps every 80 cm across and 1.2 m down, nailed in
    rows, and more rust the older a sheet is."""
    wave = 0.5 + 0.5 * np.cos(2 * np.pi * X / SIDE * 32)
    column, row = np.floor(X / SIDE * 3).astype(int), np.floor(Y / SIDE * 2).astype(int)
    age, tone = np.random.default_rng(431).random((2, 2, 3))[:, row, column]
    down = (Y / SIDE * 2) % 1
    side = np.abs((X / SIDE * 3) % 1 - 0.0) * SIDE / 3
    lap = np.maximum(1 - step(0.8, 3.2, down * SIDE / 2), 0.7 * (1 - step(0.6, 2.4, side)))
    n = 0.62 * spectrum(432, 2, 30, 0.8, (1, 2.4)) + 0.38 * spectrum(433, 20, 200, 0.4, (1, 3))
    n = n + 0.20 * (age - 0.5) + 0.16 * np.exp(-(1 - down) * 5) + 0.05 * (1 - wave)
    off = step(0.95, 1.02, n)
    bloom = 0.5 * step(0.62, 0.84, n)
    nail = 1 - step(1.0, 2.4, np.hypot((X + 16) % 32 - 16, (Y - 9 + 64) % 128 - 64))
    run = below(nail, 60, 434)
    fine, spangle = spectrum(435, 50, 230, 0.3), spectrum(436, 14, 60, 0.4)
    v = 0.86 + 0.22 * (tone - 0.5) + 0.10 * (spangle - 0.5) + 0.05 * (fine - 0.5) - 0.12 * (1 - wave) - 0.16 * bloom
    v = v * (1 - 0.50 * lap) * (1 - 0.10 * run) * (1 - 0.5 * nail)
    paint = hue(v, 0.18 * bloom + 0.26 * run) * TEXTURE_MEAN
    crust = rust(437) * (0.85 + 0.35 * wave)[..., None] * (1 - 0.5 * lap)[..., None]
    colour = paint * (1 - off[..., None]) + crust * off[..., None]
    height = 0.010 * wave + 0.005 * (1 - down) + 0.003 * nail + 0.0008 * fine
    return colour, height, 0.46 + 0.34 * off + 0.16 * bloom, 1 - off


def flags():
    """Weathered sawn granite of 60 by 30 cm, grey with warm stones, dusty
    joints, faint wear patches and natural roughness variation."""
    edge, (tone, warm, pick, _), _, _ = bond(4, 8, 301)
    fine, speck = spectrum(302, 60, 250, 0.1), spectrum(303, 24, 120, 0.3)
    patch, wear = spectrum(304, 1, 7), spectrum(305, 2, 16, 1.0)
    wobble = 0.45 * (spectrum(306, 14, 120, 0.6) - 0.5)
    craze = cracks(307, 8, wide=0.8)
    joint = step(0.5, 2.0, edge + wobble)
    grime = (1 - step(2.0, 9.0, edge)) * (0.35 + 0.65 * wear)
    pink = step(0.72, 0.78, pick)
    v = 0.78 + 0.22 * tone + 0.28 * (fine - 0.5) + 0.14 * (speck - 0.5) + 0.18 * (patch - 0.5)
    v = v * (1 - 0.13 * pink) * (0.34 + 0.66 * joint) * (1 - 0.14 * grime) * (1 - 0.20 * craze)
    height = 0.0058 * joint + 0.0009 * fine - 0.0022 * craze
    rough = 0.68 + 0.12 * fine + 0.20 * (1 - joint) - 0.10 * wear + 0.06 * grime
    return hue(v, 0.055 * (warm - 0.5) + 0.17 * pink + 0.03 * grime), height, rough, 1.0


def herringbone():
    """Weathered concrete blocks of 20 by 10 cm laid in herringbone, with dusty
    joints, slight edge wear and natural roughness variation."""
    count = 16
    w = SIDE / count
    i, j = np.floor(X / w).astype(int), np.floor(Y / w).astype(int)
    u, v = X - i * w, Y - j * w
    turn = (i - j) % 4
    flat = turn < 2
    i0, j0 = np.where(turn == 1, i - 1, i) % count, np.where(turn == 2, j - 1, j) % count
    long = np.where(flat, u + w * (turn == 1), v + w * (turn == 2))
    wide = np.where(flat, v, u)
    edge = np.minimum(np.minimum(long, 2 * w - 1 - long), np.minimum(wide, w - 1 - wide))
    tone, warm = np.random.default_rng(311).random((2, count, count))[:, j0, i0]
    fine, patch = spectrum(312, 50, 240, 0.2), spectrum(313, 1, 7)
    wear = spectrum(314, 2, 16, 1.0)
    wobble = 0.40 * (spectrum(315, 18, 120, 0.6) - 0.5)
    joint = step(0.25, 1.8, edge + wobble)
    rounded = step(0.0, 4.5, edge + wobble * 0.5)
    grime = (1 - step(1.8, 6.5, edge)) * (0.35 + 0.65 * wear)
    val = (0.70 + 0.36 * tone + 0.22 * (fine - 0.5) + 0.18 * (patch - 0.5)) * (0.36 + 0.64 * joint) * (1 - 0.14 * grime)
    rough = 0.78 + 0.10 * fine + 0.14 * (1 - joint) - 0.08 * wear + 0.05 * grime
    return hue(val, 0.09 + 0.22 * (warm - 0.5) + 0.03 * grime), 0.0046 * rounded + 0.0009 * fine, rough, 1.0


def setts():
    """Weathered concrete blocks of 20 by 10 cm in rows, in three greys with
    trodden surface wear, dusty crevices and varied roughness."""
    edge, (tone, warm, pick, _), _, _ = bond(8, 16, 321)
    fine, patch = spectrum(322, 50, 240, 0.2), spectrum(323, 1, 7)
    wear = spectrum(324, 2, 16, 1.0)
    wobble = 0.40 * (spectrum(325, 18, 120, 0.6) - 0.5)
    joint = step(0.25, 1.8, edge + wobble)
    grime = (1 - step(1.8, 6.5, edge)) * (0.35 + 0.65 * wear)
    shade = np.select([pick < 0.30, pick < 0.72], [0.58, 0.86], 1.08)
    v = (shade + 0.10 * (tone - 0.5) + 0.20 * (fine - 0.5) + 0.18 * (patch - 0.5)) * (0.36 + 0.64 * joint) * (1 - 0.14 * grime)
    rough = 0.78 + 0.10 * fine + 0.14 * (1 - joint) - 0.09 * wear + 0.05 * grime
    return hue(v, 0.035 * (warm - 0.5) + 0.025 * grime), 0.0046 * step(0.0, 4.5, edge) + 0.0009 * fine, rough, 1.0


def washed():
    """Weathered exposed-aggregate pebble concrete between smooth cement bands
    every 1.2 m, with tropical moisture staining and varied roughness."""
    edge, (tone, _, _, _), _, _ = bond(2, 2, 331, offset=0)
    near, second, index = grid_cells(72, 72, 332, jitter=0.88)
    own, warm = np.random.default_rng(333).random((2, 72 * 72))[:, index]
    stone_ = step(0.5, 2.6, second - near)
    band = 1 - step(15, 17, edge)
    joint = step(0.6, 1.9, edge)
    patch, fine = spectrum(334, 1, 8), spectrum(335, 40, 230, 0.2)
    stain = step(0.52, 0.92, spectrum(336, 2, 18, 1.05))
    craze = cracks(337, 7, wide=0.8) * band
    grime = (1 - step(1.9, 10.0, edge)) * (0.4 + 0.6 * stain)
    rough_peb = 0.56 + 0.62 * own * stone_
    v = rough_peb * (1 - band) + (0.92 + 0.10 * (fine - 0.5)) * band
    v = v * (0.92 + 0.10 * tone + 0.20 * (patch - 0.5)) * (0.36 + 0.64 * joint) * (1 - 0.14 * stain) * (1 - 0.14 * grime) * (1 - 0.22 * craze)
    tint = (0.05 + 0.28 * (warm - 0.45)) * (1 - band) + 0.03 * grime
    height = 0.0048 * joint + 0.0028 * stone_ * (1 - band) + 0.0007 * fine - 0.0022 * craze
    rough = 0.84 - 0.10 * band - 0.10 * stain + 0.08 * fine + 0.10 * (1 - joint)
    return hue(v, tint), height, rough, 1.0


def slab():
    """Poured broom-finished exterior concrete floor, driveway & courtyard slab
    (1.6 m control-joint bays) at 1024 px: trowelled cement mottling, brushed
    aggregate grain, saw-cut expansion joints, hairline shrinkage cracks, tiny
    air pits and realistic worn/rough sheen contrast."""
    px = SIDE / 512.0
    edge, (tone, warm, slip, tilt), _, _ = bond(2, 2, 391, offset=0)
    sy = (Y + np.floor(slip * SIDE)).astype(int) % SIDE
    sx = (X + np.floor(tilt * SIDE)).astype(int) % SIDE
    # Portland cement curing clouds, fine sand grit and subtle broom-brush strokes.
    cloud = spectrum(392, 1, 7, 1.05)
    mottle = spectrum(393, 3, 24, 0.95)[sy, sx]
    fine = spectrum(394, 95, 490, 0.20)[sy, sx]
    broom = spectrum(395, 45, 420, 0.45, (14.0, 1.0))[sy, sx]
    # Exposed micro-aggregate mineral specks peeking through worn paste.
    near_g, second_g, idx_g = grid_cells(128, 128, 396, jitter=0.90)
    agg_v, agg_pick = np.random.default_rng(397).random((2, 128 * 128))[:, idx_g]
    pebble = step(0.4 * px, 1.6 * px, second_g - near_g) * (agg_pick > 0.72)
    # Sparse air pinholes / tiny spalled pits.
    near_p, _, idx_p = grid_cells(42, 42, 398, jitter=0.92)
    pit_pick = np.random.default_rng(399).random(42 * 42)[idx_p]
    pit = (1 - step(0.45 * px, 1.45 * px, near_p)) * (pit_pick > 0.84)
    # Saw-cut control joints with organic micro-chipping along edges.
    wobble = 0.65 * px * (spectrum(400, 14, 140, 0.65) - 0.5)
    joint = step(1.1 * px, 2.7 * px, edge + wobble)
    bevel = step(2.2 * px, 6.0 * px, edge + wobble * 0.5)
    joint_dust = (1 - step(2.4 * px, 13.0 * px, edge)) * (0.40 + 0.60 * mottle)
    # Organic hairline shrinkage cracks and subtle darker damp/oil patches.
    craze = cracks(401, 7, wide=0.95)
    damp = step(0.56, 0.92, spectrum(402, 2, 16, 1.05))
    v = (
        0.86
        + 0.14 * (tone - 0.5)
        + 0.16 * (cloud - 0.5)
        + 0.14 * (mottle - 0.5)
        + 0.11 * (fine - 0.5)
        + 0.08 * (broom - 0.5)
        + 0.08 * pebble * (agg_v - 0.45)
    )
    v = (
        v
        * (0.34 + 0.56 * joint + 0.10 * bevel)
        * (1 - 0.14 * joint_dust)
        * (1 - 0.28 * craze)
        * (1 - 0.12 * damp)
        * (1 - 0.22 * pit)
    )
    height = (
        0.0068 * joint
        + 0.0020 * bevel
        + 0.0016 * broom
        + 0.0014 * fine
        + 0.0011 * pebble
        + 0.0012 * (tilt - 0.5)
        - 0.0034 * craze
        - 0.0024 * pit
    )
    rough = (
        0.80
        + 0.10 * fine
        + 0.05 * broom
        + 0.14 * (1 - joint)
        - 0.12 * damp
        + 0.05 * joint_dust
    )
    warmth = 0.035 * (warm - 0.5) + 0.025 * (cloud - 0.5) + 0.03 * joint_dust
    return hue(v, warmth), height, rough, 1.0


def bake(name):
    """The two images of a material as uint8 RGBA."""
    _set_side(HI_SIDE if name in HI_MATERIALS else LO_SIDE)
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
    px = SIDE / 512.0
    # Dual-scale ambient occlusion: tight crevice darkening + softer recess shading.
    hollow = 0.55 * np.clip(soften(height, 2.5 * px) - height, 0, None) + 0.45 * np.clip(soften(height, 7.0 * px) - height, 0, None)
    ao = np.clip(1 - 16 * hollow, 0.42, 1)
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
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b"")
    )


def save(name, folder):
    for kind, pixels in zip(("color", "surface"), bake(name)):
        write_png(Path(folder) / f"{name}_{kind}.png", pixels)
