"""What use leaves on a harbour that is well kept: finishes that are no longer new, and
parts that no two of are alike. `harbour.py` and `quayside.py` build with them.

Wear is light on purpose: paint has faded a little and is chipped here and there (see
the recipes in `textures.py`), but nothing falls apart. `tide` darkens whatever stands
in the water, and stones, planks and drums each get a tone and a size of their own.
"""
from grounds import *

# Blocks in the water, with what the tide leaves on them. Lay it with `quay_wall`.
SEAWALL = Finish("seawall")
# Masonry and boards that were painted often, last some years ago.
LIME = Finish("limewash", 0xF1EDE1)
OXIDE = Finish("limewash", 0xB03C2D)
# Lines on the ground that wheels go over.
LINE, MARKING = Finish("lines", 0xCFA03A), Finish("lines", 0xD9D7CE)
BASALT, SANDY = Finish("rock", 0x7C7972), Finish("rock", 0x9A907D)
GREY_PLANK, BROWN_PLANK, DARK_PLANK = (Finish("driftwood", c) for c in (0xB5A183, 0xA4825B, 0x715A43))
OLD_TIN = Finish("tinroof", 0xB3BBBB)
OLD_IRON, OLD_GREEN, OLD_BLUE, OLD_YELLOW, OLD_RED, OLD_WHITE = (
    Finish("rusted", c) for c in (0x43494C, 0x4C7462, 0x3B678C, 0xCF9D36, 0xAA4535, 0xDEDBD0)
)
TYRE = Finish("asphalt", 0x35363A)
HEMP, TARRED, NYLON, ORANGE_LINE = (Finish("felt", c) for c in (0xB49C72, 0x51483D, 0x3F8790, 0xC2683C))
CASTING = Finish("cast", 0xA9A59A)
# How far the sea lies below a quay, mostly.
SEA = -2.2


def tone(m, finish, by=0.12, warm=0.05):
    """The same finish, a little lighter or darker and warmer or colder."""
    light, turn = 1 + by * (2 * m.random.random() - 1), warm * (2 * m.random.random() - 1)
    channels = [finish.colour >> k & 255 for k in (16, 8, 0)]
    out = [min(255, max(0, round(c * light * (1 + s * turn)))) for c, s in zip(channels, (1, 0, -1))]
    return finish._replace(colour=out[0] << 16 | out[1] << 8 | out[2])


def smooth(a, b, x):
    t = min(1, max(0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def tide(point, material, colour):
    """Wet above the water, green and black where it comes and goes."""
    if material == "seawall" or point.z > -0.5:
        return colour
    z = point.z + 0.5 * noise.noise(point * 0.55)
    wet, weed = smooth(-0.7, -1.5, z), smooth(-1.45, -2.0, z)
    slime = (0.034, 0.046, 0.020)
    return tuple(c * (1 - 0.55 * wet) * (1 - 0.86 * weed) + s * 0.86 * weed for c, s in zip(colour, slime))


def quay_wall(m, outline, low, high, start=0.0, sides=None):
    """The walls of a quay. `SEAWALL` shows its marks at the right height only when it is
    laid from there, and it runs on from one piece of 16 m to the next."""
    scale = METRES["seawall"]
    run = start
    for k, a in enumerate(outline):
        b = outline[(k + 1) % len(outline)]
        size = math.dist(a, b)
        if sides is None or k in sides:
            # In lengths of 4 m, so that what is baked on it stays local.
            parts = max(1, round(size / 4))
            for j in range(parts):
                p, q = (tuple(a[i] + (b[i] - a[i]) * (j + e) / parts for i in (0, 1)) for e in (0, 1))
                u, w = (run + size * (j + e) / parts for e in (0, 1))
                at = lambda x, z: (x / scale, (z + 7.0) / scale)
                m.face([(*p, low), (*q, low), (*q, high), (*p, high)], SEAWALL, uv=[at(u, low), at(w, low), at(w, high), at(u, high)])
        run += size


# Solids that no two of are alike


def block(m, f, u0, u1, v0, v1, n0, n1, finish, under=True):
    """A box that stands as the frame does, with all its sides."""
    m.bar(f, u0, u1, v0, v1, n0, n1, finish, under=under, back=True)


def stone(m, x, y, z, size, finish, tall=0.72, corners=12, chipped=False, clear=None):
    """A quarried stone: flat faces that broke off, and edges that wore away."""
    rng, bm = m.random, bmesh.new()
    a = rng.random() * math.tau
    long, deep = 1.0 + 0.35 * rng.random(), 0.78 + 0.2 * rng.random()
    for k in range(corners):
        # Spread evenly over a ball, then pushed about.
        up = 1 - 2 * (k + 0.5) / corners
        t = k * 2.39996 + 0.9 * rng.random()
        side, r = math.sqrt(1 - up * up), size * (0.86 + 0.28 * rng.random())
        p, q = side * math.cos(t) * long * r, side * math.sin(t) * deep * r
        bm.verts.new((x + p * math.cos(a) - q * math.sin(a), y + p * math.sin(a) + q * math.cos(a), z + up * tall * r * 1.1))
    out = bmesh.ops.convex_hull(bm, input=bm.verts)
    inside = {e for e in out["geom_interior"] + out["geom_unused"] if isinstance(e, bmesh.types.BMVert)}
    bmesh.ops.delete(bm, geom=list(inside), context="VERTS")
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(17), verts=bm.verts, edges=bm.edges)
    if chipped:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=0.07 * size, segments=1, affect="EDGES", clamp_overlap=True)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.verts.index_update()
    m.mesh([v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces if clear is None or f.calc_center_median().z > clear], finish)
    bm.free()


