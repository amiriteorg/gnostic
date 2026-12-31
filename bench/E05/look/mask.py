"""How thick solder mask is on and beside copper. A wet coat of even thickness levels itself, then dries and sinks while it still flows a
little. The three numbers this needs are set on one published section and tried on three others; then it is worked out for our own
copper, and for the shortcut that packs/board/src/dress.rs takes. The output is mask.txt.

python3 mask.py > mask.txt        (about ten seconds)
"""
import concurrent.futures as cf

import numpy as np
from scipy.linalg import solve_banded
from scipy.optimize import least_squares

# Share of the wet coat that stays; surface tension times time over three times the viscosity, before drying and while drying, in um.
SOLIDS, WET, DRYING = 0.55, 10000.0, 10.0
COPPER, COAT = 35.0, 35.0


def flow(x, ground, h, time, shrink=1.0):
    """Thin film under surface tension: dh/dt = - d/dx( h^3 d3(h + ground)/dx3 ), lengths in um, both ends mirrored. While `shrink` is
    below 1 the film loses thickness evenly in time."""
    n, dx = len(x), x[1] - x[0]
    bend = lambda f: np.concatenate([[2 * (f[1] - f[0])], f[2:] - 2 * f[1:-1] + f[:-2], [2 * (f[-2] - f[-1])]]) / dx**2
    own, low, high = np.full(n, -2 / dx**2), np.full(n, 1 / dx**2), np.full(n, 1 / dx**2)
    low[0], high[0], high[-1], low[-1] = 0, 2 / dx**2, 0, 2 / dx**2
    room = np.ones(n)
    room[0] = room[-1] = 0.5
    i, right, left = np.arange(n), np.arange(n - 1), np.arange(1, n)
    k, t, dt = bend(ground), 0.0, time * 1e-9
    while t < time * (1 - 1e-12):
        dt = min(dt, time - t)
        eased = (0.5 * (h[1:] + h[:-1])) ** 3 * dt / dx**2
        mr, ml = np.append(eased, 0.0) / room, np.insert(eased, 0, 0.0) / room
        a = np.zeros((5, n))

        def add(off, value, rows):
            a[2 - off, rows + off] += value

        add(1, mr[right] * own[right + 1], right), add(0, mr[right] * low[right + 1], right)
        add(2, (mr[right] * high[right + 1])[:-1], right[:-1])
        add(0, -(mr + ml) * own, i), add(1, (-(mr + ml) * high)[:-1], i[:-1]), add(-1, (-(mr + ml) * low)[1:], i[1:])
        add(-1, ml[left] * own[left - 1], left), add(0, ml[left] * high[left - 1], left)
        add(-2, (ml[left] * low[left - 1])[1:], left[1:])
        a[2] += 1
        new = solve_banded((2, 2), a, h - (mr * (np.append(k[1:], 0) - k) - ml * (k - np.insert(k[:-1], 0, 0))))
        new *= (1 - (1 - shrink) * (t + dt) / time) / (1 - (1 - shrink) * t / time)
        change = np.abs(new - h).max() / h.max()
        if change > 0.05 and dt > time * 1e-12 or new.min() <= 0:
            dt *= 0.4
            continue
        h, t = new, t + dt
        dt *= 1.6 if change < 0.02 else 1.1
    return h


def ground(tracks, high, long=2400.0, dx=4.0, side=11.0):
    """Tracks as (middle, width) with sloped sides."""
    x = np.arange(int(long / dx) + 1) * dx
    out = np.zeros_like(x)
    for middle, wide in tracks:
        u = np.clip((abs(x - middle) - (wide / 2 - side / 2)) / side, 0, 1)
        out = np.maximum(out, high * (1 - (3 * u * u - 2 * u**3)))
    return x, out


def dry(x, under, coat):
    """The dry thickness everywhere, for a coat that alone would dry to `coat`."""
    wet = flow(x, under, np.full(len(x), coat / SOLIDS), WET)
    return flow(x, under, wet, DRYING, SOLIDS)


