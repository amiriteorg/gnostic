"""Quasi-static field of a bare microstrip cross-section, by finite volumes on a graded grid. Independent of gnostic.
Usage: section.py [WIDTH_MM GAP_MM EPSILON]. Without arguments: the test line of the board, and the same line over the slot."""
import sys
import numpy as np
import scipy.sparse as sp
from scipy.sparse.linalg import spsolve

EPS0, C0 = 8.8541878188e-12, 299792458.0


def edges(points, fine, far, ratio=1.15):
    """Fine steps between the named points, growing steps outside them."""
    out = [points[0]]
    for a, b in zip(points, points[1:]):
        n = max(int(np.ceil((b - a) / fine)), 2)
        out += list(a + (b - a) * np.arange(1, n + 1) / n)
    h = fine
    while out[-1] < far:
        h *= ratio
        out.append(out[-1] + h)
    return np.array(out)


def charge(w, h, t, er, n):
    x = edges([0, w / 2, w / 2 + 2 * h], h / n, 30 * h)          # half the section, mirrored at x = 0
    y = edges([0, h, h + t, h + t + h], h / n, 30 * h)
    X, Y = len(x), len(y)
    v = np.full((X, Y), np.nan)
    v[:, 0] = v[-1, :] = v[:, -1] = 0
    v[np.ix_(x <= w / 2 + 1e-12, (y >= h - 1e-12) & (y <= h + t + 1e-12))] = 1
    eps = np.where((y[1:] + y[:-1]) / 2 < h, er, 1.0)              # by cell row
    dx, dy = np.diff(x), np.diff(y)
    pad = lambda d: np.r_[0, d, 0]
    px, py = pad(dx), pad(dy)
    pe = np.r_[eps[0], eps, eps[-1]]
    half_y = (py[:-1] * pe[:-1] + py[1:] * pe[1:]) / 2            # permittivity times height of the dual face
    gx = half_y[None, :] / dx[:, None]
    gy = ((px[:-1] + px[1:]) / 2)[:, None] * eps[None, :] / dy[None, :]
    idx = np.arange(X * Y).reshape(X, Y)
    a = np.r_[idx[:-1].ravel(), idx[:, :-1].ravel()]
    b = np.r_[idx[1:].ravel(), idx[:, 1:].ravel()]
    g = np.r_[gx.ravel(), gy.ravel()]
    L = sp.coo_matrix((np.r_[g, g, -g, -g], (np.r_[a, b, a, b], np.r_[a, b, b, a])), (X * Y, X * Y)).tocsr()
    free = np.isnan(v.ravel())
    u = v.ravel().copy()
    u[free] = spsolve(L[free][:, free], -L[free][:, ~free] @ u[~free])
    return 2 * EPS0 * u @ (L @ u)                                  # energy at 1 V gives the capacitance


def line(w, h, er, n=16, t=0.035):
    c, c0 = charge(w, h, t, er, n), charge(w, h, t, 1.0, n)
    return 1 / (C0 * np.sqrt(c * c0)), c / c0, c * 1e12


if __name__ == "__main__":
    # The corners of the strip make the error fall in step with the grid, so two grids give the limit.
    cases = [("over the return plane", 0.374, 0.2, 4.08), ("over the slot", 0.374, 1.47, 4.08)]
    if len(sys.argv) > 3:
        cases = [("asked for", *map(float, sys.argv[1:4]))]
    for name, w, h, er in cases:
        found = [line(w, h, er, n) for n in (16, 32, 64)]
        for n, (ohm, eps, _) in zip((16, 32, 64), found):
            print(f"{name}, {n} cells in the gap: {ohm:.3f} ohm, permittivity {eps:.4f}")
        ohm, eps = (2 * found[-1][k] - found[-2][k] for k in (0, 1))
        print(f"{name}, limit: {ohm:.2f} ohm, permittivity {eps:.3f}, {np.sqrt(eps) / C0 * 1e11:.2f} ps per 100 mm")
