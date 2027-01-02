#!/usr/bin/env python3
"""Gather the measured properties of each material into crates/matter/data/matter.json.

    python3 -I tools/make-matter.py FOLDER

FOLDER holds the sources as they were downloaded:
  raw/*.yml      n and k from the refractiveindex.info database (CC0)
  thermo.inp     NASA CEA: heat capacity and enthalpy of the phases (Apache 2.0)
  tdb/sgte.tdb   SGTE's Gibbs energies of the pure elements, for gold and platinum
  xray/z*.html   NIST: X-ray mass attenuation of the elements
  raw/marble.txt ECOSTRESS spectral library (NASA JPL): what a slab of marble throws back
  cie/*.csv      CIE: colour matching functions of 1931 and daylight D65
Water and ice come from the package iapws (pip install iapws), which holds the equations of the international standard.
Thermal conductivity, resistivity, stiffness and hardness were read by eye from tables and are written out below. Nothing here is
fitted except the free-electron part of each metal's infrared, which is what lets its optics follow temperature.
"""
import json, math, re, sys
from pathlib import Path
import numpy as np
from scipy.optimize import least_squares

ROOT = Path(sys.argv[1])
R, C, E0 = 8.314462618, 299792458.0, 8.8541878128e-12
LORENZ = 2.443e-8

HO = "Ho, Powell, Liley: Thermal Conductivity of the Elements, J. Phys. Chem. Ref. Data 1, 279 (1972)"
MATULA = "Matula: Electrical Resistivity of Copper, Gold, Palladium, and Silver, J. Phys. Chem. Ref. Data 8, 1147 (1979)"
DESAI = "Desai et al.: Electrical Resistivity of Selected Elements, J. Phys. Chem. Ref. Data 13, 1069 (1984)"
DESAI_AL = "Desai et al.: Electrical Resistivity of Aluminum and Manganese, J. Phys. Chem. Ref. Data 13, 1131 (1984)"
HUST = "Hust, Lankford: electrolytic iron and tungsten, NBS Special Publication 260-90 (1984)"
POWELL = "Powell, Ho, Liley: Thermal Conductivity of Selected Materials, NSRDS-NBS 8 (1966)"
CEA = "NASA CEA thermodynamic data (thermo.inp)"
SGTE = "Dinsdale: SGTE Data for Pure Elements, Calphad 15, 317 (1991)"
NIST_X = "Hubbell, Seltzer: NIST X-Ray Mass Attenuation Coefficients (NISTIR 5632)"
CRC_E = "Young's modulus and Poisson's ratio: CRC Handbook of Chemistry and Physics, as listed in Elastic properties of the elements (data page), Wikipedia, read in December 2026"
CRC_H = "Hardness: Samsonov, Handbook of the physicochemical properties of the elements (1968), as listed in Hardnesses of the elements (data page), Wikipedia, read in December 2026; softest Vickers value for annealed metal, highest value for worked metal"
ASHBY = "How stiffness falls with heat: Frost, Ashby: Deformation-Mechanism Maps (1982)"
ARNOLD = "Arnold Magnetic Technologies: Sintered Neodymium-Iron-Boron Magnets, N42H, rev. 210607"
ECLIPSE = "Eclipse Magnetics: Neodymium Iron Boron, standard range, data sheet rev. 1"
LIBRARY = ("Meerdink, Hook, Roberts, Abbott: The ECOSTRESS spectral library version 1.0, Remote Sensing of Environment 230, 111196 (2019), "
           "sample 0722UUUMBL: a weathered pavement of white marble from Naxos, all light thrown back from 10° off the vertical (0.3 to 14 µm)")
NAXOS = "Hellenic Survey of Geology and Mineral Exploration, EuroLithos data sheet: Naxos Crystallina White, 2710 kg/m³"
ROBERTSON = ("Robertson: Thermal Conductivity of Rocks, USGS Open-File Report 79-356 (1979), figure 16: marble up to 200 °C (Birch and Clark, 1940), "
             "dense limestone, which is the same mineral, from 300 to 700 °C (Mirkovich, 1968)")
CALCITE = "Stiffness: mean (Voigt, Reuss, Hill) of the crystal's constants in Peselnick, Robie: Elastic Constants of Calcite, J. Appl. Phys. 33, 2889 (1962)"
NADEL = "Hardness: Conical Nanoindentation Allows Azimuthally Independent Hardness Determination in Geological and Biogenic Minerals, Materials 12, 1630 (2019)"
MERCHANT = "How hardness falls with heat: Merchant et al.: Hardness-temperature relationships in metals, J. Mater. Sci. 8, 437 (1973)"


def pairs(text):
    v = [float(x) for x in text.split()]
    return [[a, b] for a, b in zip(v[::2], v[1::2])]


