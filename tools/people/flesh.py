"""Soft shapes and nets for Blender's Python module, in metres.

Blender space: people face -Y, X runs to their left and Z up from the ground.
The files turn the front into the client's +Z.

A `field` is a function that tells for many points how far each one lies outside
a shape. Fields flow into each other without a seam. `skin` turns one into a net.
"""
import math

import bpy  # Provides mathutils, so it comes first.
import numpy as np

# Surface classes, which are the names of the materials. The client gives each
# person a colour for all but `own`.
CLASSES = ("own", "skin", "hair", "top", "bottom")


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


def thinned(points, faces, wanted, carry=None):
    """Fewer triangles, more of them where it bends. `carry` is a second place of
    each corner, which the corners that are left keep."""
    mesh = bpy.data.meshes.new("raw")
    mesh.from_pydata(points.tolist(), [], faces.tolist())
    if carry is not None:
        mesh.attributes.new("carry", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", carry.astype(np.float32).ravel())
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
    held = np.empty(len(out.vertices) * 3)
    if carry is not None:
        out.attributes["carry"].data.foreach_get("vector", held)
    thing.to_mesh_clear()
    bpy.data.objects.remove(thing)
    bpy.data.meshes.remove(mesh)
    if carry is not None:
        return p.reshape(-1, 3), t.reshape(-1, 3), held.reshape(-1, 3)
    return p.reshape(-1, 3), t.reshape(-1, 3)


def linear(colour):
    return np.array([((colour >> s & 255) / 255) ** 2.2 for s in (16, 8, 0)])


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
