"""Building sites, which look different in each country: a green net on yellow
pipes behind blue sheets in China, pale mesh round a frame of steel or timber in
Japan, bare concrete under a cage of steel forms in South Korea, and rooms that
come wrapped from a factory in Singapore.

A house is built on a lot of its own in three stages, each a whole model. A larger
building takes any size, so its scaffold comes in bays that stand side by side and on
each other: the client counts them out. The upper part of a tower crane turns, so it
is among the [vehicles](../vehicles/cranes.py)."""
from typing import NamedTuple

from details import *
from grounds import EARTH, GROUND, ROUGH, ground, patch
from harbour import beam, plate, sized, toward

# A storey of a scaffold, and of whatever is built behind it. Two lifts each.
STOREY, LIFT = 3.4, 1.7
# Along a bay from one post to the next, and a scaffold from its middle outward:
# posts, the net, and the edge of the piece.
STEP = 1.5
POSTS, NET, EDGE = (-0.37, 0.32), 0.40, 0.45

ZINC = Finish("girder", 0xAEB6B9)
RUST = Finish("smooth", 0x7A4632)
BARE = Finish("concrete", 0xB9B6AC)
FRESH = Finish("concrete", 0x9FA09A)
PLY = Finish("wood", 0xB98A52)
PINE = Finish("wood", 0xD8B27A)
WRAP = Finish("smooth", 0xEEF1F2)
FILM = Finish("smooth", 0x5FA6D6)
INK = Finish("smooth", 0xF5F3EC)
GOLD = Finish("smooth", 0xF2C63A)
CROSS = Finish("smooth", 0x1F8A4C)
SAFETY = Finish("smooth", 0xE8B62E)
ORANGE = Finish("smooth", 0xE8702A)
TARP = Finish("smooth", 0x2F6DB5)
LAMP = Finish("smooth", 0xFFF4D2)
SANDY = Finish("gravel", 0xD2B98A)
RED_CLAY = Finish("brick", 0xA8523C)
HOLLOW = Finish("brick", 0xC47B4E)


class Style(NamedTuple):
    """What a country builds with."""

    net: Finish
    pipe: Finish
    board: Finish
    toe: tuple  # the stripes of the boards at the feet of the workers
    fence: Finish
    trim: Finish  # posts and cap of the fence
    sign: Finish
    ink: Finish
    mast: Finish
    roof: Finish  # of the cabin
    netted: bool = True  # wrapped from the ground, or only guarded at each lift


STYLES = {
    "china": Style(Finish("smooth", 0x3A7D53), Finish("smooth", 0xDDA920), Finish("wood", 0xB08A55), (Finish("smooth", 0xC9352B), INK), Finish("corrugated", 0x2F74B8), WRAP, Finish("smooth", 0xC4261D), GOLD, Finish("girder", 0xE5A91F), Finish("corrugated", 0x2B6CB4)),
    "japan": Style(Finish("smooth", 0xC4CED2), Finish("smooth", 0xA7AFB2), Finish("seam", 0xA9B0B2), (WRAP, WRAP), Finish("panel", 0xF0F1EE), Finish("smooth", 0xC9CED0), WRAP, CROSS, Finish("girder", 0xE8E6DF), Finish("smooth", 0xB9BFC2)),
    "korea": Style(Finish("smooth", 0x2D62A8), Finish("smooth", 0xA7AFB2), Finish("seam", 0x9EA5A8), (Finish("smooth", 0xE8702A), INK), Finish("panel", 0xE4E8EA), Finish("smooth", 0x3C5F86), WRAP, CROSS, Finish("girder", 0xD9652B), Finish("smooth", 0x5F7F9E)),
    "singapore": Style(Finish("smooth", 0xE97A2C), Finish("smooth", 0xB9C2C6), PLY, (SAFETY, Finish("smooth", 0x23262A)), Finish("panel", 0xF1F2EC), Finish("smooth", 0x3E8E5A), Finish("smooth", 0xE97A2C), INK, Finish("girder", 0xE9ECEC), Finish("smooth", 0x3E8E5A), False),
}


# Scaffolds. `f` stands on the middle line of one side and faces outward.


def pipe(m, a, b, finish, r=0.032):
    m.tube([a, b], r, finish, 5)


def posts(u0, u1):
    """Where the posts of a bay stand: never on its ends, which it shares."""
    count = round((u1 - u0) / STEP)
    return [u0 + (u1 - u0) * (k + 0.5) / count for k in range(count)]


def boards(m, f, u0, u1, z, s):
    for a, b in ((-0.40, -0.19), (-0.17, 0.04), (0.06, 0.27)):
        m.bar(f, u0, u1, z - 0.05, z, a, b, s.board, ends=False, back=True)


def stripes(m, f, u0, u1, z, s, n=NET + 0.012, high=0.2, wide=0.375):
    """A board with slanting stripes."""
    m.bar(f, u0, u1, z, z + high, n - 0.02, n, s.toe[0], ends=False, back=True)
    if s.toe[0] == s.toe[1]:
        return
    count = round((u1 - u0) / wide / 2)
    for k in range(count):
        u = u0 + (u1 - u0) * k / count
        w = (u1 - u0) / count / 2
        m.face([f.at(u, z + 0.004, n + 0.008), f.at(u + w, z + 0.004, n + 0.008), f.at(u + w * 1.45, z + high - 0.004, n + 0.008), f.at(u + w * 0.45, z + high - 0.004, n + 0.008)], s.toe[1])


def guard(m, f, u0, u1, z, s, inner=False):
    """Rails for the hands, and the pipes that carry the boards."""
    for n in POSTS:
        pipe(m, f.at(u0, z - 0.09, n), f.at(u1, z - 0.09, n), s.pipe)
    for v in (0.55, 1.05):
        pipe(m, f.at(u0, z + v, POSTS[1]), f.at(u1, z + v, POSTS[1]), s.pipe)
    if inner:
        pipe(m, f.at(u0, z + 1.05, POSTS[0]), f.at(u1, z + 1.05, POSTS[0]), s.pipe)


def uprights(m, f, u0, u1, low, high, s, rows=POSTS):
    for u in posts(u0, u1):
        for n in rows:
            pipe(m, f.at(u, low, n), f.at(u, high, n), s.pipe)
        for k in range(2):
            z = low + (k + 0.96) * LIFT
            if z < high:
                pipe(m, f.at(u, z, -EDGE), f.at(u, z, POSTS[1] + 0.05), s.pipe, 0.026)


def braces(m, f, u0, u1, z, s, up=True):
    a, b = (z, z + STOREY - 0.06) if up else (z + STOREY - 0.06, z)
    pipe(m, f.at(u0 + 0.03, a + 0.03, POSTS[1] + 0.045), f.at(u1 - 0.03, b + 0.03, POSTS[1] + 0.045), s.pipe, 0.026)


def net(m, f, u0, u1, z0, z1, s, n=NET):
    """A sheet tied to every post and every lift."""
    if s.net is None:
        return
    m.cloth(f, u0, u1, z0, z1, s.net, "net", n, step=0.5)


def hoarding(m, f, u0, u1, s, high=2.4, n=0.0, back=True):
    """Sheets that keep people out, as the country puts them up."""
    count = max(1, round((u1 - u0) / 1.5))
    m.bar(f, u0, u1, 0.0, 0.22, n - 0.09, n + 0.05, CONCRETE, ends=False, back=back)
    m.bar(f, u0, u1, 0.22, high, n - 0.03, n, s.fence, ends=False, back=back)
    m.bar(f, u0, u1, high, high + 0.09, n - 0.06, n + 0.03, s.trim, ends=False, back=back)
    for k in range(count + 1):
        u = min(max(u0 + (u1 - u0) * k / count, u0 + 0.03), u1 - 0.03)
        m.bar(f, u - 0.03, u + 0.03, 0.22, high, n, n + 0.03, s.trim, under=False)
    low = n + 0.012
    if s.trim.colour == STYLES["korea"].trim.colour:
        # A painted wave of hills in two blues.
        for colour, base, swing, lift, way in ((0x9CC3DD, 1.25, 0.25, 0.0, 0), (0x4C86B8, 0.8, 0.2, 0.01, 2)):
            steps = 4 * count
            ridge = [(u0 + 0.06 + (u1 - u0 - 0.12) * k / steps, base + swing * math.sin(way + 2 * math.pi * k / steps)) for k in range(steps + 1)]
            for (a, h), (b, g) in zip(ridge, ridge[1:]):
                m.face([f.at(a, 0.24, low + lift), f.at(b, 0.24, low + lift), f.at(b, g, low + lift), f.at(a, h, low + lift)], Finish("smooth", colour))
    elif s.trim.colour == STYLES["singapore"].trim.colour:
        # A hedge is printed along its foot.
        m.bar(f, u0, u1, 0.22, 1.15, n, n + 0.02, Finish("leaves", 0x5C8F42), ends=False)
    elif s.trim.colour == STYLES["japan"].trim.colour:
        m.bar(f, u0, u1, high - 0.42, high - 0.3, n, n + 0.012, CROSS, ends=False)


def cross(m, f, u, v, size, n, ink=CROSS):
    """The green cross of safety."""
    t = size * 0.34
    m.bar(f, u - size / 2, u + size / 2, v - t / 2, v + t / 2, n, n + 0.02, ink)
    m.bar(f, u - t / 2, u + t / 2, v - size / 2, v + size / 2, n, n + 0.026, ink)


def writing(m, f, u, v, w, size, ink, n):
    count = max(1, int(w / (size * 1.3)))
    for k in range(count):
        glyph(m, f, u + (k - (count - 1) / 2) * size * 1.3, v, size, ink, n)


def bay_base(m, f, u0, u1, s):
    """The lowest storey: sheets along the street, and the net above them."""
    for u in posts(u0, u1):
        for n in POSTS:
            m.bar(Frame(f.at(u, 0, n), f.degrees), -0.08, 0.08, 0, 0.03, -0.08, 0.08, s.pipe)
    uprights(m, f, u0, u1, 0.03, STOREY, s, POSTS[:1])
    hoarding(m, f, u0, u1, s, 2.4, NET, False)
    # A roof over the pavement catches what falls.
    boards(m, f, u0, u1, STOREY - LIFT, s)
    boards(m, f, u0, u1, STOREY, s)
    net(m, f, u0, u1, 2.45, STOREY, s, NET - 0.02)


