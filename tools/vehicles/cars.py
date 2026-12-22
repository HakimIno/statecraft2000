"""Cars, taxis and small one-box vehicles.

Each function models one vehicle on a `Model`, nose toward -Y. A saloon, a
hatchback and an off-roader differ in their lengths, roof lines, lamps and
grilles, not only in their colour. No design copies a maker's badge or name.
"""
import math
from dataclasses import dataclass, field, replace

from shell import (
    ALLOY, AMBER, BAND, BLACK, CHROME, GLASS, GREY, HEAD, PAINT, PLATE, SEAM, SHADE, STEEL, TAIL, TRIM, WHITE,
    Finish, Shell, Wheel, outline, spline,
)


def arch_height(y, wheels, gap):
    """Where a wheel arch cuts the side at `y`, or nothing."""
    out = -1.0
    for w in wheels:
        r = w.radius * gap
        d = abs(y - w.y)
        if d < r:
            out = max(out, w.radius + math.sqrt(r * r - d * d))
    return out


def arch_stops(wheels, gap, fine):
    if not fine:
        return []
    out = []
    for w in wheels:
        r = w.radius * gap
        out += [w.y - r - 0.004, w.y + r + 0.004]
        out += [w.y + (r - 0.002) * math.cos(math.pi * k / 8) for k in range(9)]
    return out


def hull(m, plan, sill, top, side, nose, tail, wheels=(), gap=1.17, finish=PAINT, cap=None, crown=0.03, floor=SHADE, hinge=None):
    """A body from the sill up. `side`, `nose` and `tail` say how far each
    height, as a fraction from 0 to 1, draws in from the plan. Everything in
    front of `hinge` leans back with the nose, as the front pillars of a van do."""
    side, nose, tail = (spline(list(p)) for p in (side, nose, tail))
    fractions = sorted({0.0, 1.0, *hull.levels}) if m.fine else [0.0, 0.42, 0.8, 1.0]
    wide = max(p[0] for p in plan)
    grid = []
    for f in fractions:
        row = []
        for x, y, nx, ny in plan:
            high = top(y)
            z = sill + f * (high - sill)
            if m.fine and x > wide * 0.9:
                z = min(high, max(z, arch_height(y, wheels, gap)))
            at = (z - sill) / (high - sill)
            across, along = side(at), (nose if ny < 0 else tail)(at)
            back = y - ny * along
            if hinge is not None and ny < 0.5:
                back = y + nose(at) * max(0.0, (hinge - y) / (hinge - plan[0][1]))
            row.append((max(0.0, x - nx * across), back, z))
        grid.append(row)
    shell = m.skin(grid, finish, cap=cap or finish, crown=crown, floor=floor)
    if m.fine:
        for w in wheels:
            liner(m, w, wide, gap)
    return shell


hull.levels = (0.12, 0.3, 0.48, 0.64, 0.8, 0.92)


def liner(m, w, half, gap):
    """The dark inside of a wheel arch."""
    r = w.radius * gap - 0.004
    turn = [math.pi * k / 8 for k in range(9)]
    arc = [(w.y + r * math.cos(a), w.radius + r * math.sin(a)) for a in turn]
    arc = [(arc[0][0], 0.16), *arc, (arc[-1][0], 0.16)]
    inner = half - 0.36
    for s in (1, -1):
        points = [(s * (half - 0.03), y, z) for y, z in arc] + [(s * inner, y, z) for y, z in arc]
        count = len(arc)
        faces = [(k, k + 1, count + k + 1, count + k) for k in range(count - 1)]
        m.mesh(points, faces, SHADE)
        m.quad([(s * inner, y, z) for y, z in arc], SHADE, solid=True)


def flare(m, shell, w, gap, finish=TRIM, width=0.055):
    """A plastic lip round a wheel arch."""
    if not m.fine:
        return
    r = w.radius * gap
    for s in (1, -1):
        points = []
        for k in range(11):
            a = math.pi * (-0.06 + 1.12 * k / 10)
            for q in (r - 0.004, r + width):
                y, z = w.y + q * math.cos(a), max(0.2, w.radius + q * math.sin(a))
                u = shell.side(y)
                x = shell.at(u, shell.level(u, z)).x
                points.append((s * (x + 0.012), y, z))
        m.mesh(points, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(10)], finish, True, solid=False)


# How the side of a car curves: in at the sill, fullest below the windows.
BODY_SIDE = [(0, 0.075), (0.12, 0.03), (0.3, 0.012), (0.64, 0.0), (0.8, 0.012), (0.92, 0.045), (1, 0.10)]
SLAB_SIDE = [(0, 0.05), (0.12, 0.012), (0.64, 0.0), (0.92, 0.02), (1, 0.06)]


@dataclass(frozen=True)
class Spec:
    """A car with a bonnet. Lengths in metres. `y` runs from the nose at 0."""

    length: float = 4.55
    width: float = 1.72
    height: float = 1.46
    axles: tuple = (0.88, 3.53)
    radius: float = 0.31
    sill: float = 0.2
    # The top of the body: from the nose over the bonnet and belt to the tail.
    top: tuple = ((0, 0.70), (0.35, 0.80), (1.25, 0.94), (3.6, 0.99), (4.3, 0.98), (4.55, 0.93))
    # Where the cabin meets the body, and the roof above it.
    base: tuple = (1.18, 3.98)
    roof: tuple = (1.98, 3.22)
    narrow: float = 0.24
    # Side windows between these places, measured at half height.
    windows: tuple = ((1.72, 2.58), (2.64, 3.36))
    nose: tuple = ((0, 0.05), (0.3, 0.0), (0.6, 0.02), (0.85, 0.10), (1, 0.24))
    tail: tuple = ((0, 0.06), (0.3, 0.0), (0.6, 0.02), (0.88, 0.05), (1, 0.14))
    corner: tuple = (0.10, 0.42, 0.42)
    back: tuple = (0.07, 0.26, 0.26)
    side: tuple = tuple(BODY_SIDE)
    grille: str = "bar"
    lamps: str = "sweep"
    tails: str = "block"
    wheel: str = "alloy"
    doors: tuple = (1.62, 2.61, 3.50)
    gap: float = 1.17
    clad: bool = False
    rails: bool = False
    chrome: bool = False
    spoiler: bool = False
    # A second colour below this height.
    lower: float = 0.0
    flat: bool = False
    extra: dict = field(default_factory=dict)