# Watts per metre and kelvin. A temperature that comes twice is a change of phase.
K = {
    "Al": "200 237 250 235 273 236 300 237 350 240 400 240 500 236 600 231 700 225 800 218 900 210 933.47 208 "
    "933.47 90.7 1000 93.0 1200 99.4 1500 107 2000 114",
    "Cr": "200 111 250 100 300 93.7 400 90.9 500 86.0 600 80.7 700 75.6 800 71.3 900 67.8 1000 65.4 1200 61.9 "
    "1400 58.8 1600 55.6 1800 52.6 2000 49.4 2118 47.5",
    "Cu": "200 413 250 406 300 401 350 396 400 393 500 386 600 379 700 373 800 366 900 359 1000 352 1100 346 "
    "1200 339 1300 332 1358 328 1358 166 1500 171 1800 179 2000 182",
    "Au": "200 323 250 321 300 317 350 314 400 311 500 304 600 298 700 291 800 284 900 277 1000 270 1100 262 "
    "1200 255 1300 247 1337.33 244 1337.33 104 1500 108 1800 116 2000 119",
    "Fe": "200 94.0 250 86.5 273 83.5 300 80.2 350 74.4 400 69.5 500 61.3 600 54.7 700 48.8 800 43.3 900 38.0 "
    "1000 32.3 1043 29.5 1100 29.8 1184 30.0 1184 28.0 1200 28.3 1300 30.0 1400 31.2 1473 31.9 1573 32.7 1600 33.0 "
    "1700 33.8 1809 34.6 1809 40.3 2000 42.6",
    "Ni": "200 107 250 97.5 300 90.7 400 80.2 500 72.2 600 65.6 630 63.9 700 65.4 800 67.6 900 69.7 1000 71.8 "
    "1200 76.2 1400 80.4 1500 82.6",
    "Pt": "200 72.6 300 71.6 400 71.8 500 72.3 600 73.2 700 74.3 800 75.6 1000 78.7 1200 82.6 1400 87.1 1600 91.9 "
    "1800 96.1 2000 99.4 2041.5 100.4",
    "Si": "200 264 250 191 300 148 350 119 400 98.9 500 76.2 600 61.9 700 50.8 800 42.2 900 35.9 1000 31.2 "
    "1100 27.9 1200 25.7 1400 23.5 1600 22.1 1685 22.0",
    "Ag": "200 430 300 429 350 427 400 425 500 419 600 412 700 404 800 396 900 388 1000 379 1100 370 1200 361 "
    "1235 358 1235 175 1400 183 2000 197",
    "Ti": "200 24.5 250 22.9 300 21.9 400 20.4 500 19.7 600 19.4 700 19.4 800 19.7 900 20.2 1000 20.7 1200 22.0 "
    "1400 23.6 1600 25.3 1800 27.0 1939 28.3",
    "W": "200 185 250 180 300 174 350 167 400 159 500 146 600 137 700 130 800 125 900 121 1000 118 1200 112 1400 108 "
    "1600 104 1800 101 2000 98.0 2200 95.7 2400 93.7 2600 92.0 2800 90.6 3000 89.5 3200 88.7 3400 88.2 3680 87.7",
    "graphite": "300 98.2 400 90.7 500 80.8 600 71.8 800 58.3 1000 49.1 1200 43.0 1500 37.2 2000 31.9 2400 29.3 "
    "3000 25.0",
    "diamond": "250 2970 273 2620 300 2300 350 1850 400 1540",
    "silica": "200 1.14 250 1.28 273 1.33 300 1.38 350 1.45 400 1.51 500 1.62 600 1.75 700 1.92 800 2.17 900 2.48 "
    "1000 2.87 1100 3.36 1200 4.00 1300 4.82 1400 6.20",
    "alumina": "200 55 250 43.4 273 39.7 300 36.0 350 30.7 400 26.4 500 20.2 600 15.8 700 12.6 800 10.4 900 8.9 "
    "1000 7.85 1100 7.10 1200 6.55 1300 6.13 1400 5.85 1500 5.66 1600 5.56 1700 5.54 1800 5.59 1900 5.74 2000 6.00 "
    "2100 6.44",
    "marble": "273 3.03 293 2.88 323 2.68 373 2.45 473 2.14 573 2.03 673 1.86 773 1.74 873 1.64 973 1.57",
}
# Resistivity in units of 1e-8 ohm metres.
RHO = {
    "Cu": ("200 1.046 250 1.387 273.15 1.543 293 1.678 300 1.725 350 2.063 400 2.402 500 3.090 600 3.792 700 4.514 "
           "800 5.262 900 6.041 1000 6.858 1100 7.717 1200 8.626 1300 9.592 1357.6 10.171", MATULA),
    "Au": ("200 1.462 250 1.864 273.15 2.051 293 2.214 300 2.271 350 2.685 400 3.107 500 3.974 600 4.875 700 5.816 "
           "800 6.808 900 7.862 1000 8.986 1100 10.191 1200 11.486 1300 12.854 1337.33 13.388", MATULA),
    "Ag": ("200 1.029 250 1.329 273.15 1.467 293 1.587 300 1.629 350 1.932 400 2.241 500 2.875 600 3.531 700 4.209 "
           "800 4.912 900 5.638 1000 6.396 1100 7.215 1200 8.089 1235 8.415", MATULA),
    "Al": ("200 1.584 250 2.155 273 2.417 293 2.650 300 2.733 400 3.875 500 5.020 600 6.122 700 7.322 800 8.614 "
           "900 10.005 933.47 10.565", DESAI_AL),
    "W": ("200 3.18 250 4.30 273 4.82 293 5.28 300 5.44 400 7.83 500 10.35 600 13.00 700 15.76 800 18.61 900 21.53 "
          "1100 27.57 1200 30.68 1300 33.84 1400 37.06 1500 40.33 1600 43.65 1800 50.41 2000 57.33 2200 64.41 2400 71.63 "
          "2600 79.00 2800 86.51 3000 94.18 3200 102.0 3400 110.0 3600 118.3 3680 120.8", DESAI),
    "Fe": ("200 5.55 250 7.85 300 10.46 400 16.56 500 24.07 600 33.41 700 44.81 800 58.2 900 73.6 1000 90.8", HUST),
}


def optics(name, folder="main", kind="data"):
    f = ROOT / "raw" / (f"database_data_{folder}_{name}.yml" if kind == "data" else name)
    text = f.read_text(encoding="utf8")
    ref = re.sub(r"<[^>]*>", "", re.search(r'REFERENCES: \|?\s*"?(.*?)(?:"?\nCOMMENTS|"?\nDATA)', text, re.S)[1])
    ref = " ".join(ref.split()).split(" 2) ")[0].strip('" ')
    rows, cauchy = [], None
    for b in re.split(r"\n\s*- type: ", text)[1:]:
        kind_ = b.split("\n")[0].strip()
        if kind_.startswith("tabulated nk"):
            for line in b.split("data: |")[1].split("\n"):
                p = line.split()
                if len(p) == 3 and re.match(r"^[\d.]", p[0]):
                    rows.append([float(x) for x in p])
        elif kind_ == "formula 1":
            c = [float(x) for x in re.search(r"coefficients: (.*)", b)[1].split()]
            lo, hi = [float(x) for x in re.search(r"range: (.*)", b)[1].split()]
            for lam in np.geomspace(lo, hi, 400):
                n2 = 1 + c[0] + sum(c[i] * lam**2 / (lam**2 - c[i + 1] ** 2) for i in range(1, len(c), 2))
                rows.append([lam, math.sqrt(n2), 0.0])
        elif kind_ == "formula 2":
            c = [float(x) for x in re.search(r"coefficients: (.*)", b)[1].split()]
            lo, hi = [float(x) for x in re.search(r"range: (.*)", b)[1].split()]
            for lam in np.geomspace(lo, hi, 400):
                n2 = 1 + c[0] + sum(c[i] * lam**2 / (lam**2 - c[i + 1]) for i in range(1, len(c), 2))
                rows.append([lam, math.sqrt(n2), 0.0])
        elif kind_ == "formula 5":
            cauchy = [float(x) for x in re.search(r"coefficients: (.*)", b)[1].split()]
        elif kind_.startswith("tabulated k") and cauchy:
            for line in b.split("data: |")[1].split("\n"):
                p = line.split()
                if len(p) == 2 and re.match(r"^[\d.]", p[0]):
                    lam = float(p[0])
                    n = cauchy[0] + sum(c * lam**q for c, q in zip(cauchy[1::2], cauchy[2::2]))
                    rows.append([lam, n, float(p[1])])
    a = np.array(rows)
    return a[np.argsort(a[:, 0], kind="stable")], ref


# Where to read n and k: visible first, infrared where one paper ends. Each source answers for a range in micrometres.
BASIC = np.unique(np.round(np.concatenate([
    np.geomspace(0.25, 0.38, 14), np.arange(0.38, 0.7301, 0.005), np.geomspace(0.73, 7, 70),
    np.arange(7, 14.51, 0.1), np.geomspace(14.5, 100, 40)]), 5))


