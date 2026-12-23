"""Bodies and clothes for Blender's Python module, in metres.

Blender space: people face -Y, X runs to their left and Z up from the ground.
The glTF exporter turns the front into the client's +Z.

Everything is a `field`: a function that tells for many points how far each one
lies outside a shape. Fields flow into each other, so a shoulder has no seam.
`Person.wear` turns a field into a skin of about as many triangles as asked, and
notes for every corner how it follows the joints.
"""
import math

import bpy  # Provides mathutils, so it comes first.
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

# Surface classes, which are the names of the materials. The client gives each
# person a colour for all but `own`.
CLASSES = ("own", "skin", "hair", "top", "bottom")
BODY, LEFT_LEG, RIGHT_LEG, LEFT_ARM, RIGHT_ARM = range(5)


# Fields


def step(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def ball(centre, radii):
    c = np.array(centre, float)
    r = np.broadcast_to(np.array(radii, float), 3)

    def f(p):
        q = (p - c) / r
        k0 = np.linalg.norm(q, axis=1)
        k1 = np.linalg.norm(q / r, axis=1)
        return np.where(k0 < 1e-6, -r.min(), k0 * (k0 - 1) / np.maximum(k1, 1e-9))

    return f


def bone(a, b, ra, rb, flat=1.0):
    """A bar with round ends. `flat` below 1 makes it thinner from side to side."""
    a, b = np.array(a, float), np.array(b, float)
    ab = b - a
    long = ab @ ab
    k = np.array([1 / flat, 1, 1])

    def f(p):
        t = np.clip((p - a) @ ab / long, 0, 1)
        away = (p - a - t[:, None] * ab) * k
        return (np.linalg.norm(away, axis=1) - (ra + t * (rb - ra))) * min(flat, 1)

    return f


def chain(points, radii, k=0.01, flat=1.0):
    return blend(k, *(bone(a, b, ra, rb, flat) for a, b, ra, rb in zip(points, points[1:], radii, radii[1:])))


def block(centre, half, edge=0.01, turn=(0, 0, 0)):
    """A box with rounded edges, turned about X, Y and Z in degrees."""
    c, h = np.array(centre, float), np.array(half, float) - edge
    x, y, z = np.radians(turn)
    rx = np.array([[1, 0, 0], [0, math.cos(x), -math.sin(x)], [0, math.sin(x), math.cos(x)]])
    ry = np.array([[math.cos(y), 0, math.sin(y)], [0, 1, 0], [-math.sin(y), 0, math.cos(y)]])
    rz = np.array([[math.cos(z), -math.sin(z), 0], [math.sin(z), math.cos(z), 0], [0, 0, 1]])
    m = rz @ ry @ rx

    def f(p):
        q = np.abs((p - c) @ m) - h
        return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(axis=1), 0) - edge

    return f


def curve(rows):
    """Smooth lines through `[(z, a, b, ...)]`, without overshoot."""
    rows = np.array(sorted(rows), float)
    z, v = rows[:, 0], rows[:, 1:]
    gap = np.diff(z)[:, None]
    slope = np.diff(v, axis=0) / gap
    m = np.zeros_like(v)
    if len(z) > 2:
        same = slope[:-1] * slope[1:] > 0
        m[1:-1] = np.where(same, 2 * slope[:-1] * slope[1:] / np.where(same, slope[:-1] + slope[1:], 1), 0)
    m[0], m[-1] = slope[0], slope[-1]

    def at(q):
        q = np.clip(q, z[0], z[-1])
        i = np.clip(np.searchsorted(z, q, "right") - 1, 0, len(z) - 2)
        h = gap[i]
        t = ((q - z[i])[:, None]) / h
        return (
            (1 + 2 * t) * (1 - t) ** 2 * v[i]
            + t * (1 - t) ** 2 * h * m[i]
            + t * t * (3 - 2 * t) * v[i + 1]
            + t * t * (t - 1) * h * m[i + 1]
        )

    return at


def loft(rows, power=2.3, edge=0.006, cap=True):
    """A trunk through `[(z, half width, half depth, y)]`."""
    at, low, high = curve(rows), min(r[0] for r in rows), max(r[0] for r in rows)

    def f(p):
        a, b, y = at(p[:, 2]).T
        q = (np.abs(p[:, 0] / a) ** power + np.abs((p[:, 1] - y) / b) ** power) ** (1 / power)
        d = (q - 1) * np.minimum(a, b)
        if not cap:
            return d
        end = np.maximum(low - p[:, 2], p[:, 2] - high)
        return smooth_max(edge, d, end)

    return f


