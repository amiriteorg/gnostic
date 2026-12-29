"""Compare the three R04 arms. Exits 1 if any gate fails. Usage: compare.py RAWDIR"""
import json, sys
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


def noted(n, key):
    return float(next(l for l in open(f"{raw}/gnostic/{n}.csv") if l.startswith(f"# {key} ")).split()[-1])


def cross(t, v, level, up, after=0.0):
    s = 1 if up else -1
    d = s * (v - level)
    k = next(k for k in range(1, len(t)) if t[k] > after and d[k - 1] < 0 <= d[k])
    return t[k - 1] + (t[k] - t[k - 1]) * d[k - 1] / (d[k - 1] - d[k])


delay = 0.1 * np.sqrt(3) / 299792458
arms = dict(gnostic=rust, ngspice=spice, equations=equations)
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
        elif arm == "ngspice":
            m = (t >= 6e-9) & (t <= 32e-9)
            e = np.trapezoid(-v[m, 6], t[m])
        else:
            e = np.diff(np.interp([6e-9, 32e-9], t, v[:, 6]))[0]
        energy[arm, bit] = e
        seen[arm, "restored"] = cross(t, v[:, 2], 0.95 if up else 0.05, up, 6.5e-9)
    for other in ["ngspice", "equations"]:
        for k, n in enumerate(names):
            gate(f"bit {bit}, gnostic against {other}: largest difference of {n}", "mV",
                 np.abs(seen["gnostic"][k] - seen[other][k]).max() * 1e3, 1)
        gate(f"bit {bit}, gnostic against {other}: restore time", "ps", (seen["gnostic", "restored"] - seen[other, "restored"]) * 1e12, 5)
        a, b = energy["gnostic", bit], energy[other, bit]
        gate(f"bit {bit}, {other}: supply energy during restore", "fJ", b * 1e15, 0.005 * a * 1e15, a * 1e15)
a, b = [np.genfromtxt(f"{raw}/{w}/lost-below.csv", delimiter=",", comments="#", skip_header=k)[-2:, 1] for w, k in [("gnostic", 2), ("equations", 1)]]
for m, x, y in zip((0, 10), a, b):
    gate(f"mismatch {m} mV: cell voltage where a one is lost, against equations", "mV", (x - y) * 1e3, 1)
n = sum(g["passed"] for g in gates)
print(f"{n} of {len(gates)} gates passed")
json.dump(gates, open(f"{raw}/../gates.json", "w"), indent=1)
sys.exit(n != len(gates))
