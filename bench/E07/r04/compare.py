"""Compare the four R04 arms. Exits 1 if any gate fails. Usage: compare.py RAWDIR
Xyce's curves are stored files, in the folder xyce beside RAWDIR. xyce/run.sh makes them again."""
import hashlib, json, sys
import numpy as np

raw = sys.argv[1]
gates = []


def gate(name, unit, value, limit, expected=0.0):
    ok = bool(abs(value - expected) <= limit)
    gates.append(dict(name=name, unit=unit, expected=expected, actual=float(value), limit=limit, passed=ok))
    print(f"{'pass' if ok else 'FAIL'}  {name:<66} {value:.6g} {unit}, expected {expected:g} within {limit:g}")


def rust(n):
    a = np.genfromtxt(f"{raw}/gnostic/{n}.csv", delimiter=",", comments="#", skip_header=0)
    return a[~np.isnan(a[:, 0])][:, 0] * 1e-15, a[~np.isnan(a[:, 0])][:, 1:]


def spice(n):
    a = np.loadtxt(f"{raw}/ngspice/{n}.txt", skiprows=1)
    return a[:, 0], a[:, 1:]


def equations(n):
    a = np.loadtxt(f"{raw}/equations/{n}.csv", delimiter=",", skiprows=1)
    return a[:, 0], a[:, 1:]


sums = dict(reversed(l.split()) for l in open(f"{raw}/../xyce/SHA256SUMS"))


def xyce(n):
    name, columns = (f"{n}.csv", slice(1, None)) if n.startswith("bit") else ("lines.csv", LINES[n])
    data = open(f"{raw}/../xyce/{name}", "rb").read()
    if hashlib.sha256(data).hexdigest() != sums[name]:
        sys.exit(f"xyce/{name} is not the file that was stored")
    a = np.loadtxt(data.decode().splitlines(), delimiter=",", skiprows=1)
    return a[:, 0], a[:, columns]


LINES = {"line-matched": slice(1, 3), "line-open": slice(3, 5), "line-short": slice(5, 7)}


def noted(n, key):
    return float(next(l for l in open(f"{raw}/gnostic/{n}.csv") if l.startswith(f"# {key} ")).split()[-1])


def cross(t, v, level, up, after=0.0):
    s = 1 if up else -1
    d = s * (v - level)
    k = next(k for k in range(1, len(t)) if t[k] > after and d[k - 1] < 0 <= d[k])
    return t[k - 1] + (t[k] - t[k - 1]) * d[k - 1] / (d[k - 1] - d[k])


delay = 0.1 * np.sqrt(3) / 299792458
arms = dict(gnostic=rust, ngspice=spice, equations=equations, Xyce=xyce)
for name, gamma in [("matched", 0), ("open", 1), ("short", -1)]:
    for arm, load in arms.items():
        t, v = load(f"line-{name}")
        far = 0.5 * (1 + gamma)
        gate(f"line {name}, {arm}: near level before the echo", "V", np.interp(delay, t, v[:, 0]), 1e-6, 0.5)
        gate(f"line {name}, {arm}: near level after the echo", "V", np.interp(2.8 * delay, t, v[:, 0]), 1e-6, 0.5 + 0.5 * gamma)
        gate(f"line {name}, {arm}: far level", "V", np.interp(2 * delay, t, v[:, 1]), 1e-6, far)
        if far:
            gate(f"line {name}, {arm}: half-way arrival", "ps", (cross(t, v[:, 1], far / 2, True) - 5e-12) * 1e12, 1, delay * 1e12)

names = ["BL", "BLB", "cell"]
# The references are sampled every 5 ps or finer, so they are read at gnostic's sample times and not the other way round.
energy = {}
for bit, up in [("one", True), ("zero", False)]:
    seen = {}
    grid = rust(f"bit-{bit}")[0]
    for arm, load in arms.items():
        t, v = load(f"bit-{bit}")
        seen[arm] = np.array([np.interp(grid, t, v[:, k]) for k in range(3)])
        want = 0.5 + (0.5 if up else -0.5) / 11
        gate(f"bit {bit}, {arm}: shared level on the bit line at 6 ns", "V", np.interp(6e-9, t, v[:, 0]), 1e-4, want)
        gate(f"bit {bit}, {arm}: cell at the end", "V", v[-1, 2], 1e-3, 1.0 if up else 0.0)
        # From just before the amplifiers start to the closing of the row.
        if arm == "gnostic":
            e = noted(f"bit-{bit}", "supply_during_restore_J")
        elif arm in ("ngspice", "Xyce"):
            m = (t >= 6e-9) & (t <= 32e-9)
            e = np.trapezoid(-v[m, 6], t[m])
            if arm == "Xyce":
                # Its netlist also adds the energy up by itself, as the voltage of a capacitor: 1 V for 1 pJ.
                own = np.diff(np.interp([6e-9, 32e-9], t, v[:, 7]))[0] * 1e3
                gate(f"bit {bit}, Xyce: energy added up inside the netlist", "fJ", own, 0.005 * e * 1e15, e * 1e15)
        else:
            e = np.diff(np.interp([6e-9, 32e-9], t, v[:, 6]))[0]
        energy[arm, bit] = e
        seen[arm, "restored"] = cross(t, v[:, 2], 0.95 if up else 0.05, up, 6.5e-9)
    for one, other in [("gnostic", "ngspice"), ("gnostic", "equations"), ("gnostic", "Xyce"), ("ngspice", "Xyce"), ("equations", "Xyce")]:
        for k, n in enumerate(names):
            gate(f"bit {bit}, {one} against {other}: largest difference of {n}", "mV",
                 np.abs(seen[one][k] - seen[other][k]).max() * 1e3, 1)
        gate(f"bit {bit}, {one} against {other}: restore time", "ps", (seen[one, "restored"] - seen[other, "restored"]) * 1e12, 5)
        a, b = energy[one, bit], energy[other, bit]
        against = "" if one == "gnostic" else f" against {one}"
        gate(f"bit {bit}, {other}: supply energy during restore{against}", "fJ", b * 1e15, 0.005 * a * 1e15, a * 1e15)
a, b = [np.genfromtxt(f"{raw}/{w}/lost-below.csv", delimiter=",", comments="#", skip_header=k)[-2:, 1] for w, k in [("gnostic", 2), ("equations", 1)]]
for m, x, y in zip((0, 10), a, b):
    gate(f"mismatch {m} mV: cell voltage where a one is lost, against equations", "mV", (x - y) * 1e3, 1)
n = sum(g["passed"] for g in gates)
print(f"{n} of {len(gates)} gates passed")
json.dump(gates, open(f"{raw}/../gates.json", "w"), indent=1)
sys.exit(n != len(gates))
