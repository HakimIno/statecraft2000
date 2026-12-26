"""Nets, and clothes that hang like cloth. A garment is cut as soft shapes around
a body that holds its arms away. Then it falls on it in Blender's cloth simulation
while the arms come down."""
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

import bodies
from bodies import bone
from flesh import chain, linear, slope, thinned

SPREAD, HANG = 0.80, 0.12
WAYS = 48
ANGLES = np.arange(WAYS) * 2 * np.pi / WAYS
AROUND = np.column_stack([np.cos(ANGLES), np.sin(ANGLES)])


# Nets


def joined(tris, count, least=0.02):
    """Leave out crumbs: parts with a small share of all triangles."""
    name = np.arange(count)
    while True:
        low = name[tris].min(axis=1)
        new = name.copy()
        for k in range(3):
            np.minimum.at(new, name[tris[:, k]], low)
        new = new[new]
        if (new == name).all():
            break
        name = new
    size = np.bincount(name[tris[:, 0]], minlength=count)
    return tris[size[name[tris[:, 0]]] >= least * len(tris)]


def corners_normals(points, tris):
    a, b, c = (points[tris[:, k]] for k in range(3))
    n = np.cross(b - a, c - a)
    out = np.zeros_like(points)
    for k in range(3):
        np.add.at(out, tris[:, k], n)
    return out / np.maximum(np.linalg.norm(out, axis=1), 1e-12)[:, None]


def split(quads):
    t = np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])
    return t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]


def borders(tris):
    """The edges that only one triangle has, in its order."""
    e = np.concatenate([tris[:, [0, 1]], tris[:, [1, 2]], tris[:, [2, 0]]])
    _, back, count = np.unique(np.sort(e, axis=1), axis=0, return_inverse=True, return_counts=True)
    return e[count[back.ravel()] == 1]


def edges(tris):
    return np.unique(np.sort(np.concatenate([tris[:, [0, 1]], tris[:, [1, 2]], tris[:, [2, 0]]]), axis=1), axis=0)


class Net:
    """A piece of someone: corners that know their bones, and triangles."""

    def __init__(self, finish, points, tris, weights, tint=None, normals=None, rest=None, layer=0, field=None, cover=False, counts=(400, 100, 0), lip=0.0):
        self.finish, self.points, self.tris, self.weights = finish, points, tris, weights
        self.tint = np.ones((len(points), 3)) if tint is None else tint
        self.normals = corners_normals(points, tris) if normals is None else normals
        self.rest = points if rest is None else rest
        self.layer, self.field, self.cover, self.counts, self.lip = layer, field, cover, counts, lip
        self.whole, self.under = False, []
        self._tree = None

    @property
    def tree(self):
        if self._tree is None:
            self._tree = BVHTree.FromPolygons(self.points.tolist(), self.tris.tolist())
        return self._tree

    def kept(self, keep):
        """Only some of the triangles."""
        tris = self.tris[keep]
        used, tris = np.unique(tris, return_inverse=True)
        out = Net(self.finish, self.points[used], tris.reshape(-1, 3), self.weights[used], self.tint[used], self.normals[used], self.rest[used], self.layer, self.field, self.cover, self.counts, self.lip)
        return out

    def clipped(self, d):
        """What lies where `d`, a number for each corner, is below zero, with a clean edge."""
        inside = d <= 0
        t = self.tris
        full = inside[t].all(axis=1)
        some = inside[t].any(axis=1) & ~full
        held = [self.points, self.weights, self.tint, self.normals, self.rest]
        fresh, tris, made = [], [t[full]], {}
        start = len(self.points)

        def middle(a, b):
            key = (min(a, b), max(a, b))
            if key not in made:
                made[key] = start + len(fresh)
                fresh.append((a, b, d[a] / (d[a] - d[b])))
            return made[key]

        out = []
        for tri in t[some]:
            ring = []
            for k in range(3):
                a, b = int(tri[k]), int(tri[(k + 1) % 3])
                if inside[a]:
                    ring.append(a)
                if inside[a] != inside[b]:
                    ring.append(middle(a, b))
            out += [(ring[0], ring[k], ring[k + 1]) for k in range(1, len(ring) - 1)]
        if fresh:
            a, b, s = (np.array(v) for v in zip(*fresh))
            s = s[:, None]
            held = [np.concatenate([v, v[a] * (1 - s) + v[b] * s]) for v in held]
        tris = np.concatenate([tris[0], np.array(out, int).reshape(-1, 3)])
        used, tris = np.unique(tris, return_inverse=True)
        p, w, c, n, r = (v[used] for v in held)
        return Net(self.finish, p, tris.reshape(-1, 3), w, c, n, r, self.layer, self.field, self.cover, self.counts, self.lip)


