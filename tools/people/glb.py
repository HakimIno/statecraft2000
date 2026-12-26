"""Write someone as a binary glTF file: three nets that share a skeleton, and
the recordings that move it."""
import json
import struct

import numpy as np

import bodies
from flesh import CLASSES

BYTE, SHORT, USHORT, FLOAT = 5121, 5122, 5123, 5126


def forward(v):
    """From Blender's axes to the client's."""
    return np.column_stack([v[:, 0], v[:, 2], -v[:, 1]])


class File:
    def __init__(self):
        self.blob, self.views, self.accessors = bytearray(), [], []

    def add(self, data, kind, parts, norm=False, target=None, bounds=False):
        data = np.ascontiguousarray(data)
        self.blob += b"\0" * (-len(self.blob) % 4)
        view = {"buffer": 0, "byteOffset": len(self.blob), "byteLength": data.nbytes}
        if target:
            view["target"] = target
        self.views.append(view)
        self.blob += data.tobytes()
        a = {"bufferView": len(self.views) - 1, "componentType": kind, "count": len(data), "type": parts}
        if norm:
            a["normalized"] = True
        if bounds:
            flat = data.reshape(len(data), -1)
            a["min"], a["max"] = flat.min(axis=0).tolist(), flat.max(axis=0).tolist()
        self.accessors.append(a)
        return len(self.accessors) - 1


def write(path, name, levels, joints, clips, strides):
    """`levels` come from `Person.levels`, `joints` are places of the bones and of what
    the right hand holds, and `clips` maps a name to `(seconds, turns, hips)`: a
    quaternion for each moment and bone against its parent, and where the pelvis is."""
    f = File()
    meshes = []
    for label, parts in zip(("near", "mid", "far"), levels):
        primitives = []
        for k, kind in enumerate(CLASSES):
            own = [q for q in parts if q[0] == kind]
            if not own:
                continue
            starts = np.cumsum([0] + [len(q[1]) for q in own])
            p, n, c, w = (np.concatenate([q[i] for q in own]) for i in (1, 3, 4, 5))
            t = np.concatenate([q[2] + s for q, s in zip(own, starts)])
            w = np.round(w, 4)  # so equal shares rank alike in every build
            best = np.argsort(-w, axis=1, kind="stable")[:, :4]
            share = np.take_along_axis(w, best, axis=1)
            share = share / share.sum(axis=1, keepdims=True)
            bits = np.floor(share * 255).astype(int)
            bits[:, 0] += 255 - bits.sum(axis=1)
            primitives.append({
                "attributes": {
                    "POSITION": f.add(forward(p).astype("<f4"), FLOAT, "VEC3", target=34962, bounds=True),
                    "NORMAL": f.add(forward(n).astype("<f4"), FLOAT, "VEC3", target=34962),
                    "COLOR_0": f.add(np.round(np.clip(c, 0, 1) * 65535).astype("<u2"), USHORT, "VEC4", True, 34962),
                    "JOINTS_0": f.add(best.astype("u1"), BYTE, "VEC4", target=34962),
                    "WEIGHTS_0": f.add(bits.astype("u1"), BYTE, "VEC4", True, 34962),
                },
                "indices": f.add(t.astype("<u2").ravel(), USHORT, "SCALAR", target=34963),
                "material": k,
            })
        meshes.append({"name": label, "primitives": primitives})
    joints = forward(joints)
    nodes = [{"name": m["name"], "mesh": k, "skin": 0} for k, m in enumerate(meshes)]
    first = len(nodes)
    bones, parents = [*bodies.BONES, "held"], [*bodies.PARENTS, bodies.bone("hand_r")]
    for k, b in enumerate(bones):
        up = parents[k]
        place = joints[k] - (joints[up] if up >= 0 else 0)
        node = {"name": b, "translation": place.tolist()}
        below = [first + i for i, q in enumerate(parents) if q == k]
        if below:
            node["children"] = below
        nodes.append(node)
    # How far they go in a cycle of both legs.
    nodes += [{"name": f"{label} stride", "translation": [0, 0, far]} for label, far in strides.items()]
    unbound = np.tile(np.eye(4), (len(joints), 1, 1))
    unbound[:, 3, :3] = -joints
    skin = {"inverseBindMatrices": f.add(unbound.astype("<f4").reshape(-1, 16), FLOAT, "MAT4"), "joints": list(range(first, first + len(joints))), "skeleton": first}
    animations = []
    for label, (seconds, turns, hips) in clips.items():
        times = f.add(np.linspace(0, seconds, len(turns)).astype("<f4"), FLOAT, "SCALAR", bounds=True)
        samplers = [{"input": times, "output": f.add(hips.astype("<f4"), FLOAT, "VEC3"), "interpolation": "LINEAR"}]
        channels = [{"sampler": 0, "target": {"node": first, "path": "translation"}}]
        for k in range(len(joints)):
            samplers.append({"input": times, "output": f.add(np.round(turns[:, k] * 32767).astype("<i2"), SHORT, "VEC4", True), "interpolation": "LINEAR"})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": first + k, "path": "rotation"}})
        animations.append({"name": label, "samplers": samplers, "channels": channels})
    root = [*range(first + 1), *range(first + len(joints), len(nodes))]
    save(path, f, {"scenes": [{"nodes": root}], "nodes": nodes, "meshes": meshes, "skins": [skin], "animations": animations})


