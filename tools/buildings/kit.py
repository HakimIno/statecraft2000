"""Building parts for Blender's Python module, in metres.

Blender space: X runs right, Y runs back and Z up. Fronts face -Y, which the
glTF exporter turns into the client's +Z (south).

A `Model` collects faces. Walls are flat panels with real openings, windows
sit back in their reveals, and every face carries a `Finish`: one of the
materials in `textures.py` and its own colour. A suffix lets the client vary
the colour from lot to lot: `.wall`, `.roof` or `.accent`.
"""
import math
import random
from dataclasses import dataclass, replace
from typing import NamedTuple, Optional

import bpy  # Provides bmesh and mathutils, so it comes first.
import bmesh
from mathutils import Matrix, Vector, noise

from textures import METRES as TILES

UP = Vector((0, 0, 1))
# The lamps of a street have no texture: see `streets.py`.
METRES = {**TILES, "lamp": 1.0}


class Finish(NamedTuple):
    material: str
    colour: int = 0xFFFFFF


# Colours every design may share. Matte architectural finishes instead of plastic smooth.
WHITE = Finish("cast", 0xCFCBC2)
CREAM = Finish("cast", 0xC8BFA9)
DARK = Finish("metal", 0x30363B)
STEEL = Finish("metal", 0x737B80)
BRONZE = Finish("metal", 0x624C37)
ACCENT = Finish("painted.accent")
RENDER = Finish("plaster.wall")
PALE = Finish("plaster", 0xCFCBC0)
RED_BRICK = Finish("brick", 0x99543F)
BUFF_BRICK = Finish("brick", 0xB99A6B)
BROWN_BRICK = Finish("brick", 0x6E4A3C)
LIMESTONE = Finish("stone", 0xD5CAB2)
GREY_STONE = Finish("stone", 0xA9A69C)
CONCRETE = Finish("concrete", 0xB9B7AF)
RUBBLE = Finish("rubble", 0xAE9F86)
OAK = Finish("wood", 0xA9743F)
WALNUT = Finish("wood", 0x6E4A30)
CLAY = Finish("tiles.roof")
SLATE = Finish("slate", 0x59636C)
SHINGLE = Finish("shingle.roof")
CLAPBOARD = Finish("clapboard.wall")
COPPER = Finish("seam", 0x5F9A86)
ZINC = Finish("seam", 0x868F94)
DECK = Finish("felt", 0xA29D93)
# Flat roofs of a town are not all of one batch.
DECKS = [DECK, *(Finish("felt", c) for c in (0x8B9297, 0xB7B3A9, 0x7E7871))]
PAVING = Finish("paving", 0xBDB5A4)
HEDGE = Finish("leaves", 0x5C7F33)
SHRUB = Finish("leaves", 0x6F9140)

# What grows in each country: beside a house, in rows, in pots and as a tree.
SHRUBS = {
    "china": ("boxwood", "bush", "azalea", "hydrangea"),
    "japan": ("boxwood", "azalea", "hydrangea", "fern", "azalea"),
    "korea": ("boxwood", "bush", "azalea", "silvergrass"),
    "singapore": ("strelitzia", "fern", "bush", "azalea", "strelitzia"),
}
BEDS = {
    "china": ("boxwood", "azalea", "tulips", "hydrangea", "bush", "daisies"),
    "japan": ("azalea", "hydrangea", "boxwood", "silvergrass", "fern", "lavender"),
    "korea": ("azalea", "boxwood", "daisies", "lavender", "silvergrass", "tulips"),
    "singapore": ("strelitzia", "fern", "azalea", "bush", "strelitzia"),
}
# Those of a step or a sill, and those that stand beside a door.
POTS = {
    "china": ("geranium_pot", "kumquat_pot", "snake_pot", "hydrangea_pot", "bonsai_pot"),
    "japan": ("bonsai_pot", "hydrangea_pot", "geranium_pot", "boxwood_pot", "snake_pot"),
    "korea": ("geranium_pot", "snake_pot", "hydrangea_pot", "boxwood_pot"),
    "singapore": ("areca_pot", "snake_pot", "geranium_pot", "areca_pot"),
}
DOORS = {"china": "kumquat_pot", "japan": "boxwood_pot", "korea": "boxwood_pot", "singapore": "areca_pot"}
TREES = {
    "china": ("magnolia", "ginkgo", "camphor"),
    "japan": ("maple", "zelkova", "maple"),
    "korea": ("zelkova", "maple", "ginkgo"),
    "singapore": ("camphor", "magnolia"),
}
BLOOMS = {
    "azalea": (0xA45C6C, 0xD6D2C9, 0xBC8492, 0x9C4442, 0x886280),
    "hydrangea": (0x6C7FA8, 0x8676A4, 0xB48094, 0xCFD4DC),
    "bougainvillea": (0x964564, 0x8D4E6E, 0xA86048, 0xD6D2C9),
    "tulips": (0x9E463E, 0xBC9E4C, 0xB26E78, 0xD8D4CA),
    "daisies": (0xDCD8CE, 0xC49C46, 0xB47442),
    "lavender": (0x78669E, 0x6A5892),
    "silvergrass": (0xD4CCBA, 0xC8BAAC),
    "geranium_pot": (0x9E443C, 0xAD5E72, 0xD8D4CC, 0xB47442),
    "hydrangea_pot": (0x6C7FA8, 0x8676A4, 0xB48094),
    "magnolia": (0xDFD8D9, 0xC6A2B4),
}
# How large they mostly are: radius and height in metres.
SIZES = {
    "boxwood": (0.5, 0.95), "bush": (0.9, 1.3), "azalea": (0.75, 0.85), "hydrangea": (0.75, 1.05), "fern": (0.6, 0.45), "silvergrass": (0.75, 1.4),
    "strelitzia": (0.8, 1.45), "tulips": (0.45, 0.45), "daisies": (0.45, 0.3), "lavender": (0.5, 0.55),
}
# These keep their own height, however low what they stand for was.
LOOSE = ("fern", "silvergrass", "strelitzia")


def is_green(colour):
    red, green, blue = colour >> 16, colour >> 8 & 255, colour & 255
    return green >= max(red, blue)
SOIL = Finish("gravel", 0x4E3E30)
SOLAR = Finish("solar")
GLASS = "glass"
# Glass before one great hall, see `Model.hall`.
HALL = "glass.hall"
# A surface that shines by itself: see `Model.screen`.
SCREEN = "screen"
WIDE, TALL, RIBBON = 0, 1, 2
# Thin sheets that the client moves in the wind: see `Model.cloth`.
CLOTH = "cloth"
# The dark behind every wall. It never shows from afar.
INSIDE = Finish("smooth", 0x15191C)


class Frame:
    """A vertical plane: `u` runs right as seen from outside, `v` up and `n`
    out of the wall. At 0 degrees it faces the front, at 90 the right side."""

    def __init__(self, origin, degrees, half=0.0):
        a = math.radians(degrees)
        self.origin, self.degrees, self.half = Vector(origin), degrees, half
        self.u = Vector((math.cos(a), math.sin(a), 0))
        self.n = Vector((math.sin(a), -math.cos(a), 0))

    def at(self, u, v, n=0.0):
        return self.origin + self.u * u + UP * v + self.n * n

    def moved(self, u=0.0, v=0.0, n=0.0, half=None):
        return Frame(self.at(u, v, n), self.degrees, self.half if half is None else half)


# Metres from one level joint to the next.
COURSES = {
    "smooth": 2.0,
    "plaster": 3.0,
    "brick": 2.0 / 32,
    "stone": 0.4,
    "concrete": 1.2,
    "ceramic": 0.05,
    "cast": 3.0,
    "painted": 1.5,
    "panel": 0.75,
    "clapboard": 2.0 / 12,
    "shingle": 2.0 / 12,
}


def small(finish):
    """The finish for a slim part. Joints between large panels do not fit on a
    column, a rail or a sill, so those are cast in one piece."""
    base, dot, kind = finish.material.partition(".")
    return finish._replace(material="cast" + dot + kind) if base in ("concrete", "stone") else finish


def rect(cx, cy, w, d):
    """Footprint, counter-clockwise from the front left corner."""
    a, b = w / 2, d / 2
    return [(cx - a, cy - b), (cx + a, cy - b), (cx + a, cy + b), (cx - a, cy + b)]


def rounded(cx, cy, w, d, radius, steps=6, corners=(1, 1, 1, 1)):
    """A rectangle with round corners, from the front left one."""
    points = []
    for i, (sx, sy) in enumerate([(-1, -1), (1, -1), (1, 1), (-1, 1)]):
        if not corners[i]:
            points.append((cx + sx * w / 2, cy + sy * d / 2))
            continue
        x, y = cx + sx * (w / 2 - radius), cy + sy * (d / 2 - radius)
        for k in range(steps + 1):
            a = math.pi * (1 + i / 2 + k / steps / 2)
            points.append((x + radius * math.cos(a), y + radius * math.sin(a)))
    return points


