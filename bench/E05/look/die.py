"""What light does on the bare die: colours of thin films, from the wavelengths up.

The plain part of the die is 1800 nm of silicon oxide on silicon, worked out with the formula for one film. The memory
array has parts far smaller than a wavelength and only a few tens of nanometres apart, so Maxwell's equations are solved
there over one cell of the layout, repeated without end (rigorous coupled waves, Moharam and Gaylord 1995). Both give
a reflectance for every wavelength, angle and polarisation. The colour is that of the reflected daylight (CIE D65,
CIE 1931 observer in the fit of Wyman, Sloan and Shirley 2013) in linear sRGB, where a perfect mirror is white.

    .tools/venv/bin/python bench/E05/look/die.py            the tables for the renderer: packs/board/src/die.json
    .tools/venv/bin/python bench/E05/look/die.py check      the same solver on cases with known answers
"""
import json
import multiprocessing
import os
import pathlib
import re
import sys

os.environ.setdefault("OMP_NUM_THREADS", "1")
os.environ.setdefault("VECLIB_MAXIMUM_THREADS", "1")
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
NM = np.arange(380.0, 781.0, 10.0)
# Relative power of CIE standard illuminant D65 (CIE 15), every 10 nm from 380 to 780.
D65 = np.array([
    49.9755, 54.6482, 82.7549, 91.486, 93.4318, 86.6823, 104.865, 117.008, 117.812, 114.861, 115.923, 108.811,
    109.354, 107.802, 104.79, 107.689, 104.405, 104.046, 100.0, 96.3342, 95.788, 88.6856, 90.0062, 89.5991, 87.6987,
    83.2886, 83.6992, 80.0268, 80.2146, 82.2778, 78.2842, 69.7213, 71.6091, 74.349, 61.604, 69.8856, 75.087, 63.5927,
    46.4182, 66.8054, 63.3828])


def table(name):
    rows = [list(map(float, l.split())) for l in (HERE / "nk" / f"{name}.yml").read_text().splitlines()
            if re.fullmatch(r"\s+[\d.eE+-]+(\s+[\d.eE+-]+){2}\s*", l)]
    t = np.array(sorted(rows))
    return lambda nm: np.interp(nm / 1000, t[:, 0], t[:, 1]) + 1j * np.interp(nm / 1000, t[:, 0], t[:, 2])


def silica(nm):
    """Malitson 1965."""
    w2 = (np.asarray(nm, float) / 1000) ** 2
    c = [(0.6961663, 0.0684043), (0.4079426, 0.1162414), (0.8974794, 9.896161)]
    return np.sqrt(1 + sum(a * w2 / (w2 - b * b) for a, b in c)) + 0j


SILICON, NITRIDE, TUNGSTEN = table("Si_nk_Green-2008"), table("TiN_nk_Pfluger"), table("W_nk_Werner")
ZIRCONIA = lambda nm: 2.15 + 0j  # chosen: 6 nm of it matter little


def film(nm, thick, cos, over=silica, under=SILICON):
    """Reflectance of one film for light across and along the plane of incidence."""
    n = [1.0 + 0j, over(nm), under(nm)]
    c = [np.sqrt(1 - (1 - cos * cos) / m**2 + 0j) for m in n]
    out = []
    for p in (0, 1):
        def r(a, b):
            x, y = (n[a] * c[a], n[b] * c[b]) if p == 0 else (n[b] * c[a], n[a] * c[b])
            return (x - y) / (x + y)
        w = np.exp(4j * np.pi * n[1] * thick * c[1] / nm)
        out.append(abs((r(0, 1) + r(1, 2) * w) / (1 + r(0, 1) * r(1, 2) * w)) ** 2)
    return np.array(out)