def finer(net, region):
    """The part of a net near a region, in small triangles if the region is
    narrower than they are: a zip needs them, and a vest does not."""
    deep = -region(net.rest).min()
    rounds = 0 if deep > 0.020 else 1 if deep > 0.010 else 3
    for k in range(rounds + 1):
        d = region(net.rest)
        a, b, c = (net.rest[net.tris[:, i]] for i in range(3))
        long = np.maximum.reduce([np.linalg.norm(v, axis=1) for v in (a - b, b - c, c - a)])
        near = net.kept(d[net.tris].min(axis=1) < long * 1.1)
        if k == rounds or not len(near.tris):
            return near
        t, n = near.tris, len(near.points)
        e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), axis=1)
        e, back = np.unique(e, axis=0, return_inverse=True)
        ab, bc, ca = back.reshape(3, -1) + n
        mid = lambda v: np.concatenate([v, (v[e[:, 0]] + v[e[:, 1]]) / 2])
        tris = np.concatenate([np.column_stack(q) for q in ((t[:, 0], ab, ca), (ab, t[:, 1], bc), (ca, bc, t[:, 2]), (ab, bc, ca))])
        net = Net(near.finish, mid(near.points), tris, mid(near.weights), mid(near.tint), mid(near.normals), mid(near.rest), near.layer)
    return net


def nearest(tree, points, tris, p):
    """For points, where they are on a net: corners and their shares."""
    held, share = np.zeros((len(p), 3), int), np.zeros((len(p), 3))
    for i, q in enumerate(p.tolist()):
        spot, _, k, _ = tree.find_nearest(q)
        t = tris[k]
        a, b, c = points[t]
        u, v, w = b - a, c - a, np.array(spot) - a
        uu, uv, vv, wu, wv = u @ u, u @ v, v @ v, w @ u, w @ v
        low = max(uu * vv - uv * uv, 1e-18)
        s, r = (vv * wu - uv * wv) / low, (uu * wv - uv * wu) / low
        held[i], share[i] = t, np.clip((1 - s - r, s, r), 0, 1)
    return held, share / share.sum(axis=1, keepdims=True)


def smoothed(points, tris, rounds=2, by=0.5):
    """Take out the jitter of a simulation and keep the size."""
    e = edges(tris)
    rim = np.zeros(len(points), bool)
    rim[borders(tris).ravel()] = True
    count = np.bincount(e.ravel(), minlength=len(points)).clip(1)[:, None]
    for k in range(rounds * 2):
        total = np.zeros_like(points)
        np.add.at(total, e[:, 0], points[e[:, 1]])
        np.add.at(total, e[:, 1], points[e[:, 0]])
        way = (total / count - points) * (by if k % 2 == 0 else -by * 1.04)
        way[rim] = 0
        points = points + way
    # A hem is smoothed along itself.
    b = borders(tris)
    if len(b):
        count = np.bincount(b.ravel(), minlength=len(points)).clip(1)[:, None]
        for _ in range(5):
            total = np.zeros_like(points)
            np.add.at(total, b[:, 0], points[b[:, 1]])
            np.add.at(total, b[:, 1], points[b[:, 0]])
            points = np.where(rim[:, None], (points + total / count) / 2, points)
    return points


def hollows(points, tris, normals, rounds=3):
    """How deep each corner lies in a fold, about -1 to 1."""
    e = edges(tris)
    count = np.bincount(e.ravel(), minlength=len(points)).clip(1)

    def around(v):
        total = np.zeros_like(v)
        np.add.at(total, e[:, 0], v[e[:, 1]])
        np.add.at(total, e[:, 1], v[e[:, 0]])
        return total / (count[:, None] if v.ndim > 1 else count)

    wide = points
    for _ in range(4):
        wide = around(wide)
    deep = ((wide - points) * normals).sum(axis=1)
    rim = borders(tris).ravel()
    deep[rim] = 0
    for _ in range(rounds):
        deep = (deep + around(deep)) / 2
    return np.clip(deep / 0.0035, -1, 1)


