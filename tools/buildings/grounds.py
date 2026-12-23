"""Open ground in a town: gardens, courts, car parks, building plots and what
stands along a pavement. Trees, cars and people are only marked: the client puts
its own there. Paths leave a garden in the middle of each side, so the paths of
gardens side by side join up."""
import functools

from details import *

LAWN = Finish("grass", 0x6E8A48)
ROUGH = Finish("grass", 0x8A8A52)
EARTH = Finish("gravel", 0x8C7355)
SAND = Finish("gravel", 0xD9C79C)
TAR = Finish("asphalt", 0x6B6C6D)
FLAGS = Finish("paving", 0xC2BBAC)
WARM = Finish("paving", 0xC9A98C)
PLASTER = Finish("plaster", 0xEDE8DC)
WATER = Finish("smooth", 0x3E6B66)
LILY = Finish("smooth", 0x5E8F4A)
LINE = Finish("smooth", 0xE9E7DD)
BLUE = Finish("corrugated", 0x3F7DB0)
MESH = Finish("smooth", 0x3F6B57)
LACQUER = Finish("smooth", 0x9C2F26)
ROCK = Finish("cast", 0xA39D90)
GROUND = 0.05
FULL = 16.0


def ground(m, finish, z=GROUND):
    m.slab(rect(0, 0, FULL, FULL), 0, z, finish, finish)
    m.far.append(("roof", 0, 0, FULL, FULL, 0, z + 0.03))


def patch(m, outline, finish, z=GROUND + 0.02):
    """A flat piece of ground on the ground, with a thin edge."""
    m.slab(outline, GROUND - 0.01, z, finish, finish)


def disc(x, y, r, steps=20):
    return [(x + r * math.cos(2 * math.pi * k / steps), y + r * math.sin(2 * math.pi * k / steps)) for k in range(steps)]


def paths(m, finish=FLAGS, w=1.7, middle=2.6):
    """A cross of paths to the middle of every side, round a small square."""
    patch(m, disc(0, 0, middle), finish, GROUND + 0.035)
    for x, y, a, b in ((0, -5, w, 6), (0, 5, w, 6), (-5, 0, 6, w), (5, 0, 6, w)):
        patch(m, rect(x, y, a, b), finish, GROUND + 0.03)


def bench(m, x, y, turn=0.0, z=GROUND, w=1.6):
    """Slats on iron feet. At zero it looks to the front."""
    f = Frame((x, y, z), turn)
    for n in (-0.2, -0.05, 0.1):
        m.bar(f, -w / 2, w / 2, 0.42, 0.46, n, n + 0.12, OAK, back=True)
    for v in (0.58, 0.74):
        m.bar(f, -w / 2, w / 2, v, v + 0.11, -0.3, -0.26, OAK, back=True)
    for u in (-w / 2 + 0.15, w / 2 - 0.15):
        m.bar(f, u - 0.03, u + 0.03, 0, 0.42, -0.24, 0.2, DARK, back=True)
        m.bar(f, u - 0.03, u + 0.03, 0.42, 0.86, -0.32, -0.27, DARK, back=True)


def lamp(m, x, y, z=GROUND, high=3.6):
    m.cylinder(x, y, z, z + 0.3, 0.12, DARK, 8, tip=0.07)
    m.post(x, y, z + 0.3, z + high, 0.07, DARK)
    m.lathe(x, y, [(0, z + high - 0.02), (0.16, z + high), (0.2, z + high + 0.22), (0, z + high + 0.3)], WHITE, 10)
    m.cylinder(x, y, z + high + 0.3, z + high + 0.34, 0.27, DARK, 10)


def bin_(m, x, y, tone, z=GROUND):
    m.box(x, y, z, 0.5, 0.45, 0.85, tone)
    m.box(x, y, z + 0.85, 0.56, 0.52, 0.07, DARK)
    m.box(x, y - 0.235, z + 0.62, 0.3, 0.02, 0.1, BLACK)


def rock(m, x, y, r, z=GROUND, tall=0.8):
    """A weathered stone, half sunk into the ground."""
    m.blob(x, y, z + r * tall * 0.35, r, ROCK, tall, 1)


def flowers(m, x, y, w, d, tones, z=GROUND, high=0.16):
    """A bed with a stone edge, planted in drifts."""
    m.slab(rect(x, y, w, d), z, z + high, GREY_STONE, SOIL)
    step = 0.42
    for i in range(max(1, int(w / step))):
        for j in range(max(1, int(d / step))):
            px, py = x - w / 2 + (i + 0.5) * w / max(1, int(w / step)), y - d / 2 + (j + 0.5) * d / max(1, int(d / step))
            tone = tones[int((i * 0.37 + j * 0.61 + m.random.random() * 0.8)) % len(tones)]
            turn = 360 * m.random.random()
            kind = "fern" if tone in GREENS or tone == PETALS[-1] else "lavender" if tone == PETALS[4] else ("tulips", "daisies")[tones.index(tone) % 2]
            m.plant(kind, px, py, z + high - 0.03, {"daisies": 0.28, "lavender": 0.5}.get(kind, 0.42), 0.34, turn, None if kind == "fern" else tone.colour)


PETALS = [Finish("leaves", c) for c in (0xE8677F, 0xF2C43C, 0xF1EEE6, 0xD9532F, 0x9A6BC0, 0x6F9140)]
GREENS = [Finish("leaves", c) for c in (0x6F9140, 0x5C7F33, 0x8FAF4E, 0x4E7A3A)]
BLADES = [Finish("smooth", c) for c in (0x6E9A3E, 0x5B8534, 0x86AE4C)]


# Gardens behind and between buildings


