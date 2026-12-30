"""The signal traces of a board file as lines, and one bit sent over one of them. Worked out in the frequency domain; shares
no code with the program, which marches the same line in time. Reads the board file by itself.
Usage from the workspace root: .tools/venv/bin/python bench/E03/bit/send.py <board.kicad_pcb> [NET]"""
import math, re, sys
from concurrent.futures import ProcessPoolExecutor
import numpy as np

sys.path.insert(0, "bench/E03/line")
from section import C0, EPS0, charge

RHO, MU0 = 1.725e-8, 4e-7 * math.pi
# What the experiment assumes: supply of the output, its resistance, the resistance at the far end, rise, length of a bit.
VOLTS, DRIVER, END, RISE, BIT = 0.6, 50.0, 50.0, 60e-12, 312.5e-12
text = open(sys.argv[1]).read()
f = r"(-?[\d.]+)"
T = float(re.search(rf'\(layer "F.Cu" \(type "copper"\) \(thickness {f}\)', text).group(1))
H, ER, TAN = map(float, re.search(rf'\(layer "dielectric 1".*?\(thickness {f}\).*?\(epsilon_r {f}\) \(loss_tangent {f}\)', text).groups())
names = dict(re.findall(r'\(net (\d+) "([^"]*)"\)', text))
ways = {}
for x, y, u, v, w, net in re.findall(rf'\(segment \(start {f} {f}\) \(end {f} {f}\) \(width {f}\) \(layer "F.Cu"\) \(net (\d+)\)', text):
    ways.setdefault(names[net], []).append((float(w), math.dist((float(x), float(y)), (float(u), float(v)))))


def limit(w, h, t, er):
    """Capacitance per metre at two grids, carried on to an infinitely fine one."""
    a, b = (charge(w, h, t, er, n) for n in (32, 64))
    return 2 * b - a


def strip(w):
    """Impedance, permittivity, resistance over the root of the frequency, and the loss angle of the whole section."""
    c, c0 = limit(w, H, T, ER), limit(w, H, T, 1.0)
    henries = lambda d: 1 / (C0 ** 2 * limit(w - 2 * d, H + 2 * d, T - 2 * d, 1.0))
    # A current that keeps to the skin is as if every wall stood back by half the skin depth (Wheeler).
    d = 1e-3
    skin = math.sqrt(math.pi * MU0 * RHO) / MU0 * (henries(d) - henries(-d)) / (2 * d * 1e-3)
    e = 0.02
    angle = TAN * (limit(w, H, T, ER * (1 + e)) - limit(w, H, T, ER * (1 - e))) / (2 * e) / c
    return dict(ohms=1 / (C0 * math.sqrt(c * c0)), eps=c / c0, skin=skin, angle=angle, r0=RHO / (w * T * 1e-6),
                L=1 / (C0 ** 2 * c0), C=c)


def send(way, s, n=1 << 16, span=40e-9, lossy=True):
    """Volts at the end over time. The bit's front passes half its height at time 0."""
    t = np.arange(n) * span / n - 2e-9
    ramp = lambda t: np.clip(t / RISE + 0.5, 0, 1)
    V = np.fft.rfft(VOLTS * (ramp(t) - ramp(t - BIT)))
    jw = 2j * math.pi * np.arange(len(V)) / span
    jw[0] = 1e-3j
    a, b, c, d = 1, DRIVER, 0, 1                                        # a chain of two-ports, the driver first
    for w, long in way:
        k = s[w]
        z = jw * k["L"]
        y = jw * k["C"]
        if lossy:
            # R sqrt(f) and as much reactance: (1 + j) R sqrt(f) = R sqrt(2 / 2 pi) sqrt(j w). A constant loss angle
            # needs a permittivity that falls slowly with frequency; it has the drawn value at 1 GHz.
            z = z + k["r0"] + k["skin"] / math.sqrt(math.pi) * np.sqrt(jw)
            y = y * (jw / (2 * math.pi * 1e9)) ** (-2 / math.pi * math.atan(k["angle"]))
        g, zc = np.sqrt(z * y) * long * 1e-3, np.sqrt(z / y)
        A, B, C, D = np.cosh(g), zc * np.sinh(g), np.sinh(g) / zc, np.cosh(g)
        a, b, c, d = a * A + b * C, a * B + b * D, c * A + d * C, c * B + d * D
    return t, np.fft.irfft(V / (a + b / END), n)


def passes(t, v, level):
    k = int(np.argmax(v >= level))
    return t[k - 1] + (level - v[k - 1]) / (v[k] - v[k - 1]) * (t[k] - t[k - 1])


if __name__ == "__main__":
    net = sys.argv[2] if len(sys.argv) > 2 else "DQ0"
    signals = {k: v for k, v in ways.items() if k not in ("GND", "VDD", "TDR")}
    widths = sorted({w for v in signals.values() for w, _ in v})
    with ProcessPoolExecutor(4) as pool:
        s = dict(zip(widths, pool.map(strip, widths)))
    for w in widths:
        k = s[w]
        print(f"{w} mm wide: {k['ohms']:.2f} ohm, permittivity {k['eps']:.4f}, {math.sqrt(k['eps']) / C0 * 1e9:.4f} ps per mm, "
              f"{k['r0'] * 1e-3 * 1e3:.4f} mohm per mm at rest, {k['skin'] * math.sqrt(1e9):.2f} ohm per m at 1 GHz, loss angle {k['angle']:.5f}")
    for name, way in sorted(signals.items()):
        long = {w: sum(l for v, l in way if v == w) for w in widths}
        delay = sum(l * 1e-3 * math.sqrt(s[w]["eps"]) / C0 for w, l in long.items())
        ohms = sum(l * 1e-3 * s[w]["r0"] for w, l in long.items())
        neper = sum(l * 1e-3 * (s[w]["skin"] * math.sqrt(1.6e9) / s[w]["ohms"] / 2 + math.pi * 1.6e9 * math.sqrt(s[w]["eps"]) / C0 * s[w]["angle"]) for w, l in long.items())
        print(f"{name}: narrow {long[widths[0]]:.4f} mm, wide {long[widths[-1]]:.4f} mm, {delay * 1e12:.3f} ps, {ohms * 1e3:.3f} mohm, {neper * 20 / math.log(10):.4f} dB at 1.6 GHz")
    t, v = send(signals[net], s)
    half = VOLTS * END / (DRIVER + END) / 2
    came = passes(t, v, half)
    plain = send(signals[net], s, lossy=False)
    print(f"{net}: half the height arrives after {came * 1e12:.2f} ps, without loss after {passes(*plain, half) * 1e12:.2f} ps; "
          f"most {v.max() * 1e3:.2f} mV; middle of the bit {np.interp(came + BIT / 2, t, v) * 1e3:.2f} mV")
    print("time after leaving in ps and volts at the end in mV:", ", ".join(f"{p} {np.interp(p * 1e-12, t, v) * 1e3:.2f}" for p in (300, 360, 375, 390, 420, 480, 540, 660, 690, 705, 750, 900, 1200)))