def smooth_min(k, a, b):
    if k <= 0:
        return np.minimum(a, b)
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - h * h * k / 4


def smooth_max(k, a, b):
    return -smooth_min(k, -a, -b)


def blend(k, *fields):
    def f(p):
        d = fields[0](p)
        for other in fields[1:]:
            d = smooth_min(k, d, other(p))
        return d

    return f


def both(k, *fields):
    """What lies in all of them."""

    def f(p):
        d = fields[0](p)
        for other in fields[1:]:
            d = smooth_max(k, d, other(p))
        return d

    return f


def without(k, field, *holes):
    return both(k, field, *((lambda h: lambda p: -h(p))(h) for h in holes))


def grown(field, by):
    """`by` may depend on the points."""
    return lambda p: field(p) - (by(p) if callable(by) else by)


def mirrored(field):
    """The same on both sides."""

    def f(p):
        q = p.copy()
        q[:, 0] = np.abs(q[:, 0])
        return field(q)

    return f


def above(z, tilt=0.0):
    """Everything over a height, which rises by `tilt` for each metre back."""
    return lambda p: z + tilt * p[:, 1] - p[:, 2]


def below(z, tilt=0.0):
    return lambda p: p[:, 2] - z - tilt * p[:, 1]


def where(test):
    """A field from plain arithmetic on x, y and z."""
    return lambda p: test(p[:, 0], p[:, 1], p[:, 2])


# Skins


def slope(field, p, e=0.0015):
    ways = np.array([(1, -1, -1), (-1, -1, 1), (-1, 1, -1), (1, 1, 1)], float)
    return sum(field(p + way * e)[:, None] * way for way in ways) / (4 * e)


def settle(field, p, rounds=3, most=0.01):
    """Move points onto the surface."""
    for _ in range(rounds):
        n = slope(field, p)
        way = n * (field(p) / np.maximum((n * n).sum(axis=1), 0.04))[:, None]
        size = np.linalg.norm(way, axis=1)
        p = p - way * np.minimum(1, most / np.maximum(size, 1e-9))[:, None]
    return p


def skin(field, low, high, size):
    """Points and four-cornered faces on the surface of a field in a box."""
    low, high = np.array(low, float), np.array(high, float)
    # Look closely only at blocks of cells that the surface may cross.
    side = 4
    wide = size * side
    blocks = np.ceil((high - low) / wide).astype(int)
    axes = [low[a] + wide * (np.arange(blocks[a]) + 0.5) for a in range(3)]
    rough = field(np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1).reshape(-1, 3)).reshape(blocks)
    close = np.abs(rough) < wide * 0.87 * 1.6
    if not close.any():
        return np.zeros((0, 3)), np.zeros((0, 4), int)
    held = np.stack(np.nonzero(close), axis=-1)
    first, last = np.maximum(held.min(axis=0) - 1, 0), np.minimum(held.max(axis=0) + 2, blocks)
    part = tuple(slice(u, v) for u, v in zip(first, last))
    rough, close, blocks, low = rough[part], close[part], last - first, low + wide * first
    count = blocks * side + 1
    near, d = np.zeros(count, bool), np.full(count, 1.0)
    spread = lambda v: v.repeat(side, 0).repeat(side, 1).repeat(side, 2)
    close, rough = spread(close), spread(rough < 0)
    for i, j, k in np.ndindex(2, 2, 2):
        # Blocks share the points on their faces.
        part = tuple(slice(o, o + n * side) for o, n in zip((i, j, k), blocks))
        near[part] |= close
        d[part][rough] = -1.0
    d[near] = field(low + size * np.stack(np.nonzero(near), axis=-1))
    inside = d < 0
    # One point in every cell that the surface crosses, amid its crossings.
    some, every = inside, inside
    for a in range(3):
        one, two = [slice(None)] * 3, [slice(None)] * 3
        one[a], two[a] = slice(0, -1), slice(1, None)
        one, two = tuple(one), tuple(two)
        some, every = some[one] | some[two], every[one] & every[two]
    live = some & ~every
    number = np.full(live.shape, -1)
    cells = np.stack(np.nonzero(live), axis=-1)
    number[live] = np.arange(len(cells))
    total, hits = np.zeros((len(cells), 3)), np.zeros(len(cells))
    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        for u, v in np.ndindex(2, 2):
            start = cells.copy()
            start[:, b] += u
            start[:, c] += v
            end = start.copy()
            end[:, a] += 1
            p, q = d[tuple(start.T)], d[tuple(end.T)]
            cross = (p < 0) != (q < 0)
            hits += cross
            total[:, a] += np.where(cross, p / np.where(cross, p - q, 1), 0)
            total[:, b] += cross * u
            total[:, c] += cross * v
    points = low + size * (cells + total / hits[:, None])
    faces = []
    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        near, far = [slice(None)] * 3, [slice(None)] * 3
        near[a], far[a] = slice(0, -1), slice(1, None)
        one, two = inside[tuple(near)], inside[tuple(far)]
        i = np.stack(np.nonzero(one != two), axis=-1)
        # The surface must close inside the box.
        i = i[(i[:, b] > 0) & (i[:, c] > 0) & (i[:, b] < count[b] - 1) & (i[:, c] < count[c] - 1)]
        ring = []
        for db, dc in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
            k = i.copy()
            k[:, b] += db
            k[:, c] += dc
            ring.append(number[tuple(k.T)])
        ring = np.stack(ring, axis=-1)
        out = one[tuple(i.T)]
        faces.append(np.where(out[:, None], ring, ring[:, ::-1]))
    return settle(field, points, 1), np.concatenate(faces)