def assemble(parts):
    out, refs = [], []
    tables = []
    for name, folder, lo, hi in parts:
        t, ref = optics(name, folder)
        tables.append((t, max(lo, t[0, 0]), min(hi, t[-1, 0])))
        refs.append(f"{ref} ({max(lo, t[0,0]):.3g} to {min(hi, t[-1,0]):.3g} µm)")
    for lam in BASIC:
        for t, lo, hi in tables:
            if lo <= lam <= hi:
                x = np.log(t[:, 0])
                n = np.interp(math.log(lam), x, t[:, 1])
                k = np.interp(math.log(lam), x, t[:, 2])
                out.append([float(lam), float(f"{n:.5g}"), float(f"{k:.4g}")])
                break
    return out, refs


def white(parts, name):
    """A stone that is white because light finds its way out of it again: its index, and the share of what gets in that comes
    back to the surface from below. Both together throw back what was measured. Where that is less than a smooth surface of
    its index would, the index is lower; beyond 2.5 µm all of it counts for the surface."""
    a = np.array([[float(x) for x in l.split()] for l in (ROOT / "raw" / name).read_text().split("\n") if re.match(r"^\s*[\d.]+\s+[\d.]+\s*$", l)])
    a = a[np.argsort(a[:, 0])]
    (o, ref), (e, _) = [optics(p) for p in parts]
    mean = lambda lam: (2 * np.interp(lam, o[:, 0], o[:, 1]) + np.interp(lam, e[:, 0], e[:, 1])) / 3
    c = math.cos(math.radians(10))
    def back(n, c):
        q = np.sqrt(1 - (1 - c * c) / n**2)
        return (((c - n * q) / (c + n * q)) ** 2 + ((n * c - q) / (n * c + q)) ** 2) / 2
    nk, out = [], []
    for lam in BASIC:
        r = float(np.interp(lam, a[:, 0], a[:, 1])) / 100
        n = float(mean(lam))
        if lam > 2.5 or back(n, c) > r:
            n = (1 + math.sqrt(r)) / (1 - math.sqrt(r))
        way = np.sqrt((np.arange(200) + 0.5) / 200)
        below = max(r - back(n, c), 0) / (1 - back(n, c)) / float(np.mean(1 - back(n, way)))
        nk.append([float(lam), float(f"{n:.5g}"), 0.0])
        if lam <= 2.5:
            out.append([float(lam), float(f"{below:.4g}")])
    out.append([2.51, 0.0])
    return nk, out, [LIBRARY, ref + ": mean index of its crystals"]


def cea(name, phase_names):
    """Pieces of heat capacity in J/kg/K as T, cp, enthalpy; and where phases end."""
    lines = (ROOT / "thermo.inp").read_text().split("\n")
    phases = []
    for want, label in phase_names:
        for i, l in enumerate(lines):
            if l[:18].strip() != want or any(p["line"] == i for p in phases):
                continue
            count = int(lines[i + 1][:2])
            mass = float(lines[i + 1][52:65])
            pieces = []
            for j in range(count):
                a, b, c = lines[i + 2 + 3 * j : i + 5 + 3 * j]
                t0, t1 = float(a[:11]), float(a[11:22])
                num = lambda s: float(s.replace("D", "E")) if s.strip() else 0.0
                co = [num(b[q : q + 16]) for q in range(0, 80, 16)] + [num(c[q : q + 16]) for q in range(0, 32, 16)]
                co += [num(c[48:64]), num(c[64:80])]
                if t1 > t0:
                    pieces.append((t0, t1, co))
            phases.append({"line": i, "label": label, "mass": mass, "pieces": pieces})
            break
        else:
            raise SystemExit(f"{want} is missing")
    return phases


def cea_h(co, t):
    a1, a2, a3, a4, a5, a6, a7, b1, _ = co
    return R * t * (-a1 / t**2 + a2 * math.log(t) / t + a3 + a4 * t / 2 + a5 * t**2 / 3 + a6 * t**3 / 4 + a7 * t**4 / 5 + b1 / t)


def cea_s(co, t):
    a1, a2, a3, a4, a5, a6, a7, _, b2 = co
    return R * (-a1 / t**2 / 2 - a2 / t + a3 * math.log(t) + a4 * t + a5 * t**2 / 2 + a6 * t**3 / 3 + a7 * t**4 / 4 + b2)


def vapour(phases, gases, top):
    """T, saturated pressure in Pa, mass that leaves a clean surface in a vacuum in kg/m²/s, heat it takes in J/kg.
    Solid or liquid and gas have the same free energy where they are in balance, and the same tables give both."""
    rows = []
    for p in phases:
        lo, hi = p["pieces"][0][0], min(p["pieces"][-1][1], top)
        for t in np.arange(math.ceil(max(lo, 700) / 50) * 50, hi + 1, 50.0):
            co = next(c for a, b, c in p["pieces"] if a - 1e-9 <= t <= b + 1e-9)
            h, g = cea_h(co, t), cea_h(co, t) - t * cea_s(co, t)
            whole, flow, heat = 0.0, 0.0, 0.0
            for name, atoms in gases:
                q = cea(None, [(name, "gas")])[0]
                cg = next(c for a, b, c in q["pieces"] if a - 1e-9 <= t <= b + 1e-9)
                hg = cea_h(cg, t)
                pa = 1e5 * math.exp(-(hg - t * cea_s(cg, t) - atoms * g) / (R * t))
                j = pa * math.sqrt(q["mass"] / 1000 / (2 * math.pi * R * t))
                whole, flow, heat = whole + pa, flow + j, heat + j * (hg - atoms * h) / (q["mass"] / 1000)
            rows.append([float(t), float(f"{whole:.5g}"), float(f"{flow:.5g}"), float(f"{heat/flow:.5g}")])
    return rows


def vapour_by_formula(pieces, mass, top):
    """The same from log10(p/Pa) = A + B/T + C log10(T) + D T; the heat follows from the slope (Clausius, Clapeyron)."""
    rows = []
    for lo, hi, a, b, c, d in pieces:
        p = lambda t: 10 ** (a + b / t + c * math.log10(t) + d * t)
        for t in np.arange(math.ceil(lo / 50) * 50, min(hi, top) + 1, 50.0):
            heat = R * t * t * (math.log(p(t + 1)) - math.log(p(t - 1))) / 2 / (mass / 1000)
            rows.append([float(t), float(f"{p(t):.5g}"), float(f"{p(t)*math.sqrt(mass/1000/(2*math.pi*R*t)):.5g}"), float(f"{heat:.5g}")])
    return rows


