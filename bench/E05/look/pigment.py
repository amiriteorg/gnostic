"""The mask's colour once its thickness is known: the light its own pigment scatters back, the absorption that follows from 18 real boards,
the test on boards the fit has not seen, and what three colour channels get wrong at other thicknesses. Uses boards.json and the
formulas of boards.py; the output is pigment.txt.

python3 pigment.py > pigment.txt        (about ten seconds)
"""
import contextlib
import io

import numpy as np
from scipy.optimize import brentq, least_squares

with contextlib.redirect_stdout(io.StringIO()):
    import boards as b

THERE_AND_BACK = 2.1
# Mask on wide copper and beside it, in m (mask.py); laminate, what it loses where copper lies around, and how much copper lies around
# bare laminate on our own board on average, where any does (laminate.py and packs/board/src/dress.rs).
THICK, GLASS, UNDER, AROUND = (36e-6, 37e-6), np.array([0.386, 0.340, 0.140]), np.array([0.958, 0.929, 0.618]), 0.18
OUT = GLASS / (1 - GLASS * 0.5963) * (1 - UNDER * AROUND)
GLASS = OUT / (1 + OUT * 0.5963)
# What is taken: scattered back per mm at 550 nm, and the absorption per mm.
SCATTERED, ABSORBS = 0.8, np.array([34.5, 6.7, 16.9])
# Particles much smaller than a wavelength scatter with its fourth power: as red, green and blue see it, 1 at 550 nm.
LAW = b.RGB @ (550 / b.NM) ** 4


def film(below, veil, own, lamp=45):
    """As boards.coated, over a body that the pigment's own light is added to on the way: crates/reference/src/surface.rs."""
    return b.coated(below + own * (np.exp(THERE_AND_BACK * veil) - 1), 1.52, 0.03, veil, lamp)


def ours(absorbs, scattered, thick=THICK):
    own = scattered * LAW / absorbs
    return [np.array([film(x[i], absorbs[i] * 1e3 * t, own[i]) for i in range(3)]) for x, t in zip((b.COPPER, GLASS), thick)]


rms = lambda x: float(np.sqrt(np.mean(np.square(np.concatenate(x)))))
show = lambda v: " ".join(f"{x:.3f}" for x in v)

print("# Boards 53 and 3 show mask over copper, mask over laminate and bare laminate. Per wavelength one absorption has to explain both;")
print("# left over is light that the mask itself throws back. Its strength per mm at 550 nm, and the error (rms, 440 to 780 nm)")
GRID = np.exp(np.linspace(0, np.log(150), 60))
pick = np.arange(0, len(b.NM), 4)
TRY = (0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.3, 1.7, 2.2, 3.0)
print("strength                             ", " ".join(f"{s:6.1f}" for s in TRY))
for law, title in ((4, "small particles"), (0, "same for all colours")):
    for off, name in b.TREAT:
        for n in ("53", "3"):
            lam, cop, bare = [np.array(b.D[k][n]["spectrum"])[pick] - off * b.STRAY[pick] for k in ("laminate", "copper", "bare")]
            skin = lambda x: b.coated(x, 1.5, 0.22, 0, 45)
            under = [0.0 if skin(0) > v else brentq(lambda x: skin(x) - v, 0, 0.99) for v in bare]
            errors = []
            for s in TRY:
                worst = []
                for i, nm in enumerate(b.NM[pick]):
                    own = s * (550 / nm) ** law / GRID
                    worst.append(min((film(b.bright[pick[i]], a * 1e3 * THICK[0], o) - cop[i]) ** 2 + (film(under[i], a * 1e3 * THICK[1], o) - lam[i]) ** 2 for a, o in zip(GRID, own)))
                errors.append(np.sqrt(np.mean(np.array(worst)[b.NM[pick] > 440]) / 2))
            print(f"{title:20s} stray off: {name:4s} {n:>2s} ", " ".join(f"{e:6.4f}" for e in errors), f"  least at {TRY[int(np.argmin(errors))]}")

