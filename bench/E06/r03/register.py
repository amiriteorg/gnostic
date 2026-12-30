"""R03: does the memory package lie in the same place in three programs' files? Run from the workspace root:
  target/release/gnostic-cli landmarks --out OUT/landmarks.json
  python bench/E06/r03/register.py OUT [STEP]
Needs cadquery-ocp and klayout. Writes OUT/registration.json and OUT/residuals.csv; ends with 1 if a gate fails.

STEP (Open CASCADE) gives the package and the die's placement, GDSII and OASIS (KLayout) the layout, KiCad's board file
the seat of the package, and the program its own scene. All are compared in the board's frame, in nanometres."""
import csv, hashlib, json, math, platform, re, sys
from pathlib import Path
import numpy as np
import klayout.db as kdb
from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPCAFControl import STEPCAFControl_Reader
from OCP.TCollection import TCollection_ExtendedString
from OCP.TDataStd import TDataStd_Name
from OCP.collections import Sequence_TDF_Label
from OCP.TDF import TDF_Label
from OCP.TDocStd import TDocStd_Document
from OCP.TopLoc import TopLoc_Location
from OCP.XCAFDoc import XCAFDoc_DocumentTool, XCAFDoc_ShapeTool as Shapes

LIMIT = 1.0                                                          # nanometres
IN, OUT = Path("fixtures/board-read-01"), Path(sys.argv[1])
STEP = Path(sys.argv[2]) if len(sys.argv) > 2 else IN / "memory-36.step"
engine = json.loads((OUT / "landmarks.json").read_text())
stack = json.loads((IN / "die-stack.json").read_text())
gates, table = [], []


def gate(name, ok, value, limit, note=""):
    gates.append(dict(name=name, passed=bool(ok), value=value, limit=limit, note=note))


def residual(group, name, a, b):
    """The distance of two points given in metres, noted in nanometres."""
    d = (np.asarray(a) - np.asarray(b)) * 1e9
    table.append([group, name, *(f"{v:.6f}" for v in d), f"{np.linalg.norm(d):.6f}"])
    return float(np.linalg.norm(d))


# --- the seat of the package, from KiCad's file. KiCad's y runs downwards.
board = (IN / "board.kicad_pcb").read_text()
x, y, turn = re.search(r'\(footprint "gnostic:memory-36" \(layer "F\.Cu"\) \(uuid "[^"]+"\)\s*\(at (\S+) (\S+) (\S+)\)', board).groups()
assert float(turn) == 0
seat = np.array([float(x), -float(y), 0.0]) * 1e-3

# --- the STEP file, read afresh
doc = TDocStd_Document(TCollection_ExtendedString("r"))
reader = STEPCAFControl_Reader()
reader.SetNameMode(True)
assert reader.ReadFile(str(STEP)) == IFSelect_RetDone and reader.Transfer(doc)
tool = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())
parts, places = {}, {}


def name_of(label):
    n = TDataStd_Name()
    return n.Get().ToExtString() if label.FindAttribute(TDataStd_Name.GetID_s(), n) else ""


def walk(label, at):
    below = Sequence_TDF_Label()
    Shapes.GetComponents_s(label, below, False)
    for k in range(1, below.Length() + 1):
        c, own = below.Value(k), TDF_Label()
        Shapes.GetReferredShape_s(c, own)
        here = at.Multiplied(Shapes.GetLocation_s(c))
        if Shapes.IsAssembly_s(own):
            places[name_of(c)] = here
            walk(own, here)
        else:
            parts[name_of(c)] = Shapes.GetShape_s(own).Moved(here)


free = Sequence_TDF_Label()
tool.GetFreeShapes(free)
walk(free.Value(1), TopLoc_Location())


