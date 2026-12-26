"""What people hold while they work or drink. Each thing lies in the right hand at
zero and hangs on the bone `held`, which `motion.py` turns: a stick runs along Z, and
whoever holds it looks along -Y. In metres."""
import numpy as np

from flesh import linear

STRAW, WOOD, RED, STEEL, PAPER, LID, SLEEVE = 0xC7A35A, 0xB88A58, 0xB23A2E, 0x8B9095, 0xF2EEE6, 0x3A3532, 0x9A6B45


def rings(rows, colour, count=10, ends=True):
    """A net around the Z axis through ovals `(z, wide, deep)`."""
    a = np.arange(count) * 2 * np.pi / count
    points = np.concatenate([np.column_stack([x * np.cos(a), y * np.sin(a), np.full(count, z)]) for z, x, y in rows])
    tris = []
    for r in range(len(rows) - 1):
        for k in range(count):
            p, q = r * count + k, r * count + (k + 1) % count
            tris += [(p, q, q + count), (p, q + count, p + count)]
    if ends:
        for first, order in ((0, -1), ((len(rows) - 1) * count, 1)):
            tris += [(first, first + k, first + k + 1)[::order] for k in range(1, count - 1)]
    # Rows run upward, and every face has its own corners, so edges stay sharp.
    flat = points[np.array(tris)]
    normal = np.cross(flat[:, 1] - flat[:, 0], flat[:, 2] - flat[:, 0])
    normal /= np.linalg.norm(normal, axis=1)[:, None].clip(1e-12)
    normal = np.repeat(normal[:, None], 3, axis=1)
    side = np.abs(normal[..., 2]) < 0.9
    round_ = flat * [1, 1, 0]
    round_ = round_ / np.linalg.norm(round_, axis=2)[..., None].clip(1e-9)
    normal = np.where(side[..., None], round_, normal)
    corners = np.column_stack([flat.reshape(-1, 3), normal.reshape(-1, 3)])
    corners, index = np.unique(np.round(corners, 5), axis=0, return_inverse=True)
    colours = np.column_stack([np.tile(linear(colour), (len(corners), 1)), np.ones(len(corners))])
    return corners[:, :3], index.reshape(-1, 3), corners[:, 3:], colours


def moved(net, turned=None, by=(0, 0, 0)):
    p, t, n, c = net
    m = np.eye(3) if turned is None else np.array(turned, float)
    return p @ m.T + by, t, n @ m.T, c


def broom():
    """A stick with straw that spreads to the ground."""
    from motion import BROOM

    low = -BROOM
    return [
        rings([(low + 0.20, 0.0115, 0.0115), (0.36, 0.0115, 0.0115), (0.372, 0.007, 0.007)], WOOD, 7),
        rings([(low + 0.006, 0.150, 0.030), (low + 0.12, 0.118, 0.034), (low + 0.22, 0.050, 0.030), (low + 0.29, 0.020, 0.020)], STRAW, 12),
        rings([(low + 0.205, 0.066, 0.034), (low + 0.225, 0.054, 0.033)], RED, 12, False),
    ]


def hammer():
    ahead = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]])
    head = rings([(-0.052, 0.009, 0.014), (-0.015, 0.014, 0.014), (0.045, 0.014, 0.014), (0.050, 0.018, 0.018), (0.070, 0.018, 0.018)], STEEL, 8)
    return [rings([(-0.060, 0.015, 0.018), (0.020, 0.013, 0.016), (0.225, 0.010, 0.013)], WOOD, 7), moved(head, ahead, (0, 0, 0.225))]


def cup():
    """Of paper, with a lid and a sleeve against the heat."""
    return [
        rings([(-0.055, 0.029, 0.029), (0.052, 0.039, 0.039)], PAPER, 14),
        rings([(-0.028, 0.0325, 0.0325), (0.020, 0.0372, 0.0372)], SLEEVE, 14, False),
        rings([(0.050, 0.0410, 0.0410), (0.058, 0.0410, 0.0410), (0.062, 0.034, 0.034)], LID, 14),
    ]


THINGS = [broom, hammer, cup]


def joined(nets):
    starts = np.cumsum([0] + [len(q[0]) for q in nets])
    return tuple(np.concatenate([q[i] + (s if i == 1 else 0) for q, s in zip(nets, starts)]) for i in range(4))