def bay_floor(m, f, u0, u1, z, s, k, netted=True):
    boards(m, f, u0, u1, z + LIFT, s)
    boards(m, f, u0, u1, z + STOREY, s)
    if netted:
        # Nobody sees the pipes in front through the net, but from above.
        uprights(m, f, u0, u1, z, z + STOREY, s, POSTS[:1])
        net(m, f, u0, u1, z, z + STOREY, s)
        if k == 1:
            stripes(m, f, u0, u1, z + 0.02, s, NET + 0.03)
        elif k == 2:
            pipe(m, f.at(u0, z + LIFT, NET + 0.005), f.at(u1, z + LIFT, NET + 0.005), s.pipe, 0.028)
        return
    uprights(m, f, u0, u1, z, z + STOREY, s)
    for v in (z + LIFT, z + STOREY):
        guard(m, f, u0, u1, v, s) if v < z + STOREY else [pipe(m, f.at(u0, v - 0.09, n), f.at(u1, v - 0.09, n), s.pipe) for n in POSTS]
    for v in (0.55, 1.05):
        pipe(m, f.at(u0, z + v, POSTS[1]), f.at(u1, z + v, POSTS[1]), s.pipe)
    # A band of mesh at each lift, as high as the rail.
    for v in (z, z + LIFT):
        net(m, f, u0, u1, v + 0.14, v + 0.9, s, POSTS[1] + 0.04)
    if k == 1:
        stripes(m, f, u0, u1, z, s)
    braces(m, f, u0, u1, z, s, k != 2)


def bay_top(m, f, u0, u1, z, s, bare=False):
    """Where the workers stand: posts that wait for the next lift, rails, and the
    upper edge of the net."""
    uprights(m, f, u0, u1, z, z + (1.3 if bare else 2.15), s)
    guard(m, f, u0, u1, z, s)
    if bare:
        stripes(m, f, u0, u1, z + 0.02, s, NET + 0.03)
        return
    net(m, f, u0, u1, z, z + 1.15, s, NET if s.netted else POSTS[1] + 0.04)
    stripes(m, f, u0, u1, z + 1.12 if s.netted else z + 0.02, s, NET + 0.03, 0.16)


def corner(m, x, y, turn, z, s, part, k=0, bare=False):
    """The square where two sides meet. At zero it faces the front and the right."""
    f, g = Frame((x, y, 0), turn), Frame((x, y, 0), turn + 90)
    e = NET - 0.02
    if part == "base":
        for h, a, b in ((f, -EDGE, EDGE - 0.02), (g, -EDGE + 0.02, EDGE)):
            hoarding(m, h, a, b, s, 2.4, NET - 0.005, False) if h is f else hoarding(m, h, -NET + 0.03, EDGE, s, 2.4, NET - 0.005, False)
        net(m, f, -EDGE, e, 2.45, STOREY, s, e)
        net(m, g, -e, EDGE, 2.45, STOREY, s, e)
        m.box(*f.at(0, 0, 0).xy, STOREY - 0.05, 0.78, 0.78, 0.05, s.board)
        m.bar(f, e, e + 0.05, 0.0, STOREY, e, e + 0.05, s.trim, back=True, under=False)
        return
    if part == "top":
        pipe(m, f.at(POSTS[1], z, POSTS[1]), f.at(POSTS[1], z + (1.3 if bare else 2.15), POSTS[1]), s.pipe, 0.036)
        for h, a, b in ((f, -EDGE, POSTS[1]), (g, -POSTS[1], EDGE)):
            for v in (0.55, 1.05):
                pipe(m, h.at(a, z + v, POSTS[1]), h.at(b, z + v, POSTS[1]), s.pipe)
        if bare:
            for h, a, b in ((f, -EDGE, NET + 0.03), (g, -NET - 0.03, EDGE)):
                m.bar(h, a, b, z + 0.02, z + 0.22, NET + 0.01, NET + 0.03, s.toe[0], ends=False, back=True)
            return
        o = NET if s.netted else POSTS[1] + 0.04
        net(m, f, -EDGE, o, z, z + 1.15, s, o)
        net(m, g, -o, EDGE, z, z + 1.15, s, o)
        for h, a, b in ((f, -EDGE, NET + 0.03), (g, -NET - 0.03, EDGE)):
            v = z + 1.12 if s.netted else z + 0.02
            m.bar(h, a, b, v, v + 0.16, NET + 0.01, NET + 0.03, s.toe[0], ends=False, back=True)
        return
    m.box(*f.at(0, 0, 0).xy, z + LIFT - 0.05, 0.78, 0.78, 0.05, s.board)
    m.box(*f.at(0, 0, 0).xy, z + STOREY - 0.05, 0.78, 0.78, 0.05, s.board)
    pipe(m, f.at(POSTS[1], z, POSTS[1]), f.at(POSTS[1], z + STOREY, POSTS[1]), s.pipe, 0.036)
    if s.netted:
        net(m, f, -EDGE, NET, z, z + STOREY, s)
        net(m, g, -NET, EDGE, z, z + STOREY, s)
    else:
        o = POSTS[1] + 0.04
        for v in (z, z + LIFT):
            net(m, f, -EDGE, o, v + 0.14, v + 0.9, s, o)
            net(m, g, -o, EDGE, v + 0.14, v + 0.9, s, o)
            for h, a, b in ((f, -EDGE, POSTS[1]), (g, -POSTS[1], EDGE)):
                pipe(m, h.at(a, v + 1.05, POSTS[1]), h.at(b, v + 1.05, POSTS[1]), s.pipe)
    if k == 1 and s.netted:
        for h, a, b in ((f, -EDGE, NET + 0.03), (g, -NET - 0.03, EDGE)):
            m.bar(h, a, b, z + 0.02, z + 0.22, NET + 0.01, NET + 0.03, s.toe[0], ends=False, back=True)


def bays(country, wide):
    """A stack of one bay, as wide as this."""

    @sized(wide, 2 * EDGE)
    def design(b):
        s = STYLES[country]
        b.heights(STOREY, STOREY)
        f, h = Frame((0, 0, 0), 0), wide / 2
        base = b.base()
        bay_base(base, f, -h, h, s)
        base.far.append(("wall", 0, 0, wide, 0.8, 0, STOREY))
        for k, m in b.floors(3):
            bay_floor(m, f, -h, h, 0, s, k, s.netted)
            m.far.append(("wall", 0, 0, wide, 0.8, 0, STOREY))
        top = b.top()
        bay_top(top, f, -h, h, 0, s)
        top.far.append(("wall", 0, 0, wide, 0.8, 0, 1.2))

    design.__name__ = f"{country}_scaffold" + ("" if wide > 2 else "_narrow")
    return design


def bends(country):
    @sized(2 * EDGE, 2 * EDGE)
    def design(b):
        s = STYLES[country]
        b.heights(STOREY, STOREY)
        base = b.base()
        corner(base, 0, 0, 0, 0, s, "base")
        base.far.append(("wall", 0, 0, 0.8, 0.8, 0, STOREY))
        for k, m in b.floors(3):
            corner(m, 0, 0, 0, 0, s, "floor", k)
            m.far.append(("wall", 0, 0, 0.8, 0.8, 0, STOREY))
        top = b.top()
        corner(top, 0, 0, 0, 0, s, "top")
        top.far.append(("wall", 0, 0, 0.8, 0.8, 0, 1.2))

    design.__name__ = f"{country}_scaffold_corner"
    return design


# What stands behind an open scaffold.


@sized(3.0, 0.6)
def korea_shell(b):
    """Bare concrete as the forms leave it, with openings for windows."""
    b.heights(STOREY, STOREY)
    f = Frame((0, -0.24, 0), 0)

    def storey(m, k):
        hole = [(-0.95, 0.95, 0.95, 2.5, 0)] if k != 1 else [(-1.05, -0.1, 0.35, 2.5, 0), (0.35, 1.1, 1.2, 2.5, 0)]
        m.wall(f, -1.5, 1.5, 0, STOREY, BARE, hole)
        for a, c, low, high, _ in hole:
            # Thick walls, and the dark behind them.
            for p, q, way in (((a, low), (a, high), (1, 0, 0)), ((c, low), (c, high), (-1, 0, 0)), ((a, high), (c, high), (0, 0, -1)), ((a, low), (c, low), (0, 0, 1))):
                toward(m, [f.at(*p, 0), f.at(*q, 0), f.at(*q, -0.42), f.at(*p, -0.42)], FRESH, way)
            m.bar(f, a, c, low, high, -0.44, -0.42, INSIDE)
            m.bar(f, a, c, low + 0.95, low + 1.0, -0.1, -0.06, ORANGE, ends=False, back=True)
            m.bar(f, a, c, low + 0.5, low + 0.55, -0.1, -0.06, ORANGE, ends=False, back=True)
        # The joint of the floors, holes of the ties and a stain below them.
        m.bar(f, -1.5, 1.5, -0.02 if m.label != "base" else 0, 0.1, 0, 0.035, FRESH, ends=False)
        for u in (-1.28, 1.28):
            for v in (0.7, 1.7, 2.8):
                m.bar(f, u - 0.035, u + 0.035, v, v + 0.07, 0, 0.012, DARK)
        m.box(0, 0.28, 0, 3.0, 0.04, STOREY, INSIDE)
        m.far.append(("wall", 0, 0, 3.0, 0.5, 0, STOREY))

    storey(b.base(), 0)
    for k, m in b.floors(3):
        storey(m, k)
    top = b.top()
    top.box(0, 0, 0, 3.0, 0.5, 0.12, FRESH)
    for u in (-1.2, -0.7, -0.2, 0.3, 0.8, 1.3):
        for y in (-0.12, 0.12):
            top.tube([(u, y, 0.1), (u, y, 0.85)], 0.016, RUST, 3)
    top.box(0, -0.29, 0, 3.0, 0.02, 0.1, FRESH)
    top.box(0, 0.29, 0, 3.0, 0.02, 0.1, FRESH)
    top.far.append(("wall", 0, 0, 3.0, 0.5, 0, 0.12))