def tetrapod(m, x, y, z, size, finish, clear=-3.6):
    """A concrete foot with four legs, as breakwaters are covered with."""
    rng = m.random
    turn = Matrix.Rotation(rng.random() * math.tau, 3, "Z") @ Matrix.Rotation((rng.random() - 0.5) * 1.5, 3, "X") @ Matrix.Rotation((rng.random() - 0.5) * 1.5, 3, "Y")
    middle, s = Vector((x, y, z)), math.sqrt(8) / 3
    for d in ((0, 0, 1), *((s * math.cos(a), s * math.sin(a), -1 / 3) for a in (0, math.tau / 3, 2 * math.tau / 3))):
        d = turn @ Vector(d)
        if middle.z + d.z * size < clear:
            continue
        u = d.cross(UP if abs(d.z) < 0.9 else Vector((1, 0, 0))).normalized()
        v = d.cross(u)
        steps = 9
        rings = [[middle + d * (size * t) + (u * math.cos(b) + v * math.sin(b)) * (size * r) for b in (math.tau * k / steps for k in range(steps))] for t, r in ((0.0, 0.36), (0.93, 0.215), (1.0, 0.165))]
        around = math.tau * 0.3 * size / METRES[finish.material]
        for i, smooth_ in ((0, True), (1, False)):
            quads = [(k, (k + 1) % steps, steps + (k + 1) % steps, steps + k) for k in range(steps)]
            far = size / METRES[finish.material]
            uv = [[(around * k / steps, i * far), (around * (k + 1) / steps, i * far), (around * (k + 1) / steps, (i + 1) * far), (around * k / steps, (i + 1) * far)] for k in range(steps)]
            m.mesh(rings[i] + rings[i + 1], quads, finish, smooth_, uv)
        m.face(rings[2], finish)