def car(m, c):
    """Build a car and give back its body, its cabin and a map from its own
    lengths to the model's."""
    middle = c.length / 2
    at = lambda y: y - middle
    half = c.width / 2
    wheels = [Wheel(at(y), c.radius, half - 0.115, 0.2, c.wheel) for y in c.axles]
    top = spline([(at(y), z) for y, z in c.top])
    seams = [at(y) for y in c.doors] + [at(y) for w in c.windows for y in w]
    stops = arch_stops(wheels, c.gap, m.fine) + ([at(y) for y, _ in c.top] + seams if m.fine else [at(y) for y in c.base])
    plan = outline(at(0), at(c.length), half, c.corner, c.back, stops, fine=m.fine, waist=0.025)
    body = hull(m, plan, c.sill, top, c.side, c.nose, c.tail, wheels, c.gap)
    for w in wheels:
        m.wheel(w if m.fine else w._replace(x=half - 0.09))
    m.footing(at(0.25), at(c.length - 0.25), half - 0.12)
    cabin = greenhouse(m, c, at, top)
    faces(m, c, at, body)
    glass(m, c, at, cabin)
    if m.fine:
        details(m, c, at, body, cabin, wheels)
    return body, cabin, at


def greenhouse(m, c, at, top):
    half = c.width / 2
    parts = 7 if m.fine else 3
    low = outline(at(c.base[0]), at(c.base[1]), half - 0.075, (0.16, 0.2, 0.26), (0.10, 0.2, 0.2), parts=parts, fine=m.fine)
    high = outline(at(c.roof[0]), at(c.roof[1]), half - c.narrow, (0.10, 0.18, 0.2), (0.07, 0.18, 0.18), parts=parts, fine=m.fine)
    steps = [(0, 0), (0.35, 0.31), (0.68, 0.63), (0.88, 0.86), (0.96, 0.98), (1.0, 1.12)] if m.fine else [(0, 0), (0.88, 0.86), (1.0, 1.08)]
    length = at(c.roof[1]) - at(c.roof[0])
    grid = []
    for h, g in steps:
        row = []
        for (x, y, _, _), (p, q, _, _) in zip(low, high):
            base = top(y) - 0.035
            # The roof falls a little toward the back.
            t = (q - at(c.roof[0])) / length
            peak = c.height - 0.035 - 0.05 * max(0.0, t - 0.35) ** 2 - 0.03 * max(0.0, 0.2 - t)
            row.append((max(0.0, x + (p - x) * g), y + (q - y) * g, base + (peak - base) * h))
        grid.append(row)
    return m.skin(grid, PAINT, cap=PAINT, crown=0.035)


def glass(m, c, at, cabin):
    foot, head = (0.32, 3.12) if m.fine else (0.12, 0.92)
    # A black surround, then the glass a little smaller.
    screen = cabin.nose(c.width / 2 - c.narrow + 0.03)
    back = cabin.tail(c.width / 2 - c.narrow - 0.02)
    if m.fine:
        m.patch(cabin, (0, screen), (0.2, 3.3), BLACK, 0.004, rows=True)
        m.patch(cabin, (back, cabin.stations - 1), (0.28, 3.2), BLACK, 0.004, rows=True)
    m.patch(cabin, (0, screen - (0.12 if m.fine else 0)), (foot, head + 0.06), GLASS, rows=True)
    m.patch(cabin, (back + (0.12 if m.fine else 0), cabin.stations - 1), (foot + 0.08, head - 0.04), GLASS, rows=True)
    first, final = at(c.windows[0][0]), at(c.windows[-1][1])
    if m.fine:
        m.patch(cabin, (cabin.side(first - 0.03), cabin.side(final + 0.03)), (0.27, 3.16), CHROME if c.chrome else BLACK, 0.004, rows=True)
        for a, b in c.windows:
            m.patch(cabin, (cabin.side(at(a)), cabin.side(at(b))), (0.36, 3.06), GLASS, 0.008, rows=True)
    else:
        m.patch(cabin, (cabin.side(first), cabin.side(final)), (0.12, 0.92), GLASS, rows=True)