@sized(3.0, 0.6)
def singapore_shell(b):
    """Rooms from a factory, wrapped against the rain and piled on each other."""
    b.heights(STOREY, STOREY)
    f = Frame((0, -0.22, 0), 0)

    def storey(m, k):
        m.bar(f, -1.46, 1.46, 0.08, STOREY - 0.04, -0.5, 0, WRAP._replace(material="panel"), back=True)
        m.bar(f, -1.5, 1.5, 0, 0.08, -0.46, -0.05, DARK, ends=False, back=True)
        m.bar(f, -1.5, 1.5, STOREY - 0.04, STOREY, -0.46, -0.05, DARK, ends=False, back=True)
        # The steel frame shows at the edges. The window is glazed and filmed.
        for a, c in ((-1.46, -1.34), (1.34, 1.46)):
            m.bar(f, a, c, 0.08, STOREY - 0.04, 0, 0.03, Finish("smooth", 0x9FB2BC))
        for v in (0.08, STOREY - 0.2):
            m.bar(f, -1.34, 1.34, v, v + 0.16, 0, 0.03, Finish("smooth", 0x9FB2BC))
        u, w = ((0, 0.95), (-0.45, 0.6), (0.35, 0.8))[k]
        m.bar(f, u - w, u + w, 0.95, 2.6, 0, 0.05, DARK)
        for a in (-1, 1):
            m.bar(f, u + a * w / 2 - w / 2 + 0.05, u + a * w / 2 + w / 2 - 0.05, 1.0, 2.55, 0.05, 0.062, FILM)
        # Tape over the seams of the wrap, and its number.
        for v in (0.62, 2.86):
            m.bar(f, -1.34, 1.34, v, v + 0.05, 0, 0.01, FILM, ends=False)
        glyph(m, f, -u + (0.75 if u <= 0 else -0.45), 0.3, 0.22, Finish("smooth", 0x3A5568), 0.004)
        for a in (-1.4, 1.4):
            m.box(a, -0.27, STOREY - 0.12, 0.14, 0.06, 0.1, ORANGE)
        m.box(0, 0.29, 0.0, 3.0, 0.02, 0.1, DARK)
        m.far.append(("wall", 0, 0, 3.0, 0.5, 0, STOREY))

    storey(b.base(), 0)
    for k, m in b.floors(3):
        storey(m, k)
    top = b.top()
    top.box(0, 0.02, 0, 2.92, 0.5, 0.1, Finish("smooth", 0xC9D3D8))
    for u in (-1.35, 1.35):
        top.box(u, 0.02, 0.1, 0.16, 0.16, 0.14, ORANGE)
    top.box(0, -0.29, 0, 3.0, 0.02, 0.08, DARK)
    top.box(0, 0.29, 0, 3.0, 0.02, 0.08, DARK)
    top.far.append(("wall", 0, 0, 3.0, 0.5, 0, 0.12))


# The masts of tower cranes


def masts(country):
    @sized(3.22, 3.22)
    def design(b):
        s = STYLES[country]
        tall, half = 3.0, (0.8 if country in ("china", "korea") else 0.95)
        b.heights(tall, tall)
        paint, other = s.mast, {"japan": Finish("girder", 0xC63A2E), "singapore": Finish("girder", 0x2C6FB0)}.get(country, s.mast)

        def section(m, low, finish, k=0):
            for x in (-half, half):
                for y in (-half, half):
                    beam(m, (x, y, low), (x, y, tall), 0.17, 0.17, finish, ends=False)
                    m.box(x, y, tall - 0.16, 0.26, 0.26, 0.12, finish)
            for i in range(2):
                z = low + (tall - low) * i / 2
                rise = (tall - low) / 2
                for turn in range(4):
                    f = Frame((0, 0, 0), 90 * turn)
                    pipe(m, f.at(-half, z + 0.08, half), f.at(half, z + 0.08, half), finish, 0.05)
                    a, c = (-half, half) if (i + turn) % 2 else (half, -half)
                    pipe(m, f.at(a, z + 0.1, half), f.at(c, z + rise, half), finish, 0.045)
            # A ladder inside, now and then a landing.
            for x in (-0.2, 0.2):
                pipe(m, (x, half * 0.45, low), (x, half * 0.45, tall), ZINC, 0.022)
            for i in range(8):
                z = low + (tall - low) * (i + 0.5) / 8
                pipe(m, (-0.2, half * 0.45, z), (0.2, half * 0.45, z), ZINC, 0.014)
            if k == 1:
                m.box(0, 0.05, tall - 0.2, 2 * half - 0.2, 2 * half - 0.3, 0.04, Finish("seam", 0x9BA3A6))

        base = b.base()
        base.box(0, 0, 0, 3.0, 3.0, 0.55, CONCRETE)
        for x in (-half, half):
            for y in (-half, half):
                base.box(x, y, 0.55, 0.5, 0.5, 0.06, s.mast)
        section(base, 0.6, paint)
        base.far.append(("wall", 0, 0, 1.5, 1.5, 0, tall))
        for k, m in b.floors(3):
            # Bands in two colours, so that planes see it.
            section(m, 0, other if k == 1 else paint, k)
            m.far.append(("wall", 0, 0, 1.5, 1.5, 0, tall))
        top = b.top()
        top.box(0, 0, 0, 2 * half + 0.5, 2 * half + 0.5, 0.18, paint)
        top.cylinder(0, 0, 0.18, 0.62, half * 0.95, STEEL, 18)
        for turn in range(4):
            f = Frame((0, 0, 0), 90 * turn)
            top.bar(f, -half - 0.6, half + 0.6, 0.02, 0.08, half + 0.25, half + 0.65, Finish("seam", 0x9BA3A6), back=True)
        ring = [(x * (half + 0.62), y * (half + 0.62)) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1), (-1, -1))]
        top.railing([Vector((*p, 0)) for p in ring], 0.08, "bars", SAFETY, 1.0)
        top.far.append(("wall", 0, 0, 1.8, 1.8, 0, 0.6))

    design.__name__ = f"{country}_mast"
    return design


# Things that lie about


def heap(m, x, y, r, finish, tall=0.55, z=GROUND):
    m.blob(x, y, z - 0.1, r, finish, tall)


def rebar(m, x, y, z, high, size=0.3):
    """The steel of a column, ready for concrete."""
    r = size / 2
    for a, b in ((-r, -r), (r, -r), (r, r), (-r, r), (0, -r), (0, r)):
        m.tube([(x + a, y + b, z), (x + a, y + b, z + high)], 0.016, RUST, 3)
    for k in range(max(2, int(high / 0.28))):
        h = z + 0.12 + k * 0.28
        m.tube([(x - r, y - r, h), (x + r, y - r, h), (x + r, y + r, h), (x - r, y + r, h), (x - r, y - r, h)], 0.011, RUST, 3)


def bricks(m, x, y, finish, z=GROUND, rows=4, turn=0.0):
    """Bricks on a pallet, with a strap round them."""
    f = Frame((x, y, z), turn)
    m.bar(f, -0.6, 0.6, 0, 0.12, -0.5, 0.5, PINE, back=True)
    for k in range(rows):
        t = 0.012 * (k % 2)
        m.bar(f, -0.56 + t, 0.56 - t, 0.12 + 0.24 * k, 0.12 + 0.24 * (k + 1), -0.46 + t, 0.46 - t, finish, back=True)
    m.bar(f, -0.3, -0.26, 0.12, 0.13 + 0.24 * rows, -0.47, 0.47, DARK, back=True)


def planks(m, x, y, long, finish=PINE, z=GROUND, rows=4, wide=1.0, turn=0.0):
    f = Frame((x, y, z), turn)
    for u in (-long * 0.35, long * 0.35):
        m.bar(f, u - 0.06, u + 0.06, 0, 0.1, -wide / 2, wide / 2, WALNUT, back=True)
    for k in range(rows):
        t = 0.05 * m.random.random()
        m.bar(f, -long / 2 + t, long / 2 - t, 0.1 + 0.11 * k, 0.2 + 0.11 * k, -wide / 2 + t, wide / 2 - t, finish, back=True)


def bundle(m, x, y, long, finish=RUST, z=GROUND, turn=0.0, r=0.03, count=9):
    f = Frame((x, y, z), turn)
    for u in (-long * 0.3, long * 0.3):
        m.bar(f, u - 0.06, u + 0.06, 0, 0.1, -0.35, 0.35, WALNUT, back=True)
    for k in range(count):
        row, at = divmod(k, 5)
        n = (at - 2) * 2.1 * r + (row % 2) * r
        slip = 0.15 * m.random.random()
        m.tube([f.at(-long / 2 + slip, 0.1 + r + row * 1.8 * r, n), f.at(long / 2 + slip - 0.1, 0.1 + r + row * 1.8 * r, n)], r, finish, 5)


def cone(m, x, y, z=GROUND):
    m.box(x, y, z, 0.34, 0.34, 0.04, Finish("smooth", 0xC94A22))
    m.lathe(x, y, [(0.13, z + 0.04), (0.09, z + 0.28)], ORANGE, 8)
    m.lathe(x, y, [(0.09, z + 0.28), (0.065, z + 0.44)], INK, 8)
    m.lathe(x, y, [(0.065, z + 0.44), (0.025, z + 0.68)], ORANGE, 8)


def drum(m, x, y, z=GROUND, turn=0.0, paint=ORANGE):
    """A small mixer on two wheels."""
    f = Frame((x, y, z), turn)
    for s in (-1, 1):
        m.tube([f.at(s * 0.42, 0.24, 0.1), f.at(s * 0.5, 0.24, 0.1)], 0.24, DARK, 10)
        pipe(m, f.at(s * 0.4, 0.24, 0.1), f.at(s * 0.34, 1.0, 0.0), paint, 0.035)
        pipe(m, f.at(s * 0.34, 0.03, 0.75), f.at(s * 0.34, 1.0, 0.0), paint, 0.035)
    way = (f.n * 0.62 + UP * 0.78).normalized()
    middle = f.at(0, 0.95, 0)
    side = f.u
    over = way.cross(side)
    points, faces, steps = [], [], 12
    for r, along in ((0.14, -0.42), (0.42, -0.22), (0.46, 0.12), (0.26, 0.5), (0.2, 0.44)):
        points += [middle + way * along + (side * math.cos(2 * math.pi * k / steps) + over * math.sin(2 * math.pi * k / steps)) * r for k in range(steps)]
    for i in range(4):
        faces += [(i * steps + k, i * steps + (k + 1) % steps, (i + 1) * steps + (k + 1) % steps, (i + 1) * steps + k) for k in range(steps)]
    m.mesh(points, faces, paint, True)
    m.face([points[k] for k in range(steps)][::-1], paint)
    m.face([points[4 * steps + k] for k in range(steps)], FRESH)
    m.bar(f, 0.36, 0.62, 0.55, 0.95, -0.2, 0.2, DARK, back=True)


