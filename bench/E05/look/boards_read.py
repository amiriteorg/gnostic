"""Reads PCB-Vision (Arbash and others 2024, CC BY 4.0, https://zenodo.org/records/10617721) and keeps, for each board,
the middle spectrum of every surface we compare: boards.json. The data itself is not in this repository.

python3 boards_read.py FOLDER     FOLDER holds pcbN and pcbN.hdr of the boards named below
"""
import json
import os
import re
import sys

import numpy as np
from scipy.ndimage import maximum_filter, minimum_filter

F = sys.argv[1]
GREEN = [1, 3, 8, 11, 12, 14, 21, 35, 41, 44, 45, 46, 47, 48, 49, 52, 53]
# Moulding compound, gold and bare laminate were picked by hand: x0, y0, x1, y1 in the pictures as they come.
MOULD = {46: [(65, 102, 80, 118), (252, 100, 270, 117)], 44: [(57, 68, 72, 86)], 5: [(55, 40, 75, 80), (130, 42, 150, 80)],
         8: [(446, 92, 486, 108), (446, 152, 486, 172)], 35: [(176, 132, 192, 156), (300, 180, 340, 184)],
         20: [(253, 150, 262, 165), (276, 112, 284, 164)], 53: [(150, 139, 162, 152)], 14: [(292, 132, 298, 142)],
         1: [(70, 106, 114, 124), (76, 172, 120, 192)], 3: [(310, 235, 330, 270)], 49: [(235, 70, 245, 85)]}
GOLD = {14: [(445, 65, 452, 75)], 5: [(60, 98, 180, 102), (200, 98, 285, 102)], 46: [(65, 71, 180, 74)], 44: [(60, 40, 170, 43)],
        8: [(300, 54, 344, 64)], 35: [(255, 57, 298, 66)], 1: [(135, 215, 180, 224)], 49: [(65, 45, 200, 50)]}
BARE = {53: [(370, 95, 388, 102), (149, 88, 162, 92)], 3: [(405, 48, 418, 60)], 23: [(425, 150, 450, 250), (300, 75, 380, 95)]}
# The darkest things in any picture: drilled holes on board 20. What the camera still sees there is stray light, at most.
HOLES = {20: [(108, 48, 117, 55), (104, 94, 112, 101), (100, 184, 108, 191), (162, 164, 170, 171), (152, 210, 162, 217)]}


def head(n):
    text = open(os.path.join(F, f"pcb{n}.hdr"), errors="ignore").read()
    get = lambda k: re.search(rf"(?mi)^{k}\s*=\s*(.+)$", text).group(1).strip()
    # Where a file names wavelengths, it names 448 for 224 bands: two neighbours make one band.
    waves = re.search(r"(?mi)^wavelength\s*=\s*\{([^}]*)\}", text)
    waves = waves and [float(x) for x in waves.group(1).split(",")]
    return [int(get(k)) for k in ("lines", "samples", "bands")], get("interleave").lower(), int(get("data type")), waves


def cube(n):
    (l, s, b), order, kind, _ = head(n)
    a = np.memmap(os.path.join(F, f"pcb{n}"), dtype={4: "<f4", 2: "<i2", 12: "<u2"}[kind], mode="r")
    if order == "bip":
        return a.reshape(l, s, b)
    return a.reshape(l, b, s).transpose(0, 2, 1) if order == "bil" else a.reshape(b, l, s).transpose(1, 2, 0)


WAVES = np.array(head(8)[3]).reshape(-1, 2).mean(1)
SEEN = (WAVES >= 399) & (WAVES <= 780)


def places(c):
    """Copper and laminate under a green mask. In infrared the pigment is clear: copper is above 0.42, laminate below 0.25."""
    band = lambda lo, hi: np.asarray(c[..., (WAVES > lo) & (WAVES < hi)], float).mean(-1)
    n, g, r = band(820, 920), band(515, 545), band(630, 650)
    even = lambda q: maximum_filter(q, 3) - minimum_filter(q, 3) < 0.18 * np.maximum(q, 1e-3)
    good = even(n) & even(g) & (minimum_filter(((g > 2 * r) & (g > 0.02)).astype(int), 3) > 0)
    return {"copper": good & (n > 0.42), "laminate": good & (n < 0.25) & (n > 0.07)}


def middle(pixels):
    return dict(pixels=len(pixels), spectrum=np.median(pixels, 0)[SEEN].round(4).tolist())


out = {k: {} for k in ("copper", "laminate", "compound", "gold", "bare")}
for n in GREEN:
    c = cube(n)
    for k, m in places(c).items():
        if m.sum() >= 40:
            out[k][n] = middle(np.asarray(c)[m])
for k, boxes in (("compound", MOULD), ("gold", GOLD), ("bare", BARE), ("holes", HOLES)):
    for n, l in boxes.items():
        c = cube(n)
        got = middle(np.concatenate([np.asarray(c[y0:y1, x0:x1]).reshape(-1, c.shape[2]) for x0, y0, x1, y1 in l]))
        if k == "holes":
            out["stray"] = got["spectrum"]
        else:
            out[k][n] = got
out["nanometres"] = WAVES[SEEN].round(3).tolist()
out["source"] = "Arbash and others 2024, PCB-Vision, CC BY 4.0, https://zenodo.org/records/10617721; middle spectra of areas"
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "boards.json"), "w") as f:
    json.dump(out, f, separators=(",", ":"))
    f.write("\n")
print({k: {n: v["pixels"] for n, v in d.items()} for k, d in out.items() if isinstance(d, dict)})