# --- published sections: width at half height, height, thickness beside the track, gap to the next one, on top, at the edge
SECTIONS = {
    "Grosshardt and others 2019, set on this one": (344, 80, 50.0, None, 14.7, 4.9),
    "Signal Integrity Journal 2018, tracks in a pair": (93, 48, 38.0, 260, 10.0, None),
    "Tang and others, IPC, table 1, first board": (141, 50.5, 42.9, None, 20.0, None),
    "Tang and others, IPC, table 1, second board": (138, 45.2, 68.3, None, 25.0, None),
}


def section(name):
    wide, high, beside, gap, _, _ = SECTIONS[name]
    # A gap is a mirror half way.
    long = 0.5 * (wide + gap) if gap else 1200.0
    x, under = ground([(0.0, wide)], high, long, 3.0, 12.0)
    coat = beside
    for _ in range(4):
        h = dry(x, under, coat)
        coat *= beside / (h[-1] if gap else np.interp(wide / 2 + 250, x, h))
    return h[0], h[x < wide / 2 + 6].min()


CASES = {"one of 150": [(1200, 150)], "one of 200": [(1200, 200)], "one of 300": [(1200, 300)], "one of 400": [(1200, 400)], "one of 500": [(1200, 500)],
         "one of 1200": [(1200, 1200)], "half a board": [(0, 2400)], "two of 200, 200 apart": [(1000, 200), (1400, 200)],
         "five of 200, 200 apart": [(400 + 400 * i, 200) for i in range(5)], "three of 500, 300 apart": [(400 + 800 * i, 500) for i in range(3)]}


def case(name):
    x, under = ground(CASES[name], COPPER)
    return x, under, dry(x, under, COAT)


def quick(x, under, width, sharper, step=40.0):
    """The program's shortcut: 1 - SOLIDS of the copper as it is, SOLIDS of it blurred by a bell curve whose own curvature is partly taken
    off again. Both are taken from values `step` apart, each a mean over three steps, with a smooth curve through them: so slanted edges
    show no steps."""
    n = len(x)
    k = 2 * np.pi * np.fft.fftfreq(2 * n - 2, x[1] - x[0])
    f = np.fft.fft(np.concatenate([under, under[-2:0:-1]]))
    bell = np.exp(-0.5 * (k * width) ** 2) * (1 + sharper * (k * width) ** 2)
    read = np.sinc(k * step / 2 / np.pi) ** 6
    return COAT + np.fft.ifft(f * read * ((1 - SOLIDS) + SOLIDS * bell)).real[:n] - under


def main():
    with cf.ProcessPoolExecutor(6) as pool:
        got = dict(zip(SECTIONS, pool.map(section, SECTIONS)))
        ours = dict(zip(CASES, pool.map(case, CASES)))
    print("# Published sections, um: on top of the track, at its edge")
    for name, (_, _, _, _, top, edge) in SECTIONS.items():
        a, b = got[name]
        print(f"{name:50s} measured {top:.1f}{f', {edge:.1f}' if edge else '':6s} worked out {a:.1f}, {b:.1f}   {100 * (a / top - 1):+.0f} %")
    fit = least_squares(lambda p: np.concatenate([quick(x, g, *p) - h for x, g, h in ours.values()]), (400.0, 0.5))
    print(f"\n# Our copper, {COPPER:.0f} um high, under a coat of {COAT:.0f} um. In brackets the shortcut: bell curve {fit.x[0]:.0f} um wide, {fit.x[1]:.3f} of its curvature off")
    print(f"{'tracks, um':26s}{'on the middle':>18s}{'8 um from the edge':>22s}{'most beside':>18s}{'off by':>10s}")
    for name, (x, g, h) in ours.items():
        q = quick(x, g, *fit.x)
        middle, wide = CASES[name][len(CASES[name]) // 2]
        i, e, off = np.argmin(abs(x - middle)), np.argmin(abs(x - (middle + wide / 2 - 8))), g < 0.01 * COPPER
        pair = lambda a, b: f"{a:.1f} ({b:.1f})"
        print(f"{name:26s}{pair(h[i], q[i]):>18s}{pair(h[e], q[e]):>22s}{pair(h[off].max(), q[off].max()):>18s}{np.sqrt(np.mean((h - q) ** 2)):>10.2f}")


if __name__ == "__main__":
    main()
