"""Steady heat in the drawn board and package as a three-dimensional field, against the three warm bodies of a run.
Usage from the workspace root: .tools/venv/bin/python bench/E08/heat/field.py <run folder> <out.json>
Finite volumes on a graded grid. Reads the board file by itself and shares no code with the Rust side."""
import json, re, sys, time
from concurrent.futures import ThreadPoolExecutor
import numpy as np
from PIL import Image, ImageDraw
from scipy.sparse import coo_matrix, diags
from scipy.sparse.linalg import cg

RUN, OUT = sys.argv[1], sys.argv[2]
RHOC = dict(si=1.63e6, cu=3.45e6, fr4=1.9e6, mould=1.7e6, solder=1.7e6, air=0.0)
K = dict(si=148.0, cu=401.0, fr4=0.3, mould=0.8, solder=58.0, air=0.0)
W, H, PX = 120.0, 40.0, 50                              # millimetres; pixels per millimetre
text = open("fixtures/board-read-01/board.kicad_pcb").read()
part = json.load(open("fixtures/board-read-01/memory-36.json"))
UX, UY = map(float, re.search(r'\(footprint "gnostic:memory-36" \(layer "F\.Cu"\) \(uuid "[^"]+"\) \(at (\S+) (\S+)', text).groups())
WINDOW = 4.0                                            # half the width around the package that is cut finely
receipt, summary = (json.load(open(f"{RUN}/{n}.json")) for n in ("run", "summary"))
BODY, COPPER = receipt["derived"]["bodies"], ["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"]
THICK = [0.035, 0.2, 0.035, 1.0, 0.035, 0.2, 0.035]     # bottom to top
cycle_s = 46e-9


def pictures():
    """Copper of each layer, and the plated barrels, as area seen from above."""
    im = {n: Image.new("L", (int(W * PX), int(H * PX))) for n in COPPER + ["barrel"]}
    dr = {n: ImageDraw.Draw(i) for n, i in im.items()}
    f = r"(-?[\d.]+)"
    disc = lambda d, x, y, r, v=1: d.ellipse([(x - r) * PX, (y - r) * PX, (x + r) * PX, (y + r) * PX], fill=v)
    for layer, pts in re.findall(r'\(filled_polygon \(layer "([^"]+)"\) \(pts ([^\n]+)\)\)', text):
        dr[layer].polygon([(float(a) * PX, float(b) * PX) for a, b in re.findall(rf"\(xy {f} {f}\)", pts)], fill=1)
    for x, y, u, v, w, layer in re.findall(rf'\(segment \(start {f} {f}\) \(end {f} {f}\) \(width {f}\) \(layer "([^"]+)"', text):
        x, y, u, v, w = map(float, (x, y, u, v, w))
        dr[layer].line([(x * PX, y * PX), (u * PX, v * PX)], fill=1, width=max(1, round(w * PX)))
    for x, y, turn, body in re.findall(rf'\(footprint "[^"]+" \(layer "F\.Cu"\) \(uuid "[^"]+"\) \(at {f} {f} {f}\)(.*?)\n\)', text, re.S):
        for kind, shape, px, py, w, h in re.findall(rf'\(pad "[^"]+" (\w+) (\w+) \(at {f} {f}[^)]*\) \(size {f} {f}\)', body):
            u, v, w, h = map(float, (px, py, w, h))
            if round(float(turn)) == 90:
                u, v, w, h = v, -u, h, w
            u, v = u + float(x), v + float(y)
            for layer in COPPER if kind == "thru_hole" else ["F.Cu"]:
                if shape == "circle":
                    disc(dr[layer], u, v, w / 2)
                else:
                    dr[layer].rectangle([(u - w / 2) * PX, (v - h / 2) * PX, (u + w / 2) * PX - 1, (v + h / 2) * PX - 1], fill=1)
    for x, y, size, drill in re.findall(rf"\(via \(at {f} {f}\) \(size {f}\) \(drill {f}\)", text):
        x, y, r = float(x), float(y), float(drill) / 2
        disc(dr["barrel"], x, y, r + 0.025)
        disc(dr["barrel"], x, y, r, 0)
    return {n: np.asarray(i, float) for n, i in im.items()}


def grid(centre, half, size, h):
    """Fine around the package, then each cell a quarter wider than the last."""
    def out(a, b):
        steps, d = [], h
        while sum(steps) + d < b - a:
            d *= 1.25
            steps.append(d)
        return np.array(steps) * (b - a) / sum(steps)
    left, right = out(0, centre - half), out(centre + half, size)
    mid = np.full(round(2 * half / h), h)
    return np.concatenate([[0], np.cumsum(np.concatenate([left[::-1], mid, right]))])


