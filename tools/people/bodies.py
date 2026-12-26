"""The bodies of our people: MakeHuman's shape under CC0, mixed for each design,
and posed to stand with the arms down. In metres, facing -Y with Z up.

`Body` holds the corners of the skin, how they follow the bones, and where the
joints are. Clothes are cut and draped around it."""
from pathlib import Path

import numpy as np

SOURCE = Path(__file__).resolve().parent / "source"
SKIN = 13380
# The bones that move in the game, each after its parent.
BONES = [
    "pelvis", "spine", "chest", "neck", "head",
    "clavicle_l", "upperarm_l", "forearm_l", "hand_l", "clavicle_r", "upperarm_r", "forearm_r", "hand_r",
    "thigh_l", "shin_l", "foot_l", "toe_l", "thigh_r", "shin_r", "foot_r", "toe_r",
]
PARENTS = [-1, 0, 1, 2, 3, 2, 5, 6, 7, 2, 9, 10, 11, 0, 13, 14, 15, 0, 17, 18, 19]
# What each of them is made of in the source.
MADE = {
    "pelvis": "pelvis", "spine": "spine_01", "chest": "spine_03", "neck": "neck_01", "head": "head", "clavicle": "clavicle",
    "upperarm": "upperarm", "forearm": "lowerarm", "hand": "hand", "thigh": "thigh", "shin": "calf", "foot": "foot", "toe": "ball",
}


def bone(name):
    return BONES.index(name)


def turn(axis, by):
    """A matrix that turns about an axis."""
    x, y, z = np.array(axis, float) / np.linalg.norm(axis)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(by) * k + (1 - np.cos(by)) * k @ k


def swing(a, b):
    """The shortest turn from one way to another."""
    a, b = np.array(a, float) / np.linalg.norm(a), np.array(b, float) / np.linalg.norm(b)
    axis = np.cross(a, b)
    s = np.linalg.norm(axis)
    return np.eye(3) if s < 1e-9 else turn(axis, np.arctan2(s, a @ b))


_source = None


def source():
    global _source
    if _source is None:
        with np.load(SOURCE / "bodies.npz") as d:
            _source = {k: d[k] for k in d.files}
    return _source


def mixed(sex, age, stout=0.0, thin=0.0, ideal=0.3, soft=0.0, face=()):
    """Corners of a shape. `age` runs over 0 child, 1 young and 2 old. `face` holds
    shares of the shapes of faces by their names."""
    d = source()
    out = d["base"].astype(float)
    low = min(int(age), 1)
    ages = [(a, w) for a, w in zip(("child", "young", "old")[low:low + 2], (1 - (age - low), age - low)) if w > 0]
    for name, share in ages:
        parts = {
            f"asian-{sex}-{name}": 1.0,
            f"{sex}-{name}-averagemuscle-maxweight": stout,
            f"{sex}-{name}-averagemuscle-minweight": thin,
            f"{sex}-{name}-minmuscle-averageweight": soft,
            f"{sex}-{name}-averagemuscle-averageweight": 1 - stout - thin - soft,
            f"{sex}-{name}-ideal": ideal,
        }
        for part, w in parts.items():
            out += d[f"shape {part}"] * (share * w / 1000)
    for part, w in {"eyes-large": 0.55, "eyes-open": 0.35, **dict(face)}.items():
        out += d[f"shape {part}"] * (w / 1000)
    x, y, z = out.T * 0.1
    return np.column_stack([x, -z, y])


def eased(skin, weights, names, faces, rounds=60):
    """The trunk without its small shapes, as cloth lies over it."""
    share = weights[:, [names.index(b) for b in ("pelvis", "spine_01", "spine_02", "spine_03")]].sum(axis=1)
    front = np.clip((share - 0.75) / 0.2, 0, 1)[:, None]
    f = faces[(faces < SKIN).all(axis=1)]
    e = np.unique(np.sort(np.concatenate([f[:, [k, (k + 1) % 4]] for k in range(4)]), axis=1), axis=0)
    e = e[e[:, 0] != e[:, 1]]
    count = np.bincount(e.ravel(), minlength=SKIN).clip(1)[:, None]
    for _ in range(rounds):
        total = np.zeros_like(skin)
        np.add.at(total, e[:, 0], skin[e[:, 1]])
        np.add.at(total, e[:, 1], skin[e[:, 0]])
        skin = skin + (total / count - skin) * 0.5 * front
    return skin