print("\n# Absorption per mm that follows from the boards the fit has seen, and the error on those and on the unseen ones", b.UNSEEN)
hold = {}
for off, name in b.TREAT:
    goal = [np.median(b.by_type(k, off), 0) for k in ("copper", "laminate")]
    print(f"stray off: {name:4s}                the boards themselves    copper {show(goal[0])}  laminate {show(goal[1])}  ratio {goal[0][1] / goal[1][1]:.2f}  hues {b.hue(goal[0]):.0f} {b.hue(goal[1]):.0f}")
    seen = [b.all_of(k, off, b.UNSEEN) for k in ("copper", "laminate")]
    for s in (0, 0.4, SCATTERED, 1.2, None):
        f = lambda x: np.concatenate([p - q for p, q in zip(ours(np.exp(x[:3]), x[3] if s is None else s), goal)])
        r = least_squares(f, [*np.log([40, 6, 10]), *([0.5] if s is None else [])])
        a, own = np.exp(r.x[:3]), r.x[3] if s is None else s
        m, track = ours(a, own), ours(a, own, (20.7e-6, 40e-6))[0]
        print(f"stray off: {name:4s} scatters {own:4.2f}{' free' if s is None else '     '} {a[0]:5.1f} {a[1]:4.1f} {a[2]:4.1f}   copper {show(m[0])}  laminate {show(m[1])}  ratio {m[0][1] / m[1][1]:.2f}"
              f"  hues {b.hue(m[0]):.0f} {b.hue(m[1]):.0f}, on a track of 0.2 mm {b.hue(track):.0f}  rms {rms([r.fun]):.4f}  unseen {rms([m[i] - v for i, t in enumerate(seen) for v in t.values()]):.4f}")
print(f"taken: scatters {SCATTERED}, absorbs {ABSORBS} per mm; a mask without end is {show(SCATTERED * LAW / ABSORBS)}")

print("\n# Every comparison with spectra: before (20 and 30 um, no light of its own), after. A miss lies outside the boards' range with and without stray light")
old, new = b.ours(*b.AFTER), ours(ABSORBS, SCATTERED)
for i, k in enumerate(("copper", "laminate")):
    both = [list(b.all_of(k, off).values()) for off in (0, 1)]
    for c, channel in enumerate(("red", "green", "blue")):
        b.row(f"mask over {k}, {channel}", [[v[c] for v in x] for x in both], old[i][c], new[i][c])
    b.row(f"mask over {k}, hue", [[b.hue(v) for v in x] for x in both], b.hue(old[i]), b.hue(new[i]), 0)
both = [[b.all_of("copper", off)[n][1] / v[1] for n, v in b.all_of("laminate", off).items() if str(n) in b.D["copper"]] for off in (0, 1)]
b.row("copper to laminate, green", both, old[0][1] / old[1][1], new[0][1] / new[1][1], 2)
wide = [b.coated(x, 1.5, 0.22, 0, 45) for x in (0.386, 0.340, 0.140)]
print("bare laminate over our plane:", show(wide), "| three boards:", "; ".join(show(v) for v in b.all_of("bare", 0).values()))

print("\n# Three channels in place of the spectrum: mask over copper, three absorptions that are right at 36 um. Error, CIEDE2000")
DEEP = (10, 14, 18, 21, 25, 30, 36, 45, 55)
print("thickness in um:   ", "  ".join(f"{d:4d}" for d in DEEP))
STEPS = np.exp(np.linspace(np.log(0.3), np.log(200), 400))
own_at = lambda nm, a: SCATTERED * (550 / nm) ** 4 / a
for n in (46, 53, 35, 14, 3):
    want = np.maximum(np.array(b.D["copper"][str(n)]["spectrum"]) - 0.5 * b.STRAY, 0.002)
    eats = np.array([STEPS[np.argmin([abs(film(b.bright[i], a * 0.036, own_at(b.NM[i], a)) - want[i]) for a in STEPS])] for i in range(len(b.NM))])
    spectrum = lambda d: np.array([film(b.bright[i], eats[i] * d * 1e-3, own_at(b.NM[i], eats[i])) for i in range(len(b.NM))])
    goal = np.maximum(b.RGB @ spectrum(36), 0.003)
    base = b.RGB @ b.bright
    fine = lambda c, a: film(base[c], a * 0.036, SCATTERED * LAW[c] / a)
    three = [STEPS[np.argmin([abs(fine(c, a) - goal[c]) for a in STEPS])] for c in range(3)]
    err = []
    for d in DEEP:
        x = np.array([film(base[c], three[c] * d * 1e-3, SCATTERED * LAW[c] / three[c]) for c in range(3)])
        err.append(b.apart(b.WHITE @ spectrum(d), b.BACK @ x))
    print(f"board {n:2d}            ", "  ".join(f"{e:4.1f}" for e in err))
every = [b.BACK @ v for v in b.by_type("copper", 0.5)]
pairs = [b.apart(x, y) for i, x in enumerate(every) for y in every[:i]]
print(f"for scale, two boards of different products: middle {np.median(pairs):.1f}, {min(pairs):.1f} to {max(pairs):.1f}")
