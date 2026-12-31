"""Our pictures against photographs, by numbers that survive an unknown camera. The output is photographs.txt; which photographs
these are, and the limits, are in photographs.md. Photographs are not in this repository, apart from four small ones.

python3 photographs.py PHOTOGRAPHS OURS BEFORE > photographs.txt
PHOTOGRAPHS holds the files named below, 1920 pixels wide (Khimich 1200), sections as published. OURS and BEFORE hold our pictures
as linear numbers, drawn with
  gnostic-cli picture Board --samples 1024 --lamp 135,45,8,0.15 --size 1600x1200 --from X,Y,0,0.02 --across W --out NAME.f32
    chip-top 0.058,-0.016 0.016   c2-top 0.017,-0.017 0.012   edge-top 0.112,-0.016 0.020
  gnostic-cli picture Via               --samples 512 --size 1200x900 --lamp -96.9,-10.9,10,0.02 --out via-through.f32
  gnostic-cli picture "Package contact" --samples 512 --size 1200x900 --lamp -79,-8.6,10,0.02    --out ball-through.f32
"""
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates

PH, NOW, OLD = sys.argv[1:4]


def photo(name):
    a = np.asarray(Image.open(f"{PH}/{name}.jpg").convert("RGB")).astype(float) / 255
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)


def ours(folder, name):
    w, h = (1200, 900) if name.endswith("through") else (1600, 1200)
    return np.fromfile(f"{folder}/{name}.f32", "<f4").reshape(h, w, -1)[..., :3].astype(float) / 0.7


def hue(c):
    r, g, b = c
    return 120 + 60 * (b - r) / (g - min(r, b)) if g >= max(r, b) else (60 * (g - b) / (r - min(g, b))) % 360 if r >= b else 240 - 60 * (g - r) / (b - min(r, g))


def middle(a, boxes, f=np.median):
    return f(np.concatenate([a[y0:y1, x0:x1].reshape(-1, 3) for x0, y0, x1, y1 in boxes]), 0)


def split(v):
    """Threshold between two crowds of numbers (Otsu)."""
    h, e = np.histogram(v, 256)
    c, w, m = (e[1:] + e[:-1]) / 2, np.cumsum(h), np.cumsum(h * (e[1:] + e[:-1]) / 2)
    with np.errstate(all="ignore"):
        return c[np.nanargmax(((m[-1] * w / w[-1] - m) ** 2 / (w * (w[-1] - w)))[:-1])]  # nothing is left beyond the last