def court_garden(m):
    """A garden that the houses around share: benches, washing and bicycles."""
    ground(m, LAWN)
    paths(m)
    m.cylinder(0, 0, GROUND, GROUND + 0.42, 1.25, GREY_STONE, 18, top=SOIL)
    m.lathe(0, 0, [(1.05, GROUND + 0.42), (1.35, GROUND + 0.44), (1.35, GROUND + 0.5), (1.05, GROUND + 0.5)], OAK, 18)
    m.mark("tree 6.0 2.1", 0, 0, GROUND + 0.4)
    for x, y, t in ((-2.2, 2.2, 135), (2.2, -2.2, -45), (2.2, 2.2, -135)):
        bench(m, x, y, t)
    for x, y in ((-1.3, -5.4), (1.3, 5.4)):
        lamp(m, x, y)
    # Washing between posts, the way it hangs behind every block.
    for y in (-6.6, -5.0):
        f = Frame((4.7, y, GROUND), 0)
        for u in (-2.2, 2.2):
            m.post(4.7 + u, y, GROUND, GROUND + 1.9, 0.07, STEEL)
        laundry(m, f, -2.1, 2.1, 1.75, 0)
    # A lean-to for bicycles.
    x, y = -4.9, 5.7
    m.slab(rect(x, y, 5.0, 2.4), GROUND, GROUND + 0.04, CONCRETE, CONCRETE)
    for a in (-2.35, 2.35):
        m.post(x + a, y + 1.05, GROUND, GROUND + 2.2, 0.09, STEEL)
        m.post(x + a, y - 1.05, GROUND, GROUND + 1.95, 0.09, STEEL)
    m.face([(x - 2.6, y - 1.4, GROUND + 1.98), (x + 2.6, y - 1.4, GROUND + 1.98), (x + 2.6, y + 1.3, GROUND + 2.28), (x - 2.6, y + 1.3, GROUND + 2.28)], TIN)
    m.face([(x - 2.6, y + 1.3, GROUND + 2.24), (x + 2.6, y + 1.3, GROUND + 2.24), (x + 2.6, y - 1.4, GROUND + 1.94), (x - 2.6, y - 1.4, GROUND + 1.94)], TIN)
    cycles(m, x - 2.0, y - 0.45, 6)
    m.hedge(-4.8, -7.3, 5.4, 0.7, 0.75, GROUND)
    m.hedge(7.3, 4.6, 0.7, 5.6, 0.75, GROUND)
    flowers(m, 4.6, 2.2, 3.2, 1.2, PETALS)
    flowers(m, -4.6, -2.2, 3.2, 1.2, PETALS)
    for x, y, h, r in ((-5.4, -4.9, 6.4, 2.3), (5.2, 5.6, 5.6, 2.0), (-6.0, 2.4, 4.4, 1.6)):
        m.mark(f"tree {h} {r}", x, y, GROUND)
    m.mark("person stand", 1.1, -3.4, GROUND, 160)
    m.mark("person stand", 1.7, -4.3, GROUND, -20)
    m.mark("person stand", 5.4, -5.8, GROUND, 180)


def allotments(m):
    """Beds of vegetables, one for each neighbour who wants one."""
    ground(m, EARTH)
    paths(m, Finish("gravel", 0xC4B79C), 1.5, 1.9)
    # Kinds, how high they are, and the colours of flowers and leaves.
    rows = [("cabbage", 0.26, None, 0x7FA548), ("tulips", 0.4, 0xD8352F, None), ("fern", 0.34, None, 0x8FB04A), ("cabbage", 0.26, None, 0x6A8F6C), ("daisies", 0.3, 0xF0962E, None)]
    k = 0
    for cx in (-4.6, 4.6):
        for cy in (-5.9, -3.0, 3.0, 5.9):
            if (cx, cy) == (4.6, 5.9):
                continue
            w, d = 5.4, 2.1
            m.slab(rect(cx, cy, w, d), GROUND, GROUND + 0.24, WALNUT, SOIL)
            crop, tall, petal, leaf = rows[k % len(rows)]
            if k % 4 == 1:
                # Beans on a row of canes.
                for i in range(7):
                    x = cx - w / 2 + 0.45 + i * 0.75
                    for s in (-1, 1):
                        m.tube([(x, cy + s * 0.55, GROUND + 0.2), (x, cy, GROUND + 1.9)], 0.02, OAK, 4)
                        m.plant("beans", x, cy + s * 0.32, GROUND + 0.2, 1.75, 0.36, 360 * m.random.random(), 0xE4D8EC)
                m.tube([(cx - w / 2 + 0.3, cy, GROUND + 1.88), (cx + w / 2 - 0.3, cy, GROUND + 1.88)], 0.02, OAK, 4)
            else:
                for i in range(9):
                    for j in range(3):
                        m.plant(crop, cx - w / 2 + 0.35 + i * 0.59, cy - 0.62 + j * 0.62, GROUND + 0.2, tall, 0.28 + 0.03 * (k % 3), 360 * m.random.random(), petal, leaf)
            k += 1
    # The shed where the tools are, with a water butt under its gutter.
    body = rect(5.2, 6.1, 3.0, 2.4)
    for i, f in enumerate(edges(body)):
        with m.facade(f, GROUND, 2.2, Finish("wood", 0x8A6A4A)) as wall:
            if i == 0:
                wall.door(-0.6, GROUND, 0.85, 1.85, Finish("wood", 0x4F7A6A))
                wall.window(0.75, 1.0, Window(0.7, 0.7, cols=2, rows=2, sill=None))
    m.gable(5.2, 6.1, 3.0, 2.4, 2.2, 0.8, TIN, Finish("wood", 0x8A6A4A), over=0.25, verge=0.2, thick=0.05)
    m.cylinder(3.2, 5.5, GROUND, GROUND + 0.95, 0.32, Finish("smooth", 0x3B6E8F), 12, top=WATER)
    for x, y in ((2.6, 7.2), (3.0, 7.3)):
        m.box(x, y, GROUND, 0.4, 0.4, 0.35, OAK)
    m.fence([(-7.8, 7.8), (-1.0, 7.8)], 0.9, OAK, 0.35)
    m.fence([(-7.8, -7.8), (-1.0, -7.8)], 0.9, OAK, 0.35)
    m.fence([(1.0, -7.8), (7.8, -7.8)], 0.9, OAK, 0.35)
    m.mark("tree 4.2 1.7", -1.5, 1.6, GROUND)
    m.mark("person stand", 1.2, -4.4, GROUND, -80)
    m.mark("person stand", -1.2, 4.4, GROUND, 80)