def cabin(m, x, y, s, turn=0.0, long=4.6, z=GROUND, two=False):
    """The office of the site, with a door and a window toward the front."""
    deep, high = 2.3, 2.5
    wall = Finish("corrugated" if s.netted and s.roof.material == "corrugated" else "panel", 0xEDEDE6)
    for floor in range(2 if two else 1):
        g = Frame((x, y, z + floor * (high + 0.1)), turn)
        m.bar(g, -long / 2, long / 2, 0.12, high, -deep / 2, deep / 2, wall, back=True)
        for v in (0.0, high - 0.1):
            m.bar(g, -long / 2 - 0.04, long / 2 + 0.04, v, v + 0.14, -deep / 2 - 0.04, deep / 2 + 0.04, s.roof._replace(material="smooth"), back=True)
        for u in (-long / 2, long / 2):
            for n in (-deep / 2, deep / 2):
                h = Frame(g.at(u, 0, n), turn)
                m.bar(h, -0.06, 0.06, 0.1, high, -0.06, 0.06, s.roof._replace(material="smooth"), back=True)
        front = g.moved(n=deep / 2)
        m.window_flat(front, -long / 4 - 0.1, 1.0, Window(1.3, 0.95, cols=2, frame=WHITE, sill=None))
        m.bar(front, long / 4 - 0.4, long / 4 + 0.45, 0.14, 2.1, 0, 0.05, s.roof._replace(material="smooth"))
        m.bar(front, long / 4 + 0.28, long / 4 + 0.34, 1.0, 1.15, 0.05, 0.09, STEEL)
        m.bar(front, -long / 4 + 0.75, -long / 4 + 1.35, 2.0, 2.3, 0, 0.25, WHITE)
    top = z + high * (2 if two else 1) + (0.1 if two else 0)
    f = Frame((x, y, top), turn)
    if s.roof.material == "corrugated":
        # A low roof of blue sheets.
        a, b = long / 2 + 0.3, deep / 2 + 0.35
        for w in (1, -1):
            toward(m, [f.at(-a, 0.08, w * b), f.at(a, 0.08, w * b), f.at(a, 0.6, 0), f.at(-a, 0.6, 0)], s.roof, (0, 0, 1))
            toward(m, [f.at(-a, 0.03, w * b), f.at(a, 0.03, w * b), f.at(a, 0.55, 0), f.at(-a, 0.55, 0)], s.roof, (0, 0, -1))
        for w in (1, -1):
            toward(m, [f.at(w * long / 2, 0.0, -deep / 2), f.at(w * long / 2, 0.0, deep / 2), f.at(w * long / 2, 0.55, 0)], wall, f.u * w)
    else:
        m.bar(f, -long / 2 - 0.08, long / 2 + 0.08, 0.0, 0.1, -deep / 2 - 0.08, deep / 2 + 0.08, WHITE, back=True)
    if two:
        # Stairs up along the end.
        steps = 9
        for k in range(steps):
            m.bar(g, long / 2 + 0.1, long / 2 + 0.85, -0.1 - high + (k + 1) * (high + 0.1) / steps, -0.06 - high + (k + 1) * (high + 0.1) / steps, deep / 2 - 0.2 - k * 0.26 - 0.24, deep / 2 - 0.2 - k * 0.26, STEEL, back=True)
        for n in (0,):
            pipe(m, g.at(long / 2 + 0.85, -high + 1.0, deep / 2 - 0.2), g.at(long / 2 + 0.85, 1.05, deep / 2 - 0.2 - steps * 0.26), SAFETY, 0.03)


def privy(m, x, y, turn=0.0, paint=Finish("smooth", 0x4FA39A), z=GROUND):
    f = Frame((x, y, z), turn)
    m.bar(f, -0.5, 0.5, 0, 2.15, -0.5, 0.5, paint, back=True)
    m.bar(f, -0.54, 0.54, 2.15, 2.3, -0.54, 0.54, WHITE, back=True)
    m.bar(f, -0.38, 0.38, 0.12, 1.95, 0.5, 0.53, WHITE)
    m.bar(f, 0.22, 0.3, 0.95, 1.1, 0.53, 0.57, DARK)


def sheeted(m, x, y, w, d, h, finish=TARP, z=GROUND):
    """Something under a tarpaulin, with a rope round it."""
    outer, inner = rect(x, y, w + 0.25, d + 0.25), rect(x, y, w * 0.9, d * 0.86)
    low, mid, top = z, z + h * 0.72, z + h
    rings = [[Vector((*p, h_)) for p in ring] for ring, h_ in ((outer, low), (rect(x, y, w, d), mid), (inner, top))]
    for a, b in zip(rings, rings[1:]):
        for k in range(4):
            m.face([a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]], finish)
    m.face(rings[2], finish)
    m.tube([p + Vector((0, 0, 0.02)) for p in rings[1]] + [rings[1][0] + Vector((0, 0, 0.02))], 0.02, WHITE, 4)


# A house on its lot. The house stands behind its yard; the scaffold round it is a
# whole number of bays, and the sheets of the fence stand at the edge of the lot.
HX, HY, HW, HD = 1.05, 2.1, 9.8, 8.2
BX, BY = 10.5, 9.0
RIM = 7.72


def site(m, s, gate=(-6.6, -3.2)):
    ground(m, EARTH)
    patch(m, rounded(-4.6, -5.4, 5.6, 3.6, 1.6), ROUGH, GROUND + 0.03)
    patch(m, rounded(4.9, -6.0, 4.4, 2.4, 1.1), ROUGH, GROUND + 0.03)
    for x in (-5.6, -4.2):
        patch(m, rect(x, -5.0, 0.4, 5.6), Finish("gravel", 0x6E5A44), GROUND + 0.025)
    front = Frame((0, -RIM, GROUND), 0)
    for f in (Frame((-RIM, 0, GROUND), -90), Frame((RIM, 0, GROUND), 90), Frame((0, RIM, GROUND), 180)):
        hoarding(m, f, -RIM, RIM, s, 2.1)
    hoarding(m, front, -RIM, gate[0], s, 2.1)
    hoarding(m, front, gate[1], RIM, s, 2.1)
    # The gate stands open.
    for u, turn in ((gate[0], -68), (gate[1], 180 + 62)):
        g = Frame((u, -RIM, GROUND), -turn if u == gate[0] else -turn)
        leaf = Frame((u, -RIM, GROUND), 70 if u == gate[0] else 110)
        m.bar(leaf, 0.05, 1.65, 0.12, 2.0, -0.02, 0.02, s.fence, back=True)
        for v in (0.12, 1.94):
            m.bar(leaf, 0.05, 1.65, v, v + 0.08, -0.04, 0.04, s.trim, back=True)
        m.post(u, -RIM, GROUND, 2.5, 0.16, s.trim)
    # What goes up here, on a board by the street.
    b = Frame((3.2, -RIM - 0.02, GROUND), 0)
    m.bar(b, -1.5, 1.5, 0.95, 1.95, 0.04, 0.09, WHITE)
    m.bar(b, -1.42, -0.1, 1.02, 1.88, 0.09, 0.105, Finish("smooth", 0xA9CDE2))
    m.bar(b, -1.2, -0.55, 1.02, 1.5, 0.105, 0.115, Finish("smooth", 0xE9E2D2))
    m.bar(b, -0.6, -0.25, 1.02, 1.7, 0.105, 0.12, Finish("smooth", 0xC98F6E))
    writing(m, b, 0.68, 1.5, 1.3, 0.26, s.sign if s.sign != WRAP else DARK, 0.09)
    writing(m, b, 0.68, 1.12, 1.3, 0.2, DARK, 0.09)


def banner(m, f, u, v, w, s, n):
    """What every site tells its workers: safety first."""
    m.bar(f, u - w / 2, u + w / 2, v, v + 0.85, n, n + 0.05, s.sign, back=True)
    if s.ink == CROSS:
        cross(m, f, u - w / 2 + 0.5, v + 0.43, 0.6, n + 0.05)
        writing(m, f, u + 0.42, v + 0.2, w - 1.4, 0.45, s.ink, n + 0.05)
    else:
        writing(m, f, u, v + 0.17, w - 0.4, 0.52, s.ink, n + 0.05)


def sides():
    """The four sides of the scaffold round a house, front first, and their halves."""
    a, b = BX / 2 + EDGE, BY / 2 + EDGE
    return [(Frame((HX, HY - b, GROUND), 0), BX / 2), (Frame((HX + a, HY, GROUND), 90), BY / 2), (Frame((HX, HY + b, GROUND), 180), BX / 2), (Frame((HX - a, HY, GROUND), -90), BY / 2)]


def spans(half):
    out, u = [], -half
    while u < half - 0.01:
        step = 3.0 if half - u > 2.9 else 1.5
        out.append((u, u + step))
        u += step
    return out


def scaffold(m, s, high=(2, 2, 2, 2), nets=(2, 2, 2, 2), top=True):
    """Round a house. `high` tells how many storeys each side has, front first, and
    `nets` how many of them are behind a net."""
    a, b = BX / 2 + EDGE, BY / 2 + EDGE
    plain = s._replace(netted=False, net=None)
    for k, (f, half) in enumerate(sides()):
        for i, (u0, u1) in enumerate(spans(half)):
            for n in POSTS if high[k] else ():
                for u in posts(u0, u1):
                    m.bar(Frame(f.at(u, 0, n), f.degrees), -0.08, 0.08, 0, 0.03, -0.08, 0.08, s.pipe)
            for floor in range(high[k]):
                netted = s.netted and floor < nets[k]
                own = s if netted or not s.netted else plain
                bay_floor(m, f, u0, u1, floor * STOREY, own, floor if netted else 2 * (i % 2), netted)
            if high[k] and top:
                bay_top(m, f, u0, u1, high[k] * STOREY, s, True)
        x, y = (HX + a * (1 if k in (0, 1) else -1), HY + b * (1 if k in (1, 2) else -1))
        least = min(high[k], high[(k + 1) % 4])
        for floor in range(least):
            both = min(nets[k], nets[(k + 1) % 4])
            own = s if not s.netted or floor < both else plain
            corner(m, x, y, 90 * k, GROUND + floor * STOREY, own, "floor", floor)
        if least and top:
            corner(m, x, y, 90 * k, GROUND + least * STOREY, s, "top", bare=True)