def measure(shape):
    mass, box = GProp_GProps(), Bnd_Box()
    BRepGProp.VolumeProperties_s(shape, mass, 1e-9)
    BRepBndLib.AddOptimal_s(shape, box, False, False)
    c = mass.CentreOfMass()
    a, b = box.CornerMin(), box.CornerMax()
    lo, hi = np.array([a.X(), a.Y(), a.Z()]) * 1e-3 + seat, np.array([b.X(), b.Y(), b.Z()]) * 1e-3 + seat
    return dict(volume=mass.Mass() * 1e-9, centre=np.array([c.X(), c.Y(), c.Z()]) * 1e-3 + seat, lo=lo, hi=hi)


step = {n: measure(s) for n, s in parts.items()}
move = places["die-1"].Transformation()


def from_die(p):
    """From the layout's frame, in metres, to the board's, by the placement the STEP file holds."""
    from OCP.gp import gp_Pnt
    q = gp_Pnt(*(np.asarray(p) * 1e3)).Transformed(move)
    return np.array([q.X(), q.Y(), q.Z()]) * 1e-3 + seat


# The same placement from the bare text of the file, without the library that wrote it.
text = re.sub(r"\s+", "", STEP.read_text())
lines = dict(re.findall(r"#(\d+)=(.*?);", text))
numbers = lambda s: [float(v) for v in re.search(r"\(([-+.\dE,]+)\)\)$", s).group(1).split(",")]


def frame(k):
    at, z, x = re.match(r"AXIS2_PLACEMENT_3D\('[^']*',#(\d+),#(\d+),#(\d+)\)", lines[k]).groups()
    z, x, at = (np.array(numbers(lines[i])) for i in (z, x, at))
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = x, np.cross(z, x), z, at
    return m


moves = []
for v in lines.values():
    if m := re.match(r"ITEM_DEFINED_TRANSFORMATION\('[^']*','[^']*',#(\d+),#(\d+)\)", v):
        t = frame(m.group(2)) @ np.linalg.inv(frame(m.group(1)))
        if not np.allclose(t, np.eye(4), atol=1e-12):
            moves.append(t)
by_library = np.array([[move.Value(r, c) for c in range(1, 5)] for r in range(1, 4)])
off = max(np.abs(moves[0][:3] - by_library).max(), 0) if len(moves) == 1 else math.inf
gate("the die's placement in the bare text of the STEP file equals the library's", off < 1e-9, off, 1e-9, "matrix, mm")

# --- the package's parts: STEP against the program's scene
own = {}
for s in engine["solids"]:
    if s["name"].startswith("U1") and s["centre"][2] > 2e-5:
        own.setdefault(s["name"], []).append(s)
rename = {"substrate": "U1 substrate", "mould": "U1 mould", "die silicon": "U1 die", "die wiring": "U1 die insulation"}
worst = dict(place=0.0, box=0.0, volume=0.0)
seen, marks = {}, {}
for n, m in step.items():
    if n.startswith("mark "):
        marks[n] = m
        continue
    theirs = own[rename.get(n, f"U1.{n}")]
    seen[n] = sorted({s["id"] for s in theirs})
    lo = np.min([np.subtract(s["centre"], s["half"]) for s in theirs], axis=0)
    hi = np.max([np.add(s["centre"], s["half"]) for s in theirs], axis=0)
    # A lying strip: half its length without the round ends, and half its width, along its own axes.
    if n.endswith("trace"):
        c = [np.array(s["centre"]) for s in theirs]
        ext = [np.array([h[0] * abs(math.cos(s["turn"])) + h[1], h[0] * abs(math.sin(s["turn"])) + h[1], h[2]])
               for s in theirs for h in [s["half"]]]
        lo, hi = np.min([a - e for a, e in zip(c, ext)], axis=0), np.max([a + e for a, e in zip(c, ext)], axis=0)
    volume = sum(s["volume"] for s in theirs)
    if n.endswith("trace"):
        # Two strips share the disc at their corner. Beyond it the inner sides overlap in a kite, and the disc fills a
        # sector between the outer sides.
        r = theirs[0]["half"][1]
        for a, b in zip(theirs, theirs[1:]):
            bend = abs(math.remainder(b["turn"] - a["turn"], math.tau))
            volume -= (math.pi - bend / 2 + math.tan(bend / 2)) * r * r * 2 * theirs[0]["half"][2]
    worst["box"] = max(worst["box"], residual("part, lower corner", n, m["lo"], lo), residual("part, upper corner", n, m["hi"], hi))
    worst["volume"] = max(worst["volume"], abs(m["volume"] / volume - 1))
    if len(theirs) == 1:
        worst["place"] = max(worst["place"], residual("part, centre", n, m["centre"], theirs[0]["centre"]))
