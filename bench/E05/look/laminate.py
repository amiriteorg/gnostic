"""Light in the laminate of a board: how bright it is where it lies bare, and how much it loses beside and between copper. Followed photon by
photon through a slab that scatters and absorbs, fitted to one photograph and then worked out for our own board. The results are
constants in crates/reference/src/surface.rs and packs/board/src/dress.rs; the output is laminate.txt.

python3 laminate.py > laminate.txt        (about a minute)
"""
import concurrent.futures as cf
import os

import numpy as np
from scipy.optimize import least_squares

INDEX = 1.55
PHOTONS = 40000


def through(c):
    """Share of light thrown back at the skin, coming from inside with this cosine."""
    s2 = INDEX**2 * (1 - c * c)
    t = np.sqrt(np.clip(1 - s2, 0, 1))
    a, b = (INDEX * c - t) / (INDEX * c + t), (c - INDEX * t) / (c + INDEX * t)
    return np.where(s2 >= 1, 1.0, 0.5 * (a * a + b * b))


def brightness(places, copper, scatter, absorb, under, plane, thick=1.6, edge=False, photons=PHOTONS, seed=1):
    """Lengths in mm. `copper(x)`: is there copper on the face; without a plane the lower face looks the same. `under`: what the
    copper's lower side throws back, evenly. `plane`: depth of a full plane, 0 for none. `edge`: the board ends at x = 0; what leaves
    there is given on its own, because nobody knows how much light that narrow side got.
    Even light comes in at a place. By reciprocity the share that leaves again, wherever it does, is the brightness there."""
    r = np.random.default_rng(seed)
    deep, total = plane or thick, scatter + absorb
    x = np.repeat(np.asarray(places, float), photons)
    n = len(x)
    z, got, sides = np.zeros(n), np.zeros(n), np.zeros(n)
    c = np.sqrt(r.random(n))
    ci = np.sqrt(1 - (1 - c * c) / INDEX**2)
    turn = 2 * np.pi * r.random(n)
    ux, uz = np.sqrt(1 - c * c) / INDEX * np.cos(turn), ci
    weight = np.where(r.random(n) < through(ci), 0.0, 1.0)
    left, at = -np.log(1 - r.random(n)) / total, np.arange(n)
    x, z, ux, uz, left, weight, at = (v[weight > 0] for v in (x, z, ux, uz, left, weight, at))
    while len(x):
        with np.errstate(divide="ignore"):
            to = np.where(uz > 0, (deep - z) / uz, np.where(uz < 0, -z / uz, np.inf))
            side = np.where(ux < 0, -x / ux, np.inf) if edge else np.inf
        go = np.minimum(np.minimum(left, to), side)
        free, ends = left <= go, (side <= go) & (side < left)
        x, z = np.where(ends, 0.0, x + ux * go), np.where(free | ends, z + uz * go, np.where(uz > 0, deep, 0.0))
        left = left - go
        # Those that reach the cut edge of the board turn back there or leave.
        stays = ends & (r.random(len(x)) < through(abs(ux)))
        ux[stays] *= -1
        np.add.at(sides, at[ends & ~stays], weight[ends & ~stays])
        weight[ends & ~stays] = 0
        # Those that end their way inside lose a share and scatter anew.
        k = free
        weight[k] *= scatter / total
        c, turn = 2 * r.random(k.sum()) - 1, 2 * np.pi * r.random(k.sum())
        ux[k], uz[k] = np.sqrt(1 - c * c) * np.cos(turn), c
        left[k] = -np.log(1 - r.random(k.sum())) / total
        # Those that reach a face.
        k = ~free & ~ends
        metal = k & np.where(uz > 0, plane > 0 or copper(x), copper(x))
        back = r.random(len(x)) < through(abs(uz))
        out = k & ~metal & ~back
        np.add.at(got, at[out & (uz < 0)], weight[out & (uz < 0)])
        weight[out] = 0
        uz[k & ~metal & back] *= -1
        lost = metal & (r.random(len(x)) > under)
        weight[lost] = 0
        m = metal & ~lost
        c, turn = np.sqrt(r.random(m.sum())), 2 * np.pi * r.random(m.sum())
        ux[m], uz[m] = np.sqrt(1 - c * c) * np.cos(turn), np.where(uz[m] > 0, -c, c)
        # The faint are thinned out: one in ten goes on, ten times as strong.
        k = (weight > 0) & (weight < 0.02)
        weight[k] = np.where(r.random(k.sum()) < 0.1, weight[k] * 10, 0)
        k = weight > 0
        x, z, ux, uz, left, weight, at = (v[k] for v in (x, z, ux, uz, left, weight, at))
    got, sides = (v.reshape(-1, photons).mean(1) for v in (got, sides))
    return (got, sides) if edge else got


# --- the photograph: D-Kuru, CrossFire contacts of a graphics card (photographs.md). Linear values; the paper behind the board is 0.70 in all
# three. A strip 0.9 mm wide between the board's edge and the first contact, at six places, and the gaps between contacts 0.72 mm wide.
STRIP = np.linspace(0.08, 0.84, 6)
SEEN = {"red": ([0.386, 0.386, 0.374, 0.361, 0.352, 0.323], 0.160), "green": ([0.301, 0.301, 0.292, 0.266, 0.250, 0.220], 0.108)}
beside = lambda x: (x >= 0.90) & (np.mod(x - 0.90, 1.0) < 0.72)
gaps = lambda x: np.mod(x, 1.0) >= 0.28

# --- what is taken: scattering and absorption per mm, and what the lower side of copper throws back
TAKEN = {"red": (3, 0.02, 0.3), "green": (2, 0.03, 0.3), "blue": (2, 2, 0.3)}
KEPT = 0.5963