def grid(nx=4, ny=3):
    """Where the columns of a house stand."""
    return [(HX + HW / 2 * (2 * i / (nx - 1) - 1) * 0.96, HY + HD / 2 * (2 * j / (ny - 1) - 1) * 0.955) for j in range(ny) for i in range(nx)]


def raft(m, finish=FRESH, high=0.25):
    m.box(HX, HY, 0, HW + 0.3, HD + 0.3, GROUND + high, finish)
    m.far.append(("wall", HX, HY, HW, HD, 0, GROUND + high))
    return GROUND + high


def shell(m, z, high, finish, thick=0.22, holes=True, door=True):
    """The walls of a storey, with openings and the dark behind them."""
    m.slab(rect(HX, HY, HW - 2 * thick, HD - 2 * thick), z, z + high, INSIDE, INSIDE)
    frames = [(Frame((HX, HY - HD / 2, z), 0), HW / 2), (Frame((HX + HW / 2, HY, z), 90), HD / 2), (Frame((HX, HY + HD / 2, z), 180), HW / 2), (Frame((HX - HW / 2, HY, z), -90), HD / 2)]
    for k, (f, half) in enumerate(frames):
        cut = [(-half * 0.74, -half * 0.3, 0.9, 2.35, 0), (half * 0.22, half * 0.72, 0.9, 2.35, 0)]
        if k == 0 and door:
            cut = [(-half * 0.8, -half * 0.36, 0.7, 2.35, 0), (-half * 0.14, half * 0.1, 0.02, 2.3, 0), (half * 0.36, half * 0.8, 0.7, 2.35, 0)]
        m.wall(f, -half, half, 0, high, finish, cut if holes else [])
        for a, c, low, top, _ in cut if holes else []:
            for p, q, way in (((a, low), (a, top), f.u), ((c, low), (c, top), -f.u), ((a, top), (c, top), -UP), ((a, low), (c, low), UP)):
                toward(m, [f.at(*p, 0), f.at(*q, 0), f.at(*q, -thick), f.at(*p, -thick)], small(finish), way)
            m.bar(f, a - 0.18, c + 0.18, top, top + 0.2, 0, 0.02, BARE)
    return frames


def props(m, z, high, gap=1.7, finish=SAFETY):
    """Steel props under a slab that is still wet, and the boards below it."""
    for x in np_range(HX - HW / 2 + 0.5, HX + HW / 2 - 0.5, gap):
        for y in np_range(HY - HD / 2 + 0.5, HY + HD / 2 - 0.5, gap):
            m.tube([(x, y, z), (x, y, z + high)], 0.035, finish, 5)
    m.box(HX, HY, z + high, HW + 0.35, HD + 0.35, 0.05, PLY)
    for y in np_range(HY - HD / 2, HY + HD / 2, gap):
        m.box(HX, y, z + high - 0.12, HW + 0.2, 0.1, 0.12, PINE)


def np_range(a, b, gap):
    count = max(1, math.ceil((b - a) / gap - 0.01))
    return [a + (b - a) * k / count for k in range(count + 1)]


def workers(m, *places):
    for x, y, z, turn in places:
        m.mark("person work", x, y, z, turn)


def lot_materials(m, kind):
    """What lies in the yard before the house, and beside it."""
    if kind == "china":
        bricks(m, 0.3, -6.3, RED_CLAY)
        bricks(m, 1.75, -6.2, RED_CLAY, rows=3)
        bricks(m, 0.4, -4.8, RED_CLAY, rows=2)
        heap(m, 5.7, -5.7, 1.5, SANDY)
        heap(m, 4.0, -4.7, 0.9, Finish("gravel", 0x9C978C))
        drum(m, 2.9, -5.5, turn=20)
    elif kind == "japan":
        planks(m, 1.6, -5.9, 3.6, rows=6)
        sheeted(m, 5.2, -5.6, 2.6, 1.3, 1.0)
        for x in (-1.2, -0.4, 6.9):
            cone(m, x, -6.9)
        for k in range(3):
            m.box(1.4 + k * 0.05, -4.3, GROUND + 0.1 * k, 1.8, 0.95, 0.08, PLY)
    elif kind == "korea":
        for k in range(5):
            m.box(1.2, -5.9, GROUND + 0.09 + 0.09 * k, 1.8, 1.2, 0.075, Finish("smooth", (0xD9A537, 0x3E6FA8)[k % 2]))
        bundle(m, 4.8, -6.4, 4.6)
        bundle(m, 4.9, -5.3, 4.4, STEEL, r=0.04)
        for x in (-1.1, -0.2):
            cone(m, x, -6.8)
        bricks(m, 6.6, -4.4, Finish("brick", 0x8E4A3A), rows=3)
    else:
        bricks(m, 0.6, -6.0, HOLLOW)
        bricks(m, 2.0, -6.1, HOLLOW, rows=3)
        heap(m, 5.9, -5.8, 1.3, SANDY)
        planks(m, 3.8, -4.7, 2.6, PLY, rows=5)
        # Shade for the noon break.
        for x in (-2.4, -0.6):
            for y in (-6.6, -5.0):
                m.post(x, y, GROUND, 2.3, 0.07, WHITE)
        for w in (1, -1):
            toward(m, [(-2.6, -5.8 - w * 0.95, 2.3), (-0.4, -5.8 - w * 0.95, 2.3), (-1.5, -5.8, 3.05)], INK, (0, -w, 1))
            toward(m, [(-1.5 + w * 1.1, -6.75, 2.3), (-1.5 + w * 1.1, -4.85, 2.3), (-1.5, -5.8, 3.05)], CROSS, (w, 0, 1))
            toward(m, [(-2.6, -5.8 - w * 0.95, 2.28), (-0.4, -5.8 - w * 0.95, 2.28), (-1.5, -5.8, 3.03)], INK, (0, w, -1))
            toward(m, [(-1.5 + w * 1.1, -6.75, 2.28), (-1.5 + w * 1.1, -4.85, 2.28), (-1.5, -5.8, 3.03)], CROSS, (-w, 0, -1))


def left_strip(m, s, kind):
    """A cabin and a toilet in the strip beside the house."""
    if kind == "china":
        cabin(m, -6.35, 3.6, s, 90, 5.2)
        privy(m, -6.9, -0.4, 90)
    elif kind == "japan":
        cabin(m, -6.4, 4.2, s, 90, 3.8)
        privy(m, -6.95, 1.2, 90, Finish("smooth", 0xD9DEDF))
        for k in range(4):
            m.box(-6.7, -1.2, GROUND + 0.16 * k, 1.1, 1.8, 0.13, Finish("smooth", 0xD5D9DA) if k % 2 else ZINC._replace(material="smooth"))
    elif kind == "korea":
        cabin(m, -6.35, 3.8, s, 90, 5.0)
        privy(m, -6.9, 0.2, 90, Finish("smooth", 0x3C6FA5))
    else:
        cabin(m, -6.35, 3.8, s, 90, 5.0)
        privy(m, -6.9, 0.2, 90, Finish("smooth", 0x3E8E5A))


def dig(m, s, kind):
    """The first stage: the ground is open and the feet of the house are made."""
    site(m, s)
    left_strip(m, s, kind)
    lot_materials(m, kind)
    if kind == "japan":
        # A raft with low walls for the timber sills, and bolts in them.
        z = raft(m, BARE, 0.14)
        xs, ys = np_range(HX - HW / 2 + 0.1, HX + HW / 2 - 0.1, 3.3), np_range(HY - HD / 2 + 0.1, HY + HD / 2 - 0.1, 2.8)
        for x in xs:
            m.box(x, HY, z, 0.17, HD, 0.42, FRESH)
        for y in ys:
            for a, b in zip(xs, xs[1:]):
                m.box((a + b) / 2, y, z, b - a - 0.18, 0.17, 0.42, FRESH)
        for x in xs:
            for y in np_range(HY - HD / 2 + 0.5, HY + HD / 2 - 0.5, 1.8):
                m.tube([(x, y, z + 0.4), (x, y, z + 0.62)], 0.018, STEEL, 4)
        for k in range(3):
            m.tube([(HX - 3 + k * 0.35, HY - 1.2, z + 0.1), (HX - 3 + k * 0.35, HY + 1.5, z + 0.1)], 0.055, Finish("smooth", 0x8C9AA0), 6)
        workers(m, (HX + 2.2, HY - 1.2, z, 40), (-2.4, -3.0, GROUND, 160), (HX - 2.0, HY + 2.6, z, 250))
        return
    # A pit with steps of earth, its floor lower than the ground cannot be, so the
    # spoil lies about it.
    patch(m, rounded(HX, HY, HW + 1.6, HD + 1.4, 0.8), Finish("gravel", 0x6B5540), GROUND + 0.035)
    for x, y, r in ((HX - 5.0, HY - 4.4, 0.9), (HX + 5.4, HY - 4.2, 1.0), (HX + 5.6, HY + 3.5, 0.9), (HX - 1.5, HY + 4.6, 0.8)):
        heap(m, x, y, r, Finish("gravel", 0x7E6348), 0.45)
    top = GROUND + 0.5
    xs = sorted({round(p[0], 3) for p in grid()})
    ys = sorted({round(p[1], 3) for p in grid()})
    foot = {"china": RUBBLE, "korea": BARE, "singapore": BARE}[kind]
    if kind == "korea":
        # A mat of steel between yellow forms.
        z = raft(m, FRESH, 0.16)
        for f, half in ((Frame((HX, HY - HD / 2 - 0.2, GROUND), 0), HW / 2 + 0.2), (Frame((HX + HW / 2 + 0.2, HY, GROUND), 90), HD / 2 + 0.2), (Frame((HX, HY + HD / 2 + 0.2, GROUND), 180), HW / 2 + 0.2), (Frame((HX - HW / 2 - 0.2, HY, GROUND), -90), HD / 2 + 0.2)):
            count = round(2 * half / 1.2)
            for k in range(count):
                a, b = -half + 2 * half * k / count, -half + 2 * half * (k + 1) / count
                m.bar(f, a + 0.01, b - 0.01, 0, 0.6, 0, 0.06, Finish("smooth", 0xD9A537 if k % 3 else 0x3E6FA8), back=True)
        for x in np_range(HX - HW / 2 + 0.15, HX + HW / 2 - 0.15, 0.62):
            m.tube([(x, HY - HD / 2 + 0.1, z + 0.12), (x, HY + HD / 2 - 0.1, z + 0.12)], 0.016, RUST, 3)
        for y in np_range(HY - HD / 2 + 0.15, HY + HD / 2 - 0.15, 0.62):
            m.tube([(HX - HW / 2 + 0.1, y, z + 0.15), (HX + HW / 2 - 0.1, y, z + 0.15)], 0.016, RUST, 3)
    else:
        for x in xs:
            m.box(x, HY, 0, 0.62, HD + 0.3, top - 0.16, foot)
        for y in ys:
            for a, b in zip(xs, xs[1:]):
                m.box((a + b) / 2, y, 0, b - a - 0.64, 0.62, top - 0.16, foot)
        for x in xs:
            m.box(x, HY, top - 0.16, 0.36, HD + 0.1, 0.18, FRESH)
        for y in ys:
            for a, b in zip(xs, xs[1:]):
                m.box((a + b) / 2, y, top - 0.16, b - a - 0.37, 0.36, 0.18, FRESH)
        z = top
    for x, y in grid():
        rebar(m, x, y, z, 1.25 if kind != "singapore" else 0.9)
    m.far.append(("wall", HX, HY, HW, HD, 0, 0.6))
    if kind == "singapore":
        for x in xs[1:3]:
            m.box(x, ys[1], z, 0.42, 0.42, 1.5, PLY)
    workers(m, (HX + 1.6, HY - 2.0, GROUND + 0.05, 60), (-2.6, -2.9, GROUND, 150), (HX - 2.2, HY + 1.7, GROUND + 0.05, 230))


