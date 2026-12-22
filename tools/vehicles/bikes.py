"""Two and three wheels, with the people who ride them. The first colour paints
the machine, the second the rider's jacket or the load."""
import math

from shell import (
    ALLOY, AMBER, BAND, BLACK, CHROME, GLASS, GREY, HEAD, PAINT, PLATE, RUBBER, SHADE, STEEL, TAIL, TRIM, WHITE, Finish,
)

SKIN = Finish("matte", 0xC08E6A)
JEANS = Finish("matte", 0x2E3A4E)
SHOES = Finish("matte", 0x1C1C1E)
SEAT = Finish("matte", 0x1A1A1B)


def tyre(m, y, radius, width=0.09, x=0.0, spokes=False):
    """One wheel on the middle line."""
    steps, half = 16 if m.fine else 8, width / 2
    centre = (x, y, radius)
    rim = radius - (0.03 if spokes else 0.075)
    m.lathe(centre, (1, 0, 0), [(rim, -half * 0.8), (radius - 0.012, -half), (radius, 0), (radius - 0.012, half), (rim, half * 0.8)] if m.fine else [(radius, -half), (radius, half)], RUBBER, steps)
    for s in (1, -1):
        if spokes and m.fine:
            for k in range(8):
                a = 2 * math.pi * k / 8
                m.tube([centre, (x, y + rim * math.cos(a), radius + rim * math.sin(a))], 0.006, STEEL, 3)
            return
        m.disc((x + s * half * 0.5, y, radius), (s, 0, 0), rim, ALLOY if not spokes else GREY, steps)
        m.disc((x + s * (half * 0.5 + 0.012), y, radius), (s, 0, 0), rim * 0.5, BLACK, 8)


def rider(m, hip, hands, feet, lean=0.18, helmet=PAINT, jacket=BAND, legs=JEANS, tall=0.50):
    """Someone in the saddle. `hip`, `hands` and `feet` are where they rest."""
    x, y, z = 0.0, *hip
    shoulder = (y - lean, z + tall)
    if m.fine:
        m.tube([(x, y + 0.02, z - 0.04), (x, y - lean * 0.45, z + tall * 0.5), (x, shoulder[0], shoulder[1] - 0.02), (x, shoulder[0] - 0.02, shoulder[1] + 0.07)], [0.155, 0.165, 0.175, 0.07], jacket, 8)
    else:
        m.tube([(x, y, z - 0.04), (x, shoulder[0], shoulder[1] + 0.04)], [0.18, 0.18], jacket)
    for s in (1, -1):
        elbow = (s * 0.27, (shoulder[0] + hands[1]) / 2 + 0.05, (shoulder[1] + hands[2]) / 2 - 0.10)
        m.tube([(s * 0.18, shoulder[0], shoulder[1] - 0.03), elbow, (s * hands[0], hands[1], hands[2] + 0.02)], [0.062, 0.05, 0.042], jacket, 6)
        knee = (s * 0.17, (y + feet[1]) / 2 - 0.19, z - 0.02)
        m.tube([(s * 0.09, y, z - 0.03), knee, (s * feet[0], feet[1], feet[2] + 0.06)], [0.088, 0.072, 0.052], legs, 6)
        if m.fine:
            m.ball((s * hands[0], hands[1], hands[2] + 0.02), (0.045, 0.045, 0.04), SKIN, 6, 3)
            m.box(s * feet[0], feet[1] - 0.05, feet[2], 0.09, 0.25, 0.07, SHOES)
    head = (0, shoulder[0] - 0.05, shoulder[1] + 0.22)
    if helmet:
        m.ball(head, (0.125, 0.145, 0.135), helmet, 10, 6)
        if m.fine:
            m.ball((0, head[1] - 0.035, head[2] - 0.015), (0.11, 0.125, 0.085), GLASS, 10, 5)
    else:
        m.ball(head, (0.085, 0.10, 0.115), SKIN, 8, 5)
        m.ball((0, head[1] + 0.015, head[2] + 0.035), (0.094, 0.105, 0.098), Finish("matte", 0x1E1916), 8, 5)


