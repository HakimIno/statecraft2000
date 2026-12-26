"""Everyone who walks the streets. The client picks colours for skin, hair, top
and trousers, so a design is a cut of clothes and a way to wear one's hair.
`start` begins a person by the measures of their body."""
import wardrobe as w


def student(start):
    """A young man in a hooded jumper with a backpack."""
    m = start(top=1.75, sex="man", thin=0.25, face={"oval": 0.5})
    s, z = m.s, m.fit.shoulder[2]
    w.head(m)
    w.fringe_hair(m)
    w.arms(m)
    w.shoes(m)
    t = w.trousers(m, "straight")
    top = w.top(m, 0.030, 1.97, (0.026, 0.012), 0.035, 0.010, over=[(t, 0.004)], thick=0.010, bend=1.2, stiff=18, rib=False)
    w.cuffs(m, top, 0.028, hem=True)
    w.hood(m)
    m.patch(top, w.strip(-0.115 * s, 0.115 * s, top.hem + 0.045 * s, top.hem + 0.170 * s), 0.004 * s, "top", 0xE2E2E2, 90)
    for x in (-0.030, 0.030):
        m.patch(top, w.strip((x - 0.003) * s, (x + 0.003) * s, z - 0.150 * s, z), 0.004 * s, "own", 0xE8E6E0, 22)
    w.backpack(m)
    return m


def clerk(start):
    """A man in a suit with a briefcase."""
    m = start(top=1.77, sex="man", face={"square": 0.3})
    s = m.s
    w.head(m)
    w.glasses(m)
    w.short_hair(m)
    w.arms(m, 1.88)
    w.shoes(m, 0x1D1715, 0x0F0D0C, "leather")
    t = w.trousers(m, "straight")
    low = m.fit.hip + 0.155 * s
    w.shirt(m, low, w.WHITE, 0x7A2530)
    top = w.top(m, 0.020, 1.93, (0.018, 0.015), 0.075, 0.012, open_=w.opening(m, low), waist=0.008, over=[(t, 0.005)], thick=0.010, bend=4.0, stiff=30, rib=False, hang_=0.05)
    w.lapels(m, top, low)
    w.front(m, top, top.hem, low, 0.0018, 0x111214)
    w.buttons(m, top, [(0.012 * s, low - 0.015 * s), (0.012 * s, low - 0.105 * s)])
    for x in (-0.135, 0.080):
        m.patch(top, w.strip(x * s, (x + 0.055) * s, m.fit.hip + 0.022 * s, m.fit.hip + 0.040 * s), 0.003 * s, "top", 0xBDBDBD, 16)
    w.briefcase(m)
    return m


def casual(start):
    """A man in a T-shirt and jeans."""
    m = start(top=1.74, sex="man", face={"smile": 0.5})
    w.head(m)
    w.short_hair(m, -1)
    w.arms(m, 0.45)
    w.shoes(m, 0x2C3038, 0xF4F2EC)
    t = w.trousers(m, "slim", low=0.086, turn_up=0x8FA3B8)
    w.top(m, 0.018, 0.62, (0.018, 0.030), 0.010, over=[(t, 0.004)])
    return m


def engineer(start):
    """A man in a shirt with its sleeves down, who reads a phone."""
    m = start(top=1.72, sex="man", stout=0.35, face={"round": 0.5})
    s = m.s
    w.head(m)
    w.glasses(m)
    w.fringe_hair(m)
    w.arms(m, 1.88)
    w.shoes(m, 0x4A3426, 0x1C1511, "leather")
    top = w.top(m, 0.014, 1.93, (0.016, 0.014), -0.060, 0.014, layer=1.5, thick=0.004, rib=False)
    w.trousers(m, "straight")
    w.tuck(m, top)
    w.belt(m)
    w.collar(m, "top", 0xEDEDED)
    w.cuffs(m, top, 0.022)
    w.front(m, top, top.hem, m.fit.neck[2] - 0.02 * s, 0.010, 0xE4E4E4, 0.0015, "top")
    w.buttons(m, top, [(0, m.fit.neck[2] - v * s) for v in (0.07, 0.16, 0.25, 0.34)], 0xF2F0EA, 0.0055)
    w.phone(m)
    return m