def frame(m, s, kind):
    """The second stage: one floor stands and the next one rises."""
    site(m, s)
    left_strip(m, s, kind)
    lot_materials(m, kind)
    z = raft(m)
    if kind == "japan":
        timber(m, z, True)
        scaffold(m, s, (0, 2, 2, 2), (0, 2, 2, 1), False)
        workers(m, (HX - 1.5, HY - 2.4, z + 3.02, 20), (HX + 2.4, HY + 1.0, z + 3.02, 200), (-2.7, -4.6, GROUND, 90))
        return
    walls = {"china": RED_CLAY, "korea": BARE, "singapore": HOLLOW}[kind]
    shell(m, z, 2.8, walls)
    if kind != "korea":
        # Columns and a ring of concrete hold the brick.
        for x, y in grid():
            edge = abs(abs(x - HX) - HW / 2 * 0.96) < 0.01 or abs(abs(y - HY) - HD / 2 * 0.955) < 0.01
            if edge:
                m.box(x + (0.19 if x > HX else -0.19) * (abs(x - HX) > HW * 0.4), y + (0.175 if y > HY else -0.175) * (abs(y - HY) > HD * 0.4), z, 0.36, 0.36, 2.8, BARE)
    m.box(HX, HY, z + 2.8, HW + 0.5, HD + 0.5, 0.22, FRESH)
    up = z + 3.02
    for k in range(5):
        m.bar(Frame((HX, HY - HD / 2 - 0.25, z), 0), -4.6 + 1.9 * k, -4.45 + 1.9 * k, 2.68, 2.8, -0.5, 0.35, PINE, back=True)
    if kind == "korea":
        # The forms of the next walls still stand.
        for f, half in ((Frame((HX, HY - HD / 2, up), 0), HW / 2), (Frame((HX + HW / 2, HY, up), 90), HD / 2), (Frame((HX, HY + HD / 2, up), 180), HW / 2), (Frame((HX - HW / 2, HY, up), -90), HD / 2)):
            count = round(2 * half / 0.62)
            for k in range(count):
                a, b = -half + 2 * half * k / count, -half + 2 * half * (k + 1) / count
                if f.degrees == 0 and 5 <= k <= 9:
                    continue
                tone = Finish("smooth", 0xD9A537 if (k * 7 + int(f.degrees)) % 5 else 0x3E6FA8)
                m.bar(f, a + 0.012, b - 0.012, 0, 1.25, -0.06, 0, tone, back=True)
                m.bar(f, a + 0.012, b - 0.012, 1.27, 2.5, -0.06, 0, PLY if k % 2 else tone, back=True)
            for v in (0.5, 1.5, 2.2):
                gaps = [(-half, half)] if f.degrees else [(-half, -half + 2 * half * 5 / count), (-half + 2 * half * 10 / count, half)]
                for a, b in gaps:
                    pipe(m, f.at(a, v, 0.04), f.at(b, v, 0.04), ZINC, 0.03)
        for x, y in grid():
            rebar(m, x, y, up, 2.9, 0.26)
        nets = (0, 2, 2, 2)
    else:
        for x, y in grid():
            if kind == "china" or y > HY - 1:
                m.box(x, y, up, 0.34, 0.34, 1.9 if y > HY else 1.1, PLY if x < HX else BARE)
            rebar(m, x, y, up, 2.7, 0.24)
        # The walls behind are begun.
        for f, half, high in ((Frame((HX, HY + HD / 2, up), 180), HW / 2, 1.3), (Frame((HX + HW / 2, HY, up), 90), HD / 2, 0.9)):
            for a, b in ((-half * 0.93, -half * 0.28), (-half * 0.22, half * 0.3), (half * 0.38, half * 0.93)):
                h = high * (0.75 + 0.5 * m.random.random())
                m.bar(f, a, b, 0, h, -0.24, 0, walls, back=True)
        bricks(m, HX - 1.4, HY - 1.6, walls, up, 3)
        planks(m, HX + 2.2, HY - 1.2, 2.4, PLY, up, 3)
        nets = (0, 1, 2, 2)
    m.far.append(("wall", HX, HY, HW, HD, 0, up))
    scaffold(m, s, (0, 2, 2, 2), nets, False)
    workers(m, (HX - 2.2, HY - 3.2, up, 10), (HX + 1.3, HY + 0.4, up, 130), (-2.7, -4.6, GROUND, 90))