# Areas by hand, looked at one by one: x0, y0, x1, y1.
AREAS = {
    "J.smith": ("RAM_closeup_of_connector", dict(copper=[(1080, 400, 1150, 470), (1300, 90, 1370, 170), (1190, 560, 1230, 610)], laminate=[(1110, 650, 1180, 700), (1020, 540, 1060, 590)], compound=[(1345, 440, 1375, 480), (1500, 360, 1530, 420)], marks=[(1400, 300, 1560, 580)], gold=[(760, 650, 785, 700), (1345, 960, 1375, 1010), (330, 455, 350, 500)], capacitor=[(1212, 385, 1240, 425)], white=[(300, 1100, 700, 1400)])),
    "Dllu": ("MSP430FR5739", dict(copper=[(260, 900, 340, 960), (1330, 1180, 1450, 1240), (730, 420, 790, 470)], laminate=[(215, 295, 250, 320), (1250, 820, 1262, 828)], compound=[(1010, 500, 1040, 530), (800, 830, 850, 870), (1120, 560, 1170, 600)], marks=[(820, 540, 1120, 800)], legend=[(1050, 1106, 1066, 1112), (1080, 1123, 1085, 1135)], capacitor=[(640, 950, 670, 985), (815, 1035, 850, 1065), (1015, 355, 1045, 380), (1465, 490, 1495, 525)])),
    "Giovanna 27": ("Ceramic_capacitors_mounted_on_a_PCB", dict(copper=[(730, 1080, 800, 1130), (1230, 630, 1330, 690), (1280, 960, 1360, 1000), (560, 40, 600, 60)], laminate=[(560, 615, 600, 640)])),
    "Phiarc": ("Filled_vias", dict(copper=[(210, 770, 290, 830), (860, 120, 900, 160), (1790, 960, 1830, 1000), (1050, 1290, 1090, 1330)], laminate=[(290, 1250, 310, 1330), (640, 1050, 740, 1090), (1100, 620, 1130, 700), (1600, 900, 1700, 940)], gold=[(180, 600, 300, 700)], compound=[(1200, 1580, 1500, 1650)])),
    "Semmens": ("Surface_mounted_capacitors_1569347431_", dict(copper=[(1560, 250, 1650, 330)], laminate=[(1350, 220, 1450, 260)], legend=[(1400, 938, 1420, 955)], capacitor=[(620, 650, 800, 700), (950, 170, 1010, 190)])),
    "oskay": ("Solderpaste_3", dict(copper=[(700, 1160, 1100, 1170), (900, 345, 1100, 355), (1450, 1280, 1530, 1300)], laminate=[(200, 640, 400, 760), (1200, 1300, 1400, 1370), (700, 420, 900, 440)], legend=[(420, 457, 455, 468)], capacitor=[(880, 590, 980, 640)])),
    "Khimich": ("SMD_capacitor", dict(copper=[(70, 350, 130, 480), (880, 650, 960, 720)], laminate=[(270, 420, 300, 480), (330, 230, 420, 270)], legend=[(222, 430, 250, 500), (890, 592, 960, 615), (820, 820, 850, 840)], capacitor=[(560, 340, 720, 420)])),
    "Slick": ("Fritz_Box_Fon_WLAN_7270_v3_Details_2012_10_14_0778", dict(copper=[(400, 820, 560, 880), (1560, 60, 1700, 120), (480, 420, 500, 440)], laminate=[(300, 560, 325, 700), (320, 1010, 380, 1060)], compound=[(760, 400, 800, 560), (1140, 560, 1200, 760), (850, 730, 900, 770)], marks=[(760, 420, 1160, 500)])),
    "Spekking": ("Lifetec_LT9303_Motherboard_RAM_module_92681", dict(marks=[(280, 200, 420, 620)])),
    "Mister rf": ("MH4V6445AXJJ_6S", dict(marks=[(1150, 200, 1560, 350)])),
    "Samtoucan": ("Two_JRC_RC4580_dual_op_amps_on_a_sound_card_PCB_144128909_", dict(marks=[(1250, 130, 1420, 420)])),
    "marsupium": ("Controller_board_14837601847_", dict(copper=[(700, 40, 900, 150), (500, 690, 600, 720)], laminate=[(760, 1110, 860, 1160)], compound=[(1200, 120, 1500, 260)])),
}
OURS = {
    "chip-top": dict(copper=[(20, 100, 90, 220), (20, 900, 90, 1100)], laminate=[(400, 500, 520, 700), (200, 1080, 420, 1180)], compound=[(930, 330, 1360, 410), (830, 810, 1360, 870)], marks=[(850, 430, 1340, 790)]),
    "c2-top": dict(copper=[(50, 250, 170, 900), (1430, 300, 1560, 900)], laminate=[(250, 650, 380, 850), (1230, 350, 1380, 500)], capacitor=[(670, 520, 950, 670)], legend=[(720, 440, 880, 452), (698, 790, 712, 880)]),
    "edge-top": dict(copper=[(150, 260, 880, 275), (150, 645, 880, 660)], laminate=[(900, 190, 1040, 240), (900, 380, 1030, 430)], gold=[(1190, 80, 1340, 100), (1190, 470, 1340, 485), (1190, 920, 1340, 935)]),
}


def take(a, areas):
    got = {k: middle(a, l) for k, l in areas.items() if k != "marks"}
    if "marks" in areas:
        v = np.concatenate([a[y0:y1, x0:x1].reshape(-1, 3) for x0, y0, x1, y1 in areas["marks"]])
        g = np.log(v.mean(1) + 1e-4)
        t = split(g)
        got["marks"], got["beside"] = np.percentile(v[g > t], 60, axis=0), np.median(v[g <= t], 0)
    return got


P = {k: take(photo(f), a) for k, (f, a) in AREAS.items()}
O = {w: {k: take(ours(folder, k), a) for k, a in OURS.items()} for w, folder in (("before", OLD), ("now", NOW))}
span = lambda v, d=2: f"{min(v):.{d}f} to {max(v):.{d}f} ({len(v)})"


def ratio(found, x):
    v = np.array(sorted(found))
    if v[-1] > 2 * v[0]:
        return "says nothing"
    return "MISS" if max((np.minimum(v**0.7, v**1.5) > x).sum(), (np.maximum(v**0.7, v**1.5) < x).sum()) >= 2 else "no miss"


def width(found, x):
    v = np.array(found)
    side = (v > x).all() or (v < x).all()
    word = "MISS" if side and np.abs(v - x).min() > np.ptp(v) else "no miss"
    return word + (", all on one side" if side else "")