def silica(phases, top):
    """Glass does not melt at one temperature: its heat capacity goes from that of quartz to that of the melt."""
    b, l = phases[1]["pieces"][0][2], cea("silica", [("SiO2(L)", "melt")])[0]["pieces"][0][2]
    cp = lambda t: b[2] + b[3] * t
    slope = (l[2] - cp(1200)) / (1996 - 1200)
    mid = [0, 0, cp(1200) - slope * 1200, slope, 0, 0, 0, 0, 0]
    mid[7] = (cea_h(b, 1200) - cea_h(mid, 1200)) / R
    end = [0, 0, l[2], 0, 0, 0, 0, 0, 0]
    end[7] = (cea_h(mid, 1996) - cea_h(end, 1996)) / R
    mass = phases[0]["mass"]
    return phases + [dict(line=-1, label="glass", mass=mass, pieces=[(1200, 1996, mid)]), dict(line=-2, label="melt", mass=mass, pieces=[(1996, top, end)])]


def enthalpy(phases, top, step=20.0):
    """T, h in J/kg, zero at 293.15 K; both ends of a jump are listed."""
    rows, marks = [], []
    for p in phases:
        lo, hi = p["pieces"][0][0], min(p["pieces"][-1][1], top)
        if lo >= top:
            break
        grid = sorted({lo, hi, *[x for x in np.arange(math.ceil(lo / step) * step, hi, step)],
                       *[q for a, b, _ in p["pieces"] for q in (a, b) if lo < q < hi]})
        for t in grid:
            co = next(c for a, b, c in p["pieces"] if a - 1e-9 <= t <= b + 1e-9)
            rows.append([float(t), cea_h(co, t) / p["mass"] * 1000])
        marks.append([p["label"], float(lo), float(hi)])
    # Whole series counts from room temperature.
    x = np.array(rows)
    zero = np.interp(293.15, x[:, 0], x[:, 1])
    if x[0, 0] > 293.15:
        cp = (x[1, 1] - x[0, 1]) / (x[1, 0] - x[0, 0])
        zero = x[0, 1] - cp * (x[0, 0] - 293.15)
    out = [[r[0], float(f"{r[1]-zero:.7g}")] for r in rows]
    # Where the source changes its formula but nothing melts or changes, the two ends differ by rounding only.
    return [r for a, r in zip([[0, 0]] + out, out) if not (a[0] == r[0] and abs(r[1] - a[1]) < 200)], marks


def sgte(symbol, mass, tm, top, liquid):
    """The same from Gibbs energies: H = G - T dG/dT."""
    text = (ROOT / "tdb/sgte.tdb").read_text(errors="replace")

    def gibbs(name):
        body = re.search(rf"FUNCTION {name} +([\s\S]*?)!", text)[1].replace("\n", " ")
        parts, lo = [], float(body.split()[0])
        rest = body.split(None, 1)[1]
        for m in re.finditer(r"([^;]+);\s*([\d.]+)\s*([YN])", rest):
            e = m[1].replace("LN(", "math.log(").replace(" ", "").replace(f"GHSER{symbol}#", "base(T)")
            parts.append((lo, float(m[2]), e))
            lo = float(m[2])
        return parts

    def value(parts, t, base=None):
        t = float(t)
        e = next(e for a, b, e in parts if a - 1e-9 <= t <= b)
        return eval(e, {"math": math, "T": t, "base": base})  # arithmetic only, checked by the pattern above

    for name in (f"GHSER{symbol}", f"GLIQ{symbol}"):
        for _, _, e in gibbs(name):
            assert re.fullmatch(r"[\d.+\-*/()TE]*", e.replace("math.log", "").replace("base(T)", "")), e
    solid, melt = gibbs(f"GHSER{symbol}"), gibbs(f"GLIQ{symbol}")
    g = [lambda t: value(solid, t), lambda t: value(melt, t, lambda q: value(solid, q))]

    def h(f, t, d=0.01):
        a, b = (t - d, t + d)
        try:
            a_, b_ = f(a), f(b)
        except StopIteration:
            b, b_ = t, f(t)
            a_ = f(a)
        return f(t) - t * (b_ - a_) / (b - a)

    rows = []
    zero = h(g[0], 298.15 + 0.02)
    cp = (h(g[0], 308.15) - zero) / 10
    zero -= cp * 5
    for t in [200.0]:
        rows.append([t, (h(g[0], 298.17) - zero - cp * (298.17 - t)) / mass * 1000])
    for t in [298.17, *np.arange(300, tm - 1, 20), tm - 0.02]:
        rows.append([float(t if t < tm - 1 else tm), (h(g[0], t) - zero) / mass * 1000])
    for t in [tm + 0.02, *np.arange(math.ceil(tm / 20) * 20, top + 1, 20)]:
        rows.append([float(tm if t < tm + 0.1 else t), (h(g[1], t) - zero) / mass * 1000])
    return [[a, float(f"{b:.7g}")] for a, b in rows], [["solid", 200.0, tm], [liquid, tm, float(top)]]


IAPWS = ("International Association for the Properties of Water and Steam: SR6-08 (liquid water at 0.1 MPa), R7-97 (hotter than "
         "100 °C, under its own pressure), R10-06 (ice)")
IAPWS_P = "IAPWS SR1-86 and R14-08: pressure of the vapour over water and over ice"
WOLF = "Ice: Wolfenbarger et al., Data in Brief 36, 107079 (2021), 612 W/m over the temperature in K, fitted to 30 to 273 K"
IAPWS_L = "IAPWS SR6-08 (density, viscosity), R12-08 (viscosity under pressure) and R1-76 (surface tension)"


def water():
    """Ice and water between 200 and 620 K. Beyond 100 °C it is water under the pressure of its own vapour."""
    from iapws import IAPWS97
    from iapws._iapws import _Ice, _Liquid, _Sublimation_Pressure, _Tension
    from iapws.iapws97 import _PSat_T
    f = lambda v, n=6: float(f"{v:.{n}g}")
    hot = lambda t: IAPWS97(T=t, x=0)
    zero = 1e3 * _Liquid(293.15)["h"]
    heat = [[float(t), f(1e3 * _Ice(t, 0.101325)["h"] - zero)] for t in [*np.arange(200, 270, 5), 270, 273.15]]
    leads = [[float(t), f(612 / t, 4)] for t in [*np.arange(200, 270, 10), 273.15]]
    flows = []
    for t in [273.15, 275, 277, 280, 285, 290, 293.15, 300, 310, 320, 330, 340, 350, 360, 370, *range(380, 621, 20)]:
        w = _Liquid(t) if t <= 370 else None
        h, k, rho, mu = (w["h"], w["k"], w["rho"], w["mu"]) if w else (lambda q: (q.h, q.k, q.rho, q.mu))(hot(t))
        heat.append([float(t), f(1e3 * h - zero)])
        leads.append([float(t), f(k, 4)])
        flows.append([float(t), f(rho, 5), f(_Tension(t), 4), f(1e3 * mu, 4)])
    steam = []
    mass = .01801528
    for t in [*range(200, 270, 10), 270, 273.15, *range(275, 621, 5)]:
        # Where ice and vapour, or water and vapour, are in balance; the heat follows from the slope (Clausius, Clapeyron),
        # with the volumes that a real vapour has.
        if t < 273.15:
            p = lambda q: 1e6 * _Sublimation_Pressure(q)
            l = R * t * t * (math.log(p(t + .05)) - math.log(p(t - .05))) / .1 / mass
        else:
            p = lambda q: 1e6 * _PSat_T(q)
            l = 1e3 * (IAPWS97(T=max(t, 273.16), x=1).h - IAPWS97(T=max(t, 273.16), x=0).h)
        steam.append([float(t), f(p(t), 5), f(p(t) * math.sqrt(mass / (2 * math.pi * R * t)), 5), f(l, 5)])
    return dict(enthalpy=heat, phases=[["ice", 200.0, 273.15], ["liquid", 273.15, 620.0]], vapour=steam, conductivity=leads, flows=flows)