def faces(m, c, at, body):
    """Lamps, grille, bumpers and plates."""
    half = c.width / 2
    low, high = c.top[0][1], c.top[-1][1]
    n, t = body.nose, body.tail
    end = body.stations - 1.0
    corner = body.side(at(0.52))
    lamp = c.lamps
    hz = low - 0.045
    if lamp == "sweep":
        m.patch(body, (n(half * 0.52), corner), ((hz - 0.13, hz - 0.03), (hz - 0.02, hz + 0.07)), HEAD)
        if m.fine:
            m.patch(body, (n(half * 0.60), n(half * 0.74)), (hz - 0.10, hz - 0.03), CHROME, 0.011)
            m.patch(body, (corner - 0.9, corner), ((hz - 0.05, hz - 0.03), (hz + 0.03, hz + 0.07)), AMBER, 0.011)
    elif lamp == "slim":
        m.patch(body, (n(half * 0.42), corner), ((hz - 0.09, hz - 0.02), (hz - 0.01, hz + 0.055)), HEAD)
        if m.fine:
            m.patch(body, (n(half * 0.42), corner), ((hz - 0.105, hz - 0.035), (hz - 0.09, hz - 0.02)), BLACK, 0.009)
    elif lamp == "square":
        edge = n(half * 0.97)
        m.patch(body, (n(half * 0.56), edge), (hz - 0.16, hz), HEAD)
        if m.fine:
            m.patch(body, (edge, corner - 0.3), (hz - 0.16, hz), AMBER)
    elif lamp == "round":
        for s in (1, -1):
            u = n(half * 0.68)
            p = body.at(u, body.level(u, hz - 0.09))
            m.lathe((s * p.x, p.y + 0.03, p.z), (s * 0.12, -1, 0.1), [(0.115, 0), (0.115, 0.045), (0.09, 0.055)], CHROME, 14 if m.fine else 6, solid=False)
            m.disc((s * (p.x + 0.006), p.y - 0.02, p.z + 0.004), (s * 0.12, -1, 0.1), 0.098, HEAD, 14 if m.fine else 6)
    # Grille.
    inner = {"sweep": 0.50, "slim": 0.40, "square": 0.54, "round": 0.46}[lamp] * half
    if c.grille == "bar":
        m.patch(body, (0, n(inner)), (hz - 0.115, hz - 0.015), BLACK)
        if m.fine:
            m.patch(body, (0, n(inner)), (hz - 0.072, hz - 0.052), CHROME, 0.012)
    elif c.grille == "tall":
        m.patch(body, (0, n(half * 0.36)), (hz - 0.21, hz + 0.0), CHROME)
        m.patch(body, (0, n(half * 0.33)), (hz - 0.195, hz - 0.015), BLACK, 0.012)
        if m.fine:
            for k in range(1, 5):
                z = hz - 0.195 + 0.036 * k
                m.patch(body, (0, n(half * 0.33)), (z - 0.006, z + 0.006), CHROME, 0.016)
    elif c.grille == "slots":
        m.patch(body, (0, n(inner)), (hz - 0.17, hz - 0.01), BLACK)
        if m.fine:
            for k in range(4):
                a = inner * (0.09 + 0.25 * k)
                m.patch(body, (n(a), n(a + inner * 0.07)), (hz - 0.165, hz - 0.015), CHROME, 0.012)
    elif c.grille == "mouth":
        m.patch(body, (0, n(half * 0.52)), (c.sill + 0.09, hz - 0.10), BLACK)
        if m.fine:
            m.patch(body, (0, n(half * 0.5)), (c.sill + 0.27, c.sill + 0.29), GREY, 0.011)
    if m.fine:
        # Lower intake and fog lamps.
        if c.grille != "mouth":
            m.patch(body, (0, n(half * 0.60)), (c.sill + 0.06, c.sill + 0.17), BLACK)
        m.patch(body, (n(half * 0.70), n(half * 0.88)), (c.sill + 0.07, c.sill + 0.15), BLACK)
        m.patch(body, (n(half * 0.74), n(half * 0.84)), (c.sill + 0.09, c.sill + 0.135), HEAD, 0.011)
        m.patch(body, (0, n(0.24)), (c.sill + 0.19, c.sill + 0.29), PLATE, 0.018)
    # Tail lamps.
    tz = high - 0.07
    wrap = body.side(at(c.length - 0.34))
    if c.tails == "block":
        m.patch(body, (wrap, t(half * 0.52)), (tz - 0.17, tz), TAIL)
        if m.fine:
            m.patch(body, (t(half * 0.78), t(half * 0.56)), (tz - 0.10, tz - 0.05), WHITE, 0.012)
    elif c.tails == "strip":
        m.patch(body, (wrap, end), (tz - 0.10, tz - 0.01), TAIL)
        if m.fine:
            m.patch(body, (t(half * 0.42), end), (tz - 0.085, tz - 0.055), CHROME, 0.012)
    elif c.tails == "tall":
        m.patch(body, (body.side(at(c.length - 0.26)), t(half * 0.76)), (tz - 0.34, tz + 0.02), TAIL)
        if m.fine:
            m.patch(body, (body.side(at(c.length - 0.26)), t(half * 0.76)), (tz - 0.27, tz - 0.21), AMBER, 0.012)
    elif c.tails == "round":
        for s in (1, -1):
            for x in (0.70, 0.46) if m.fine else (0.6,):
                u = t(half * x)
                p = body.at(u, body.level(u, tz - 0.10))
                m.disc((s * p.x, p.y + 0.014, p.z), (0, 1, 0.05), 0.072, TAIL, 12 if m.fine else 6)
    if m.fine:
        m.patch(body, (t(0.25), end), (tz - 0.20, tz - 0.09) if c.tails not in ("strip", "tall") else (c.sill + 0.28, c.sill + 0.39), PLATE, 0.012)
        m.patch(body, (body.side(at(c.length - 0.30)), end), (c.sill, c.sill + 0.10), TRIM)
    if c.lower:
        ends = (body.side(at(0.30)), body.side(at(c.length - 0.30)))
        m.patch(body, ends if c.flat else (0, end), (c.lower - 0.17 if c.flat else c.sill + 0.02, c.lower), BAND, 0.0035)