def offset(outline, by):
    """Move every edge of a footprint outward, keeping mitred corners."""
    out = []
    count = len(outline)
    for i, p in enumerate(outline):
        a, b, c = Vector(outline[i - 1]), Vector(p), Vector(outline[(i + 1) % count])
        e, f = (b - a).normalized(), (c - b).normalized()
        n, m = Vector((e.y, -e.x)), Vector((f.y, -f.x))
        out.append(tuple(b + (n + m) * (by / (1 + n.dot(m)))))
    return out


def edges(outline):
    """One frame per side, centred on it."""
    out = []
    for i, a in enumerate(outline):
        a, b = Vector(a), Vector(outline[(i + 1) % len(outline)])
        way = b - a
        middle = (a + b) / 2
        out.append(
            Frame((middle.x, middle.y, 0), math.degrees(math.atan2(way.y, way.x)), way.length / 2)
        )
    return out


def sides(cx, cy, w, d):
    return edges(rect(cx, cy, w, d))


def spread(count, half, margin=0.0):
    """Middles of equal bays between -half and half."""
    span = 2 * (half - margin)
    return [-half + margin + span * (i + 0.5) / count for i in range(count)]


@dataclass(frozen=True)
class Window:
    w: float = 1.1
    h: float = 1.5
    cols: int = 2
    rows: int = 1
    arch: float = 0.0
    inset: float = 0.16
    bar: float = 0.07
    frame: Finish = WHITE
    sill: Optional[Finish] = WHITE
    head: Optional[Finish] = None
    surround: Optional[Finish] = None
    shutters: Optional[Finish] = None
    flowers: bool = False
    # Height of the glass over a solid lower panel.
    panel: float = 0.0

    def but(self, **changes):
        return replace(self, **changes)


def outline(u, v, w, h, arch=0.0, steps=8):
    """An opening, counter-clockwise from its lower left corner."""
    a = w / 2
    points = [(u - a, v), (u + a, v), (u + a, v + h - arch)]
    if arch:
        for i in range(1, steps):
            t = math.pi * i / steps
            points.append((u + a * math.cos(t), v + h - arch + arch * math.sin(t)))
    points.append((u - a, v + h - arch))
    return points


