"""Everyone who walks the streets. The client picks colours for skin, hair, top
and trousers, so a design is a cut of clothes and a way to wear one's hair.
`start` begins a person in detail or for the distance."""
import wardrobe as w
from flesh import Figure


def student(start):
    """A young man in a hooded jumper with a backpack."""
    m = start(Figure(1.75, "man"))
    b, s, z = m.body, m.body.scale, m.body.shoulder[2]
    w.head(m)
    w.fringe_hair(m)
    w.hands(m)
    w.trousers(m, "straight")
    w.top(m, 0.024, 1.98, 0.075, 0.018, arm=(0.024, 0.024, 0.023, 0.022, 0.020), flare=-0.004, creases=0.004, extra=(w.hood(b),))
    low = m.top.low
    w.patch(m, w.strip(-0.105 * s, 0.105 * s, low + 0.050 * s, low + 0.170 * s), 0.009, "top", 0xDDDDDD, 80)
    for x in (-0.026, 0.026):
        w.patch(m, w.strip((x - 0.0035) * s, (x + 0.0035) * s, z - 0.160 * s, z - 0.030 * s), 0.008, "own", 0xE8E6E0, 16, size=0.0035)
    w.shoes(m)
    w.backpack(m)
    return m


def clerk(start):
    """A man in a suit with a briefcase."""
    m = start(Figure(1.77, "man"))
    b, s = m.body, m.body.scale
    w.head(m, glasses=True)
    w.short_hair(m)
    w.hands(m)
    w.trousers(m, "straight")
    low = b.hip[2] + 0.175 * s
    w.shirt_front(m, w.WHITE, 0x7A2530, low)
    w.top(m, 0.025, 1.97, 0.115, 0.018, arm=(0.020, 0.019, 0.017, 0.016, 0.016), creases=0.0018, open_=w.opening(b, low), hold=0.006, flare=0.006)
    w.lapels(m, low)
    w.front(m, m.top.low + 0.004, low, 0.0022, 0x111214)
    for x in (-0.125, 0.072):
        w.patch(m, w.strip(x * s, (x + 0.053) * s, b.hip[2] + 0.018 * s, b.hip[2] + 0.034 * s), 0.008, "top", 0xBDBDBD, 14)
    w.shoes(m, 0x1D1715, 0x0F0D0C, "leather")
    w.briefcase(m)
    return m


def casual(start):
    """A man in a T-shirt and jeans."""
    m = start(Figure(1.74, "man"))
    w.head(m)
    w.short_hair(m, -1)
    w.hands(m)
    w.bare_arms(m)
    w.trousers(m, "slim", cuffs=0x8FA3B8)
    w.top(m, 0.017, 0.62, 0.060, 0.016, arm=(0.018, 0.024, 0.026, 0.03, 0.03), creases=0.003)
    w.shoes(m, 0x2C3038, 0xF4F2EC)
    return m


def engineer(start):
    """A man in a shirt with its sleeves down, who reads a phone."""
    m = start(Figure(1.72, "man", stout=0.014))
    b, s = m.body, m.body.scale
    w.head(m, glasses=True)
    w.fringe_hair(m)
    w.hands(m)
    w.trousers(m, "straight")
    w.belt(m)
    w.top(m, 0.012, 1.97, -0.098, 0.012, arm=(0.017, 0.018, 0.017, 0.016, 0.012), creases=0.003)
    w.collar(m, "top", 0xEDEDED, 0.036, 0.010, gap=0.45)
    w.front(m, m.top.low + 0.01, b.shoulder[2] + 0.02 * s, 0.009, 0xD9D9D9, finish="top")
    w.shoes(m, 0x4A3426, 0x1C1511, "leather")
    w.phone(m)
    return m


def puffer(start):
    """A man in a quilted jacket and a cap."""
    m = start(Figure(1.76, "man"))
    b, s = m.body, m.body.scale
    w.head(m)
    w.baseball_cap(m)
    w.hands(m)
    w.trousers(m, "slim")
    w.top(m, 0.034, 1.95, 0.055, 0.012, arm=(0.030, 0.032, 0.030, 0.028, 0.022), creases=0.0, quilt=0.0085, count=1250, far=250)
    w.collar(m, "top", 0xD8D8D8, 0.062, 0.022, gap=0.22, count=160)
    w.front(m, m.top.low + 0.01, b.shoulder[2] + 0.01 * s, 0.005, 0x202226, 0.012)
    w.shoes(m, 0xC9C4B8, 0xF4F2EC)
    return m


def builder(start):
    """Someone from a building site, in a helmet and a bright vest."""
    m = start(Figure(1.73, "man", stout=0.006))
    w.head(m)
    w.helmet(m)
    w.hands(m)
    w.trousers(m, "straight")
    w.top(m, 0.016, 1.97, 0.050, 0.016, arm=(0.018, 0.019, 0.018, 0.017, 0.013), creases=0.004)
    w.vest(m)
    w.shoes(m, 0x7A5632, 0x231A14, "leather")
    return m