def details(m, c, at, body, cabin, wheels):
    half = c.width / 2
    # Doors, handles and a mirror on each side.
    for y in c.doors:
        m.seam(body, at(y), (c.sill + 0.07, 2.0))
    for y in c.doors[1:]:
        z = c.top[2][1] - 0.11
        m.patch(body, (body.side(at(y - 0.27)), body.side(at(y - 0.10))), (z, z + 0.026), CHROME if c.chrome else PAINT, 0.022)
    for s in (1, -1):
        z = c.top[2][1] + 0.06
        y = at(c.windows[0][0]) + 0.02
        m.ball((s * (half + 0.055), y, z + 0.03), (0.105, 0.055, 0.07), PAINT, 8, 4)
        m.quad([(s * (half + 0.055) + a * 0.08, y + 0.052, z + 0.03 + b * 0.05) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], GLASS)
    # The gap round the bonnet and the boot lid.
    if c.base[1] < c.length - 0.45:
        m.seam(body, at(c.base[1] + 0.02), (c.top[-1][1] - 0.2, 2.0))
    ends = (body.side(at(c.axles[0] + c.radius * c.gap + 0.02)), body.side(at(c.axles[1] - c.radius * c.gap - 0.02)))
    if c.clad:
        for w in wheels:
            flare(m, body, w, c.gap)
        m.patch(body, ends, (c.sill, c.sill + 0.13), TRIM, 0.012)
        m.patch(body, (0, body.side(at(0.40))), (c.sill, c.sill + 0.09), TRIM, 0.012)
    else:
        m.patch(body, ends, (c.sill, c.sill + 0.035), TRIM)
    if c.chrome:
        z = c.sill + 0.2
        m.patch(body, ends, (z, z + 0.022), CHROME, 0.01)
    if c.rails:
        for s in (1, -1):
            x = s * (half - c.narrow - 0.03)
            z = c.height - 0.005
            a, b = at(c.roof[0] + 0.12), at(c.roof[1] - 0.12)
            m.tube([(x, a, z - 0.05), (x, a + 0.1, z + 0.03), (x, b - 0.1, z + 0.015), (x, b, z - 0.07)], 0.017, STEEL, 4)
    if c.spoiler:
        y = at(c.roof[1])
        m.box(0, y + 0.06, c.height - 0.115, 2 * (half - c.narrow) - 0.1, 0.24, 0.025, PAINT)
    else:
        y = at(c.roof[1] - 0.1)
        m.tube([(0, y, c.height - 0.06), (0, y + 0.12, c.height + 0.12)], 0.008, BLACK, 3)


def lantern(m, y, z, finish=Finish("lamp", 0xF2E7B0), w=0.42):
    """A taxi's roof lamp."""
    m.box(0, y, z - 0.03, w, 0.17, 0.055, BLACK)
    m.box(0, y, z + 0.02, w - 0.04, 0.13, 0.12, finish, taper=0.025)


# Private cars


SEDAN = Spec()


def sedan(m):
    """A family saloon with three boxes."""
    car(m, SEDAN)


def executive(m):
    """A long black saloon with chrome round its windows."""
    car(m, replace(
        SEDAN, length=4.95, width=1.84, height=1.47, axles=(0.90, 3.80), radius=0.335,
        top=((0, 0.76), (0.3, 0.86), (1.45, 0.98), (3.9, 1.03), (4.7, 1.02), (4.95, 0.96)),
        base=(1.40, 4.40), roof=(2.22, 3.55), windows=((1.95, 2.86), (2.92, 3.74)), doors=(1.86, 2.89, 3.88),
        grille="tall", lamps="slim", tails="strip", wheel="multi", chrome=True,
    ))


def hatch(m):
    """A small five-door hatchback."""
    car(m, replace(
        SEDAN, length=3.95, width=1.69, height=1.50, axles=(0.78, 3.26), radius=0.30,
        top=((0, 0.70), (0.3, 0.82), (1.0, 0.97), (3.2, 1.03), (3.95, 1.02)),
        base=(0.92, 3.86), roof=(1.74, 3.52), windows=((1.42, 2.26), (2.32, 3.10)), doors=(1.34, 2.29, 3.14),
        tail=((0, 0.05), (0.3, 0.0), (0.7, 0.02), (1, 0.05)), back=(0.10, 0.30, 0.26),
        grille="bar", lamps="sweep", tails="tall", spoiler=True,
    ))


def wagon(m):
    """An estate car with a long flat roof and rails."""
    car(m, replace(
        SEDAN, length=4.65, width=1.75, height=1.50, axles=(0.88, 3.56), radius=0.315,
        top=((0, 0.71), (0.35, 0.82), (1.25, 0.95), (3.6, 1.0), (4.65, 0.99)),
        base=(1.18, 4.58), roof=(1.98, 4.20), windows=((1.70, 2.56), (2.62, 3.44), (3.52, 4.14)), doors=(1.62, 2.59, 3.48),
        tail=((0, 0.05), (0.3, 0.0), (0.7, 0.02), (1, 0.06)), back=(0.08, 0.24, 0.24),
        grille="bar", lamps="slim", tails="tall", wheel="multi", rails=True,
    ))


def crossover(m):
    """A small, tall car with black lips round its wheels."""
    car(m, replace(
        SEDAN, length=4.30, width=1.80, height=1.63, axles=(0.86, 3.47), radius=0.345, sill=0.25,
        top=((0, 0.84), (0.3, 0.95), (1.1, 1.07), (3.4, 1.15), (4.3, 1.13)),
        base=(1.02, 4.20), roof=(1.82, 3.76), windows=((1.54, 2.42), (2.48, 3.34)), doors=(1.46, 2.45, 3.36),
        tail=((0, 0.05), (0.35, 0.0), (0.7, 0.03), (1, 0.08)), back=(0.11, 0.32, 0.30),
        grille="mouth", lamps="slim", tails="block", wheel="alloy", clad=True, rails=True, spoiler=True,
    ))


