"""Our mask, moulding compound and gold against 18 real boards; the fit of the mask and its test on boards it has not seen;
what a screen cannot show and what three channels get wrong. Everything from boards.json; the output is boards.txt.

python3 boards.py > boards.txt
"""
import json
import os

import numpy as np
from scipy.optimize import least_squares

D = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "boards.json")))
NM, STRAY = np.array(D["nanometres"]), np.array(D["stray"])
# Boards of one product count as one. The fit has not seen the others; 47 is the same product as 49 and is left out of the test.
TYPES = {46: "A", 44: "A", 1: "B", 3: "B", 8: "B", 35: "C", 14: "D", 53: "E", 49: "F"}
UNSEEN = [11, 12, 21, 48, 52]
TREAT = [(1.0, "all"), (0.5, "half"), (0.0, "none")]


# --- colour, as in metals.py: Wyman, Sloan and Shirley 2013, white is light of equal energy ---
def bell(nm, m, a, b):
    return np.exp(-0.5 * ((nm - m) * np.where(nm < m, a, b)) ** 2)


XYZ = np.stack([
    0.362 * bell(NM, 442.0, 0.0624, 0.0374) + 1.056 * bell(NM, 599.8, 0.0264, 0.0323) - 0.065 * bell(NM, 501.1, 0.0490, 0.0382),
    0.821 * bell(NM, 568.8, 0.0213, 0.0247) + 0.286 * bell(NM, 530.9, 0.0613, 0.0322),
    1.217 * bell(NM, 437.0, 0.0845, 0.0278) + 0.681 * bell(NM, 459.0, 0.0385, 0.0725)]) * np.gradient(NM)
TO = np.array([[3.2406, -1.5372, -0.4986], [-0.9689, 1.8758, 0.0415], [0.0557, -0.2040, 1.0570]])
RGB = TO @ XYZ
RGB /= RGB.sum(1, keepdims=True)
WHITE = XYZ / XYZ.sum(1, keepdims=True)
BACK = np.linalg.inv(TO / TO.sum(1, keepdims=True))


def colour(kind, n, off):
    return RGB @ (np.array(D[kind][str(n)]["spectrum"]) - off * STRAY)


def all_of(kind, off, only=None):
    return {int(n): colour(kind, n, off) for n in D[kind] if only is None or int(n) in only}


def by_type(kind, off):
    t = {}
    for n, v in all_of(kind, off, TYPES).items():
        t.setdefault(TYPES[n], []).append(v)
    return [np.mean(v, 0) for v in t.values()]


def hue(c):
    r, g, b = c
    return 120 + 60 * (b - r) / (g - min(r, b)) if g >= b else 240 - 60 * (g - r) / (b - r)


# --- our own formula: crates/reference/src/matter.rs, seen from straight above ---
def clear(c, n):
    s2 = (1 - c * c) / n / n
    if s2 >= 1:
        return 1.0, 0.0
    t = np.sqrt(1 - s2)
    s, p = (c - n * t) / (c + n * t), (n * c - t) / (n * c + t)
    return 0.5 * (s * s + p * p), t


def metal(c, e, k):
    c2, s2 = c * c, 1 - c * c
    t0 = e * e - k * k - s2
    ab = np.sqrt(t0 * t0 + 4 * e * e * k * k)
    t1, t2 = ab + c2, 2 * c * np.sqrt(max(0.5 * (ab + t0), 0))
    s = (t1 - t2) / (t1 + t2)
    t3, t4 = c2 * ab + s2 * s2, t2 * s2
    return 0.5 * (s + s * (t3 - t4) / (t3 + t4))


MU = (np.arange(1000) + 0.5) / 1000
INSIDE = {n: np.array([clear(c, 1 / n)[0] for c in MU]) for n in (1.5, 1.52)}


def coated(body, n, rough, veil, lamp):
    c, half = np.cos(np.radians(lamp)), np.cos(np.radians(lamp / 2))
    (a, p), (b, q), a2 = clear(c, n), clear(1.0, n), rough * rough
    d = a2 / np.pi / (half * half * (a2 - 1) + 1) ** 2
    skin = np.pi * d / (1 + 0.5 * (np.sqrt(1 + a2 * (1 - c * c) / c / c) - 1)) / (4 * c) * clear(half, n)[0]
    kept = (INSIDE[n] * np.exp(-2 * veil / MU) * 2 * MU).mean()
    return skin + (1 - a) * (1 - b) * body * np.exp(-veil * (1 / p + 1 / q)) / (n * n * (1 - body * kept))


