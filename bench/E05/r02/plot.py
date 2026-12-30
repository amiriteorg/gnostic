"""R02: the convergence plot, from the rows that `gnostic-cli verify optics --report FOLDER` writes.
Usage: python bench/E05/r02/plot.py FOLDER OUT.png [pbrt-v4] . Also writes OUT.csv, the table behind the picture."""
import csv, json, sys
from pathlib import Path
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.lines import Line2D
from matplotlib.ticker import FixedLocator, FuncFormatter, NullLocator

BY = sys.argv[3] if len(sys.argv) > 3 else "Mitsuba"
rows = [r for r in json.loads((Path(sys.argv[1]) / "optics-rows.json").read_text()) if r["reference"] == BY]
gates = json.loads((Path(sys.argv[1]) / "optics.json").read_text())
out = Path(sys.argv[2])
INK, SOFT, GRID = "#191919", "#666666", "#e6e6e6"
SERIES = [(BY, BY, "#257de0", "o"), ("gnostic, GPU", "gnostic, GPU", "#f47230", "s"),
          ("gnostic, CPU", "gnostic, CPU", "#00b894", "^")]
TITLE = {"copper-normal": "Copper plate, from above", "copper-grazing": "Copper plate, 80° from its normal",
         "glass-normal": "Glass slab, from above", "glass-grazing": "Glass slab, 70° from its normal",
         "measured-ball": "Ball with measured metallic paint", "film-normal": "Tinted film on six paints, from above",
         "film-grazing": "Tinted film on six paints, 60° from its normal", "bumps": "Bumpy copper and varnish",
         "lens": "Blocks of six heights through a lens", "wafer": "Clear oxide on silicon",
         "flat-normal": "Polished copper plate, from above", "flat-grazing": "Polished copper plate, 80° from its normal"}
scenes = list(dict.fromkeys(r["scene"] for r in rows))
case = lambda name: f"R02 {name}" if BY == "Mitsuba" else f"R02 {name}, {BY}"
floor = {n: next(g["actual"] for g in gates["gates"] if g["case"] == case(n) and g["name"] == "noise of the reference itself")
         for n in scenes}

plt.rcParams.update({"font.family": ["Helvetica Neue", "Arial", "DejaVu Sans"], "font.size": 10, "text.color": INK,
                     "axes.labelcolor": SOFT, "xtick.color": SOFT, "ytick.color": SOFT})
# One place more than there are scenes, for the key.
across = 4 if len(scenes) > 8 else 3
fig, axes = plt.subplots(3, across, figsize=(4 * across, 10.4), sharex=True, sharey=True, facecolor="white")
for ax, name in zip(axes.flat, scenes):
    ax.set(xscale="log", yscale="log", xlim=(3, 24000), ylim=(0.0011, 2.4))
    ax.grid(True, which="major", color=GRID, lw=0.8)
    ax.set_axisbelow(True)
    ax.axhline(0.02, color=SOFT, lw=1.5, dashes=(6, 4), zorder=1.5)
    ax.axhline(floor[name], color=SOFT, lw=1, zorder=1.5)
    for key, _, colour, mark in SERIES:
        mine = sorted((r["samples"], r["rms"]) for r in rows if r["scene"] == name and r["renderer"].startswith(key))
        # In glass the reference has the same noise as the tracers: it is drawn below them and larger, so that it shows.
        size, under = (12, 2.5) if key == SERIES[0][0] else (7, 3)
        ax.plot(*zip(*mine), color=colour, lw=2, marker=mark, ms=size, mec="white", mew=1.2, solid_capstyle="round", zorder=under)
    ax.set_title(TITLE.get(name, name), loc="left", fontsize=11, color=INK, pad=8)
    ax.xaxis.set_major_locator(FixedLocator([4, 16, 64, 256, 1024, 4096, 16384]))
    ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v:,.0f}".replace(",", " ")))
    ax.yaxis.set_major_locator(FixedLocator([0.003, 0.01, 0.03, 0.1, 0.3, 1]))
    ax.yaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v * 100:g} %"))
    ax.xaxis.set_minor_locator(NullLocator())
    ax.yaxis.set_minor_locator(NullLocator())
    ax.tick_params(length=0, labelbottom=True, labelleft=True, labelsize=8.5)
    for s in ax.spines.values():
        s.set_visible(False)
first = axes.flat[0]
first.text(3.3, 0.0215, "limit 2 %", color=SOFT, fontsize=8.5, va="bottom")
first.text(3.3, floor[scenes[0]] * 0.94, f"noise of the reference {floor[scenes[0]] * 100:.2f} %", color=SOFT, fontsize=8.5, va="top")
for ax in axes.flat[len(scenes):]:
    ax.axis("off")
key = axes.flat[len(scenes)]
key.legend(handles=[Line2D([], [], color=c, lw=2, marker=m, ms=12 if m == "o" else 7, mec="white", mew=1.2, label=l) for _, l, c, m in SERIES]
           + [Line2D([], [], color=SOFT, lw=1.5, dashes=(6, 4), label="Limit, 2 % RMS (docket 3, section 5)"),
              Line2D([], [], color=SOFT, lw=1, label="Noise of the reference itself")],
           loc="upper left", frameon=False, fontsize=10, labelcolor=INK, handlelength=3, labelspacing=0.9)
fig.supxlabel("Samples per pixel", fontsize=10, color=SOFT)
fig.supylabel("RMS difference in radiance from the reference", fontsize=10, color=SOFT)
fig.suptitle(f"Both tracers come within 2 % of {'the independent reference' if BY == 'Mitsuba' else BY} in every scene", x=0.012, ha="left", fontsize=14, color=INK)
fig.tight_layout(rect=(0.005, 0.0, 1, 0.985), h_pad=2)
fig.savefig(out, dpi=130, facecolor="white")
with open(out.with_suffix(".csv"), "w", newline="") as f:
    w = csv.writer(f, lineterminator="\n")
    w.writerow(["scene", "renderer", "samples per pixel", "seconds", "RMS difference", "difference of the mean"])
    w.writerows([r["scene"], r["renderer"], r["samples"], r["seconds"], r["rms"], r["mean"]] for r in rows)
print(out)
