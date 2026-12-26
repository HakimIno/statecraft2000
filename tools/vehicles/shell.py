"""Vehicle parts for Blender's Python module, in metres.

Blender space: noses face -Y, X runs to the driver's left and Z up from the
road. The glTF exporter turns the nose into the client's +Z.

A `Model` collects faces. A `Shell` is a curved body: a half outline seen from
above, repeated at several heights and mirrored. Lamps, glass and seams are
patches laid on a shell, so they follow its curves. Every face carries a
`Finish`: one of the client's surface classes and a colour of its own.
"""
import math
import random
from bisect import bisect_right
from typing import NamedTuple

import bpy  # Provides mathutils, so it comes first.
from mathutils import Vector
from mathutils.bvhtree import BVHTree


class Finish(NamedTuple):
    """`paint` and `band` are multiplied by the two colours of each vehicle.
    The other classes keep their own colour."""

    kind: str
    colour: int = 0xFFFFFF


PAINT = Finish("paint")
BAND = Finish("band")
GLASS = Finish("glass", 0x141A1E)
BLACK = Finish("matte", 0x16181A)
TRIM = Finish("matte", 0x2A2D30)
GREY = Finish("matte", 0x6C7174)
RUBBER = Finish("matte", 0x131415)
SHADE = Finish("matte", 0x08090A)
SEAM = Finish("matte", 0x1B1D1F)
CHROME = Finish("chrome", 0xC9CDD0)
ALLOY = Finish("chrome", 0x9BA0A5)
STEEL = Finish("chrome", 0x7F868B)
HEAD = Finish("lamp", 0xF4F3EA)
TAIL = Finish("lamp", 0xB0140F)
AMBER = Finish("lamp", 0xE8830E)
# The bowl of a lamp behind its glass, and the ink on a plate.
BOWL = Finish("chrome", 0x8F969B)
INK = Finish("matte", 0x24324A)
PLATE = Finish("matte", 0xE9E8E0)
WHITE = Finish("matte", 0xEDEBE4)


def spline(points):
    """Heights along a line, rounded where it bends: `f(y)` through `[(y, z)]`."""
    ys = [p[0] for p in points]

    def at(y):
        if y <= ys[0]:
            return points[0][1]
        if y >= ys[-1]:
            return points[-1][1]
        k = bisect_right(ys, y) - 1
        (a, p), (b, q) = points[k], points[k + 1]
        return p + (q - p) * (y - a) / (b - a)

    return at


def softened(points, r=0.02, n=3):
    """A shape with round corners. A corner may bring its own radius."""
    out, count = [], len(points)
    radii = [p[2] if len(p) > 2 else r for p in points]
    points = [p[:2] for p in points]
    for i, ((x, y), r) in enumerate(zip(points, radii)):
        if r == 0:
            out.append((x, y))
            continue
        (a, b), (c, d) = points[i - 1], points[(i + 1) % count]
        first, last = math.hypot(a - x, b - y), math.hypot(c - x, d - y)
        s, t = min(r, first * 0.45) / first, min(r, last * 0.45) / last
        p, q = (x + (a - x) * s, y + (b - y) * s), (x + (c - x) * t, y + (d - y) * t)
        for k in range(n + 1):
            e = k / n
            u, v, w = (1 - e) ** 2, 2 * e * (1 - e), e * e
            out.append((u * p[0] + v * x + w * q[0], u * p[1] + v * y + w * q[1]))
    return out


def round_(x, y, r, n=10):
    return [(x + r * math.cos(2 * math.pi * k / n), y + r * math.sin(2 * math.pi * k / n)) for k in range(n)]


def inset(shape, d, middle=False):
    """A shape drawn in by `d`, or grown where it is below zero. One that ends in the
    `middle` of the body stays there."""
    low, high = (tuple(f(p[k] for p in shape) for k in (0, 1)) for f in (min, max))
    if middle:
        low = (-high[0], low[1])
    out = []
    for p in shape:
        q = [(low[k] + high[k]) / 2 + (p[k] - (low[k] + high[k]) / 2) * (1 - 2 * d / (high[k] - low[k])) for k in (0, 1)]
        out.append((*q, *p[2:]))
    return out