print("# Ratios of two surfaces side by side, in green")
for name, a, b, where in (("copper to laminate, both under mask", "copper", "laminate", "chip-top"), ("compound to mask over copper", "compound", "copper", "chip-top"), ("gold to mask over copper", "gold", "copper", "edge-top"),
                          ("legend to mask over copper", "legend", "copper", "c2-top"), ("laser marks to compound", "marks", "beside", "chip-top"), ("capacitor to legend", "capacitor", "legend", "c2-top")):
    f = {k: r[a][1] / r[b][1] for k, r in P.items() if a in r and b in r}
    x, y = [O[w][where][a][1] / O[w][where][b][1] for w in ("before", "now")]
    print(f"{name:36s} photographs {span(f.values()):20s} before {x:.2f} {ratio(f.values(), x):13s} now {y:.2f} {ratio(f.values(), y):13s}", {k: round(float(v), 2) for k, v in f.items()})

print("\n# Hue in degrees, after something white in the picture is set to neutral")
for part in ("copper", "laminate"):
    f = {k: hue(r[part] / r["legend" if "legend" in r else "white"]) for k, r in P.items() if part in r and ("legend" in r or "white" in r)}
    x, y = [hue(O[w]["c2-top"][part] / O[w]["c2-top"]["legend"]) for w in ("before", "now")]
    print(f"mask over {part:26s} photographs {span(f.values(), 0):20s} before {x:.0f} {width(list(f.values()), x)}; now {y:.0f} {width(list(f.values()), y)}", {k: round(float(v)) for k, v in f.items()})

print("\n# Across a track under mask: hue of the track, hue beside it")
TRACKS = {"Phiarc": ("Filled_vias", (1125.6, 556.4), (-150, 500), 60, 45), "J.smith": ("RAM_closeup_of_connector", (765.4, 140), (380, 235), 45, 14), "Dllu": ("MSP430FR5739", (760, 396), (105, 525), 60, 13),
          "Slick": ("Fritz_Box_Fon_WLAN_7270_v3_Details_2012_10_14_0778", (807.7, 899.5), (195, -6), 40, 14), "oskay": ("Solderpaste_3", (1004, 1148), (580, -40), 150, 45)}


def across(a, c, d, along, reach):
    d = np.array(d, float) / np.hypot(*d)
    s, l = np.arange(-reach, reach + 0.01, 0.25), np.arange(-along, along + 1)[:, None]
    g = np.median(np.stack([map_coordinates(a[..., i], [c[1] + l * d[1] + s * d[0], c[0] + l * d[0] - s * d[1]], order=1) for i in range(3)], -1), 0)
    q = g[:, 0] / g[:, 0].max()
    low = np.median(q[abs(s) > 0.75 * reach])
    h = (q - low) / (np.median(q[abs(s) < 0.12 * reach]) - low)
    half = [abs(s[i]) for t in (-1, 1) for i in [next(j for j in sorted(np.where(np.sign(s) == t)[0], key=lambda j: abs(s[j])) if h[j] < 0.5)]]
    w = sum(half)
    return hue(np.median(g[abs(s) < 0.25 * w], 0)), hue(np.median(g[abs(s) > 0.9 * w], 0)), w


t = {k: across(photo(f), *r) for k, (f, *r) in TRACKS.items()}
x, y = [across(ours(f, "chip-top"), (880, 150), (0, 1), 80, 50) for f in (OLD, NOW)]
turn = {k: v[1] - v[0] for k, v in t.items()}
print("track is this much yellower than beside it: photographs", {k: round(float(v)) for k, v in turn.items()}, f"before {x[1] - x[0]:.0f} {width(list(turn.values()), x[1] - x[0])}; now {y[1] - y[0]:.0f} {width(list(turn.values()), y[1] - y[0])}")

print("\n# Contacts of an edge connector")
ROWS = {"J.smith": ("RAM_closeup_of_connector", (553.8, 580), (776.9, 722), 12), "D-Kuru": ("Sapphire_Radeon_HD_5870_CrossFire_connection_PNr_0312", (240, 380), (1680, 380), 60), "Spekking": ("Lifetec_LT9303_Motherboard_RAM_module_92681", (125, 930), (455, 930), 20), "Mister rf": ("MH4V6445AXJJ_6S", (122, 670), (490, 670), 16)}