def colour(r):
    """Linear sRGB of daylight reflected with `r` at the wavelengths NM."""
    g = lambda m, a, b: np.exp(-0.5 * ((NM - m) * np.where(NM < m, a, b)) ** 2)
    x = 0.362 * g(442.0, 0.0624, 0.0374) + 1.056 * g(599.8, 0.0264, 0.0323) - 0.065 * g(501.1, 0.0490, 0.0382)
    y = 0.821 * g(568.8, 0.0213, 0.0247) + 0.286 * g(530.9, 0.0613, 0.0322)
    z = 1.217 * g(437.0, 0.0845, 0.0278) + 0.681 * g(459.0, 0.0385, 0.0725)
    to = np.array([[3.2406, -1.5372, -0.4986], [-0.9689, 1.8758, 0.0415], [0.0557, -0.2040, 1.0570]])
    turn = lambda s: to @ np.array([(s * D65 * w).sum() for w in (x, y, z)])
    return turn(np.asarray(r)) / turn(np.ones_like(NM))


# --- Maxwell's equations over one cell -------------------------------------------------------------------------------
PITCH = (300.0, 140.0)


def shapes():
    """Layers of the array from the top of the oxide down, in the layout's nanometres: thickness and shapes."""
    s = json.loads((ROOT / "fixtures/board-read-01/die-stack.json").read_text())
    import klayout.db as kdb
    layout = kdb.Layout()
    layout.read(str(ROOT / "fixtures/board-read-01/die.gds"))
    cell = layout.cell("CELL")
    parts = []
    for l in s["layers"]:
        if l["bottom"] < 0:
            continue
        box = next(cell.shapes(layout.layer(*l["layer"])).each()).bbox()
        b = [v * layout.dbu * 1000 for v in (box.left, box.bottom, box.right, box.top)]
        parts.append((l["name"], l["material"], b, l["bottom"], l["top"]))
    cuts = sorted({s["front"]} | {z for p in parts for z in p[3:]}, reverse=True)
    out = []
    for top, bottom in zip(cuts, cuts[1:]):
        out.append((top - bottom, [p[:3] for p in parts if p[3] <= bottom and p[4] >= top]))
    return out


MATERIALS = {"tungsten": TUNGSTEN, "titanium nitride": NITRIDE, "zirconium dioxide": ZIRCONIA,
             "silicon dioxide": silica}
ROUND = ("plate", "dielectric", "storage rod")


def fourier(parts, nm, orders):
    """Permittivity of a layer as a matrix between the orders."""
    kx, ky = [2 * np.pi * (a[:, None] - a[None, :]) / p for a, p in zip(orders, PITCH)]
    host = silica(nm) ** 2
    out = host * np.eye(len(orders[0]), dtype=complex)
    area = PITCH[0] * PITCH[1]
    q = np.hypot(kx, ky)
    # Tubes lie in one another: draw them from the outside in, each over the last.
    under = host
    for name, material, (x0, y0, x1, y1) in sorted(parts, key=lambda p: ROUND.index(p[0]) if p[0] in ROUND else 9):
        eps = MATERIALS[material](nm) ** 2
        cx, cy = 0.5 * (x0 + x1), 0.5 * (y0 + y1)
        if name in ROUND:
            from scipy.special import j1
            r = 0.5 * (x1 - x0)
            t = np.where(q * r > 1e-9, 2 * j1(q * r) / np.where(q * r > 1e-9, q * r, 1), 1) * np.pi * r * r
            step, under = eps - under, eps
        else:
            t = (x1 - x0) * np.sinc(kx * (x1 - x0) / 2 / np.pi) * (y1 - y0) * np.sinc(ky * (y1 - y0) / 2 / np.pi)
            step = eps - host
        out += step * t / area * np.exp(-1j * (kx * cx + ky * cy))
    return out


