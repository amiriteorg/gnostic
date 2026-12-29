"""Writes the synthetic reference board. Run from the workspace root with klayout installed: tools/make-board.py
It makes board.kicad_pcb, the same board with a slot in its return plane, their drill files, the package and the index.
The board is a test object drawn for this project. It copies no product and has not been opened in KiCad."""
import hashlib, json, uuid
from pathlib import Path
import klayout.db as kdb

OUT = Path("fixtures/board-read-01")
W, H = 120.0, 40.0
LINE = 0.374                                   # bench/E03/line: 50 ohm, effective permittivity 3
ER = 4.08
NETS = {"": 0, "GND": 1, "VDD": 2, "TDR": 3}
STACK = [("F.Mask", "Top Solder Mask", 0.02, "epoxy", 3.5), ("F.Cu", "copper", 0.035, None, None),
         ("dielectric 1", "prepreg", 0.2, "glass epoxy", ER), ("In1.Cu", "copper", 0.035, None, None),
         ("dielectric 2", "core", 1.0, "glass epoxy", ER), ("In2.Cu", "copper", 0.035, None, None),
         ("dielectric 3", "prepreg", 0.2, "glass epoxy", ER), ("B.Cu", "copper", 0.035, None, None),
         ("B.Mask", "Bottom Solder Mask", 0.02, "epoxy", 3.5)]
UM = 1000                                      # klayout works in whole micrometres here


def uid(name):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, "gnostic/board-read-01/" + name))


def n(v):
    return f"{round(v, 6):g}"


def net(name):
    return f'(net {NETS[name]} "{name}")'