def solve(h, film, watts, art):
    xs, ys = grid(UX, WINDOW, W, h), grid(UY, WINDOW, H, h)
    nx, ny = len(xs) - 1, len(ys) - 1
    cx, cy = (xs[1:] + xs[:-1]) / 2 - UX, UY - (ys[1:] + ys[:-1]) / 2
    X, Y = np.meshgrid(cx, cy, indexing="ij")

    def share(p):
        s = np.pad(p.cumsum(0).cumsum(1), ((1, 0), (1, 0)))
        i, j = np.rint(xs * PX).astype(int), np.rint(ys * PX).astype(int)
        a = s[np.ix_(j, i)]
        return ((a[1:, 1:] - a[:-1, 1:] - a[1:, :-1] + a[:-1, :-1]) / np.outer(np.diff(j), np.diff(i))).T

    def discs(points, r):
        n, f = 8, np.zeros((nx, ny))
        for a in range(n):
            for b in range(n):
                sx, sy = X + (a + .5 - n / 2) / n * np.diff(xs)[:, None], Y - (b + .5 - n / 2) / n * np.diff(ys)[None]
                for p in points:
                    f += (np.hypot(sx - p["at"][0], sy - p["at"][1]) < r) / n / n
        return f

    def box(size, at=(0.0, 0.0)):
        return ((abs(X - at[0]) < size[0] / 2) & (abs(Y - at[1]) < size[1] / 2)).astype(float)

    mix = lambda f, a, b: np.stack([f * q[a] + (1 - f) * q[b] for q in (K, RHOC)])
    only = lambda f, a: np.stack([f * q[a] for q in (K, RHOC)])
    foot, die = box(part["substrate"]["size"]), box(part["die"]["size"], part["die"]["at"])
    barrel = share(art["barrel"])
    dz, kx, tag = [], [], []
    def layer(t, n, k, name):
        for _ in range(n):
            dz.append(t / n), kx.append(k), tag.append(name)
    for t, name in zip(THICK, ["B.Cu", None, "In2.Cu", None, "In1.Cu", None, "F.Cu"]):
        if name:
            layer(t, 1, mix(np.clip(share(art[name]) + barrel, 0, 1), "cu", "fr4"), "board")
        else:
            layer(t, 4 if t > 0.5 else 2, mix(barrel, "cu", "fr4"), "board")
    s, d, m = part["substrate"], part["die"], part["mould"]
    layer(part["ball"]["height"], 2, only(discs(part["balls"], part["ball"]["pad_diameter"] / 2), "solder"), "balls")
    layer(s["thickness"], 3, foot * mix(discs(part["balls"], s["via_diameter"] / 2), "cu", "fr4"), "package")
    # The traces on top of the substrate, from each ball's via to its bump.
    # Drawn at 400 pixels per millimetre, by distance from the middle line, so that the width is right.
    F = 400
    ux, uy = UX - WINDOW, UY - WINDOW
    g = (np.arange(int(2 * WINDOW * F)) + 0.5) / F - WINDOW
    gx, gy = np.meshgrid(g, -g)
    pic = np.zeros(gx.shape, bool)
    for q in part["traces"]["routes"]:
        for (x, y), (u, v) in zip(q["points"], q["points"][1:]):
            r = q["width"] / 2
            i0, i1 = (int((min(x, u) - r + WINDOW) * F) - 1, int((max(x, u) + r + WINDOW) * F) + 2)
            j0, j1 = (int((WINDOW - max(y, v) - r) * F) - 1, int((WINDOW - min(y, v) + r) * F) + 2)
            sx, sy = gx[j0:j1, i0:i1], gy[j0:j1, i0:i1]
            t = np.clip(((sx - x) * (u - x) + (sy - y) * (v - y)) / ((u - x) ** 2 + (v - y) ** 2), 0, 1)
            pic[j0:j1, i0:i1] |= np.hypot(sx - x - t * (u - x), sy - y - t * (v - y)) < r
    sums = np.pad(pic.astype(float).cumsum(0).cumsum(1), ((1, 0), (1, 0)))
    i, j = (np.clip(np.rint((q - o) * F), 0, len(g)).astype(int) for q, o in ((xs, ux), (ys, uy)))
    some = sums[np.ix_(j, i)]
    trace = ((some[1:, 1:] - some[:-1, 1:] - some[1:, :-1] + some[:-1, :-1]) / np.maximum(np.outer(np.diff(j), np.diff(i)), 1)).T
    layer(part["traces"]["thickness"], 1, foot * mix(trace, "cu", "mould"), "package")
    layer(part["bump"]["height"], 1, foot * mix(discs(part["bumps"], part["bump"]["diameter"] / 2), "cu", "mould"), "package")
    layer(d["thickness"], 3, foot * mix(die, "si", "mould"), "die")
    layer(m["thickness"] - d["thickness"], 3, only(foot, "mould"), "package")
    (k, rhoc), dz = np.stack(kx, 3), np.array(dz)
    nz = len(dz)
    dx, dy, mm = np.diff(xs), np.diff(ys), 1e-3
    live = k > 0
    index = np.full(k.shape, -1)
    index[live] = np.arange(live.sum())
    rows, cols, vals = [], [], []
    diagonal, rhs = np.zeros(live.sum()), np.zeros(live.sum())

    def join(a, b, g):
        ok = (a >= 0) & (b >= 0)
        a, b, g = a[ok], b[ok], g[ok]
        rows.extend([a, b]), cols.extend([b, a]), vals.extend([-g, -g])
        np.add.at(diagonal, a, g), np.add.at(diagonal, b, g)
    D = [dx[:, None, None], dy[None, :, None], dz[None, None, :]]
    area = [D[1] * D[2], D[0] * D[2], D[0] * D[1]]
    with np.errstate(divide="ignore", invalid="ignore"):
        for ax in range(3):
            half = np.broadcast_to(D[ax] / 2, k.shape) / np.where(live, k, np.nan)
            face = np.broadcast_to(area[ax], k.shape)
            low, high = (tuple(slice(None, -1) if a == ax else slice(None) for a in range(3)),
                         tuple(slice(1, None) if a == ax else slice(None) for a in range(3)))
            join(index[low], index[high], np.nan_to_num(face[low] / (half[low] + half[high])) * mm)
    tag = np.array(tag)
    top = np.where(tag == "board")[0][-1]
    plan = dx[:, None] * dy[None]
    air = np.zeros(k.shape)                                   # W/K straight to the air
    under = foot > 0
    air[:, :, 0] += plan
    air[:, :, top] += plan * ~under
    air[:, :, -1] += plan * under
    first = np.where(tag == "die")[0][0]
    side = np.zeros(k.shape)
    for z in range(first, nz):
        e = under
        side[:-1, :, z] += (e[:-1] & ~e[1:]) * dy * dz[z]
        side[1:, :, z] += (e[1:] & ~e[:-1]) * dy * dz[z]
        side[:, :-1, z] += (e[:, :-1] & ~e[:, 1:]) * dx[:, None] * dz[z]
        side[:, 1:, z] += (e[:, 1:] & ~e[:, :-1]) * dx[:, None] * dz[z]
    g_air = film * (air + side) * mm * mm
    diagonal += g_air[live]
    source = np.zeros(k.shape)                                # in the lowest third of the die, where its circuits are
    source[:, :, first] = die * plan
    source *= watts / source.sum()
    rhs += source[live]
    n = live.sum()
    A = coo_matrix((np.concatenate(vals), (np.concatenate(rows), np.concatenate(cols))), (n, n)).tocsr() + diags(diagonal)
    inverse = diags(1 / diagonal)
    volume = D[0] * D[1] * D[2] * np.ones(k.shape) * mm**3
    silicon = live & (tag == "die")[None, None, :] & (die > 0)[:, :, None]
    boards = live & (tag == "board")[None, None, :]
    # What a slower-changing board looks like from the package: rings around it.
    ring = np.hypot(X, Y)[:, :, None] * np.ones(k.shape)
    label = np.full(k.shape, 1)
    label[silicon] = 0
    for n_ring, r in enumerate(RINGS):
        label[boards & (ring >= r)] = 2 + n_ring
    return dict(A=A, rhs=rhs, inverse=inverse, live=live, g_air=g_air[live], c=(rhoc * volume)[live], label=label[live],
                pairs=(np.concatenate(rows), np.concatenate(cols), -np.concatenate(vals)), cells=int(n), step_mm=h, watts=watts)