def row(im, a, b, h, pitch):
    a, b = np.array(a, float), np.array(b, float)
    d = (b - a) / np.hypot(*(b - a))
    u = np.arange(0, np.hypot(*(b - a)), 0.5)[:, None]
    p = np.median([[map_coordinates(im[..., i], [(a + u * d)[:, 1] + d[0] * s, (a + u * d)[:, 0] - d[1] * s], order=1) for i in range(3)] for s in np.linspace(-h, h, 9)], 0).T
    g = np.log(p[:, 0] + 1e-3)
    m = g > gaussian_filter1d(g, 2 * pitch)
    up = np.where(np.diff(m.astype(int)) == 1)[0]
    inside = slice(up[0] + 1, up[-1] + 1)
    lo = p[inside][~m[inside]]
    return m[inside].mean(), np.median(p[inside][m[inside]], 0)[1] / np.median(lo[lo[:, 0] <= np.percentile(lo[:, 0], 40)], 0)[1], len(up) - 1


e = {k: row(photo(f), *r, dict(zip(ROWS, (67, 72, 22, 21)))[k]) for k, (f, *r) in ROWS.items()}
x = row(ours(NOW, "edge-top"), (1265, 4), (1265, 1196), 40, 64)
print("share of the pitch that is gold: photographs", {k: round(float(v[0]), 2) for k, v in e.items()}, f"ours {x[0]:.2f}, from the board file, {width([v[0] for v in e.values()], x[0])}")
print("gold to what lies in the gap, green: photographs", {k: round(float(v[1]), 1) for k, v in e.items()}, f"ours {x[1]:.1f} {ratio([v[1] for v in e.values()], x[1])}")

print("\n# Metal ends of capacitors: brightest twentieth to the middle; spread of the brightness between 1/60 and 1/6 of the body's width")
v = lambda l, k, x0, y0, X=0, Y=0: [((x - X) / k + x0, (y - Y) / k + y0) for x, y in l]
ENDS = {"Phiarc, large": ("Filled_vias", 310, [v([(140, 115), (212, 130), (208, 230), (178, 370), (92, 352), (84, 250)], 0.867, 280, 80), v([(552, 220), (615, 240), (608, 330), (566, 468), (490, 452), (505, 330)], 0.867, 280, 80)]),
        "Phiarc, small": ("Filled_vias", 190, [v([(228, 550), (282, 565), (270, 640), (258, 680), (210, 662), (204, 600)], 0.867, 280, 80), v([(465, 600), (515, 615), (505, 690), (480, 730), (425, 715), (440, 650)], 0.867, 280, 80)]),
        "Giovanna 27": ("Ceramic_capacitors_mounted_on_a_PCB", 185, [v([(937, 130), (958, 142), (1035, 250), (1072, 335), (1058, 340), (1000, 265), (935, 155)], 1.418, 700, 550, 780), v([(1190, 540), (1213, 550), (1295, 650), (1332, 740), (1322, 748), (1260, 675), (1190, 570)], 1.418, 700, 550, 780)]),
        "marsupium": ("Controller_board_14837601847_", 115, [v([(52, 1097), (163, 1097), (163, 1118), (52, 1122)], 1.219, 680, 520, 0, 780), v([(240, 1097), (355, 1097), (355, 1120), (240, 1124)], 1.219, 680, 520, 0, 780)]),
        "Samtoucan": ("Two_JRC_RC4580_dual_op_amps_on_a_sound_card_PCB_144128909_", 125, [v([(912, 952), (1148, 952), (1148, 1010), (908, 1010)], 2.053, 400, 100, 780, 780), v([(907, 1338), (1148, 1334), (1148, 1383), (905, 1383)], 2.053, 400, 100, 780, 780)]),
        "Khimich": ("SMD_capacitor", 140, [v([(930, 1752), (982, 1752), (1000, 1900), (995, 1985), (935, 1945), (895, 1850)], 1.5, 380, 200, 780, 1560)])}


def spread(a, w, areas):
    g, m = a.mean(-1), Image.new("1", (a.shape[1], a.shape[0]))
    for p in areas:
        ImageDraw.Draw(m).polygon([tuple(q) for q in p], fill=1)
    m = np.asarray(m)
    s = lambda q: gaussian_filter(g * m, q) / np.maximum(gaussian_filter(m.astype(float), q), 1e-9)
    fine, coarse = s(w / 120)[m], s(w / 12)[m]
    return np.percentile(g[m], 95) / np.median(g[m]), ((fine - coarse) / coarse).std()


f = {k: spread(photo(n), w, p) for k, (n, w, p) in ENDS.items()}
x = spread(ours(NOW, "c2-top"), 200, [[(578, 494), (632, 494), (632, 700), (578, 700)], [(972, 494), (1026, 494), (1026, 700), (972, 700)]])
for i, name in enumerate(("brightest to middle", "small-scale contrast")):
    print(f"{name:22s} photographs {span([q[i] for q in f.values()]):20s} ours {x[i]:.2f} {ratio([q[i] for q in f.values()], x[i])}", {k: round(float(q[i]), 2) for k, q in f.items()})