def outline(front, back, half, nose=(0.08, 0.4, 0.4), tail=(0.06, 0.3, 0.3), stops=(), parts=None, fine=True, waist=0.0):
    """Half a plan, from the middle of the nose round to the middle of the
    tail, as `(x, y, nx, ny)`. An end is its bow and the two radii of its
    corners. `stops` are places along the side that need a point. With `parts`
    the side has that many equal parts instead, so two plans can be joined."""
    across, round_ = (3, 5) if fine else (1, 2)

    def end(y, way, bow, rx, ry):
        flat = half - rx
        rise = lambda x: bow * (x / half) ** 2
        out = [(flat * k / across, y + way * rise(flat * k / across)) for k in range(across + 1)]
        base = rise(flat)
        for k in range(1, round_ + 1):
            a = math.pi / 2 * k / round_
            out.append((flat + rx * math.sin(a), y + way * (base + ry * (1 - math.cos(a)))))
        return out

    first, last = end(front, 1, *nose), end(back, -1, *tail)
    low, high = first[-1][1], last[-1][1]
    if parts:
        middle = [(half, low + (high - low) * k / parts) for k in range(1, parts)]
    else:
        middle = [(half, y) for y in sorted(set(stops)) if low + 0.002 < y < high - 0.002]
    points = first + middle + last[::-1]
    centre, reach = (front + back) / 2, (back - front) / 2
    points = [(x * (1 - waist * ((y - centre) / reach) ** 2), y) for x, y in points]
    out = []
    for i, (x, y) in enumerate(points):
        if i in (0, len(points) - 1):
            out.append((0.0, y, 0.0, -1.0 if i == 0 else 1.0))
            continue
        (a, b), (c, d) = points[i - 1], points[i + 1]
        size = math.hypot(c - a, d - b)
        out.append((x, y, (d - b) / size, -(c - a) / size))
    return out