def scooter(m):
    """A small scooter with a step-through frame."""
    tyre(m, -0.62, 0.215)
    tyre(m, 0.62, 0.215)
    # The shield, the footboard and the tail.
    m.mesh([(s * w, y, z) for y, z, w in ((-0.50, 0.42, 0.10), (-0.42, 0.95, 0.20), (-0.30, 0.95, 0.20), (-0.30, 0.34, 0.17)) for s in (-1, 1)], [(0, 1, 3, 2), (2, 3, 5, 4), (4, 5, 7, 6), (0, 2, 4, 6), (1, 7, 5, 3)], PAINT)
    m.box(0, -0.08, 0.27, 0.36, 0.52, 0.08, TRIM)
    m.box(0, 0.42, 0.34, 0.34, 0.76, 0.36, PAINT, taper=0.05)
    m.box(0, 0.36, 0.70, 0.27, 0.66, 0.09, SEAT, taper=0.03)
    m.tube([(0, -0.62, 0.215), (0, -0.40, 0.98)], 0.035, STEEL)
    m.tube([(-0.31, -0.28, 1.0), (0, -0.38, 0.99), (0.31, -0.28, 1.0)], 0.018, BLACK, 4)
    m.box(0, -0.43, 0.84, 0.17, 0.06, 0.12, HEAD)
    m.box(0, 0.80, 0.56, 0.18, 0.04, 0.08, TAIL)
    if m.fine:
        m.box(0, -0.62, 0.42, 0.13, 0.42, 0.04, PAINT, taper=0.02)
        m.box(0, 0.84, 0.38, 0.17, 0.02, 0.12, PLATE)
        for s in (1, -1):
            m.tube([(s * 0.24, -0.30, 1.0), (s * 0.30, -0.33, 1.17)], 0.008, BLACK, 3)
            m.ball((s * 0.31, -0.33, 1.20), (0.05, 0.02, 0.035), BLACK, 6, 3)
        m.tube([(0.16, 0.25, 0.26), (0.18, 0.85, 0.32)], 0.04, STEEL, 6)
    rider(m, (0.28, 0.82), (0.27, -0.26, 1.02), (0.12, -0.12, 0.35), 0.10)
    m.footing(-0.7, 0.75, 0.10)


def motorbike(m):
    """A motorcycle with a tank, an engine and a long seat."""
    tyre(m, -0.70, 0.30, 0.11)
    tyre(m, 0.68, 0.30, 0.14)
    for s in (1, -1):
        m.tube([(s * 0.09, -0.70, 0.30), (s * 0.09, -0.44, 0.96)], 0.026, CHROME)
        m.tube([(s * 0.10, 0.68, 0.30), (s * 0.10, 0.08, 0.40)], 0.028, BLACK, 4)
    m.box(0, -0.02, 0.26, 0.32, 0.44, 0.34, STEEL, taper=0.03)
    m.ball((0, -0.12, 0.80), (0.155, 0.31, 0.155), PAINT, 10, 6)
    m.box(0, 0.36, 0.72, 0.24, 0.62, 0.10, SEAT, taper=0.03)
    m.box(0, 0.62, 0.70, 0.19, 0.46, 0.09, PAINT, taper=0.04)
    m.box(0, 0.86, 0.70, 0.15, 0.04, 0.07, TAIL)
    m.lathe((0, -0.56, 0.90), (0, 1, 0), [(0.105, 0), (0.09, 0.09), (0.03, 0.16)], CHROME, 10 if m.fine else 6)
    m.disc((0, -0.565, 0.90), (0, -1, 0), 0.095, HEAD, 10 if m.fine else 6)
    m.tube([(-0.36, -0.26, 1.04), (0, -0.42, 1.0), (0.36, -0.26, 1.04)], 0.018, BLACK, 4)
    if m.fine:
        m.box(0, -0.70, 0.585, 0.12, 0.46, 0.03, PAINT, taper=0.015)
        m.box(0, 0.88, 0.48, 0.17, 0.02, 0.13, PLATE)
        m.tube([(-0.17, -0.10, 0.30), (-0.19, 0.30, 0.27), (-0.20, 0.92, 0.38)], [0.03, 0.04, 0.05], CHROME, 6)
        for s in (1, -1):
            m.tube([(s * 0.26, -0.28, 1.04), (s * 0.33, -0.32, 1.20)], 0.008, BLACK, 3)
            m.ball((s * 0.34, -0.32, 1.23), (0.055, 0.02, 0.035), BLACK, 6, 3)
            m.ball((s * 0.17, 0.84, 0.70), (0.03, 0.03, 0.03), AMBER, 5, 3)
    rider(m, (0.24, 0.84), (0.33, -0.24, 1.06), (0.20, 0.10, 0.34), 0.20)
    m.footing(-0.85, 0.85, 0.10)


def courier(m):
    """A delivery rider with a box as big as they are."""
    scooter(m)
    m.box(0, 0.74, 0.80, 0.50, 0.46, 0.50, BAND)
    if m.fine:
        m.box(0, 0.74, 1.29, 0.52, 0.48, 0.035, WHITE)
        m.box(0, 0.974, 0.96, 0.34, 0.012, 0.16, WHITE)
        for s in (1, -1):
            m.box(s * 0.254, 0.74, 0.96, 0.012, 0.32, 0.16, WHITE)


