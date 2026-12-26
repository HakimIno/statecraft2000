"""Collect what our people are shaped after into `source/`. It ran once, and is
only needed again to add more shapes or recordings.

    python gather.py MPFB_DATA CMU_FOLDER

`MPFB_DATA` is the data folder of the MPFB add-on for Blender, which holds the
body of MakeHuman under CC0. `CMU_FOLDER` holds recordings of the CMU Graphics
Lab as BVH files, free for all uses. See assets/README.md.
"""
import gzip
import json
import sys
from pathlib import Path

import numpy as np

SOURCE = Path(__file__).resolve().parent / "source"
# The body, and after it the eyes.
BODY, EYES = 13380, (14598, 14742)
JOINTS = (13606, 14598)

SHAPES = {
    **{f"asian-{s}-{a}": f"macrodetails/asian-{s}-{a}" for s in ("male", "female") for a in ("child", "young", "old")},
    **{
        f"{s}-{a}-{m}muscle-{w}weight": f"macrodetails/universal-{s}-{a}-{m}muscle-{w}weight"
        for s in ("male", "female")
        for a in ("child", "young", "old")
        for m, w in (("average", "average"), ("average", "min"), ("average", "max"), ("min", "average"))
    },
    **{
        f"{s}-{a}-ideal": f"macrodetails/proportions/{s}-{a}-averagemuscle-averageweight-idealproportions"
        for s in ("male", "female")
        for a in ("child", "young", "old")
    },
}
# Both sides of a face change together.
FACES = {
    "eyes-large": ("eyes/l-eye-scale-incr", "eyes/r-eye-scale-incr"),
    "eyes-open": ("eyes/l-eye-height2-incr", "eyes/r-eye-height2-incr"),
    "round": ("head/head-round",),
    "oval": ("head/head-oval",),
    "square": ("head/head-square",),
    "narrow-chin": ("chin/chin-width-decr",),
    "small-nose": ("nose/nose-scale-horiz-decr",),
    "broad-nose": ("nose/nose-scale-horiz-incr",),
    "smile": ("mouth/mouth-angles-up",),
    "full-cheeks": ("cheek/l-cheek-volume-incr", "cheek/r-cheek-volume-incr"),
}
# What a shape moves tells where a part of the face is.
PARTS = {
    "upper-lip": ("mouth/mouth-upperlip-volume-incr",),
    "lower-lip": ("mouth/mouth-lowerlip-volume-incr",),
    "brow": ("eyebrows/eyebrows-trans-up",),
    "cheek": FACES["full-cheeks"],
    "chin": ("chin/chin-prominent-incr",),
    "nose": ("nose/nose-point-up",),
    "ear": ("ears/l-ear-scale-incr", "ears/r-ear-scale-incr"),
}
RECORDINGS = {"run": "16_35", "walk": "07_01", "stand": "82_08", "alert": "77_02", "wait": "40_10", "wait2": "40_11"}
# Of these only a stretch is kept, in frames of a thirtieth of a second.
STRETCHES = {
    "sit": ("14_31", 82, 212),
    "lean": ("13_05", 530, 710),
    "talk": ("19_08", 285, 435),
    "sweep": ("13_24", 325, 475),
    "hammer": ("62_07", 80, 226),
    "drink": ("14_37", 8, 128),
}


def target(path):
    out = np.zeros((19158, 3), np.float32)
    with gzip.open(path, "rt") as f:
        for line in f:
            if line[0].isdigit():
                i, x, y, z = line.split()
                out[int(i)] = float(x), float(y), float(z)
    return out


def bodies(data):
    points, faces, group = [], [], None
    for line in open(data / "3dobjs/base.obj"):
        kind, *rest = line.split() or [""]
        if kind == "v":
            points.append([float(v) for v in rest[:3]])
        elif kind == "g":
            group = rest[0]
        elif kind == "f" and group in ("body", "helper-l-eye", "helper-r-eye"):
            f = [int(r.split("/")[0]) - 1 for r in rest]
            faces.append((f + f[:1])[:4] if len(f) == 3 else f)
    rig = json.load(open(data / "rigs/standard/rig.game_engine.json"))
    rig = rig.get("bones", rig)
    weights = json.load(open(data / "rigs/standard/weights.game_engine.json"))["weights"]
    cubes = json.load(open(data / "mesh_metadata/basemesh_vertex_groups.json"))
    names = [b for b in rig if b != "Root"]
    share = np.zeros((BODY, len(names)), np.float32)
    for k, b in enumerate(names):
        for i, w in weights[b]:
            if i < BODY:
                share[i, k] = w
    share /= np.maximum(share.sum(axis=1, keepdims=True), 1e-6)

    def cube(end):
        if end["strategy"] != "CUBE":
            return -1
        return cubes[end["cube_name"]][0][0]

    ends = [(cube(rig[b]["head"]), cube(rig[b]["tail"])) for b in names]
    spare = [(rig[b]["head"], rig[b]["tail"]) for b, e in zip(names, ends) if -1 in e]
    print("bones without a cube:", spare)
    held = np.r_[0:BODY, EYES[0]:EYES[1], JOINTS[0]:JOINTS[1], 19150:19158]
    place = {int(v): i for i, v in enumerate(held)}
    out = {
        "base": np.array(points, np.float32)[held],
        "faces": np.array([[place[i] for i in f] for f in faces], np.uint16),
        "bones": np.array(names),
        "parents": np.array([rig[b]["parent"] for b in names]),
        "ends": np.array([[place.get(a, -1), place.get(b, -1)] for a, b in ends], np.int32),
        "weights": np.round(share * 255).astype(np.uint8),
    }
    for name, file in SHAPES.items():
        moved = target(data / "targets" / f"{file}.target.gz")[held]
        # Hundredths of a millimetre are plenty.
        out[f"shape {name}"] = np.round(moved * 1000).astype(np.int16)
    both = lambda files: sum(target(data / "targets" / f"{f}.target.gz")[held] for f in files)
    for name, files in FACES.items():
        out[f"shape {name}"] = np.round(both(files) * 1000).astype(np.int16)
    for name, files in PARTS.items():
        far = np.linalg.norm(both(files)[:BODY], axis=1)
        out[f"part {name}"] = np.round(far / far.max() * 255).astype(np.uint8)
    np.savez_compressed(SOURCE / "bodies.npz", **out)


def recordings(folder):
    out = {}

    def read(file):
        text = (folder / f"{file}.bvh").read_text().split("MOTION")
        rows = text[1].strip().splitlines()
        # 30 a second hold a walk or someone who waits.
        return text[0], np.array([[float(v) for v in r.split()] for r in rows[2:]], np.float32)[::4]

    for name, file in RECORDINGS.items():
        head, out[name] = read(file)
        out["skeleton"] = np.array(head)
    for name, (file, start, end) in STRETCHES.items():
        head, rows = read(file)
        out[name], out[f"{name} skeleton"] = rows[start:end], np.array(head)
    np.savez_compressed(SOURCE / "recordings.npz", **out)


if __name__ == "__main__":
    SOURCE.mkdir(exist_ok=True)
    bodies(Path(sys.argv[1]))
    recordings(Path(sys.argv[2]))
    for f in sorted(SOURCE.iterdir()):
        print(f"{f.name} {f.stat().st_size >> 10} KiB")