def puffer(start):
    """A man in a quilted jacket and a cap."""
    m = start(top=1.76, sex="man", face={"square": 0.3})
    s = m.s
    w.head(m)
    w.baseball_cap(m)
    w.arms(m)
    w.shoes(m, 0xC9C4B8, 0xF4F2EC)
    t = w.trousers(m, "slim", low=0.084)
    top = w.top(m, 0.040, 1.95, (0.034, 0.028), 0.020, 0.018, over=[(t, 0.008)], thick=0.024, bend=6.0, stiff=30, quilt=0.017, count=2300, rib=False)
    w.collar(m, "top", 0xD8D8D8, 0.058, 0.020, gap=0.22, spread_=0.15)
    w.front(m, top, top.hem, m.fit.neck[2], 0.005, 0x202226, 0.004)
    w.cuffs(m, top, 0.020, "own", 0x202226)
    return m


def builder(start):
    """Someone from a building site, in a helmet and a bright vest."""
    m = start(top=1.73, sex="man", stout=0.15, face={"square": 0.6, "broad-nose": 0.3})
    w.head(m)
    w.helmet(m)
    w.arms(m)
    w.shoes(m, 0x7A5632, 0x231A14, "leather")
    t = w.trousers(m, "straight")
    top = w.top(m, 0.020, 1.95, (0.018, 0.010), 0.010, over=[(t, 0.004)])
    w.cuffs(m, top, 0.022)
    w.vest(m, top)
    return m


def grandfather(start):
    """An old man in a cardigan and a flat cap."""
    m = start(top=1.66, sex="man", age=1.85, stout=0.25)
    s = m.s
    w.head(m, brows=0.0068)
    w.grey_crop(m)
    w.flat_cap(m)
    w.arms(m)
    w.shoes(m, 0x3A2A20, 0x17110E, "leather")
    t = w.trousers(m, "straight")
    low = m.fit.hip + 0.13 * s
    w.shirt(m, low, 0xE4DDCB)
    top = w.top(m, 0.024, 1.95, (0.020, 0.018), 0.045, 0.014, open_=w.opening(m, low, 0.22), over=[(t, 0.005)], thick=0.010, bend=1.0, rib=False)
    w.front(m, top, top.hem, low, 0.012, 0xD5D5D5, 0.003, "top")
    w.buttons(m, top, [(0.0, low - v * s) for v in (0.02, 0.08, 0.14)])
    w.cuffs(m, top, 0.026, hem=True)
    return m


def dress(start):
    """A woman in a summer dress with long hair and a small bag."""
    m = start(top=1.64, sex="woman", thin=0.35, face={"oval": 0.6, "narrow-chin": 0.4, "small-nose": 0.4, "smile": 0.5})
    s, fit = m.s, m.fit
    w.head(m, makeup=True, brows=0.0040)
    w.arms(m, 0.30)
    hem = m.body.joint("shin_l")[2] + 0.03 * s
    w.legs(m, hem + 0.09 * s)
    w.shoes(m, 0xB08D6A, 0x7A5C42, "flat")
    top = w.top(m, 0.008, 0.42, (0.014, 0.030), 0, 0.022, 0.030, flare=0.070, waves=9, deep=0.022, skirt=hem, count=2300, thick=0.004, waist=0.004, frames=44)
    w.long_hair(m)
    w.sash(m, top, fit.hip + 0.170 * s, 0xD5D5D5, "top", 0.013, knot=False)
    w.shoulder_bag(m)
    return m