def bicycle(m):
    """A city bicycle with a basket."""
    tyre(m, -0.52, 0.33, 0.045, spokes=True)
    tyre(m, 0.52, 0.33, 0.045, spokes=True)
    r = 0.018 if m.fine else 0.026
    crank, seat, neck = (0, 0.06, 0.32), (0, 0.22, 0.82), (0, -0.36, 0.78)
    for path in ([crank, seat], [crank, neck], [seat, neck], [seat, (0, 0.52, 0.33)], [crank, (0, 0.52, 0.33)], [neck, (0, -0.52, 0.33)], [neck, (0, -0.33, 0.98)]):
        m.tube(path, r, PAINT)
    m.tube([(-0.27, -0.18, 1.0), (0, -0.33, 0.99), (0.27, -0.18, 1.0)], 0.014, STEEL, 4)
    m.box(0, 0.25, 0.83, 0.16, 0.25, 0.06, SEAT, taper=0.03)
    if m.fine:
        m.box(0, -0.60, 0.74, 0.32, 0.26, 0.22, Finish("matte", 0x8A8F92), taper=-0.03)
        m.box(0, 0.86, 0.60, 0.05, 0.02, 0.05, TAIL)
    rider(m, (0.24, 0.90), (0.25, -0.17, 1.01), (0.12, 0.02, 0.24), 0.12, helmet=None)
    m.footing(-0.6, 0.6, 0.05)


def trike(m):
    """A Chinese electric cargo tricycle."""
    tyre(m, -1.10, 0.25, 0.10)
    for s in (1, -1):
        tyre(m, 0.78, 0.25, 0.11, x=s * 0.48)
    m.tube([(0, -1.10, 0.25), (0, -0.86, 0.98)], 0.035, STEEL)
    m.mesh([(s * w, y, z) for y, z, w in ((-1.02, 0.45, 0.12), (-0.92, 0.98, 0.24), (-0.80, 0.98, 0.24), (-0.80, 0.36, 0.20)) for s in (-1, 1)], [(0, 1, 3, 2), (2, 3, 5, 4), (4, 5, 7, 6), (0, 2, 4, 6), (1, 7, 5, 3)], PAINT)
    m.tube([(-0.33, -0.70, 1.04), (0, -0.84, 1.02), (0.33, -0.70, 1.04)], 0.018, BLACK, 4)
    m.box(0, -0.93, 0.86, 0.17, 0.05, 0.11, HEAD)
    m.box(0, -0.46, 0.28, 0.44, 0.74, 0.07, TRIM)
    m.box(0, -0.20, 0.35, 0.42, 0.34, 0.34, PAINT)
    m.box(0, -0.20, 0.69, 0.40, 0.32, 0.09, SEAT, taper=0.03)
    # The tray and its load.
    m.box(0, 0.72, 0.46, 1.06, 1.42, 0.05, PAINT)
    for s in (1, -1):
        m.box(s * 0.515, 0.72, 0.51, 0.03, 1.42, 0.26, PAINT)
    for y in (0.025, 1.415):
        m.box(0, y, 0.51, 1.06, 0.03, 0.26, PAINT)
    m.pair(0.40, 1.44, 0.44, 0.12, 0.02, 0.06, TAIL)
    for x, y, w, d, h, tone in ((-0.24, 0.36, 0.44, 0.46, 0.44, 0xB08A5C), (0.22, 0.42, 0.42, 0.52, 0.30, 0xC29C6A), (-0.18, 0.92, 0.56, 0.48, 0.34, 0x9C7A4E), (0.28, 1.0, 0.34, 0.56, 0.48, 0x5F7F9A))[: 4 if m.fine else 2]:
        m.box(x, y, 0.51, w, d, h, Finish("matte", tone))
    if m.fine:
        for s in (1, -1):
            m.box(s * 0.48, 0.78, 0.40, 0.16, 0.62, 0.03, TRIM)
            m.tube([(s * 0.26, -0.72, 1.04), (s * 0.34, -0.76, 1.20)], 0.008, BLACK, 3)
            m.ball((s * 0.35, -0.76, 1.23), (0.055, 0.02, 0.035), BLACK, 6, 3)
    rider(m, (-0.18, 0.82), (0.29, -0.68, 1.05), (0.13, -0.58, 0.35), 0.06, helmet=None)
    m.footing(0.1, 1.35, 0.5)


DESIGNS = [scooter, motorbike, courier, bicycle, trike]