# Shapes around a body


class Tube:
    """The outline of a part of a body by height, as cloth would span it."""

    def __init__(self, points, low, high, pitch=0.01):
        self.low, self.pitch = low, pitch
        self.n = int(np.ceil((high - low) / pitch)) + 1
        self.z = low + pitch * np.arange(self.n)
        reach = np.full((self.n, WAYS), np.nan)
        for k, z in enumerate(self.z):
            near = points[np.abs(points[:, 2] - z) < pitch * 1.2][:, :2]
            if len(near) > 5:
                reach[k] = (near @ AROUND.T).max(axis=0)
        known = np.nonzero(~np.isnan(reach[:, 0]))[0]
        for j in range(WAYS):
            reach[:, j] = np.interp(np.arange(self.n), known, reach[known, j])
        self.reach = reach

    def changed(self, reach):
        out = object.__new__(Tube)
        out.__dict__.update(self.__dict__)
        out.reach = reach
        return out

    def eased(self, ease):
        return self.changed(self.reach + (np.array([ease(z) for z in self.z])[:, None] if callable(ease) else ease))

    def hung(self, slope=0.10, start=None):
        """Cloth falls from what sticks out, and closes in by `slope` at most."""
        r = self.reach.copy()
        for k in range(self.n - 2, -1, -1):
            if start is None or self.z[k] < start:
                r[k] = np.maximum(r[k], r[k + 1] - slope * self.pitch)
        return self.changed(r)

    def flared(self, start, hem, by, waves=0, deep=0.0):
        """Wider from a height to the hem, in waves if asked."""
        t = np.clip((start - self.z) / (start - hem), 0, 1.1)[:, None]
        k = np.argmin(np.abs(self.z - start))
        r = np.where(self.z[:, None] < start, np.maximum(self.reach, self.reach[k]), self.reach)
        return self.changed(r + t**0.9 * (by + deep * np.cos(ANGLES * waves)))

    def field(self, p):
        t = np.clip((p[:, 2] - self.low) / self.pitch, 0, self.n - 1.001)
        k = t.astype(int)
        t = (t - k)[:, None]
        out = np.empty(len(p))
        for part in np.array_split(np.arange(len(p)), max(1, len(p) // 60000)):
            h = self.reach[k[part]] * (1 - t[part]) + self.reach[k[part] + 1] * t[part]
            out[part] = (p[part, :2] @ AROUND.T - h).max(axis=1)
        return out


def flip(p):
    """The left side stands for both."""
    return np.column_stack([np.abs(p[:, 0]), p[:, 1], p[:, 2]])


class Fitting:
    """A body with its arms away, and on the way down."""

    def __init__(self, **shape):
        self.away = bodies.Body(**shape, arms=SPREAD)
        self.steps = [bodies.Body(**shape, arms=a) for a in np.linspace(SPREAD, HANG, 7)[1:]]
        self.body = self.steps[-1]
        b = self.away
        self.s = b.top / 1.75
        self.hip = b.joint("thigh_l")[2]
        self.neck = b.joint("neck")
        self.shoulder = b.joint("upperarm_l")
        self.arm = b.share(*(f"{n}_{side}" for n in ("upperarm", "forearm", "hand") for side in "lr"))
        p = b.points
        # On the seam between both sides. The thighs come almost as close to it.
        middle = p[(np.abs(p[:, 0]) < 1e-4) & (p[:, 2] < self.hip + 0.02) & (p[:, 2] > self.hip - 0.25 * self.s)]
        self.crotch = middle[:, 2].min()
        self.tree = BVHTree.FromPolygons(b.points.tolist(), b.triangles.tolist())

    def weights(self, p):
        """How points of a garment follow the bones, by the skin under them."""
        held, share = nearest(self.tree, self.away.points, self.away.triangles, p)
        return (self.away.weights[held] * share[:, :, None]).sum(axis=1)

    def dense(self, mask):
        b = self.away
        q = b.points[b.faces[mask[b.faces].all(axis=1)]]
        middle = q.mean(axis=1)
        mids = [(q[:, k] + q[:, k - 1]) / 2 for k in range(4)]
        return np.concatenate([b.points[mask], middle, *mids, *[(m + middle) / 2 for m in mids]])

    def trunk(self, low, high):
        return Tube(self.dense((self.arm < 0.45) & (self.away.share("head") < 0.5)), low, high)

    def leg(self, low, high):
        # Trousers hang past the foot.
        mask = (self.away.share("thigh_l", "shin_l") > 0.6) & (self.away.points[:, 0] > 0)
        return Tube(self.dense(mask), low, high)

    def sleeve(self, ease, to):
        """Tubes round both arms and what lies past their end. 1 is the elbow
        and 2 the wrist, and `ease` goes by the same numbers."""
        b = self.away
        a, e, w = (b.joint(f"{n}_l") for n in ("upperarm", "forearm", "hand"))
        p = self.dense(b.share("upperarm_l", "forearm_l") > 0.6)
        spots, radii = [], []
        for m in (0, 0.3, 0.6, 1, 1.3, 1.65, 2, 2.3):
            c = a + (e - a) * m if m <= 1 else e + (w - e) * (m - 1)
            way = (e - a) if m < 1 else (w - e)
            way = way / np.linalg.norm(way)
            across = lambda q: q - np.outer(q @ way, way)
            near = p[np.abs((p - c) @ way) < 0.016]
            r = radii[-1] if radii else 0.05 * self.s
            if len(near) > 6 and m > 0:
                away = across(near - c)
                c = c + (away.min(axis=0) + away.max(axis=0)) / 2 if m <= 2 else c
                r = np.percentile(np.linalg.norm(across(near - c), axis=1), 92)
            spots.append(c)
            radii.append(r)
        radii = [r + ease(m) for r, m in zip(radii, (0, 0.3, 0.6, 1, 1.3, 1.65, 2, 2.3))]
        radii[0] = radii[1] * 1.02
        f = chain(spots, radii, 0.012)
        end = a + (e - a) * to if to <= 1 else e + (w - e) * (to - 1)
        way = (e - a) if to <= 1 else (w - e)
        way = way / np.linalg.norm(way)
        line = (e - a) / np.linalg.norm(e - a)

        def cuff(p):
            q = flip(p) - a
            off = np.linalg.norm(q - np.outer(q @ line, line), axis=1)
            return np.where((off < 0.125 * self.s) & (q[:, 0] > 0), (flip(p) - end) @ way, -1.0)

        return lambda p: f(flip(p)), cuff


# Cloth


def snapped(points, quads, d):
    """Cut a net where `d` is above zero: corners near the cut move onto it, so
    no splinters disturb the cloth."""
    e = np.unique(np.sort(np.concatenate([quads[:, [k, (k + 1) % 4]] for k in range(4)]), axis=1), axis=0)
    a, b = e.T
    cross = (d[a] > 0) != (d[b] > 0)
    a, b = a[cross], b[cross]
    t = d[a] / (d[a] - d[b])
    near = np.where(t < 0.5, a, b)
    spot = points[a] + (points[b] - points[a]) * t[:, None]
    p, d = points.copy(), d.copy()
    total, count = np.zeros_like(p), np.zeros(len(p))
    np.add.at(total, near, spot)
    np.add.at(count, near, 1)
    held = count > 0
    p[held], d[held] = total[held] / count[held][:, None], 0
    left = d[quads] <= 0
    faces = [quads[left.all(axis=1)]]
    # A corner cut off leaves a triangle, and not a notch.
    for f, ok in zip(quads[left.sum(axis=1) == 3], left[left.sum(axis=1) == 3]):
        three = f[ok]
        if (d[three] < 0).any():
            faces.append(np.array([[*three, three[2]]]))
    faces = np.concatenate(faces)
    # Corners that came to lie almost on each other become one: such short
    # threads are too stiff for the cloth.
    e = np.unique(np.sort(np.concatenate([faces[:, [k, (k + 1) % 4]] for k in range(4)]), axis=1), axis=0)
    long = np.linalg.norm(p[e[:, 0]] - p[e[:, 1]], axis=1)
    name = np.arange(len(p))
    for a, b in e[(long < 0.12 * np.median(long)) & (e[:, 0] != e[:, 1])]:
        if name[a] == a and name[b] == b:
            name[b] = a
    faces = name[faces]
    kinds = np.array([len(set(f)) for f in faces.tolist()])
    faces = np.array([f if n == 4 else (lambda q: [*q, q[2]])(list(dict.fromkeys(f))) for f, n in zip(faces.tolist(), kinds) if n > 2])
    used, back = np.unique(faces, return_inverse=True)
    return p[used], back.reshape(-1, 4)


def fresh(name, points, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points.tolist(), [], [list(dict.fromkeys(f)) for f in faces.tolist()])
    out = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(out)
    return out


def drape(fit, points, quads, pins, thick=0.004, frames=40, stiff=12.0, bend=0.4, mass=0.25, quality=5):
    """Let a garment fall on the body while its arms come down."""
    b = fit.away
    keep = (b.share("head") < 0.5) & (b.share("hand_l", "hand_r") < 0.9)
    collider = fresh("collider", b.points, b.faces[keep[b.faces].all(axis=1)])
    collider.shape_key_add(name="away")
    lowering, keys = 22, []
    for k, s in enumerate(fit.steps):
        key = collider.shape_key_add(name=f"{k}")
        key.data.foreach_set("co", s.points.ravel())
        keys.append(key)
    span = lowering / len(keys)
    for k, key in enumerate(keys):
        for f, v in ((1 + k * span, 0), (1 + (k + 1) * span, 1), (1 + (k + 2) * span, 0 if k + 1 < len(keys) else 1)):
            key.value = v
            key.keyframe_insert("value", frame=f)
    for curve in collider.data.shape_keys.animation_data.action.fcurves:
        for q in curve.keyframe_points:
            q.interpolation = "LINEAR"
    collider.modifiers.new("hit", "COLLISION")
    collider.collision.thickness_outer = thick
    collider.collision.thickness_inner = 0.03
    collider.collision.cloth_friction = 8
    cloth = fresh("cloth", points, quads)
    m = cloth.modifiers.new("cloth", "CLOTH")
    s = m.settings
    s.quality, s.mass, s.bending_stiffness, s.air_damping = quality, mass, bend, 2
    s.tension_stiffness = s.compression_stiffness = s.shear_stiffness = stiff
    s.tension_damping = s.compression_damping = s.shear_damping = 8
    group = cloth.vertex_groups.new(name="pin")
    for i in np.nonzero(pins > 0)[0]:
        group.add([int(i)], float(pins[i]), "REPLACE")
    s.vertex_group_mass = "pin"
    m.collision_settings.distance_min = 0.002
    m.point_cache.frame_start, m.point_cache.frame_end = 1, frames
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 1, frames
    for f in range(1, frames + 1):
        scene.frame_set(f)
    out = cloth.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    p = np.empty(len(out.vertices) * 3)
    out.vertices.foreach_get("co", p)
    for o in (cloth, collider):
        bpy.data.objects.remove(o)
    return p.reshape(-1, 3)


def pushed(points, inner, gap):
    """Points that lie outside another net by a gap."""
    out = points.copy()
    for i, q in enumerate(points.tolist()):
        spot, n, _, far = inner.tree.find_nearest(q, 0.05)
        if spot is None:
            continue
        d = (points[i] - np.array(spot)) @ np.array(n)
        if d < gap:
            out[i] = points[i] + np.array(n) * (gap - d)
    return out


# Someone


class Person:
    """Someone in the making."""

    # Triangles in detail, plainer and for the distance.
    MOST = (9500, 2500, 640)

    def __init__(self, name, **shape):
        self.name, self.fit = name, Fitting(**shape)
        self.body, self.s = self.fit.body, self.fit.s
        self.nets = []

    # How pieces follow the bones

    def fixed(self, name, share=None):
        def f(p):
            out = np.zeros((len(p), len(bodies.BONES)))
            out[:, bone(name)] = 1
            return out

        return f

    def sided(self, stem):
        def f(p):
            out = np.zeros((len(p), len(bodies.BONES)))
            left = p[:, 0] > 0
            out[left, bone(f"{stem}_l")] = 1
            out[~left, bone(f"{stem}_r")] = 1
            return out

        return f

    def add(self, net):
        self.nets.append(net)
        return net

    def wear(self, field, finish, box, count, colour=0xFFFFFF, size=0.008, follow=None, layer=6, cover=False, mid=None, far=None):
        """Put on a solid shape. `colour` is a number, or a function of the points
        that gives linear colours."""
        from flesh import skin

        points, quads = skin(field, *box, size)
        if not len(quads):
            raise ValueError(f"{self.name}: an empty {finish}")
        n = slope(field, points, 0.003)
        n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]
        tint = colour(points) if callable(colour) else np.tile(linear(colour), (len(points), 1))
        counts = (count, round(count * 0.27) if mid is None else mid, round(count * 0.055) if far is None else far)
        return self.add(Net(finish, points, joined(split(quads), len(points)), follow(points), tint, n, layer=layer, field=field, cover=cover, counts=counts))

    def patch(self, on, region, lift=0.003, finish="own", colour=0x1B1B1D, count=60, mid=0, far=0):
        """A thin piece on a garment, which ends under it. `region` is a field in
        the place that the garment was cut in, with the arms away."""
        net = finer(on, region)
        net = net.clipped(region(net.rest)) if len(net.tris) else net
        if not len(net.tris):
            raise ValueError(f"{self.name}: an empty patch")
        out = Net(finish, net.points + net.normals * lift, net.tris, net.weights, np.tile(linear(colour), (len(net.points), 1)) * np.clip(net.tint.mean(axis=1, keepdims=True), 0.7, 1.05), net.normals, net.rest, on.layer + 0.1, counts=(count, mid, far))
        on.under.append((region, mid, far))
        return self.add(out)

    # Everything together

    def hide(self):
        """Leave out what nobody can see."""
        nets = []
        for net in self.nets:
            # Broad patches take the place of the cloth under them.
            for region, mid, far in net.under:
                if mid and far:
                    cut = net.clipped(-region(net.rest) - 0.006 * self.s)
                    net.points, net.tris, net.weights, net.tint, net.normals, net.rest = cut.points, cut.tris, cut.weights, cut.tint, cut.normals, cut.rest
                    net._tree = None
                    # A hem that lies under another piece needs no turned edge.
                    net.lip = 0
        covers = []
        for net in self.nets:
            if net.cover:
                rim = np.unique(borders(net.tris))
                tree = KDTree(max(len(rim), 1))
                for k, i in enumerate(rim):
                    tree.insert(net.points[i].tolist(), k)
                tree.balance()
                covers.append((net, tree if len(rim) else None))
        for net in self.nets:
            if net.whole:
                nets.append(net)
                continue
            lost = np.zeros(len(net.points), bool)
            for other in self.nets:
                if other is not net and other.field is not None and net.layer < 1:
                    # Toes do not stick out of a shoe.
                    lost |= other.field(net.points) < (0.004 if other.layer < 2 else -0.0025)
            for other, rim in covers:
                if other is net or other.layer <= net.layer or int(other.layer) == int(net.layer):
                    continue
                for i in np.nonzero(~lost)[0]:
                    p, n = Vector(net.points[i]), Vector(net.normals[i])
                    if rim is not None and rim.find(p)[2] < 0.024 * self.s:
                        continue
                    if other.tree.ray_cast(p + n * 0.0005, n, 0.09)[0] is not None:
                        lost[i] = True
            if net.field is not None:
                # The inside of a hat or a shoe.
                for i in np.nonzero(~lost)[0]:
                    spot, n, _, far = self.skin_tree.find_nearest(net.points[i].tolist(), 0.12)
                    if spot is not None and (net.points[i] - np.array(spot)) @ np.array(n) < -0.006:
                        lost[i] = True
            keep = ~lost[net.tris].all(axis=1)
            if keep.any():
                nets.append(net if keep.all() else net.kept(keep))
        self.nets = nets

    @property
    def skin_tree(self):
        if not hasattr(self, "_skin"):
            self._skin = BVHTree.FromPolygons(self.body.points.tolist(), self.body.triangles.tolist())
        return self._skin

    def levels(self):
        """In detail, plainer and for the distance: each a list of pieces as
        `(finish, points, triangles, normals, colours with openness, weights)`."""
        self.hide()
        out = []
        for level, most in enumerate(self.MOST):
            parts = []
            share_ = min(1, most / sum(min(net.counts[level], len(net.tris)) for net in self.nets))
            for net in self.nets:
                want = round(net.counts[level] * share_)
                if want <= 0:
                    continue
                if len(net.tris) > want:
                    # With the arms down a sleeve touches the trunk. Where each
                    # corner belongs is only plain with the arms away.
                    p, t, r = thinned(net.points, net.tris, want, net.rest)
                    held, share = nearest(BVHTree.FromPolygons(net.rest.tolist(), net.tris.tolist()), net.rest, net.tris, r)
                else:
                    p, t = net.points, net.tris
                    held, share = np.repeat(np.arange(len(p))[:, None], 3, axis=1), np.tile([1.0, 0, 0], (len(p), 1))
                mix = lambda v: (v[held] * share[:, :, None]).sum(axis=1)
                n = mix(net.normals)
                n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]
                # Thin walls lend each other their sides.
                flat = corners_normals(p, t)
                n = np.where((n * flat).sum(axis=1)[:, None] < 0.2, flat, n)
                c, w = mix(net.tint), mix(net.weights)
                if net.lip and level < 2:
                    p, t, n, c, w = lipped(p, t, n, c, w, net.lip)
                parts.append([net.finish, p, t, n, c, w])
            out.append(parts)
        first = out[0]
        points, starts = np.concatenate([q[1] for q in first]), np.cumsum([0] + [len(q[1]) for q in first])
        tree = BVHTree.FromPolygons(points.tolist(), np.concatenate([q[2] + s for q, s in zip(first, starts)]).tolist())
        for parts in out:
            for q in parts:
                q[4] = np.column_stack([q[4], spread(openness(tree, q[1], q[3]), q[2])])
        return out