def solve(layers, nm, cos, phi, under=SILICON, n=(4, 2)):
    """Share of the light that goes in the direction of the mirror, for both polarisations. `n`: orders each way."""
    k0 = 2 * np.pi / nm
    a, b = [m.ravel() for m in np.meshgrid(np.arange(-n[0], n[0] + 1), np.arange(-n[1], n[1] + 1), indexing="ij")]
    sin = np.sqrt(1 - cos * cos)
    # Exactly level light makes two waves alike, which the solver cannot tell apart.
    sin = max(sin, 1e-4)
    # Nor may an order run exactly along the surface, which divides by nothing.
    sin *= 1 + 3e-7
    kx = sin * np.cos(phi) + a * nm / PITCH[0]
    ky = sin * np.sin(phi) + b * nm / PITCH[1]
    m = len(a)
    one, zero = np.eye(m), np.zeros((m, m))
    Kx, Ky = np.diag(kx), np.diag(ky)

    def modes(E):
        inner = np.linalg.inv(E)
        P = np.block([[Kx @ inner @ Ky, one - Kx @ inner @ Kx], [Ky @ inner @ Ky - one, -Ky @ inner @ Kx]])
        Q = np.block([[Kx @ Ky, E - Kx @ Kx], [Ky @ Ky - E, -Ky @ Kx]])
        l2, W = np.linalg.eig(P @ Q)
        l = np.sqrt(l2 + 0j)
        # Waves that fade, or travel onward: e^(-l z) with i k for a wave exp(i k z) has the sign of -i.
        l = np.where((l.real < -1e-12) | ((abs(l.real) <= 1e-12) & (l.imag > 0)), -l, l)
        return W, Q @ W / l, l

    def even(eps):
        """Modes of a layer without structure, each polarisation on its own."""
        kz = np.sqrt(eps - kx**2 - ky**2 + 0j)
        kz = np.where(kz.imag < 0, -kz, kz)
        Q = np.block([[Kx @ Ky, eps * one - Kx @ Kx], [Ky @ Ky - eps * one, -Ky @ Kx]])
        l = np.concatenate([-1j * kz] * 2)
        return np.eye(2 * m, dtype=complex), Q / l, l

    W0, V0, l0 = even(1.0 + 0j)
    I = np.eye(2 * m)
    # From the substrate upwards: the reflection matrix seen from a thin gap of air between all layers.
    Ws, Vs, _ = even(under(nm) ** 2)
    A, B = np.linalg.solve(W0, Ws), np.linalg.solve(V0, Vs)
    R = (A - B) @ np.linalg.inv(A + B)
    for thick, parts in reversed(layers):
        W, V, l = even(silica(nm) ** 2) if not parts else modes(fourier(parts, nm, (a, b)))
        # R is the field that comes back in air below this layer; turn it into the layer's own waves.
        F = np.linalg.solve(W, W0 @ (I + R))
        G = np.linalg.solve(V, V0 @ (I - R))
        down, back = 0.5 * (F + G), 0.5 * (F - G)
        x = np.exp(-l * k0 * thick)
        inside = (x[:, None] * back) @ np.linalg.inv(down) * x[None, :]
        F, G = W @ (I + inside), V @ (I - inside)
        F, G = np.linalg.solve(W0, F), np.linalg.solve(V0, G)
        R = (F - G) @ np.linalg.inv(F + G)
    mid = (len(a)) // 2
    s = np.array([-np.sin(phi), np.cos(phi)])
    p = np.array([np.cos(phi), np.sin(phi)]) * cos
    out = []
    for e in (s, p):
        r = [R[mid, mid] * e[0] + R[mid, mid + m] * e[1], R[mid + m, mid] * e[0] + R[mid + m, mid + m] * e[1]]
        up = -(kx[mid] * r[0] + ky[mid] * r[1]) / cos if cos > 0 else 0
        out.append(abs(r[0]) ** 2 + abs(r[1]) ** 2 + abs(up) ** 2)
    return np.array(out)


# --- The tables ------------------------------------------------------------------------------------------------------
# Cosines of the angle against the upright: 0 would be along the surface.
FINE = np.linspace(0.0, 1.0, 129)
COARSE = np.array([0.02, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0])
# Thickness of the oxide, whose polished face is never quite level, over the one in the layer file.
SHARES = [0.98, 0.99, 1.0, 1.01, 1.02]
TURNS = [0.0, np.pi / 4, np.pi / 2]


def front():
    return json.loads((ROOT / "fixtures/board-read-01/die-stack.json").read_text())["front"]


def one(job):
    nm, cos, extra, phi, n = job
    layers = shapes()
    # What is polished away or left stands above the rods.
    layers[0] = (layers[0][0] + extra, layers[0][1])
    return solve(layers, nm, cos, phi, n=n).mean()