def timber(m, z, bare):
    """A frame of posts and beams, two floors and the rafters of the roof."""
    xs, ys = np_range(HX - HW / 2 + 0.1, HX + HW / 2 - 0.1, 1.65), np_range(HY - HD / 2 + 0.1, HY + HD / 2 - 0.1, 1.7)
    for floor in range(2):
        low = z + 3.02 * floor
        for i, x in enumerate(xs):
            for j, y in enumerate(ys):
                if i in (0, len(xs) - 1) or j in (0, len(ys) - 1) or (i % 3 == 0 and j % 2 == 0):
                    m.box(x, y, low + 0.12, 0.13, 0.13, 2.6, PINE)
        for y in (ys[0], ys[-1], ys[len(ys) // 2]):
            m.box(HX, y, low, HW - 0.05, 0.13, 0.12, PINE)
            m.box(HX, y, low + 2.72, HW + 0.05, 0.14, 0.26, PINE)
        for x in (xs[0], xs[-1], xs[3]):
            m.box(x, HY, low + 2.74, 0.14, HD - 0.4, 0.22, PINE)
        # Braces at the corners.
        for x, y, dx, dy in ((xs[0], ys[0], 1.55, 0), (xs[-1], ys[0], -1.55, 0), (xs[0], ys[-1], 0, -1.6), (xs[-1], ys[-1], 0, -1.6), (xs[-1], ys[0], 0, 1.6)):
            beam(m, (x + dx * 0.05, y + dy * 0.05, low + 0.15), (x + dx, y + dy, low + 2.7), 0.05, 0.12, PINE)
        if not floor:
            m.box(HX, HY, low + 2.98, HW - 0.1, HD - 0.1, 0.04, PLY)
    top = z + 6.02
    rise = 1.9
    middle = HY
    m.box(HX, middle, top + rise - 0.16, HW + 0.9, 0.14, 0.24, PINE)
    for x in np_range(HX - HW / 2 - 0.35, HX + HW / 2 + 0.35, 0.82):
        for w in (-1, 1):
            beam(m, (x, middle + w * (HD / 2 + 0.6), top - rise * 0.6 / (HD / 2)), (x, middle, top + rise + 0.08), 0.07, 0.12, PINE)
    for x in (xs[0], xs[3], xs[-1]):
        m.box(x, middle, top, 0.12, 0.12, rise - 0.15, PINE)
    # Boards begin to cover the back.
    half = HD / 2 + 0.6
    for w, share in ((1, 0.75), (-1, 0.3)):
        at = lambda t, lift: (middle + w * half * (1 - t), top + 0.16 + lift + (rise + 0.08 + rise * 0.6 / (HD / 2)) * t - rise * 0.6 / (HD / 2))
        (y0, z0), (y1, z1) = at(0, 0), at(share, 0)
        x0, x1 = HX - HW / 2 - 0.4, HX + HW / 2 + 0.4 - (0 if w > 0 else 4)
        toward(m, [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)], PLY, (0, w, 2))
        toward(m, [(x0, y0, z0 - 0.03), (x1, y0, z0 - 0.03), (x1, y1, z1 - 0.03), (x0, y1, z1 - 0.03)], PLY, (0, -w, -2))
    m.far.append(("wall", HX, HY, HW, HD, 0, top))
    m.far.append(("roof", HX, HY, HW, HD, top, top + 1.0))


def wrap(m, s, kind):
    """The third stage: the roof goes on, behind the nets."""
    site(m, s)
    left_strip(m, s, kind)
    lot_materials(m, kind)
    z = raft(m)
    lower, upper = {
        "china": (RED_CLAY, RED_CLAY),
        "japan": (Finish("smooth", 0xEDEFEF), Finish("smooth", 0xEDEFEF)),
        "korea": (Finish("brick", 0x8E4A3A), Finish("smooth", 0xE79AA4)),
        "singapore": (Finish("plaster", 0xE9E3D4), HOLLOW),
    }[kind]
    shell(m, z, 2.8, lower)
    m.box(HX, HY, z + 2.8, HW + (0.06 if kind == "japan" else 0.3), HD + (0.06 if kind == "japan" else 0.3), 0.22, WHITE if kind == "japan" else BARE)
    up = z + 3.02
    frames = shell(m, up, 2.8, upper, door=False)
    if kind == "japan":
        # Strips of the wrap lap over each other, with writing on them.
        for low in (z, up):
            for f, half in ((Frame((g.origin.x, g.origin.y, low), g.degrees), h) for g, h in frames):
                for v in (0.62, 2.5):
                    m.bar(f, -half, half, v, v + 0.05, 0, 0.008, Finish("smooth", 0xB9C6CE), ends=False)
    if kind == "korea":
        for f, half in frames:
            for k in range(9):
                u = -half + 0.5 + (2 * half - 1.0) * k / 8
                m.bar(f, u - 0.02, u + 0.02, 0.02, 0.86, 0, 0.01, WHITE)
    top = up + 2.8
    if kind == "korea":
        # A flat roof with a parapet, painted against the rain.
        m.box(HX, HY, top, HW + 0.4, HD + 0.4, 0.25, BARE)
        for f, half in frames:
            g = Frame((f.origin.x, f.origin.y, top + 0.25), f.degrees)
            m.bar(g, -half - (0.02 if f.degrees in (0, 180) else -0.22), half + (0.02 if f.degrees in (0, 180) else -0.22), 0, 0.85, -0.2, 0.02, BARE, back=True)
        m.box(HX - 1.2, HY, top + 0.25, HW - 3.2, HD - 0.6, 0.03, Finish("felt", 0x4E8B63))
        m.box(HX + 2.9, HY + 2.0, top + 0.25, 2.6, 2.4, 2.1, BARE)
        m.box(HX + 2.9, HY + 2.0, top + 2.35, 2.9, 2.7, 0.15, FRESH)
        planks(m, HX + 3.2, HY - 2.0, 2.2, PLY, top + 0.28, 3)
        spot = (HX - 1.5, HY - 1.0, top + 0.28, 20)
        high = top + 1.1
    else:
        m.box(HX, HY, top, HW + 0.3, HD + 0.3, 0.2, WHITE if kind == "japan" else BARE)
        cover = {"china": Finish("tiles", 0x6A6F70), "japan": Finish("slate", 0x49525A), "singapore": Finish("tiles", 0xB95F3A)}[kind]
        rise, over = 2.3, 0.55
        half, slope = HD / 2 + over, 2.3 / (HD / 2)
        eave = top + 0.2 - slope * over + 0.12
        ridge = top + 0.2 + rise + 0.12
        x0, x1 = HX - HW / 2 - over, HX + HW / 2 + over
        for w in (1, -1):
            at = lambda t, lift=0.0: (HY + w * half * (1 - t), eave + (ridge - eave) * t + lift)
            # In front the tiles have come this far; beside them lie the battens.
            split = x1 if w > 0 else HX + 0.9
            for a, b, share, finish, lift in ((x0, split, 1.0, cover, 0.05), (split, x1, 1.0, Finish("smooth", 0x8C949A) if kind != "japan" else Finish("felt", 0x4A4F54), 0.0)):
                if b - a < 0.1:
                    continue
                (y0, z0), (y1, z1) = at(0, lift), at(share, lift)
                toward(m, [(a, y0, z0), (b, y0, z0), (b, y1, z1), (a, y1, z1)], finish, (0, w, 2))
                toward(m, [(a, y0, z0 - 0.1), (b, y0, z0 - 0.1), (b, y0, z0), (a, y0, z0)], small(finish), (0, w, 0))
                if lift:
                    toward(m, [(b, y0, z0 - 0.06), (b, y1, z1 - 0.06), (b, y1, z1), (b, y0, z0)], small(finish), (1, 0, 0))
            if w < 0:
                for k in range(1, 12):
                    y, h = at(k / 12, 0.0)
                    m.box((split + x1) / 2, y, h, x1 - split - 0.02, 0.05, 0.05, PINE)
                for k in range(3):
                    y, h = at(0.22 + 0.24 * k, 0.05)
                    m.box(split + 1.0 + 1.1 * k, y, h - 0.02, 0.7, 0.34, 0.3, cover)
            (y0, z0), (y1, z1) = at(0, -0.1), at(1, -0.1)
            toward(m, [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)], PINE, (0, -w, -2))
        for x, way in ((HX - HW / 2, -1), (HX + HW / 2, 1)):
            toward(m, [(x, HY - HD / 2, top + 0.2), (x, HY + HD / 2, top + 0.2), (x, HY, ridge - 0.14)], upper, (way, 0, 0))
        m.tube([(x0, HY, ridge + 0.08), (HX + (0.9 if kind != "japan" else 4.0), HY, ridge + 0.08)], 0.13, cover, 6)
        spot = None
        high = ridge
        m.far.append(("roof", HX, HY, HW + 0.6, HD * 0.55, top, ridge))
    nets = {"china": (2, 2, 2, 2), "japan": (1, 2, 2, 2), "korea": (1, 2, 2, 2), "singapore": (0, 0, 0, 0)}[kind]
    scaffold(m, s, nets=nets)
    f, half = sides()[0]
    banner(m, f, -0.4, STOREY + 0.55 if kind != "japan" else STOREY - 1.0, 5.4, s, NET + 0.06)
    m.far.append(("wall", HX, HY, BX + 1.7, BY + 1.7, 0, 2 * STOREY + 1.1))
    places = [(-2.7, -4.6, GROUND, 90), (-4.4, -2.6, GROUND, 200)]
    if spot:
        places.append(spot)
    workers(m, *places)


def houses(kind):
    out = []
    for stage in (dig, frame, wrap):

        def design(m, stage=stage):
            stage(m, STYLES[kind], kind)

        design.__name__ = f"{kind}_works_{stage.__name__}"
        out.append(design)
    return out


# Larger sites: what the yard behind the building holds, the board on the net, and
# what stands on the floor that is being built.


def yards(kind):
    def design(m):
        s = STYLES[kind]
        ground(m, EARTH)
        patch(m, rounded(-1.0, -2.6, 11.0, 7.4, 1.8), Finish("yard", 0xB3AEA2), GROUND + 0.03)
        for f in (Frame((-RIM, 0, GROUND), -90), Frame((RIM, 0, GROUND), 90), Frame((0, RIM, GROUND), 180)):
            hoarding(m, f, -RIM, RIM, s, 2.4)
        cabin(m, -3.4, 5.6, s, 0, 6.6, two=True)
        privy(m, 3.0, 6.3)
        privy(m, 4.2, 6.3)
        bundle(m, -3.2, -5.6, 7.0)
        bundle(m, -3.2, -4.4, 7.0, STEEL, r=0.045)
        planks(m, 3.6, -5.8, 3.6, PLY, rows=8, wide=1.6)
        if kind == "china":
            for x, y, r in ((5.6, 0.0, 1.9), (5.8, -2.6, 1.4)):
                heap(m, x, y, r, SANDY if y else Finish("gravel", 0x9C978C))
            for x in (-6.4, -5.1):
                bricks(m, x, 0.4, RED_CLAY, turn=90)
                bricks(m, x, -1.0, RED_CLAY, rows=3, turn=90)
            f = Frame((0, 7.6, GROUND), 0)
            banner(m, Frame((-3.4, 4.38, GROUND), 0), 0, 2.48, 6.0, s, 0.05)
            drum(m, 1.6, 0.6, turn=30)
        elif kind == "japan":
            # Beams for the next floors, numbered and in order.
            for k in range(5):
                x = 3.2 + 0.75 * k
                for v, w in ((0.12, 0.3), (0.44, 0.3)):
                    m.box(x, 0.4, GROUND + v, w, 5.6, 0.035, RUST)
                m.box(x, 0.4, GROUND + 0.15, 0.03, 5.6, 0.3, RUST)
            for y in (-1.6, 2.4):
                m.box(4.7, y, GROUND, 4.0, 0.14, 0.12, PINE)
            for x in (-6.8, -6.0, -5.2):
                cone(m, x, -1.0)
            sheeted(m, -5.6, 1.0, 2.6, 1.5, 1.2)
            banner(m, Frame((-3.4, 4.38, GROUND), 0), 0, 2.48, 4.6, s, 0.05)
        elif kind == "korea":
            for k in range(7):
                for x in (3.6, 5.8):
                    m.box(x, 0.2, GROUND + 0.1 + 0.1 * k, 1.9, 2.6, 0.085, Finish("smooth", 0xD9A537 if (k + (x > 4)) % 3 else 0x3E6FA8))
            for x in (-6.4, -5.2):
                bricks(m, x, 0.2, Finish("smooth", 0xE79AA4), rows=5)
            banner(m, Frame((-3.4, 4.38, GROUND), 0), 0, 2.48, 4.6, s, 0.05)
            cone(m, 0.4, -1.0)
            cone(m, 1.2, -1.0)
        else:
            # Two rooms wait to be lifted.
            for x, y in ((4.7, 0.6),):
                room_box(m, x, y, GROUND + 0.2, 5.6, 2.9, 3.0)
            for x in (2.4, 7.0):
                m.box(x, 0.6, GROUND, 0.3, 2.9, 0.2, WALNUT)
            bricks(m, -6.2, 0.4, HOLLOW, turn=90)
            banner(m, Frame((-3.4, 4.38, GROUND), 0), 0, 2.48, 6.0, s, 0.05)
        m.far.append(("wall", -3.4, 5.6, 6.6, 2.3, 0, 5.1))
        workers(m, (0.2, -2.4, GROUND, 200), (-0.8, -2.6, GROUND, 120), (1.4, 3.0, GROUND, 20))

    design.__name__ = f"{kind}_works_yard"
    return design


def room_box(m, x, y, z, w, d, h):
    """A whole room in its wrap."""
    m.box(x, y, z, w, d, h, WRAP._replace(material="panel"))
    for k, (f, half) in enumerate(((Frame((x, y - d / 2, z), 0), w / 2), (Frame((x + w / 2, y, z), 90), d / 2), (Frame((x, y + d / 2, z), 180), w / 2), (Frame((x - w / 2, y, z), -90), d / 2))):
        for v in (0.0, h - 0.14):
            m.bar(f, -half, half, v, v + 0.14, 0, 0.03, Finish("smooth", 0x9FB2BC))
        for v in (0.6, h - 0.55):
            m.bar(f, -half, half, v, v + 0.05, 0, 0.01, FILM, ends=False)
        if k == 0:
            m.bar(f, -half * 0.55, half * 0.15, 0.95, 2.35, 0, 0.04, DARK)
            m.bar(f, -half * 0.53, half * 0.13, 1.0, 2.3, 0.04, 0.05, FILM)