gate("package parts found in both files", len(seen) == len(own), f"{len(seen)} of {len(own)}", "all")
ids = [i for v in seen.values() for i in v]
gate("every part has one object number of its own", all(len(v) == 1 for v in seen.values()) and len(set(ids)) == len(ids),
     len(set(ids)), len(seen), "names in the STEP file against numbers in the program")
gate("centres of mass of the package's parts", worst["place"] <= LIMIT, worst["place"], LIMIT, "nm")
gate("corners of the package's parts", worst["box"] <= LIMIT, worst["box"], LIMIT, "nm")
gate("volumes of the package's parts", worst["volume"] <= 1e-6, worst["volume"], 1e-6, "relative")

# --- the layout: GDSII against OASIS, then both against the package and the scene
gds, oas = kdb.Layout(), kdb.Layout()
gds.read(str(IN / "die.gds"))
oas.read(str(IN / "die.oas"))
gate("GDSII and OASIS hold the same layout", kdb.LayoutDiff().compare(gds, oas, kdb.LayoutDiff.NoLayerNames, 0), "compared by KLayout",
     "no difference", "cells, shapes and arrays; GDSII has no room for the layers' names")
die, unit = gds.top_cell(), gds.dbu * 1e-6
layer = lambda l: gds.find_layer(*l)
middle = lambda b: np.array([b.left + b.right, b.bottom + b.top]) * unit / 2


def merged(cell, l):
    return [middle(p.bbox()) for p in kdb.Region(cell.begin_shapes_rec(layer(l))).merged().each()]


front = stack["front"] * 1e-9
drawn = merged(die, stack["marks"])
near = lambda p, all_: min(all_, key=lambda q: np.linalg.norm(q - p))
far = max(residual("mark, STEP against layout", n, m["centre"] * [1, 1, 0], near(m["centre"], [from_die([*d, front - 1.5e-8]) for d in drawn]) * [1, 1, 0])
          for n, m in marks.items())
gate("alignment marks: layout, placed by the STEP file, against the STEP file", len(drawn) == len(marks) == 4 and far <= LIMIT, far, LIMIT, "nm, 4 marks")
theirs = [np.array(m) for m in engine["marks_in_the_drawing"]]
far = max(residual("mark, program against layout", f"mark {k + 1}", [*d, 0], [*near(d, theirs), 0]) for k, d in enumerate(drawn))
gate("alignment marks: program against the layout", far <= LIMIT, far, LIMIT, "nm")
lands = [from_die([*b, front]) for b in merged(die, stack["bumps"])]
bumps = {n: m for n, m in step.items() if n.endswith("bump")}
far = max(residual("land against bump", n, m["centre"] * [1, 1, 0], near(m["centre"], lands) * [1, 1, 0]) for n, m in bumps.items())
gate("lands in the layout against the bumps in the package", len(lands) == len(bumps) and far <= LIMIT, far, LIMIT, f"nm, {len(bumps)} bumps")
edge = die.dbbox(layer(stack["outline"]))
corners = [from_die([a * 1e-6, b * 1e-6, front]) for a, b in ((edge.left, edge.bottom), (edge.right, edge.top))]
lo, hi = np.min(corners, axis=0), np.max(corners, axis=0)
far = max(residual("die outline", "lower", lo[:2].tolist() + [0], step["die silicon"]["lo"][:2].tolist() + [0]),
          residual("die outline", "upper", hi[:2].tolist() + [0], step["die silicon"]["hi"][:2].tolist() + [0]))
