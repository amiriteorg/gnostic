"""Colours of the metals of the look, from published optical constants.

Reflectance at normal incidence from 380 to 780 nm, through a thin oxide where one is named, weighed with the CIE 1931
observer (fit of Wyman, Sloan and Shirley, JCGT 2013) under an equal-energy lamp and turned into linear sRGB. The
renderer takes one n and k per channel: k is the published one at 630, 532 and 465 nm and n is chosen so that the
channel has the reflectance found here. The last column says how far that is off at 60 degrees.

For tin in visible light only the reflectance was measured, so n is chosen as 2.0 (evaporated tin has 2.16 at 730 nm) and k
follows. Any n from 1.6 to 2.4 with the k that belongs to it gives the same within 0.012 up to 60 degrees.

    .tools/venv/bin/python bench/E05/look/metals.py
"""
import pathlib
import re

import numpy as np

HERE = pathlib.Path(__file__).parent / "nk"
NM = np.arange(380.0, 781.0, 2.0)


def table(name):
    rows = [list(map(float, l.split())) for l in (HERE / f"{name}.yml").read_text().splitlines()
            if re.fullmatch(r"\s+[\d.]+ [\d.eE+-]+ [\d.eE+-]+", l)]
    t = np.array(sorted(rows))
    return lambda nm: np.interp(nm / 1000, t[:, 0], t[:, 1]) + 1j * np.interp(nm / 1000, t[:, 0], t[:, 2])


def curve(name, column=1):
    """Reflectance where only that was measured. Beyond the last wavelength it stays level."""
    t = np.array([list(map(float, l.split())) for l in (HERE / f"{name}.txt").read_text().splitlines() if l[:1].isdigit()])
    return np.interp(NM, t[:, 0], t[:, column] / 100)


def reflect(nm, metal, film=None, thick=0.0, cos=1.0):
    """Both polarisations, averaged: air, a film of `thick` nm, metal."""
    s2 = 1 - cos * cos
    layers = [np.ones_like(nm) + 0j] + ([film(nm)] if film else []) + [metal(nm)]
    c = [np.sqrt(1 - s2 / n**2 + 0j) for n in layers]
    total = 0
    for p in (0, 1):
        def r(a, b):
            x, y = (layers[a] * c[a], layers[b] * c[b]) if p == 0 else (layers[b] * c[a], layers[a] * c[b])
            return (x - y) / (x + y)
        if film:
            w = np.exp(4j * np.pi * layers[1] * thick * c[1] / nm)
            whole = (r(0, 1) + r(1, 2) * w) / (1 + r(0, 1) * r(1, 2) * w)
        else:
            whole = r(0, 1)
        total = total + 0.5 * abs(whole) ** 2
    return total


def srgb(r):
    g = lambda m, a, b: np.exp(-0.5 * ((NM - m) * np.where(NM < m, a, b)) ** 2)
    x = 0.362 * g(442.0, 0.0624, 0.0374) + 1.056 * g(599.8, 0.0264, 0.0323) - 0.065 * g(501.1, 0.0490, 0.0382)
    y = 0.821 * g(568.8, 0.0213, 0.0247) + 0.286 * g(530.9, 0.0613, 0.0322)
    z = 1.217 * g(437.0, 0.0845, 0.0278) + 0.681 * g(459.0, 0.0385, 0.0725)
    to = np.array([[3.2406, -1.5372, -0.4986], [-0.9689, 1.8758, 0.0415], [0.0557, -0.2040, 1.0570]])
    turn = lambda s: to @ np.array([(s * w).sum() for w in (x, y, z)])
    # A white face is white in the renderer, whatever the lamp.
    return turn(r) / turn(np.ones_like(NM))


def plain(n, k, cos):
    one = np.ones(1)
    return reflect(one, lambda _: one * (n + 1j * k), cos=cos)[0]


if __name__ == "__main__":
    au, cu, ni, sn = (table(n) for n in ("Au_nk_Johnson", "Cu_nk_Johnson", "Ni_nk_Johnson", "Sn_nk_Golovashkin-293K"))
    oxide = table("Cu2O_nk_Querry")
    rows = [("gold, 50 nm and more", au, None, 0), ("copper, bare", cu, None, 0), ("nickel", ni, None, 0),
            ("tin, evaporated, level below 730 nm", sn, None, 0)] + [(f"copper under {d} nm Cu2O", cu, oxide, d) for d in (5, 10, 15, 20, 30)]
    print(f"{'surface':38}{'linear sRGB':24}{'n':24}{'k':24}off at 60 deg")
    for name, metal, film, thick in rows:
        want = np.clip(srgb(reflect(NM, metal, film, thick)), 0.01, 0.985)
        slant = np.clip(srgb(reflect(NM, metal, film, thick, 0.5)), 0.01, 0.99)
        here = metal(np.array([630.0, 532.0, 465.0]))
        ns, used, off = [], [], []
        for w, m, s in zip(want, here, slant):
            # n^2 - 2 b n + 1 + k^2 = 0. Below the least reflectance of this k there is no n, and k gives way.
            b = (1 + w) / (1 - w)
            k = min(m.imag, 0.98 * np.sqrt(b * b - 1))
            root = np.sqrt(b * b - 1 - k * k)
            n = min((b - root, b + root), key=lambda n: abs(n - m.real))
            ns.append(n)
            used.append(k)
            off.append(plain(n, k, 0.5) - s)
        f = lambda v: " ".join(f"{x:.3f}" for x in v)
        print(f"{name:38}{f(want):24}{f(ns):24}{f(used):24}{f(off)}")
    copper = np.array([0.2126, 0.7152, 0.0722]) @ srgb(reflect(NM, cu, oxide, 10))
    for name, column in (("tin, freshly polished", 1), ("tin, one night later", 2)):
        want = srgb(curve("Sn_reflectance_Coblentz-1930", column))
        ks = np.sqrt((want * 9 - 1) / (1 - want))
        bright = np.array([0.2126, 0.7152, 0.0722]) @ want / copper
        print(f"{name:38}{f(want):24}{f([2.0] * 3):24}{f(ks):24}{bright:.2f} times as bright as copper under 10 nm Cu2O")