def things(path, nets):
    """Nets without bones, each `(points, triangles, normals, colours)` by its name."""
    f = File()
    meshes = [{"name": name, "primitives": [{
        "attributes": {
            "POSITION": f.add(forward(p).astype("<f4"), FLOAT, "VEC3", target=34962, bounds=True),
            "NORMAL": f.add(forward(n).astype("<f4"), FLOAT, "VEC3", target=34962),
            "COLOR_0": f.add(np.round(np.clip(c, 0, 1) * 65535).astype("<u2"), USHORT, "VEC4", True, 34962),
        },
        "indices": f.add(t.astype("<u2").ravel(), USHORT, "SCALAR", target=34963),
        "material": 0,
    }]} for name, (p, t, n, c) in nets.items()]
    nodes = [{"name": m["name"], "mesh": k} for k, m in enumerate(meshes)]
    save(path, f, {"scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes})


def save(path, f, body):
    body = {
        "asset": {"version": "2.0", "generator": "Statecraft 2000 people"}, "scene": 0, **body,
        "materials": [{"name": c} for c in CLASSES], "accessors": f.accessors, "bufferViews": f.views, "buffers": [{"byteLength": len(f.blob)}],
    }
    text = json.dumps(body, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    blob = bytes(f.blob) + b"\0" * (-len(f.blob) % 4)
    size = 12 + 8 + len(text) + 8 + len(blob)
    path.write_bytes(b"glTF" + struct.pack("<II", 2, size) + struct.pack("<I", len(text)) + b"JSON" + text + struct.pack("<I", len(blob)) + b"BIN\0" + blob)


def nets(path):
    """The `levels` of a file that `write` made."""
    data = path.read_bytes()
    long = struct.unpack("<I", data[12:16])[0]
    head, blob = json.loads(data[20:20 + long]), data[28 + long:]
    kinds = {BYTE: ("u1", 255), SHORT: ("<i2", 32767), USHORT: ("<u2", 65535), FLOAT: ("<f4", 1)}
    parts = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}

    def read(i):
        a = head["accessors"][i]
        kind, most = kinds[a["componentType"]]
        v = np.frombuffer(blob, kind, a["count"] * parts[a["type"]], head["bufferViews"][a["bufferView"]]["byteOffset"]).reshape(a["count"], -1)
        return v / most if a.get("normalized") else v

    back = lambda v: np.column_stack([v[:, 0], -v[:, 2], v[:, 1]]).astype(float)
    out = []
    for mesh in head["meshes"]:
        level = []
        for q in mesh["primitives"]:
            at = {k: read(v) for k, v in q["attributes"].items()}
            w = np.zeros((len(at["POSITION"]), len(bodies.BONES)))
            for k in range(4):
                np.add.at(w, (np.arange(len(w)), at["JOINTS_0"][:, k].astype(int)), at["WEIGHTS_0"][:, k])
            level.append([CLASSES[q["material"]], back(at["POSITION"]), read(q["indices"]).astype(int).reshape(-1, 3), back(at["NORMAL"]), at["COLOR_0"], w])
        out.append(level)
    return out