RINGS = [0.0, 5.0, 12.0, 30.0]


def steady(m):
    rise, info = cg(m["A"], m["rhs"], rtol=1e-9, M=m["inverse"], maxiter=60000)
    assert info == 0
    return rise


def reduce(m, T, count):
    """Bodies that give the field's mean temperatures at rest: heat flow between two over the gap between their means."""
    l, c = m["label"], m["c"]
    C = np.bincount(l, c, count)
    mean = np.bincount(l, c * T, count) / C
    a, b, g = m["pairs"]
    flow = np.zeros((count, count))
    np.add.at(flow, (l[a], l[b]), g * (T[a] - T[b]))
    G = np.zeros((count, count))
    for i in range(count):
        for j in range(count):
            if i != j and abs(flow[i, j]) > 1e-9 * m["watts"]:
                G[i, j] = flow[i, j] / (mean[i] - mean[j])
    out = np.bincount(l, m["g_air"] * T, count) / mean
    return C, G, out, mean


def means(m, T):
    return np.bincount(m["label"], m["c"] * T, 6) / np.bincount(m["label"], m["c"], 6)


def warm(m, watts, times):
    """The field from cold, by implicit Euler with steps that grow, and again with twice as many."""
    def march(n):
        T, out, marks = np.zeros(m["cells"]), [], [0.0]
        for a in times:
            marks += list(marks[-1] + (a - marks[-1]) * np.linspace(1 / n, 1, n) ** 1.5)
        for a, b in zip(marks, marks[1:]):
            M = diags(m["c"] / (b - a)) + m["A"]
            T, info = cg(M, m["rhs"] + m["c"] / (b - a) * T, x0=T, rtol=1e-8, M=diags(1 / M.diagonal()))
            assert info == 0
            if b in times:
                out.append(means(m, T))
        return np.array(out)
    with ThreadPoolExecutor(2) as pool:
        whole, half = pool.map(march, (6, 12))
    return 2 * half - whole, float(abs(half - whole).max())     # first order, so this removes most of the error