def playground(m):
    """Soft ground with a slide, swings and a sandpit."""
    ground(m, LAWN)
    paths(m, WARM)
    red, blue, yellow = (Finish("smooth", c) for c in (0xC8553D, 0x3E7FA8, 0xE9B23C))
    patch(m, rounded(-4.2, 4.2, 6.8, 6.6, 1.6), Finish("smooth", 0xB9694F), GROUND + 0.05)
    patch(m, rounded(4.3, -4.3, 6.4, 6.4, 1.6), Finish("smooth", 0x5B87A0), GROUND + 0.05)
    patch(m, disc(-5.6, 5.8, 0.8), yellow, GROUND + 0.06)
    # The tower with its slide, steps and a peaked roof.
    x, y, deck = -4.6, 4.8, 1.6
    for a in (-0.75, 0.75):
        for b in (-0.75, 0.75):
            m.post(x + a, y + b, GROUND, 3.0, 0.12, blue)
    m.box(x, y, deck - 0.08, 1.6, 1.6, 0.1, yellow)
    m.ring(rect(x, y, 1.7, 1.7), [(0.2, 2.95), (-0.85, 3.8)], red)
    for a in (-0.78, 0.78):
        m.box(x + a, y, deck + 0.05, 0.05, 1.4, 0.65, red)
    for s in (-0.36, 0.36):
        m.tube([(x + s, y - 0.8, deck + 0.35), (x + s, y - 1.2, deck + 0.28), (x + s, y - 3.0, 0.42), (x + s, y - 3.6, 0.36)], 0.05, yellow, 6)
    track = [(y - 0.75, deck + 0.02), (y - 1.2, deck - 0.05), (y - 3.0, 0.24), (y - 3.6, 0.2)]
    for (a, b), (c, d) in zip(track, track[1:]):
        for o in (0, -0.04):
            q = [(x - 0.35, c, d + o), (x + 0.35, c, d + o), (x + 0.35, a, b + o), (x - 0.35, a, b + o)]
            m.face(q if not o else q[::-1], INOX)
    for k in range(5):
        m.box(x, y + 0.95 + 0.24 * (4 - k), GROUND, 0.9, 0.24, (k + 1) * (deck - 0.1) / 5.4, OAK)
    # Swings.
    sx, sy = 4.4, -5.6
    for a in (-2.0, 2.0):
        for b in (-0.8, 0.8):
            m.tube([(sx + a, sy + b, GROUND), (sx + a * 0.93, sy, 2.4)], 0.05, red, 6)
    m.tube([(sx - 1.95, sy, 2.4), (sx + 1.95, sy, 2.4)], 0.05, red, 6)
    for a, lean in ((-0.9, 0.35), (0.9, -0.2)):
        for b in (-0.22, 0.22):
            m.tube([(sx + a + b, sy, 2.38), (sx + a + b, sy + lean, 0.55)], 0.012, STEEL, 4)
        m.box(sx + a, sy + lean, 0.5, 0.55, 0.22, 0.05, BLACK)
    # Riders on springs.
    for px, py, tone in ((3.0, -2.4, yellow), (5.6, -2.6, red)):
        m.lathe(px, py, [(0.12, GROUND), (0.16, 0.2), (0.12, 0.34)], STEEL, 8)
        m.box(px, py, 0.4, 0.24, 0.85, 0.32, tone)
        m.box(px, py - 0.36, 0.72, 0.2, 0.26, 0.34, tone)
        m.bar(Frame((px, py - 0.2, 0.84), 0), -0.26, 0.26, 0, 0.05, 0, 0.05, DARK, back=True)
    # The sandpit has a rim to sit on.
    pit = disc(4.6, 4.6, 2.2, 8)
    m.slab(pit, GROUND, 0.34, OAK, OAK)
    m.face([(a, b, 0.36) for a, b in offset(pit, -0.3)], SAND)
    m.lathe(5.0, 4.2, [(0.42, 0.36), (0.12, 0.7), (0, 0.72)], SAND, 10)
    m.lathe(4.2, 5.2, [(0.1, 0.36), (0.14, 0.58)], red, 8)
    for px, py, t in ((-1.7, 1.9, 135), (1.9, -1.8, -45), (-2.6, -2.4, 45)):
        bench(m, px, py, t)
    lamp(m, 1.3, 5.6)
    lamp(m, -1.3, -5.6)
    m.fence([(-7.8, 7.8), (-1.1, 7.8)], 0.85, yellow, 0.45)
    m.fence([(1.1, 7.8), (7.8, 7.8)], 0.85, blue, 0.45)
    m.hedge(-4.6, -7.3, 6.0, 0.7, 0.75, GROUND)
    for px, py, h, r in ((-5.4, -4.6, 6.2, 2.3), (7.0, 1.7, 4.4, 1.5), (-7.0, 1.4, 4.2, 1.4)):
        m.mark(f"tree {h} {r}", px, py, GROUND)
    m.mark("person stand", -2.6, 3.2, GROUND, -120)
    m.mark("person play", 2.4, -3.6, GROUND, 60)
    m.mark("person play", -3.4, 0.6, GROUND, 30)
    m.mark("person play", 2.0, 4.2, GROUND, 100)


# Lots beside a street


def ball_court(m):
    """Half a neighbourhood plays here after work."""
    ground(m, FLAGS)
    green, red = Finish("smooth", 0x4F7F68), Finish("smooth", 0xA9523F)
    patch(m, rect(0, 0.6, 14.0, 12.6), red, GROUND + 0.02)
    patch(m, rect(0, 0.6, 12.4, 11.0), green, GROUND + 0.03)
    line = lambda x, y, w, d: patch(m, rect(x, y, w, d), LINE, GROUND + 0.04)
    for s in (-1, 1):
        line(0, 0.6 + s * 5.45, 12.4, 0.07)
        line(s * 6.16, 0.6, 0.07, 11.0)
        patch(m, rect(s * 4.5, 0.6, 3.4, 3.2), red, GROUND + 0.035)
        line(s * 2.8, 0.6, 0.07, 3.2)
        for t in (-1, 1):
            line(s * 4.5, 0.6 + t * 1.6, 3.4, 0.07)
        arc = [(s * (5.4 - 4.3 * math.cos(a)), 0.6 + 4.3 * math.sin(a)) for a in [math.radians(-80 + 160 * k / 14) for k in range(15)]]
        for (a, b), (c, d) in zip(arc, arc[1:]):
            way = (Vector((c, d)) - Vector((a, b))).normalized() * 0.035
            q = [(a - way.y, b + way.x), (a + way.y, b - way.x), (c + way.y, d - way.x), (c - way.y, d + way.x)]
            m.face([(px, py, GROUND + 0.045) for px, py in (q if s < 0 else q[::-1])], LINE)
        # The hoop on its arm.
        f = Frame((s * 6.9, 0.6, 0), 90 * -s)
        m.post(s * 6.9, 0.6, GROUND, 3.0, 0.16, Finish("smooth", 0x2F5F92))
        m.bar(f, -0.06, 0.06, 2.85, 2.98, 0, 1.0, Finish("smooth", 0x2F5F92), back=True)
        m.bar(f, -0.9, 0.9, 2.75, 3.8, 1.0, 1.05, WHITE, back=True)
        m.bar(f, -0.3, 0.3, 2.95, 3.4, 1.05, 1.06, RED)
        p = f.at(0, 3.02, 1.3)
        m.tube([(p.x + 0.23 * math.cos(2 * math.pi * k / 10), p.y + 0.23 * math.sin(2 * math.pi * k / 10), p.z) for k in range(11)], 0.02, RED, 4)
    line(0, 0.6, 0.07, 11.0)
    patch(m, disc(0, 0.6, 1.3), LINE, GROUND + 0.042)
    patch(m, disc(0, 0.6, 1.22), red, GROUND + 0.047)
    # A mesh fence on three sides.
    for f in (Frame((0, 7.7, GROUND), 0, 7.8), Frame((-7.8, 0.6, GROUND), 90, 7.0), Frame((7.8, 0.6, GROUND), 90, 7.0)):
        count = round(f.half * 2 / 2.6)
        for k in range(count + 1):
            u = -f.half + 2 * f.half * k / count
            m.bar(f, u - 0.04, u + 0.04, 0, 3.4, -0.04, 0.04, MESH, back=True)
        for v in (0.1, 1.2, 2.3, 3.32):
            m.bar(f, -f.half, f.half, v, v + 0.05, -0.02, 0.02, MESH, back=True)
        for k in range(int(f.half * 2 / 0.42)):
            u = -f.half + 0.2 + k * 0.42
            m.bar(f, u - 0.008, u + 0.008, 0.1, 3.35, -0.008, 0.008, MESH, back=True, under=False)
    for x in (-4.2, 4.2):
        bench(m, x, -6.9, 180)
    bin_(m, 0, -7.2, Finish("smooth", 0x3F8F6B))
    for x in (-7.2, 7.2):
        m.mark("tree 5.2 1.5", x, -7.0, GROUND)
    for x, y, t in ((-3.6, 1.6, 90), (-2.2, -0.8, 110), (2.4, 2.4, 60), (4.0, 0.2, -90)):
        m.mark("person dance", x, y, GROUND, t)
    m.mark("person stand", 1.4, -6.6, GROUND, 180)