def thinned(points, faces, wanted):
    """Fewer triangles, more of them where it bends."""
    mesh = bpy.data.meshes.new("raw")
    mesh.from_pydata(points.tolist(), [], faces.tolist())
    thing = bpy.data.objects.new("raw", mesh)
    bpy.context.scene.collection.objects.link(thing)
    made = sum(len(f) - 2 for f in faces.tolist())
    if made > wanted:
        fewer = thing.modifiers.new("fewer", "DECIMATE")
        fewer.ratio = wanted / made
        fewer.use_collapse_triangulate = True
    out = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    out.calc_loop_triangles()
    p = np.empty(len(out.vertices) * 3)
    out.vertices.foreach_get("co", p)
    t = np.empty(len(out.loop_triangles) * 3, int)
    out.loop_triangles.foreach_get("vertices", t)
    thing.to_mesh_clear()
    bpy.data.objects.remove(thing)
    bpy.data.meshes.remove(mesh)
    return p.reshape(-1, 3), t.reshape(-1, 3)


class Piece:
    def __init__(self, field, finish, box, cover, hides):
        self.field, self.finish, self.box, self.cover, self.hides = field, finish, box, cover, hides


def linear(colour):
    return np.array([((colour >> s & 255) / 255) ** 2.2 for s in (16, 8, 0)])