def compare(name, v):
    face, side = brightness(STRIP, beside, *v, 0, edge=True)
    gap = brightness([0.14], gaps, *v, 0)[0]
    off = lambda q: np.log(np.append(face + q * side, [gap, gap]) / np.append(SEEN[name][0], [SEEN[name][1]] * 2))
    q = min(np.linspace(0, 1, 21), key=lambda q: off(q).std())
    e = off(q)
    return q, np.exp(e.mean()), e.std(), brightness([0], lambda x: x > 9e9, *v, 0)[0], brightness([0], lambda x: x > 9e9, *v, 0.2)[0]


# --- our board: a plane 0.2 mm below, brightness beside copper as a share of that of wide laminate
CASES = [("beside a wide edge", lambda x: x > 0, np.linspace(-1.2, -0.02, 12)),
         ("gap of 0.2", lambda x: (x < 0) | (x > 0.2), np.linspace(0.02, 0.18, 5)),
         ("gap of 0.3", lambda x: (x < 0) | (x > 0.3), np.linspace(0.03, 0.27, 5)),
         ("gap of 0.6", lambda x: (x < 0) | (x > 0.6), np.linspace(0.05, 0.55, 6)),
         ("track of 0.2", lambda x: (x > 0) & (x < 0.2), np.linspace(-0.8, -0.02, 9)),
         ("track of 0.4", lambda x: (x > 0) & (x < 0.4), np.linspace(-0.8, -0.02, 9)),
         ("our contacts, 0.3 of 0.8 free", lambda x: np.mod(x, 0.8) > 0.3, np.linspace(0.03, 0.27, 5))]
STEP = 0.01
X = np.arange(-5, 5 + STEP / 2, STEP)


def around(copper, w):
    """Share of copper as wandering light meets it, u - w² u'' = copper, read as the program does from values 0.08 mm apart."""
    t = np.arange(-3, 3 + STEP / 2, STEP)
    k = np.exp(-abs(t) / w)
    u = np.convolve(np.pad(copper(X) * 1.0, len(t) // 2, "edge"), k / k.sum(), "valid")
    box = np.ones(8) / 8
    return np.convolve(np.pad(u, (11, 10), "edge"), np.convolve(np.convolve(box, box), box), "valid")


def main():
    with cf.ProcessPoolExecutor(min(6, os.cpu_count() or 1)) as pool:
        tries = [(n, (s, a, u)) for n in SEEN for s in (1.5, 2, 3, 4, 6) for a in (0.01, 0.02, 0.03, 0.06, 0.1) for u in (0.15, 0.3, 0.5)]
        fits = list(pool.map(compare, *zip(*tries)))
        jobs = {(n, i): pool.submit(ask, n, i) for n in TAKEN for i in range(len(CASES) + 1)}
        got = {k: j.result() for k, j in jobs.items()}
    print("# The photograph: scattering, absorption per mm, copper's lower side; light on the board's cut side; the lamp this needs, 1 is the paper; spread of the error; wide laminate; over a plane")
    for name in SEEN:
        rows = sorted(((e + 0.5 * abs(np.log(k)), v, q, k, e, w, p) for (n, v), (q, k, e, w, p) in zip(tries, fits) if n == name), key=lambda r: r[0])
        for _, v, q, k, e, w, p in rows[:6]:
            print(f"{name:6s} {v[0]:4.1f} {v[1]:5.2f} {v[2]:5.2f}   cut side gets {q:.2f}  lamp {k:.2f}  error {e:.3f}  wide {w:.3f}  over a plane {p:.3f}, {p / w:.2f} of it")
    print("blue cannot be fitted: the camera's blue on so yellow a material is mostly crosstalk. Its values are chosen so that wide laminate has 0.05 to 0.06")
    wide = {n: got[n, len(CASES)][0] for n in TAKEN}
    # The light that leaves, turned into the colour below the skin of the renderer's coated matter, whose skin lets 0.383 of it out.
    out = {n: w / 0.383 for n, w in wide.items()}
    print("\n# Our board, plane 0.2 mm below")
    print("wide laminate:", ", ".join(f"{n} {w:.3f}" for n, w in wide.items()), "| as a colour below the skin:", " ".join(f"{o / (1 + o * KEPT):.3f}" for o in out.values()))

    def miss(p, full=False):
        rows = [[(1 - p[1 + k] * np.interp(at, X, around(c, p[0])) - got[n, i] / wide[n]) * (0.5 if n == "blue" else 1)
                 for i, (_, c, at) in enumerate(CASES)] for k, n in enumerate(TAKEN)]
        return rows if full else np.concatenate([e for r in rows for e in r])

    fit = least_squares(miss, (0.2, 0.9, 0.85, 0.7))
    print(f"one length for all three: {fit.x[0]:.3f} mm; lost where copper lies all around: {fit.x[1]:.3f} {fit.x[2]:.3f} {fit.x[3]:.3f}")
    for k, n in enumerate(TAKEN):
        rows = miss(fit.x, True)[k]
        print(f"{n:6s}", "; ".join(f"{c[0]} {got[n, i].mean() / wide[n]:.2f}, off by {np.sqrt(np.mean(rows[i] ** 2)) / (0.5 if n == 'blue' else 1):.3f}" for i, c in enumerate(CASES)))


def ask(name, i):
    if i == len(CASES):
        return brightness([0], lambda x: x > 9e9, *TAKEN[name], 0.2, photons=4 * PHOTONS)
    return brightness(CASES[i][2], CASES[i][1], *TAKEN[name], 0.2)


if __name__ == "__main__":
    main()