def car_park(m):
    """Bays on both sides of a lane, under a few trees."""
    ground(m, FLAGS)
    patch(m, rect(0, -0.2, 15.0, 15.6), TAR, GROUND + 0.02)
    z = GROUND + 0.03
    for s in (-1, 1):
        for k in range(6):
            y = -6.4 + k * 2.5
            patch(m, rect(s * 5.0, y, 4.9, 0.09), LINE, z)
        for k in range(5):
            y = -5.15 + k * 2.5
            m.box(s * 7.0, y, GROUND, 0.14, 1.6, 0.13, CONCRETE)
            if (k, s) not in ((1, 1), (4, -1)):
                m.mark("car", s * 4.75, y + m.random.uniform(-0.12, 0.12), z, 90 * s if m.random.random() < 0.7 else -90 * s)
    for y in (-4.5, 0.5, 5.0):
        # Arrows on the lane.
        w = 0.5
        m.face([(-w, y, z), (w, y, z), (0, y + 1.0, z)], LINE)
        patch(m, rect(0, y - 0.55, 0.22, 1.1), LINE, z)
    # A strip of green at the back, and the hut with its barrier.
    m.slab(rect(0, 7.35, 15.6, 1.1), GROUND, GROUND + 0.16, GREY_STONE, LAWN)
    m.hedge(0, 7.55, 13.6, 0.55, 0.8, GROUND + 0.1)
    for x in (-5.6, 0.2, 5.8):
        m.mark("tree 5.4 1.8", x, 7.3, GROUND + 0.1)
    hut = rect(6.7, -7.1, 1.5, 1.5)
    for i, f in enumerate(edges(hut)):
        with m.facade(f, GROUND, 2.3, Finish("smooth", 0xE4E2DA)) as wall:
            wall.window(0, 0.95, Window(1.05, 0.95, cols=2, frame=STEEL, sill=None, inset=0.05))
    m.slab(offset(hut, 0.14), 2.3, 2.45, BLUE._replace(material="smooth"), TIN)
    m.box(3.1, -7.4, GROUND, 0.3, 0.35, 1.05, RED)
    f = Frame((3.0, -7.4, 0), 0)
    for k in range(10):
        m.bar(f, -5.6 + k * 0.56, -5.04 + k * 0.56, 0.86, 0.95, -0.04, 0.04, RED if k % 2 else WHITE, back=True)
    m.post(-7.2, -7.3, GROUND, 3.2, 0.09, STEEL)
    sign_ = Frame((-7.2, -7.3, 0), 0)
    m.bar(sign_, -0.5, 0.5, 2.3, 3.3, 0.04, 0.1, Finish("smooth", 0x2A62AE), back=True)
    m.bar(sign_, -0.22, -0.08, 2.45, 3.15, 0.1, 0.12, WHITE)
    m.bar(sign_, -0.08, 0.2, 3.02, 3.15, 0.1, 0.12, WHITE)
    m.bar(sign_, -0.08, 0.2, 2.74, 2.87, 0.1, 0.12, WHITE)
    m.bar(sign_, 0.1, 0.24, 2.8, 3.1, 0.1, 0.12, WHITE)
    m.mark("person stand", 2.3, -6.5, z, 90)


def building_plot(m):
    """Cleared land behind a hoarding, for sale to whoever will build."""
    ground(m, EARTH)
    patch(m, rounded(-2.5, 3.6, 8.0, 6.4, 2.4), ROUGH, GROUND + 0.03)
    patch(m, rounded(4.6, -3.0, 4.6, 6.0, 1.8), ROUGH, GROUND + 0.03)
    for y in (-1.6, -0.2):
        patch(m, rect(0.6 + y * 1.1, -3.0, 0.42, 9.4), Finish("gravel", 0x6E5A44), GROUND + 0.025)
    high = 2.3
    for f in (Frame((0, 7.8, GROUND), 0, 7.8), Frame((-7.8, 0, GROUND), -90, 7.8), Frame((7.8, 0, GROUND), 90, 7.8), Frame((0, -7.8, GROUND), 0, 7.8)):
        front = f.origin.y < -7
        spans = ((-7.8, -2.4), (2.4, 7.8)) if front else ((-7.8, 7.8),)
        for a, b in spans:
            m.bar(f, a, b, 0.25, high, -0.03, 0.03, BLUE, back=True)
            m.bar(f, a, b, 0, 0.25, -0.12, 0.12, CONCRETE, back=True)
            m.bar(f, a, b, high, high + 0.08, -0.05, 0.05, STEEL, back=True)
            for k in range(max(2, round((b - a) / 2.6)) + 1):
                u = a + (b - a) * k / max(2, round((b - a) / 2.6))
                m.bar(f, max(a, u - 0.05), min(b, u + 0.05), 0, high + 0.12, -0.07, 0.07, STEEL, back=True)
    # The gate stands open.
    for s in (-1, 1):
        g = Frame((s * 2.4, -7.8, GROUND), 90 + s * 22)
        m.bar(g, 0.05, 2.2, 0.15, high - 0.1, -0.02, 0.02, BLUE, back=True)
    # A board on legs shows what will stand here.
    for x in (-6.4, -3.4):
        m.post(x, -6.9, GROUND, 4.9, 0.12, STEEL)
    b = Frame((-4.9, -6.98, 0), 0)
    m.bar(b, -2.1, 2.1, 2.7, 5.1, 0, 0.1, WHITE, back=True)
    m.bar(b, -2.0, 2.0, 3.5, 5.0, 0.1, 0.12, Finish("smooth", 0x9CC4DB))
    for k, (w, h) in enumerate(((0.5, 0.7), (0.45, 1.1), (0.6, 0.85), (0.4, 1.25), (0.55, 0.6))):
        m.bar(b, -1.6 + k * 0.68, -1.6 + k * 0.68 + w, 3.5, 3.5 + h, 0.12, 0.14, Finish("smooth", (0xE9E2D2, 0xC98F6E, 0xD8D6CE)[k % 3]))
    m.bar(b, -2.0, 2.0, 2.8, 3.4, 0.1, 0.12, ACCENT)
    for k in range(5):
        glyph(m, b, -1.4 + k * 0.7, 2.9, 0.4, STONE, 0.12)
    # What the last job left: spoil, pipes, sleepers and a cabin.
    for x, y, r in ((-5.2, 5.0, 1.9), (-3.0, 6.0, 1.4), (-6.2, 2.9, 1.2)):
        m.blob(x, y, GROUND - 0.1, r, Finish("gravel", 0x8F7452), 0.55)
    for i, (x, h) in enumerate(((0, 0), (1.0, 0), (2.0, 0), (0.5, 0.86), (1.5, 0.86))):
        px, pz = 2.4 + x, GROUND + 0.5 + h
        ring = [(math.cos(2 * math.pi * k / 12), math.sin(2 * math.pi * k / 12)) for k in range(12)]
        for r, flip in ((0.48, False), (0.38, True)):
            for (a, c), (d, e) in zip(ring, ring[1:] + ring[:1]):
                q = [(px + a * r, 4.0, pz + c * r), (px + a * r, 6.8, pz + c * r), (px + d * r, 6.8, pz + e * r), (px + d * r, 4.0, pz + e * r)]
                m.face(q[::-1] if flip else q, OLD)
        for (a, c), (d, e) in zip(ring, ring[1:] + ring[:1]):
            m.face([(px + d * 0.48, 4.0, pz + e * 0.48), (px + d * 0.38, 4.0, pz + e * 0.38), (px + a * 0.38, 4.0, pz + c * 0.38), (px + a * 0.48, 4.0, pz + c * 0.48)][::-1], OLD)
    m.box(5.7, 0.6, GROUND + 0.12, 2.3, 5.4, 2.3, Finish("corrugated", 0xE7E4DA), TIN)
    c = Frame((4.55, 0.6, GROUND + 0.12), -90)
    m.window_flat(c, -1.2, 1.0, Window(1.0, 0.9, cols=2, frame=STEEL, sill=None))
    m.bar(c, 0.7, 1.55, 0.05, 2.0, 0, 0.05, BLUE._replace(material="smooth"))
    for k in range(4):
        m.box(5.6, -4.6, GROUND + k * 0.16, 1.4, 2.6 - (k % 2) * 0.1, 0.13, OAK)
    m.mark("tree 3.4 1.3", -6.3, -3.9, GROUND)