def run(jobs):
    with multiprocessing.Pool(6) as pool:
        return np.array(pool.map(one, jobs, chunksize=8))


def main():
    from scipy.interpolate import PchipInterpolator
    high = front()
    plain = np.array([[colour(film(NM, high * s, max(c, 1e-3)).mean(0)) for c in FINE] for s in SHARES])
    extra = [high * (s - 1) for s in SHARES[::2]]
    jobs = [(nm, c, e, phi, (4, 2)) for e in extra for c in COARSE for phi in TURNS for nm in NM]
    all_ = run(jobs).reshape(len(extra), len(COARSE), len(TURNS), len(NM))
    if "RAW" in os.environ:
        np.save(os.environ["RAW"], all_)
    # Light along the surface is all thrown back, whatever lies below.
    knots = np.concatenate([[0.0], COARSE])
    cells = np.array([[[1.0] * 3] + [colour(r.mean(0)) for r in rows] for rows in all_])
    cells = PchipInterpolator(knots, cells, axis=1)(FINE)
    # A parabola through the three thicknesses.
    t = (np.array(SHARES) - 1) / (SHARES[-1] - 1)
    cells = np.array([cells[1] + 0.5 * x * (cells[2] - cells[0]) + 0.5 * x * x * (cells[2] - 2 * cells[1] + cells[0])
                      for x in t])
    print("cos    oxide on silicon      memory array          along and across its lines")
    for i, c in enumerate(COARSE):
        f = lambda v: " ".join(f"{x:6.3f}" for x in v)
        k = int(round(c * 128))
        print(f"{c:4.2f}  {f(plain[2][k])}  {f(cells[2][k])}  {f(colour(all_[1][i][0]))}  {f(colour(all_[1][i][2]))}")
    print("below zero, outside of what a screen can show:", int((plain < 0).sum() + (cells < 0).sum()), "values, least",
          round(min(plain.min(), cells.min()), 4))
    flat = lambda t: [[round(max(float(x), 0.0), 5) for x in v] for rows in t for v in rows]
    silicon = SILICON(NM)
    out = {
        "note": "Made by bench/E05/look/die.py. Linear sRGB of reflected daylight over the cosine of the angle, 0 to 1, "
                "for each thickness of the oxide over the one in the layer file.",
        "cosines": len(FINE), "shares": SHARES, "plain": flat(plain), "array": flat(cells),
        "nanometres": NM.tolist(), "silica": [round(float(x), 5) for x in silica(NM).real],
        "silicon": [[round(float(x.real), 5), round(float(x.imag), 5)] for x in silicon],
    }
    (ROOT / "packs/board/src/die.json").write_text(json.dumps(out, separators=(",", ":")) + "\n")
    # The same table for the comparison with Mitsuba, which draws the film from the wavelengths up.
    few = {k: out[k] for k in ("note", "cosines", "shares", "plain")}
    (ROOT / "fixtures/r02/oxide.json").write_text(json.dumps(few, separators=(",", ":")) + "\n")