def suv(m):
    """A big square off-roader with its spare wheel on the back."""
    c = replace(
        SEDAN, length=4.70, width=1.89, height=1.84, axles=(0.88, 3.62), radius=0.385, sill=0.32,
        top=((0, 1.02), (0.2, 1.08), (1.25, 1.14), (3.8, 1.17), (4.7, 1.17)),
        base=(1.20, 4.66), roof=(1.70, 4.52), narrow=0.19, windows=((1.62, 2.50), (2.57, 3.42), (3.52, 4.42)), doors=(1.52, 2.53, 3.46),
        nose=((0, 0.04), (0.3, 0.0), (0.8, 0.02), (1, 0.10)), tail=((0, 0.04), (0.3, 0.0), (1, 0.03)),
        corner=(0.05, 0.22, 0.20), back=(0.03, 0.16, 0.14), side=tuple(SLAB_SIDE),
        grille="slots", lamps="round", tails="tall", wheel="alloy", clad=True, rails=True,
    )
    _, _, at = car(m, c)
    y = at(c.length)
    m.lathe((0, y - 0.02, 0.98), (0, 1, 0), [(0.36, 0), (0.37, 0.05), (0.36, 0.19), (0.30, 0.2)], BLACK, 16 if m.fine else 8)
    m.disc((0, y + 0.185, 0.98), (0, 1, 0), 0.30, PAINT, 16 if m.fine else 8)


def mpv(m):
    """A family van with a short nose and three rows of seats."""
    car(m, replace(
        SEDAN, length=4.75, width=1.78, height=1.86, axles=(0.90, 3.76), radius=0.325, sill=0.2,
        top=((0, 0.80), (0.3, 0.92), (0.95, 1.08), (3.8, 1.12), (4.75, 1.12)),
        base=(0.80, 4.70), roof=(1.78, 4.50), narrow=0.20, windows=((1.40, 2.22), (2.28, 3.40), (3.48, 4.44)), doors=(1.32, 2.25, 3.44),
        nose=((0, 0.05), (0.3, 0.0), (0.7, 0.04), (1, 0.20)), tail=((0, 0.05), (0.3, 0.0), (1, 0.03)),
        corner=(0.12, 0.40, 0.34), back=(0.05, 0.20, 0.18), side=tuple(SLAB_SIDE),
        grille="tall", lamps="square", tails="tall", wheel="multi", chrome=True, spoiler=True,
    ))


def coupe(m):
    """A low sports car with two doors and a wing."""
    c = replace(
        SEDAN, length=4.38, width=1.82, height=1.27, axles=(0.92, 3.46), radius=0.325, sill=0.15,
        top=((0, 0.60), (0.4, 0.72), (1.45, 0.84), (3.3, 0.90), (4.1, 0.92), (4.38, 0.88)),
        base=(1.42, 4.02), roof=(2.28, 2.98), narrow=0.28, windows=((2.02, 2.92), (2.98, 3.34)), doors=(1.80, 2.96),
        nose=((0, 0.02), (0.3, 0.0), (0.6, 0.06), (0.85, 0.18), (1, 0.34)),
        corner=(0.16, 0.50, 0.52), back=(0.10, 0.34, 0.30),
        grille="mouth", lamps="slim", tails="round", wheel="alloy",
    )
    _, _, at = car(m, c)
    half = c.width / 2
    m.pair(half * 0.62, at(4.14), 0.86, 0.04, 0.12, 0.17, PAINT)
    m.box(0, at(4.16), 1.02, half * 1.55, 0.24, 0.03, PAINT)


def pickup(m):
    """A four-door pickup truck with an open bed."""
    c = replace(
        SEDAN, length=5.20, width=1.84, height=1.77, axles=(0.90, 3.98), radius=0.37, sill=0.36,
        top=((0, 0.98), (0.25, 1.07), (1.35, 1.14), (3.34, 1.16), (5.2, 1.16)),
        base=(1.30, 3.42), roof=(1.98, 3.22), narrow=0.21, windows=((1.84, 2.52), (2.58, 3.16)), doors=(1.72, 2.55, 3.28),
        nose=((0, 0.04), (0.3, 0.0), (0.8, 0.04), (1, 0.14)), tail=((0, 0.04), (0.3, 0.0), (1, 0.02)),
        corner=(0.07, 0.28, 0.26), back=(0.0, 0.08, 0.08), side=tuple(SLAB_SIDE),
        grille="slots", lamps="square", tails="tall", wheel="alloy", clad=True,
    )
    _, _, at = car(m, c)
    # The bed is a dark tray sunk into the body, with a bar behind the cab.
    half = c.width / 2
    bed(m, (at(3.56), at(5.10)), half - 0.13, 1.175, 0.02, BLACK)
    if m.fine:
        for s in (1, -1):
            m.box(s * (half - 0.09), at(4.33), 1.155, 0.05, 1.6, 0.035, TRIM)
        x = half - 0.14
        m.tube([(-x, at(3.62), 1.16), (-x + 0.08, at(3.62), 1.66), (x - 0.08, at(3.62), 1.66), (x, at(3.62), 1.16)], 0.03, STEEL, 5)


def bed(m, ys, half, z, lift, finish):
    a, b = ys
    m.quad([(-half, a, z + lift), (half, a, z + lift), (half, b, z + lift), (-half, b, z + lift)], finish)


# One-box vehicles


def onebox(m, length, width, height, axles, nose, side=None, belt=1.0, sill=0.2, radius=0.28, corner=(0.06, 0.20, 0.18), back=(0.03, 0.14, 0.12), stops=(), wheel="steel", gap=1.16, roof=0.09, finish=PAINT, top=None, cap=None, hinge=None):
    """A van's or a bus's body, whose side runs straight up to its roof.
    Gives back the shell and a map from its own lengths to the model's."""
    middle, half = length / 2, width / 2
    at = lambda y: y - middle
    wheels = [Wheel(at(y), radius, half - 0.115, 0.17 if radius < 0.3 else 0.21, wheel) for y in axles]
    places = arch_stops(wheels, gap, m.fine) + [at(y) for y in stops]
    plan = outline(at(0), at(length), half, corner, back, places, fine=m.fine)
    side = side or [(0, 0.03), (0.08, 0.0), (0.5, 0.0), (0.75, 0.03), (0.92, 0.075), (0.97, 0.115), (1, 0.115 + roof)]
    tail = [(0, 0.03), (0.08, 0), (0.55, 0.01), (0.9, 0.05), (0.96, 0.08), (1, 0.08 + roof)]
    levels = hull.levels
    hull.levels = tuple(f for f, _ in side) + tuple(f for f, _ in nose)
    shell = hull(m, plan, sill, top or (lambda y: height - 0.03), side, nose, tail, wheels, gap, finish, cap=cap, crown=0.03, hinge=at(hinge or min(2.2, length * 0.55)))
    hull.levels = levels
    for w in wheels:
        m.wheel(w if m.fine else w._replace(x=half - w.width / 2 + 0.01))
    m.footing(at(0.15), at(length - 0.15), half - 0.08)
    return shell, at