def grandfather(start):
    """An old man in a cardigan and a flat cap."""
    m = start(Figure(1.66, "man", stout=0.026))
    b, s = m.body, m.body.scale
    w.head(m)
    w.grey_crop(m)
    w.flat_cap(m)
    w.hands(m)
    w.trousers(m, "straight")
    low = b.hip[2] + 0.10 * s
    w.shirt_front(m, 0xE4DDCB, low=low)
    w.top(m, 0.024, 1.96, 0.080, 0.018, arm=(0.020, 0.021, 0.020, 0.018, 0.014), creases=0.003, open_=w.opening(b, low, 0.20))
    w.buttons(m, [(0.0, low - v * s) for v in (0.02, 0.08, 0.14)])
    w.shoes(m, 0x3A2A20, 0x17110E, "leather")
    return m


def dress(start):
    """A woman in a summer dress with long hair and a small bag."""
    m = start(Figure(1.64, "woman"))
    b, s = m.body, m.body.scale
    w.head(m, makeup=True)
    w.long_hair(m)
    w.hands(m)
    w.bare_arms(m)
    hem = b.knee[2] + 0.02 * s
    w.bare_legs(m, hem + 0.16 * s)
    skirt = w.skirt(m, hem, 0.080, 0, 0.12, wave=0.009, wear=False)
    w.top(m, 0.009, 0.42, -0.06, 0.018, arm=(0.014, 0.022, 0.026, 0.03, 0.03), creases=0.0015, collar_drop=0.055, count=860, far=260, skirt=(skirt, hem))
    w.sash(m, b.hip[2] + 0.155 * s, 0xD5D5D5, "top", 0.014, knot=False)
    w.shoes(m, 0xB08D6A, 0x7A5C42, "flat")
    w.shoulder_bag(m)
    return m


def manager(start):
    """A woman in a blazer and a narrow skirt, on heels."""
    m = start(Figure(1.66, "woman"))
    b, s = m.body, m.body.scale
    w.head(m, makeup=True)
    w.bun(m)
    w.hands(m)
    hem = b.knee[2] + 0.015 * s
    w.bare_legs(m, hem + 0.14 * s, 0x6E5A50)
    w.skirt(m, hem, -0.022, 0, 0.12, wave=0.0, grow=0.012, most=0.5)
    low = b.hip[2] + 0.165 * s
    w.shirt_front(m, w.WHITE, low=low)
    w.top(m, 0.021, 1.93, 0.045, 0.018, arm=(0.017, 0.016, 0.015, 0.014, 0.013), creases=0.0016, open_=w.opening(b, low, 0.26), hold=0.006, flare=0.010)
    w.lapels(m, low, 0.26, 0.042)
    w.buttons(m, [(0.0, low - 0.016 * s)])
    w.shoes(m, 0x201A1A, 0x141010, "heel")
    w.tote(m, 0x5A3B2C, print_=0x3E281E)
    return m


def trench(start):
    """A woman in a long coat with a belt, and short hair."""
    m = start(Figure(1.65, "woman"))
    b, s = m.body, m.body.scale
    w.head(m, makeup=True)
    w.bob(m)
    w.hands(m)
    hem = b.knee[2] + 0.055 * s
    w.bare_legs(m, hem + 0.16 * s, finish="bottom", grow=0.008 * s)
    low = b.shoulder[2] - 0.145 * s
    w.shirt_front(m, 0x3B3838, low=low)
    skirt = w.skirt(m, hem, 0.045, 0, 0.12, grow=0.026, wave=0.006, wear=False)
    w.top(m, 0.024, 1.95, -0.05, 0.020, arm=(0.022, 0.022, 0.020, 0.020, 0.020), creases=0.002, open_=w.opening(b, low, 0.40), hold=0.010, count=900, far=270, skirt=(skirt, hem), most=0.5)
    w.lapels(m, low, 0.40, 0.050)
    waist = b.hip[2] + 0.155 * s
    w.sash(m, waist, 0xC6C6C6, "top", 0.019)
    w.front(m, hem + 0.01, waist - 0.02 * s, 0.0022, 0x4A4038, 0.007)
    w.buttons(m, [(x * s, low - v * s) for x in (-0.050, 0.050) for v in (0.035,)] + [(x * s, waist - v * s) for x in (-0.052, 0.052) for v in (0.075, 0.165)], size=0.0095)
    w.shoes(m, 0x2A2220, 0x15110F, "boot")
    return m