class Shell:
    """A body skin. `grid[level][station]` holds points of the half with x >= 0."""

    def __init__(self, grid):
        self.grid = grid
        self.levels, self.stations = len(grid), len(grid[0])

    def at(self, u, v):
        i, j = min(int(u), self.stations - 2), min(int(v), self.levels - 2)
        a, b = u - i, v - j
        g = self.grid
        low = g[j][i].lerp(g[j][i + 1], a)
        return low.lerp(g[j + 1][i].lerp(g[j + 1][i + 1], a), b)

    def normal(self, u, v):
        e = 0.05
        across = self.at(min(u + e, self.stations - 1), v) - self.at(max(u - e, 0), v)
        up = self.at(u, min(v + e, self.levels - 1)) - self.at(u, max(v - e, 0))
        n = across.cross(up)
        return n.normalized() if n.length > 1e-9 else Vector((1, 0, 0))

    def level(self, u, z):
        """The level coordinate at height `z` above station `u`."""
        heights = [self.at(u, j).z for j in range(self.levels)]
        for j in range(self.levels - 1):
            if heights[j + 1] >= z > heights[j] - 1e-9 and heights[j + 1] - heights[j] > 1e-6:
                return j + max(0.0, (z - heights[j]) / (heights[j + 1] - heights[j]))
        return 0.0 if z <= heights[0] else float(self.levels - 1)

    def _arcs(self):
        if not hasattr(self, "arcs"):
            row, self.arcs = self.grid[self.levels // 2], [0.0]
            for a, b in zip(row, row[1:]):
                self.arcs.append(self.arcs[-1] + math.hypot(b.x - a.x, b.y - a.y))
        return self.arcs

    def round(self, a):
        """The station `a` metres around the body from the middle of its nose."""
        arcs = self._arcs()
        k = max(0, min(bisect_right(arcs, a) - 1, self.stations - 2))
        return k + max(0.0, min(1.0, (a - arcs[k]) / max(arcs[k + 1] - arcs[k], 1e-9)))

    def behind(self, a):
        """The station `a` metres around the body from the middle of its tail."""
        return self.round(self._arcs()[-1] - a)

    def metres(self, u):
        """How far a station lies from the middle of the nose."""
        arcs, k = self._arcs(), min(int(u), self.stations - 2)
        return arcs[k] + (arcs[k + 1] - arcs[k]) * (u - k)

    def _find(self, along, wanted, order):
        for i in order:
            a, b = along(i), along(i + 1)
            if min(a, b) - 1e-9 <= wanted <= max(a, b) + 1e-9 and abs(b - a) > 1e-9:
                return i + (wanted - a) / (b - a)
        near = min((abs(along(k) - wanted), k) for i in order for k in (i, i + 1))
        return float(near[1])

    def side(self, y, z=None):
        """The station coordinate of `y` along the side."""
        j = self.levels // 2 if z is None else None
        row = lambda i: (self.grid[j][i] if j is not None else self.at(i, self.level(i, z))).y
        half = max(p.x for p in self.grid[self.levels // 2])
        wide = [i for i in range(self.stations - 1) if self.grid[self.levels // 2][i].x + self.grid[self.levels // 2][i + 1].x > half]
        return self._find(row, y, wide)

    def nose(self, x):
        return self._find(lambda i: self.grid[self.levels // 2][i].x, x, range(self.stations - 1))

    def tail(self, x):
        return self._find(lambda i: self.grid[self.levels // 2][i].x, x, range(self.stations - 2, -1, -1))


class Wheel(NamedTuple):
    y: float
    radius: float = 0.31
    x: float = 0.72
    width: float = 0.2
    style: str = "alloy"
    # Two tyres side by side at each end of the axle.
    twin: bool = False


class Model:
    def __init__(self, name, fine=True):
        """A model that is not `fine` is the plain one for the distance."""
        self.name, self.fine = name, fine
        self.points, self.faces = [], []
        # What the windows show, see `cabin`.
        self.room = GLASS
        self.random = random.Random(name)

    # Faces

    def mesh(self, points, faces, finish, smooth=False, solid=True):
        """`solid` faces shade their surroundings. Patches do not."""
        if finish == GLASS:
            finish = self.room
        start = len(self.points)
        self.points.extend(Vector(p) for p in points)
        for face in faces:
            self.faces.append(([start + k for k in face], finish, smooth, solid))

    def cabin(self, belt, front, rows, half):
        """Tell the client what stands behind the windows that follow: seats in `rows`
        from `front`, the place of the backs of the first, between walls `half` apart
        from the middle. `belt` is the height of the sills. Stands in place of the
        colour of the glass, and `inside` in the client's shader reads it."""
        belt, front = round(belt * 60), round((6.4 - front) * 20 - 0.5)
        wide = max(0, min(15, round((half - 0.55) / 0.06)))
        self.room = Finish("glass", belt << 16 | max(0, min(255, front)) << 8 | min(15, rows) << 4 | wide)

    def quad(self, points, finish, solid=False):
        self.mesh(points, [range(len(points))], finish, solid=solid)

    def box(self, x, y, z, w, d, h, finish, top=None, taper=0.0):
        """A block standing on `z`, narrower at its top by `taper`."""
        a, b, c, e = w / 2, d / 2, w / 2 - taper, d / 2 - taper
        ring = [(x + s * a, y + t * b, z) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        ring += [(x + s * c, y + t * e, z + h) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        self.mesh(ring, [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (3, 2, 1, 0)], finish)
        self.mesh(ring[4:], [(0, 1, 2, 3)], top or finish)

    def pair(self, x, y, z, w, d, h, finish, **options):
        """The same block on both sides."""
        for s in (-1, 1):
            self.box(s * x, y, z, w, d, h, finish, **options)

    def lathe(self, centre, axis, profile, finish, steps=14, smooth=True, turn=0.0, solid=True):
        """Spin `[(radius, along), ...]` around an axis."""
        axis = Vector(axis).normalized()
        side = axis.cross(Vector((0, 0, 1)) if abs(axis.z) < 0.9 else Vector((0, 1, 0))).normalized()
        over = axis.cross(side)
        centre = Vector(centre)
        points = []
        for r, along in profile:
            for i in range(steps):
                a = 2 * math.pi * i / steps + turn
                points.append(centre + axis * along + (side * math.cos(a) + over * math.sin(a)) * r)
        faces = []
        for k in range(len(profile) - 1):
            for i in range(steps):
                j = (i + 1) % steps
                faces.append((k * steps + i, k * steps + j, (k + 1) * steps + j, (k + 1) * steps + i))
        self.mesh(points, faces, finish, smooth, solid)

    def disc(self, centre, axis, radius, finish, steps=14, solid=False):
        axis = Vector(axis).normalized()
        side = axis.cross(Vector((0, 0, 1)) if abs(axis.z) < 0.9 else Vector((0, 1, 0))).normalized()
        over = axis.cross(side)
        turn = [2 * math.pi * i / steps for i in range(steps)]
        self.quad([Vector(centre) + (side * math.cos(a) + over * math.sin(a)) * radius for a in turn], finish, solid)

    def tube(self, path, radius, finish, steps=5):
        """A bar along a path. `radius` may be a list, one for each point."""
        path = [Vector(p) for p in path]
        steps = steps if self.fine else 3
        points, faces = [], []
        for i, p in enumerate(path):
            way = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            side = way.cross(Vector((0, 0, 1)) if abs(way.z) < 0.9 else Vector((1, 0, 0))).normalized()
            over = side.cross(way)
            r = radius[i] if isinstance(radius, (list, tuple)) else radius
            points += [p + (side * math.cos(a) + over * math.sin(a)) * r for a in (2 * math.pi * k / steps for k in range(steps))]
        for i in range(len(path) - 1):
            for k in range(steps):
                j = (k + 1) % steps
                faces.append((i * steps + j, i * steps + k, (i + 1) * steps + k, (i + 1) * steps + j))
        faces.append(tuple(range(steps)))
        faces.append(tuple((len(path) - 1) * steps + k for k in range(steps))[::-1])
        self.mesh(points, faces, finish, True)

    def ball(self, centre, radii, finish, steps=9, rings=5):
        """An ellipsoid."""
        steps, rings = (steps, rings) if self.fine else (6, 3)
        centre, (a, b, c) = Vector(centre), radii
        points = [centre + Vector((0, 0, -c))]
        for k in range(1, rings):
            t = math.pi * k / rings - math.pi / 2
            for i in range(steps):
                s = 2 * math.pi * i / steps
                points.append(centre + Vector((a * math.cos(t) * math.cos(s), b * math.cos(t) * math.sin(s), c * math.sin(t))))
        points.append(centre + Vector((0, 0, c)))
        faces = [(0, 1 + (i + 1) % steps, 1 + i) for i in range(steps)]
        for k in range(rings - 2):
            low, high = 1 + k * steps, 1 + (k + 1) * steps
            faces += [(low + i, low + (i + 1) % steps, high + (i + 1) % steps, high + i) for i in range(steps)]
        last, top = 1 + (rings - 2) * steps, len(points) - 1
        faces += [(last + i, last + (i + 1) % steps, top) for i in range(steps)]
        self.mesh(points, faces, finish, True)

    # Shells

    def skin(self, grid, finish, cap=None, crown=0.0, floor=None):
        """Add both halves of a shell. `cap` closes its top with a curved
        lid, `floor` its underside."""
        rows, count = len(grid), len(grid[0])
        grid = [[Vector(p) for p in row] for row in grid]
        points, index = [], {}
        for s in (1, -1):
            for j in range(rows):
                for i in range(count):
                    p = grid[j][i]
                    if s < 0 and abs(p.x) < 1e-9:
                        index[s, j, i] = index[1, j, i]
                        continue
                    index[s, j, i] = len(points)
                    points.append(Vector((s * p.x, p.y, p.z)))
        faces = []
        for s in (1, -1):
            for j in range(rows - 1):
                for i in range(count - 1):
                    ring = [index[s, j, i], index[s, j, i + 1], index[s, j + 1, i + 1], index[s, j + 1, i]]
                    self._add(faces, points, ring if s > 0 else ring[::-1])
        lid = []
        if cap:
            strips = [-1, -0.62, 0, 0.62, 1] if self.fine else [-1, 0, 1]
            top = []
            for i in range(count):
                p = grid[-1][i]
                row = []
                for t in strips:
                    if abs(t) == 1:
                        row.append(index[int(t), rows - 1, i])
                    elif p.x < 1e-9:
                        row.append(index[1, rows - 1, i])
                    else:
                        row.append(len(points))
                        points.append(Vector((t * p.x, p.y, p.z + crown * (1 - t * t) * min(1, p.x / 0.5))))
                top.append(row)
            for a, b in zip(top, top[1:]):
                for k in range(len(strips) - 1):
                    self._add(lid, points, [a[k], a[k + 1], b[k + 1], b[k]])
        if cap == finish:
            faces, lid = faces + lid, []
        self.mesh(points, faces, finish, True)
        if lid:
            # The lid keeps the same points, so its edge stays closed.
            start = len(self.points) - len(points)
            self.faces += [([start + k for k in f], cap, True, True) for f in lid]
        if floor:
            ring = [p for p in grid[0]] + [Vector((-p.x, p.y, p.z)) for p in grid[0][-2:0:-1]]
            low = min(p.z for p in ring) + 0.02
            self.quad([(p.x * 0.94, p.y * 0.97, low) for p in ring], floor, solid=True)
        return Shell(grid)

    @staticmethod
    def _add(faces, points, ring):
        """Drop doubled corners, and faces without an area."""
        out = []
        for k in ring:
            if not out or (points[k] - points[out[-1]]).length > 1e-5:
                out.append(k)
        while len(out) > 1 and (points[out[0]] - points[out[-1]]).length < 1e-5:
            out.pop()
        if len(out) > 2:
            faces.append(tuple(out))

    def patch(self, shell, u, z, finish, lift=0.007, sides=(1, -1), rows=False):
        """Lay a panel on a shell, between two stations and two heights. Each
        height may be a pair, one for either end. With `rows` they are level
        coordinates instead of metres."""
        (u0, u1), (z0, z1) = u, z
        z0, z1 = (h if isinstance(h, (tuple, list)) else (h, h) for h in (z0, z1))
        us = [u0] + [float(k) for k in range(math.floor(u0) + 1, math.ceil(u1)) if u0 + 1e-3 < k < u1 - 1e-3] + [u1]
        columns = []
        for q in us:
            t = (q - u0) / max(u1 - u0, 1e-9)
            wanted = [h[0] + (h[1] - h[0]) * t for h in (z0, z1)]
            columns.append(wanted if rows else [shell.level(q, h) for h in wanted])
        low, high = min(c[0] for c in columns), max(c[1] for c in columns)
        inner = [k for k in range(math.floor(low) + 1, math.ceil(high))]
        for s in sides:
            points, faces = [], []
            for q, (a, b) in zip(us, columns):
                for v in [a, *[min(max(k, a), b) for k in inner], b]:
                    p = shell.at(q, v) + shell.normal(q, v) * lift
                    points.append((s * p.x if q > 1e-6 or p.x > 1e-6 else 0.0, p.y, p.z))
            rows = len(inner) + 2
            at = [Vector(p) for p in points]
            for i in range(len(us) - 1):
                for j in range(rows - 1):
                    ring = [i * rows + j, (i + 1) * rows + j, (i + 1) * rows + j + 1, i * rows + j + 1]
                    self._add(faces, at, ring if s > 0 else ring[::-1])
            self.mesh(points, faces, finish, True, solid=False)

    def badge(self, shell, shape, finish, lift=0.007, sides=(1, -1), tail=False, fine=0.07):
        """Lay a shape on a shell. Its corners are metres around the body from the middle
        of the nose, or of the tail, and heights."""
        outline_ = []
        for (a, b), (c, d) in zip(shape, [*shape[1:], shape[0]]):
            parts = max(1, math.ceil(math.hypot(c - a, d - b) / fine))
            outline_ += [(a + (c - a) * k / parts, b + (d - b) * k / parts) for k in range(parts)]
        middle = [sum(p[k] for p in outline_) / len(outline_) for k in (0, 1)]
        reach = max(math.hypot(a - middle[0], b - middle[1]) for a, b in outline_)
        rings = [1 - k / math.ceil(reach / (1.6 * fine)) for k in range(math.ceil(reach / (1.6 * fine)))]
        way = shell.behind if tail else shell.round
        for s in sides:
            points = []
            for a, b in [(middle[0] + (a - middle[0]) * r, middle[1] + (b - middle[1]) * r) for r in rings for a, b in outline_] + [middle]:
                u = way(max(a, 0.0))
                v = shell.level(u, b)
                p = shell.at(u, v) + shell.normal(u, v) * lift
                points.append(Vector((s * p.x if a > 1e-6 else 0.0, p.y, p.z)))
            n, faces = len(outline_), []
            for k in range(len(rings) - 1):
                faces += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
            last = (len(rings) - 1) * n
            faces += [(last + i, last + (i + 1) % n, len(points) - 1) for i in range(n)]
            # The outside of the shape has to look away from the body.
            u = way(max(middle[0], 0.0))
            out = shell.normal(u, shell.level(u, middle[1]))
            out = Vector((s * out.x, out.y, out.z))
            seen = sum(((points[f[1]] - points[f[0]]).cross(points[f[2]] - points[f[0]]).dot(out) for f in faces), 0.0)
            kept = []
            for f in faces:
                self._add(kept, points, f if seen > 0 else f[::-1])
            self.mesh(points, kept, finish, True, solid=False)

    def trace(self, shell, path, width=0.012, finish=SEAM, lift=0.006, sides=(1, -1), tail=False):
        """A thin line on a shell through places given as for `badge`: a gap between two
        panels, or a moulding."""
        if not self.fine:
            return
        way, points = shell.behind if tail else shell.round, []
        for (a, b), (c, d) in zip(path, path[1:]):
            parts = max(1, math.ceil(abs(c - a) / 0.06), math.ceil(abs(d - b) / 0.10))
            points += [(a + (c - a) * k / parts, b + (d - b) * k / parts) for k in range(parts)]
        points.append(path[-1])
        places = []
        for a, b in points:
            u = way(max(a, 0.0))
            v = shell.level(u, b)
            places.append((shell.at(u, v), shell.normal(u, v)))
        self._ribbon(places, width, finish, lift, sides)

    def _ribbon(self, places, width, finish, lift, sides):
        for s in sides:
            points = []
            for k, (p, n) in enumerate(places):
                a, b = places[max(k - 1, 0)][0], places[min(k + 1, len(places) - 1)][0]
                across = (b - a).cross(n).normalized() * (width / 2)
                for q in (p + across + n * lift, p - across + n * lift):
                    points.append((s * q.x, q.y, q.z))
            faces = [(2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1) for k in range(len(places) - 1)]
            p, n = Vector(points[0]), Vector((s * places[0][1].x, places[0][1].y, places[0][1].z))
            up = (Vector(points[2]) - p).cross(Vector(points[3]) - p).dot(n)
            self.mesh(points, faces if up > 0 else [f[::-1] for f in faces], finish, True, solid=False)

    def drape(self, path, width=0.012, finish=SEAM, lift=0.004, sides=(1, -1), way=(0, 0, -1)):
        """The same on whatever lies below a path, such as a bonnet."""
        if not self.fine:
            return
        lay = self.under(way)
        points = []
        for a, b in zip(path, path[1:]):
            a, b = Vector(a), Vector(b)
            parts = max(1, math.ceil((b - a).length / 0.10))
            points += [a.lerp(b, k / parts) for k in range(parts)]
        places = [q for q in (lay(p) for p in [*points, Vector(path[-1])]) if q]
        if len(places) > 1:
            self._ribbon(places, width, finish, lift, sides)

    def under(self, way=(0, 0, -1)):
        """A function that finds what a ray along `way` through a place meets first, and
        which way that looks."""
        solid = [f[0] for f in self.faces if f[3]]
        tree = BVHTree.FromPolygons([tuple(p) for p in self.points], solid)
        way = Vector(way).normalized()

        def lay(p):
            hit, n, _, _ = tree.ray_cast(Vector(p) - way * 6, way, 12)
            return None if hit is None else (hit, -n if n.dot(way) > 0 else n)

        return lay

    def plate(self, y, z, way, w=0.33, h=0.12, lean=0.0):
        """A number plate in its frame, with something written on it. `way` is -1 at the
        nose and 1 at the tail."""
        if not self.fine:
            return
        at = lambda u, v, out: (u, y + way * out - lean * v, z + v)
        side = 1 if way < 0 else -1
        ring = lambda a, b, c, d, out: [at(p * side, q, out) for p, q in ((a, b), (c, b), (c, d), (a, d))]
        front = ring(-w / 2, 0, w / 2, h, 0.016)
        back = ring(-w / 2, 0, w / 2, h, -0.03)
        self.quad(front, BLACK)
        for k in range(4):
            self.quad([front[k], back[k], back[(k + 1) % 4], front[(k + 1) % 4]], BLACK)
        self.quad(ring(-w / 2 + 0.010, 0.010, w / 2 - 0.010, h - 0.010, 0.018), PLATE)
        count = 7
        wide = (w - 0.05) / count
        for k in range(count):
            if k == 2:
                self.quad(ring(-0.004 - w / 2 + 0.025 + (k + 0.5) * wide, h * 0.46, 0.004 - w / 2 + 0.025 + (k + 0.5) * wide, h * 0.54, 0.0195), INK)
                continue
            u0, u1 = -w / 2 + 0.025 + k * wide + 0.005, -w / 2 + 0.025 + (k + 1) * wide - 0.005
            v0, v1, t = h * 0.24, h * 0.78, 0.008
            strokes = [(u0, v0, u0 + t, v1), (u1 - t, v0, u1, v1), (u0, v1 - t, u1, v1), (u0, v0, u1, v0 + t), (u0, (v0 + v1 - t) / 2, u1, (v0 + v1 + t) / 2)]
            for a in self.random.sample(strokes, 3):
                self.quad(ring(*a, 0.0195), INK)

    def seam(self, shell, y, z, width=0.014, sides=(1, -1), finish=SEAM):
        """A gap between panels, straight up the side at `y`."""
        if self.fine:
            self.patch(shell, (shell.side(y - width / 2), shell.side(y + width / 2)), z, finish, 0.004, sides)

    # Shared parts

    def wheel(self, w):
        for s in (-1, 1):
            tyres = [w.x, w.x - w.width * 1.15] if w.twin else [w.x]
            for k, x in enumerate(tyres):
                self.tyre((s * x, w.y, w.radius), s, w, k == 0)

    def tyre(self, centre, s, w, outer=True):
        r, half = w.radius, w.width / 2
        steps = 20 if self.fine else 8
        if not self.fine:
            self.lathe(centre, (s, 0, 0), [(r, -half), (r, half)], RUBBER, steps)
            self.disc((centre[0] + s * half, centre[1], centre[2]), (s, 0, 0), r, RUBBER, steps)
            self.disc((centre[0] + s * (half + 0.004), centre[1], centre[2]), (s, 0, 0), r * 0.62, ALLOY if w.style != "steel" else GREY, steps)
            return
        rim = r * (0.66 if w.style != "wire" else 0.84)
        self.lathe(
            centre, (s, 0, 0),
            [(rim, -half + 0.02), (r - 0.035, -half), (r - 0.006, -half + 0.022), (r, half - 0.045), (r - 0.006, half - 0.022), (r - 0.035, half), (rim + 0.012, half - 0.004), (rim, half - 0.014)],
            RUBBER, steps,
        )
        if not outer:
            return
        deep = half - 0.045
        self.lathe(centre, (s, 0, 0), [(rim, half - 0.012), (rim * 0.955, half - 0.018), (rim * 0.92, deep - 0.05)], ALLOY, steps)
        face = lambda out: (centre[0] + s * out, centre[1], centre[2])
        if w.style == "alloy":
            self.brake(face, s, deep, rim, steps)
            for k in range(5):
                a = 2 * math.pi * k / 5
                self.spoke(centre, s, deep + 0.012, a, 0.17, 0.12, rim * 0.96, ALLOY)
            self.lathe(face(deep), (s, 0, 0), [(rim * 0.27, 0), (rim * 0.24, 0.024), (0, 0.030)], ALLOY, 10)
        elif w.style == "multi":
            self.brake(face, s, deep, rim, steps)
            for k in range(9):
                self.spoke(centre, s, deep + 0.012, 2 * math.pi * k / 9, 0.10, 0.06, rim * 0.96, ALLOY)
            self.lathe(face(deep), (s, 0, 0), [(rim * 0.29, 0), (rim * 0.26, 0.024), (0, 0.030)], ALLOY, 10)
        elif w.style == "steel":
            # A pressed cover with slots around it.
            self.lathe(face(deep), (s, 0, 0), [(rim * 0.95, -0.004), (rim * 0.70, 0.018), (rim * 0.38, 0.012), (0, 0.022)], Finish("chrome", 0x8D9398), steps)
            for k in range(8):
                a = 2 * math.pi * k / 8
                at_ = Vector(face(deep + 0.014)) + Vector((0, math.cos(a), math.sin(a))) * rim * 0.80
                self.disc(at_, (s, 0, 0), rim * 0.085, SHADE, 6)
        elif w.style == "aero":
            # A smooth cover that leaves five slits to the brake.
            self.lathe(face(deep), (s, 0, 0), [(rim * 0.95, -0.004), (rim * 0.86, 0.016), (rim * 0.30, 0.022), (0, 0.026)], Finish("chrome", 0x6E7479), steps)
            for k in range(5):
                a = 2 * math.pi * k / 5
                way, side = Vector((0, math.cos(a), math.sin(a))), Vector((0, -math.sin(a), math.cos(a)))
                c = Vector(face(deep + 0.026))
                ring = [c + way * rim * r + side * rim * q for r, q in ((0.38, -0.05), (0.84, -0.17), (0.88, 0.02), (0.38, 0.05))]
                self.quad(ring if s > 0 else ring[::-1], SHADE)
        else:
            # A truck's dished wheel with its ring of nuts.
            self.disc(face(deep - 0.02), (s, 0, 0), rim * 0.95, STEEL, steps)
            self.lathe(face(deep - 0.02), (s, 0, 0), [(rim * 0.42, 0), (rim * 0.34, 0.07)], STEEL, 8)
            self.disc(face(deep + 0.05), (s, 0, 0), rim * 0.34, BLACK, 8)

    def spoke(self, centre, s, out, a, inner, outer, reach, finish):
        way = Vector((0, math.cos(a), math.sin(a)))
        side = Vector((0, -math.sin(a), math.cos(a)))
        c, back = Vector(centre) + Vector((s * out, 0, 0)), Vector((-s * 0.028, 0, 0))
        # A ridge runs along the middle, so each half catches its own light.
        foot, end = c + Vector((s * 0.008, 0, 0)), c + way * reach + back * 0.35
        for q in (1, -1):
            wide = [c + side * q * inner * reach + back * 0.4, c + way * reach + side * q * outer * reach + back * 0.7]
            deep = [p + back * 1.2 for p in wide]
            for ring in ([foot, end, wide[1], wide[0]], [wide[0], wide[1], deep[1], deep[0]]):
                self.quad(ring if q * s < 0 else ring[::-1], finish)

    def brake(self, face, s, deep, rim, steps):
        """The dark of a wheel with the disc of its brake."""
        self.disc(face(deep - 0.055), (s, 0, 0), rim * 0.94, SHADE, steps)
        self.disc(face(deep - 0.045), (s, 0, 0), rim * 0.66, STEEL, 14)
        self.disc(face(deep - 0.040), (s, 0, 0), rim * 0.36, SHADE, 10)

    def footing(self, front, back, half):
        """The dark under a vehicle, just above the road."""
        # Its corners stay under the round ones of the body.
        cut, ends = half * 0.55, (front, back)
        low = [(-half + cut, ends[0]), (half - cut, ends[0]), (half, ends[0] + cut), (half, ends[1] - cut)]
        low += [(half - cut, ends[1]), (-half + cut, ends[1]), (-half, ends[1] - cut), (-half, ends[0] + cut)]
        self.quad([(x, y, 0.03) for x, y in low], SHADE)

    # Output

    def openness(self):
        """How open each corner is to the sky around it, by casting rays."""
        solid = [f[0] for f in self.faces if f[3]]
        tree = BVHTree.FromPolygons([tuple(p) for p in self.points], solid)
        count = 36 if self.fine else 16
        golden = math.pi * (3 - math.sqrt(5))
        # Even over the half sphere, and weighted by the cosine.
        rays = []
        for k in range(count):
            t = (k + 0.5) / count
            r, a = math.sqrt(t), golden * k
            rays.append(Vector((r * math.cos(a), r * math.sin(a), math.sqrt(1 - t))))
        cache = {}

        def at(i, n):
            key = (i, round(n.x, 1), round(n.y, 1), round(n.z, 1))
            if key not in cache:
                turn = n.to_track_quat("Z", "Y")
                start = self.points[i] + n * 0.03
                free = 0.0
                for ray in rays:
                    d = turn @ ray
                    hit = tree.ray_cast(start, d, 1.4)[3]
                    if hit is not None:
                        free += 0.55 * hit / 1.4
                    elif d.z < 0 and start.z / -d.z < 1.2:
                        free += 0.45 + 0.4 * start.z / -d.z / 1.2
                    else:
                        free += 1
                cache[key] = 0.25 + 0.75 * free / count
            return cache[key]

        return at

    def object(self, label):
        mesh = bpy.data.meshes.new(f"{self.name} {label}")
        mesh.from_pydata([tuple(p) for p in self.points], [], [f[0] for f in self.faces])
        slots, indices, tints = {}, [], []
        for _, finish, _, _ in self.faces:
            if finish.kind not in slots:
                slots[finish.kind] = len(slots)
                mesh.materials.append(material(finish.kind))
            indices.append(slots[finish.kind])
        mesh.polygons.foreach_set("material_index", indices)
        mesh.polygons.foreach_set("use_smooth", [f[2] for f in self.faces])
        mesh.set_sharp_from_angle(angle=math.radians(46))
        open_at = self.openness()
        normals = mesh.corner_normals
        for polygon, (_, finish, _, _) in zip(mesh.polygons, self.faces):
            colour = linear(finish.colour)
            for k in polygon.loop_indices:
                tints += (*colour, open_at(mesh.loops[k].vertex_index, normals[k].vector.copy()))
        mesh.color_attributes.new("Colour", "FLOAT_COLOR", "CORNER").data.foreach_set("color", tints)
        mesh.validate()
        out = bpy.data.objects.new(label, mesh)
        bpy.context.scene.collection.objects.link(out)
        return out


def linear(colour):
    return tuple(((colour >> s & 255) / 255) ** 2.2 for s in (16, 8, 0))


# What previews paint the two colours of a vehicle.
SAMPLE = {"paint": 0xB8322A, "band": 0xE6E2D6}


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
    sample = (*linear(SAMPLE.get(kind, 0xFFFFFF)), 1)
    mix.inputs["B"].default_value = sample
    # The exporter writes this one down, so viewers of the file show it too.
    shader.inputs["Base Color"].default_value = sample
    links.new(own.outputs["Color"], mix.inputs["A"])
    links.new(mix.outputs["Result"], shader.inputs["Base Color"])
    rough = {"paint": 0.28, "band": 0.28, "glass": 0.06, "chrome": 0.25, "lamp": 0.15}
    shader.inputs["Roughness"].default_value = rough.get(kind, 0.8)
    shader.inputs["Metallic"].default_value = 0.9 if kind == "chrome" else 0
    if kind in ("paint", "band"):
        shader.inputs["Coat Weight"].default_value = 0.6
    return out
