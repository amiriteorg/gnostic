"""Does a rough wall jump when the eye goes farther away? Waves are drawn as shape where a pixel can show them and as a spread of slopes where
it cannot. One patch of the board, always the same, in steps of 1.1: its brightness may not leave the line through its neighbours by more
than 2 %. The output is zoom.txt.

python3 zoom.py PROGRAM FOLDER [quick] > zoom.txt      about two minutes, `quick` leaves out the reference
PROGRAM is gnostic-cli, FOLDER takes the pictures; run it from the root of the repository.

The first patch for the wall was 90 um wide and ended on the plating. From far away the plating is one pixel wide, so that patch gave steps of
up to 2.5 % that came from where its rim fell between the pixels. This one begins and ends where neighbouring places look alike.
"""
import concurrent.futures as cf
import subprocess
import sys

import numpy as np

CLI, OUT = sys.argv[1:3]
# View, turn, tilt, half the angle it is wide, lamp, patch in m beside the point the eye turns around: middle, half its size
# (across, up), and the sizes of a pixel on the board.
CASES = {
    "wall": ("Via", 0.12, 1.38, 0.056, "-96.9,-10.9,10,0.02", (-190e-6, 0.0), (130e-6, 100e-6), [1e-6 * 1.1**k for k in range(37)]),
    "foil": ("Return plane from below", 0.5, 2.45, 0.31, "-100,-55,8,0.10", (-480e-6, 0.0), (90e-6, 60e-6), [1.5e-6 * 1.1**k for k in range(33)]),
}


def draw(job):
    name, pixel, samples, cpu = job
    view, lamp, middle, size = [CASES[name][k] for k in (0, 4, 5, 6)]
    # No more of a picture than the patch needs, seen from as far away as a whole one.
    w, h = [2 * int(np.ceil(1.3 * (abs(m) + s) / pixel / 2)) + 8 for m, s in zip(middle, size)]
    file = f"{OUT}/{name}-{pixel * 1e9:.0f}{'-cpu' if cpu else ''}.f32"
    subprocess.run(["nice", "-n", "10", CLI, "picture", view, "--size", f"{w}x{h}", "--samples", str(samples), "--lamp", lamp, "--across", repr(pixel * w), "--out", file] + ["--cpu"] * cpu, check=True, capture_output=True)
    return patch(np.fromfile(file, "<f4").reshape(h, w, -1)[..., :3].astype(float), name, pixel * w, h / w)


def patch(a, name, across, aspect):
    """Mean over the patch, every place of it read between the four pixels around it. It lies in the plane of the cut."""
    _, turn, tilt, half, _, middle, size, _ = CASES[name]
    back = np.array([np.sin(turn) * np.sin(tilt), -np.cos(turn) * np.sin(tilt), np.cos(tilt)])
    into = -back
    right = np.cross(into, [0, 0, 1])
    right /= np.linalg.norm(right)
    up = np.cross(right, into)
    far = 0.5 * across / np.tan(half)
    u, v = np.meshgrid(np.linspace(-1, 1, 181) * size[0] + middle[0], np.linspace(-1, 1, 121) * size[1] + middle[1])
    # On an upright cut along x and z, on a level one along x and y.
    at = np.stack([u, 0 * u, v], -1) if name == "wall" else np.stack([u, v, 0 * u], -1)
    d = at - back * far
    deep = d @ into
    x, y = d @ right / deep / np.tan(half), d @ up / deep / np.tan(half) / aspect
    h, w = a.shape[:2]
    p, q = (0.5 * (x + 1) * w - 0.5).clip(0, w - 1.001), (0.5 * (1 - y) * h - 0.5).clip(0, h - 1.001)
    i, j = p.astype(int), q.astype(int)
    f, g = (p - i)[..., None], (q - j)[..., None]
    return ((1 - g) * ((1 - f) * a[j, i] + f * a[j, i + 1]) + g * ((1 - f) * a[j + 1, i] + f * a[j + 1, i + 1])).mean((0, 1))


def main():
    jobs = [(n, p, 256 if p < 3e-6 else 1024 if p < 9e-6 else 8192, False) for n, c in CASES.items() for p in c[7]]
    slow = [] if "quick" in sys.argv else [(n, c[7][k], 64 if k < 20 else 1024, True) for n, c in CASES.items() for k in (8, 16, 24, 32)]
    with cf.ThreadPoolExecutor(3) as pool:
        got = dict(zip(jobs, pool.map(draw, jobs)))
    with cf.ThreadPoolExecutor(2) as pool:
        exact = dict(zip(slow, pool.map(draw, slow)))
    print("# Green light of one patch, in shares of its value from close by; beyond: how far it leaves the line through its two neighbours")
    for n in CASES:
        y = np.array([got[j][1] for j in jobs if j[0] == n])
        off = np.concatenate([[0], y[1:-1] / (0.5 * (y[2:] + y[:-2])) - 1, [0]])
        print(f"{n}: {y[0]:.4f} from close by, {y[-1] / y[0]:.3f} of it from far away; largest step beyond the trend {100 * abs(off).max():.2f} %, by the rule {'a MISS' if abs(off).max() > 0.02 else 'a hit'}")
        for p, a, b in zip(CASES[n][7], y / y[0], off):
            extra = next((f"   reference over screen {exact[j][1] / got[k][1]:.4f}" for j in slow for k in jobs if j[:2] == (n, p) == k[:2]), "")
            print(f"  pixel {p * 1e6:6.2f} um   {a:.4f}   {100 * b:+.2f} %{extra}")


if __name__ == "__main__":
    main()