def plank(m, a, b, wide, thick, finish, turn=0.0):
    """A board whose top lies between two points. It is a little crooked."""
    a, b = Vector(a), Vector(b)
    way = (b - a).normalized()
    side = way.cross(UP)
    side = (side.normalized() if side.length > 0.05 else Vector((1, 0, 0))) @ Matrix.Rotation(turn, 3, way)
    down = side.cross(way).normalized() * -thick
    if down.z > 0:
        down = -down
    half = side * (wide / 2)
    scale = METRES[finish.material]
    u0, v0, long = m.random.random(), m.random.random(), (b - a).length / scale
    top = [a - half, a + half, b + half, b - half]
    if (top[1] - top[0]).cross(top[3] - top[0]).z < 0:
        top = [top[1], top[0], top[3], top[2]]
    w, t = wide / scale, thick / scale
    m.face(top, finish, uv=[(u0, v0), (u0 + w, v0), (u0 + w, v0 + long), (u0, v0 + long)])
    m.face([p + down for p in reversed(top)], finish, uv=[(u0, v0 + long), (u0 + w, v0 + long), (u0 + w, v0), (u0, v0)])
    for k in range(4):
        p, q = top[k], top[(k + 1) % 4]
        run = long if k % 2 else w
        uv = [(u0 + t, v0), (u0 + t, v0 + run), (u0, v0 + run), (u0, v0)] if k % 2 else [(u0, v0), (u0 + run, v0), (u0 + run, v0 + t), (u0, v0 + t)]
        m.face([p + down, q + down, q, p], finish, uv=uv)