gate("outline of the die: layout against the package", far <= LIMIT, far, LIMIT, "nm")
far = residual("silicon surface", "height", [0, 0, from_die([0, 0, 0])[2]], [0, 0, engine["array"]["silicon"]])
gate("height of the silicon surface: STEP against the program", far <= LIMIT, far, LIMIT, "nm")

# --- the array and its landmark cells
[grid] = [i for i in die.each_inst() if i.is_regular_array()]
# Rows follow one another along x; the file may name the two directions either way round.
ways = sorted([(grid.a, grid.na), (grid.b, grid.nb)], key=lambda w: -w[0].x)
steps, count = np.array([[v.x, v.y] for v, _ in ways]) * unit, [n for _, n in ways]
gate("rows and columns", count == engine["array"]["count"], count, engine["array"]["count"])
far = np.abs(steps - np.diag(engine["array"]["pitch"])).max() * 1e9
gate("pitch of the cells", far <= 1e-6, far, 1e-6, "nm")
first = np.array([grid.trans.disp.x, grid.trans.disp.y]) * unit


def cells(placed, shift=(0, 0)):
    """The largest distance of a cell's part from where the program has it, over the landmark cells."""
    far, n = 0.0, 0
    for c in engine["cells"]:
        r, k = c["row_and_column"]
        at = first + steps[0] * (r + shift[0]) + steps[1] * (k + shift[1])
        for s in stack["layers"]:
            box = middle(grid.cell.bbox(layer(s["layer"])))
            here = placed([*(at + box), (s["bottom"] + s["top"]) * 0.5e-9])
            there = c["parts"][s["name"]]
            n += 1
            d = np.linalg.norm(here - there) * 1e9
            if shift == (0, 0) and placed is from_die:
                residual("cell part", f"row {r} column {k} {s['name']}", here, there)
            far = max(far, d)
    return float(far), n


far, n = cells(from_die)
gate("parts of the landmark cells: layout, placed by the STEP file, against the program", far <= LIMIT, far, LIMIT, f"nm, {n} parts of {len(engine['cells'])} cells")
straight = lambda p: np.asarray(p) + seat + [0, 0, engine["array"]["silicon"]]
gate("control: without the half turn the same test fails", cells(straight)[0] > LIMIT, cells(straight)[0], LIMIT, "nm, must be above")
gate("control: one column off the same test fails", cells(from_die, (0, 1))[0] > LIMIT, cells(from_die, (0, 1))[0], LIMIT, "nm, must be above")

digest = lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
from importlib.metadata import version
report = dict(schema=1, question="R03: one place for package, layout and scene", passed=all(g["passed"] for g in gates), limit_nm=LIMIT, gates=gates,
              files={p.name: digest(p) for p in (STEP, IN / "die.gds", IN / "die.oas", IN / "die-stack.json", IN / "memory-36.json", IN / "board.kicad_pcb")},
              landmarks=digest(OUT / "landmarks.json"), objects={n: v for n, v in sorted(seen.items())},
              tools={"python": platform.python_version(), "klayout": version("klayout"), "cadquery-ocp": version("cadquery-ocp"), "numpy": np.__version__},
              machine=platform.machine())
(OUT / "registration.json").write_text(json.dumps(report, indent=1) + "\n")
with open(OUT / "residuals.csv", "w", newline="") as f:
    w = csv.writer(f, lineterminator="\n")
    w.writerow(["group", "name", "dx_nm", "dy_nm", "dz_nm", "distance_nm"])
    w.writerows(table)
for g in gates:
    print("pass" if g["passed"] else "FAIL", g["name"], "|", g["value"], "| limit", g["limit"], g["note"])
print(f"{sum(g['passed'] for g in gates)} of {len(gates)} gates passed.")
sys.exit(0 if report["passed"] else 1)