def signs(kind):
    @sized(6.0, 0.4)
    def design(m):
        s = STYLES[kind]
        f = Frame((0, 0.14, 0), 0)
        high = 1.5
        m.bar(f, -3.0, 3.0, 0, high, 0, 0.08, s.sign, back=True)
        for v in (0, high - 0.07):
            m.bar(f, -3.0, 3.0, v, v + 0.07, 0.08, 0.12, s.trim if s.sign == WRAP else s.ink)
        if s.ink == CROSS:
            cross(m, f, -2.2, high / 2, 1.05, 0.08)
            writing(m, f, 0.75, 0.33, 4.0, 0.84, s.ink, 0.08)
        else:
            writing(m, f, 0, 0.3, 5.6, 0.9, s.ink, 0.08)
        m.box(0, 0.19, 0.3, 5.0, 0.02, 0.08, STEEL)
        m.box(0, -0.19, high - 0.3, 0.3, 0.02, 0.05, STEEL)
        for u in (-2.6, 0, 2.6):
            m.box(u, -0.09, high, 0.08, 0.2, 0.08, STEEL)
        m.far.append(("wall", 0, 0, 6.0, 0.2, 0, high))

    design.__name__ = f"{kind}_works_sign"
    return design


@sized(0.8, 0.8)
def works_column(m):
    """A column between boards, and the steel above it that the next one grows from."""
    m.box(0, 0, 0, 0.5, 0.5, 2.7, PLY)
    for z in (0.35, 0.95, 1.55, 2.15):
        m.box(0, 0, z, 0.66, 0.66, 0.08, SAFETY)
    for x, y in ((-0.4, -0.4), (0.4, 0.4)):
        m.box(x * 0.98, y * 0.98, 1.0, 0.016, 0.016, 0.02, STEEL)
    rebar(m, 0, 0, 2.7, 1.1, 0.36)
    m.far.append(("wall", 0, 0, 0.5, 0.5, 0, 2.7))


@sized(0.8, 0.8)
def works_girder(m):
    """A steel column of two lengths, with the brackets that beams are bolted to."""
    for x in (-0.19, 0.19):
        m.box(x, 0, 0, 0.04, 0.42, 3.9, RUST)
    for y in (-0.19, 0.19):
        m.box(0, y, 0, 0.34, 0.04, 3.9, RUST)
    m.box(0, 0, 0, 0.8, 0.8, 0.05, STEEL)
    for turn in range(4):
        f = Frame((0, 0, 0), 90 * turn)
        m.bar(f, -0.11, 0.11, 2.86, 2.9, 0.21, 0.4, RUST, back=True)
        m.bar(f, -0.11, 0.11, 3.24, 3.28, 0.21, 0.4, RUST, back=True)
        m.bar(f, -0.02, 0.02, 2.9, 3.24, 0.21, 0.4, RUST, back=True)
        m.bar(f, -0.16, 0.16, 0.95, 1.4, 0.21, 0.24, Finish("smooth", 0xC9CDD0))
    m.box(0, 0, 3.9, 0.3, 0.3, 0.03, STEEL)
    m.far.append(("wall", 0, 0, 0.42, 0.42, 0, 3.9))


def worklight(m, x, y, z, way, high=2.3):
    """Two lamps on a tripod, which light the floor in front of them."""
    way = Vector((*way, 0)).normalized()
    side = way.cross(UP)
    foot = Vector((x, y, z))
    collar = foot + UP * 1.15
    for k in range(3):
        a = math.radians(90 + 120 * k)
        out = way * math.sin(a) + side * math.cos(a)
        pipe(m, collar + out * 0.05, foot + out * 0.62 + UP * 0.03, SAFETY, 0.028)
        pipe(m, foot + UP * 0.5, foot + out * 0.345 + UP * 0.53, STEEL, 0.014)
        m.cylinder(*(foot + out * 0.62).xy, z, z + 0.05, 0.05, DARK, 8)
    pipe(m, foot + UP * 0.42, foot + UP * high, STEEL, 0.026)
    m.cylinder(x, y, z + 1.06, z + 1.22, 0.065, DARK, 10)
    top = foot + UP * high
    beam(m, top - side * 0.56, top + side * 0.56, 0.05, 0.05, SAFETY)
    down = (way - UP * 0.5).normalized()
    for s in (-1, 1):
        # A lamp hangs in a bracket, with ribs at its back that keep it cool.
        c = top + side * (0.32 * s) + UP * 0.2
        for e in (-1, 1):
            beam(m, c + side * (0.235 * e) - UP * 0.2, c + side * (0.235 * e) + UP * 0.03, 0.02, 0.05, SAFETY)
        beam(m, c - down * 0.04, c + down * 0.05, 0.42, 0.3, SAFETY)
        beam(m, c + down * 0.05, c + down * 0.062, 0.37, 0.25, DARK)
        beam(m, c + down * 0.062, c + down * 0.07, 0.33, 0.21, LAMP)
        for k in range(5):
            r = c + side * (0.075 * (k - 2))
            beam(m, r - down * 0.1, r - down * 0.04, 0.025, 0.24, DARK)


def panels(m, x, y, z, w, d, rows=5):
    """Forms for concrete in a stack: boards in yellow frames, the top one with its ribs up."""
    for u in (-w * 0.32, w * 0.32):
        m.box(x + u, y, z, 0.1, d + 0.06, 0.1, WALNUT)
    for k in range(rows):
        t = 0.03 * (m.random.random() - 0.5)
        low = z + 0.1 + 0.115 * k
        m.box(x + t, y, low, w - 0.06, d - 0.06, 0.05, PLY)
        for e in (-1, 1):
            m.box(x + t + e * (w / 2 - 0.03), y, low, 0.06, d, 0.1, SAFETY)
            m.box(x + t, y + e * (d / 2 - 0.03), low, w - 0.12, 0.06, 0.1, SAFETY)
        if k == rows - 1:
            for i in range(1, 4):
                m.box(x + t - w / 2 + w * i / 4, y, low + 0.05, 0.045, d - 0.12, 0.045, SAFETY)


def chest(m, x, y, z, w=1.15, d=0.62, h=0.62):
    """Where the tools are locked away."""
    blue, pale = Finish("smooth", 0x2F6DB5), Finish("smooth", 0x4A8AD0)
    for u in (-w * 0.36, w * 0.36):
        m.box(x + u, y, z, 0.12, d - 0.06, 0.08, DARK)
    m.box(x, y, z + 0.08, w, d, h - 0.08, blue)
    m.box(x, y, z + h, w + 0.05, d + 0.05, 0.07, pale)
    m.box(x, y, z + h + 0.07, w - 0.12, d - 0.12, 0.025, pale)
    for e in (-1, 1):
        for u in (-w / 2, w / 2):
            m.box(x + u * 0.985, y + e * d / 2 * 0.985, z + 0.08, 0.06, 0.06, h - 0.08, pale)
        m.box(x + e * (w / 2 + 0.02), y, z + h * 0.62, 0.04, 0.22, 0.04, DARK)
    f = Frame((x, y - d / 2, z), 0)
    for u in (-0.3, 0.3):
        m.bar(f, u - 0.05, u + 0.05, h - 0.12, h + 0.05, 0.0, 0.045, STEEL)
    m.bar(f, -0.17, 0.17, 0.24, 0.4, 0.0, 0.012, SAFETY)


def rods(m, x, y, z, long):
    """Rods of steel in a round bundle, tied with wire."""
    r = 0.026
    at = [(ring * r, 2 * math.pi * k / n) for ring, n in ((2.05, 6), (3.9, 12)) for k in range(n)]
    c = z + 4.9 * r
    for out, turn in at:
        a, b = out * math.cos(turn), out * math.sin(turn)
        slip = 0.07 * (m.random.random() - 0.5)
        m.tube([(x - long / 2 + 0.04 + slip, y + a, c + b), (x + long / 2 - 0.04 + slip, y + a, c + b)], r, RUST, 5)
    for u in (-0.36, 0.0, 0.36):
        m.tube([(x + u * long - 0.025, y, c), (x + u * long + 0.025, y, c)], 5.1 * r, STEEL, 10)


@sized(6.0, 3.7)
def works_deck(m):
    """A part of the floor that waits for concrete, with its steel laid out, and what
    the workers need beside it."""
    # Boards in a yellow rim. No two are of quite the same wood.
    for k, colour in enumerate((0xD8B27A, 0xCBA266, 0xE0BF8C, 0xD2A96F, 0xDDB883)):
        m.box(-2.36 + 1.18 * k, -0.95, 0, 1.165, 1.72, 0.05, Finish("wood", colour))
    for y in (-1.82, -0.08):
        m.box(0, y, 0, 6.0, 0.06, 0.2, SAFETY)
    for x in (-2.97, 2.97):
        m.box(x, -0.95, 0, 0.06, 1.68, 0.2, SAFETY)
    for k in range(6):
        y = -1.65 + 0.28 * k
        m.tube([(-2.9, y, 0.12), (2.9, y, 0.12)], 0.018, RUST, 4)
    for k in range(20):
        x = -2.75 + 0.29 * k
        m.tube([(x, -1.77, 0.155), (x, -0.13, 0.155)], 0.018, RUST, 4)
    panels(m, -2.15, 0.93, 0, 1.6, 1.4)
    for x in (-0.75, 1.15):
        m.box(x, 0.53, 0, 0.1, 0.85, 0.09, WALNUT)
    rods(m, 0.2, 0.35, 0.09, 2.7)
    rods(m, 0.28, 0.71, 0.09, 2.6)
    chest(m, 0.1, 1.515, 0)
    worklight(m, 2.25, 1.0, 0, (-0.35, -1.0))
    # The shapes for afar lie within these, so that a viewer does not show them.
    m.far.append(("wall", -2.15, 0.93, 1.4, 1.2, 0, 0.6))
    m.far.append(("wall", 0.1, 1.515, 1.0, 0.5, 0, 0.6))


COUNTRIES = ("china", "japan", "korea", "singapore")
DESIGNS = [d for c in COUNTRIES for d in (*houses(c), yards(c), signs(c))] + [works_column, works_girder, works_deck]
STACKS = [d for c in COUNTRIES for d in (bays(c, 3.0), bays(c, 1.5), bends(c), masts(c))] + [korea_shell, singapore_shell]