COPPER = np.array([metal(1.0, e, k) for e, k in zip([0.418, 1.776, 1.708], [3.373, 2.596, 1.775])])
GLASS = np.array([0.40, 0.345, 0.20])
THICK = 20e-6, 30e-6


def ours(absorb, left, lamp=45):
    """Mask over copper that keeps this share of its light, and over laminate."""
    return [np.array([coated(b[i], 1.52, 0.03, absorb[i] * t, lamp) for i in range(3)]) for b, t in zip((left * COPPER, GLASS), THICK)]


def fit(off, left=None, goal=None):
    goal = goal or [np.median(by_type(k, off), 0) for k in ("copper", "laminate")]
    miss = lambda x: np.concatenate([a - b for a, b in zip(ours(np.exp(x[:3]), x[3] if left is None else left), goal)])
    r = least_squares(miss, [*np.log([5e4, 8e3, 1.5e4]), 0.9], bounds=([*[np.log(3e2)] * 3, 0.3], [*[np.log(3e5)] * 3, 1.0]))
    return np.exp(r.x[:3]), (r.x[3] if left is None else left), np.sqrt(np.mean(r.fun**2))


rms = lambda a: float(np.sqrt(np.mean(np.square(a))))
show = lambda v: " ".join(f"{x:.3f}" for x in v)
BEFORE, AFTER = ([60e3, 10.5e3, 25e3], 0.78), ([57.3e3, 8.5e3, 14.2e3], 1.0)
three = fit(0.5, 0.78)[:2]

print("# The fit. Absorption per mm in red, green, blue; share of light that rough copper keeps; error on the boards it saw")
for off, name in TREAT:
    for left in (0.78, None):
        a, p, e = fit(off, left)
        c, l = ours(a, p)
        print(f"stray light off: {name:5s} copper keeps {p:.2f}{' (held)' if left else ' (free)'}  {a[0] / 1e3:5.1f} {a[1] / 1e3:5.1f} {a[2] / 1e3:5.1f}"
              f"   copper {show(c)}  laminate {show(l)}  ratio {c[1] / l[1]:.2f}  hues {hue(c):.0f} {hue(l):.0f}  rms {e:.4f}")
    c, l = [np.median(by_type(k, off), 0) for k in ("copper", "laminate")]
    print(f"    the boards themselves:                                      copper {show(c)}  laminate {show(l)}  ratio {c[1] / l[1]:.2f}  hues {hue(c):.0f} {hue(l):.0f}")
print("copper that keeps 0.78 under a mask that absorbs nothing:", show(ours([1, 1, 1], 0.78)[0]))

print("\n# The test. Error (rms over red, green, blue) on boards the fit has not seen:", UNSEEN)
for off, name in TREAT:
    c, l = all_of("copper", off, UNSEEN), all_of("laminate", off, UNSEEN)
    for title, (a, p) in (("before", BEFORE), ("three values, half off", three), ("four values, half off, used", AFTER), ("four values, own treatment", fit(off)[:2])):
        m = ours(a, p)
        ec, el = [m[0] - v for v in c.values()], [m[1] - v for v in l.values()]
        print(f"stray light off: {name:5s} {title:28s} copper {rms(ec):.4f} ({len(ec)})  laminate {rms(el):.4f} ({len(el)})  all {rms(ec + el):.4f}")
print("each of them, with half of the stray light off:")
for i, k in enumerate(("copper", "laminate")):
    print(f"  mask over {k:9s} ours before {show(ours(*BEFORE)[i])}, now {show(ours(*AFTER)[i])}; boards", "; ".join(f"{n}: {show(v)}" for n, v in all_of(k, 0.5, UNSEEN).items()))
spread = [[v - np.median(by_type(k, 0.5), 0) for v in by_type(k, 0.5)] for k in ("copper", "laminate")]
print(f"spread of the seen boards about their own middle: copper {rms(spread[0]):.4f}  laminate {rms(spread[1]):.4f}")

print("\n# Every kind of board left out of the fit once and then used as the test (done after the test above, because that one rests on few boards)")
KINDS = {**TYPES, 47: "F", 11: "G", 12: "H", 21: "I", 48: "J", 52: "K"}


def kinds(kind, off):
    t = {}
    for n, v in all_of(kind, off, KINDS).items():
        t.setdefault(KINDS[n], []).append(v)
    return {k: np.mean(v, 0) for k, v in t.items()}


