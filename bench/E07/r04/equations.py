"""The R04 fixtures from their equations alone, with SciPy's implicit Runge-Kutta solver.
Usage: equations.py OUTDIR. Shares no code and no file with gnostic or ngspice."""
import sys
import numpy as np
from scipy.integrate import solve_ivp
from scipy.special import log1p

K_Q = 8.617333262e-5
CELL, LINE, RAIL, DIE = 25e-15, 250e-15, 5e-15, 2e-9
N, FEED = 1.3, 0.05


def soft(u):
    return np.where(u > 40, u, log1p(np.exp(np.minimum(u, 40)))) ** 2


def nmos(g, d, s, th, beta, T):
    t = K_Q * T
    pinch = (g - (th - 1e-3 * (T - 300))) / N
    return 2 * N * beta * (300 / T) ** 1.5 * t * t * (soft((pinch - s) / 2 / t) - soft((pinch - d) / 2 / t))


def pmos(g, d, s, b, th, beta, T):
    return -nmos(b - g, b - d, b - s, th, beta, T)


def read(stored, T=300.0, mismatch=0.0, until=46e-9, rtol=1e-9):
    corners = np.array([0, .1, .3, .8, 6, 6.2, 32, 32.5, 33, 33.2, 33.5, 33.7, 46]) * 1e-9
    eq = lambda t: np.interp(t, [0, .1e-9, 33.5e-9, 33.7e-9], [2.5, 0, 0, 2.5])
    wl = lambda t: np.interp(t, [.3e-9, .8e-9, 32e-9, 32.5e-9], [0, 2.5, 2.5, 0])
    sen = lambda t: np.interp(t, [6e-9, 6.2e-9, 33e-9, 33.2e-9], [0, 1, 1, 0])

    def rate(t, y):
        die, san, sap, bl, blb, cell, _ = y
        e, w, s = eq(t), wl(t), sen(t)
        n = lambda g, d, x, th=.25, b=2e-4: nmos(g, d, x, th, b, T)
        a = n(w, bl, cell, .7, 3e-5)
        n1, n2 = n(blb, bl, san, .25, 1e-3), n(bl, blb, san, .25 + mismatch, 1e-3)
        p1, p2 = pmos(blb, bl, sap, die, .25, 5e-4, T), pmos(bl, blb, sap, die, .25, 5e-4, T)
        cross = n(e, bl, blb)
        down, up = n(s, san, 0, .25, 2e-3), pmos(1 - s, sap, die, die, .25, 2e-3, T)
        feed = (1 - die) / FEED
        return [(feed + up) / DIE,
                (n1 + n2 - down - n(e, san, .5)) / RAIL,
                (p1 + p2 - up - n(e, sap, .5)) / RAIL,
                (-a - n1 - p1 - cross - n(e, bl, .5)) / LINE,
                (-n2 - p2 + cross - n(e, blb, .5)) / LINE,
                a / CELL,
                feed]  # charge from the 1 V supply, so also its energy in joules

    y = np.array([1, .5, .5, .5, .5, stored, 0.0])
    ts, ys = [np.array([0.0])], [y[:, None]]
    for a, b in zip(corners, corners[1:]):
        if a >= until:
            break
        grid = np.arange(round(a * 1e12) + 5, round(b * 1e12) + 1, 5) * 1e-12
        # The charge column is tiny, so its own floor is tiny too.
        r = solve_ivp(rate, (a, b * (1 + 1e-15)), y, "Radau", grid, rtol=rtol, atol=[1e-10] * 6 + [1e-20])
        assert r.success, r.message
        y = r.y[:, -1]
        ts.append(r.t), ys.append(r.y)
    return np.concatenate(ts), np.concatenate(ys, 1)


def lost_below(mismatch, T):
    bad, good = 0.0, 1.0
    for _ in range(14):
        mid = (bad + good) / 2
        _, y = read(mid, T, mismatch, 14e-9, 1e-7)
        bad, good = (bad, mid) if y[3, -1] > y[4, -1] else (mid, good)
    return good


def line(load, t):
    """Reflections added up one by one: the source is matched, so only the first echo exists."""
    ramp = lambda t: np.clip(t / 10e-12, 0, 1)
    delay = 0.1 * np.sqrt(3) / 299792458
    gamma = 1.0 if np.isinf(load) else (load - 50) / (load + 50)
    return ramp(t) / 2 + gamma * ramp(t - 2 * delay) / 2, (1 + gamma) * ramp(t - delay) / 2


if __name__ == "__main__":
    out = sys.argv[1]
    t = np.arange(0, 1801) * 1e-12
    for name, load in [("matched", 50.0), ("open", np.inf), ("short", 0.0)]:
        np.savetxt(f"{out}/line-{name}.csv", np.c_[t, np.c_[line(load, t)]], "%.12e", ",", header="time_s,near_V,far_V", comments="")
    for name, v in [("one", 1.0), ("zero", 0.0)]:
        t, y = read(v)
        np.savetxt(f"{out}/bit-{name}.csv", np.c_[t, y[3], y[4], y[5], y[1], y[2], y[0], y[6]], "%.12e", ",",
                   header="time_s,BL_V,BLB_V,cell_V,SAN_V,SAP_V,vdd_V,supply_J", comments="")
    with open(f"{out}/lost-below.csv", "w") as f:
        f.write("mismatch_V,cell_V\n" + "".join(f"{m},{lost_below(m, 358.0):.9f}\n" for m in (0.0, 0.01)))
