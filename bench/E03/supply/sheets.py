"""Resistance of the supply plane and of the ground sheets between connector and memory, joined by their barrels. Square
cells; shares no code with the program and reads the board file by itself. Without the short tracks at the balls.
Usage from the workspace root: .tools/venv/bin/python bench/E03/supply/sheets.py <board.kicad_pcb> <VDD or GND> [step in mm] [layer to leave out]"""
import re, sys, time
import numpy as np
from PIL import Image, ImageDraw
from scipy.sparse import coo_matrix, diags
from scipy.sparse.linalg import cg
net, h = sys.argv[2], float(sys.argv[3]) if len(sys.argv) > 3 else 0.1
without = sys.argv[4] if len(sys.argv) > 4 else None
text = open(sys.argv[1]).read()
W, H, S = 120, 40, 4; P = S / h; RHO = 1.725e-8; T = 35e-6; WALL = 25e-6
f = r"(-?[\d.]+)"
nets = {n: k for k, n in re.findall(r'\(net (\d+) "([^"]*)"\)', text)}
def sheets(net):
    out = {}
    for name, layer, body in re.findall(r'\(zone \(net \d+\) \(net_name "([^"]*)"\) \(layer "([^"]+)"\)(.*?)(?=\n\(zone|\Z)', text, re.S):
        if name != net or layer == without:
            continue
        im = out.setdefault(layer, Image.new("L", (int(W * P), int(H * P))))
        for pts in re.findall(r'\(filled_polygon \(layer "[^"]+"\) \(pts ([^\n]+)\)\)', body):
            ImageDraw.Draw(im).polygon([(float(a) * P, float(b) * P) for a, b in re.findall(rf"\(xy {f} {f}\)", pts)], fill=1)
    return {k: np.asarray(v, float).reshape(int(H / h), S, int(W / h), S).mean((1, 3)) for k, v in out.items()}
def solve(net, pin):
    clock = time.time()
    s = sheets(net); names = sorted(s, key=["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"].index)
    depth = {"F.Cu": 0.0, "In1.Cu": 0.235e-3, "In2.Cu": 1.27e-3, "B.Cu": 1.505e-3}
    ny, nx = next(iter(s.values())).shape; n = ny * nx * len(names); rows, cols, vals = [], [], []
    def join(a, b, g): rows.extend([a, b]); cols.extend([b, a]); vals.extend([g, g])
    for l, k in enumerate(names):
        c = s[k] * T / RHO; ix = np.arange(ny * nx).reshape(ny, nx) + l * ny * nx
        for a, b in ((np.s_[:, :-1], np.s_[:, 1:]), (np.s_[:-1], np.s_[1:])):
            p, q = c[a], c[b]; ok = (s[k][a] > .5) & (s[k][b] > .5)
            join(ix[a][ok], ix[b][ok], (2 * p * q / np.maximum(p + q, 1e-30))[ok])
    X, Y = np.meshgrid((np.arange(nx) + .5) * h, (np.arange(ny) + .5) * h)
    J, U = n, n + 1; more = n + 2; count = 0
    vias = [(float(a), float(b), float(d), nn) for a, b, d, nn in re.findall(rf'\(via \(at {f} {f}\) \(size [\d.]+\) \(drill {f}\)[^\n]*?\(net (\d+)', text)]
    for x, y, d, nn in vias:
        if nn != nets[net]: continue
        at, prev = np.hypot(X - x, Y - y), None
        chip = d < 0.25
        for l, k in enumerate(names):
            # the cells at the barrel's wall
            near = (at < d / 2 + 0.75 * h) & (s[k] > .5)
            if not near.any(): continue
            node = more; more += 1
            ids = np.flatnonzero(near) + l * ny * nx
            join(np.full(len(ids), node), ids, np.full(len(ids), 1e6))
            if chip and prev is None: join(np.array([U]), np.array([node]), np.array([np.pi * d * 1e-3 * WALL / RHO / max(depth[k], 1e-9)]))
            if prev is not None: join(np.array([prev[0]]), np.array([node]), np.array([np.pi * d * 1e-3 * WALL / RHO / (depth[k] - prev[1])]))
            prev = (node, depth[k])
        count += 1
    # The current enters at the top of the connector's plated hole and has to go down its wall to reach the inner sheets.
    x, y, d = pin
    at, prev = np.hypot(X - x, Y - y), (J, 0.0)
    for l, k in enumerate(names):
        near = (at < d / 2 + 0.75 * h) & (s[k] > .5); ids = np.flatnonzero(near) + l * ny * nx
        node = more; more += 1
        join(np.full(len(ids), node), ids, np.full(len(ids), 1e6))
        join(np.array([prev[0]]), np.array([node]), np.array([np.pi * d * 1e-3 * WALL / RHO / max(depth[k] - prev[1], 1e-9)]))
        prev = (node, depth[k])
    r, c, v = map(np.concatenate, (rows, cols, vals))
    A = coo_matrix((v, (r, c)), (more, more)).tocsr(); d = np.asarray(A.sum(1)).ravel()
    use = np.flatnonzero(d > 0); use = use[use != U]
    L = (diags(d) - A).tocsr()[use][:, use]; b = np.zeros(more); b[J] = 1.0
    x0, info = cg(L, b[use], rtol=1e-9, M=diags(1 / L.diagonal()), maxiter=40000); assert info == 0
    R = x0[np.flatnonzero(use == J)[0]]
    print(f"{net}, step {h} mm, {len(names)} sheets ({', '.join(names)}), {count} vias: {R * 1e3:.4f} mOhm, {time.time() - clock:.0f} s", flush=True)


x0, y0, holes = [(float(a), float(b), c) for a, b, c in re.findall(rf'\(footprint "gnostic:supply"[^\n]*\(at {f} {f} 0\)(.*?)\n\)', text, re.S)][0]
px, py, drill = map(float, re.search(rf'\(pad "[^"]+" thru_hole \w+ \(at {f} {f}[^)]*\) \(size [^)]*\) \(drill {f}\)[^\n]*\(net \d+ "{net}"\)', holes).groups())
solve(net, (x0 + px, y0 + py, drill))