print("\n# Polished sections, lit through the lens: against copper in the same picture, in green")
CUTS = {"Grosshardt 5b": ("am_5", dict(copper=[(325, 120, 390, 130)], laminate=[(320, 60, 380, 100), (420, 150, 500, 220)])), "Grosshardt 8c": ("am_8", dict(copper=[(550, 152, 610, 160)], solder=[(560, 75, 640, 140)])),
        "Grosshardt 8a": ("am_8", dict(copper=[(20, 140, 200, 144)], laminate=[(20, 150, 80, 163)], solder=[(60, 80, 150, 120)])), "Kiernich 13": ("ki_g013", dict(copper=[(480, 30, 560, 50), (642, 150, 655, 230)], laminate=[(480, 100, 600, 140)])),
        "Kiernich 14b": ("ki_g014", dict(copper=[(560, 100, 620, 150), (690, 75, 750, 90)], laminate=[(450, 110, 520, 145), (700, 130, 760, 165)])), "Gabriela P.": ("pins", dict(copper=[(360, 100, 430, 700)], laminate=[(560, 420, 720, 640)], solder=[(300, 450, 320, 600)])),
        "Doranga 14A": ("do_g014a", dict(copper=[(150, 265, 325, 280)], solder=[(170, 100, 310, 220)], laminate=[(20, 110, 90, 240)]))}
cut = {k: {n: middle(photo(f), l, np.mean) for n, l in a.items()} for k, (f, a) in CUTS.items()}
via, ball = ours(NOW, "via-through"), ours(NOW, "ball-through")
own = {"laminate": middle(via, [(20, 265, 150, 290), (420, 300, 540, 335)], np.mean)[1] / middle(via, [(20, 215, 460, 232), (547, 250, 556, 640)], np.mean)[1],
       "solder": middle(ball, [(260, 580, 460, 680)], np.mean)[1] / middle(ball, [(250, 722, 450, 735), (330, 320, 350, 480)], np.mean)[1]}
for k, x in own.items():
    f = {n: c[k][1] / c["copper"][1] for n, c in cut.items() if k in c}
    print(f"{k:10s} photographs {span(f.values()):20s} ours {x:.2f} {ratio(f.values(), x)}", {n: round(float(q), 3) for n, q in f.items()})

print("\n# Rough edges in sections: nine tenths of the edge lie within this share of the metal's thickness")


def rough(g, x0, x1, y0, y1):
    a = g[y0:y1, x0:x1]
    fine = np.arange(0, a.shape[0] - 1, 0.25)
    a = np.stack([np.interp(fine, np.arange(a.shape[0]), a[:, i]) for i in range(a.shape[1])], 1)
    m = a > 0.5 * (np.percentile(a, 95) + np.percentile(a, 5))
    ok = m.any(0)
    top, low = m.argmax(0)[ok] / 4, (len(m) - 1 - m[::-1].argmax(0))[ok] / 4
    x = np.arange(a.shape[1])[ok]
    return [2 * np.percentile(abs(e - np.polyval(np.polyfit(x, e, 3), x)), 90) / np.median(low - top) for e in (top, low)]


g = np.minimum(via[..., 1], 2.0)
foil = {"Grosshardt 5b": rough(photo("am_5")[..., 1], 330, 500, 105, 145)[0], "Kiernich 13b": rough(photo("ki_g013")[..., 1], 460, 560, 0, 90)[1], "Gabriela P.": rough(photo("pins")[..., 1], 590, 740, 360, 380)[0], "Doranga 14A": rough(photo("do_g014a")[..., 1], 10, 360, 30, 48)[1]}
x = rough(g, 20, 460, 200, 250)[0]
print(f"bonded face of a foil           photographs {span(foil.values()):20s} ours {x:.2f} {ratio(foil.values(), x)}", {k: round(float(q), 2) for k, q in foil.items()})
wall = {"Kiernich 13b": rough(photo("ki_g013")[..., 1].T, 120, 235, 630, 668)[0], "Grosshardt 5b": rough(photo("am_5")[..., 1].T, 0, 60, 555, 596)[0], "Gabriela P.": rough(photo("pins")[..., 1].T, 420, 640, 270, 310)[0]}
x = rough(g.T, 260, 630, 540, 564)[0]
print(f"drilled wall behind its plating photographs {span(wall.values()):20s} ours {x:.2f} {ratio(wall.values(), x)}, all on one side", {k: round(float(q), 2) for k, q in wall.items()})