NIELSEN = "J. H. Nielsen: Tempered Glass, thesis, Technical University of Denmark (2009)"
GAUR = "Gaur, Lau, Wunderlich: Heat Capacity and Other Thermodynamic Properties of Linear Macromolecules VIII, J. Phys. Chem. Ref. Data 12, 91 (1983)"
ZHANG = ["X. Zhang, J. Qiu, X. Li, J. Zhao, L. Liu. Complex refractive indices measurements of polymers in visible and near-infrared bands. Appl. Opt. 59, 2337-2344 (2020) (0.4 to 2 µm)",
         "X. Zhang, J. Qiu, J. Zhao, X. Li, L. Liu. Complex refractive indices measurements of polymers in infrared bands. J. Quant. Spectrosc. Radiat. Transf. 252, 107063 (2020) (2 to 19.9 µm, kept beyond)"]
# What is neither in a table of elements nor in one of standards: heat capacity in J/kg/K by its formulas between two
# temperatures, W/m/K, what each stretch is called, and where that comes from. Nothing melts here; glass and plastic soften.
SOFT = dict(
    glass=dict(cp=[(200, 850, lambda t: 893 + .4 * t - 1.8e7 / t**2), (850, 1500, lambda t: 1433 + 6.5e-3 * t)],
               k=[[float(t), round(.741 + 8.58e-4 * t, 3)] for t in range(200, 1501, 100)], names=["glass", "soft"],
               heat=[NIELSEN], conductivity=[NIELSEN]),
    polycarbonate=dict(cp=[(200, 418, lambda t: float(np.interp(t, [200, 250, 300, 350, 400, 418], [206.8, 256.8, 306.8, 358.1, 411.1, 430.6])) / .25429),
                           (418, 600, lambda t: (.579 * t + 237.08) / .25429)],
                       k=[[283.0, .2], [373.0, .21]], names=["glass", "soft"], heat=[GAUR],
                       conductivity=["Netzsch: thermal properties of polymers, 0.19 to 0.21 W/m/K; how it grows with heat is assumed"]),
)