def jumper(start):
    """A young woman in a wide jumper and a pleated skirt, with a cloth bag."""
    m = start(Figure(1.62, "woman"))
    b, s = m.body, m.body.scale
    w.head(m)
    w.long_hair(m, 0.13, fringe=True)
    w.hands(m)
    hem = b.ankle[2] + 0.17 * s
    w.bare_legs(m, hem + 0.16 * s, 0xF2F0EA, finish="own", grow=0.003 * s)
    w.skirt(m, hem, 0.075, 22, 0.10, wave=0.006, count=760)
    w.top(m, 0.026, 1.93, 0.030, 0.020, arm=(0.026, 0.028, 0.028, 0.030, 0.016), flare=-0.006, creases=0.004)
    w.collar(m, "top", 0xE2E2E2, 0.030, 0.016, gap=0.0, count=110)
    w.shoes(m)
    w.tote(m)
    return m


def runner(start):
    """A woman in sports clothes with a pony tail."""
    m = start(Figure(1.65, "woman"))
    b, s = m.body, m.body.scale
    w.head(m)
    w.ponytail(m)
    w.hands(m)
    w.trousers(m, "skin", low=0.095)
    w.top(m, 0.012, 1.92, 0.030, 0.012, arm=(0.010, 0.010, 0.009, 0.008, 0.007), creases=0.0015)
    w.collar(m, "top", 0xE0E0E0, 0.036, 0.010, gap=0.12, count=110)
    w.front(m, b.shoulder[2] - 0.16 * s, b.shoulder[2] + 0.03 * s, 0.004, 0xE9E9E6)
    w.shoes(m, 0xE86F61, 0xF7F5F0)
    return m


def gardener(start):
    """A woman in wide trousers and a straw hat."""
    m = start(Figure(1.61, "woman"))
    b, s = m.body, m.body.scale
    w.head(m)
    w.bun(m)
    w.sun_hat(m)
    w.hands(m)
    w.bare_arms(m)
    w.trousers(m, "wide", low=0.075)
    w.belt(m, 0x7A5638, 0xC9B37A)
    w.top(m, 0.010, 0.70, -0.098, 0.014, arm=(0.018, 0.026, 0.028, 0.03, 0.03), creases=0.003, collar_drop=0.035)
    w.shoes(m, 0xD9C8A8, 0x8B6B49, "flat")
    return m


def grandmother(start):
    """An old woman with a permanent wave, in a quilted waistcoat."""
    m = start(Figure(1.55, "woman", stout=0.034, bust=0.7))
    b, s = m.body, m.body.scale
    w.head(m)
    w.curls(m)
    w.hands(m)
    w.trousers(m, "straight", low=0.05)
    w.top(m, 0.020, 1.95, 0.070, 0.016, arm=(0.020, 0.021, 0.020, 0.018, 0.014), creases=0.0, quilt=0.0035, count=760)
    w.collar(m, "top", 0xC8C8C8, 0.030, 0.012, gap=0.10, count=190)
    w.buttons(m, [(0.0, b.shoulder[2] - v * s) for v in (0.06, 0.14, 0.22, 0.30, 0.38)], 0xE9E2D0)
    w.shoes(m, 0x4A3A44, 0x1E181C, "flat")
    w.tote(m, 0xB23A3A, print_=0xE9D9B0)
    return m


def schoolgirl(start):
    """A girl on her way to school."""
    m = start(Figure(1.24, "child"))
    b, s = m.body, m.body.scale
    w.head(m)
    w.pigtails(m)
    w.hands(m)
    w.bare_arms(m)
    hem = b.knee[2] + 0.045 * s
    w.bare_legs(m, hem + 0.12 * s)
    w.bare_legs(m, b.knee[2] - 0.09 * s, 0xF4F2EC, "own", 0.006 * s, 190, 48)
    w.skirt(m, hem, 0.050, 18, 0.07, wave=0.004, count=520)
    w.top(m, 0.012, 0.66, -0.045, 0.012, arm=(0.014, 0.019, 0.022, 0.02, 0.02), colour=0xFFFFFF, creases=0.002)
    w.collar(m, "own", w.WHITE, 0.030, 0.010, gap=0.6, count=100)
    w.shoes(m, 0x2A1F1E, 0x141010, "leather")
    w.backpack(m, 0xC23B3B, 0x7A2226, 0.98)
    return m


def schoolboy(start):
    """A boy in shorts with a cap and a satchel on his back."""
    m = start(Figure(1.27, "child"))
    b, s = m.body, m.body.scale
    w.head(m)
    w.baseball_cap(m, 0xE8B62C)
    w.hands(m)
    w.bare_arms(m)
    w.bare_legs(m, b.knee[2] + 0.16 * s)
    w.bare_legs(m, b.ankle[2] + 0.07 * s, 0xF4F2EC, "own", 0.006 * s, 130, 36)
    w.shorts(m)
    w.top(m, 0.015, 0.68, 0.050, 0.012, arm=(0.016, 0.022, 0.024, 0.02, 0.02), creases=0.003)
    w.shoes(m, 0xE9E7E1)
    w.backpack(m, 0x2B4C7E, 0x1A2C49, 0.98)
    return m


DESIGNS = [
    student, clerk, casual, engineer, puffer, builder, grandfather, dress, manager, trench, jumper, runner, gardener,
    grandmother, schoolgirl, schoolboy,
]
