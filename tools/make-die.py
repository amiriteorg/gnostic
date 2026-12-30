"""Writes the synthetic test die as GDSII, with its layer stack. Run from the workspace root with klayout installed.
Drawn for this project; it copies no product. The drawing looks at the wiring side, as layouts do."""
import hashlib, json
from pathlib import Path
import klayout.db as kdb

OUT = Path("fixtures/board-read-01")
ROWS, COLUMNS = 1024, 8192                      # word lines along x, bit lines along y
PITCH, CORNER = (300, 140), (-140, -80)         # nanometres
DIE = (2_400_000, 2_000_000)
ARRAY = (-550_000, -COLUMNS * PITCH[1] // 2)    # lower corner of the first cell
CAPACITOR = 1571.05                             # height for 25 fF, worked out in packs/dram/src/cell.rs
FRONT = 1800.0                                  # silicon surface to the die's face
# name, layer, datatype, material, net, bottom and top above the silicon surface in nanometres
STACK = [
    ("source", 10, 0, "n+ silicon", "BL", -40, 0), ("channel", 10, 1, "p silicon", None, -40, 0),
    ("drain", 10, 2, "n+ silicon", "cell", -40, 0), ("gate oxide", 11, 0, "silicon dioxide", None, 0, 5),
    ("word line", 12, 0, "tungsten", "WL", 5, 45), ("bit line contact", 13, 0, "tungsten", "BL", 0, 60),
    ("bit line", 14, 0, "tungsten", "BL", 60, 90), ("storage contact", 15, 0, "tungsten", "cell", 0, 160),
    ("storage rod", 16, 0, "titanium nitride", "cell", 160, 160 + CAPACITOR),
    ("dielectric", 17, 0, "zirconium dioxide", None, 160, 160 + CAPACITOR),
    ("plate", 18, 0, "titanium nitride", "plate", 160, 160 + CAPACITOR)]
BOXES = {
    "source": (-130, -25, -30, 25), "channel": (-30, -25, 30, 25), "drain": (30, -25, 130, 25),
    "gate oxide": (-30, -25, 30, 25), "word line": (-30, -80, 30, 60), "bit line contact": (-120, -75, -80, 20),
    "bit line": (-140, -75, 160, -35), "storage contact": (75, -25, 125, 25)}
DISCS = {"storage rod": 40, "dielectric": 46, "plate": 56}

layout = kdb.Layout()
layout.dbu = 0.001
layer = {name: layout.layer(l, d, name) for name, l, d, *_ in STACK}
cell = layout.create_cell("CELL")
for name, b in BOXES.items():
    cell.shapes(layer[name]).insert(kdb.Box(*b))
for name, r in DISCS.items():
    cell.shapes(layer[name]).insert(kdb.Polygon.ellipse(kdb.Box(100 - r, -r, 100 + r, r), 64))
die = layout.create_cell("DIE")
outline, window, bumps, marks = (layout.layer(n, 0) for n in (1, 2, 3, 4))
die.shapes(outline).insert(kdb.Box(-DIE[0] // 2, -DIE[1] // 2, DIE[0] // 2, DIE[1] // 2))
size = (ROWS * PITCH[0], COLUMNS * PITCH[1])
die.shapes(window).insert(kdb.Box(ARRAY[0], ARRAY[1], ARRAY[0] + size[0], ARRAY[1] + size[1]))
package = json.loads((OUT / "memory-36.json").read_text())
for b in package["bumps"]:
    # Seen from the wiring side, the board's y runs the other way.
    x, y = (round((b["at"][k] - package["die"]["at"][k]) * (1e6, -1e6)[k]) for k in (0, 1))
    r = round(package["bump"]["diameter"] * 5e5)
    die.shapes(bumps).insert(kdb.Polygon.ellipse(kdb.Box(x - r, y - r, x + r, y + r), 64))
for x in (-1_150_000, 1_150_000):
    for y in (-950_000, 950_000):
        die.shapes(marks).insert(kdb.Box(x - 20_000, y - 2_000, x + 20_000, y + 2_000))
        die.shapes(marks).insert(kdb.Box(x - 2_000, y - 20_000, x + 2_000, y + 20_000))
at = kdb.Trans(ARRAY[0] - CORNER[0], ARRAY[1] - CORNER[1])
die.insert(kdb.CellInstArray(cell.cell_index(), at, kdb.Vector(PITCH[0], 0), kdb.Vector(0, PITCH[1]), ROWS, COLUMNS))
options = kdb.SaveLayoutOptions()
options.format = "GDS2"
options.gds2_write_timestamps = False
layout.write(str(OUT / "die.gds"), options)
options = kdb.SaveLayoutOptions()
options.format = "OASIS"
layout.write(str(OUT / "die.oas"), options)

stack = dict(
    schema=1, id="die-1", unit="nm", note="Synthetic. Heights above the silicon surface, which faces the board.",
    front=FRONT, outline=[1, 0], window=[2, 0], bumps=[3, 0], marks=[4, 0], pitch=PITCH, corner=CORNER,
    placement="half a turn about x, so that the drawing's x stays and its y and z change sign",
    layers=[dict(name=n, layer=[l, d], material=m, net=w, bottom=a, top=b) for n, l, d, m, w, a, b in STACK])
(OUT / "die-stack.json").write_text(json.dumps(stack, indent=1) + "\n")
index = json.loads(Path("fixtures/index.json").read_text())
for name in ("die.gds", "die.oas", "die-stack.json"):
    data = (OUT / name).read_bytes()
    index["files"][f"board-read-01/{name}"] = dict(sha256=hashlib.sha256(data).hexdigest(), licence="MIT", source="tools/make-die.py")
index["files"] = dict(sorted(index["files"].items()))
Path("fixtures/index.json").write_text(json.dumps(index, indent=2) + "\n")
print({p: (OUT / p).stat().st_size for p in ("die.gds", "die.oas", "die-stack.json")})