class Model:
    def __init__(self, name):
        self.name = name
        self.points, self.faces = [], []
        # The height of a storey that others stand on, or zero.
        self.rise = 0.0
        # Blocks that stand for the building from afar: footprint, heights and
        # whether it is a roof.
        self.far = []
        # What the client puts here from its own models: see `mark`.
        self.marks = []
        # What broad walls are covered with where a design says `smooth`:
        # `painted` render with grooves, or metal `panel`.
        self.cladding = "painted"
        # What years have done to it: takes a corner, the material and its colour,
        # and gives that corner another colour. See `weather.py`.
        self.stain = None
        # What stands behind panes: a room for each window, or one hall that is as high
        # and as deep as this in metres.
        self.hall = None
        # Whether round parts share their corners. The texture lies on them a little
        # askew, and they take a third of the room. For designs with many pipes.
        self.sparing = False
        # What the object is called in the file, for a piece of a stack.
        self.label = ""
        self.random = random.Random(name)
        # Whose gardens it has, and what grows where in them.
        self.flora = "china"
        self.garden = random.Random(f"{name} garden")

    def mark(self, what, x, y, z=0.0, turn=0.0):
        """A place for something the client draws itself: `tree HEIGHT RADIUS`,
        `plant` as in `plant` below, `car`, or `person stand`, `dance` or `play`.
        `turn` is in degrees; at zero a car's nose and a person's face look to
        the front."""
        self.marks.append((what, x, y, z, turn))

    # Faces and solids

    def broad(self, finish, w, h):
        """The finish for a wall this large. Plain paint is for slim parts: a
        wall of it has nothing to look at and makes a building a bare box."""
        base, dot, kind = finish.material.partition(".")
        # A band all along a front shows its joints as well. A car does not.
        slim, long = sorted((w, h))
        if base != "smooth" or finish == INSIDE or slim < 0.7 or (slim < 1.3 and long < 4):
            return finish
        return finish._replace(material=self.cladding + dot + kind)

    def courses(self, base):
        """Whole courses fill a storey, so they run on over a joint. How much
        closer that lays them."""
        if not self.rise or base not in COURSES:
            return 1.0
        return max(1, round(self.rise / COURSES[base])) * COURSES[base] / self.rise

    def mesh(self, points, faces, finish, smooth=False, uv=None, colour=None, clad=False):
        """`clad` keeps timber boards upright, as on a wall. Elsewhere their
        grain follows the longer side of a face."""
        start = len(self.points)
        self.points.extend(Vector(p) for p in points)
        if smooth and uv is None and self.sparing and finish.material.split(".")[0] in METRES:
            own, scale = self.points[start:], METRES[finish.material.split(".")[0]]
            size = [max(p[a] for p in own) - min(p[a] for p in own) for a in range(3)]
            a, b, c = sorted(range(3), key=lambda a: -size[a])
            at = [(p[a] / scale, (p[b] + 0.8 * p[c]) / scale) for p in own]
            uv = [[at[k] for k in face] for face in faces]
        for i, face in enumerate(faces):
            self.faces.append(
                ([start + k for k in face], finish, smooth, uv and uv[i], colour, clad)
            )

    def face(self, points, finish, uv=None, colour=None, clad=False):
        self.mesh(points, [range(len(points))], finish, uv=uv and [uv], colour=colour, clad=clad)

    def slab(self, footprint, low, high, side, top=None, bottom=None, smooth=False):
        """Extrude a footprint. A missing finish leaves that end open."""
        count = len(footprint)
        ring = [(x, y, z) for z in (low, high) for x, y in footprint]
        walls = [(i, (i + 1) % count, count + (i + 1) % count, count + i) for i in range(count)]
        run, uv = 0.0, []
        around = sum((Vector(b) - Vector(a)).length for a, b in zip(footprint, footprint[1:] + footprint[:1]))
        side = self.broad(side, around / 4, high - low)
        base = side.material.split(".")[0]
        scale, up = METRES[base], METRES[base] / self.courses(base)
        for i in range(count):
            size = (Vector(footprint[(i + 1) % count]) - Vector(footprint[i])).length
            a, b = run / scale, (run + size) / scale
            uv.append([(a, low / up), (b, low / up), (b, high / up), (a, high / up)])
            run += size
        self.mesh(ring, walls, side, smooth, uv)
        if top:
            self.face([(x, y, high) for x, y in footprint], top)
        if bottom:
            self.face([(x, y, low) for x, y in reversed(footprint)], bottom)

    def box(self, x, y, z, w, d, h, finish, top=None):
        """A block standing on `z`, open underneath only when on the ground."""
        if sorted((w, d, h))[1] < 1.3:
            finish, top = small(finish), top and small(top)
        self.slab(rect(x, y, w, d), z, z + h, finish, top or finish, finish if z > 0.05 else None)

    def bar(self, f, u0, u1, v0, v1, n0, n1, finish, ends=True, under=True, back=False):
        """A block on a wall, without the hidden face against it."""
        if sorted((u1 - u0, v1 - v0, n1 - n0))[1] < 1.3:
            finish = small(finish)
        finish = self.broad(finish, u1 - u0, v1 - v0)
        p = lambda u, v, n: f.at(u, v, n)
        self.face([p(u0, v0, n1), p(u1, v0, n1), p(u1, v1, n1), p(u0, v1, n1)], finish)
        self.face([p(u0, v1, n1), p(u1, v1, n1), p(u1, v1, n0), p(u0, v1, n0)], finish)
        if under:
            self.face([p(u0, v0, n0), p(u1, v0, n0), p(u1, v0, n1), p(u0, v0, n1)], finish)
        if ends:
            self.face([p(u0, v0, n0), p(u0, v0, n1), p(u0, v1, n1), p(u0, v1, n0)], finish)
            self.face([p(u1, v0, n1), p(u1, v0, n0), p(u1, v1, n0), p(u1, v1, n1)], finish)
        if back:
            self.face([p(u1, v0, n0), p(u0, v0, n0), p(u0, v1, n0), p(u1, v1, n0)], finish)

    def ring(self, footprint, profile, finish, smooth=False):
        """Sweep `[(out, z), ...]` around a footprint, from the bottom up."""
        finish = small(finish)
        rings = [[(x, y, z) for x, y in offset(footprint, out)] for out, z in profile]
        count = len(footprint)
        for low, high in zip(rings, rings[1:]):
            quads = [(i, (i + 1) % count, count + (i + 1) % count, count + i) for i in range(count)]
            self.mesh(low + high, quads, finish, smooth)

    def cornice(self, footprint, z, finish, out=0.35, high=0.45):
        """A stepped moulding with a flat top."""
        self.ring(
            footprint,
            [
                (0, z),
                (out * 0.3, z),
                (out * 0.3, z + high * 0.3),
                (out * 0.65, z + high * 0.52),
                (out * 0.65, z + high * 0.66),
                (out, z + high * 0.74),
                (out, z + high),
                (-0.3, z + high),
            ],
            finish,
        )

    def band(self, footprint, z, finish, out=0.07, high=0.2):
        self.ring(footprint, [(0, z), (out, z), (out, z + high), (0, z + high)], finish)

    def dentils(self, footprint, z, finish, gap=0.55, size=0.2, out=0.2):
        for f in edges(footprint):
            count = max(1, int(2 * f.half / gap))
            for u in spread(count, f.half):
                self.bar(f, u - size / 2, u + size / 2, z, z + size * 1.1, 0, out, finish)

    def lathe(self, x, y, profile, finish, steps=16, smooth=True, turn=0.0):
        """Spin `[(radius, z), ...]` around a vertical axis, bottom up."""
        finish = small(finish)
        points, faces, uv = [], [], []
        scale = METRES[finish.material.split(".")[0]]
        run = 0.0
        for k, (r, z) in enumerate(profile):
            for i in range(steps):
                a = 2 * math.pi * i / steps + turn
                points.append((x + r * math.cos(a), y + r * math.sin(a), z))
        wide = max(r for r, _ in profile)
        for k in range(len(profile) - 1):
            (r, z), (s, t) = profile[k], profile[k + 1]
            size = math.hypot(r - s, z - t)
            for i in range(steps):
                j = (i + 1) % steps
                a, b = (2 * math.pi * wide * c / steps / scale for c in (i, i + 1))
                quad = [k * steps + i, k * steps + j, (k + 1) * steps + j, (k + 1) * steps + i]
                at = [(a, run / scale), (b, run / scale), (b, (run + size) / scale), (a, (run + size) / scale)]
                if r < 1e-6:
                    quad, at = [quad[0]] + quad[2:], [at[0]] + at[2:]
                elif s < 1e-6:
                    quad, at = quad[:3], at[:3]
                faces.append(quad)
                uv.append(at)
            run += size
        self.mesh(points, faces, finish, smooth, uv)

    def cylinder(self, x, y, low, high, radius, finish, steps=16, top=None, tip=None):
        tip = radius if tip is None else tip
        self.lathe(x, y, [(radius, low), (tip, high)], finish, steps)
        ring = [2 * math.pi * i / steps for i in range(steps)]
        finish = small(finish)
        self.face([(x + tip * math.cos(a), y + tip * math.sin(a), high) for a in ring], top or finish)

    def tube(self, path, radius, finish, steps=6):
        """A pipe along a path."""
        finish = small(finish)
        path = [Vector(p) for p in path]
        points, faces = [], []
        for i, p in enumerate(path):
            way = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            side = way.cross(UP if abs(way.z) < 0.9 else Vector((1, 0, 0))).normalized()
            over = side.cross(way)
            for k in range(steps):
                a = 2 * math.pi * k / steps
                points.append(p + (side * math.cos(a) + over * math.sin(a)) * radius)
        for i in range(len(path) - 1):
            for k in range(steps):
                j = (k + 1) % steps
                faces.append([i * steps + k, i * steps + j, (i + 1) * steps + j, (i + 1) * steps + k])
        faces.append(list(range(steps))[::-1])
        faces.append([(len(path) - 1) * steps + k for k in range(steps)])
        self.mesh(points, faces, finish, True)

    def blob(self, x, y, z, radius, finish=SHRUB, tall=1.0, detail=2):
        """Something round, such as a stone. Of leaves it is a shrub."""
        if finish.material == "leaves" and (radius > 0.16 or is_green(finish.colour)):
            turn = 360 * self.random.random()
            return self.shrub(x, y, z - radius * tall * 0.9, radius, tall, finish.colour, turn)
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1)
        seed = Vector((self.random.random() * 99, x, y))
        points = []
        for v in bm.verts:
            r = radius * (1 + 0.32 * noise.noise(v.co * 1.7 + seed))
            points.append((x + v.co.x * r, y + v.co.y * r, z + v.co.z * r * tall))
        faces = [[v.index for v in f.verts] for f in bm.faces]
        bm.free()
        self.mesh(points, faces, finish, True)

    # Walls and openings

    def wall(self, f, u0, u1, v0, v1, finish, holes=(), n=0.0):
        """A panel with openings, cut so that vertex shading stays local."""
        finish = self.broad(finish, u1 - u0, v1 - v0)

        def cuts(low, high, inner):
            marks = sorted({low, high, *(round(c, 5) for c in inner if low < c < high)})
            out = [marks[0]]
            for b in marks[1:]:
                a = out[-1]
                parts = max(1, math.ceil((b - a) / 3.6))
                out += [a + (b - a) * k / parts for k in range(1, parts)] + [b]
            return out

        us = cuts(u0, u1, [e for h in holes for e in (h[0], h[1])])
        vs = cuts(v0, v1, [e for h in holes for e in (h[2], h[3])])
        for a, b in zip(us, us[1:]):
            for c, d in zip(vs, vs[1:]):
                u, v = (a + b) / 2, (c + d) / 2
                if not any(h[0] < u < h[1] and h[2] < v < h[3] for h in holes):
                    self.face([f.at(a, c, n), f.at(b, c, n), f.at(b, d, n), f.at(a, d, n)], finish, clad=True)
        for a, b, _, top, arch in holes:
            if arch:
                arc = outline((a + b) / 2, top - 2 * arch, b - a, 2 * arch, arch)[2:]
                middle = len(arc) // 2
                for corner, part in ((b, arc[: middle + 1]), (a, arc[middle:])):
                    fan = [f.at(corner, top, n)] + [f.at(u, v, n) for u, v in part]
                    for k in range(1, len(fan) - 1):
                        self.face([fan[0], fan[k + 1], fan[k]], finish, clad=True)

    def facade(self, f, v0, v1, finish, u0=None, u1=None):
        u0 = -f.half if u0 is None else u0
        u1 = f.half if u1 is None else u1
        return Facade(self, f, u0, u1, v0, v1, finish)

    def pane(self, f, points, n, room=None, window=None):
        """Glass. The client draws a room behind it from the size of the whole
        window (u0, u1, v0, v1) and a random number for the room. No two panes
        of a wall have quite the same tone. Both stand in place of a colour."""
        if self.hall:
            # Places in the hall, in metres along its front and above the ground.
            tall, deep = self.hall
            pick = self.random.randrange(256) / 255
            self.face([f.at(u, v, n) for u, v in points], Finish(HALL), list(points), (pick, min(tall / 16, 1), min(deep / 32, 1)))
            return
        if window is None:
            us, vs = [p[0] for p in points], [p[1] for p in points]
            window = (min(us), max(us), min(vs), max(vs))
        u0, u1, v0, v1 = window
        w, h = u1 - u0, v1 - v0
        uv = [((u - u0) / w, (v - v0) / h) for u, v in points]
        room = self.random.randrange(16) if room is None else room
        pick = (room * 16 + self.random.randrange(16)) / 255
        colour = (pick, min(w / 16, 1), min(h / 16, 1))
        self.face([f.at(u, v, n) for u, v in points], Finish(GLASS), uv, colour)

    def glazing(self, f, u0, u1, v0, v1, n=0.0, cols=1, rows=1, bar=DARK, width=0.07, out=0.06, rooms=None):
        """A glass wall with bars standing in front of it."""
        rooms = min(cols, rooms or max(1, round((u1 - u0) / 3.2)))
        at = lambda k: u0 + (u1 - u0) * k / cols
        for k in range(rooms):
            # Whole bays belong to a room, so its walls stand behind bars.
            first, last = cols * k // rooms, cols * (k + 1) // rooms
            room = self.random.randrange(16)
            window = (at(first), at(last), v0, v1)
            for c in range(first, last):
                for r in range(rows):
                    a, b = (v0 + (v1 - v0) * q / rows for q in (r, r + 1))
                    self.pane(f, [(at(c), a), (at(c + 1), a), (at(c + 1), b), (at(c), b)], n, room, window)
        half = width / 2
        for k in range(cols + 1):
            u = u0 + (u1 - u0) * k / cols
            self.bar(f, u - half, u + half, v0, v1, n, n + out, bar, under=False)
        for k in range(rows + 1):
            v = v0 + (v1 - v0) * k / rows
            self.bar(f, u0, u1, v - half, v + half, n, n + out * 0.8, bar, ends=False)

    def curtain(self, rings, band, bar=None, share=0.2, rooms=3, sides=None, fin=0.16, every=1, skip=()):
        """A glass skin between the outlines `[(z, footprint), ...]`, one for each
        floor from the bottom up. They have equally many corners but may turn,
        grow and shift, so a tower can twist or lean. `band` covers the lowest
        `share` of a floor. `bar` stands on every `every`th corner and comes out by
        `fin`. `sides` limits the skin to some sides, and `skip` leaves the glass
        of others to something else."""
        for (z, low), (y, high) in zip(rings, rings[1:]):
            count = len(low)
            a = [Vector((*p, z)) for p in low]
            b = [Vector((*p, y)) for p in high]
            for i in range(count) if sides is None else sides:
                j = (i + 1) % count
                if i % rooms == 0 or sides is not None and i == sides[0]:
                    room = self.random.randrange(16)
                if i not in skip:
                    p, q = a[i].lerp(b[i], share), a[j].lerp(b[j], share)
                    self.face([a[i], a[j], q, p], band)
                    # The bays of a room show parts of one window.
                    k, wide = i % rooms, (q - p).length * rooms
                    uv = [(k / rooms, 0), ((k + 1) / rooms, 0), ((k + 1) / rooms, 1), (k / rooms, 1)]
                    pick = (room * 16 + self.random.randrange(16)) / 255
                    tall = (b[i] - p).length
                    self.face([p, q, b[j], b[i]], Finish(GLASS), uv, (pick, min(wide / 16, 1), min(tall / 16, 1)))
                if bar and i % every == 0:
                    way = ((a[j] - a[i]).normalized() + (a[i] - a[i - 1]).normalized()).normalized()
                    self.fin(a[i], b[i], way, fin, bar)

    def fin(self, low, high, way, out, finish, wide=0.12):
        """A slim upright from one point to another on a skin that runs `way`."""
        finish = small(finish)
        n, h = way.cross(UP) * out, way * (wide / 2)
        for p, q in ((-h, -h + n), (-h + n, h + n), (h + n, h)):
            self.face([low + p, low + q, high + q, high + p], finish)

    def cloth(self, f, u0, u1, v0, v1, finish, hold="hung", n=0.0, held=None, step=0.16):
        """A sheet of cloth, flat here and blown by the wind in the client. A
        "flag" is held by a pole at `u0` and flies with the wind, whichever way
        it is made. A "banner" is held at `u0` and by its top, and one that is
        "hung" by its top alone. A "net" is tied to the pipes of a scaffold, every
        1.5 m along it and 1.7 m below its top. `held` is the corner that they hang from, for a
        sign on a sheet that moves along with it."""
        if u1 < u0:
            # Seen from the other side it runs to the right.
            f, n = Frame(f.origin, f.degrees + 180), -n
            u0, u1, held = -u0, -u1, held and (-held[0], held[1])
        u, v = held or (u0, v1)
        across, down = (max(1, math.ceil(size / step - 0.01)) for size in (u1 - u0, v1 - v0))
        at = [(u0 + (u1 - u0) * i / across, v1 - (v1 - v0) * j / down) for j in range(down + 1) for i in range(across + 1)]
        row = across + 1
        faces = [(k, k + row, k + row + 1, k + 1) for j in range(down) for k in range(j * row, j * row + across)]
        # Metres from the pole and below the top. The exporter turns v over.
        uv = [[(at[k][0] - u, 1 - (v - at[k][1])) for k in face] for face in faces]
        self.mesh([f.at(a, b, n) for a, b in at], faces, Finish(f"{CLOTH}.{hold}", finish.colour), True, uv)

    def screen(self, corners, uv=((0, 0), (1, 0), (1, 1), (0, 1)), show=WIDE):
        """A surface that shines by itself. A `WIDE` one shows a clip of 16 by 9
        and a `TALL` one of 9 by 16, and `uv` tells which part. On a `RIBBON`
        light runs along v, which counts metres."""
        self.face(corners, Finish(SCREEN), list(uv), (show / 2, 0, 0))

    def display(self, f, u0, u1, v0, v1, n=0.0, deep=0.35, frame=DARK, rim=0.16):
        """A flat video wall in a frame. The clip fills it and loses its edges
        where the shape is another."""
        w, h = u1 - u0, v1 - v0
        show, shape = (WIDE, 16 / 9) if w >= h else (TALL, 9 / 16)
        a, b = min(1, w / h / shape) / 2, min(1, shape * h / w) / 2
        self.bar(f, u0 - rim, u1 + rim, v0 - rim, v1 + rim, n, n + deep, frame)
        front = n + deep + 0.03
        self.screen(
            [f.at(u0, v0, front), f.at(u1, v0, front), f.at(u1, v1, front), f.at(u0, v1, front)],
            [(0.5 - a, 0.5 - b), (0.5 + a, 0.5 - b), (0.5 + a, 0.5 + b), (0.5 - a, 0.5 + b)],
            show,
        )
        for a, b, c, d in ((u0 - rim, u1 + rim, v1, v1 + rim), (u0 - rim, u1 + rim, v0 - rim, v0), (u0 - rim, u0, v0, v1), (u1, u1 + rim, v0, v1)):
            self.bar(f, a, b, c, d, n + deep, n + deep + 0.1, frame)
        self.shows(f, u0, u1, v0, v1, n + deep)

    def shows(self, f, u0, u1, v0, v1, n):
        """The block that stands for a screen from afar. `f` faces along an axis."""
        p, q = f.at(u0, 0, n - 0.3), f.at(u1, 0, n + 0.05)
        self.far.append(("screen", (p.x + q.x) / 2, (p.y + q.y) / 2, abs(p.x - q.x), abs(p.y - q.y), v0, v1))

    def window(self, f, u, v, s, reveal):
        """Frame, glass and trim of one opening. The wall leaves the hole."""
        shape = outline(u, v, s.w, s.h, s.arch)
        count = len(shape)
        for i in range(count):
            (a, b), (c, d) = shape[i], shape[(i + 1) % count]
            self.face([f.at(a, b, 0), f.at(c, d, 0), f.at(c, d, -s.inset), f.at(a, b, -s.inset)], reveal)
        low = v + s.panel
        glass = outline(u, low, s.w, s.h - s.panel, s.arch)
        self.pane(f, glass, -s.inset)
        n = -s.inset + 0.045
        if s.panel:
            self.bar(f, u - s.w / 2, u + s.w / 2, v, low, -s.inset, n, s.frame, ends=False, under=False)
        scale = (s.w - 2 * s.bar) / s.w
        inner = outline(u, low + s.bar, s.w - 2 * s.bar, s.h - s.panel - 2 * s.bar, s.arch * scale)
        for i in range(count):
            j = (i + 1) % count
            quad = [glass[i], glass[j], inner[j], inner[i]]
            self.face([f.at(a, b, n) for a, b in quad], s.frame)
        thin = s.bar * 0.35
        for k in range(1, s.cols):
            x = s.w * (k / s.cols - 0.5)
            top = v + s.h - s.arch + s.arch * math.sqrt(max(0, 1 - (2 * x / s.w) ** 2))
            self.face([f.at(u + a, b, n) for a, b in [(x - thin, low), (x + thin, low), (x + thin, top), (x - thin, top)]], s.frame)
        for k in range(1, s.rows):
            y = low + (s.h - s.panel - s.arch) * k / s.rows
            self.face([f.at(u + a, y + b, n) for a, b in [(-s.w / 2, -thin), (s.w / 2, -thin), (s.w / 2, thin), (-s.w / 2, thin)]], s.frame)
        a = s.w / 2
        if s.sill:
            self.bar(f, u - a - 0.12, u + a + 0.12, v - 0.1, v, 0, 0.13, s.sill)
        if s.head:
            self.bar(f, u - a - 0.14, u + a + 0.14, v + s.h, v + s.h + 0.2, 0, 0.08, s.head)
        if s.surround:
            self.surround(f, u, v, s)
        if s.shutters:
            wide = min(0.55, s.w * 0.48)
            tall = s.h - s.arch
            for side in (-1, 1):
                x = u + side * (a + 0.06 + wide / 2)
                self.bar(f, x - wide / 2, x + wide / 2, v, v + tall, 0, 0.055, s.shutters)
                for k in range(5):
                    y = v + tall * (k + 0.5) / 5
                    self.bar(f, x - wide * 0.36, x + wide * 0.36, y - 0.05, y + 0.05, 0.055, 0.085, s.shutters, ends=False)
        if s.flowers:
            self.window_box(f, u, v - 0.1, s.w)

    def surround(self, f, u, v, s, width=0.15, out=0.06):
        inner = outline(u, v, s.w, s.h, s.arch)[1:]
        grown = outline(u, v, s.w + 2 * width, s.h + width, s.arch and s.arch + width)[1:]
        inner, grown = inner + [(u - s.w / 2, v)], grown + [(u - s.w / 2 - width, v)]
        for i in range(len(inner) - 1):
            a, b, c, d = inner[i], grown[i], grown[i + 1], inner[i + 1]
            self.face([f.at(*p, out) for p in (a, b, c, d)], s.surround)
            self.face([f.at(*b, 0), f.at(*c, 0), f.at(*c, out), f.at(*b, out)], s.surround)

    def window_box(self, f, u, v, w):
        self.bar(f, u - w / 2, u + w / 2, v - 0.22, v, 0.02, 0.3, ACCENT)
        for k in range(max(2, round(w / 0.4))):
            x = u - w / 2 + w * (k + 0.5) / max(2, round(w / 0.4))
            p = f.at(x, v + 0.05, 0.17)
            tint = self.random.choice([0xC8453E, 0xE3A33B, 0xD9789A, 0x6F9140, 0x6F9140])
            turn = 360 * self.random.random()
            if is_green(tint):
                self.plant("fern", p.x, p.y, p.z - 0.08, 0.26, 0.26, turn)
            else:
                self.plant("azalea", p.x, p.y, p.z - 0.1, 0.36, 0.25, turn, tint)

    def door(self, f, u, v, w=1.0, h=2.2, leaf=ACCENT, frame=WHITE, fanlight=0.0, leaves=1, inset=0.2, glazed=False, reveal=WHITE):
        """A panelled door, with a light above it if asked for."""
        full = h + fanlight
        shape = outline(u, v, w, full)
        for i in range(1, 4):
            (a, b), (c, d) = shape[i], shape[(i + 1) % 4]
            self.face([f.at(a, b, 0), f.at(c, d, 0), f.at(c, d, -inset), f.at(a, b, -inset)], reveal)
        a = w / 2
        n = -inset
        self.face([f.at(u - a, v, n), f.at(u + a, v, n), f.at(u + a, v + h, n), f.at(u - a, v + h, n)], leaf)
        if fanlight:
            self.pane(f, outline(u, v + h, w, fanlight), n)
            self.bar(f, u - a, u + a, v + h - 0.04, v + h + 0.05, n, n + 0.07, frame, ends=False)
        for side in (-1, 1):
            x = u + side * (a - 0.03)
            self.bar(f, x - 0.035, x + 0.035, v, v + full, n, n + 0.07, frame, under=False)
        self.bar(f, u - a, u + a, v + full - 0.07, v + full, n, n + 0.07, frame, ends=False)
        wide = w / leaves
        for k in range(leaves):
            x = u - a + wide * (k + 0.5)
            if glazed:
                self.pane(f, outline(x, v + 0.25, wide - 0.3, h - 0.5), n + 0.012)
                continue
            for y, tall in ((v + 0.2, h * 0.34), (v + h * 0.48, h * 0.42)):
                self.bar(f, x - wide / 2 + 0.17, x + wide / 2 - 0.17, y, y + tall, n, n + 0.035, leaf)
            self.bar(f, x + wide / 2 - 0.15, x + wide / 2 - 0.1, v + 0.95, v + 1.1, n, n + 0.07, BRONZE)

    # Things on walls

    def railing(self, points, z, kind="bars", finish=DARK, high=1.05):
        """Along a path of (x, y) points."""
        for a, b in zip(points, points[1:]):
            a, b = Vector(a), Vector(b)
            way = b - a
            middle = (a + b) / 2
            f = Frame((middle.x, middle.y, z), math.degrees(math.atan2(way.y, way.x)), way.length / 2)
            h = f.half
            if kind == "solid":
                self.bar(f, -h, h, 0, high, -0.06, 0.06, finish, back=True)
                continue
            self.bar(f, -h, h, high - 0.06, high, -0.035, 0.035, finish if kind != "glass" else STEEL, back=True)
            if kind == "glass":
                self.face([f.at(-h, 0.06), f.at(h, 0.06), f.at(h, high - 0.06), f.at(-h, high - 0.06)], Finish("smooth", 0x8FB0B5))
                self.face([f.at(h, 0.06, -0.01), f.at(-h, 0.06, -0.01), f.at(-h, high - 0.06, -0.01), f.at(h, high - 0.06, -0.01)], Finish("smooth", 0x8FB0B5))
                posts = max(1, round(2 * h / 1.35))
                for k in range(posts + 1):
                    u = -h + 2 * h * k / posts
                    self.bar(f, u - 0.022, u + 0.022, 0.0, high - 0.04, -0.032, 0.032, STEEL, back=True, under=False)
                continue
            self.bar(f, -h, h, 0.08, 0.13, -0.02, 0.02, finish, back=True)
            count = max(1, round(2 * h / 0.24))
            for k in range(count + 1):
                u = -h + 2 * h * k / count
                p, q = f.at(u - 0.017, 0), f.at(u + 0.017, 0)
                for s, t in ((p + f.n * 0.017, q + f.n * 0.017), (q + f.n * 0.017, p - f.n * 0.017)):
                    self.face([s + UP * 0.1, t + UP * 0.1, t + UP * (high - 0.06), s + UP * (high - 0.06)], finish)

    def balcony(self, f, u, v, w, depth=1.3, kind="bars", slab=PALE, rail=DARK, thick=0.18, brackets=None):
        self.bar(f, u - w / 2, u + w / 2, v - thick, v, 0, depth, slab)
        edge = depth - 0.07
        a = w / 2 - 0.07
        path = [f.at(*p) for p in ((u - a, 0, 0), (u - a, 0, edge), (u + a, 0, edge), (u + a, 0, 0))]
        self.railing([(p.x, p.y) for p in path], v + f.origin.z, kind, rail)
        if brackets:
            for x in (u - w / 2 + 0.3, u + w / 2 - 0.3):
                self.corbel(f, x, v - thick, depth * 0.7, brackets)

    def corbel(self, f, u, v, out, finish, wide=0.16):
        a, b = u - wide / 2, u + wide / 2
        side = [(0, -out * 0.8), (out * 0.3, -out * 0.55), (out, -out * 0.12), (out, 0), (0, 0)]
        for x, order in ((b, side), (a, side[::-1])):
            self.face([f.at(x, v + z, n) for n, z in order][::-1], finish)
        for (n, z), (m, y) in zip(side[:3], side[1:4]):
            self.face([f.at(a, v + z, n), f.at(b, v + z, n), f.at(b, v + y, m), f.at(a, v + y, m)], finish)

    def awning(self, f, u, v, w, out=1.1, drop=0.55, finish=ACCENT, stripes=True):
        count = max(1, round(w / 0.45)) if stripes else 1
        for k in range(count):
            a, b = (u - w / 2 + w * c / count for c in (k, k + 1))
            tone = finish if k % 2 == 0 else WHITE
            self.face([f.at(a, v - drop, out), f.at(b, v - drop, out), f.at(b, v, 0.02), f.at(a, v, 0.02)], tone)
            self.face([f.at(a, v - drop - 0.22, out), f.at(b, v - drop - 0.22, out), f.at(b, v - drop, out), f.at(a, v - drop, out)], tone)
        for a in (u - w / 2, u + w / 2):
            self.face([f.at(a, v - drop, out), f.at(a, v, 0.02), f.at(a, v - drop, 0.02)], finish)

    def quoins(self, footprint, low, high, finish, size=0.42, out=0.05):
        """Alternating corner stones."""
        for side, f in enumerate(edges(footprint)):
            # Stones of the front and back cover the ends of the others.
            reach = f.half + (out if side % 2 == 0 else 0)
            count = int((high - low) / size)
            tall = (high - low) / count
            for k in range(count):
                wide = 0.62 if k % 2 == 0 else 0.38
                for a in (-1, 1):
                    x0, x1 = sorted((a * reach, a * (f.half - wide)))
                    self.bar(f, x0, x1, low + k * tall + 0.02, low + (k + 1) * tall - 0.02, 0, out, finish)

    def column(self, x, y, low, high, radius, finish=WHITE, steps=12):
        r = radius
        self.box(x, y, low, r * 2.7, r * 2.7, 0.14, finish)
        self.lathe(x, y, [(r * 1.22, low + 0.14), (r * 1.22, low + 0.24), (r, low + 0.3), (r * 0.88, high - 0.34), (r * 1.2, high - 0.18)], finish, steps)
        self.box(x, y, high - 0.18, r * 2.7, r * 2.7, 0.18, finish)

    def post(self, x, y, low, high, size=0.14, finish=WHITE):
        self.slab(rect(x, y, size, size), low, high, small(finish))

    def steps(self, f, u, w, high, count=3, tread=0.3, finish=CONCRETE):
        """Stairs up to a door sill at `high`, straight out from the wall."""
        for k in range(count):
            top = high * (count - k) / count
            self.bar(f, u - w / 2, u + w / 2, 0, top, 0, tread * (k + 1), finish, under=False)

    # Roofs

    def flat_roof(self, footprint, z, wall, high=0.9, coping=WHITE, deck=DECK, thick=0.28):
        """A deck behind a parapet, with vents and a cable run along its foot."""
        inner = offset(footprint, -thick)
        if deck == DECK:
            deck = random.Random(self.name).choice(DECKS)
            for f in edges(footprint)[2:4]:
                if f.half < 2.5:
                    continue
                run = f.moved(v=z + 0.15, n=-thick)
                self.bar(run, 0.6 - f.half, f.half - 0.6, 0.06, 0.16, -0.3, -0.2, STEEL, back=True)
                for u in (-0.55, 0.62):
                    p = run.at(u * f.half, 0, -0.62)
                    self.lathe(p.x, p.y, [(0.09, p.z), (0.09, p.z + 0.42), (0.19, p.z + 0.42), (0.16, p.z + 0.58), (0, p.z + 0.62)], STEEL, 8)
        self.slab(footprint, z, z + high, wall)
        self.slab(inner[::-1], z + 0.15, z + high, wall)
        self.face([(x, y, z + 0.15) for x, y in inner], deck)
        self.ring(footprint, [(0, z + high), (0.06, z + high), (0.06, z + high + 0.1), (-thick - 0.05, z + high + 0.1), (-thick - 0.05, z + high)], coping)

    def gable(self, x, y, w, d, z, rise, roof=CLAY, wall=RENDER, along="x", over=0.5, verge=0.35, thick=0.16, trim=WHITE, attic=None):
        """Two slopes over walls up to the ridge. `w` runs along the ridge."""
        turn = 0 if along == "x" else 90
        if w * d > 24:
            size = (w * 0.88, d * 0.45) if along == "x" else (d * 0.45, w * 0.88)
            self.far.append(("roof", x, y, *size, z, z + rise * 0.9))
        f = Frame((x, y, 0), turn)
        p = lambda a, c, v: f.at(a, v, c)
        a, h = w / 2, d / 2
        for s in (-1, 1):
            end = Frame(p(s * a, 0, 0), turn + (90 if s > 0 else -90), h)
            self.face([end.at(-h, z), end.at(h, z), end.at(0, z + rise)], wall)
            if attic:
                self.window_flat(end, 0, z + rise * 0.22, attic)
        slope = rise / h
        low = z - over * slope
        for s in (-1, 1):
            e = s * (h + over)
            b = a + verge
            top = [p(-b, e, low + thick), p(b, e, low + thick), p(b, 0, z + rise + thick), p(-b, 0, z + rise + thick)]
            base = [q - UP * thick for q in top]
            if s < 0:
                top, base = top[::-1], base[::-1]
            self.face(top, roof)
            self.face(base[::-1], trim)
            for i in range(4):
                j = (i + 1) % 4
                self.face([base[i], base[j], top[j], top[i]], trim)
        self.tube([p(-a - verge, 0, z + rise + thick), p(a + verge, 0, z + rise + thick)], 0.11, roof)

    def hip(self, x, y, w, d, z, rise, roof=CLAY, over=0.55, trim=WHITE, top=0.0):
        """Four slopes. With `top` they stop at a flat deck that far in."""
        a, b = w / 2 + over, d / 2 + over
        run = top or min(a, b)
        if w * d > 24:
            self.far.append(("roof", x, y, w * 0.6, d * 0.6, z, z + rise * 0.8))
        outer = rect(x, y, 2 * a, 2 * b)
        self.ring(rect(x, y, w, d), [(0, z - 0.02), (over, z - 0.02), (over, z + 0.16)], trim)
        eave = [Vector((*p, z + 0.16)) for p in outer]
        inner = [Vector((*p, z + 0.16 + rise)) for p in rect(x, y, 2 * (a - run), 2 * (b - run))]
        for i in range(4):
            j = (i + 1) % 4
            quad = [eave[i], eave[j], inner[j], inner[i]]
            if (inner[j] - inner[i]).length < 1e-4:
                quad = quad[:3]
            self.face(quad, roof)
            self.tube([eave[i], inner[i]], 0.09, roof, 5)
        if top:
            self.face(inner, DECK)
        elif abs(a - b) > 1e-3:
            ends = (inner[0], inner[1]) if a > b else (inner[1], inner[2])
            self.tube(ends, 0.1, roof, 5)

    def shed(self, footprint_rect, low, high, roof, wall, over=0.35, trim=WHITE, thick=0.18):
        """One slope rising toward the back. `footprint_rect` is x, y, w, d."""
        x, y, w, d = footprint_rect
        a, b = w / 2, d / 2
        pitch = (high - low) / d
        base = min(low, high)
        for s in (-1, 1):
            side = [(x + s * a, y - b, base), (x + s * a, y + b, base), (x + s * a, y + b, high), (x + s * a, y - b, low)]
            self.face(side if s > 0 else side[::-1], wall)
        self.face([(x + a, y + b, base), (x - a, y + b, base), (x - a, y + b, high), (x + a, y + b, high)], wall)
        self.face([(x - a, y - b, base), (x + a, y - b, base), (x + a, y - b, low), (x - a, y - b, low)], wall)
        c, e = a + over, b + over
        corner = lambda i, j, up: Vector((x + i * c, y + j * e, (low if j < 0 else high) + j * over * pitch + up))
        top = [corner(i, j, thick) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        under = [q - UP * thick for q in top]
        self.face(top, roof)
        self.face(under[::-1], trim)
        for i in range(4):
            j = (i + 1) % 4
            self.face([under[i], under[j], top[j], top[i]], trim)

    def dormer(self, f, u, v, style, depth, wall=WHITE, roof=SLATE, peak=0.6):
        """A window house on a roof slope. `f` stands where its front is."""
        w, h = style.w + 0.5, style.h + 0.35
        a = w / 2
        with self.facade(f, v, v + h, wall, u - a, u + a) as face:
            face.window(u, v + 0.15, style)
        for s in (-1, 1):
            side = [f.at(u + s * a, v, 0), f.at(u + s * a, v, -depth), f.at(u + s * a, v + h, -depth), f.at(u + s * a, v + h, 0)]
            self.face(side if s > 0 else side[::-1], wall)
        over = 0.18
        if peak:
            self.face([f.at(u - a, v + h), f.at(u + a, v + h), f.at(u, v + h + peak)], wall)
        for s in (-1, 1):
            e = s * (a + over)
            low = v + h - over * peak / a
            q = [f.at(u + e, low, over), f.at(u + e, low, -depth), f.at(u, v + h + peak, -depth), f.at(u, v + h + peak, over)]
            q = q if s > 0 else q[::-1]
            lift = UP * 0.09
            self.face([c + lift for c in q], roof)
            self.face(q[::-1], wall)
            for i in range(4):
                j = (i + 1) % 4
                self.face([q[i], q[j], q[j] + lift, q[i] + lift], wall)

    def window_flat(self, f, u, v, style):
        """A window laid on a wall that has no opening for it."""
        g = f.moved(n=style.inset + 0.02)
        self.window(g, u, v, style.but(sill=None), style.frame)
        self.surround(g.moved(n=-0.02), u, v, style.but(surround=style.frame), 0.1, 0.03)
        a = style.w / 2
        self.bar(f, u - a - 0.15, u + a + 0.15, v - 0.1, v, 0, style.inset + 0.08, style.frame)

    def chimney(self, x, y, low, high, finish=RED_BRICK, w=0.85, d=0.6, pots=2):
        self.slab(rect(x, y, w, d), low, high, finish)
        self.ring(rect(x, y, w, d), [(0, high - 0.12), (0.09, high - 0.12), (0.09, high + 0.08), (-0.25, high + 0.08)], LIMESTONE)
        self.box(x, y, high, w * 0.8, d * 0.8, 0.09, SOIL)
        for k in range(pots):
            px = x + (k - (pots - 1) / 2) * 0.34
            self.lathe(px, y, [(0.12, high + 0.08), (0.095, high + 0.42), (0.13, high + 0.45), (0.13, high + 0.5), (0.06, high + 0.5)], Finish("smooth", 0xA7603F), 8)

    # Roof and street furniture

    def cooler(self, x, y, z, w=1.1, d=0.9, h=0.85):
        self.box(x, y, z + 0.12, w, d, h, STEEL)
        for s in (-0.35, 0.35):
            self.box(x + s * w, y, z, 0.1, d, 0.12, DARK)
        self.lathe(x, y, [(0.36, z + h + 0.12), (0.36, z + h + 0.2), (0.3, z + h + 0.2), (0.3, z + h + 0.15), (0, z + h + 0.15)], DARK, 12)
        for k in range(3):
            v = z + 0.3 + k * 0.22
            for f in sides(x, y, w, d)[:2]:
                self.bar(f, -f.half * 0.85, f.half * 0.85, v, v + 0.07, 0, 0.025, DARK, ends=False)

    def penthouse(self, x, y, z, w=3.0, d=2.6, h=2.5, wall=PALE, door=0):
        """The stair head on a flat roof."""
        for i, f in enumerate(sides(x, y, w, d)):
            with self.facade(f, z, z + h, wall) as face:
                if i == door:
                    face.door(0, z, 0.95, 2.05, STEEL)
        self.box(x, y, z + h, w + 0.4, d + 0.4, 0.16, WHITE, DECK)

    def solar(self, x, y, z, cols=3, rows=2, tilt=22, size=(1.0, 1.7)):
        """Panels that lean toward the front."""
        a = math.radians(tilt)
        w, l = size
        for r in range(rows):
            for c in range(cols):
                px = x + (c - (cols - 1) / 2) * (w + 0.06) - w / 2
                py = y + (r - (rows - 1) / 2) * (l * math.cos(a) + 0.75) - l * math.cos(a) / 2
                q = [Vector((px, py, z + 0.22)), Vector((px + w, py, z + 0.22))]
                up = Vector((0, l * math.cos(a), l * math.sin(a)))
                q += [q[1] + up, q[0] + up]
                self.face(q, SOLAR, [(0, 0), (1, 0), (1, 2), (0, 2)])
                self.face([p - UP * 0.05 for p in q[::-1]], STEEL)
                for i in range(4):
                    j = (i + 1) % 4
                    self.face([q[i] - UP * 0.05, q[j] - UP * 0.05, q[j], q[i]], STEEL)
                for sx in (0.12, w - 0.12):
                    self.post(px + sx, py + up.y - 0.1, z, z + 0.2 + up.z * 0.94, 0.05, STEEL)

    def tank(self, x, y, z, radius=0.9, high=1.7, legs=1.4, finish=STEEL):
        for k in range(4):
            a = math.pi * (k / 2 + 0.25)
            self.post(x + radius * 0.75 * math.cos(a), y + radius * 0.75 * math.sin(a), z, z + legs, 0.11, DARK)
        t = z + legs
        self.box(x, y, t - 0.08, radius * 1.9, radius * 1.9, 0.1, DARK)
        self.lathe(x, y, [(radius, t), (radius, t + high), (radius * 0.5, t + high + 0.28), (0, t + high + 0.4)], finish, 14)

    def pergola(self, x, y, z, w, d, high=2.4, finish=OAK, count=8):
        for sx in (-1, 1):
            for sy in (-1, 1):
                self.post(x + sx * (w / 2 - 0.15), y + sy * (d / 2 - 0.15), z, z + high, 0.14, finish)
            self.box(x + sx * (w / 2 - 0.15), y, z + high - 0.02, 0.12, d, 0.18, finish)
        for k in range(count):
            self.box(x, y - d / 2 + d * (k + 0.5) / count, z + high + 0.16, w + 0.3, 0.07, 0.14, finish)

    def planter(self, x, y, z, w, d, high=0.5, pot=CONCRETE, plant=SHRUB):
        self.slab(rect(x, y, w, d), z, z + high, pot, SOIL)
        long, short = max(w, d), min(w, d)
        count = max(1, round(long / 0.75))
        pair = [(kind, self.bloom(kind)) for kind in self.garden.sample(BEDS[self.flora], 2)]
        for k in range(count):
            t = (k + 0.5) / count - 0.5
            px, py = (x + t * w, y) if w > d else (x, y + t * d)
            grow, turn = 0.9 + 0.2 * self.random.random(), 360 * self.random.random()
            kind, petal = pair[k % 2]
            radius, tall = SIZES[kind]
            # Beds lie close, and leaves reach a little over the edge.
            room = min(radius, short * 0.62, 0.62) * grow
            self.plant(kind, px, py, z + high - 0.04, tall * math.sqrt(room / radius), room, turn, petal)

    # Plants. The client draws those of tools/plants.

    def plant(self, kind, x, y, z, high=0.0, wide=0.0, turn=0.0, petal=None, leaf=None):
        """Stands at `z`, this high and with this radius. Zero keeps the shape it
        was modelled in. Without a colour the client picks one."""
        tints = " ".join("-" if c is None else f"{c:06x}" for c in (petal, leaf))
        self.mark(f"plant {kind} {high:.2f} {wide:.2f} {tints}", x, y, z, turn)

    def bloom(self, kind):
        """A colour for its flowers, if it has any."""
        return self.garden.choice(BLOOMS[kind]) if kind in BLOOMS else None

    def shrub(self, x, y, z, radius, tall, colour, turn=0.0):
        """About this large, and in flower if the colour is no green."""
        if radius < 0.16:
            return self.plant("cabbage", x, y, z, radius * 1.2, radius * 1.3, turn, leaf=colour)
        if is_green(colour):
            kind = self.garden.choice(SHRUBS[self.flora])
            petal = self.bloom(kind)
        else:
            kind, petal = self.garden.choice(("azalea", "hydrangea")), colour
        wide, high = SIZES[kind]
        own = high / wide * radius * 1.15
        self.plant(kind, x, y, z, own if kind in LOOSE else (own + 2 * radius * tall) / 2, radius * 1.15, turn, petal)

    def hedge(self, x, y, w, d, high=0.8, z=0.0):
        """Clipped, in pieces that stand close."""
        long, deep = max(w, d), min(w, d)
        count = max(1, round(long / (deep * 1.6)))
        for k in range(count):
            t = long * ((k + 0.5) / count - 0.5)
            a, b = (x + t, y) if w >= d else (x, y + t)
            self.plant("hedge", a, b, z, high * 1.12, long / count * 0.67, (0 if w >= d else 90) + 180 * (k % 2))

    def trail(self, f, u, v, n, radius, petal=None):
        """Hangs over an edge."""
        p = f.at(u, v, n)
        kind = "bougainvillea"
        self.plant(kind, p.x, p.y, p.z - radius * 1.1, radius * 1.9, radius * 1.1, f.degrees, petal or self.bloom(kind))

    def cypress(self, x, y, high=4.0, z=0.0, radius=0.55):
        self.plant("cedar", x, y, z, high, radius * 1.2)

    def yard(self, x, y, w, d, finish=PAVING, z=0.045):
        self.box(x, y, 0, w, d, z, finish)

    def fence(self, points, high=0.95, finish=WHITE, gap=0.3):
        for a, b in zip(points, points[1:]):
            a, b = Vector(a), Vector(b)
            way, middle = b - a, (a + b) / 2
            f = Frame((middle.x, middle.y, 0), math.degrees(math.atan2(way.y, way.x)), way.length / 2)
            for v in (0.25, high - 0.25):
                self.bar(f, -f.half, f.half, v, v + 0.08, -0.02, 0.02, finish, back=True)
            count = max(1, round(2 * f.half / gap))
            for k in range(count + 1):
                u = -f.half + 2 * f.half * k / count
                self.bar(f, u - 0.05, u + 0.05, 0, high, 0.0, 0.05, finish, back=True, under=False)

    def core(self, x, y, w, d, low, high, out=0.45):
        """A dark block inside the walls, so no joint shows daylight. Grown by
        `out` to the walls, it is also the building's shape from afar."""
        self.far.append(("wall", x, y, w + 2 * out, d + 2 * out, low, high))
        self.slab(rect(x, y, w, d), low, high, INSIDE, INSIDE)

    # Blender objects

    def paint(self, roof):
        """What the walls or the roof look like from afar: the class the client
        colours, or the colour of the finish that covers most of them."""
        areas = {}
        for face, finish, *_ in self.faces:
            if finish.material in (GLASS, HALL, SCREEN) or finish.colour == INSIDE.colour:
                continue
            normal = Vector((0, 0, 0))
            ring = [self.points[i] for i in face]
            for a, b in zip(ring, ring[1:] + ring[:1]):
                normal += a.cross(b)
            size = normal.length / 2
            up = normal.z / (2 * size) if size else 0
            if size > 0.4 and (up > 0.25 if roof else abs(up) < 0.25):
                areas[finish] = areas.get(finish, 0) + size
        if not areas:
            return "wall"
        finish = max(areas, key=areas.get)
        return finish.material.partition(".")[2] or f"{finish.colour:06x}"

    def blocks(self):
        """The distant blocks as objects, named by what they stand for and how
        they are coloured."""
        out = []
        paints = {kind: self.paint(kind == "roof") for kind in ("wall", "roof")} | {"screen": "000000"}
        # From afar a small part is a few pixels, and every block counts. A
        # chimney or a spire stays, since it makes the outline.
        size = lambda b: b[3] * b[4] * (b[6] - b[5])
        largest = max(map(size, self.far), default=0)
        kept = [b for b in self.far if size(b) >= 0.12 * largest or b[0] == "screen"]
        for b in sorted(self.far, key=lambda b: b[6]):
            if b not in kept and b[6] > max(k[6] for k in kept) + 1.5:
                kept.append(b)
        for i, (kind, x, y, w, d, low, high) in enumerate(kept):
            mesh = bpy.data.meshes.new(" ".join(filter(None, ("far", self.label, kind, str(i), paints[kind]))))
            mesh.from_pydata([(*p, z) for z in (low, high) for p in rect(x, y, w, d)], [], [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])
            out.append(bpy.data.objects.new(mesh.name, mesh))
            bpy.context.scene.collection.objects.link(out[-1])
        return out

    def places(self):
        """The marks as empty objects, which the file holds as bare nodes."""
        out = []
        # A floor of a stack says so, and what it holds is measured from it.
        piece = f"{self.label} " if self.label not in ("", "base") else ""
        for i, (what, x, y, z, turn) in enumerate(self.marks):
            # Numbered, since Blender gives no two objects one name.
            out.append(bpy.data.objects.new(f"mark {piece}{what} #{i}", None))
            out[-1].location = (x, y, z)
            out[-1].rotation_euler.z = math.radians(turn)
            bpy.context.scene.collection.objects.link(out[-1])
        return out

    def object(self):
        mesh = bpy.data.meshes.new(self.name)
        mesh.from_pydata([tuple(p) for p in self.points], [], [f[0] for f in self.faces])
        slots, indices, smooths, places, tints = {}, [], [], [], []
        for polygon, (_, finish, smooth, at, own, clad) in zip(mesh.polygons, self.faces):
            if finish.material not in slots:
                slots[finish.material] = len(slots)
                mesh.materials.append(material(finish.material))
            indices.append(slots[finish.material])
            smooths.append(smooth)
            if at is None:
                n = polygon.normal
                # Turned faces keep level courses: u follows the horizon.
                u = Vector((1, 0, 0)) if abs(n.z) > 0.999 else UP.cross(n).normalized()
                v = n.cross(u) if n.z > -0.999 else Vector((0, 1, 0))
                base = finish.material.split(".")[0]
                if base in ("wood", "driftwood") and not clad:
                    ring = [self.points[i] for i in polygon.vertices]
                    spans = [max(p.dot(a) for p in ring) - min(p.dot(a) for p in ring) for a in (u, v)]
                    # A large upright face is a clad wall as well.
                    wall = abs(n.z) < 0.2 and min(spans) > 0.8
                    way = max((b - a for a, b in zip(ring, ring[1:] + ring[:1])), key=lambda e: e.length)
                    if not wall and abs(way.dot(u)) > abs(way.dot(v)):
                        u, v = v, -u
                scale = METRES[base]
                if v.z > 0.7:
                    v = v * self.courses(base)
                at = [
                    (self.points[i].dot(u) / scale, self.points[i].dot(v) / scale)
                    for i in polygon.vertices
                ]
            for place in at:
                places += place
            tint = own or linear(finish.colour)
            for i in polygon.vertices:
                tints += (*(self.stain(self.points[i], finish.material, tint) if self.stain else tint), 1.0)
        # Adding a layer moves the others in memory, so each is written whole.
        mesh.polygons.foreach_set("material_index", indices)
        mesh.polygons.foreach_set("use_smooth", smooths)
        mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", places)
        mesh.color_attributes.new("Colour", "FLOAT_COLOR", "CORNER").data.foreach_set("color", tints)
        mesh.validate()
        out = bpy.data.objects.new(self.label or self.name, mesh)
        bpy.context.scene.collection.objects.link(out)
        return out


class Stack:
    """A building in pieces: a ground floor, several versions of the floor
    above it and a roof. The client piles up as many floors as the company that
    builds it wants, so each floor is modelled once and may be detailed.

    Every piece starts at height zero. A piece belongs to its building alone:
    nothing is shared between kinds of building."""

    def __init__(self, name):
        self.name, self.pieces = name, []
        self.ground = self.floor = 0.0
        self.cladding, self.flora = "painted", "china"

    def heights(self, ground, floor):
        self.ground, self.floor = ground, floor

    def piece(self, label):
        out = Model(f"{self.name} {label}")
        out.label, out.cladding, out.flora = label, self.cladding, self.flora
        out.rise = {"base": self.ground, "top": 0.0}.get(label, self.floor)
        self.pieces.append(out)
        return out

    def base(self):
        return self.piece("base")

    def floors(self, count=3):
        """Versions of one floor, numbered. They differ in how people live."""
        for k in range(count):
            yield k, self.piece(f"floor {k}")

    def top(self):
        return self.piece("top")

    def rises(self):
        """Where each piece stands in the file: a complete small building."""
        count = len(self.pieces) - 2
        return [0.0] + [self.ground + self.floor * k for k in range(count + 1)]


class Facade:
    """A wall panel that collects its openings and is cut on leaving."""

    def __init__(self, model, f, u0, u1, v0, v1, finish):
        self.model, self.f, self.finish = model, f, finish
        self.area = (u0, u1, v0, v1)
        self.holes = []

    def __enter__(self):
        return self

    def __exit__(self, kind, *_):
        if kind is None:
            self.model.wall(self.f, *self.area, self.finish, self.holes)

    def hole(self, u, v, w, h, arch=0.0):
        self.holes.append((u - w / 2, u + w / 2, v, v + h, arch))

    def window(self, u, v, style):
        self.hole(u, v, style.w, style.h, style.arch)
        self.model.window(self.f, u, v, style, self.finish)

    def row(self, us, v, style):
        for u in us:
            self.window(u, v, style)

    def door(self, u, v, w=1.0, h=2.2, leaf=ACCENT, fanlight=0.0, **rest):
        self.hole(u, v, w, h + fanlight)
        self.model.door(self.f, u, v, w, h, leaf, fanlight=fanlight, reveal=self.finish, **rest)

    def shopfront(self, u, v, w, h, frame=DARK, cols=3, door=None, inset=0.25, base=0.45):
        """Plate glass over a low panel. `door` is the pane that opens."""
        self.hole(u, v, w, h)
        m, f = self.model, self.f
        for i in range(1, 4):
            shape = outline(u, v, w, h)
            (a, b), (c, d) = shape[i], shape[(i + 1) % 4]
            m.face([f.at(a, b, 0), f.at(c, d, 0), f.at(c, d, -inset), f.at(a, b, -inset)], self.finish)
        wide = w / cols
        for k in range(cols):
            a = u - w / 2 + k * wide
            low = v if k == door else v + base
            if k != door:
                m.bar(f, a, a + wide, v, low, -inset, -inset + 0.12, frame, ends=False, under=False)
            m.pane(f, [(a, low), (a + wide, low), (a + wide, v + h), (a, v + h)], -inset)
            if k == door:
                m.bar(f, a + wide * 0.8, a + wide * 0.86, v + 0.9, v + 1.5, -inset, -inset + 0.1, STEEL)
        for k in range(cols + 1):
            a = u - w / 2 + k * wide
            m.bar(f, a - 0.05, a + 0.05, v, v + h, -inset, -inset + 0.1, frame, under=False)
        for y in (v + h - 0.55, v + h - 0.08):
            m.bar(f, u - w / 2, u + w / 2, y, y + 0.08, -inset, -inset + 0.09, frame, ends=False)


def linear(colour):
    return tuple(((colour >> shift & 255) / 255) ** 2.2 for shift in (16, 8, 0))


# Stand-ins for the colours the client picks per lot, for previews only.
SAMPLE = {"wall": 0xE4D3B0, "roof": 0xB4573A, "accent": 0x2F6A6A}
TEXTURES = None


def material(name):
    """A Blender material that shows a finish as the client does."""
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    out = bpy.data.materials.new(name)
    out.use_nodes = True
    nodes, links = out.node_tree.nodes, out.node_tree.links
    shader = nodes["Principled BSDF"]
    if name in (GLASS, HALL):
        shader.inputs["Base Color"].default_value = (0.03, 0.055, 0.07, 1)
        shader.inputs["Roughness"].default_value = 0.08
        return out
    if name.startswith("lamp"):
        glow = nodes.new("ShaderNodeVertexColor")
        glow.layer_name = "Colour"
        links.new(glow.outputs["Color"], shader.inputs["Base Color"])
        links.new(glow.outputs["Color"], shader.inputs["Emission Color"])
        shader.inputs["Emission Strength"].default_value = 0.8
        return out
    if name.startswith(CLOTH):
        tint = nodes.new("ShaderNodeVertexColor")
        tint.layer_name = "Colour"
        links.new(tint.outputs["Color"], shader.inputs["Base Color"])
        shader.inputs["Roughness"].default_value = 0.9
        return out
    if name == SCREEN:
        # Any picture will do for a preview.
        place = nodes.new("ShaderNodeUVMap")
        links.new(place.outputs["UV"], shader.inputs["Emission Color"])
        shader.inputs["Base Color"].default_value = (0, 0, 0, 1)
        shader.inputs["Emission Strength"].default_value = 1.0
        return out
    base, _, kind = name.partition(".")
    tint = nodes.new("ShaderNodeVertexColor")
    tint.layer_name = "Colour"
    if TEXTURES is None:
        links.new(tint.outputs["Color"], shader.inputs["Base Color"])
        return out
    image = {}
    for part in ("color", "surface"):
        node = nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str(TEXTURES / f"{base}_{part}.png"), check_existing=True)
        node.image.alpha_mode = "CHANNEL_PACKED"
        node.image.colorspace_settings.name = "sRGB" if part == "color" else "Non-Color"
        image[part] = node
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(image["surface"].outputs["Color"], split.inputs["Color"])

    def times(a, b, factor=None):
        node = nodes.new("ShaderNodeMix")
        node.data_type, node.blend_type, node.clamp_result = "RGBA", "MULTIPLY", False
        node.inputs["Factor"].default_value = 1.0
        links.new(a, node.inputs["A"])
        if isinstance(b, tuple):
            node.inputs["B"].default_value = b
        else:
            links.new(b, node.inputs["B"])
        if factor:
            links.new(factor, node.inputs["Factor"])
        return node.outputs["Result"]

    paint = times(tint.outputs["Color"], (2.0, 2.0, 2.0, 1.0))
    if kind:
        paint = times(paint, (*linear(SAMPLE[kind]), 1.0))
    links.new(times(image["color"].outputs["Color"], paint, image["surface"].outputs["Alpha"]), shader.inputs["Base Color"])
    links.new(split.outputs["Blue"], shader.inputs["Roughness"])
    join = nodes.new("ShaderNodeCombineColor")
    links.new(split.outputs["Red"], join.inputs["Red"])
    links.new(split.outputs["Green"], join.inputs["Green"])
    join.inputs["Blue"].default_value = 1.0
    bump = nodes.new("ShaderNodeNormalMap")
    links.new(join.outputs["Color"], bump.inputs["Color"])
    links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    return out