def check():
    rows = []
    say = lambda what, got, want, most: rows.append((what, f"{got:.5f}", f"{want:.5f}", most, abs(got - want) <= most))
    # The solver on a plain film, one half of it drawn as a block of oxide in oxide.
    halves = [(900.0, []), (900.0, [("block", "silicon dioxide", (-30, -20, 40, 30))])]
    for c, nm in ((1.0, 450.0), (0.6, 620.0), (0.2, 520.0)):
        for p, (a, b) in enumerate(zip(solve(halves, nm, c, 0.3, n=(2, 2)), film(nm, 1800.0, c))):
            say(f"plain film by the solver, {nm:.0f} nm, cosine {c}, polarisation {p}", a, b, 1e-5)
    # A quarter of a wave: ((n0 n2 - n1^2) / (n0 n2 + n1^2))^2.
    clear = lambda n: (lambda _: n + 0j)
    a = film(560.0, 560.0 / 4 / 1.4, 1.0, clear(1.4), clear(3.5)).mean()
    say("quarter wave of index 1.4 on 3.5, by hand", a, ((3.5 - 1.96) / (3.5 + 1.96)) ** 2, 1e-9)
    # Brewster's angle: no light along the plane of incidence comes back from glass.
    say("Brewster's angle on index 1.5", film(560.0, 0.0, 1 / np.sqrt(1 + 1.5**2), clear(1.5), clear(1.5))[1], 0.0, 1e-9)
    # Published: bare silicon at 632.8 nm, n 3.882 and k 0.019, reflects 34.9 %.
    say("bare silicon at 632.8 nm", film(632.8, 0.0, 1.0).mean(), 0.349, 0.002)
    # More orders for the array. What still changes is what the table may be off by.
    layers = shapes()
    for nm in (450.0, 550.0, 650.0):
        for phi in (0.0, np.pi / 2):
            few, more = (solve(layers, nm, 0.83, phi, n=n).mean() for n in ((4, 2), (8, 4)))
            say(f"array, 9 x 5 against 17 x 9 orders, {nm:.0f} nm, turn {phi:.2f}", few, more, 0.006)
    # Colours of oxide on silicon in daylight from above, against the chart printed for wafer makers. How far from the
    # chart's thickness does the calculated colour first go by the chart's name? Its entries lie 5 to 25 nm apart. Names
    # are words and no measurement, so this is reported and decides nothing.
    for nm, name, (low, high_) in CHART:
        fits = lambda t: (hue_of(colour(film(NM, float(t), 1.0).mean(0)))[0] - low) % 360 <= (high_ - low) % 360
        off = next((d for d in range(60) if fits(nm + d) or fits(nm - d)), 60)
        off *= 1 if fits(nm + off) else -1
        rows.append((f"{nm} nm of oxide is '{name}' in the chart; nm away", off if abs(off) < 60 else "never", 0, "", "reported"))
    with open(HERE / "die.csv", "w") as f:
        f.write("check,got,expected,may differ by,holds\n")
        for r in rows:
            f.write(",".join(f'"{x}"' if "," in str(x) else str(x) for x in r) + "\n")
            print(*r)
    if not all(r[-1] for r in rows):
        sys.exit("a check failed")


# Colour chart for thermally grown oxide seen from above in daylight (Rogue Valley Microdevices, "SiO2 on Silicon",
# https://www.roguevalleymicrodevices.com), and the OKLab hues, in degrees, taken to go by each name.
CHART = [
    (75, "brown", (20, 90)), (100, "dark violet to red-violet", (290, 345)), (125, "royal blue", (250, 290)),
    (150, "light blue to metallic blue", (220, 275)), (175, "metallic, very light yellow-green", (100, 200)),
    (200, "light gold / yellow", (75, 110)), (225, "gold, slight yellow-orange", (60, 100)),
    (250, "orange to melon", (25, 75)), (275, "red-violet", (315, 350)), (300, "blue to violet-blue", (255, 300)),
    (310, "blue", (240, 280)), (325, "blue to blue-green", (190, 265)), (345, "light green", (130, 200)),
    (350, "green to yellow-green", (120, 180)), (365, "yellow-green", (110, 160)), (375, "green-yellow", (105, 145)),
    (390, "yellow", (90, 115)), (412, "light orange", (40, 80)), (426, "carnation pink", (340, 30)),
    (443, "violet-red", (325, 10)), (465, "red-violet", (315, 350)), (476, "violet", (295, 325)),
    (480, "blue-violet", (275, 305)), (493, "blue", (240, 280)), (502, "blue-green", (190, 240)),
    (520, "green", (140, 190)), (540, "yellow-green", (110, 160)), (560, "green-yellow", (105, 145)),
]


def hue_of(rgb):
    lms = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566],
                    [0.0883024619, 0.2817188376, 0.6299787005]]) @ rgb
    _, a, b = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099],
                        [0.0259040371, 0.7827717662, -0.8086757660]]) @ np.cbrt(lms)
    return np.degrees(np.arctan2(b, a)) % 360, np.hypot(a, b)


if __name__ == "__main__":
    check() if sys.argv[1:] == ["check"] else main()