if __name__ == "__main__":
    clock, art, asked = time.time(), pictures(), receipt["experiment"]["parameters"]
    film, begin = asked["heat.h_W_m2K"], asked["heat.start_K"]
    rows = np.array(summary["warming"])
    times = [m["seconds"] for m in summary["moments"][1:]]
    run = np.array([rows[abs(rows[:, 0] - t).argmin(), 1:] - begin for t in times])
    last, q = summary["moments"][-1], summary["models"][-1]
    # The run's power at its last read, held constant here.
    d = [last[k] - c for k, c in zip(("board_k", "package_k", "die_k"), q["centre"])]
    watts = (q["at_centre"][2] + sum(x * (s[2] + x * b[2]) for x, s, b in zip(d, q["slope"], q["bend"]))) / cycle_s
    grids = [0.1, 0.05, 0.025]

    def rest(h):
        m = solve(h, film, watts, art)
        return m, steady(m)
    with ThreadPoolExecutor(4) as pool:
        jobs = [pool.submit(rest, h) for h in grids]
        slow = pool.submit(lambda: warm(solve(0.1, film, watts, art), watts, times))
        fields, (field_t, step_error) = [j.result() for j in jobs], slow.result()
    out = dict(command=" ".join(["field.py", "<run>", "<out.json>"]), film=film, watts=watts, steady=[], warming=[],
               bodies=["die", "package", "board to 5 mm", "board to 12 mm", "board to 30 mm", "board beyond"])
    show = lambda v: " ".join(f"{x:7.3f}" for x in v)
    print(f"{watts * 1e3:.2f} mW in the die, h = {film:g} W/m2K. Kelvin above the start: " + ", ".join(out["bodies"]))
    for h, (m, T) in zip(grids, fields):
        a, lost = means(m, T), float((m["g_air"] * T).sum() / watts)
        out["steady"].append(dict(step_mm=h, cells=m["cells"], out=lost, means=a.tolist()))
        print(f"at rest, step {h:<5} mm, {m['cells']:>6} cells, {lost:.7f} of the heat reached the air  {show(a)}")
    # Time runs on the coarse grid, so its warming is scaled by what the finest grid says about rest.
    scale = means(*fields[-1]) / means(*fields[0])
    for t, a, b in zip(times, field_t * scale, run):
        out["warming"].append(dict(seconds=t, field=a.tolist(), run=b.tolist()))
        print(f"{t:5.0f} s  field {show(a)}\n         run   {show(b)}")
    out["time_step_error_k"], out["seconds"] = step_error, round(time.time() - clock, 1)
    json.dump(out, open(OUT, "w"), indent=1)
    print(f"time steps halved: {step_error:.3f} K before extrapolation. {out['seconds']} s")