def manager(start):
    """A woman in a blazer and a narrow skirt, on heels."""
    m = start(top=1.68, sex="woman", thin=0.2, pitch=0.26, sole=0.012, face={"oval": 0.5, "narrow-chin": 0.3, "small-nose": 0.3})
    s, fit = m.s, m.fit
    w.head(m, makeup=True, brows=0.0042)
    w.bun(m)
    w.arms(m, 1.88)
    hem = m.body.joint("shin_l")[2] + 0.015 * s
    w.legs(m, hem + 0.09 * s, 0x6E5A50)
    w.shoes(m, 0x201A1A, 0x141010, "heel")
    k = w.skirt(m, hem, -0.004, 0, 0.0, most=0.92, ease=0.004)
    low = fit.hip + 0.175 * s
    w.shirt(m, low)
    top = w.top(m, 0.016, 1.93, (0.014, 0.013), 0.030, 0.012, open_=w.opening(m, low, 0.27), waist=0.010, flare=0.010, over=[(k, 0.005)], thick=0.009, bend=4.0, stiff=30, rib=False, hang_=0.5)
    w.lapels(m, top, low, 0.27, 0.040)
    w.front(m, top, top.hem, low, 0.0018, 0x111214)
    w.buttons(m, top, [(0.010 * s, low - 0.016 * s)])
    w.tote(m, 0x5A3B2C, print_=0x3E281E)
    return m


def trench(start):
    """A woman in a long coat with a belt, and short hair."""
    m = start(top=1.65, sex="woman", face={"oval": 0.3, "small-nose": 0.3})
    s, fit = m.s, m.fit
    w.head(m, makeup=True, brows=0.0042)
    w.bob(m)
    w.arms(m)
    hem = m.body.joint("shin_l")[2] + 0.02 * s
    w.legs(m, hem + 0.09 * s, 0xFFFFFF, "bottom")
    w.shoes(m, 0x2A2220, 0x15110F, "boot")
    low = fit.shoulder[2] - 0.135 * s
    w.shirt(m, low, 0x3B3838, wide=0.40)
    top = w.top(m, 0.022, 1.95, (0.022, 0.022), 0, 0.014, open_=w.opening(m, low, 0.40), waist=0.012, flare=0.045, waves=7, deep=0.008, skirt=hem, most=0.88, count=2400, thick=0.012, bend=3.0, stiff=25, rib=False)
    w.lapels(m, top, low, 0.40, 0.046)
    waist = fit.hip + 0.165 * s
    w.sash(m, top, waist, 0xC6C6C6, "top", 0.019)
    w.front(m, top, hem, waist - 0.02 * s, 0.0020, 0x4A4038, at=0.040)
    w.buttons(m, top, [(x * s, low - 0.035 * s) for x in (-0.045, 0.045)] + [(x * s, waist - v * s) for x in (-0.048, 0.048) for v in (0.075, 0.165)], size=0.0090)
    return m


def jumper(start):
    """A young woman in a wide jumper and a pleated skirt, with a cloth bag."""
    m = start(top=1.62, sex="woman", thin=0.3, face={"round": 0.4, "small-nose": 0.5, "smile": 0.5})
    s = m.s
    w.head(m, brows=0.0044)
    w.arms(m)
    hem = m.body.joint("foot_l")[2] + 0.18 * s
    w.legs(m, hem + 0.09 * s, sock=hem - 0.03 * s)
    w.shoes(m)
    k = w.skirt(m, hem, 0.060, 16, 0.020, count=1700, most=0.92)
    top = w.top(m, 0.030, 1.95, (0.028, 0.012), -0.020, 0.014, over=[(k, 0.006)], thick=0.010, bend=1.0)
    w.long_hair(m, 0.13, fringe=True)
    w.cuffs(m, top, 0.030, hem=True)
    w.tote(m)
    return m


def runner(start):
    """A woman in sports clothes with a pony tail."""
    m = start(top=1.65, sex="woman", thin=0.2, face={"oval": 0.5})
    s = m.s
    w.head(m, brows=0.0044)
    w.ponytail(m)
    w.arms(m)
    w.legs(m, 0.30 * s, count=260, sock=0.125 * s)
    w.shoes(m, 0xE86F61, 0xF7F5F0)
    t = w.trousers(m, "skin", low=0.115)
    top = w.top(m, 0.010, 1.95, (0.008, 0.006), 0.000, 0.016, over=[(t, 0.004)], waist=0.004, hang_=0.5, thick=0.004)
    w.collar(m, "top", 0xE0E0E0, 0.032, 0.008, gap=0.12, spread_=0.1)
    w.front(m, top, m.fit.shoulder[2] - 0.12 * s, m.fit.neck[2], 0.0035, 0xE9E9E6)
    m.patch(t, w.side_stripe(m, 0.010), 0.0015, "own", 0xE9E9E6, 200)
    return m


