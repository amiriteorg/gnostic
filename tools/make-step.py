"""Writes the memory package as a STEP assembly with named parts, from the package table and the die's layer stack.
Run from the workspace root: python tools/make-step.py [OUT.step]. Needs cadquery-ocp.

Package frame: millimetres, z = 0 on the board's copper, x and y as on the board. The die keeps its own frame, the one
its layout is drawn in: z = 0 on the silicon surface, z up towards the wiring. Its placement in the assembly is the
registration of layout to package: half a turn about x, then up to the height of the silicon surface."""
import hashlib, json, math, re, sys
from pathlib import Path
from OCP.BRep import BRep_Builder
from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut, BRepAlgoAPI_Common, BRepAlgoAPI_Fuse
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakeSphere
from OCP.gp import gp_Ax1, gp_Ax2, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.STEPCAFControl import STEPCAFControl_Writer
from OCP.STEPControl import STEPControl_AsIs
from OCP.TCollection import TCollection_ExtendedString
from OCP.TDataStd import TDataStd_Name
from OCP.TDocStd import TDocStd_Document
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS_Compound
from OCP.XCAFDoc import XCAFDoc_DocumentTool

IN = Path("fixtures/board-read-01")
OUT = Path(sys.argv[1] if len(sys.argv) > 1 else IN / "memory-36.step")
p = json.loads((IN / "memory-36.json").read_text())
stack = json.loads((IN / "die-stack.json").read_text())
MARKS = [(x, y) for x in (-1.15, 1.15) for y in (-0.95, 0.95)]      # in the die's drawing, millimetres


def box(size, z, at=(0.0, 0.0)):
    return BRepPrimAPI_MakeBox(gp_Pnt(at[0] - size[0] / 2, at[1] - size[1] / 2, z[0]),
                               gp_Pnt(at[0] + size[0] / 2, at[1] + size[1] / 2, z[1])).Shape()


def post(at, d, z):
    return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(*at, z[0]), gp_Dir(0, 0, 1)), d / 2, z[1] - z[0]).Shape()


def track(points, w, z):
    """One piece of copper along a line with corners, round at its ends and corners."""
    whole = post(points[0], w, z)
    for a, b in zip(points, points[1:]):
        long, turn = math.dist(a, b), gp_Trsf()
        turn.SetRotation(gp_Ax1(gp_Pnt(*a, 0), gp_Dir(0, 0, 1)), math.atan2(b[1] - a[1], b[0] - a[0]))
        bar = BRepBuilderAPI_Transform(box((long, w), z, (a[0] + long / 2, a[1])), turn, True).Shape()
        for shape in (bar, post(b, w, z)):
            whole = BRepAlgoAPI_Fuse(whole, shape).Shape()
    return whole


ball_top = p["ball"]["height"]
sub_top = ball_top + p["substrate"]["thickness"]
trace_top = sub_top + p["traces"]["thickness"]
face = trace_top + p["bump"]["height"]                               # the die's wiring side
back = face + p["die"]["thickness"]
top = face + p["mould"]["thickness"]
silicon = face + stack["front"] * 1e-6
ways = {r["id"]: r for r in p["traces"]["routes"]}
seat_at = p["die"]["at"]                                             # the die lies beside the package's middle

parts = [("substrate", box(p["substrate"]["size"], (ball_top, sub_top)))]
mould = BRepAlgoAPI_Cut(box(p["mould"]["size"], (sub_top, top)), box(p["die"]["size"], (face, back), seat_at)).Shape()
parts.append(("mould", mould))
for b in p["balls"]:
    r, h = p["ball"]["diameter"] / 2, ball_top / 2
    whole = BRepPrimAPI_MakeSphere(gp_Pnt(*b["at"], h), r).Shape()
    parts.append((f"{b['id']} ball", BRepAlgoAPI_Common(whole, box((1, 1), (0, ball_top), b["at"])).Shape()))
    pad = (ball_top, ball_top + p["substrate"]["pad_thickness"])
    parts.append((f"{b['id']} package pad", post(b["at"], p["ball"]["pad_diameter"], pad)))
    parts.append((f"{b['id']} package via", post(b["at"], p["substrate"]["via_diameter"], (ball_top, sub_top))))
    way = ways[b["id"]]
    parts.append((f"{b['id']} trace", track(way["points"], way["width"], (sub_top, trace_top))))
for b in p["bumps"]:
    parts.append((f"{b['id']} bump", post(b["at"], p["bump"]["diameter"], (trace_top, face))))

# The die in its own frame: silicon below 0, wiring above, crosses on the wiring side.
front, thick = stack["front"] * 1e-6, p["die"]["thickness"]
die = [("die silicon", box(p["die"]["size"], (front - thick, 0))), ("die wiring", box(p["die"]["size"], (0, front)))]
for k, m in enumerate(MARKS):
    z = (front - 3e-5, front)
    die.append((f"mark {k + 1}", BRepAlgoAPI_Fuse(box((0.04, 0.004), z, m), box((0.004, 0.04), z, m)).Shape()))
turn, up = gp_Trsf(), gp_Trsf()
turn.SetRotation(gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(1, 0, 0)), math.pi)
up.SetTranslation(gp_Vec(*seat_at, silicon))
seat = TopLoc_Location(up.Multiplied(turn))

doc = TDocStd_Document(TCollection_ExtendedString("memory-36"))
tool = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())


def named(label, name):
    TDataStd_Name.Set_s(label, TCollection_ExtendedString(name))


def group(name, shapes):
    whole, build = TopoDS_Compound(), BRep_Builder()
    build.MakeCompound(whole)
    root = tool.AddShape(whole, True)
    named(root, name)
    for n, s in shapes:
        own = tool.AddShape(s, False)
        named(own, n)
        named(tool.AddComponent(root, own, TopLoc_Location()), n)
    return root


package = group("memory-36", parts)
named(tool.AddComponent(package, group("die-1", die), seat), "die-1")
tool.UpdateAssemblies()

Interface_Static.SetCVal_s("write.step.schema", "AP214IS")
Interface_Static.SetCVal_s("write.step.unit", "MM")
writer = STEPCAFControl_Writer()
writer.SetNameMode(True)
writer.Transfer(doc, STEPControl_AsIs)
OUT.parent.mkdir(parents=True, exist_ok=True)
if writer.Write(str(OUT)) != IFSelect_RetDone:
    sys.exit("the file could not be written")
# The header holds the time of writing and nothing else that changes: fix it so that equal parts give equal files.
text = OUT.read_text()
text = re.sub(r"FILE_NAME\(.*?\);", "FILE_NAME('memory-36','2026-12-30T00:00:00',('gnostic'),('Apostate Research'),"
              "'Open CASCADE','tools/make-step.py','');", text, count=1, flags=re.S)
OUT.write_text(text)
if OUT.parent == IN:
    index = json.loads(Path("fixtures/index.json").read_text())
    digest = hashlib.sha256(OUT.read_bytes()).hexdigest()
    index["files"][f"board-read-01/{OUT.name}"] = dict(sha256=digest, licence="MIT", source="tools/make-step.py")
    index["files"] = dict(sorted(index["files"].items()))
    Path("fixtures/index.json").write_text(json.dumps(index, indent=2) + "\n")
print(f"{OUT}: {len(parts) + len(die)} parts, {OUT.stat().st_size} bytes")