def soft(cp, names):
    """T, h in J/kg, zero at 293.15 K."""
    rows, h = [], 0.0
    for lo, hi, f in cp:
        t = lo
        while t < hi:
            rows.append([float(t), h])
            to = min(hi, (t // 20 + 1) * 20)
            h += (to - t) * (f(t) + 4 * f((t + to) / 2) + f(to)) / 6
            t = to
    rows.append([float(cp[-1][1]), h])
    zero = float(np.interp(293.15, [r[0] for r in rows], [r[1] for r in rows]))
    return [[t, float(f"{h - zero:.7g}")] for t, h in rows], [[n, float(lo), float(hi)] for n, (lo, hi, _) in zip(names, cp)]


def xray(mix):
    grid = [0.01, 0.015, 0.02, 0.03, 0.04, 0.05, 0.06, 0.08, 0.1, 0.15, 0.2, 0.3]
    total = np.zeros(len(grid))
    for z, w in mix:
        rows = []
        for line in (ROOT / f"xray/z{z:02d}.html").read_text(errors="replace").split("\n"):
            m = re.match(r"^\s*(?:[KLMN]\d*\s+)?(\d\.\d+E[-+]\d+)\s+(\d\.\d+E[-+]\d+)\s+(\d\.\d+E[-+]\d+)\s*$", line)
            if m:
                rows.append((float(m[1]), float(m[2])))
        rows = sorted(set(rows))
        x, y = np.log([r[0] for r in rows]), np.log([r[1] for r in rows])
        x = x + np.arange(len(x)) * 1e-9
        total += w * np.exp(np.interp(np.log(grid), x, y))
    return [[e * 1000, float(f"{0.1*v:.5g}")] for e, v in zip(grid, total)]


def drude(nk, rho293, tag):
    """The free electrons' share of a metal's response: -wp^2/(w^2 + i w g), fitted to the far infrared."""
    a = np.array([r for r in nk if 6 <= r[0] <= 40])
    w = 2 * math.pi * C / (a[:, 0] * 1e-6)
    eps = (a[:, 1] + 1j * a[:, 2]) ** 2

    def model(p):
        wp, g = math.exp(p[0]), math.exp(p[1])
        return p[2] - wp**2 / (w**2 + 1j * w * g)

    def miss(p):
        m = model(p) / eps - 1
        return np.concatenate([m.real, m.imag])

    best = min((least_squares(miss, [math.log(wp), math.log(g), e]) for wp in (7e15, 1.3e16, 2e16)
                for g in (3e13, 1e14, 3e14) for e in (1.0, -50.0)), key=lambda s: s.cost)
    wp, g = math.exp(best.x[0]), math.exp(best.x[1])
    seen = g / (E0 * wp**2)
    print(f"  {tag}: wp {wp:.3g} /s, damping {g:.3g} /s, misses by {math.sqrt(2*best.cost/len(a)/2):.1%}; "
          f"resistivity from light {seen*1e8:.2f}, from wires {rho293:.2f} e-8 ohm m")
    return [float(f"{wp:.5g}"), float(f"{g:.5g}")], float(f"{math.sqrt(best.cost/len(a)):.3g}")


# Metals as liquids: kg/m³ at the melting point and how much of that goes per kelvin, surface tension in N/m and how much of that
# goes per kelvin, viscosity in mPa s at the melting point and the energy in J/mol that sets how it falls (Arrhenius).
# Where the chapter leaves out a viscosity it comes from its equation 15, which is Andrade's, and the energy from equation 16.
VQ = "Valencia, Quested: Thermophysical Properties, ASM Handbook 15 (2008), tables 6 and 7: density, surface tension and viscosity of the liquid"
ANDRADE = "The viscosity of the liquid follows from Andrade's equation, not from a measurement"
MELT = dict(
    gold=([17346, 1.702, 1.140, .52e-3, 5.38, 15900], [VQ]),
    silver=([9329, 1.051, .903, .16e-3, 3.88, 22200], [VQ]),
    copper=([8033, .7953, 1.285, .13e-3, 4.10, 30500], [VQ]),
    aluminium=([2378, .3111, .914, .35e-3, 1.34, 15400], [VQ]),
    iron=([7035, .926, 1.872, .49e-3, 5.85, 51500], [VQ]),
    nickel=([7890, .991, 1.778, .38e-3, 4.60, 50200], [VQ]),
    titanium=([4140, .226, 1.650, .26e-3, 5.20, 40100], [VQ, "How its viscosity falls with heat follows from Andrade's equation"]),
    chromium=([6280, .723, 1.700, .32e-3, 4.39, 0], [VQ, ANDRADE]),
    platinum=([18909, 2.8826, 1.800, .17e-3, 7.15, 42300], [VQ, ANDRADE]),
    tungsten=([17600, 0, 2.500, .29e-3, 9.24, 88600], [VQ, ANDRADE]),
    silicon=([2524, .3487, .865, .13e-3, .94, 0], [VQ]),
)


# Young's modulus in GPa, Poisson's ratio, hardness in GPa of worked and of annealed matter, how fast stiffness falls on the
# way to the melting point (a share per melting point), and how fast hardness does below and above half of it.
MEAN = [2.07, 6.47]  # of the six metals that Merchant lists
STIFF = dict(
    gold=([78, .44, .245, .188], .54, MEAN, [CRC_E, CRC_H, "Fades with heat as silver does (assumed)"]),
    silver=([83, .37, .25, .25], .54, MEAN, [CRC_E, CRC_H, ASHBY]),
    copper=([130, .34, .878, .343], .54, [1.67, 5.29], [CRC_E, CRC_H, ASHBY, MERCHANT]),
    aluminium=([70, .35, .55, .16], .50, [2.17, 6.70], [CRC_E, CRC_H, ASHBY, MERCHANT]),
    iron=([211, .29, 1.18, .608], .81, MEAN, [CRC_E, CRC_H, ASHBY]),
    nickel=([200, .31, 1.6, .638], .64, [1.73, 6.74], [CRC_E, CRC_H, ASHBY, MERCHANT]),
    titanium=([116, .32, 3.42, .83], 1.2, MEAN, [CRC_E, CRC_H, ASHBY]),
    chromium=([279, .21, 6.5, 1.06], .50, MEAN, [CRC_E, CRC_H, ASHBY]),
    tungsten=([411, .28, 4.6, 3.43], .38, [3.02, 7.48], [CRC_E, CRC_H, ASHBY, MERCHANT]),
    platinum=([168, .38, .549, .4], .54, MEAN, [CRC_E, CRC_H, "Fades with heat as silver does (assumed)"]),
    silicon=([155, .22, 10, 10], .078, MEAN, ["Shear modulus 63.7 GPa: Frost, Ashby: Deformation-Mechanism Maps (1982); hardness assumed, it only matters against something harder"]),
    graphite=([8.96, .157, .22, .22], 0, [0, 0], ["Grade IG-110: Burchell et al., ORNL/TM-2009/025; hardness taken as three times its crushing strength of 73 MPa"]),
    diamond=([1050, .1, 98, 98], 0, [0, 0], ["Diamond Materials GmbH: CVD diamond, mechanical properties"]),
    ice=([9.58, .33, .03, .03], 0, [0, 0], ["Elvin: Number of grains required to homogenize elastic properties of polycrystalline ice, Mechanics of Materials 22, 51 (1996), at -16 °C; hardness assumed"]),
    silica=([71.7, .17, 8.8, 8.8], 0, [0, 0], ["Fused quartz, Wikipedia, read in December 2026"]),
    glass=([72, .21, 5.74, 5.74], 0, [0, 0], ["Soda-lime glass, Wikipedia, read in December 2026 (Knoop hardness)"]),
    polycarbonate=([2.3, .37, .2, .2], 0, [0, 0], ["Polycarbonate, Wikipedia, read in January 2027: 2.0 to 2.4 GPa; hardness taken as three times its strength"]),
    sapphire=([356, .30, 22.5, 22.5], .35, MEAN, ["Goodfellow (AZoM 1721): stiffness; Kyocera SA100: hardness; Frost, Ashby: Deformation-Mechanism Maps (1982): how stiffness falls with heat"]),
    marble=([81.5, .315, 2.75, 2.75], 0, [0, 0], [CALCITE, NADEL]),
    magnetite=([165, .26, 8.7, 8.7], 0, [0, 0], ["Nanoindentation of single crystals, arXiv 2606.06001 (2026); Poisson's ratio assumed"]),
    neodymium=([160, .24, 6.08, 6.08], 0, [0, 0], [ECLIPSE + ": stiffness", ARNOLD + ": hardness"]),
    haematite=([281, .26, 18.5, 18.5], .2, [0, 0], ["Nanoindentation of single crystals, arXiv 2606.06001 (2026); Poisson's ratio assumed"]),
)
SOLID = "solid"
# Where several papers measured the same metal, the one nearest to crates/matter/tests/measured.txt was taken.
M = [
    # id, name, formula, density, density of the melt, optics, heat, k, rho, elements
    dict(id="gold", name="Gold", formula="Au", density=19300, z=[(79, 1)], k="Au", rho="Au", metal=True,
         nk=[("Au_nk_Johnson", "main", 0.18, 0.3), ("Au_nk_Olmon-sc", "main", 0.3, 25), ("Au_nk_Ordal", "main", 25, 300)], sgte=("AU", 196.96657, 1337.33, 3200),
         boil=[(700, 1337, 14.158, -19343, -0.7479, 0), (1337.4, 3200, 10.838, -18024, 0, 0)]),
    dict(id="silver", name="Silver", formula="Ag", density=10500, z=[(47, 1)], k="Ag", rho="Ag", metal=True,
         nk=[("Ag_nk_Yang", "main", 0.27, 25)], cea=[("Ag(cr)", SOLID), ("Ag(L)", "liquid")], gas=[("Ag", 1)], top=4000),
    dict(id="copper", name="Copper", formula="Cu", density=8960, z=[(29, 1)], k="Cu", rho="Cu", metal=True,
         nk=[("Cu_nk_Johnson", "main", 0.18, 0.3), ("Cu_nk_McPeak", "main", 0.3, 1.7), ("Cu_nk_Babar", "main", 1.7, 12.4),
             ("Cu_nk_Ordal", "main", 12.4, 60)], cea=[("Cu(cr)", SOLID), ("Cu(L)", "liquid")], gas=[("Cu", 1)], top=4000),
    dict(id="aluminium", name="Aluminium", formula="Al", density=2699, z=[(13, 1)], k="Al", rho="Al", metal=True,
         nk=[("Al_nk_Rakic", "main", 0.1, 200)], cea=[("AL(cr)", SOLID), ("AL(L)", "liquid")], gas=[("AL", 1)], top=4000),
    dict(id="iron", name="Iron", formula="Fe", density=7874, z=[(26, 1)], k="Fe", rho="Fe", metal=True,
         nk=[("Fe_nk_Johnson", "main", 0.18, 1.9), ("Fe_nk_Ordal", "main", 1.9, 300)],
         cea=[("Fe(a)", "alpha (ferrite)"), ("Fe(a)", "alpha, no longer magnetic"), ("Fe(c)", "gamma (austenite)"),
              ("Fe(d)", "delta"), ("Fe(L)", "liquid")], gas=[("Fe", 1)], top=4240),
    dict(id="nickel", name="Nickel", formula="Ni", density=8902, z=[(28, 1)], k="Ni", metal=True,
         nk=[("Ni_nk_Rakic-BB", "main", 0.25, 6), ("Ni_nk_Ordal", "main", 6, 300)], cea=[("Ni(cr)", "solid, magnetic"), ("Ni(cr)", SOLID), ("Ni(L)", "liquid")], gas=[("Ni", 1)], top=4240),
    dict(id="titanium", name="Titanium", formula="Ti", density=4506, z=[(22, 1)], k="Ti", metal=True,
         nk=[("Ti_nk_Johnson", "main", 0.18, 0.42), ("Ti_nk_Mash", "main", 0.42, 3.7), ("Ti_nk_Ordal", "main", 3.7, 200)], cea=[("Ti(a)", "alpha"), ("Ti(b)", "beta"), ("Ti(L)", "liquid")], gas=[("Ti", 1)], top=4240),
    dict(id="chromium", name="Chromium", formula="Cr", density=7190, z=[(24, 1)], k="Cr", metal=True,
         nk=[("Cr_nk_Rakic-BB", "main", 0.24, 62)], cea=[("Cr(cr)", SOLID), ("Cr(cr)", SOLID), ("Cr(L)", "liquid")], gas=[("Cr", 1)], top=4240),
    dict(id="tungsten", name="Tungsten", formula="W", density=19300, z=[(74, 1)], k="W", rho="W", metal=True,
         nk=[("W_nk_Weaver", "main", 0.04, 4.0), ("W_nk_Ordal", "main", 4.0, 200)], cea=[("W(cr)", SOLID), ("W(L)", "liquid")], gas=[("W", 1)], top=4240),
    dict(id="platinum", name="Platinum", formula="Pt", density=21450, z=[(78, 1)], k="Pt", metal=True,
         nk=[("Pt_nk_Rakic-BB", "main", 0.24, 12.4)], sgte=("PT", 195.084, 2041.5, 4000),
         boil=[(700, 2041, 4.888, -29387, 1.1039, -0.4527e-3), (2041.6, 4000, 11.392, -26856, 0, 0)]),
    # Sold with a coat of nickel, or it would rust to powder: its optics are those of the coat. How strong it is stands in magnet.json.
    dict(id="neodymium", name="Neodymium magnet", formula="Nd2Fe14B", density=7600, z=[(60, .266826), (26, .723177), (5, .009997)], metal=True,
         nk=[("Ni_nk_Rakic-BB", "main", 0.25, 6), ("Ni_nk_Ordal", "main", 6, 300)], rho293=7.0,
         sheet=dict(cp=460.5, k=6.45, rho=[[200, 1.374e-6], [583, 1.481e-6]], top=1400), note="Plated with nickel, as it is sold."),
    dict(id="silicon", name="Silicon", formula="Si", density=2329, z=[(14, 1)], k="Si",
         nk=[("Si_nk_Green-2008", "main", 0.25, 1.4), ("Si_nk_Franta-25C", "main", 1.4, 310)], cea=[("Si(cr)", SOLID), ("Si(L)", "liquid")], gas=[("Si", 1), ("Si2", 2), ("Si3", 3)], top=4000),
    dict(id="graphite", name="Graphite", formula="C", density=1730, z=[(6, 1)], k="graphite",
         nk=[("C_nk_Querry-DixonHPN2", "main", 0.2, 56)], cea=[("C(gr)", SOLID)], gas=[("C", 1), ("C2", 2), ("C3", 3)], top=4240),
    dict(id="diamond", name="Diamond", formula="C", density=3515, z=[(6, 1)], k="diamond",
         nk=[("C_nk_Peter", "main", 0.226, 0.76), ("C_nk_Phillip", "main", 0.03, 2.5), ("C_nk_Dore", "main", 2.5, 500)]),
    dict(id="silica", name="Silica glass", formula="SiO2", density=2203, z=[(14, .467435), (8, .532565)], k="silica",
         nk=[("SiO2_nk_Malitson", "main", 0.2, 2.5), ("SiO2_nk_Franta-25C", "main", 2.5, 125)], cea=[("SiO2(a-qz)", "glass"), ("SiO2(b-qz)", "glass")], top=2700,
         note="The heat capacity is that of quartz, which has the same atoms and bonds; glass differs by a few percent."),
    dict(id="glass", name="Window glass", formula="soda-lime glass", density=2500, z=[(14, .335), (8, .46), (11, .104), (20, .0715), (12, .024), (13, .005)],
         nk=[("soda-lime_nk_Rubin-clear", "glass", 0.31, 4.6), ("soda-lime_nk_Rubin-IR", "glass", 4.6, 300)], soft="glass"),
    dict(id="polycarbonate", name="Polycarbonate", formula="C16H14O3", density=1200, z=[(6, .75575), (1, .0555), (8, .18875)],
         nk=[("(C16H14O3)n - polycarbonate_nk_Zhang", "organic", 0.4, 20)], refs=ZHANG, soft="polycarbonate",
         note="It gets soft at 145 °C. Here it keeps its shape."),
    dict(id="sapphire", name="Sapphire", formula="Al2O3", density=3987, z=[(13, .529251), (8, .470749)], k="alumina",
         nk=[("Al2O3_nk_Malitson-o", "main", 0.2, 3.0), ("Al2O3_nk_Querry-o", "main", 3.0, 56)], cea=[("AL2O3(a)", SOLID), ("AL2O3(L)", "liquid")], top=3200),
    # Above 1170 K it gives off carbon dioxide and turns into quicklime; what is known ends there.
    dict(id="marble", name="White marble", formula="CaCO3", density=2710, z=[(20, .400432), (6, .120003), (8, .479564)], k="marble",
         white=(["CaCO3_nk_Ghosh-o", "CaCO3_nk_Ghosh-e"], "marble.txt"), cea=[("CaCO3(cr)", SOLID)], top=1170, refs_more=[NAXOS],
         note="Light comes out of it where it went in: in real marble it spreads for a few millimetres."),
    # The same stuff twice: what is called ice starts as ice, with its density and its light, and becomes water.
    dict(id="ice", name="Ice", formula="H2O, frozen", density=917.0, z=[(1, .111894), (8, .888106)], water=True, molten="water",
         nk=[("H2O_nk_Warren-2008", "main", 0.0443, 2e6)]),
    dict(id="water", name="Water", formula="H2O", density=998.2, z=[(1, .111894), (8, .888106)], water=True,
         nk=[("H2O_nk_Segelstein", "main", 0.03, 1e7)]),
    dict(id="magnetite", name="Magnetite", formula="Fe3O4", density=5175, z=[(26, .723588), (8, .276412)],
         nk=[("Fe3O4_nk_Querry", "main", 0.21, 56)]),
    dict(id="haematite", name="Haematite", formula="Fe2O3", density=5250, z=[(26, .699433), (8, .300567)],
         nk=[("Fe2O3_nk_Querry-o", "main", 0.21, 91)]),
]


def main():
    out = []
    for m in M:
        print(m["id"])
        if "white" in m:
            nk, below, refs = white(*m["white"])
        else:
            nk, refs = assemble(m["nk"])
        r = dict(id=m["id"], name=m["name"], formula=m["formula"], density=m["density"], metal=bool(m.get("metal")))
        r["nk"] = nk
        if "white" in m:
            r["white"] = below
        sources = dict(optics=m.get("refs", refs))
        if "cea" in m:
            phases = cea(m["id"], m["cea"])
            if m["id"] == "silica":
                phases = silica(phases, m["top"])
            r["enthalpy"], r["phases"] = enthalpy(phases, m["top"])
            if "gas" in m:
                r["vapour"] = vapour(phases, m["gas"], m["top"])
            sources["heat"] = [CEA]
        elif "sgte" in m:
            r["enthalpy"], r["phases"] = sgte(*m["sgte"], "liquid")
            sources["heat"] = [SGTE]
            r["vapour"] = vapour_by_formula(m["boil"], m["sgte"][1], m["sgte"][3])
            sources["heat"].append("Vapour pressure: equations listed in Vapor pressures of the elements (data page), Wikipedia, read in December 2026; for the liquid used beyond their range")
        if "water" in m:
            r.update(water())
            # How it meets glass, metal and stone that are clean, but not perfectly: chosen.
            r["wets"] = [25, 55]
            sources.update(heat=[IAPWS, IAPWS_P], conductivity=[WOLF, IAPWS], melt=[IAPWS_L])
            if "molten" in m:
                r["molten"] = m["molten"]
        if "soft" in m:
            a = SOFT[m["soft"]]
            (r["enthalpy"], r["phases"]), r["conductivity"] = soft(a["cp"], a["names"]), a["k"]
            sources.update(heat=a["heat"], conductivity=a["conductivity"])
        if "sheet" in m:  # what its maker says, measured near room temperature
            a = m["sheet"]
            r["enthalpy"] = [[t, round(a["cp"] * (t - 293.15), 1)] for t in (200, 293.15, a["top"])]
            r["phases"] = [("solid", 200, a["top"])]
            r["conductivity"] = [[200, a["k"]], [a["top"], a["k"]]]
            r["resistivity"] = a["rho"]
            sources["heat"] = sources["conductivity"] = [ARNOLD]
            sources["resistivity"] = [ARNOLD, ECLIPSE + ": how it grows with heat"]
        elif "k" in m:
            r["conductivity"] = pairs(K[m["k"]])
            sources["conductivity"] = [{"silica": POWELL, "alumina": POWELL, "marble": ROBERTSON}.get(m["k"], HO)]
        if "rho" in m:
            text, ref = RHO[m["rho"]]
            r["resistivity"] = [[a, b * 1e-8] for a, b in pairs(text)]
            sources["resistivity"] = [ref]
        elif m.get("metal") and "sheet" not in m:
            r["resistivity"] = [[a, float(f"{LORENZ*a/b:.4g}")] for a, b in pairs(K[m["k"]])]
            sources["resistivity"] = ["Derived from the heat conductivity with the Wiedemann-Franz law, which can be off by 40 %"]
        if m.get("metal"):
            at = np.array(r["resistivity"])
            rho = m.get("rho293", float(np.interp(293.15, at[:, 0], at[:, 1])) * 1e8) * 1e-8
            r["drude"], r["drude_miss"] = drude(nk, rho * 1e8, m["id"])
        try:
            r["xray"] = xray(m["z"])
            sources["xray"] = [NIST_X]
        except FileNotFoundError as e:
            print("  no X-ray table:", e.filename)
        if m["id"] in STIFF:
            r["stiff"], r["fades"], r["softens"], sources["stiffness"] = STIFF[m["id"]]
        if m["id"] in MELT:
            r["melt"], sources["melt"] = MELT[m["id"]]
        if "refs_more" in m:
            sources["density"] = m["refs_more"]
        if "note" in m:
            r["note"] = m["note"]
        r["sources"] = sources
        if not m.get("metal"):
            print("   passes per cm at 0.45, 0.55, 0.65 and 10 µm:", *[f"{math.exp(-4e4*math.pi*np.interp(l,[q[0] for q in nk],[q[2] for q in nk])/l):.4f}" for l in (.45,.55,.65,10)])
        jumps = [(a, b) for (a, b) in zip(r.get("enthalpy", []), r.get("enthalpy", [])[1:]) if a[0] == b[0]]
        if "vapour" in r:
            t, p = np.array([v[:2] for v in r["vapour"]]).T
            print("   boils at", round(float(1 / np.interp(math.log(101325), np.log(p), 1 / t))), "K" if p[-1] > 101325 else "K, beyond the table")
        print("  ", len(nk), "wavelengths", nk[0][0], "to", nk[-1][0], "µm;", "jumps:", [f"{a[0]:.0f} K {(b[1]-a[1])/1e3:.1f} kJ/kg" for a, b in jumps])
        out.append(r)
    xyz = [[float(x) for x in l.split(",")] for l in (ROOT / "cie/xyz.csv").read_text().split()]
    d65 = dict([float(x) for x in l.split(",")] for l in (ROOT / "cie/d65.csv").read_text().split())
    light = [[l, x, y, z, d65[l]] for l, x, y, z in xyz if 380 <= l <= 780 and l % 5 == 0]
    here = Path(__file__).resolve().parent.parent / "crates/matter/data"
    here.mkdir(parents=True, exist_ok=True)
    dump = lambda v: json.dumps(v, separators=(",", ":"), ensure_ascii=False)
    (here / "matter.json").write_text("[\n" + ",\n".join(dump(m) for m in out) + "\n]\n")
    (here / "light.json").write_text(dump(dict(columns=["nm", "x", "y", "z", "D65"], rows=light,
        sources=["CIE 1931 2 degree colour matching functions, doi 10.25039/CIE.DS.xvudnb9b", "CIE standard illuminant D65, doi 10.25039/CIE.DS.hjfjmt59"])) + "\n")


main()