def gardener(start):
    """A woman in wide trousers and a straw hat."""
    m = start(top=1.61, sex="woman", age=1.4, stout=0.15)
    w.head(m, brows=0.0044)
    w.bun(m)
    w.sun_hat(m)
    w.arms(m, 0.50)
    w.legs(m, 0.24, count=160)
    w.shoes(m, 0xD9C8A8, 0x8B6B49, "flat")
    top = w.top(m, 0.012, 0.66, (0.018, 0.030), -0.060, 0.004, layer=1.5, thick=0.004)
    w.trousers(m, "wide", low=0.060)
    w.tuck(m, top)
    w.belt(m, 0x7A5638, 0xC9B37A)
    return m


def grandmother(start):
    """An old woman with a permanent wave, in a quilted jacket."""
    m = start(top=1.55, sex="woman", age=1.9, stout=0.55, face={"round": 0.4, "smile": 0.5})
    s = m.s
    w.head(m, brows=0.0040)
    w.curls(m)
    w.arms(m)
    w.shoes(m, 0x4A3A44, 0x1E181C, "flat")
    t = w.trousers(m, "straight", low=0.040)
    top = w.top(m, 0.020, 1.95, (0.020, 0.018), 0.030, 0.014, over=[(t, 0.005)], thick=0.010, bend=2.0, quilt=0.006, count=2000, rib=False)
    w.collar(m, "top", 0xC8C8C8, 0.026, 0.010, gap=0.10, spread_=0.15)
    w.front(m, top, top.hem, m.fit.neck[2], 0.0018, 0x2A2320)
    w.buttons(m, top, [(0.0, m.fit.neck[2] - v * s) for v in (0.05, 0.13, 0.21, 0.29, 0.37)], 0xE9E2D0)
    w.tote(m, 0xB23A3A, print_=0xE9D9B0)
    return m


def schoolgirl(start):
    """A girl on her way to school."""
    m = start(top=1.24, sex="woman", age=0.0, head=1.0, face={"smile": 0.5})
    s = m.s
    w.head(m, brows=0.0040)
    w.pigtails(m)
    w.arms(m, 0.45)
    hem = m.body.joint("shin_l")[2] + 0.02 * s
    w.legs(m, hem + 0.09 * s, sock=m.body.joint("shin_l")[2] - 0.10 * s)
    w.shoes(m, 0x2A1F1E, 0x141010, "leather")
    top = w.top(m, 0.014, 0.62, (0.016, 0.026), -0.070, 0.014, colour=0xFFFFFF, layer=1.5, thick=0.004, rib=False)
    w.skirt(m, hem, 0.050, 14, 0.018, count=1200)
    w.tuck(m, top)
    w.collar(m, "own", w.WHITE, 0.030, 0.009, gap=0.5)
    w.backpack(m, 0xC23B3B, 0x7A2226, 0.98)
    return m


def schoolboy(start):
    """A boy in shorts with a cap and a satchel on his back."""
    m = start(top=1.27, sex="man", age=0.0, head=1.0, face={"round": 0.3, "smile": 0.5})
    s = m.s
    w.head(m, brows=0.0046)
    w.baseball_cap(m, 0xE8B62C)
    w.arms(m, 0.45)
    knee = m.body.joint("shin_l")[2]
    w.legs(m, knee + 0.115 * s, sock=m.body.joint("foot_l")[2] + 0.07 * s)
    w.shoes(m, 0xE9E7E1)
    t = w.trousers(m, "short", low=max(knee + 0.045 * s, 0.31), count=800)
    w.top(m, 0.018, 0.66, (0.018, 0.028), 0.010, over=[(t, 0.004)])
    w.backpack(m, 0x2B4C7E, 0x1A2C49, 0.98)
    return m


DESIGNS = [
    student, clerk, casual, engineer, puffer, builder, grandfather, dress, manager, trench, jumper, runner, gardener,
    grandmother, schoolgirl, schoolboy,
]