def panes(m, shell, at, spans, z, sides=(1, -1), finish=GLASS, edge=BLACK):
    """Side windows between these places."""
    for a, b in spans:
        if m.fine and edge:
            m.patch(shell, (shell.side(at(a) - 0.02), shell.side(at(b) + 0.02)), (z[0] - 0.02, z[1] + 0.02), edge, 0.004, sides)
        m.patch(shell, (shell.side(at(a)), shell.side(at(b))), z, finish, 0.008, sides)


def small_face(m, shell, half, sill, lamp, screen, plate=True, round_=False, grille=True):
    """The nose of a small van: windscreen, lamps, grille and plate."""
    n = shell.nose
    if m.fine:
        m.patch(shell, (0, n(half * 0.93)), (screen[0] - 0.03, screen[1] + 0.03), BLACK, 0.004)
        m.tube([(0.1, shell.at(0, shell.level(0, screen[0])).y - 0.03, screen[0] + 0.02), (0.42, shell.at(0, shell.level(0, screen[0] + 0.3)).y - 0.02, screen[0] + 0.22)], 0.008, BLACK, 3)
    m.patch(shell, (0, n(half * 0.90)), screen, GLASS)
    if round_:
        for s in (1, -1):
            u = n(half * 0.70)
            p = shell.at(u, shell.level(u, lamp))
            m.disc((s * p.x, p.y - 0.018, p.z), (s * 0.1, -1, 0), 0.10, CHROME, 14 if m.fine else 6)
            m.disc((s * p.x, p.y - 0.024, p.z), (s * 0.1, -1, 0), 0.085, HEAD, 14 if m.fine else 6)
    else:
        m.patch(shell, (n(half * 0.58), n(half * 0.93)), (lamp - 0.075, lamp + 0.075), HEAD)
    if m.fine:
        if grille:
            m.patch(shell, (0, n(half * 0.52)), (lamp - 0.045, lamp + 0.045), BLACK)
        m.patch(shell, (0, n(half * 0.8)), (sill + 0.03, sill + 0.09), BLACK)
        if plate:
            m.patch(shell, (0, n(0.17)), (sill + 0.11, sill + 0.21), PLATE, 0.012)
        m.patch(shell, (n(half * 0.76), n(half * 0.92)), (sill + 0.10, sill + 0.15), AMBER)


def small_tail(m, shell, half, sill, window, lamp, plate=0.3):
    t, end = shell.tail, shell.stations - 1.0
    if m.fine:
        m.patch(shell, (t(half * 0.86), end), (window[0] - 0.02, window[1] + 0.02), BLACK, 0.004)
    m.patch(shell, (t(half * 0.83), end), window, GLASS)
    m.patch(shell, (t(half * 0.97), t(half * 0.80)), lamp, TAIL)
    if m.fine:
        a, b = lamp
        m.patch(shell, (t(half * 0.97), t(half * 0.80)), (a + (b - a) * 0.36, a + (b - a) * 0.58), AMBER, 0.012)
        m.patch(shell, (t(0.17), end), (sill + plate, sill + plate + 0.10), PLATE, 0.012)
        m.patch(shell, (t(half * 0.9), end), (sill, sill + 0.09), TRIM)


def mirrors(m, half, y, z, out=0.13, size=(0.07, 0.04, 0.10), finish=BLACK):
    if not m.fine:
        return
    for s in (1, -1):
        m.tube([(s * (half - 0.05), y, z - 0.02), (s * (half + out), y - 0.02, z)], 0.012, BLACK, 3)
        m.box(s * (half + out), y - 0.02, z - size[2] / 2, size[0] * 1.6, size[1] * 1.6, size[2] * 1.6, finish)


def kei(m):
    """A tall, tiny Japanese car, all cabin on small wheels."""
    nose = [(0, 0.02), (0.2, 0.0), (0.42, 0.06), (0.5, 0.40), (0.54, 0.62), (0.95, 0.94), (1, 1.05)]
    shell, at = onebox(m, 3.40, 1.48, 1.78, (0.56, 2.98), nose, radius=0.265, wheel="alloy", stops=(0.9, 1.0, 1.06, 1.86, 1.94, 2.76, 2.84, 3.2), corner=(0.08, 0.26, 0.22), back=(0.03, 0.16, 0.14))
    half = 0.74
    small_face(m, shell, half, 0.2, 0.68, (1.10, 1.64))
    panes(m, shell, at, ((1.06, 1.86), (1.94, 2.76), (2.86, 3.22)), (1.02, 1.55))
    small_tail(m, shell, half, 0.2, (1.05, 1.56), (0.62, 0.98))
    for y in (0.98, 1.90, 2.80):
        m.seam(shell, at(y), (0.27, 1.60))
    mirrors(m, half, at(1.02), 1.08, 0.08, (0.07, 0.04, 0.07), PAINT)