for off, name in TREAT:
    old, new, line = [], [], []
    have = [kinds(k, off) for k in ("copper", "laminate")]
    for out in sorted(set(KINDS.values())):
        m = ours(*fit(off, None, [np.median([v for k, v in h.items() if k != out], 0) for h in have])[:2])
        for i, h in enumerate(have):
            if out in h:
                old.append(ours(*BEFORE)[i] - h[out])
                new.append(m[i] - h[out])
                line.append(f"{out}{'cl'[i]} {rms(old[-1]):.3f}>{rms(new[-1]):.3f}")
    won = sum(rms(x) > rms(y) for x, y in zip(old, new))
    print(f"stray light off: {name:5s} error before {rms(old):.4f}, fitted without the board {rms(new):.4f}; smaller in {won} of {len(old)} places:", ", ".join(line))

print("\n# Every comparison with spectra. A miss lies outside the boards' range with and without stray light")


def row(name, boards, before, after, d=3):
    word = lambda x: {2: "fits", 1: "fits one of the two", 0: "MISS"}[sum(min(b) <= x <= max(b) for b in boards)]
    span = lambda b: f"{min(b):.{d}f} to {max(b):.{d}f}, middle {np.median(b):.{d}f}"
    print(f"{name:38s} as read {span(boards[0]):34s} subtracted {span(boards[1]):34s} n {len(boards[0]):2d}  before {before:.{d}f} {word(before):20s} after {after:.{d}f} {word(after)}")


b, a = ours(*BEFORE), ours(*AFTER)
for i, k in enumerate(("copper", "laminate")):
    both = [list(all_of(k, off).values()) for off in (0, 1)]
    for c, channel in enumerate(("red", "green", "blue")):
        row(f"mask over {k}, {channel}", [[v[c] for v in x] for x in both], b[i][c], a[i][c])
    row(f"mask over {k}, hue", [[hue(v) for v in x] for x in both], hue(b[i]), hue(a[i]), 0)
both = [[all_of("copper", off)[n][1] / v[1] for n, v in all_of("laminate", off).items() if str(n) in D["copper"]] for off in (0, 1)]
row("copper to laminate, green", both, b[0][1] / b[1][1], a[0][1] / a[1][1], 2)
for lamp in (30, 45):
    for c, channel in enumerate(("red", "green", "blue")):
        row(f"compound, {channel}, lamp at {lamp}", [[v[c] for v in all_of("compound", off).values()] for off in (0, 1)],
            coated([0.0075, 0.0072, 0.007][c], 1.5, 0.42, 0, lamp), coated(0.092, 1.5, 0.42, 0, lamp))
gold = [metal(np.cos(np.radians(22.5)), e, k) for e, k in zip([0.048, 0.475, 1.747], [3.403, 2.231, 1.831])]
for c, channel in ((1, "green"), (2, "blue")):
    both = [[v[c] / v[0] for v in all_of("gold", off).values()] for off in (0, 1)]
    row(f"gold, {channel} to red", both, gold[c] / gold[0], gold[c] / gold[0], 2)
bare = [coated(x, 1.5, 0.22, 0, 45) for x in GLASS]
print("bare laminate, three boards, too few for a verdict:", "; ".join(show(v) for v in all_of("bare", 0).values()), "| ours", show(bare))
lows, highs = [[f([v[c] for v in all_of("compound", off).values()]) for off in (0, 1)] for f in (min, max) for c in range(3)][:3], \
              [[max(v[c] for v in all_of("compound", off).values()) for off in (0, 1)] for c in range(3)]
grid = np.linspace(0, 0.3, 3001)
for c, channel in enumerate(("red", "green", "blue")):
    fits = [x for x in grid if all(max(lows[c]) <= coated(x, 1.5, 0.42, 0, lamp) <= min(highs[c]) for lamp in (30, 45))]
    print(f"compound, {channel}: below its skin it may reflect {fits[0]:.3f} to {fits[-1]:.3f}; taken 0.092")
grey = [(v[2] - v[1]) / ((v - w)[2] - (v - w)[1]) for v, w in zip(all_of("compound", 0).values(), all_of("compound", 1).values())]
print(f"share of the stray light to take off so that the compound turns out neutral grey: middle board {np.median(grey):.2f}, {min(grey):.2f} to {max(grey):.2f}")


# --- what a screen cannot show, what three channels get wrong ---
def lab(x):
    f = np.where(x > 216 / 24389, np.cbrt(np.maximum(x, 0)), (24389 / 27 * x + 16) / 116)
    return 116 * f[1] - 16, 500 * (f[0] - f[1]), 200 * (f[1] - f[2])