# China


def ting(m, x, y, r, z, eaves, rise, sides_=6, roof=GREY_TILE, trim=LACQUER, turn=0.0):
    """A pavilion with a swept roof on red posts, open on all sides."""
    corner = lambda k, q, h: (x + q * math.cos(2 * math.pi * k / sides_ + turn), y + q * math.sin(2 * math.pi * k / sides_ + turn), h)
    base = [corner(k, r + 0.55, 0)[:2] for k in range(sides_)]
    m.slab(offset(base, 0.3), GROUND, z - 0.16, GREY_STONE, FLAGS)
    m.slab(base, GROUND, z, GREY_STONE, FLAGS)
    over, scale = r + 1.15, METRES["tiles"]
    marks = [-1, -0.8, -0.5, 0, 0.5, 0.8, 1]
    levels = [0, 0.2, 0.42, 0.66, 0.86, 1.0]
    size = lambda t: over * (1 - t) + 0.16 * t
    high = lambda s, t: eaves + rise * (0.4 * t + 0.6 * t * t) + 0.62 * abs(s) ** 4 * (1 - t) ** 2
    down = {0: 0.0}
    for t, q in zip(levels, levels[1:]):
        down[q] = down[t] + math.hypot(size(t) - size(q), high(0, q) - high(0, t))
    for k in range(sides_):
        a, b = Vector(corner(k, 1, 0)) - Vector((x, y, 0)), Vector(corner(k + 1, 1, 0)) - Vector((x, y, 0))

        def at(s, t, lift=0.0):
            # Corners reach out a little further than the middle of a side.
            p = (a * (1 - s) / 2 + b * (1 + s) / 2) * size(t) * (1 + 0.06 * abs(s) ** 4 * (1 - t))
            return Vector((x + p.x, y + p.y, high(s, t) + lift))

        half = (b - a).length / 2
        for t, q in zip(levels, levels[1:]):
            for s, w in zip(marks, marks[1:]):
                uv = [(s * half * size(t) / scale, down[t] / scale), (w * half * size(t) / scale, down[t] / scale), (w * half * size(q) / scale, down[q] / scale), (s * half * size(q) / scale, down[q] / scale)]
                m.face([at(s, t), at(w, t), at(w, q), at(s, q)], roof, uv)
        for s, w in zip(marks, marks[1:]):
            m.face([at(s, 0, -0.14), at(w, 0, -0.14), at(w, 0), at(s, 0)], trim)
            m.face([at(w, 0, -0.14), at(s, 0, -0.14), at(s, 0.62, -0.5), at(w, 0.62, -0.5)], Finish("wood", 0x7E3A2C))
        m.tube([at(-1, t, 0.06) for t in levels], 0.085, roof._replace(material="smooth"), 6)
        # A post, the beams between posts, and a low seat on all sides but one.
        p, q = Vector(corner(k, r, 0)), Vector(corner(k + 1, r, 0))
        m.cylinder(p.x, p.y, z, z + 0.16, 0.22, GREY_STONE, 10)
        m.cylinder(p.x, p.y, z + 0.16, eaves + 0.35, 0.13, trim, 10)
        way, mid = q - p, (p + q) / 2
        f = Frame((mid.x, mid.y, 0), math.degrees(math.atan2(way.y, way.x)), way.length / 2)
        m.bar(f, -f.half, f.half, eaves - 0.1, eaves + 0.16, -0.07, 0.07, Finish("smooth", 0x2F6E63), back=True)
        lattice(m, f, -f.half + 0.14, f.half - 0.14, eaves - 0.5, eaves - 0.12, trim, -0.03, 0.22, 1, 0.035)
        if k != (sides_ * 3 // 4 - (1 if sides_ == 6 else 0)):
            m.bar(f, -f.half + 0.1, f.half - 0.1, z + 0.42, z + 0.5, -0.2, 0.2, trim, back=True)
            lattice(m, f, -f.half + 0.14, f.half - 0.14, z + 0.04, z + 0.42, trim, -0.03, 0.24, 1, 0.035)
    top = high(0, 1)
    m.lathe(x, y, [(0.24, top - 0.1), (0.2, top + 0.1), (0.1, top + 0.2), (0.2, top + 0.38), (0.12, top + 0.6), (0, top + 0.85)], GOLD, 12)


def moon_gate(m, f, u0, u1, high=2.6, at=0.0, r=1.1, finish=PLASTER, coping=GREY_TILE):
    """A white garden wall with a round way through, tiled along the top."""
    middle, steps = r + 0.06, 20
    a, b = at - r - 0.35, at + r + 0.35
    for lo, hi in ((u0, a), (b, u1)):
        if hi - lo > 0.05:
            m.bar(f, lo, hi, 0, high, -0.13, 0.13, finish, back=True)
    ring = [(at + r * math.cos(2 * math.pi * k / steps), max(0.0, middle + r * math.sin(2 * math.pi * k / steps))) for k in range(steps + 1)]
    box = lambda c, d: (min(b, max(a, at + (c - at) * 9)), min(high, max(0.0, middle + (d - middle) * 9)))
    for (c, d), (e, g) in zip(ring, ring[1:]):
        p, q = box(c, d), box(e, g)
        shape = [(c, d), p, q, (e, g)]
        if p[0] != q[0] and p[1] != q[1]:
            shape = [(c, d), p, (a if min(p[0], q[0]) <= a else b, high if max(p[1], q[1]) >= high else 0.0), q, (e, g)]
        for n, flip in ((0.13, False), (-0.13, True)):
            pts = [f.at(u, v, n) for u, v in shape]
            m.face(pts[::-1] if flip else pts, finish)
        m.face([f.at(c, d, -0.17), f.at(c, d, 0.17), f.at(e, g, 0.17), f.at(e, g, -0.17)][::-1], GREY_STONE)
        out = lambda u, v: (at + (u - at) * 1.09, middle + (v - middle) * 1.09)
        for n, flip in ((0.17, False), (-0.17, True)):
            pts = [f.at(*w, n) for w in ((c, d), out(c, d), out(e, g), (e, g))]
            m.face(pts[::-1] if flip else pts, GREY_STONE)
    for s in (-1, 1):
        pts = [f.at(u0, high - 0.06, s * 0.34), f.at(u1, high - 0.06, s * 0.34), f.at(u1, high + 0.24, 0), f.at(u0, high + 0.24, 0)]
        m.face(pts if s > 0 else pts[::-1], coping)
        m.face(pts[:2][::-1] + [f.at(u0, high - 0.06, 0), f.at(u1, high - 0.06, 0)] if s > 0 else pts[:2] + [f.at(u1, high - 0.06, 0), f.at(u0, high - 0.06, 0)], coping)
    m.bar(f, u0, u1, high + 0.2, high + 0.32, -0.07, 0.07, coping._replace(material="smooth"), back=True)


def bamboo(m, x, y, count=9, spread_=0.9, high=4.2, z=GROUND):
    for k in range(count):
        a, d = m.random.random() * 6.28, spread_ * math.sqrt(m.random.random())
        px, py, h = x + d * math.cos(a), y + d * math.sin(a), high * m.random.uniform(0.75, 1.1)
        lean = 0.18 * h * m.random.random()
        tip = (px + lean * math.cos(a), py + lean * math.sin(a), z + h)
        m.tube([(px, py, z), (px + lean * 0.3 * math.cos(a), py + lean * 0.3 * math.sin(a), z + h * 0.6), tip], 0.035, Finish("smooth", 0x7E9A4E), 5)
        for j in range(5):
            t = 0.45 + 0.12 * j
            c = Vector((px, py, z)).lerp(Vector(tip), t)
            for i in range(6):
                w = m.random.random() * 6.28
                way, side = Vector((math.cos(w), math.sin(w), -0.45)), Vector((-math.sin(w), math.cos(w), 0)) * 0.045
                q = [c, c + way * 0.18 - side, c + way * 0.55, c + way * 0.18 + side]
                m.face(q, BLADES[(i + j) % 3])
                m.face(q[::-1], BLADES[(i + j) % 3])


def china_garden(m):
    """A scholar's garden made for the public: a pavilion over a pond."""
    ground(m, LAWN)
    pond = [(-6.6, 1.2), (-5.6, -1.4), (-3.0, -2.4), (-0.6, -1.5), (0.8, -2.6), (3.4, -2.2), (4.6, -0.4), (3.6, 1.8), (1.2, 2.2), (-0.4, 3.6), (-3.2, 4.3), (-5.8, 3.6)]
    patch(m, pond, WATER, GROUND + 0.02)
    for (a, b), (c, d) in zip(pond, pond[1:] + pond[:1]):
        for t in (0.0, 0.36, 0.7):
            rock(m, a + (c - a) * t + m.random.uniform(-0.1, 0.1), b + (d - b) * t, m.random.uniform(0.28, 0.5), GROUND, 0.7)
    for x, y, r in ((-4.6, 0.6, 0.42), (-4.0, 1.3, 0.34), (-3.4, 0.3, 0.38), (2.6, 0.2, 0.4), (3.2, -0.7, 0.32), (-2.6, 2.9, 0.4), (-1.8, 2.3, 0.3)):
        m.face([(px, py, GROUND + 0.04) for px, py in disc(x, y, r, 9)], LILY)
    for x, y in ((-4.2, 0.9), (2.9, -0.2), (-2.2, 2.6)):
        m.blob(x, y, GROUND + 0.16, 0.13, Finish("leaves", 0xE9A7B8), 1.0, 1)
    for x, y in ((-1.6, 0.4), (0.4, 0.2), (-3.6, -1.0)):
        m.blob(x, y, GROUND + 0.03, 0.17, Finish("smooth", 0xD8622F), 0.25, 1)
    # The path runs in through the moon gate and over a crooked bridge.
    path = Finish("paving", 0xB9B2A2)
    patch(m, rect(3.2, -5.4, 1.7, 5.2), path)
    patch(m, rect(5.6, -3.2, 4.8, 1.5), path, GROUND + 0.024)
    patch(m, rect(6.2, 2.2, 1.5, 9.6), path, GROUND + 0.028)
    patch(m, rect(2.6, 6.4, 8.6, 1.5), path, GROUND + 0.026)
    deck = [((5.6, 1.0), (2.6, 1.0)), ((2.6, 1.0), (2.6, -0.4)), ((2.6, -0.4), (0.0, -0.4)), ((0.0, -0.4), (0.0, 1.6)), ((0.0, 1.6), (-1.2, 1.6))]
    for (a, b), (c, d) in deck:
        w, h = abs(a - c) + 1.0, abs(b - d) + 1.0
        m.box((a + c) / 2, (b + d) / 2, GROUND + 0.28, w, h, 0.12, GREY_STONE)
        for px, py in ((a, b), (c, d)):
            m.post(px, py, GROUND, GROUND + 0.28, 0.3, GREY_STONE)
        s = Vector((c - a, d - b)).normalized()
        for side in (-1, 1):
            q = Vector((-s.y, s.x)) * 0.46 * side
            m.railing([(a + q.x, b + q.y), (c + q.x, d + q.y)], GROUND + 0.4, "bars", LACQUER, 0.55)
    ting(m, -2.9, 1.3, 1.75, 0.62, 3.1, 1.9, turn=0.0)
    f = Frame((0, -7.5, GROUND), 0)
    moon_gate(m, f, -7.8, 7.8, 2.5, 3.2)
    for u in (-5.6, -2.6, 6.4):
        # Pierced windows in the wall.
        for n in (0.13, -0.17):
            m.bar(f, u - 0.55, u + 0.55, 1.05, 1.95, n, n + 0.04, Finish("smooth", 0x4A5050), back=True)
        g = f.moved(u=u, n=0.17)
        lattice(m, g, -0.5, 0.5, 1.1, 1.9, STONE, 0, 0.2, 3, 0.04)
    # Scholar's rocks, bamboo and a stone table.
    for x, y, r, t in ((-6.7, -5.4, 0.8, 1.9), (-6.0, -5.9, 0.55, 1.4), (-7.0, -4.6, 0.5, 1.2)):
        m.blob(x, y, GROUND + r * t * 0.55, r, Finish("cast", 0xC4BFB2), t)
    bamboo(m, -3.4, -5.9)
    bamboo(m, -1.0, -6.1, 7, 0.7, 3.8)
    bamboo(m, 6.1, -5.9, 7, 0.5, 3.4)
    m.cylinder(3.6, 5.0 - 0.6, GROUND, GROUND + 0.6, 0.18, GREY_STONE, 10)
    m.cylinder(3.6, 4.4, GROUND + 0.6, GROUND + 0.7, 0.5, GREY_STONE, 14)
    for a in range(4):
        m.cylinder(3.6 + 0.9 * math.cos(a * 1.57 + 0.8), 4.4 + 0.9 * math.sin(a * 1.57 + 0.8), GROUND, GROUND + 0.42, 0.2, GREY_STONE, 8)
    for x, y in ((5.1, -5.2), (4.9, 7.4), (-1.8, 7.2)):
        # Stone lanterns.
        m.lathe(x, y, [(0.24, GROUND), (0.1, 0.2), (0.1, 0.62), (0.26, 0.72), (0.18, 0.76), (0.18, 1.0), (0.34, 1.04), (0.06, 1.26), (0, 1.34)], GREY_STONE, 8, False)
    for x, y, h, r in ((-6.2, 6.4, 6.2, 2.3), (-0.2, 5.4, 4.6, 1.9), (1.4, -4.9, 4.4, 1.7), (7.2, 6.9, 4.8, 1.5)):
        m.mark(f"tree {h} {r}", x, y, GROUND)
    flowers(m, -4.6, 6.9, 3.4, 1.1, PETALS[:3])
    m.mark("person stand", 6.0, 4.4, GROUND, -60)
    m.mark("person stand", 3.0, -4.2, GROUND, 180)
    m.mark("person stand", -2.6, 1.0, 0.62, -30)


def china_square(m):
    """Where the neighbours dance in the evening, beside the ping-pong."""
    ground(m, FLAGS)
    patch(m, rect(0, 0.4, 11.6, 10.4), WARM, GROUND + 0.012)
    patch(m, disc(0, 0.4, 3.6, 28), Finish("paving", 0xDDD3BF), GROUND + 0.02)
    patch(m, disc(0, 0.4, 2.9, 28), Finish("paving", 0xA8584A), GROUND + 0.026)
    patch(m, disc(0, 0.4, 2.2, 28), Finish("paving", 0xDDD3BF), GROUND + 0.032)
    for i in range(3):
        for j in range(4):
            m.mark("person dance", -2.25 + j * 1.5 + (0.75 if i % 2 else 0), -1.4 + i * 1.6, GROUND + 0.03, 0)
    m.mark("person dance", 0.3, -3.2, GROUND + 0.03, 180)
    # The loudspeaker on its trolley.
    m.box(1.9, -3.3, GROUND + 0.1, 0.45, 0.4, 0.95, BLACK)
    # Concrete tables for table tennis, with an iron net.
    for x in (-5.2, 5.2):
        y = 5.6
        for a in (-0.9, 0.9):
            m.box(x + a, y, GROUND, 0.2, 1.1, 0.68, OLD)
        m.box(x, y, 0.73, 2.74, 1.52, 0.09, Finish("smooth", 0x3F6F62))
        m.box(x, y, 0.82, 2.74, 0.02, 0.004, LINE)
        m.box(x, y, 0.82, 0.03, 1.6, 0.16, STEEL)
        m.mark("person dance", x - 1.9, y, GROUND, 90)
        m.mark("person dance", x + 1.9, y + 0.2, GROUND, -90)
    # The notice board with its little tiled roof.
    x, y = 0, 7.0
    for a in (-2.0, 2.0):
        m.post(x + a, y, GROUND, 2.5, 0.16, LACQUER)
    f = Frame((x, y, 0), 0)
    m.bar(f, -1.9, 1.9, 0.9, 2.1, -0.06, 0.06, Finish("smooth", 0xB13A2E), back=True)
    for k in range(6):
        m.bar(f, -1.7 + k * 0.58, -1.22 + k * 0.58, 1.02, 1.98, 0.06, 0.08, CLOTHES[k])
    m.gable(x, y, 4.4, 0.4, 2.45, 0.4, GREY_TILE, LACQUER, over=0.3, verge=0.1, thick=0.08, trim=LACQUER)
    # Raised beds with a seat round each, and flags at the front.
    for x, y in ((-6.6, 0.2), (6.6, 0.2)):
        m.slab(rect(x, y, 1.9, 6.4), GROUND, 0.5, Finish("stone", 0xB8AFA0), SOIL)
        m.ring(rect(x, y, 1.9, 6.4), [(0, 0.5), (0.14, 0.5), (0.14, 0.56), (-0.26, 0.56), (-0.26, 0.5)], OAK)
        for k in range(9):
            m.blob(x + m.random.uniform(-0.4, 0.4), y - 2.7 + k * 0.68, 0.62, 0.36, PETALS[(k * 2) % 5] if k % 2 else GREENS[k % 3], 0.8, 1)
        for dy in (-2.0, 2.0):
            m.mark("tree 5.6 1.8", x, y + dy, 0.5)
    m.slab(rect(-4.6, -6.6, 4.4, 1.3), GROUND, 0.42, Finish("stone", 0xB8AFA0), SOIL)
    m.slab(rect(4.6, -6.6, 4.4, 1.3), GROUND, 0.42, Finish("stone", 0xB8AFA0), SOIL)
    for s in (-1, 1):
        for k in range(8):
            m.blob(s * 4.6 - 1.9 + k * 0.54, -6.6 + m.random.uniform(-0.15, 0.15), 0.56, 0.33, PETALS[k % 2], 0.8, 1)
    # Far enough apart to clear each other in any wind.
    for x, high, tone in ((-1.75, 6.15, TONES[3]), (0, 6.75, RED), (1.75, 6.15, TONES[2])):
        m.cylinder(x, -7.3, GROUND, GROUND + 0.22, 0.2, Finish("stone", 0xB8AFA0), 12)
        m.cylinder(x, -7.3, GROUND + 0.22, high, 0.05, INOX, 10, tip=0.03)
        m.blob(x, -7.3, high + 0.05, 0.075, GOLD, 1.0, 2)
        m.cloth(Frame((x, -7.3, 0), 0), 0, 1.6, high - 1.14, high - 0.08, tone, "flag", step=0.1)
    for x, y in ((-3.9, -4.6), (3.9, -4.6), (-3.9, 5.4), (3.4, 6.9)):
        lamp(m, x, y, GROUND, 4.2)
    for x in (-2.8, 2.8):
        bench(m, x, 4.9, 0)
    bin_(m, -1.9, 5.0, Finish("smooth", 0x3F8F6B))
    m.mark("person stand", -2.6, -5.0, GROUND, 170)
    m.mark("person stand", 2.8, 4.1, GROUND, 0)


def stall(m, x, y, turn, tone, goods, z=GROUND, w=2.6):
    """A table under a striped awning on four poles."""
    f = Frame((x, y, z), turn)
    m.bar(f, -w / 2, w / 2, 0.0, 0.8, -0.45, 0.45, Finish("smooth", 0x55606A) if goods != "tea" else OAK, back=True)
    for u in (-w / 2 - 0.1, w / 2 + 0.1):
        for n in (-0.8, 0.9):
            m.bar(f, u - 0.025, u + 0.025, 0, 2.3 if n < 0 else 2.0, n - 0.025, n + 0.025, STEEL, back=True)
    count = 8
    for k in range(count):
        a, b = -w / 2 - 0.25 + (w + 0.5) * k / count, -w / 2 - 0.25 + (w + 0.5) * (k + 1) / count
        cloth = tone if k % 2 == 0 else STONE
        q = [f.at(a, 1.95, 1.15), f.at(b, 1.95, 1.15), f.at(b, 2.38, -0.9), f.at(a, 2.38, -0.9)]
        m.face(q, cloth)
        m.face([p - UP * 0.02 for p in q[::-1]], cloth)
        m.face([f.at(a, 1.75, 1.16), f.at(b, 1.75, 1.16), f.at(b, 1.95, 1.15), f.at(a, 1.95, 1.15)], cloth)
    if goods == "tea":
        for k in range(4):
            p = f.at(-0.9 + k * 0.6, 0.8, 0.05)
            m.cylinder(p.x, p.y, p.z, p.z + 0.16, 0.26, Finish("wood", 0xC9A46B), 12)
            m.cylinder(p.x, p.y, p.z + 0.16, p.z + 0.3, 0.26, Finish("wood", 0xD9BC86), 12, tip=0.2)
        return
    tones = {"fruit": (0xD8572F, 0xE8B23A, 0x7FA13C, 0xB2303A), "greens": (0x6F9140, 0x9BB85A, 0xE9E4D0, 0x4E7A3A), "cloth": (0x2F6FB5, 0xE46A9A, 0xF2B62C, 0x6C4BA0)}[goods]
    for k in range(4):
        u = -w / 2 + (k + 0.5) * w / 4
        if goods == "cloth":
            for j in range(3):
                m.bar(f, u - 0.26, u + 0.26, 0.8 + j * 0.09, 0.88 + j * 0.09, -0.3, 0.35, Finish("smooth", tones[(k + j) % 4]), back=True)
            continue
        m.bar(f, u - 0.29, u + 0.29, 0.8, 0.98, -0.38, 0.4, OAK, back=True)
        for i in range(3):
            for j in range(4):
                p = f.at(u - 0.18 + i * 0.18, 1.0, -0.26 + j * 0.18)
                m.blob(p.x, p.y, p.z + 0.02, 0.11, Finish("leaves" if goods == "greens" else "smooth", tones[k]), 0.9, 1)


def china_market(m):
    """The morning market: stalls in two rows, tea and stools."""
    ground(m, FLAGS)
    patch(m, rect(0, 0, 3.4, 16.0), Finish("paving", 0xA9A294), GROUND + 0.015)
    tones = [TONES[0], TONES[3], TONES[2], TONES[1], TONES[4]]
    kinds = ("fruit", "greens", "cloth", "greens", "tea", "fruit", "greens", "fruit")
    k = 0
    for s in (-1, 1):
        for y in (-5.8, -2.0, 1.8, 5.6):
            stall(m, s * 3.2, y, -90 * s, tones[k % 5], kinds[k])
            m.mark("person stand", s * 4.5, y + 0.2, GROUND, -90 * s)
            if k % 2 == 0:
                m.mark("person stand", s * 1.5, y + 0.5, GROUND, 90 * s)
            # Crates behind each stall.
            for j in range(2 + k % 2):
                m.box(s * 5.3, y - 0.9 + j * 0.1, GROUND + j * 0.33, 0.62, 0.8, 0.3, OAK)
            m.box(s * 5.4, y + 0.6, GROUND, 0.6, 0.45, 0.42, Finish("smooth", (0x3B6E8F, 0xC8553D)[k % 2]))
            k += 1
    # Lanterns hang across the way in between.
    for y in (-3.9, 0.0, 3.8):
        m.tube([(-1.9, y, 3.1), (-0.9, y, 2.9), (0, y, 2.84), (0.9, y, 2.9), (1.9, y, 3.1)], 0.012, BLACK, 4)
        for s in (-1, 1):
            m.post(s * 1.9, y, GROUND, 3.15, 0.06, STEEL)
        for x in (-1.1, 0, 1.1):
            lantern(m, x, y, 2.86, 0.2)
    # Low tables for breakfast.
    for x, y in ((-6.9, -5.2), (-6.9, -2.4), (6.9, 3.4)):
        m.box(x, y, GROUND + 0.5, 0.75, 0.75, 0.06, Finish("smooth", 0xD9D2C2))
        m.post(x, y, GROUND, GROUND + 0.5, 0.12, STEEL)
        for a in range(4):
            m.box(x + 0.62 * math.cos(a * 1.571), y + 0.62 * math.sin(a * 1.571), GROUND, 0.28, 0.28, 0.3, TONES[a % 2 * 2])
    m.mark("tree 5.8 1.9", -6.8, 1.6, GROUND)
    m.mark("tree 5.2 1.7", 6.8, -0.4, GROUND)
    m.mark("tree 5.6 1.8", 6.7, 6.9, GROUND)
    for x, y in ((-6.8, 1.6), (6.8, -0.4), (6.7, 6.9)):
        m.slab(rect(x, y, 1.3, 1.3), GROUND, GROUND + 0.16, GREY_STONE, SOIL)
    bin_(m, -6.6, 6.9, Finish("smooth", 0x3F8F6B))
    bin_(m, -5.9, 6.9, Finish("smooth", 0x3B6E8F))


def level(design):
    """The client puts the lowest point of a file on the ground, so nothing may
    reach below it: what is half sunk ends there."""

    @functools.wraps(design)
    def made(m):
        design(m)
        for p in m.points:
            p[2] = max(p[2], 0.0)

    return made


DESIGNS = [level(d) for d in (court_garden, allotments, playground, ball_court, car_park, building_plot, china_garden, china_square, china_market)]