class Person:
    """Someone in the making. `body` is a `Figure`."""

    def __init__(self, name, body, fine=True):
        self.name, self.body, self.fine = name, body, fine
        self.pieces, self.jobs = [], []

    def wear(self, field, finish, box, count, colour=0xFFFFFF, size=0.009, follow=None, cover=True, hides=0.004, hidden=True, far=None, apart=None):
        """Put on a piece of `count` triangles, or of `far` in the distance.

        `finish` is a surface class. `colour`, or a function of the points that
        gives linear colours, multiplies what the client picks for it. `follow`
        tells the limb and the place along it for points that do not simply
        follow the body. What lies deeper than `hides` in a piece that covers is
        left out of all other pieces. `apart` is the same piece with the arms
        away from the body and its box, for a piece that has sleeves."""
        piece = Piece(field, finish, box, cover, hides)
        self.pieces.append(piece)
        far = max(12, round(count * 0.11)) if far is None else far
        self.jobs.append((piece, count if self.fine else far, colour, size if self.fine else max(size, min(0.012, 1.6 * size)), follow, hidden, apart))

    def make(self):
        parts = []
        rough = []
        for piece, count, colour, size, follow, hidden, apart in self.jobs:
            if count == 0:
                continue
            field, (low, high) = apart or (piece.field, piece.box)
            points, faces = skin(field, low, high, size)
            if not len(faces):
                raise ValueError(f"{self.name}: an empty {piece.finish}")
            follow = follow or self.body.follow
            # Where a point is once the arms hang down.
            hung = (lambda p, n=None: self.body.lowered(p, *follow(p), n)) if apart else (lambda p, n=None: (p, n))
            if hidden:
                rest = hung(points)[0]
                lost = np.zeros(len(points), bool)
                for other in self.pieces:
                    if other is not piece and other.cover:
                        a, b = (np.array(v) for v in other.box)
                        near = ((rest > a) & (rest < b)).all(axis=1)
                        if near.any():
                            lost[near] |= other.field(rest[near]) < -other.hides
                faces = faces[~lost[faces].all(axis=1)]
                used = np.unique(faces)
                points, faces = points[used], np.searchsorted(used, faces)
                if not len(faces):
                    raise ValueError(f"{self.name}: a hidden {piece.finish}")
            rough.append((hung(points)[0], faces))
            p, t = thinned(points, faces, count)
            p = settle(field, p, 2, 0.006)
            n = slope(field, p, 0.003)
            n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]
            tint = colour(p) if callable(colour) else np.tile(linear(colour), (len(p), 1))
            limb, along = follow(p)
            p, n = hung(p, n)
            parts.append((piece.finish, p, t, n, tint, limb, along))
        return parts, rough

    def object(self, label):
        parts, rough = self.make()
        open_at = openness(rough)
        points = np.concatenate([p for _, p, *_ in parts])
        normals = np.concatenate([n for _, _, _, n, *_ in parts])
        starts = np.cumsum([0] + [len(p) for _, p, *_ in parts])
        faces = np.concatenate([t + s for (_, _, t, *_), s in zip(parts, starts)])
        mesh = bpy.data.meshes.new(f"{self.name} {label}")
        mesh.from_pydata(points.tolist(), [], faces.tolist())
        kinds = [k for k in CLASSES if any(part[0] == k for part in parts)]
        for k in kinds:
            mesh.materials.append(material(k))
        mesh.polygons.foreach_set("material_index", np.concatenate([np.full(len(part[2]), kinds.index(part[0])) for part in parts]))
        mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
        mesh.normals_split_custom_set_from_vertices(normals.tolist())
        shade = np.column_stack([np.concatenate([part[4] for part in parts]), open_at(points, normals)])
        mesh.color_attributes.new("Colour", "FLOAT_COLOR", "POINT").data.foreach_set("color", shade.astype(np.float32).ravel())
        # The limb, and how far down its joints a corner hangs. The exporter
        # turns the second number over.
        limbs = np.column_stack([np.concatenate([part[5] for part in parts]) / 8, 1 - np.concatenate([part[6] for part in parts]) / 4])
        corners = np.empty(len(mesh.loops), int)
        mesh.loops.foreach_get("vertex_index", corners)
        mesh.uv_layers.new(name="Joints").data.foreach_set("uv", limbs[corners].astype(np.float32).ravel())
        out = bpy.data.objects.new(label, mesh)
        bpy.context.scene.collection.objects.link(out)
        return out


def openness(rough):
    """How open points are to the sky around them, by casting rays."""
    starts = np.cumsum([0] + [len(p) for p, _ in rough])
    points = np.concatenate([p for p, _ in rough])
    faces = np.concatenate([f + s for (_, f), s in zip(rough, starts)])
    tree = BVHTree.FromPolygons(points.tolist(), faces.tolist())
    count, golden = 40, math.pi * (3 - math.sqrt(5))
    rays = []
    for k in range(count):
        t = (k + 0.5) / count
        r, a = math.sqrt(t), golden * k
        rays.append(Vector((r * math.cos(a), r * math.sin(a), math.sqrt(1 - t))))

    def at(p, n):
        out = np.empty(len(p))
        for i, (place, normal) in enumerate(zip(p, n)):
            normal = Vector(normal)
            turn, start = normal.to_track_quat("Z", "Y"), Vector(place) + normal * 0.008
            free = 0.0
            for ray in rays:
                d = turn @ ray
                hit = tree.ray_cast(start, d, 0.5)[3]
                if hit is not None:
                    free += 0.5 * hit / 0.5
                elif d.z < 0 and start.z / -d.z < 1.0:
                    free += 0.5 + 0.4 * start.z / -d.z
                else:
                    free += 1
            out[i] = 0.2 + 0.8 * free / count
        return out

    return at