class Board:
    def __init__(self, slot):
        self.slot, self.items, self.holes = slot, [], []       # holes: x, y, finished diameter, land, net

    def footprint(self, ref, value, x, y, rot, pads):
        s = [f'(footprint "gnostic:{value}" (layer "F.Cu") (uuid "{uid(ref)}") (at {n(x)} {n(y)} {n(rot)})',
             f'  (property "Reference" "{ref}" (at 0 0 0) (layer "F.SilkS") (uuid "{uid(ref + "r")}"))',
             f'  (property "Value" "{value}" (at 0 0 0) (layer "F.Fab") (uuid "{uid(ref + "v")}"))']
        for name, px, py, shape, size, drill, name_net in pads:
            kind = "thru_hole" if drill else "smd"
            layers = '"*.Cu" "*.Mask"' if drill else '"F.Cu" "F.Mask"'
            hole = f" (drill {n(drill)})" if drill else ""
            s.append(f'  (pad "{name}" {kind} {shape} (at {n(px)} {n(py)} {n(rot)}) (size {n(size[0])} {n(size[1])}){hole}'
                     f' (layers {layers}) {net(name_net)} (uuid "{uid(ref + name)}"))')
            if drill:
                assert rot == 0
                self.holes.append((x + px, y + py, drill, size[0], name_net))
        self.items.append("\n".join(s) + "\n)")

    def track(self, a, b, width, name, layer="F.Cu"):
        self.items.append(f'(segment (start {n(a[0])} {n(a[1])}) (end {n(b[0])} {n(b[1])}) (width {n(width)}) (layer "{layer}")'
                          f' (net {NETS[name]}) (uuid "{uid(f"track{a}{b}{layer}")}"))')

    def via(self, x, y, name, drill=0.2, size=0.4):
        self.items.append(f'(via (at {n(x)} {n(y)}) (size {n(size)}) (drill {n(drill)}) (layers "F.Cu" "B.Cu")'
                          f' (net {NETS[name]}) (uuid "{uid(f"via{x}{y}")}"))')
        self.holes.append((x, y, drill, size, name))

    def plane(self, name, layer, box, clear=0.1, cut=None):
        """A filled rectangle with an opening around every hole of another net."""
        box_um = lambda b: kdb.Box(*[round(v * UM) for v in b])
        fill = kdb.Region(box_um(box))
        for x, y, _, size, other in self.holes:
            if other != name:
                r = round((size / 2 + clear) * UM)
                c = (round(x * UM), round(y * UM))
                fill -= kdb.Region(kdb.Polygon.ellipse(kdb.Box(c[0] - r, c[1] - r, c[0] + r, c[1] + r), 32))
        if cut:
            fill -= kdb.Region(box_um(cut))
        shapes = [p.resolved_holes() for p in fill.each_merged()]
        assert len(shapes) == 1, f"{layer} falls into {len(shapes)} pieces"
        points = lambda ps: " ".join(f"(xy {n(x)} {n(y)})" for x, y in ps)
        outline = [(box[0], box[1]), (box[2], box[1]), (box[2], box[3]), (box[0], box[3])]
        filled = [(q.x / UM, q.y / UM) for q in shapes[0].each_point_hull()]
        self.items.append(f'(zone (net {NETS[name]}) (net_name "{name}") (layer "{layer}") (uuid "{uid(layer)}") (hatch edge 0.5)\n'
                          f'  (connect_pads yes (clearance {n(clear)})) (min_thickness 0.1) (fill yes (thermal_gap 0.1) (thermal_bridge_width 0.1))\n'
                          f'  (polygon (pts {points(outline)}))\n  (filled_polygon (layer "{layer}") (pts {points(filled)}))\n)')

    def text(self):
        layers = "\n".join(f'  ({i} "{l}" {k})' for i, l, k in [
            (0, "F.Cu", "signal"), (1, "In1.Cu", "power"), (2, "In2.Cu", "power"), (31, "B.Cu", "signal"),
            (37, "F.SilkS", "user"), (38, "B.Mask", "user"), (39, "F.Mask", "user"), (44, "Edge.Cuts", "user"), (49, "F.Fab", "user")])
        rows = []
        for name, kind, t, material, er in STACK:
            extra = f' (material "{material}") (epsilon_r {er}) (loss_tangent 0.015)' if material else ""
            rows.append(f'  (layer "{name}" (type "{kind}") (thickness {t}){extra})')
        nets = "\n".join(f'(net {i} "{name}")' for name, i in NETS.items())
        edge = f'(gr_rect (start 0 0) (end {n(W)} {n(H)}) (stroke (width 0.05) (type default)) (fill none) (layer "Edge.Cuts") (uuid "{uid("edge")}"))'
        return "\n".join([
            '(kicad_pcb (version 20240108) (generator "gnostic_make_board") (generator_version "1")',
            f"(general (thickness {n(sum(r[2] for r in STACK))}) (legacy_teardrops no))", '(paper "A4")',
            "(layers\n" + layers + "\n)", "(setup (stackup\n" + "\n".join(rows) + "\n) (pad_to_mask_clearance 0.05))",
            nets, *self.items, edge, ")", ""])

    def drill(self):
        sizes = sorted({h[2] for h in self.holes})
        out = ["M48", "; plated holes, finished size", "METRIC,TZ", *[f"T{i + 1}C{s:.3f}" for i, s in enumerate(sizes)], "%", "G90", "G05"]
        for i, s in enumerate(sizes):
            # Drill files point y upwards, board files downwards.
            out += [f"T{i + 1}", *[f"X{x:.4f}Y{-y:.4f}" for x, y, d, *_ in self.holes if d == s]]
        return "\n".join(out + ["M30", ""])


