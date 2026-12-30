"""R02: every scene as Mitsuba and as gnostic see it, and what is left between them. From the workspace root:
python bench/E05/r02/pictures.py OUT.png . Draws our side with the GPU tracer, 4096 samples a pixel."""
import json, subprocess, sys, tempfile
from pathlib import Path
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

HERE = Path(__file__).resolve().parent
scenes = json.loads(Path("fixtures/r02/scenes.json").read_text())["studies"]
NAMES = ["Copper plate,\nfrom above", "Copper plate,\n80° from normal", "Glass slab,\nfrom above", "Glass slab,\n70° from normal", "Ball, measured\nmetallic paint",
         "Tinted film,\nfrom above", "Tinted film,\n60° from normal", "Bumpy copper\nand varnish", "Blocks through\na lens", "Clear oxide\non silicon"]
ORDER = ["copper-normal", "copper-grazing", "glass-normal", "glass-grazing", "measured-ball", "film-normal", "film-grazing", "bumps", "lens", "wafer"]


def shown(c):
    c = np.where(c < 0.7, np.maximum(c, 0), 0.7 + 0.3 * (1 - np.exp(-(c - 0.7) / 0.3)))
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - 0.055)


plt.rcParams.update({"font.family": ["Helvetica Neue", "Arial", "DejaVu Sans"], "font.size": 10})
fig, axes = plt.subplots(3, len(ORDER), figsize=(2.55 * len(ORDER), 6.4), facecolor="white")
with tempfile.TemporaryDirectory() as tmp:
    for k, name in enumerate(ORDER):
        s = next(s for s in scenes if s["name"] == name)
        w, h = s["size"]
        read = lambda p: np.fromfile(p, "<f4").reshape(h, w, 3).astype(float)
        theirs = 0.5 * (read(HERE / f"mitsuba/{name}-a.f32") + read(HERE / f"mitsuba/{name}-b.f32"))
        subprocess.run(["./target/release/gnostic-cli", "picture", name, "--size", f"{w}x{h}", "--samples", "4096",
                        "--out", f"{tmp}/x.f32"], check=True, stdout=subprocess.DEVNULL)
        ours = read(f"{tmp}/x.f32")
        off = np.abs(ours - theirs).mean(axis=2) / theirs.mean()
        for ax, img in zip(axes[:, k], (shown(theirs / s["white"]), shown(ours / s["white"]), None)):
            if img is None:
                last = ax.imshow(off, cmap="Greys", vmin=0, vmax=0.1, interpolation="nearest")
            else:
                ax.imshow(img, interpolation="nearest")
            ax.set(xticks=[], yticks=[])
            for side in ax.spines.values():
                side.set_color("#d0d0d0")
        axes[0, k].set_title(NAMES[k], fontsize=10, loc="left", color="#191919")
for ax, t in zip(axes[:, 0], ("Mitsuba 3.10.0", "gnostic, GPU", "Difference")):
    ax.set_ylabel(t, fontsize=10, color="#191919")
fig.tight_layout(rect=(0, 0, 0.93, 1))
box = axes[2, -1].get_position()
bar = fig.colorbar(last, cax=fig.add_axes((0.94, box.y0, 0.01, box.height)))
bar.set_ticks([0, 0.05, 0.1], labels=["0", "5 %", "≥ 10 %"])
bar.ax.tick_params(length=0, labelsize=8.5, labelcolor="#666666")
bar.outline.set_visible(False)
fig.savefig(sys.argv[1], dpi=130, facecolor="white")
print(sys.argv[1])
