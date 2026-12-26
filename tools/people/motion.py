"""How our people move, from recordings of the CMU Graphics Lab.

`clips` fits the recordings to a body: every bone points where the recorded one
points, both sides of a walk are evened out, and the legs are bent so that a foot
on the ground stays where it is. A recording holds a turn of each bone against its
parent for even steps of time, and where the pelvis is."""
from pathlib import Path

import numpy as np

import bodies
from bodies import BONES, PARENTS, bone, swing, turn

SOURCE = Path(__file__).resolve().parent / "source"
RATE = 30
# Metres in a unit of the recordings.
UNIT = 0.0564
WALK, STAND = 32, 96
LEGS = {side: [bone(f"{n}_{side}") for n in ("thigh", "shin", "foot", "toe")] for side in "lr"}
ARMS = {side: [bone(f"{n}_{side}") for n in ("clavicle", "upperarm", "forearm", "hand")] for side in "lr"}

# Which recorded bone each of ours follows, and the one it points at.
FOLLOWS = {
    "pelvis": ("Hips", None), "spine": ("LowerBack", None), "chest": ("Spine1", None), "neck": ("Neck", None), "head": ("Head", None),
    "upperarm": ("Arm", "ForeArm"), "forearm": ("ForeArm", "Hand"), "thigh": ("UpLeg", "Leg"), "shin": ("Leg", "Foot"), "foot": ("Foot", "ToeBase"),
}


# Turns


def about(axis, by):
    """Turns about X, Y or Z for many angles."""
    c, s = np.cos(by), np.sin(by)
    out = np.zeros((len(by), 3, 3))
    i, j, k = axis, (axis + 1) % 3, (axis + 2) % 3
    out[:, i, i], out[:, j, j], out[:, k, k], out[:, j, k], out[:, k, j] = 1, c, c, -s, s
    return out


def quaternions(m):
    """x, y, z and w of turns, without jumps along the first axis."""
    out = np.empty((*m.shape[:-2], 4))
    for i in np.ndindex(m.shape[:-2]):
        r = m[i]
        t = np.array([r[0, 0] - r[1, 1] - r[2, 2], r[1, 1] - r[0, 0] - r[2, 2], r[2, 2] - r[0, 0] - r[1, 1], np.trace(r)])
        k = int(t.argmax())
        q = np.empty(4)
        q[k] = 1 + t[k]
        if k == 3:
            q[:3] = r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]
        else:
            a, b, c = k, (k + 1) % 3, (k + 2) % 3
            q[b], q[c], q[3] = r[b, a] + r[a, b], r[c, a] + r[a, c], r[c, b] - r[b, c]
        out[i] = q / np.linalg.norm(q)
    for i in range(1, len(out)):
        back = (out[i] * out[i - 1]).sum(axis=-1) < 0
        out[i][back] *= -1
    return out


def vectors(m):
    """Turns as an axis times an angle, for sums and means of small ones."""
    q = quaternions(m)
    q = np.where(q[..., 3:] < 0, -q, q)
    s = np.linalg.norm(q[..., :3], axis=-1, keepdims=True)
    return q[..., :3] / np.maximum(s, 1e-9) * 2 * np.arctan2(s, q[..., 3:])


def turns(v):
    a = np.linalg.norm(v, axis=-1)[..., None, None]
    x, y, z = np.moveaxis(v / np.maximum(a[..., 0], 1e-9), -1, 0)
    o = np.zeros_like(x)
    k = np.stack([np.stack([o, -z, y], -1), np.stack([z, o, -x], -1), np.stack([-y, x, o], -1)], -2)
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


def soft(v, wide):
    """A smooth line that runs on from its end to its start."""
    n = len(v)
    k = np.minimum(np.arange(n), n - np.arange(n))
    w = np.exp(-0.5 * (k / wide) ** 2)
    return np.real(np.fft.ifft(np.fft.fft(v, axis=0) * np.fft.fft(w / w.sum()).reshape(-1, *[1] * (v.ndim - 1)), axis=0))


# Recordings


class Recording:
    def __init__(self, name):
        with np.load(SOURCE / "recordings.npz") as d:
            rows = d[name].astype(float)
            text = str(d[f"{name} skeleton" if f"{name} skeleton" in d.files else "skeleton"])
        joints, stack, last, at = [], [], None, 0
        self.turns, self.places, self.names, self.offsets = {}, {}, [], {}
        for line in text.split("\n"):
            w = line.split()
            if not w:
                continue
            if w[0] in ("ROOT", "JOINT"):
                last = w[1]
                joints.append((last, stack[-1] if stack else None))
            elif w[0] == "End":
                last = joints[-1][0] + "End"
            elif w[0] == "{":
                stack.append(last)
            elif w[0] == "}":
                stack.pop()
            elif w[0] == "OFFSET":
                self.offsets[last] = to_ours(np.array([float(v) for v in w[1:]]))
        for name_, up in joints:
            spot = np.tile(self.offsets[name_], (len(rows), 1))
            if up is None:
                spot = to_ours(rows[:, at:at + 3])
                at += 3
            # The file turns about its Z, Y and X, which are our -Y, Z and X.
            z, y, x = np.radians(rows[:, at:at + 3]).T
            at += 3
            own = about(1, -z) @ about(2, y) @ about(0, x)
            if up is None:
                self.turns[name_], self.places[name_] = own, spot
            else:
                self.turns[name_] = self.turns[up] @ own
                self.places[name_] = self.places[up] + np.einsum("nij,nj->ni", self.turns[up], spot)
        self.legs = np.linalg.norm(self.offsets["LeftLeg"]) + np.linalg.norm(self.offsets["LeftFoot"])


def to_ours(v):
    x, y, z = np.moveaxis(v, -1, 0)
    return np.stack([x, -z, y], -1)