def board(slot):
    b = Board(slot)
    b.footprint("J1", "supply", 8, 14, 0, [("1", 0, 0, "circle", (2.4, 2.4), 1.3, "VDD"), ("2", 0, 6, "circle", (2.4, 2.4), 1.3, "GND")])
    # The memory: 16 balls at 0.8 mm. Rows A and C carry the supply, B and D the return. Signal balls are left out.
    balls = [(f"{'ABCD'[r]}{c + 1}", (c - 1.5) * 0.8, (r - 1.5) * 0.8, "circle", (0.4, 0.4), 0, ("VDD", "GND")[r % 2]) for r in range(4) for c in range(4)]
    b.footprint("U1", "memory-16", 60, 16, 0, balls)
    for name, x, y, *_, which in balls:
        b.track((60 + x, 16 + y), (60.4 + x, 16.4 + y), 0.2, which)
        b.via(60.4 + x, 16.4 + y, which)
    # C1 is turned by 90 degrees, so its first pad lies below its second.
    small = [("1", -0.775, 0, "rect", (0.8, 0.95), 0, "VDD"), ("2", 0.775, 0, "rect", (0.8, 0.95), 0, "GND")]
    # One on each side of the memory. Four loops in parallel keep the supply's inductance low.
    b.footprint("C1", "1uF-0603", 64, 16, 90, small)
    b.footprint("C3", "1uF-0603", 56, 16, 90, small)
    b.footprint("C4", "1uF-0603", 60, 11.5, 0, small)
    b.footprint("C5", "1uF-0603", 60, 20.5, 0, small)
    large = [("1", -1.475, 0, "rect", (1.15, 1.8), 0, "VDD"), ("2", 1.475, 0, "rect", (1.15, 1.8), 0, "GND")]
    b.footprint("C2", "10uF-1206", 17, 17, 0, large)
    sides = [(x, y, x, y + s, w) for x in (64, 56) for y, s, w in ((16.775, 1.125, "VDD"), (15.225, -1.125, "GND"))]
    sides += [(x, y, x + s, y, w) for y in (11.5, 20.5) for x, s, w in ((59.225, -1.125, "VDD"), (60.775, 1.125, "GND"))]
    for x, y, tx, ty, which in [*sides, (15.525, 17, 14.2, 17, "VDD"), (18.475, 17, 19.8, 17, "GND")]:
        b.track((x, y), (tx, ty), 0.4, which)
        b.via(tx, ty, which, 0.3, 0.6)
    # The 100 mm test line, with a return via beside each end.
    line = [("1", 0, 0, "rect", (LINE, LINE), 0, "TDR")]
    b.footprint("TP1", "launch", 10, 34, 0, line)
    b.footprint("TP2", "launch", 110, 34, 0, line)
    b.track((10, 34), (110, 34), LINE, "TDR")
    for x in (10, 110):
        b.via(x, 36, "GND", 0.3, 0.6)
    for x in (30, 90):
        b.via(x, 25, "GND", 0.3, 0.6)
    # Beside the slot, so that the return current can change planes there.
    for x in (54, 66):
        for y in (32, 36):
            b.via(x, y, "GND", 0.3, 0.6)
    b.plane("GND", "In1.Cu", (0.5, 0.5, W - 0.5, H - 0.5), cut=(55, 29, 65, 39) if slot else None)
    b.plane("VDD", "In2.Cu", (2, 2, 118, 28))
    b.plane("GND", "B.Cu", (0.5, 0.5, W - 0.5, H - 0.5))
    return b


def package():
    """Flip-chip memory package, in millimetres from the centre of the ball grid, z up from the board's top copper."""
    rows = [(r, c) for r in range(4) for c in range(4)]
    at = lambda r, c: [round((c - 1.5) * 0.8, 6), round((1.5 - r) * 0.8, 6)]
    name = lambda r, c: f"{'ABCD'[r]}{c + 1}"
    which = lambda r: ("VDD", "GND")[r % 2]
    return dict(
        schema=1, id="memory-16", unit="mm", note="Synthetic. A flip-chip memory package drawn for this project.",
        balls=[dict(id=name(r, c), net=which(r), at=at(r, c)) for r, c in rows],
        ball=dict(material="tin silver copper", pad_diameter=0.4, diameter=0.45, height=0.25),
        substrate=dict(material="glass epoxy", size=[4.0, 4.0], thickness=0.3, pad_thickness=0.015, via_diameter=0.1),
        bumps=[dict(id=name(r, c), net=which(r), at=[round(v / 2, 6) for v in at(r, c)]) for r, c in rows],
        bump=dict(material="copper", diameter=0.08, height=0.05),
        traces=dict(material="copper", width=0.1, thickness=0.015, route="along x, then along y"),
        die=dict(material="silicon", size=[2.4, 2.0], thickness=0.2),
        mould=dict(material="moulding compound", size=[4.0, 4.0], thickness=0.5))


files = {}
for name, slot in (("board", False), ("board-slot", True)):
    b = board(slot)
    files[f"{name}.kicad_pcb"], files[f"{name}.drl"] = b.text(), b.drill()
files["memory-16.json"] = json.dumps(package(), indent=1) + "\n"
OUT.mkdir(parents=True, exist_ok=True)
for name, text in files.items():
    (OUT / name).write_text(text)
index = json.loads(Path("fixtures/index.json").read_text())
index["files"].pop("board-read-01/derived.json", None)          # out of date until gnostic-cli derive --write
index["files"] |= {f"board-read-01/{k}": {"sha256": hashlib.sha256(v.encode()).hexdigest(), "licence": "MIT", "source": "tools/make-board.py"} for k, v in files.items()}
index["files"] = dict(sorted(index["files"].items()))
Path("fixtures/index.json").write_text(json.dumps(index, indent=2) + "\n")
print({k: len(v) for k, v in files.items()})