class Body:
    def __init__(self, top, sex="man", age=1.0, head=1.04, sole=0.022, feet=0.075, out=6.0, arms=0.12, pitch=0.0, **shape):
        d = source()
        self.sex, self.top = sex, top
        self.kind = "child" if age < 0.6 else sex
        corners = mixed("male" if sex == "man" else "female", age, **shape)
        names, ends = [str(b) for b in d["bones"]], d["ends"]
        parents = [names.index(p) if p in names else -1 for p in (str(p) for p in d["parents"])]
        cube = lambda i: corners[i:i + 8].mean(axis=0)
        heads = {b: cube(e[0]) for b, e in zip(names, ends)}
        tails = {b: cube(e[1]) for b, e in zip(names, ends)}
        order, left = [], list(range(len(names)))
        while left:
            for i in list(left):
                if parents[i] < 0 or parents[i] in order:
                    order.append(i)
                    left.remove(i)
        turns = {b: np.eye(3) for b in names}
        # Arms down, hands loose and feet nearly side by side.
        for side, way in (("l", 1), ("r", -1)):
            aim = {
                f"upperarm_{side}": (way * arms, 0.03, -1),
                f"lowerarm_{side}": (way * (arms - 0.02), -0.17, -1),
                f"hand_{side}": (way * 0.02, -0.17, -1),
            }
            for b, v in aim.items():
                turns[b] = swing(tails[b] - heads[b], v)
            turns[f"clavicle_{side}"] = turn((0, 1, 0), way * 0.05)
            hip, knee, ankle = heads[f"thigh_{side}"], heads[f"calf_{side}"], heads[f"foot_{side}"]
            long = hip[2] - ankle[2]
            straight = np.array([way * feet * top / 1.7 - hip[0], 0.0, -long])
            turns[f"thigh_{side}"] = turns[f"calf_{side}"] = swing((ankle - hip) * [1, 0, 1], straight)
            foot = tails[f"foot_{side}"] - heads[f"foot_{side}"]
            now = np.arctan2(foot[0], -foot[1])
            flat = turn((0, 0, 1), np.radians(out) * way - now)
            turns[f"ball_{side}"] = flat
            # In shoes with heels.
            turns[f"foot_{side}"] = turn((1, 0, 0), pitch) @ flat
            palm = np.cross(heads[f"index_01_{side}"] - heads[f"hand_{side}"], heads[f"pinky_01_{side}"] - heads[f"hand_{side}"])
            if palm @ (tails[f"thumb_03_{side}"] - heads[f"index_01_{side}"]) < 0:
                palm = -palm
            hand = turns[f"hand_{side}"]
            middle = tails[f"middle_01_{side}"] - heads[f"middle_01_{side}"]
            for finger, curl in (("index", 0.20), ("middle", 0.27), ("ring", 0.33), ("pinky", 0.38), ("thumb", 0.10)):
                by = 0.0
                own = tails[f"{finger}_01_{side}"] - heads[f"{finger}_01_{side}"]
                unit = lambda v: v / np.linalg.norm(v)
                # Fingers lie together.
                near = swing(own, unit(own) + unit(middle) * (1.6 if finger != "thumb" else 0.45))
                for k in (1, 2, 3):
                    b = f"{finger}_0{k}_{side}"
                    by += curl * (0.7 if k == 1 else 1.2)
                    turns[b] = turn(np.cross(hand @ (tails[b] - heads[b]), hand @ palm), by) @ hand @ near
        moves = {}
        for i in order:
            b, p = names[i], parents[i]
            start = heads[b] if p < 0 else moves[names[p]][0] @ heads[b] + moves[names[p]][1]
            moves[b] = turns[b], start - turns[b] @ heads[b]
        weights = d["weights"] / np.maximum(d["weights"].sum(axis=1, keepdims=True), 1)
        skin = eased(corners[:SKIN], weights, names, d["faces"].astype(int))
        out_ = np.zeros_like(skin)
        for k, b in enumerate(names):
            m, t = moves[b]
            out_ += weights[:, k:k + 1] * (skin @ m.T + t)
        m, t = moves["head"]
        eyes = corners[SKIN:SKIN + 144] @ m.T + t
        joint = {b: moves[b][0] @ heads[b] + moves[b][1] for b in names}
        joint["top"] = m @ tails["head"] + t

        # Fewer bones for the game.
        of = {}
        for k, b in enumerate(names):
            stem, _, side = b.rpartition("_") if b[-2:] in ("_l", "_r") else (b, "", "")
            if stem.split("_")[0] in ("index", "middle", "ring", "pinky", "thumb"):
                stem = "hand"
            stem = {"lowerarm": "forearm", "calf": "shin", "ball": "toe", "spine_01": "spine", "spine_02": "spine", "spine_03": "chest", "neck_01": "neck"}.get(stem, stem)
            of[b] = bone(stem + (f"_{side}" if side else ""))
        share = np.zeros((SKIN, len(BONES)))
        for k, b in enumerate(names):
            if b == "spine_02":
                share[:, bone("spine")] += weights[:, k] * 0.5
                share[:, bone("chest")] += weights[:, k] * 0.5
            else:
                share[:, of[b]] += weights[:, k]
        joints = []
        for b in BONES:
            stem, side = (b[:-2], b[-2:]) if b[-2:] in ("_l", "_r") else (b, "")
            joints.append(joint[MADE[stem] + side])
        joints = np.array(joints)

        # A slightly larger head reads better from above.
        grown = share[:, bone("head")][:, None]
        base = joints[bone("head")]
        out_ += (out_ - base) * (head - 1) * grown
        eyes += (eyes - base) * (head - 1)
        # To the wanted height, on a sole.
        low = out_[:, 2].min()
        s = (top - sole) / (out_[:, 2].max() - low)
        fit = lambda p: (p - [0, 0, low]) * s + [0, 0, sole]
        self.points, self.eyes, self.joints = fit(out_), fit(eyes), fit(joints)
        # Feet are slimmer in shoes, and those of the women are too short as they come.
        for side in "lr":
            ankle, ball = self.joints[bone(f"foot_{side}")].copy(), self.joints[bone(f"toe_{side}")].copy()
            along = (ball - ankle) * [1, 1, 0] / np.linalg.norm((ball - ankle)[:2])
            across = np.array([-along[1], along[0], 0])
            longer = 0.08 if self.kind == "woman" else 0.02
            fitted = lambda p: np.outer((p - ankle) @ along, along) * longer - np.outer((p - ankle) @ across, across) * 0.09
            foot = share[:, [bone(f"foot_{side}"), bone(f"toe_{side}")]].sum(axis=1)[:, None]
            self.points += fitted(self.points) * foot
            self.joints[bone(f"toe_{side}")] += fitted(ball[None])[0]
        self.scale, self.sole = s * 1.0, sole
        self.weights = share
        faces = d["faces"].astype(int)
        self.faces = faces[(faces < SKIN).all(axis=1)]
        self.eye_faces = faces[(faces >= SKIN).all(axis=1)] - SKIN
        self.tail = {b: fit(moves[b][0] @ tails[b] + moves[b][1]) for b in names}

        self.triangles = np.concatenate([self.faces[:, [0, 1, 2]], self.faces[:, [0, 2, 3]]])
        self.triangles = self.triangles[(self.triangles[:, 0] != self.triangles[:, 2])]

    def joint(self, name):
        return self.joints[bone(name)]

    def part(self, name):
        """How much each corner belongs to a part of the face, up to 1."""
        return source()[f"part {name}"] / 255

    def share(self, *names):
        """How much each corner follows some bones."""
        return self.weights[:, [bone(n) for n in names]].sum(axis=1)