def microvan(m):
    """A Chinese bread van: narrow, flat-sided and always full."""
    nose = [(0, 0.03), (0.2, 0.0), (0.45, 0.05), (0.52, 0.12), (0.92, 0.46), (0.97, 0.53), (1, 0.66)]
    shell, at = onebox(m, 3.75, 1.56, 1.86, (0.62, 3.02), nose, radius=0.275, stops=(0.8, 1.42, 1.52, 2.50, 2.60, 3.48))
    half = 0.78
    small_face(m, shell, half, 0.2, 0.72, (1.08, 1.68))
    panes(m, shell, at, ((0.72, 1.40), (1.52, 2.50), (2.60, 3.50)), (1.06, 1.58))
    small_tail(m, shell, half, 0.2, (1.10, 1.60), (0.70, 1.02))
    for y in (0.62, 1.46, 2.55):
        m.seam(shell, at(y), (0.27, 1.62))
    if m.fine:
        m.patch(shell, (shell.side(at(1.5)), shell.side(at(3.5))), (0.98, 1.0), SEAM)
    mirrors(m, half, at(0.62), 1.14)


def van(m):
    """A panel van for deliveries, with no windows behind the driver."""
    nose = [(0, 0.03), (0.15, 0.0), (0.35, 0.04), (0.44, 0.22), (0.5, 0.38), (0.93, 0.98), (0.97, 1.06), (1, 1.2)]
    shell, at = onebox(m, 4.95, 1.84, 2.10, (0.86, 3.72), nose, radius=0.33, stops=(1.1, 1.2, 1.86, 1.95, 3.3, 4.7))
    half = 0.92
    small_face(m, shell, half, 0.2, 0.80, (1.18, 1.90))
    panes(m, shell, at, ((1.12, 1.88),), (1.16, 1.78))
    small_tail(m, shell, half, 0.2, (1.25, 1.75), (0.80, 1.22), 0.42)
    m.patch(shell, (shell.side(at(1.96)), shell.side(at(4.86))), (0.86, 1.06), BAND)
    for y in (1.0, 1.92, 3.10):
        m.seam(shell, at(y), (0.27, 1.92))
    if m.fine:
        m.patch(shell, (shell.side(at(3.12)), shell.side(at(4.8))), (1.10, 1.12), SEAM)
        m.patch(shell, (shell.tail(0.01), shell.stations - 1.0), (0.32, 1.9), SEAM, 0.01)
    mirrors(m, half, at(1.0), 1.24, 0.14, (0.08, 0.05, 0.13))


def ambulance(m):
    """A high-roofed van with a light bar and a stripe."""
    nose = [(0, 0.03), (0.12, 0.0), (0.28, 0.04), (0.36, 0.22), (0.41, 0.38), (0.72, 0.94), (0.8, 1.02), (0.95, 1.34), (1, 1.5)]
    shell, at = onebox(m, 5.35, 1.90, 2.48, (0.90, 4.02), nose, radius=0.33, stops=(1.15, 1.25, 1.9, 2.0, 3.3, 5.1))
    half = 0.95
    small_face(m, shell, half, 0.2, 0.82, (1.18, 1.86))
    panes(m, shell, at, ((1.16, 1.90), (2.15, 3.05)), (1.20, 1.80))
    small_tail(m, shell, half, 0.2, (1.25, 1.85), (0.80, 1.20), 0.42)
    m.patch(shell, (shell.side(at(1.0)), shell.stations - 1.0), (0.92, 1.08), BAND)
    first_aid(m, shell, at(3.85), 1.55, 0.26)
    for y in (1.0, 1.96, 3.20):
        m.seam(shell, at(y), (0.27, 1.95))
    beacon(m, at(1.62), 2.36, 1.3)
    m.pair(0.7, at(5.1), 2.40, 0.2, 0.1, 0.09, Finish("lamp", 0xC4161B))
    mirrors(m, half, at(1.0), 1.24, 0.14, (0.08, 0.05, 0.13))


def first_aid(m, shell, y, z, size):
    """The white cross on green of a first aid sign."""
    side = shell.side
    m.patch(shell, (side(y - size), side(y + size)), (z - size, z + size), Finish("matte", 0x1F8A4C))
    a, b = size * 0.74, size * 0.24
    m.patch(shell, (side(y - a), side(y + a)), (z - b, z + b), WHITE, 0.012)
    m.patch(shell, (side(y - b), side(y + b)), (z - a, z + a), WHITE, 0.0125)


def beacon(m, y, z, w, left=0xC4161B, right=0xC4161B):
    """A light bar across a roof."""
    m.box(0, y, z, w, 0.16, 0.05, TRIM)
    for s, colour in ((1, left), (-1, right)):
        m.box(s * w * 0.27, y, z + 0.05, w * 0.42, 0.20, 0.10, Finish("lamp", colour), taper=0.02)
    m.box(0, y, z + 0.05, w * 0.12, 0.18, 0.09, Finish("lamp", 0xF0F0F0))


def minibus(m):
    """A small bus for schools and tours."""
    nose = [(0, 0.03), (0.14, 0.0), (0.32, 0.04), (0.38, 0.12), (0.88, 0.36), (0.95, 0.44), (1, 0.6)]
    shell, at = onebox(m, 6.20, 2.02, 2.62, (1.05, 4.75), nose, radius=0.36, stops=(0.8, 1.5, 1.6, 2.7, 2.8, 3.9, 4.0, 5.1, 5.2, 5.95), wheel="truck")
    half = 1.01
    small_face(m, shell, half, 0.2, 0.86, (1.26, 2.24))
    panes(m, shell, at, ((0.62, 1.45),), (1.24, 2.10))
    panes(m, shell, at, ((1.62, 2.70), (2.80, 3.88), (3.98, 5.02), (5.12, 5.98)), (1.36, 2.10))
    small_tail(m, shell, half, 0.2, (1.40, 2.12), (0.90, 1.25), 0.45)
    m.patch(shell, (shell.side(at(0.35)), shell.stations - 1.0), (1.0, 1.14), BAND)
    m.box(0, at(3.6), 2.60, 1.1, 1.5, 0.14, WHITE, taper=0.08)
    if m.fine:
        door = (shell.side(at(1.55)), shell.side(at(1.56)))
        m.patch(shell, door, (0.3, 2.2), SEAM, 0.01, (-1,))
    mirrors(m, half, at(0.35), 1.72, 0.2, (0.09, 0.05, 0.18))