def followed(record, body, frames):
    """Turns of our bones against how the body stands, `(moment, bone, 3, 3)`."""
    out = np.tile(np.eye(3), (len(frames), len(BONES), 1, 1))
    ways = {}
    for side in "lr":
        for a, b in (("upperarm", "forearm"), ("forearm", "hand"), ("thigh", "shin"), ("shin", "foot"), ("foot", "toe")):
            ways[f"{a}_{side}"] = body.joint(f"{b}_{side}") - body.joint(f"{a}_{side}")
    for k, name in enumerate(BONES):
        stem, side = (name[:-2], name[-1]) if name[-2:] in ("_l", "_r") else (name, "")
        if stem not in FOLLOWS:
            continue
        theirs, aim = FOLLOWS[stem]
        long = {"l": "Left", "r": "Right", "": ""}[side]
        turned = record.turns[long + theirs][frames]
        if aim:
            turned = turned @ swing(ways[name], record.offsets[long + aim])
        out[:, k] = turned
    return out


# Bodies in motion


def locals_(world):
    out = world.copy()
    for k, up in enumerate(PARENTS):
        if up >= 0:
            out[:, k] = np.swapaxes(world[:, up], 1, 2) @ world[:, k]
    return out


def worlds(own):
    out = own.copy()
    for k, up in enumerate(PARENTS):
        if up >= 0:
            out[:, k] = out[:, up] @ own[:, k]
    return out


def placed(world, hips, joints):
    out = np.empty((len(world), len(BONES), 3))
    for k, up in enumerate(PARENTS):
        out[:, k] = hips if up < 0 else out[:, up] + np.einsum("nij,j->ni", world[:, up], joints[k] - joints[up])
    return out


class Body:
    """What the legs need to know of a body."""

    def __init__(self, body):
        self.joints, self.points, self.weights = body.joints, body.points, body.weights
        # Where the fingers of a hand close, as in `wardrobe.palm`.
        self.palm = {s: body.tail[f"middle_01_{s}"] * 0.6 + body.tail[f"middle_02_{s}"] * 0.4 for s in "lr"}
        self.thigh = np.linalg.norm(body.joint("shin_l") - body.joint("thigh_l"))
        self.shin = np.linalg.norm(body.joint("foot_l") - body.joint("shin_l"))
        self.long = self.thigh + self.shin
        self.up = body.joint("thigh_l")[2] - body.joint("foot_l")[2]
        # Where the shoe meets the ground: the heel, and the ball of the foot.
        self.heel = {s: np.array([body.joint(f"foot_{s}")[0], body.joint(f"foot_{s}")[1] + 0.045 * body.top / 1.75, 0.0]) for s in "lr"}
        self.ball = {s: body.joint(f"toe_{s}") * [1, 1, 0] for s in "lr"}
        front = body.points[body.share("toe_l") > 0.5][:, 1].min() - 0.014 * body.top / 1.75
        self.tip = {s: np.array([body.joint(f"toe_{s}")[0], front, 0.0]) for s in "lr"}


def bend(b, world, hips, side, ankle):
    """Turn thigh and shin so that the ankle gets to its place. The knee keeps
    pointing where it did."""
    i, j, k, _ = LEGS[side]
    spots = placed(world, hips, b.joints)
    hip = spots[:, i]
    way = ankle - hip
    far = np.linalg.norm(way, axis=1).clip(0.2 * b.long, 0.9985 * b.long)
    unit = way / np.linalg.norm(way, axis=1)[:, None]
    out = spots[:, j] - hip
    out = out + np.array([0, -0.04 * b.long, 0])
    out = out - unit * (out * unit).sum(axis=1)[:, None]
    out /= np.linalg.norm(out, axis=1)[:, None]
    c = ((b.thigh**2 + far**2 - b.shin**2) / (2 * b.thigh * far)).clip(-1, 1)
    knee = hip + unit * (b.thigh * c)[:, None] + out * (b.thigh * np.sqrt(1 - c * c))[:, None]
    foot = hip + unit * far[:, None]
    for m in range(len(world)):
        a, d = b.joints[j] - b.joints[i], b.joints[k] - b.joints[j]
        for q, rest, now in ((i, a, knee[m] - hip[m]), (j, d, foot[m] - knee[m])):
            world[m, q] = swing(world[m, q] @ rest, now) @ world[m, q]
    return foot


def mirrored(world):
    """The same with left and right exchanged."""
    m = np.diag([-1.0, 1, 1])
    order = [bone(n[:-1] + {"l": "r", "r": "l"}[n[-1]]) if n[-2:] in ("_l", "_r") else k for k, n in enumerate(BONES)]
    return m @ world[:, order] @ m


def sampled(v, at):
    """Turns or places between moments, on a line."""
    k = np.floor(at).astype(int).clip(0, len(v) - 2)
    t = (at - k).reshape(-1, *[1] * (v.ndim - 1))
    out = v[k] * (1 - t) + v[k + 1] * t
    if v.shape[-1] == 3 and v.ndim == 4:
        u, _, w = np.linalg.svd(out)
        out = u @ w
    return out


_cycles = {}