def drape(m, x, y, z, w, d, high, finish, turn=0.0, sag=0.10, skirt=0.25):
    """A sheet thrown over something and tied down: high in the middle, in folds."""
    f = Frame((x, y, z), turn)
    nx, ny = 14, 12
    seed = Vector((m.random.random() * 50, 0, 0))
    points = []
    for j in range(ny + 1):
        for i in range(nx + 1):
            a, b = 2 * i / nx - 1, 2 * j / ny - 1
            edge = max(abs(a), abs(b))
            fall = smooth(0.70, 0.98, edge)
            bump = noise.noise(Vector((a * 1.9, b * 1.9, 0)) + seed)
            fold = math.sin((a * 9 if abs(b) > abs(a) else b * 9) + seed.x) * 0.05 * fall
            up = high * (1 - fall) + sag * bump * (1 - fall) + (0.03 + 0.06 * abs(bump)) * fall
            grow = 1 - 0.16 * (1 - fall) * smooth(0.5, 0.9, edge) + skirt * smooth(0.93, 1.0, edge) * 0.3
            points.append(f.at(a * w / 2 * grow + fold, up, b * d / 2 * grow + fold))
    row = nx + 1
    faces = [(j * row + i, (j + 1) * row + i, (j + 1) * row + i + 1, j * row + i + 1) for j in range(ny) for i in range(nx)]
    scale = METRES[finish.material]
    uv = [[((k % row) * w / nx / scale, (k // row) * d / ny / scale) for k in face] for face in faces]
    normal = (points[faces[0][1]] - points[faces[0][0]]).cross(points[faces[0][3]] - points[faces[0][0]])
    middle = faces[len(faces) // 2 + nx // 2]
    normal = (points[middle[1]] - points[middle[0]]).cross(points[middle[3]] - points[middle[0]])
    if normal.z < 0:
        faces, uv = [q[::-1] for q in faces], [q[::-1] for q in uv]
    m.mesh(points, faces, finish, True, uv)


# Things that lie about


def coil(m, x, y, z, r, turns=4, thick=0.035, finish=HEMP, layers=2):
    """A rope that was laid down in rings, with its end beside it."""
    path = []
    for level in range(layers):
        for k in range(turns * 14):
            t = k / 14
            out = r * (1 - 0.62 * t / turns) if level % 2 == 0 else r * (0.38 + 0.62 * t / turns)
            a = math.tau * t + level
            wobble = 1 + 0.05 * noise.noise(Vector((a * 0.7, level * 3.1, x)))
            path.append((x + out * wobble * math.cos(a), y + out * wobble * math.sin(a), z + thick * (1 + 1.7 * level)))
    a = m.random.random() * math.tau
    tail = [(x + r * (1 + 0.32 * k) * math.cos(a + 0.35 * k), y + r * (1 + 0.32 * k) * math.sin(a + 0.35 * k), z + thick) for k in range(4)]
    m.tube(path, thick, finish, 5)
    m.tube(tail, thick, finish, 5)


def chain(m, path, size=0.11, finish=OLD_IRON):
    """Links along a path, each a quarter turn from the last one."""
    path = [Vector(p) for p in path]
    run, at, k = 0.0, [], 0
    n = 12 if size > 0.15 else 8
    for a, b in zip(path, path[1:]):
        long, way = (b - a).length, (b - a).normalized()
        while run < long:
            at.append((a + way * run, way))
            run += size * 1.55
        run -= long
    for p, way in at:
        side = way.cross(UP if abs(way.z) < 0.9 else Vector((1, 0, 0))).normalized()
        side = side if k % 2 else (side.cross(way) + side * 0.5).normalized()
        ring = [p + way * (size * 1.05 * math.cos(t)) + side * (size * 0.62 * math.sin(t)) for t in (math.tau * j / n for j in range(n + 1))]
        m.tube(ring, size * 0.24, finish, n // 2)
        k += 1


def tyre(m, x, y, z, r, axis, wide=0.24, finish=TYRE):
    """A worn tyre. `axis` is the way its axle points."""
    axis = Vector(axis).normalized()
    u = axis.cross(UP if abs(axis.z) < 0.9 else Vector((1, 0, 0))).normalized()
    v, middle, steps = axis.cross(u), Vector((x, y, z)), 18
    shape = [(0.56, -0.40), (0.78, -0.5), (0.96, -0.40), (1.0, 0.0), (0.96, 0.40), (0.78, 0.5), (0.56, 0.40)]
    points = [middle + (u * math.cos(t) + v * math.sin(t)) * (r * a) + axis * (wide * b) for t in (math.tau * k / steps for k in range(steps)) for a, b in shape]
    n, faces = len(shape), []
    for k in range(steps):
        for j in range(n - 1):
            a, b = k * n + j, (k + 1) % steps * n + j
            faces.append((a, b, b + 1, a + 1))
        a, b = k * n, (k + 1) % steps * n
        faces.append((b, a, a + n - 1, b + n - 1))
    m.mesh(points, faces, finish, True)


def drum(m, x, y, z, finish, lying=None):
    """An oil drum with its ribs. `lying` is the way it points when it has fallen."""
    r, h = 0.29, 0.88
    shape = [(0, 0.02), (r - 0.02, 0.02), (r, 0.0), (r, 0.04), (r - 0.01, 0.05), (r - 0.01, 0.28), (r + 0.012, 0.30), (r - 0.01, 0.32), (r - 0.01, 0.57), (r + 0.012, 0.59), (r - 0.01, 0.61), (r - 0.01, 0.83), (r, 0.84), (r, h), (r - 0.02, h), (r - 0.025, h - 0.02), (0, h - 0.02)]
    if lying is None:
        m.lathe(x, y, [(a, z + b) for a, b in shape], finish, 16, True, m.random.random() * 6)
        m.cylinder(x + 0.16, y, z + h - 0.02, z + h + 0.005, 0.035, OLD_IRON, 8)
        return
    start = len(m.points)
    m.lathe(0, 0, [(a, b - h / 2) for a, b in shape], finish, 16)
    a = math.radians(lying)
    way = Vector((math.cos(a), math.sin(a), 0))
    side = way.cross(UP)
    for p in m.points[start:]:
        p[:] = Vector((x, y, z + r)) + side * p.x + UP * p.y + way * p.z


def pallet(m, x, y, z, turn=0.0, finish=None):
    """Boards on three bearers. Gives the height of its top."""
    f = Frame((x, y, z), turn)
    finish = finish or tone(m, BROWN_PLANK, 0.2)
    for u in (-0.53, 0.0, 0.53):
        for n in (-0.42, 0.0, 0.42):
            block(m, f, u - 0.05, u + 0.05, 0.02, 0.11, n - 0.07, n + 0.07, finish)
        block(m, f, u - 0.05, u + 0.05, 0.0, 0.02, -0.5, 0.5, finish)
    for k in range(6):
        n = -0.44 + 0.176 * k + 0.012 * (m.random.random() - 0.5)
        block(m, f, -0.6, 0.6, 0.11, 0.133, n - 0.055, n + 0.055, tone(m, finish, 0.14))
    return z + 0.135


def sack(m, x, y, z, turn, finish):
    """A full sack: a pillow with two ears, flat below."""
    f, points, faces = Frame((x, y, z), turn), [], []
    across, up = 12, 5
    for j in range(up + 1):
        t = math.pi * j / up
        for i in range(across):
            a = math.tau * i / across
            flat_ = lambda v: math.copysign(abs(v) ** 0.55, v)
            points.append(f.at(0.40 * flat_(math.cos(a)) * math.sin(t) ** 0.6, -0.085 * math.cos(t), 0.17 * flat_(math.sin(a)) * math.sin(t) ** 0.6))
    for j in range(up):
        for i in range(across):
            k = (i + 1) % across
            faces.append((j * across + i, (j + 1) * across + i, (j + 1) * across + k, j * across + k))
    m.mesh(points, faces, finish, True)


def crate(m, x, y, z, w, d, h, turn=0.0, finish=None, open_=False):
    """A crate of boards in a frame."""
    f = Frame((x, y, z), turn)
    finish = finish or tone(m, m.random.choice((GREY_PLANK, BROWN_PLANK)), 0.16)
    inner = 0.03
    if not open_:
        block(m, f, -w / 2 + inner, w / 2 - inner, 0.01, h - 0.02, -d / 2 + inner, d / 2 - inner, finish._replace(colour=0x2B241D))
    rows = max(2, round(h / 0.17))
    for k in range(4):
        side = Frame(f.at(*((0, 0, d / 2), (w / 2, 0, 0), (0, 0, -d / 2), (-w / 2, 0, 0))[k]), turn + 90 * k)
        half = (w if k % 2 == 0 else d) / 2
        for r in range(rows):
            a, b = h * r / rows + 0.012, h * (r + 1) / rows - 0.012
            block(m, side, -half + 0.01, half - 0.01, a, b, -inner, -0.008, tone(m, finish, 0.12))
        for u in (-half + 0.05, half - 0.05):
            block(m, side, u - 0.045, u + 0.045, 0, h, -0.008, 0.014, tone(m, finish, 0.1))
    if not open_:
        count = max(3, round(d / 0.19))
        for k in range(count):
            n0, n1 = (-d / 2 + d * (k + e) / count for e in (0.03, 0.97))
            block(m, f, -w / 2, w / 2, h - 0.02, h + 0.004, n0, n1, tone(m, finish, 0.14))
    return z + h


def fish_box(m, x, y, z, turn=0.0, colour=0x3E6E8E, full=None):
    """A plastic box for fish, with a rim. It may be `full` of something."""
    f, shell = Frame((x, y, z), turn), Finish("cast", colour)
    for k in range(4):
        side = Frame(f.at(*((0, 0, 0.2), (0.33, 0, 0), (0, 0, -0.2), (-0.33, 0, 0))[k]), turn + 90 * k)
        half = 0.33 if k % 2 == 0 else 0.2
        block(m, side, -half, half, 0, 0.24, -0.018, 0, shell)
        block(m, side, -half - 0.02, half + 0.02, 0.215, 0.25, 0, 0.022, shell)
        block(m, side, -0.1, 0.1, 0.13, 0.16, 0, 0.012, shell)
    top = 0.20 if full else 0.02
    m.face([f.at(a, top, b) for a, b in ((-0.32, 0.19), (0.32, 0.19), (0.32, -0.19), (-0.32, -0.19))], full or shell)
    return z + 0.235


def net(m, x, y, w, d, high, finish=NYLON, strands=46, floats=9):
    """A heap of fishing net: a mound under many strands, with its corks."""
    seed = Vector((m.random.random() * 60, x, y))
    f = lambda a, b: max(0.0, 1 - a * a - b * b) ** 0.6 * high * (0.8 + 0.7 * noise.noise(Vector((a * 1.7, b * 1.7, 0)) + seed))
    n = 14
    at = lambda i, j: (2 * i / n - 1, 2 * j / n - 1)
    # A square grid drawn into a round one.
    disc_ = lambda a, b: (a * math.sqrt(1 - b * b / 2), b * math.sqrt(1 - a * a / 2))
    points = []
    for j in range(n + 1):
        for i in range(n + 1):
            a, b = disc_(*at(i, j))
            points.append((x + a * w / 2, y + b * d / 2, 0.01 + f(a, b)))
    row = n + 1
    m.mesh(points, [(j * row + i, j * row + i + 1, (j + 1) * row + i + 1, (j + 1) * row + i) for j in range(n) for i in range(n)], tone(m, finish, 0.1)._replace(colour=finish.colour >> 1 & 0x7F7F7F), True)
    for k in range(strands):
        a, b, way = 2 * m.random.random() - 1, 2 * m.random.random() - 1, m.random.random() * math.tau
        path = []
        for step in range(11):
            p, q = disc_(max(-1, min(1, a)), max(-1, min(1, b)))
            path.append((x + p * w / 2 * 1.03, y + q * d / 2 * 1.03, 0.03 + f(p, q)))
            way += 1.5 * (m.random.random() - 0.5)
            a, b = a + 0.16 * math.cos(way), b + 0.16 * math.sin(way)
        m.tube(path, 0.016 + 0.010 * m.random.random(), tone(m, finish if k % 5 else ORANGE_LINE, 0.25), 4)
    for k in range(floats):
        a, b = disc_(1.7 * m.random.random() - 0.85, 1.7 * m.random.random() - 0.85)
        m.blob(x + a * w / 2, y + b * d / 2, 0.07 + f(a, b), 0.085, Finish("cast", (0xB8693A, 0xC9B98E, 0xB7432F)[k % 3]), 0.8, 1)


def lantern_post(m, x, y, z=0.0, high=4.4, turn=0.0, finish=OLD_IRON):
    """An iron lamp of the old harbour: a bent neck with an enamel hood. At zero it
    leans to the front."""
    f = Frame((x, y, z), turn)
    m.lathe(x, y, [(0.17, z), (0.17, z + 0.10), (0.11, z + 0.16), (0.10, z + 0.62), (0.125, z + 0.66), (0.125, z + 0.72), (0.065, z + 0.80)], finish, 12)
    m.lathe(x, y, [(0.060, z + 0.78), (0.045, z + high - 0.55)], finish, 10)
    neck = [f.at(0, high - 0.6 + 0.5 * math.sin(t), 0.42 - 0.42 * math.cos(t)) for t in (math.pi * k / 10 for k in range(10))]
    m.tube(neck, 0.032, finish, 6)
    m.tube([f.at(0, high - 0.95, 0.03), f.at(0, high - 0.5, 0.36)], 0.014, finish, 4)
    tip = f.at(0, high - 0.6, 0.80)
    m.lathe(tip.x, tip.y, [(0.30, tip.z - 0.16), (0.27, tip.z - 0.08), (0.12, tip.z + 0.03), (0.06, tip.z + 0.12), (0, tip.z + 0.13)], tone(m, OLD_GREEN, 0.1), 14)
    m.lathe(tip.x, tip.y, [(0, tip.z - 0.20), (0.27, tip.z - 0.14)], Finish("cast", 0xCFCBBE), 14)
    m.lathe(tip.x, tip.y, [(0, tip.z - 0.27), (0.07, tip.z - 0.24), (0.075, tip.z - 0.17), (0.05, tip.z - 0.12)], Finish("lamp", 0xFFE1B0), 8)


def ring(m, x, y, z, r=0.36, way=0.0, tilt=0.0):
    """A ring to throw to whoever falls in, faded, with its line."""
    f = Frame((x, y, z), way)
    at = lambda t, s=1.0: f.at(r * s * math.cos(t), r * s * math.sin(t), 0.0)
    for k in range(4):
        for a, b, paint in ((0.0, 0.7, Finish("cast", 0xC4643C)), (0.7, 1.0, Finish("cast", 0xCFCBBE))):
            m.tube([at(math.tau * (k + a + (b - a) * j / 5) / 4) for j in range(6)], 0.062, paint, 7)
    m.tube([at(math.tau * j / 16, 1.22 + 0.06 * (j % 4 == 2)) for j in range(17)], 0.010, HEMP, 4)