# Taxis and police


def taxi_japan(m):
    """The square saloon of Japanese cab ranks, with mirrors on its wings."""
    c = replace(
        SEDAN, length=4.60, width=1.70, height=1.51, axles=(0.86, 3.54), radius=0.31,
        top=((0, 0.78), (0.2, 0.86), (1.3, 0.94), (3.7, 0.97), (4.4, 0.97), (4.6, 0.94)),
        base=(1.26, 4.0), roof=(1.80, 3.46), narrow=0.19, windows=((1.68, 2.52), (2.58, 3.44)), doors=(1.58, 2.55, 3.52),
        nose=((0, 0.03), (0.3, 0.0), (0.8, 0.02), (1, 0.08)), tail=((0, 0.03), (0.3, 0.0), (0.88, 0.02), (1, 0.06)),
        corner=(0.04, 0.16, 0.14), back=(0.03, 0.14, 0.12), side=tuple(SLAB_SIDE),
        grille="tall", lamps="square", tails="block", wheel="steel", chrome=True, lower=0.62,
    )
    _, _, at = car(m, c)
    lantern(m, at(2.2), 1.50, w=0.36)
    if m.fine:
        for s in (1, -1):
            m.tube([(s * 0.70, at(0.62), 0.86), (s * 0.76, at(0.60), 1.02)], 0.012, BLACK, 3)
            m.box(s * 0.76, at(0.60), 1.0, 0.13, 0.06, 0.09, CHROME)


def taxi_korea(m):
    """A big smooth saloon with a round lamp on its roof."""
    _, _, at = car(m, replace(
        SEDAN, length=4.80, width=1.83, height=1.47, axles=(0.90, 3.68), radius=0.33,
        top=((0, 0.72), (0.35, 0.83), (1.35, 0.96), (3.8, 1.02), (4.55, 1.01), (4.8, 0.95)),
        base=(1.26, 4.30), roof=(2.10, 3.42), windows=((1.82, 2.70), (2.76, 3.60)), doors=(1.74, 2.73, 3.72),
        grille="tall", lamps="sweep", tails="strip", wheel="multi", chrome=True,
    ))
    m.box(0, at(2.42), 1.45, 0.62, 0.18, 0.05, BLACK)
    m.ball((0, at(2.42), 1.53), (0.27, 0.09, 0.075), Finish("lamp", 0xE9E4CF), 10, 5)


def taxi_china(m):
    """An older saloon in two colours, with a lit box on its roof."""
    _, _, at = car(m, replace(
        SEDAN, length=4.52, width=1.70, height=1.42, axles=(0.86, 3.46), radius=0.30,
        top=((0, 0.70), (0.3, 0.80), (1.25, 0.91), (3.5, 0.95), (4.3, 0.95), (4.52, 0.90)),
        base=(1.20, 3.88), roof=(1.88, 3.10), windows=((1.70, 2.50), (2.56, 3.26)), doors=(1.60, 2.53, 3.40),
        corner=(0.06, 0.26, 0.24), back=(0.05, 0.20, 0.18), grille="bar", lamps="square", tails="block", wheel="steel", lower=0.58,
    ))
    m.box(0, at(2.28), 1.40, 0.66, 0.24, 0.06, BLACK)
    m.box(0, at(2.28), 1.45, 0.62, 0.18, 0.15, Finish("lamp", 0xF3EFDD), taper=0.02)
    m.box(0, at(2.28) - 0.012, 1.49, 0.40, 0.18, 0.05, Finish("lamp", 0xC2261C))


def taxi_singapore(m):
    """A bright saloon with a tall sign that shows whether it is free."""
    _, _, at = car(m, replace(
        SEDAN, length=4.70, width=1.79, height=1.48, axles=(0.88, 3.63), radius=0.32,
        top=((0, 0.74), (0.32, 0.84), (1.30, 0.95), (3.7, 1.00), (4.45, 1.0), (4.7, 0.95)),
        base=(1.22, 4.14), roof=(2.02, 3.36), windows=((1.76, 2.64), (2.70, 3.50)), doors=(1.66, 2.67, 3.62),
        grille="slots", lamps="sweep", tails="block", wheel="multi", lower=0.70, flat=True,
    ))
    m.box(0, at(2.36), 1.46, 0.52, 0.20, 0.05, BLACK)
    m.box(0, at(2.36), 1.50, 0.44, 0.15, 0.17, Finish("lamp", 0xF4F2E6), taper=0.03)
    m.box(0, at(2.36) - 0.004, 1.56, 0.30, 0.152, 0.05, Finish("lamp", 0x27A04B))


def police(m):
    """A patrol car: two colours and a light bar."""
    _, _, at = car(m, replace(
        SEDAN, length=4.75, width=1.81, height=1.47, axles=(0.90, 3.66), radius=0.33,
        top=((0, 0.73), (0.35, 0.83), (1.35, 0.96), (3.75, 1.01), (4.5, 1.0), (4.75, 0.95)),
        base=(1.26, 4.22), roof=(2.06, 3.40), windows=((1.80, 2.68), (2.74, 3.56)), doors=(1.72, 2.71, 3.68),
        grille="bar", lamps="sweep", tails="block", wheel="steel", lower=0.70,
    ))
    beacon(m, at(2.5), 1.45, 1.1, 0x1E55C8, 0xC4161B)


DESIGNS = [
    sedan, executive, hatch, wagon, crossover, suv, mpv, coupe, pickup,
    kei, microvan, van, ambulance, minibus,
    taxi_japan, taxi_korea, taxi_china, taxi_singapore, police,
]