# Bodies

# How far the arms are away from the body while sleeves are made, in radians.
APART = 0.62


class Figure:
    """A body and its joints. Heights are for someone who stands."""

    def __init__(self, top=1.76, sex="man", stout=0.0, **own):
        man = dict(
            # Joints: height, distance from the middle and depth.
            hip=(0.920, 0.088, 0.005), knee=(0.500, 0.094, -0.006), ankle=(0.085, 0.098, 0.018),
            shoulder=(1.398, 0.168, 0.012), elbow=(1.125, 0.200, 0.024), wrist=(0.880, 0.212, -0.014),
            # Half width, half depth and depth of the trunk by height.
            trunk=((0.80, 0.150, 0.098, 0.010), (0.90, 0.168, 0.112, 0.014), (0.98, 0.158, 0.106, 0.008), (1.08, 0.142, 0.096, 0.002),
                   (1.20, 0.154, 0.106, 0.000), (1.30, 0.166, 0.112, 0.002), (1.38, 0.160, 0.096, 0.010), (1.435, 0.118, 0.076, 0.018), (1.48, 0.068, 0.060, 0.020), (1.51, 0.054, 0.056, 0.020)),
            leg=(0.076, 0.074, 0.055, 0.055, 0.038), arm=(0.050, 0.045, 0.037, 0.038, 0.026),
            neck=0.054, head=1.0, chin=1.532, jaw=1.0, bust=0.0, foot=1.0, hand=1.0, tall=1.76,
        )
        woman = dict(
            hip=(0.862, 0.082, 0.006), knee=(0.468, 0.078, -0.004), ankle=(0.080, 0.076, 0.016),
            shoulder=(1.300, 0.134, 0.012), elbow=(1.050, 0.166, 0.024), wrist=(0.824, 0.184, -0.014),
            trunk=((0.75, 0.148, 0.100, 0.016), (0.84, 0.162, 0.112, 0.020), (0.92, 0.150, 0.102, 0.012), (1.02, 0.114, 0.082, 0.002),
                   (1.10, 0.120, 0.085, 0.000), (1.20, 0.134, 0.092, 0.002), (1.285, 0.132, 0.080, 0.010), (1.335, 0.094, 0.062, 0.018), (1.375, 0.052, 0.050, 0.020), (1.40, 0.043, 0.045, 0.020)),
            leg=(0.076, 0.070, 0.048, 0.047, 0.031), arm=(0.040, 0.035, 0.029, 0.030, 0.021),
            neck=0.043, head=0.955, chin=1.425, jaw=0.88, bust=1.0, foot=0.89, hand=0.88, tall=1.643,
        )
        child = dict(
            hip=(0.620, 0.062, 0.004), knee=(0.338, 0.064, -0.003), ankle=(0.066, 0.064, 0.012),
            shoulder=(0.938, 0.108, 0.010), elbow=(0.756, 0.136, 0.017), wrist=(0.592, 0.148, -0.010),
            trunk=((0.54, 0.104, 0.080, 0.010), (0.61, 0.112, 0.088, 0.010), (0.68, 0.108, 0.086, 0.004), (0.75, 0.104, 0.082, 0.000),
                   (0.83, 0.106, 0.082, 0.002), (0.90, 0.107, 0.076, 0.006), (0.935, 0.098, 0.066, 0.010), (0.97, 0.066, 0.050, 0.014), (1.00, 0.040, 0.040, 0.016)),
            leg=(0.060, 0.053, 0.039, 0.038, 0.028), arm=(0.036, 0.031, 0.026, 0.026, 0.019),
            neck=0.036, head=0.90, chin=1.022, jaw=0.86, bust=0.0, foot=0.70, hand=0.70, tall=1.232,
        )
        d = {**{"man": man, "woman": woman, "child": child}[sex], **own}
        # Everything in the length of the wanted body.
        s = top / d["tall"]
        self.scale, self.top, self.sex = s, top, sex
        for joint in ("hip", "knee", "ankle", "shoulder", "elbow", "wrist"):
            z, x, y = (v * s for v in d[joint])
            setattr(self, joint, np.array([x, y, z]))
        swell = lambda z: stout * math.exp(-(((z / d["tall"]) - 0.60) / 0.10) ** 2)
        self.rows = [(z * s, (a + 0.6 * swell(z)) * s, (b + swell(z)) * s, (y - 0.45 * swell(z)) * s) for z, a, b, y in d["trunk"]]
        self.leg_radii = [r * s for r in d["leg"]]
        self.arm_radii = [r * s for r in d["arm"]]
        self.neck_radius, self.head_size, self.jaw = d["neck"] * s, d["head"] * s, d["jaw"]
        self.chin, self.bust = d["chin"] * s, d["bust"]
        self.foot_size, self.hand_size = d["foot"] * s, d["hand"] * s
        self.trunk_, self.arm_, self.leg_ = self.trunk(), self.arm(), self.leg()
        self.away_ = self.apart(self.arm(0.0, 2.0, pair=False))

    # The heights of clothes are shares of the way between joints, so they fit
    # every body.

    def at(self, name, down=0.0):
        """A height: a joint, `down` metres below it on a grown man."""
        return getattr(self, name)[2] - down * self.scale

    def trunk(self, grow=0.0, low=None, high=None, power=2.35):
        grow = grow if callable(grow) else (lambda z, g=grow: g)
        rows = [(z, a + grow(z), b + grow(z), y) for z, a, b, y in self.rows]
        f = loft(rows, power, 0.012)
        if self.bust:
            s, z = self.scale, self.shoulder[2] - 0.115 * self.scale
            bust = mirrored(ball((0.062 * s, -0.064 * s, z), (0.056 * s + grow(z), 0.052 * s + grow(z), 0.056 * s + grow(z))))
            f = blend(0.045 * s, f, bust)
        cuts = ([above(low)] if low is not None else []) + ([below(high)] if high is not None else [])
        return both(0.008, f, *cuts) if cuts else f

    def arm(self, grow=0.0, to=1.0, pair=True):
        """Both arms. `to` counts joints: 1 ends at the elbow, 2 at the wrist."""
        a, b, c = self.shoulder, self.elbow, self.wrist
        r = self.arm_radii
        g = grow if isinstance(grow, (tuple, list)) else (grow,) * 5
        r = [x + y for x, y in zip(r, g)]
        points = [a, a + (b - a) * 0.45, b, b + (c - b) * 0.35, c]
        marks = [0, 0.45, 1, 1.35, 2]
        if to < 2:
            k = max(i for i, m in enumerate(marks) if m < to)
            t = (to - marks[k]) / (marks[k + 1] - marks[k])
            points = points[: k + 1] + [points[k] + (points[k + 1] - points[k]) * t]
            r = r[: k + 1] + [r[k] + (r[k + 1] - r[k]) * t]
        f = chain(points, r, 0.012 * self.scale)
        end, way = points[-1], points[-1] - points[-2]
        way = way / np.linalg.norm(way)
        # A sleeve ends flat.
        f = both(0.006, f, lambda p: (p - end) @ way)
        return mirrored(f) if pair else f

    def turned(self, p, by):
        """Points on the left turned about the shoulder, away from the body."""
        x, z = p[:, 0] - self.shoulder[0], p[:, 2] - self.shoulder[2]
        s, c = np.sin(by), np.cos(by)
        return np.column_stack([self.shoulder[0] + x * c - z * s, p[:, 1], self.shoulder[2] + x * s + z * c])

    def apart(self, arm):
        """One arm on its own, or a sleeve, as both arms away from the body."""
        return mirrored(lambda p: arm(self.turned(p, -APART)))

    def lowered(self, p, limb, along, n=None):
        """Points and normals of a piece with the arms away, once they hang."""
        by = -APART * np.clip(along, 0, 1) * (limb >= LEFT_ARM)
        side = np.where(limb == RIGHT_ARM, -1.0, 1.0)[:, None] ** np.array([1, 0, 0])
        if n is not None:
            n = (self.turned(n * side + self.shoulder, by) - self.shoulder) * side
        return self.turned(p * side, by) * side, n

    def leg(self, grow=0.0, low=None):
        a, b, c = self.hip, self.knee, self.ankle
        g = grow if isinstance(grow, (tuple, list)) else (grow,) * 5
        r = [x + y for x, y in zip(self.leg_radii, g)]
        calf = b + (c - b) * 0.32 + np.array([0, 0.014 * self.scale, 0])
        foot = c + np.array([0, 0, -0.06 * self.scale])
        f = chain([a, a + (b - a) * 0.35, b, calf, c, foot], [*r, r[4]], 0.02 * self.scale)
        f = both(0.006, f, above(low)) if low is not None else f
        return mirrored(f)

    # How the parts move

    def follow(self, p, apart=False):
        """The limb of each point, and how far down its joints it hangs: up to 1
        with the first joint, then the second, then the last. `apart` is for a
        piece that is made with the arms away from the body."""
        s, z = self.scale, p[:, 2]
        left = p[:, 0] > 0
        arm, leg = (self.away_ if apart else self.arm_)(p), self.leg_(p)
        rest = np.minimum(self.trunk_(p), leg)
        share = step(-0.012 * s, 0.026 * s, rest - arm) * (z > self.wrist[2] - 0.3 * s)
        share = np.where(z > self.shoulder[2] + 0.10 * s, 0, share)
        e = self.elbow[2]
        down = self.turned(np.abs(p) * [1, 0, 0] + p * [0, 1, 1], -APART)[:, 2] if apart else z
        arms = np.where(share >= 0.999, 1 + step(e + 0.05 * s, e - 0.05 * s, down), share)
        h, k, a = self.hip[2], self.knee[2], self.ankle[2]
        middle = 0.35 + 0.65 * step(0, 0.05 * s, np.abs(p[:, 0]))
        middle = np.where(z < h - 0.16 * s, 1, middle)
        top = step(h + 0.07 * s, h - 0.09 * s, z) * middle
        legs = np.where(top >= 0.999, 1 + step(k + 0.065 * s, k - 0.065 * s, z) + step(a + 0.035 * s, a - 0.015 * s, z), top)
        # Whatever hangs less from an arm than from a leg belongs to the leg.
        is_arm = share > np.minimum(top, 0.5)
        limb = np.where(is_arm, np.where(left, LEFT_ARM, RIGHT_ARM), np.where(top > 0, np.where(left, LEFT_LEG, RIGHT_LEG), BODY))
        return limb, np.where(is_arm, arms, legs)

    def hang(self, hem, most=0.6, apart=False):
        """A skirt: its hem swings `most` as far as the thighs. The arms in
        front of it keep to themselves."""
        s, top = self.scale, self.hip[2] + 0.05 * self.scale

        def f(p):
            limb, along = self.follow(p, apart)
            share = most * step(top, min(hem, top - 0.2 * s), p[:, 2]) * step(0, 0.10 * s, np.abs(p[:, 0]))
            skirt = p[:, 2] < top
            arms = limb >= LEFT_ARM
            own = np.where(p[:, 0] > 0, LEFT_LEG, RIGHT_LEG)
            return np.where(skirt & ~arms, own, limb), np.where(skirt & ~arms, share, along)

        return f

    @staticmethod
    def fixed(limb, along=0.0):
        """All of it follows one place on a limb."""
        return lambda p: (np.full(len(p), limb), np.full(len(p), float(along)))


# What previews paint the classes with.
SAMPLE = {"skin": 0xE3B491, "hair": 0x1E1815, "top": 0x7C93A8, "bottom": 0x3A4353}


def material(kind):
    """A preview of what the client's shader does with a class."""
    found = bpy.data.materials.get(kind)
    if found:
        return found
    out = bpy.data.materials.new(kind)
    out.use_nodes = True
    nodes, links = out.node_tree.nodes, out.node_tree.links
    shader = nodes["Principled BSDF"]
    own = nodes.new("ShaderNodeVertexColor")
    own.layer_name = "Colour"
    mix = nodes.new("ShaderNodeMix")
    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
    mix.inputs["Factor"].default_value = 1
    mix.inputs["B"].default_value = (*linear(SAMPLE.get(kind, 0xFFFFFF)), 1)
    links.new(own.outputs["Color"], mix.inputs["A"])
    links.new(mix.outputs["Result"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = {"skin": 0.55, "hair": 0.42}.get(kind, 0.85)
    return out