def lipped(p, t, n, c, w, deep):
    """Turn the edges of a garment inward, so that cloth looks thick."""
    e = borders(t)
    rim, back = np.unique(e, return_inverse=True)
    back = back.reshape(-1, 2) + len(p)
    inner = p[rim] - n[rim] * deep
    a, b = e.T
    c_, d_ = back.T
    t = np.concatenate([t, np.column_stack([b, a, c_]), np.column_stack([b, c_, d_])])
    return np.concatenate([p, inner]), t, np.concatenate([n, n[rim]]), np.concatenate([c, c[rim] * 0.55]), np.concatenate([w, w[rim]])


def spread(v, tris, rounds=2):
    """Numbers of corners, evened out with their neighbours."""
    e = edges(tris)
    count = np.bincount(e.ravel(), minlength=len(v)).clip(1).reshape(-1, *[1] * (v.ndim - 1))
    for _ in range(rounds):
        total = np.zeros_like(v)
        np.add.at(total, e[:, 0], v[e[:, 1]])
        np.add.at(total, e[:, 1], v[e[:, 0]])
        v = (v + total / count) / 2
    return v


def openness(tree, points, normals, count=36):
    """How open points are to the sky around them, by casting rays."""
    golden = np.pi * (3 - np.sqrt(5))
    rays = []
    for k in range(count):
        t = (k + 0.5) / count
        r, a = np.sqrt(t), golden * k
        rays.append(Vector((r * np.cos(a), r * np.sin(a), np.sqrt(1 - t))))
    out = np.empty(len(points))
    for i, (place, normal) in enumerate(zip(points, normals)):
        normal = Vector(normal)
        turn, start = normal.to_track_quat("Z", "Y"), Vector(place) + normal * 0.006
        free = 0.0
        for ray in rays:
            d = turn @ ray
            hit = tree.ray_cast(start, d, 0.4)[3]
            if hit is not None:
                free += 0.5 * hit / 0.4
            elif d.z < 0 and start.z / -d.z < 1.0:
                free += 0.5 + 0.4 * start.z / -d.z
            else:
                free += 1
        out[i] = 0.2 + 0.8 * free / count
    return out
