"""What moves on a building site, no vehicles: the upper part of a tower crane, which
turns on its mast, and what hangs from it. The first colour paints the steel, the
second the cab and the bands that planes see."""
import math

from shell import AMBER, BAND, BLACK, GLASS, GREY, HEAD, PAINT, SHADE, STEEL, TRIM, Finish

WEIGHT = Finish("matte", 0xB4B1A8)
MESH = Finish("matte", 0x8F979B)
RUST = Finish("matte", 0x7A4632)
WRAP = Finish("matte", 0xEEF1F2)
FILM = Finish("matte", 0x5FA6D6)
CONCRETE = Finish("matte", 0x9FA09A)
# The jib begins so high above the ring that it turns on.
UNDER = 1.2


def lattice(m, rails, count, ways, radius, finish, struts=None):
    """Bars between chords. `rails` are functions of 0..1 along the truss, `ways` the
    pairs of them that bars run between."""
    count = count if m.fine else max(4, count // 3)
    for i in range(count):
        a, b, half = i / count, (i + 1) / count, (i + 0.5) / count
        tone = finish(half) if callable(finish) else finish
        for p, q, zigzag in ways:
            if zigzag:
                m.tube([rails[p](a), rails[q](half)], radius, tone, 4)
                m.tube([rails[q](half), rails[p](b)], radius, tone, 4)
            else:
                m.tube([rails[p](a), rails[q](b)], radius, tone, 4)
        for p, q in struts or ():
            if m.fine or i % 2 == 0:
                m.tube([rails[p](a), rails[q](a)], radius, tone, 4)


def cab(m, x, y, z):
    """Glass on three sides, so that the driver sees the load."""
    w, d, h = 1.35, 1.75, 2.05
    m.box(x, y, z, w, d, 0.16, BAND)
    m.box(x, y, z + h, w + 0.14, d + 0.2, 0.12, BAND)
    m.box(x, y, z + 0.16, w - 0.06, d - 0.06, 0.5, BAND)
    m.box(x, y, z + 0.66, w - 0.08, d - 0.08, h - 0.66, GLASS)
    if not m.fine:
        return
    for sx in (-1, 1):
        for sy in (-1, 1):
            m.tube([(x + sx * (w / 2 - 0.03), y + sy * (d / 2 - 0.03), z + 0.1), (x + sx * (w / 2 - 0.03), y + sy * (d / 2 - 0.03), z + h)], 0.05, BAND, 4)
    m.box(x, y + d / 2 - 0.02, z + 0.16, w - 0.1, 0.05, h - 0.16, BAND)
    m.box(x, y - d / 2 - 0.02, z + 0.62, w, 0.06, 0.07, BAND)
    m.tube([(x, y - d / 2 + 0.01, z + 0.66), (x, y - d / 2 + 0.01, z + h)], 0.03, BAND, 4)
    for sx in (-0.4, 0.4):
        m.box(x + sx, y - d / 2 - 0.05, z + h + 0.12, 0.26, 0.14, 0.16, TRIM)
        m.quad([(x + sx - 0.1, y - d / 2 - 0.125, z + h + 0.15), (x + sx + 0.1, y - d / 2 - 0.125, z + h + 0.15), (x + sx + 0.1, y - d / 2 - 0.125, z + h + 0.25), (x + sx - 0.1, y - d / 2 - 0.125, z + h + 0.25)], HEAD)


def rails(m, points, high=1.0, finish=PAINT):
    if not m.fine:
        return
    for a, b in zip(points, points[1:]):
        for v in (high * 0.5, high):
            m.tube([(a[0], a[1], a[2] + v), (b[0], b[1], b[2] + v)], 0.022, finish, 4)
        count = max(1, round(math.dist(a, b) / 1.6))
        for k in range(count + 1):
            p = [a[i] + (b[i] - a[i]) * k / count for i in range(3)]
            m.tube([p, (p[0], p[1], p[2] + high)], 0.024, finish, 4)


def jib(m, long, deep, count, root=-1.1):
    """Three chords, the third on top, along which the runner goes out."""
    wide = 0.62
    y = lambda t: root + (-long - root) * t
    top = lambda t: UNDER + deep * (1.0 if t < 0.72 else 1.0 - 0.45 * (t - 0.72) / 0.28)
    chords = [lambda t: (-wide, y(t), UNDER), lambda t: (wide, y(t), UNDER), lambda t: (0, y(t), top(t))]
    tone = lambda t: BAND if t > 0.87 else PAINT
    for k, r in ((0, 0.075), (1, 0.075), (2, 0.08)):
        for a, b in ((0, 0.72), (0.72, 0.87), (0.87, 1)):
            m.tube([chords[k](a), chords[k](b)], r, tone((a + b) / 2), 4)
    lattice(m, chords, count, ((0, 2, True), (1, 2, True), (0, 1, False)), 0.042, tone, ((0, 1),))
    m.tube([chords[0](1), chords[1](1)], 0.07, BAND, 4)
    m.tube([chords[0](1), chords[2](1), chords[1](1)], 0.06, BAND, 4)
    m.box(0, -long - 0.12, UNDER - 0.1, 1.5, 0.12, 0.42, BLACK if m.fine else BAND)
    if m.fine:
        m.box(0, -long + 0.05, top(1) + 0.05, 0.14, 0.14, 0.22, AMBER)
        # A walkway inside, and the drum that pulls the runner.
        m.box(0, root - 7.0, UNDER + 0.05, 0.42, 13.0, 0.03, MESH)
        m.tube([(-0.35, root - 1.6, UNDER + 0.42), (0.35, root - 1.6, UNDER + 0.42)], 0.22, STEEL, 10)
    return top


def counter(m, long, weights):
    """The short arm behind: a walkway with the winch, and slabs of concrete."""
    m.pair(0.72, long / 2 + 0.5, UNDER - 0.1, 0.14, long - 0.6, 0.3, PAINT)
    m.box(0, long / 2 + 0.5, UNDER + 0.12, 1.44, long - 0.8, 0.05, MESH)
    for k in range(weights):
        y = long - 0.45 - 0.62 * k
        m.box(0, y, UNDER - 1.75, 1.22, 0.52, 2.5, WEIGHT)
        if m.fine:
            m.box(0, y, UNDER + 0.75, 1.62, 0.16, 0.1, PAINT)
    m.box(0, long * 0.55, UNDER + 0.17, 1.25, 1.7, 0.16, TRIM)
    m.box(0.1, long * 0.55 + 0.55, UNDER + 0.33, 0.9, 0.5, 0.62, GREY)
    m.tube([(-0.5, long * 0.55 - 0.2, UNDER + 0.7), (0.5, long * 0.55 - 0.2, UNDER + 0.7)], 0.34, STEEL, 12)
    rails(m, [(0.76, 1.0, UNDER + 0.15), (0.76, long - 0.2, UNDER + 0.15), (-0.76, long - 0.2, UNDER + 0.15), (-0.76, 1.0, UNDER + 0.15)])


def turntable(m, half):
    m.lathe((0, 0, 0), (0, 0, 1), [(half + 0.1, 0.0), (half + 0.1, 0.3)], STEEL, 18 if m.fine else 8)
    m.box(0, 0, 0.28, 2 * half + 0.35, 2 * half + 0.35, 0.34, PAINT)
    if m.fine:
        for x, y in ((0.55, 0.62), (-0.55, -0.62)):
            m.tube([(x, y, 0.62), (x, y, 1.12)], 0.17, GREY, 10)


def crane_saddle(m):
    """The upper part of a tower crane with a peak, from which ties hold the arms."""
    turntable(m, 0.8)
    peak, back = 8.4, 11.5
    corner = lambda sx, sy: lambda t: (sx * (0.72 - 0.52 * t), sy * (0.72 - 0.56 * t) + 0.25 * t, 0.6 + (peak - 0.6) * t)
    legs = [corner(*c) for c in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    for leg in legs:
        m.tube([leg(0), leg(1)], 0.085, PAINT, 4)
    lattice(m, legs, 6, ((0, 1, False), (1, 2, False), (2, 3, False), (3, 0, False)), 0.04, PAINT, ((0, 1), (2, 3), (1, 2), (3, 0)))
    m.box(0, 0.25, peak - 0.05, 0.62, 0.5, 0.3, PAINT)
    top = jib(m, 32.0, 1.3, 20)
    counter(m, back, 3)
    for y, r in ((-12.4, 0.04), (-23.0, 0.04)):
        t = (y + 1.1) / (-32.0 + 1.1)
        m.tube([(0, 0.15, peak + 0.1), (0, y, top(t) + 0.05)], r, STEEL, 4)
    for s in (-1, 1):
        m.tube([(s * 0.25, 0.4, peak + 0.1), (s * 0.72, back - 1.6, UNDER + 0.2)], 0.035, STEEL, 4)
    cab(m, 1.62, -1.0, 0.35)
    m.box(1.15, -0.4, 0.42, 0.6, 1.5, 0.14, PAINT)
    if m.fine:
        # The board of the firm, with strokes for its name.
        for s in (-1, 1):
            m.box(s * 0.83, 4.4, UNDER + 0.3, 0.05, 3.4, 0.95, BAND)
            for k in range(4):
                m.box(s * 0.865, 3.25 + 0.76 * k, UNDER + 0.48, 0.02, 0.5, 0.12, PAINT)
                m.box(s * 0.865, 3.25 + 0.76 * k, UNDER + 0.8, 0.02, 0.42, 0.12, PAINT)
                m.box(s * 0.865, 3.17 + 0.76 * k + 0.1, UNDER + 0.42, 0.022, 0.11, 0.68, PAINT)
        m.box(0, 0.25, peak + 0.25, 0.14, 0.14, 0.26, AMBER)


def crane_flat(m):
    """The upper part of a tower crane without a peak: its arms carry themselves."""
    turntable(m, 0.8)
    back = 10.5
    m.box(0, 0.1, 0.6, 1.5, 2.3, 0.65, PAINT)
    corner = lambda sx, sy: lambda t: (sx * (0.7 - 0.4 * t), sy * 1.05, 0.9 + 2.5 * t)
    legs = [corner(*c) for c in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    for leg in legs:
        m.tube([leg(0), leg(1)], 0.1, PAINT, 4)
    lattice(m, legs, 2, ((0, 1, False), (1, 2, False), (2, 3, False), (3, 0, False)), 0.05, PAINT)
    m.box(0, 0, 3.35, 0.8, 2.3, 0.14, PAINT)
    top = jib(m, 32.0, 1.95, 18)
    counter(m, back, 4)
    for s in (-1, 1):
        m.tube([(s * 0.3, 1.0, 3.4), (s * 0.72, 5.4, UNDER + 0.25)], 0.07, PAINT, 4)
    m.box(0, back - 4.0, UNDER + 0.17, 1.3, 1.6, 1.5, BAND)
    cab(m, 1.62, -1.0, 0.35)
    m.box(1.15, -0.4, 0.42, 0.6, 1.5, 0.14, PAINT)
    if m.fine:
        # A long board with a cross, as every site has it.
        for s in (-1, 1):
            m.box(s * 0.62, -7.0, UNDER + 0.12, 0.05, 7.0, 0.95, BAND)
            green = Finish("matte", 0x1F8A4C)
            m.box(s * 0.655, -4.2, UNDER + 0.5, 0.02, 0.7, 0.2, green)
            m.box(s * 0.657, -4.2, UNDER + 0.25, 0.02, 0.2, 0.7, green)
            for k in range(5):
                m.box(s * 0.655, -5.6 - 0.9 * k, UNDER + 0.32, 0.02, 0.6, 0.12, green)
                m.box(s * 0.655, -5.6 - 0.9 * k, UNDER + 0.66, 0.02, 0.45, 0.12, green)
                m.box(s * 0.657, -5.55 - 0.9 * k, UNDER + 0.28, 0.02, 0.12, 0.62, green)


def crane_luffer(m):
    """What a boom that rises and falls stands on: the deck with winches and weights, a
    frame that leans back, and the cab. The boom is hinged at y -1.3, z 1.5."""
    turntable(m, 0.95)
    m.box(0, 2.9, 0.62, 2.2, 9.2, 0.34, PAINT)
    m.box(0, 2.9, 0.96, 2.5, 9.0, 0.05, MESH)
    for s in (-1, 1):
        m.box(s * 0.78, -1.3, 0.96, 0.14, 0.8, 0.8, PAINT)
        # The frame: a strut before and a tie behind.
        m.tube([(s * 0.8, 0.1, 1.0), (s * 0.42, 3.3, 8.6)], 0.11, PAINT, 4)
        m.tube([(s * 0.8, 6.0, 1.0), (s * 0.42, 3.4, 8.6)], 0.09, PAINT, 4)
        m.tube([(s * 0.66, 1.3, 3.9), (s * 0.62, 5.0, 3.9)], 0.06, PAINT, 4)
    for t in (0.3, 0.55, 0.8, 1.0):
        x = 0.8 - 0.38 * t
        m.tube([(-x, 0.1 + 3.2 * t, 1.0 + 7.6 * t), (x, 0.1 + 3.2 * t, 1.0 + 7.6 * t)], 0.06, PAINT, 4)
    m.tube([(-0.5, 3.35, 8.65), (0.5, 3.35, 8.65)], 0.2, STEEL, 10)
    for k in range(4):
        m.box(0, 5.3 + 0.62 * k, 1.01, 2.3, 0.54, 2.3, WEIGHT)
    for y, r in ((1.4, 0.42), (3.0, 0.5)):
        m.tube([(-0.6, y, 1.6), (0.6, y, 1.6)], r, STEEL, 14)
        m.pair(0.68, y, 1.0, 0.1, 0.8, 0.95, TRIM)
        m.box(-0.95, y, 1.05, 0.4, 0.6, 0.6, GREY)
    cab(m, 1.85, -1.7, 0.55)
    m.box(1.3, -0.9, 0.66, 0.9, 1.6, 0.14, PAINT)
    rails(m, [(1.22, 0.0, 1.0), (1.22, 7.3, 1.0), (-1.22, 7.3, 1.0), (-1.22, -1.5, 1.0)])
    if m.fine:
        m.box(0, 3.35, 8.85, 0.14, 0.14, 0.26, AMBER)
        for s in (-1, 1):
            m.box(s * 1.18, 6.2, 1.3, 0.05, 2.2, 1.2, BAND)


def crane_boom(m):
    """A square boom of 34 m that ends in a point, hinged at zero, in two colours."""
    long, half = 34.0, 0.62
    size = lambda t: half * min(1.0, 0.35 + t / 0.1 * 0.65, 0.4 + (1 - t) / 0.16 * 0.6)
    corner = lambda sx, sz: lambda t: (sx * max(size(t), 0.5 if t < 0.05 else 0.0), -long * t, half + 0.02 + sz * size(t))
    chords = [corner(*c) for c in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    tone = lambda t: BAND if int(t * 7) % 2 else PAINT
    stops = sorted({0.0, 0.1, 0.84, 1.0, *(k / 7 for k in range(1, 7))})
    for c in chords:
        for a, b in zip(stops, stops[1:]):
            m.tube([c(a), c(b)], 0.075, tone((a + b) / 2), 4)
    lattice(m, chords, 21, ((0, 1, False), (1, 2, False), (2, 3, False), (3, 0, False)), 0.036, tone, ((0, 1), (2, 3)))
    # The wheels at the end, over which the ropes run down.
    m.box(0, -long, half - 0.25, 0.6, 0.5, 0.5, PAINT)
    m.tube([(-0.2, -long - 0.15, half + 0.02), (0.2, -long - 0.15, half + 0.02)], 0.34, STEEL, 12)
    if m.fine:
        m.box(0, -long - 0.1, half + 0.4, 0.14, 0.14, 0.24, AMBER)
        m.box(0, -long * 0.5, half - 0.45, 0.4, long * 0.8, 0.03, MESH)


def crane_runner(m):
    """What runs out along the jib and lets the ropes down. Its wheels are on the
    chords, 0.55 m above its lowest point."""
    m.box(0, 0, 0.1, 1.5, 1.2, 0.14, BAND)
    for y in (-0.45, 0.45):
        for s in (-1, 1):
            m.box(s * 0.72, y, 0.2, 0.08, 0.2, 0.45, BAND)
            m.tube([(s * 0.55, y, 0.62), (s * 0.7, y, 0.62)], 0.12, STEEL, 8)
        m.tube([(-0.2, y * 0.7, 0.12), (0.2, y * 0.7, 0.12)], 0.12, STEEL, 8)


def crane_hook(m):
    """The block with its hook. The ropes end at 1.15 m, and loads hang from zero."""
    amber = Finish("matte", 0xE8B62E)
    m.box(0, 0, 0.42, 0.34, 0.62, 0.66, amber, taper=0.05)
    if not m.fine:
        m.box(0, 0, 0.0, 0.1, 0.24, 0.42, STEEL)
        return
    for x in (-0.12, 0.12):
        m.tube([(x - 0.04, 0, 0.98), (x + 0.04, 0, 0.98)], 0.22, STEEL, 12)
    for k in range(3):
        m.box(0, 0, 0.5 + 0.18 * k, 0.36, 0.64, 0.08, BLACK)
    m.tube([(0, 0, 0.44), (0, 0, 0.3), (0, 0.14, 0.16), (0, 0.1, 0.02), (0, -0.04, -0.0 + 0.03), (0, -0.14, 0.1)], [0.06, 0.06, 0.055, 0.05, 0.045, 0.02], STEEL, 6)


def crane_line(m):
    """Four metres of the two ropes of a tower crane. As many as it takes hang one over
    another, or hold up a boom."""
    for x in (-0.12, 0.12):
        m.tube([(x, 0, 0), (x, 0, 4.0)], 0.022, BLACK, 4)


def slings(m, points, top):
    for p in points:
        m.tube([p, (0, 0, top)], 0.016, BLACK, 3)


def load_rebar(m):
    """Bars for concrete in two slings."""
    for k in range(9 if m.fine else 3):
        a = 2 * math.pi * k / 8
        r = 0.0 if k == 8 else 0.13
        m.tube([(r * math.cos(a), -3.0 + 0.1 * (k % 3), 0.2 + r * math.sin(a)), (r * math.cos(a), 3.0 - 0.1 * (k % 2), 0.2 + r * math.sin(a))], 0.05 if m.fine else 0.1, RUST, 4)
    slings(m, [(0, -1.5, 0.3), (0, 1.5, 0.3)], 2.0)


def load_skip(m):
    """A bucket of concrete."""
    steps = 14 if m.fine else 6
    m.lathe((0, 0, 0), (0, 0, 1), [(0.16, 0.02), (0.2, 0.3), (0.62, 0.85), (0.62, 1.5), (0.57, 1.5), (0.57, 1.36)], Finish("matte", 0xE8B62E), steps)
    m.disc((0, 0, 1.36), (0, 0, 1), 0.57, CONCRETE, steps)
    m.disc((0, 0, 0.02), (0, 0, -1), 0.16, SHADE, steps)
    for a in range(3):
        x, y = 0.6 * math.cos(2.1 * a), 0.6 * math.sin(2.1 * a)
        m.tube([(x, y, 1.45), (0, 0, 2.5)], 0.018, BLACK, 3)


def load_girder(m):
    """A steel beam for the next floor."""
    for z in (0.0, 0.41):
        m.box(0, 0, z, 0.3, 6.4, 0.04, RUST)
    m.box(0, 0, 0.04, 0.04, 6.4, 0.37, RUST)
    slings(m, [(0, -1.7, 0.45), (0, 1.7, 0.45)], 2.3)


def load_room(m):
    """A whole room from a factory in its wrap, under a frame that lifts it."""
    m.box(0, 0, 0, 2.86, 5.6, 3.0, WRAP)
    for z in (0.0, 2.84):
        m.pair(1.445, 0, z, 0.04, 5.68, 0.14, Finish("matte", 0x9FB2BC))
        for y in (-2.82, 2.82):
            m.box(0, y, z, 2.86, 0.04, 0.14, Finish("matte", 0x9FB2BC))
    for s in (-1, 1):
        m.box(s * 1.44, 0.3, 0.95, 0.04, 1.8, 1.4, FILM)
        m.box(0, s * 2.8, 0.9, 1.5, 0.04, 1.6, FILM)
    if m.fine:
        for z in (0.6, 2.4):
            m.box(0, 0, z, 2.88, 5.62, 0.05, FILM)
    corners = [(x, y, 3.0) for x in (-1.35, 1.35) for y in (-2.6, 2.6)]
    for x, y, z in corners:
        m.tube([(x, y, z), (x, y, z + 0.9)], 0.02, BLACK, 3)
    for x in (-1.35, 1.35):
        m.box(x, 0, 3.9, 0.14, 5.4, 0.16, Finish("matte", 0xE8B62E))
    for y in (-2.6, 2.6):
        m.box(0, y, 3.9, 2.8, 0.14, 0.16, Finish("matte", 0xE8B62E))
    slings(m, [(x, y, 4.05) for x, y, _ in corners], 6.2)


def opening(m, wide, long):
    """Where loads come up through the floor: a dark opening in a striped rim, with
    a rail round it."""
    w, d = wide / 2, long / 2
    m.box(0, 0, 0, wide, long, 0.03, BLACK)
    # Boards below, as far as light reaches.
    count = round(long / 0.55)
    for k in range(count if m.fine else 0):
        m.box(0, (k + 0.5) / count * long - d, 0.03, wide - 0.3, 0.05, 0.004, SHADE)
    parts = round(long / 0.5) if m.fine else 1
    for k in range(parts):
        y = (k + 0.5) / parts * long - d
        m.pair(w - 0.07, y, 0, 0.14, long / parts, 0.16, AMBER if k % 2 == 0 else BLACK)
    for s in (-1, 1):
        m.box(0, s * (d - 0.07), 0, wide, 0.14, 0.161, AMBER)
    ring = [(x, y, 0.16) for x, y in ((-w + 0.07, -d + 0.07), (w - 0.07, -d + 0.07), (w - 0.07, d - 0.07), (-w + 0.07, d - 0.07))]
    rails(m, [*ring, ring[0]])
    if m.fine:
        for y in (-long / 6, long / 6):
            for x in (-w + 0.07, w - 0.07):
                m.tube([(x, y, 0.16), (x, y, 1.16)], 0.03, PAINT, 4)


def site_hatch(m):
    opening(m, 1.7, 6.9)


def site_hatch_wide(m):
    """The same for a whole room."""
    opening(m, 3.4, 6.2)


DESIGNS = [
    crane_saddle, crane_flat, crane_luffer, crane_boom, crane_runner, crane_hook, crane_line,
    load_rebar, load_skip, load_girder, load_room, site_hatch, site_hatch_wide,
]