def apart(x, y):
    """CIEDE2000 between two XYZ, white is (1, 1, 1). About 1 is just visible side by side."""
    (l1, a1, b1), (l2, a2, b2) = lab(x), lab(y)
    m = 0.5 * (np.hypot(a1, b1) + np.hypot(a2, b2))
    g = 1 + 0.5 * (1 - np.sqrt(m**7 / (m**7 + 25.0**7)))
    c1, c2 = np.hypot(g * a1, b1), np.hypot(g * a2, b2)
    h1, h2 = np.degrees(np.arctan2(b1, g * a1)) % 360, np.degrees(np.arctan2(b2, g * a2)) % 360
    turn = (h2 - h1 + 180) % 360 - 180
    l, c, h = (l1 + l2) / 2, (c1 + c2) / 2, (h1 + turn / 2) % 360
    dh = 2 * np.sqrt(c1 * c2) * np.sin(np.radians(turn / 2))
    cos = lambda k, o: np.cos(np.radians(k * h + o))
    t = 1 - 0.17 * cos(1, -30) + 0.24 * cos(2, 0) + 0.32 * cos(3, 6) - 0.20 * cos(4, -63)
    sl, sc, sh = 1 + 0.015 * (l - 50) ** 2 / np.sqrt(20 + (l - 50) ** 2), 1 + 0.045 * c, 1 + 0.015 * c * t
    rt = -2 * np.sqrt(c**7 / (c**7 + 25.0**7)) * np.sin(np.radians(60 * np.exp(-(((h - 275) / 25) ** 2))))
    x, y, z = (l2 - l1) / sl, (c2 - c1) / sc, dh / sh
    return float(np.sqrt(x * x + y * y + z * z + rt * y * z))


print("\n# Green that an sRGB screen cannot show: linear red below zero. Error of the nearest colour it can show, CIEDE2000")
out = set()
for off, name in TREAT:
    for k in ("copper", "laminate"):
        for n, v in all_of(k, off).items():
            if v.min() < 0:
                out.add(n)
                print(f"stray light off: {name:5s} board {n:2d} over {k:8s} {show(v)}  error {apart(BACK @ v, BACK @ np.clip(v, 0, None)):.1f}")
print("boards:", sorted(out), "of", len(set(D["copper"]) | set(D["laminate"])))

print("\n# Three channels in place of the spectrum: mask over copper, three absorptions that are right at 20 um. Error, CIEDE2000")
ev = [(1.64, 0.22, 4.665), (1.76, 0.21, 4.205), (1.88, 0.24, 3.747), (2.01, 0.30, 3.396), (2.14, 0.70, 2.982), (2.26, 1.02, 2.703), (2.38, 1.18, 2.608),
      (2.50, 1.25, 2.483), (2.63, 1.25, 2.397), (2.75, 1.24, 2.397), (2.88, 1.25, 2.305), (3.00, 1.28, 2.207), (3.12, 1.32, 2.116)]
at, r = zip(*sorted((1239.84 / e, metal(1.0, n, k)) for e, n, k in ev))
bright = np.interp(NM, at, r)
under = 0.867 * bright / (2.31 * (1 - 0.6 * bright))
DEEP = (5, 10, 15, 20, 30, 40, 60)
print("thickness in um:   ", "  ".join(f"{d:4d}" for d in DEEP))
for n in (46, 53, 35, 14, 3):
    seen = np.maximum(np.array(D["copper"][str(n)]["spectrum"]) - 0.5 * STRAY, 0.002)
    eats = np.clip(np.log(under / seen) / (2.1 * 20e-6), 0, None)
    base = RGB @ under
    three_ = np.log(base / np.maximum(RGB @ (under * np.exp(-eats * 2.1 * 20e-6)), 1e-4)) / (2.1 * 20e-6)
    err = [apart(WHITE @ (under * np.exp(-eats * 2.1 * d * 1e-6)), BACK @ (base * np.exp(-three_ * 2.1 * d * 1e-6))) for d in DEEP]
    print(f"board {n:2d}            ", "  ".join(f"{e:4.1f}" for e in err))
every = [BACK @ v for v in by_type("copper", 0.5)]
pairs = [apart(x, y) for i, x in enumerate(every) for y in every[:i]]
print(f"for scale, two boards of different products: middle {np.median(pairs):.1f}, {min(pairs):.1f} to {max(pairs):.1f}")