def cycle(name, body, start, long):
    """One even cycle of a recorded walk or run that starts as the left heel
    lands, and where the pelvis goes in shares of the leg."""
    record = Recording(name)
    frames = np.arange(len(record.places["Hips"]))
    world = followed(record, body, frames)
    hips = record.places["Hips"] / record.legs
    # Straight along -Y.
    way = hips[start + long] - hips[start]
    world = turn((0, 0, 1), -np.arctan2(way[0], -way[1])) @ world
    hips = hips @ turn((0, 0, 1), -np.arctan2(way[0], -way[1])).T
    pick = lambda shift: sampled(world, start + (np.arange(WALK) / WALK + shift) * long)
    spot = lambda shift: sampled(hips, start + (np.arange(WALK) / WALK + shift) * long)
    go = np.linalg.norm(way)
    line = lambda shift: np.column_stack([np.zeros(WALK), -(np.arange(WALK) / WALK) * go, np.zeros(WALK)])
    # The second half with its sides exchanged is another take of the first.
    a, b = pick(0), mirrored(pick(0))
    b = np.roll(b, -WALK // 2, axis=0)
    p = spot(0) - line(0)
    p -= p.mean(axis=0)
    q = np.roll(p, -WALK // 2, axis=0) * [-1, 1, 1]
    u, _, w = np.linalg.svd(a * 0.5 + b * 0.5)
    world, p = u @ w, (p + q) / 2
    # The end runs into the start.
    v = locals_(world)
    mean = u_mean(v)
    v = mean @ turns(soft(vectors(np.swapaxes(mean, -1, -2) @ v), 0.7))
    return worlds(v), soft(p, 0.7), go


def u_mean(v):
    u, _, w = np.linalg.svd(v.mean(axis=0, keepdims=True))
    return u @ w


def pitch(world):
    """How far the toes of a foot point down, in radians."""
    ahead = world @ np.array([0.0, -1.0, 0.0])
    return np.arctan2(-ahead[:, 2], np.hypot(ahead[:, 0], ahead[:, 1]))


def ease(v):
    v = np.clip(v, 0, 1)
    return v * v * (3 - 2 * v)


# Turns between the foot and the toes on the ground, in radians, before these rise too.
BENDS = 0.80


def grounded(b, world, hips, stride, lands, leaves, rises, out=0.0, knee=0.998):
    """Hold each foot to the ground from where it lands to where it leaves. The foot
    rolls as the recorded one does: over the heel, flat, then over the ball while the
    toes stay down. The heel `rises` from one share of that time to another. The pelvis is lowered until no leg has to stretch beyond `knee`,
    as a share of its length."""
    n = len(world)
    t = np.arange(n) / n
    span = (leaves - lands) % 1.0
    feet = {}
    for side, shift in (("l", 0.0), ("r", 0.5)):
        i, j, k, toe = LEGS[side]
        c = (t - shift - lands) % 1.0
        on, s = c <= span, c / span
        air = ((t - shift - leaves) % 1.0) / (1 - span)
        # What the recorded sole has on the ground is level.
        tilt = pitch(world[:, k])
        tilt = tilt - np.median(tilt[on & (s > 0.25) & (s < 0.5)])
        flat = np.where(on, ease((s + 0.02) / 0.17) * ease((rises[1] - s) / (rises[1] - rises[0])), 0)
        # Shoes are stiffer than the markers on them.
        tilt = tilt * np.where(tilt < 0, 0.80, 0.86) * (1 - flat)
        # On the ground the toes stay down, up to how far they bend, and in the air
        # they soon lie in line with the foot.
        down = np.clip(tilt, 0, BENDS)
        loose = np.where(on, 1.0, 1 - ease(air / 0.30))
        way = np.full(n, (1 if side == "l" else -1) * out)
        turned = lambda by: about(2, way) @ about(0, by)
        world[:, k], world[:, toe] = turned(tilt), turned(tilt - down * loose)
        base = about(2, way)
        # It turns about the heel while the toes are up, and else about the ball.
        spot = lambda m, q: np.einsum("nij,j->ni", m, q - b.joints[k])
        heel, ball = (spot(base, q) - spot(world[:, k], q) for q in (b.heel[side], b.ball[side]))
        about_ = np.where((tilt < 0)[:, None], heel, ball)
        ground = stride * (c - span / 2)
        feet[side] = on, s, air, ground, about_

    ankles = {}

    def step(back):
        """Where the ankles go for the pelvis as it is, with the feet so far behind it,
        and the longest leg."""
        most = 0.0
        spots = placed(world, hips, b.joints)
        for side in "lr":
            i, j, k, toe = LEGS[side]
            on, s, air, ground, about_ = feet[side]
            ankle = spots[:, k].copy()
            line = np.median((ankle[:, 1] - ground)[on]) + back * b.long
            x = b.joints[k][0] * 0.62
            want = np.column_stack([np.full(n, x), line + ground, np.full(n, b.joints[k][2])]) + about_
            off = want - ankle
            # In the air it goes from one correction to the next.
            first, last = np.nonzero(on & ~np.roll(on, -1))[0][0], np.nonzero(on & ~np.roll(on, 1))[0][0]
            for m in np.nonzero(~on)[0]:
                u = ease(((m - first) % n) / ((last - first) % n))
                off[m] = off[first] * (1 - u) + off[last] * u
            ankle = ankle + off
            # The foot clears the ground on its way, and nothing sinks into it.
            spot = lambda q: np.einsum("nij,j->ni", world[:, k], q - b.joints[k])[:, 2]
            ahead = spot(b.joints[toe])
            under = [spot(b.heel[side] + [0, 0.030 * b.long / 0.85, 0])]
            under += [ahead + np.einsum("nij,j->ni", world[:, toe], q - b.joints[toe])[:, 2] for q in (b.ball[side], b.tip[side])]
            low = np.minimum.reduce(under) + ankle[:, 2]
            lift = np.maximum(-low, 0)
            clear = 0.018 * b.long / 0.85 * np.sin(np.pi * np.clip(air, 0, 1))
            lift = np.where(on, lift, np.maximum(lift, clear - low))
            ankle[:, 2] += np.maximum(soft(lift, 0.8), np.maximum(-low, 0))
            ankles[side] = ankle
            most = max(most, (np.linalg.norm(ankle - spots[:, i], axis=1) / b.long)[on].max())
        return most

    # Feet that land as far ahead as they leave behind keep the pelvis highest.
    back = min(np.arange(-3, 12) * 0.01, key=step)
    for _ in range(60):
        if step(back) <= knee:
            break
        hips[:, 2] -= 0.0015 * b.long
    for side in "lr":
        bend(b, world, hips, side, ankles[side])
    return world


class Manner:
    """How someone holds themselves. Turns are in radians: `out` is how much
    further than on the body the feet point outward."""

    def __init__(self, step=1.0, arms=1.0, sway=1.0, stoop=0.0, bounce=1.0, apart=0.0, twist=1.0, elbows=0.0, out=0.0):
        self.step, self.arms, self.sway, self.stoop, self.bounce, self.apart, self.twist, self.elbows, self.out = step, arms, sway, stoop, bounce, apart, twist, elbows, out


MANNERS = {
    "student": Manner(1.0, 0.75, 0.9, 0.07, 1.15, 0.02),
    "clerk": Manner(1.02, 0.85, 0.8, 0.0, 0.9, 0.02),
    "casual": Manner(1.03, 1.15, 1.0, 0.02, 1.1, 0.03),
    "engineer": Manner(0.92, 0.7, 0.8, 0.06, 0.8, 0.05),
    "puffer": Manner(1.0, 0.85, 1.1, 0.04, 1.0, 0.13, out=0.04),
    "builder": Manner(1.02, 1.1, 1.2, 0.02, 1.0, 0.07, out=0.05),
    "grandfather": Manner(0.88, 0.55, 1.1, 0.12, 0.5, 0.05, 0.7, 0.20, out=0.08),
    "dress": Manner(0.96, 0.95, 1.6, -0.02, 0.9, 0.02, 1.2, out=-0.04),
    "manager": Manner(0.93, 0.8, 1.7, -0.03, 0.8, 0.02, 1.1, out=-0.03),
    "trench": Manner(0.96, 0.8, 1.4, -0.01, 0.9, 0.04, 1.0),
    "jumper": Manner(0.94, 0.7, 1.3, 0.02, 1.1, 0.03),
    "runner": Manner(1.05, 1.2, 1.3, 0.0, 1.2, 0.03, 1.2, 0.35, out=-0.04),
    "gardener": Manner(0.94, 0.95, 1.4, 0.05, 0.8, 0.05),
    "grandmother": Manner(0.90, 0.55, 1.5, 0.11, 0.5, 0.09, 0.8, 0.15, out=0.04),
    "schoolgirl": Manner(1.06, 1.2, 1.1, 0.03, 1.6, 0.05, 1.2, out=-0.02),
    "schoolboy": Manner(1.06, 1.35, 1.1, 0.04, 1.8, 0.06, 1.3),
}
# What the right hand holds keeps that arm still.
CARRIES = ("clerk", "manager", "jumper", "grandmother")
READS = ("engineer",)


def shaped(world, manner, own, wide=1.0):
    """Give a recording the manner of someone."""
    v = locals_(world)
    mean = u_mean(v)
    rest = vectors(np.swapaxes(mean, -1, -2) @ v)
    base = vectors(mean)[0]
    for name, by in (("pelvis", (1, manner.sway, manner.twist)), ("spine", (1, manner.sway, manner.twist)), ("chest", (1, manner.sway * 0.8, manner.twist)), ("neck", (0.6, 0.6, 0.6)), ("head", (0.6, 0.6, 0.6))):
        rest[:, bone(name)] *= np.array(by)
        # Whatever way the actor leaned to a side stays out.
        base[bone(name)] *= [0.35, 0, 0]
    base[bone("spine")] += [manner.stoop * 0.5, 0, 0]
    base[bone("chest")] += [manner.stoop * 0.7, 0, 0]
    base[bone("neck")] -= [manner.stoop * 0.45, 0, 0]
    base[bone("head")] -= [manner.stoop * 0.45, 0, 0]
    for side, way in (("l", 1), ("r", -1)):
        _, upper, fore, hand = ARMS[side]
        rest[:, upper] *= manner.arms
        rest[:, fore] *= manner.arms
        rest[:, bone(f"clavicle_{side}")] = 0
        base[bone(f"clavicle_{side}")] = 0
        base[upper] *= [1, 0.25, 0.3]
        base[upper][1] -= way * manner.apart
        base[fore] *= [1, 0.4, 0.4]
        base[fore][0] -= manner.elbows
        # The hand trails a little behind the arm.
        rest[:, hand] = np.roll(rest[:, fore], 2, axis=0) * 0.35
        base[hand] = 0
    return worlds(turns(base) @ turns(rest))


def carry(world):
    """A bag pulls the right arm down, which hardly swings."""
    v = locals_(world)
    _, upper, fore, hand = ARMS["r"]
    n = len(v)
    chest = world[:, bone("chest")]
    swing_ = vectors(v[:, upper])
    swing_ = swing_ - swing_.mean(axis=0)
    out = turns(swing_ * [0.28, 0, 0] + np.array([0.02, 0.05, 0]))
    # It hangs from the shoulder whatever the chest does.
    v[:, upper] = np.swapaxes(chest, 1, 2) @ out
    v[:, bone("clavicle_r")] = np.eye(3)
    v[:, fore] = turns(np.tile([-0.10, 0, 0], (n, 1)))
    v[:, hand] = turns(np.tile([0.08, 0, 0], (n, 1)))
    return worlds(v)


def read(world, wave=None):
    """The right hand holds a phone before the chest, and the head bends to it."""
    v = locals_(world)
    n = len(v)
    chest = world[:, bone("chest")]
    small = np.zeros(n) if wave is None else wave
    upper = turns(np.column_stack([-0.42 + 0.03 * small, np.full(n, 0.10), np.full(n, 0.35)]))
    v[:, bone("clavicle_r")] = np.eye(3)
    v[:, bone("upperarm_r")] = np.swapaxes(chest, 1, 2) @ upper
    fore = turn((1, 0, 0), -1.75) @ turn((0, 0, 1), -0.55)
    v[:, bone("forearm_r")] = fore
    v[:, bone("hand_r")] = turn((0, 0, 1), -0.85) @ turn((1, 0, 0), 0.18)
    v[:, bone("neck")] = v[:, bone("neck")] @ turn((1, 0, 0), 0.13)
    v[:, bone("head")] = v[:, bone("head")] @ turn((1, 0, 0), 0.17)
    return worlds(v)


def walk(name, body, source="walk"):
    """`(turns, hips, stride)` of a cycle."""
    b, manner = Body(body), MANNERS[name]
    start, long, lands, leaves, rises = {"walk": (START, LONG, 0.0, 0.63, (0.54, 0.74)), "run": (RUN_START, RUN_LONG, 0.03, 0.38, (0.36, 0.62))}[source]
    world, p, go = cycle(source, body, start, long)
    world = shaped(world, manner, name)
    stride = go * b.up * manner.step
    # A run bounces enough by itself.
    bounce = manner.bounce if source == "walk" else 0.80 * min(manner.bounce, 1.1)
    hips = p * b.up * [manner.sway, 1, bounce]
    if source == "walk":
        # A short step turns the legs less.
        v = locals_(world)
        for side in "lr":
            for k in LEGS[side][:2]:
                v[:, k] = turns(vectors(v[:, k]) * [0.35 + 0.65 * manner.step, 1, 1])
        world = worlds(v)
    drop = (0.022 if source == "walk" else 0.075) * b.up + 0.05 * b.up * max(manner.stoop - 0.05, 0)
    hips = hips + b.joints[0] - [0, 0, drop]
    world = grounded(b, world, hips, stride, lands, leaves, rises, manner.out)
    return world, hips, stride


def still(name, body, source, start, long, shift=1.0, loose=0.75):
    """Someone who stands: a stretch of a recording that ends as it began, on
    feet that stay where they are."""
    b, manner = Body(body), MANNERS[name]
    record = Recording(source)
    frames = np.arange(start, start + long + 12)
    world = followed(record, body, frames)
    hips = record.places["Hips"][frames] / record.legs * b.up
    # They face ahead.
    ahead = u_mean(world[:, bone("pelvis")])[0] @ np.array([0, -1.0, 0])
    level = turn((0, 0, 1), -np.arctan2(ahead[0], -ahead[1]))
    world, hips = level @ world, hips @ level.T
    at = np.arange(STAND) / STAND * long
    v = locals_(sampled(world, at))
    tail = locals_(sampled(world, np.minimum(at + long, long + 11)))
    p = sampled(hips, at)
    p = p - p.mean(axis=0)
    mean = u_mean(v)
    rest = vectors(np.swapaxes(mean, -1, -2) @ v)
    # Its end is led back to its start.
    gap, way = rest[0] - rest[-1], p[0] - p[-1]
    t = np.linspace(0, 1, STAND)
    ease = np.clip((t - 0.72) / 0.28, 0, 1)
    ease = ease * ease * (3 - 2 * ease)
    rest = soft(rest + gap * ease[:, None, None], 1.0) * loose
    p = soft(p + way * ease[:, None], 1.0) * [shift, shift * 0.6, 0]
    out = shaped(worlds(mean @ turns(rest)), manner_still(manner), name)
    p = p + b.joints[0]
    limit = 0.052 * b.up
    off = p - b.joints[0]
    size = np.linalg.norm(off[:, :2], axis=1)[:, None]
    p = b.joints[0] + off * np.minimum(1, limit / np.maximum(size, 1e-6))
    # Weight on one leg lets the other knee go.
    p[:, 2] -= 0.006 * b.up + 0.10 * np.abs(p[:, 0] - b.joints[0][0])
    for side in "lr":
        for k in LEGS[side]:
            out[:, k] = np.eye(3)
        bend(b, out, p, side, np.tile(b.joints[LEGS[side][2]], (STAND, 1)))
    return out, p


def manner_still(m):
    return Manner(1, 1, 0.8, m.stoop, 1, m.apart + 0.02, 0.8, m.elbows * 0.5)


def dance(name, body):
    """A step to either side with the arms up, as on squares in the evening."""
    b, manner = Body(body), MANNERS[name]
    n = 48
    t = np.arange(n) / n * 2 * np.pi
    v = np.tile(np.eye(3), (n, len(BONES), 1, 1))
    s, c = np.sin(t), np.cos(t)
    line = lambda x, y, z: turns(np.column_stack([np.broadcast_to(q, n) for q in (x, y, z)]))
    v[:, bone("pelvis")] = line(0.02, 0.09 * s, 0.12 * s)
    v[:, bone("spine")] = line(0.03 + manner.stoop * 0.4, -0.10 * s, -0.10 * s)
    v[:, bone("chest")] = line(0.02 + manner.stoop * 0.5, -0.09 * s, -0.16 * s)
    v[:, bone("head")] = line(-0.03 - manner.stoop * 0.5, 0.06 * s, 0.14 * s)
    for side, way in (("l", 1), ("r", -1)):
        up = 1.15 + 0.45 * np.sin(t + (0 if way > 0 else np.pi) + 0.4)
        v[:, bone(f"upperarm_{side}")] = line(-0.35, -way * up, 0) @ line(-0.25 * c * way, 0, 0)
        v[:, bone(f"forearm_{side}")] = line(-0.55 - 0.30 * np.sin(2 * t), -way * 0.35, 0)
        v[:, bone(f"hand_{side}")] = line(0.25 * np.sin(2 * t - 0.8), way * 0.25 * np.sin(2 * t), 0)
    world = worlds(v)
    hips = b.joints[0] + np.column_stack([0.085 * s, np.zeros(n), -0.030 - 0.014 * np.cos(2 * t)]) * b.up / 0.85
    for side, way in (("l", 1), ("r", -1)):
        # The free foot closes up to the other and taps.
        free = np.clip(-s * way, 0, 1) ** 1.5
        ankle = np.tile(b.joints[LEGS[side][2]], (n, 1)) + np.column_stack([-way * 0.075 * free, -0.05 * free, 0.045 * np.sin(np.pi * np.clip(free, 0, 1)) + 0.02 * free]) * b.up / 0.85
        for k in LEGS[side][2:]:
            world[:, k] = turns(np.outer(free, [0.30, 0, 0]))
        bend(b, world, hips, side, ankle)
    return world, hips


# Things that people do in one place


def soles(b, world, hips, side, spots, ways):
    """Set a foot down at a spot, pointing some way, and bend the leg to it."""
    for k in LEGS[side][2:]:
        world[:, k] = turn((0, 0, 1), ways[side])
    bend(b, world, hips, side, np.tile(spots[side], (len(world), 1)))


def elbow(b, world, hips, side, wrist, out=None):
    """Bend an arm so that the wrist gets to its place. The elbow keeps to where it was,
    or goes out some way."""
    _, i, j, k = ARMS[side]
    upper, fore = (np.linalg.norm(b.joints[q] - b.joints[p]) for p, q in ((i, j), (j, k)))
    spots = placed(world, hips, b.joints)
    way = wrist - spots[:, i]
    far = np.linalg.norm(way, axis=1)
    unit = way / far[:, None]
    far = far.clip(0.3 * (upper + fore), 0.995 * (upper + fore))
    out = spots[:, j] - spots[:, i] if out is None else np.tile(out, (len(world), 1))
    out = out - unit * (out * unit).sum(axis=1)[:, None]
    out /= np.linalg.norm(out, axis=1)[:, None].clip(1e-6)
    c = ((upper**2 + far**2 - fore**2) / (2 * upper * far)).clip(-1, 1)
    bent = spots[:, i] + unit * (upper * c)[:, None] + out * (upper * np.sqrt(1 - c * c))[:, None]
    end = spots[:, i] + unit * far[:, None]
    for m in range(len(world)):
        for q, rest, now in ((i, b.joints[j] - b.joints[i], bent[m] - spots[m, i]), (j, b.joints[k] - b.joints[j], end[m] - bent[m])):
            world[m, q] = swing(world[m, q] @ rest, now) @ world[m, q]


def reach(b, world, hips, side, grip, along):
    """Bend an arm so that its hand closes round a stick at a place. `along` is the
    way of the stick, from the thumb to the small finger."""
    _, _, j, k = ARMS[side]
    for _ in range(3):
        spots = placed(world, hips, b.joints)
        # The hand lies on from the forearm as far as the stick lets it. Along a stick
        # that tells no way, so the way from the shoulder and the moments before help.
        down = (spots[:, k] - spots[:, j]) + 0.6 * (grip - spots[:, ARMS[side][1]])
        down = down - along * (down * along).sum(axis=1)[:, None]
        down = soft(down, 3.0)
        down = down - along * (down * along).sum(axis=1)[:, None]
        down /= np.linalg.norm(down, axis=1)[:, None]
        world[:, k] = np.stack([np.cross(along, -down), along, -down], -1)
        elbow(b, world, hips, side, grip - np.einsum("nij,j->ni", world[:, k], b.palm[side] - b.joints[k]))


def acted(b, body, manner, source, start, long, n=STAND, loose=1.0, mirror=False, seat=None, bow=1.0, back=0.0):
    """`(turns, hips)` of a stretch of a recording that ends as it began. The feet
    stay where they were on average. Someone who sits has the middle of the seat below
    them, at a height of `seat`. `bow` is how much of a bent head stays bent,
    and `back` how far their back straightens."""
    record = Recording(source)
    frames = np.arange(start, min(start + long + 12, len(record.places["Hips"])))
    world = followed(record, body, frames)
    scale = b.long / record.legs
    spot = lambda name: record.places[name][frames] * scale
    hips = (spot("LeftUpLeg") + spot("RightUpLeg")) / 2
    feet = {s: spot(f"{q}Foot") for s, q in (("l", "Left"), ("r", "Right"))}
    toes = {s: spot(f"{q}ToeBase") - feet[s] for s, q in (("l", "Left"), ("r", "Right"))}
    if mirror:
        world, flip = mirrored(world), np.array([-1.0, 1, 1])
        hips, feet, toes = hips * flip, {s: feet[o] * flip for s, o in ("lr", "rl")}, {s: toes[o] * flip for s, o in ("lr", "rl")}
    for s in "lr":
        clavicle, _, fore, hand = ARMS[s]
        world[:, clavicle], world[:, hand] = world[:, bone("chest")], world[:, fore]
    # They face ahead, from above the middle of where they are.
    ahead = u_mean(world[:, bone("pelvis")])[0] @ np.array([0, -1.0, 0])
    level = turn((0, 0, 1), -np.arctan2(ahead[0], -ahead[1]))
    ground = (feet["l"][:, 2].mean() + feet["r"][:, 2].mean()) / 2
    middle = np.array([*hips[:, :2].mean(axis=0), ground])
    world = level @ world
    put = lambda v: (v - middle) @ level.T
    at = np.arange(n) / n * long
    v = locals_(sampled(world, at))
    p = sampled(put(hips), at)
    mean = u_mean(v)
    rest = vectors(np.swapaxes(mean, -1, -2) @ v)
    # Its end is led back to its start.
    gap, way = rest[0] - rest[-1], p[0] - p[-1]
    ease = np.clip((np.linspace(0, 1, n) - 0.74) / 0.26, 0, 1)
    ease = ease * ease * (3 - 2 * ease)
    rest = soft(rest + gap * ease[:, None, None], 0.8) * loose
    p = soft(p + way * ease[:, None], 0.8)
    base = vectors(mean)
    base[0, [bone("neck"), bone("head")]] *= [bow, 0.4, 0.4]
    v = turns(base) @ turns(rest)
    for name, by in (("spine", 0.5), ("chest", 0.7), ("neck", -0.45), ("head", -0.45)):
        v[:, bone(name)] = v[:, bone(name)] @ turn((1, 0, 0), (manner.stoop - back) * by)
    world = worlds(v)
    low = b.joints[bone("foot_l")][2]
    hip = (b.joints[bone("thigh_l")] + b.joints[bone("thigh_r")]) / 2
    hips = np.zeros((n, 3))
    spots, ways = {}, {}
    for s in "lr":
        x, y = put(feet[s]).mean(axis=0)[:2]
        spots[s] = np.array([x, y, low])
        w = (toes[s] @ level.T).mean(axis=0)
        ways[s] = np.arctan2(w[0], -w[1])
    if seat is None:
        p[:, 2] = np.minimum(p[:, 2] + low, hip[2] * 0.992)
    else:
        p *= [0.5, 0.5, 0]
        # As low as what they sit on lets them: the skin behind the thighs, in cloth.
        on = b.weights[:, [bone("pelvis"), bone("thigh_l"), bone("thigh_r")]]
        pick = on.sum(axis=1) > 0.95
        points, on = b.points[pick], on[pick]
        m = n // 2
        places = placed(world[m:m + 1], np.zeros((1, 3)), b.joints)[0]
        skin = sum(on[:, k:k + 1] * ((points - b.joints[q]) @ world[m, q].T + places[q]) for k, q in enumerate((bone("pelvis"), bone("thigh_l"), bone("thigh_r"))))
        under = np.abs(skin[:, 1]) < 0.2
        above = (places[bone("thigh_l")] + places[bone("thigh_r")]) / 2
        p[:, 2] = seat + 0.010 - np.percentile(skin[under, 2], 2) + above[2]
        for s in "lr":
            # Whoever is small lets the feet hang.
            spots[s][2] = max(low, p[0, 2] - 0.97 * b.shin - 0.08)
    # From between the hips to the pelvis.
    hips = p + np.einsum("nij,j->ni", world[:, 0], b.joints[0] - hip)
    for s in "lr":
        soles(b, world, hips, s, spots, ways)
    return world, hips


def grips(b, world, hips, side):
    spots = placed(world, hips, b.joints)
    k = ARMS[side][3]
    return spots[:, k] + np.einsum("nij,j->ni", world[:, k], b.palm[side] - b.joints[k])


BROOM = 1.24


def sweep(b, body, manner):
    """Both hands on a broom whose end stays on the ground."""
    world, hips = acted(b, body, manner, "sweep", 14, 120)
    high, low = grips(b, world, hips, "r"), grips(b, world, hips, "l")
    # The broom lies out from the body past both hands, which sweep it to and fro.
    way = soft(((low + high) / 2 - hips) * [1, 1, 0], 2.0)
    way /= np.linalg.norm(way, axis=1)[:, None]
    high[:, 2] = soft(high[:, 2], 2.0)
    down = (high[:, 2] / BROOM).clip(0.5, 0.95)
    along = way * np.sqrt(1 - down**2)[:, None] - down[:, None] * [0, 0, 1]
    apart = soft(np.linalg.norm(low - high, axis=1).clip(0.26, 0.50), 2.0)
    reach(b, world, hips, "r", high, along)
    reach(b, world, hips, "l", high + along * apart[:, None], along)
    aside = np.cross(along, [0, 0, 1.0])
    aside /= np.linalg.norm(aside, axis=1)[:, None]
    return world, hips, np.stack([aside, np.cross(-along, aside), -along], -1)


# What they hammer on, in metres above the ground. See `works_trestle`.
BENCH = 0.62


def hammer(b, body, manner):
    """They bend over a bench as recorded, one hand at the nail. Whoever was recorded only
    tapped, so the strokes are ours: up without haste, down at once, no two alike."""
    world, hips = acted(b, body, manner, "hammer", 12, 120)
    n = len(world)
    left, right = (grips(b, world, hips, s).mean(axis=0) for s in "lr")
    nail = np.array([left[0] - 0.075, left[1] - 0.015, BENCH + 0.055])
    ahead = (nail - right) * [1, 1, 0]
    ahead /= np.linalg.norm(ahead)
    # Eight of half a second. In the last they look at what they have done.
    high = np.array([0.55, 0.85, 1.0, 0.9, 1.0, 0.75, 0.5, 0.12])
    at = np.arange(n) / n * len(high)
    on = at % 1
    lift = np.interp(on, [0, 0.10, 0.62, 0.74, 0.96, 1], [0, 0.03, 0.96, 1, 0.10, 0]) * high[at.astype(int)]
    lift = lift[:, None]
    by = 0.95 * lift
    up = np.array([0, 0, 1.0])
    handle = np.cos(by) * ahead + np.sin(by) * up
    face = np.cos(by) * up - np.sin(by) * ahead
    grip = nail + up * 0.070 - ahead * 0.225 + lift * np.array([-0.07, 0, 0.15])
    reach(b, world, hips, "r", grip, -handle)
    own = grips(b, world, hips, "l")
    elbow(b, world, hips, "l", placed(world, hips, b.joints)[:, bone("hand_l")] + np.array([0, 0, BENCH + 0.065 - own[:, 2].mean()]))
    return world, hips, np.stack([np.cross(face, handle), face, handle], -1)


def laps(b, world, hips, manner):
    """Hands that lie on the thighs, each with a little life of its own."""
    spots = placed(world, hips, b.joints)
    for side, way in (("l", 1), ("r", -1)):
        _, i, j, k = ARMS[side]
        hip, knee = (spots[:, q] for q in LEGS[side][:2])
        along = knee - hip
        along /= np.linalg.norm(along, axis=1)[:, None]
        up = np.cross(along, [1.0, 0, 0])
        up /= np.linalg.norm(up, axis=1)[:, None]
        # Fingers toward the knee and a little inward, the palm down.
        point = along - np.array([way * 0.30, 0, 0])
        point = point - up * (point * up).sum(axis=1)[:, None]
        point /= np.linalg.norm(point, axis=1)[:, None]
        wide = np.cross(way * up, point)
        thick = 0.080 * b.long / 0.85
        palm = hip + (knee - hip) * 0.66 + up * thick + np.array([way * 0.01, 0, 0])
        hold = np.stack([way * up, wide, -point], -1)
        elbow(b, world, hips, side, palm - np.einsum("nij,j->ni", hold, b.palm[side] - b.joints[k]), np.array([way * 0.5, 0.6, 0]))
        world[:, k] = hold


def drink(b, body, manner):
    """A cup in the right hand that stays level until it is at the mouth."""
    world, hips = acted(b, body, manner, "drink", 6, 100, mirror=True, bow=0.35)
    v = locals_(world)
    for name in ("neck", "head"):
        v[:, bone(name)] = turns(vectors(v[:, bone(name)]) * 0.5)
    world = worlds(v)
    place = grips(b, world, hips, "r")
    head = placed(world, hips, b.joints)[:, bone("head")]
    near = (place[:, 2] - place[:, 2].min()) / np.ptp(place[:, 2])
    near = np.clip((near - 0.35) / 0.5, 0, 1)
    near = soft(near * near * (3 - 2 * near), 1.5)
    lips = head + np.einsum("nij,j->ni", world[:, bone("head")], np.array([0, -0.112, -0.038]) * b.up / 0.85)
    toward = (head - place) * [1, 1, 0]
    toward /= np.linalg.norm(toward, axis=1)[:, None]
    by = near[:, None] * 0.75
    up = np.cos(by) * [0, 0, 1] + np.sin(by) * toward
    # The rim of the lid comes to the lips.
    mouth = lips - up * 0.060 - np.cross(np.cross(up, toward), up) * 0.036
    place = place * (1 - near[:, None]) + mouth * near[:, None]
    reach(b, world, hips, "r", place, -up)
    aside = np.cross(toward, up)
    aside /= np.linalg.norm(aside, axis=1)[:, None]
    return world, hips, np.stack([aside, np.cross(up, aside), up], -1)


START, LONG, RUN_START, RUN_LONG = 14, 32, 1, 23
# Someone who looks about, one who shifts their weight, and one who waits.
STILL = {"stand": ("stand", 100, 180, 1.0), "shift": ("alert", 81, 82, 1.0), "wait": ("wait2", 40, 114, 1.0)}


# Benches and the seats at bus stops are about as high. See tools/buildings/streets.py.
SEAT = 0.435
# A skirt does not drape over a lap, so those who wear one stay on their feet.
SITS = ("student", "casual", "engineer", "puffer", "builder", "grandfather", "trench", "runner", "gardener", "schoolboy")
SWEEPS = ("grandfather", "gardener")
DRINKS = ("student", "casual", "puffer", "dress", "trench", "runner")


def clips(name, body):
    """Everything that someone can do, and how far they walk or run in a cycle."""
    def closed(world, hips, seconds, held=None):
        # What the right hand holds turns on its own.
        hand = world[:, bone("hand_r")]
        held = hand if held is None else held
        own = np.concatenate([locals_(world), (np.swapaxes(hand, 1, 2) @ held)[:, None]], axis=1)
        q = quaternions(np.concatenate([own, own[:1]]))
        h = np.concatenate([hips, hips[:1]])
        # The client's axes: X, Z and -Y.
        return seconds, np.stack([q[..., 0], q[..., 2], -q[..., 1], q[..., 3]], -1), np.column_stack([h[:, 0], h[:, 2], -h[:, 1]])

    world, hips, stride = walk(name, body)
    hold = carry if name in CARRIES else read if name in READS else (lambda w: w)
    out, strides = {"walk": closed(hold(world), hips, 1.1)}, {"walk": stride}
    if name in ("schoolgirl", "schoolboy", "runner"):
        w, h, far = walk(name, body, "run")
        out["run"] = closed(w, h, 0.7)
        strides["run"] = far
    for label, (source, start, long, shift) in STILL.items():
        w, h = still(name, body, source, start, long, shift)
        out[label] = closed(hold(w), h, long / RATE)
    if name in ("grandmother", "runner", "gardener", "dress", "grandfather"):
        w, h = dance(name, body)
        out["dance"] = closed(w, h, 2 * np.pi / 2.1)
    b, manner = Body(body), MANNERS[name]
    w, h = acted(b, body, manner, "talk", 14, 120, loose=0.75, bow=0.25)
    out["talk"] = closed(carry(w) if name in CARRIES else w, h, 120 / RATE)
    if name in SITS:
        # Who sits still for a while does so slower than they were recorded.
        for label, start, long, seconds, bow, back in (("sit", 14, 100, 6.0, 0.1, 0.27), ("lean", 12, 150, 5.6, 0.5, 0.0)):
            w, h = acted(b, body, manner, label, start, long, seat=SEAT, bow=bow, back=back)
            if label == "sit":
                laps(b, w, h, manner)
            out[label] = closed(read(w) if name in READS else w, h, seconds)
    for label, who, act, seconds in (("sweep", SWEEPS, sweep, 120 / RATE), ("hammer", ("builder",), hammer, 120 / RATE), ("drink", DRINKS, drink, 5.0)):
        if name in who:
            w, h, held = act(b, body, manner)
            out[label] = closed(w, h, seconds, held)
    return out, strides
