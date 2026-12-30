"""Writes the synthetic reference board. Run from the workspace root with klayout installed: tools/make-board.py
It makes board.kicad_pcb, the same board with a slot in its return plane, their drill files, the package and the index.
The board is a test object drawn for this project. It copies no product and has not been opened in KiCad."""
import hashlib, json, math, uuid
from pathlib import Path
import klayout.db as kdb
import routes

OUT = Path("fixtures/board-read-01")
W, H = 120.0, 40.0
LINE = 0.374                                   # bench/E03/line: 50 ohm, effective permittivity 3
NECK = 0.13                                    # of the signals between the balls, where 50 ohm has no room
ER = 4.08
NETS = {"": 0, "GND": 1, "VDD": 2, "TDR": 3} | {net: 4 + k for k, (_, net) in enumerate(routes.SIGNALS)}
STACK = [("F.Mask", "Top Solder Mask", 0.02, "epoxy", 3.5), ("F.Cu", "copper", 0.035, None, None),
         ("dielectric 1", "prepreg", 0.2, "glass epoxy", ER), ("In1.Cu", "copper", 0.035, None, None),
         ("dielectric 2", "core", 1.0, "glass epoxy", ER), ("In2.Cu", "copper", 0.035, None, None),
         ("dielectric 3", "prepreg", 0.2, "glass epoxy", ER), ("B.Cu", "copper", 0.035, None, None),
         ("B.Mask", "Bottom Solder Mask", 0.02, "epoxy", 3.5)]
# How far the ground area on the top keeps from the parts, from the test line and from the signals. The plane below the two
# last is 0.2 mm away, so that they hardly notice it.
CLEAR = {"part": 1.5, "TDR": 3.8, "signal": 7.6}
STITCHES = [*((x, 1.25) for x in (1.25, 8, 14.5, 21, 27.5, 34, 40.5, 47, 53.5)), *((1.25, y) for y in (8.5, 14, 19.5, 25)),
            *((x, 29) for x in (1.25, 7.5, 14, 20.5, 27, 33.5, 40, 46.5, 52.5)), *((50, y) for y in (7.5, 12.5, 17.5, 22.5)),
            (11.7, 13), (11.7, 21), (15, 11), (22.8, 13.2), (22.8, 20.8), (15, 23.5),
            (30, 12.5), (40, 12.5), (35, 17.5), (44, 18.5), (28.5, 19), (40, 24)]
UM = 1000                                      # klayout works in whole micrometres here
# Letters as strokes on a field 4 wide and 6 high, y down. Drawn for this project, so that no font is needed.
LETTERS = {
    "A": ["0,6 0,2 2,0 4,2 4,6", "0,4 4,4"], "B": ["0,0 0,6 3,6 4,5 4,4 3,3 0,3", "0,0 3,0 4,1 4,2 3,3"],
    "C": ["4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5"], "D": ["0,0 0,6 2.5,6 4,4.5 4,1.5 2.5,0 0,0"], "E": ["4,0 0,0 0,6 4,6", "0,3 3,3"],
    "F": ["4,0 0,0 0,6", "0,3 3,3"], "G": ["4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5 4,3 2.4,3"], "H": ["0,0 0,6", "4,0 4,6", "0,3 4,3"], "I": ["2,0 2,6"], "J": ["4,0 4,5 3,6 1,6 0,5"],
    "K": ["0,0 0,6", "4,0 0,3.6", "1.3,2.5 4,6"], "L": ["0,0 0,6 4,6"], "M": ["0,6 0,0 2,2.6 4,0 4,6"], "N": ["0,6 0,0 4,6 4,0"],
    "O": ["1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0"], "P": ["0,6 0,0 3,0 4,1 4,2.4 3,3.4 0,3.4"], "R": ["0,6 0,0 3,0 4,1 4,2.2 3,3.2 0,3.2", "1.8,3.2 4,6"],
    "S": ["4,1 3,0 1,0 0,1 0,2 1,3 3,3 4,4 4,5 3,6 1,6 0,5"], "T": ["0,0 4,0", "2,0 2,6"], "U": ["0,0 0,5 1,6 3,6 4,5 4,0"],
    "V": ["0,0 2,6 4,0"], "Y": ["0,0 2,2.8 4,0", "2,2.8 2,6"], "-": ["0.8,3 3.2,3"], " ": [],
    "0": ["1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0"], "1": ["0.8,1.2 2,0 2,6"], "2": ["0,1 1,0 3,0 4,1 4,2 0,6 4,6"],
    "3": ["0,1 1,0 3,0 4,1 4,2 3,3 1.6,3", "3,3 4,4 4,5 3,6 1,6 0,5"], "4": ["3,6 3,0 0,4 4,4"], "5": ["4,0 0,0 0,2.6 3,2.6 4,3.6 4,5 3,6 1,6 0,5"],
    "6": ["3.6,0 1.6,0 0,2 0,5 1,6 3,6 4,5 4,3.6 3,2.6 0.2,2.6"]}


def lettering(text, x, y, high, letters=LETTERS):
    """Strokes of a line of text whose middle is at x, y."""
    k, step = high / 6, 5.4 * high / 6
    left = x - (len(text) * step - 1.4 * k) / 2
    out = []
    for i, c in enumerate(text):
        for line in letters[c]:
            ps = [tuple(float(v) for v in p.split(",")) for p in line.split()]
            ps = [(round(left + i * step + a * k, 4), round(y - high / 2 + b * k, 4)) for a, b in ps]
            out += zip(ps, ps[1:])
    return out


def box_um(b):
    return kdb.Box(*[round(v * UM) for v in b])


def uid(name):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, "gnostic/board-read-01/" + name))


def n(v):
    return f"{round(v, 6):.10g}"


def net(name):
    return f'(net {NETS[name]} "{name}")'


class Board:
    def __init__(self, slot):
        self.slot, self.items, self.holes = slot, [], []       # holes: x, y, finished diameter, land, net
        self.tracks, self.lands = [], []

    def footprint(self, ref, value, x, y, rot, pads):
        s = [f'(footprint "gnostic:{value}" (layer "F.Cu") (uuid "{uid(ref)}") (at {n(x)} {n(y)} {n(rot)})',
             f'  (property "Reference" "{ref}" (at 0 0 0) (layer "F.SilkS") (uuid "{uid(ref + "r")}"))',
             f'  (property "Value" "{value}" (at 0 0 0) (layer "F.Fab") (uuid "{uid(ref + "v")}"))']
        for name, px, py, shape, size, drill, name_net in pads:
            kind = "thru_hole" if drill else "connect" if value == "edge-31" else "smd"
            turned = size if rot == 0 else size[::-1]
            place = (x + px, y + py) if rot == 0 else (x + py, y - px)
            half = (turned[0] / 2, turned[1] / 2)
            self.lands.append((box_um((place[0] - half[0], place[1] - half[1], place[0] + half[0], place[1] + half[1])), ref))
            layers = '"*.Cu" "*.Mask"' if drill else '"F.Cu" "F.Mask"'
            hole = f" (drill {n(drill)})" if drill else ""
            s.append(f'  (pad "{name}" {kind} {shape} (at {n(px)} {n(py)} {n(rot)}) (size {n(size[0])} {n(size[1])}){hole}'
                     f' (layers {layers}) {net(name_net)} (uuid "{uid(ref + name)}"))')
            if drill:
                assert rot == 0
                self.holes.append((x + px, y + py, drill, size[0], name_net))
        self.items.append("\n".join(s) + "\n)")

    def track(self, a, b, width, name, layer="F.Cu"):
        if NETS[name] < 4:                                       # the signals are kept whole, see board()
            self.tracks.append(([a, b], width, name))
        self.items.append(f'(segment (start {n(a[0])} {n(a[1])}) (end {n(b[0])} {n(b[1])}) (width {n(width)}) (layer "{layer}")'
                          f' (net {NETS[name]}) (uuid "{uid(f"track{a}{b}{layer}")}"))')

    def via(self, x, y, name, drill=0.2, size=0.4):
        self.items.append(f'(via (at {n(x)} {n(y)}) (size {n(size)}) (drill {n(drill)}) (layers "F.Cu" "B.Cu")'
                          f' (net {NETS[name]}) (uuid "{uid(f"via{x}{y}")}"))')
        self.holes.append((x, y, drill, size, name))

    def ink(self, strokes, width=0.15):
        """White legend, as lines. It is for the eye: no solver reads this layer."""
        for a, b in strokes:
            self.items.append(f'(gr_line (start {n(a[0])} {n(a[1])}) (end {n(b[0])} {n(b[1])}) (stroke (width {n(width)}) (type solid))'
                              f' (layer "F.SilkS") (uuid "{uid(f"ink{a}{b}")}"))')

    def bare(self, shape):
        """An opening of the upper solder mask beyond those of the pads: (x, y, x, y) for a rectangle, (x, y, r) for a disc."""
        what = (f"gr_rect (start {n(shape[0])} {n(shape[1])}) (end {n(shape[2])} {n(shape[3])})" if len(shape) == 4 else
                f"gr_circle (center {n(shape[0])} {n(shape[1])}) (end {n(shape[0] + shape[2])} {n(shape[1])})")
        self.items.append(f'({what} (stroke (width 0) (type solid)) (fill solid) (layer "F.Mask") (uuid "{uid(f"bare{shape}")}"))')

    def plane(self, name, layer, box, clear=0.1, cut=None):
        """A filled rectangle with an opening around every hole of another net."""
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
        self.zone(name, layer, [(box[0], box[1]), (box[2], box[1]), (box[2], box[3]), (box[0], box[3])], shapes[0], clear)

    def zone(self, name, layer, outline, fill, clear):
        points = lambda ps: " ".join(f"(xy {n(x)} {n(y)})" for x, y in ps)
        filled = [(q.x / UM, q.y / UM) for q in fill.each_point_hull()]
        self.items.append(f'(zone (net {NETS[name]}) (net_name "{name}") (layer "{layer}") (uuid "{uid(layer)}") (hatch edge 0.5)\n'
                          f'  (connect_pads yes (clearance {n(clear)})) (min_thickness 0.1) (fill yes (thermal_gap 0.1) (thermal_bridge_width 0.1))\n'
                          f'  (polygon (pts {points(outline)}))\n  (filled_polygon (layer "{layer}") (pts {points(filled)}))\n)')

    def pour(self):
        """Ground on the top copper left of the memory. Out to the rim like the inner planes, but wide of everything that
        carries a signal or the supply: around each of these, widened with 45 degree corners, it has a window."""
        def wide(region, by):
            t = by * math.tan(math.pi / 8)
            um = lambda v: round(math.copysign(math.ceil(abs(v) * UM - 1e-6), v))
            corners = [(by, t), (t, by), (-t, by), (-by, t), (-by, -t), (-t, -by), (t, -by), (by, -t)]
            return region.minkowski_sum(kdb.Polygon([kdb.Point(um(x), um(y)) for x, y in corners])).merged()
        path = lambda ps, w: kdb.Path([kdb.Point(round(x * UM), round(y * UM)) for x, y in ps], round(w * UM)).polygon()
        kept = {kind: kdb.Region() for kind in CLEAR}
        for points, width, name in self.tracks:
            kind = "signal" if NETS[name] > 3 else "TDR" if name == "TDR" else "part"
            kept[kind].insert(path(points, width))
            for x, y, _, size, _ in self.holes:
                if kind == "part" and (x, y) in points:
                    kept[kind].insert(box_um((x - size / 2, y - size / 2, x + size / 2, y + size / 2)))
        for box, ref in self.lands:
            if ref != "J2":
                kept["TDR" if ref.startswith("TP") else "signal" if ref == "U1" else "part"].insert(box)
        # Parts that stand close together share one window.
        near = kept["part"].sized(1900).merged()
        kept["part"] = kdb.Region([p.bbox().enlarged(-1900, -1900) for p in near.each()])
        fill = kdb.Region(box_um((0.5, 0.5, W, 30)))
        for kind, by in CLEAR.items():
            fill -= wide(kept[kind], by)
        # Nothing narrower than a millimetre, and no sharp corner.
        everywhere = kdb.Region(box_um((-9, -9, W + 9, H + 9)))
        fill = wide(everywhere - wide(everywhere - fill, 0.5), 0.5) & fill
        left = [p for p in fill.each_merged() if p.inside(kdb.Point(30 * UM, 10 * UM))]
        assert len(left) == 1
        self.zone("GND", "F.Cu", [(0.5, 0.5), (60, 0.5), (60, 30), (0.5, 30)], left[0].resolved_holes(), CLEAR["part"])
        return left[0]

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
            "(layers\n" + layers + "\n)", "(setup (stackup\n" + "\n".join(rows) + "\n  (edge_connector bevelled)\n) (pad_to_mask_clearance 0.05))",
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
    # The memory: 36 balls at 0.8 mm. Of the four columns on the left, rows B and D carry the supply, C and E the return.
    # The signals lie around them on three sides.
    x0, y0 = routes.CHIP
    balls = {f"{'BCDE'[r]}{c + 1}": ("VDD", "GND")[r % 2] for r in range(4) for c in range(4)} | dict(routes.SIGNALS)
    where = {name: routes.ball(name) for name in sorted(balls)}
    b.footprint("U1", "memory-36", x0, y0, 0, [(k, x - x0, y - y0, "circle", (0.4, 0.4), 0, balls[k]) for k, (x, y) in where.items()])
    for name, (x, y) in where.items():
        if balls[name] in ("VDD", "GND"):
            b.track((x, y), (x + 0.4, y + 0.4), 0.2, balls[name])
            b.via(x + 0.4, y + 0.4, balls[name])
    # Four capacitors to the left of the memory. In parallel their loops keep the supply's inductance low.
    # C1 and C3 are turned by 90 degrees, so their first pad lies below their second.
    small = [("1", -0.775, 0, "rect", (0.8, 0.95), 0, "VDD"), ("2", 0.775, 0, "rect", (0.8, 0.95), 0, "GND")]
    for ref, x, y, turn in (("C1", 53.2, 16, 90), ("C3", 56, 16, 90), ("C4", 56, 12, 0), ("C5", 56, 20, 0)):
        b.footprint(ref, "1uF-0603", x, y, turn, small)
    large = [("1", -1.475, 0, "rect", (1.15, 1.8), 0, "VDD"), ("2", 1.475, 0, "rect", (1.15, 1.8), 0, "GND")]
    b.footprint("C2", "10uF-1206", 17, 17, 0, large)
    sides = [(x, y, x, y + s, w) for x in (53.2, 56) for y, s, w in ((16.775, 1.125, "VDD"), (15.225, -1.125, "GND"))]
    sides += [(x, y, x + s, y, w) for y in (12, 20) for x, s, w in ((55.225, -1.125, "VDD"), (56.775, 1.125, "GND"))]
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
    b.via(30, 25, "GND", 0.3, 0.6)
    b.via(90, 30, "GND", 0.3, 0.6)
    # Beside the slot, so that the return current can change planes there.
    for x in (54, 66):
        for y in (32, 36):
            b.via(x, y, "GND", 0.3, 0.6)
    # The edge connector: gold fingers 1 mm from the edge, two signals between two returns, each return with its own via.
    ends = [("GND", 4 + 2.4 * k) for k in range(11)] + [(net, wide[-1][1]) for net, (_, wide) in routes.board().items()]
    ends.sort(key=lambda e: e[1])
    b.footprint("J2", "edge-31", 117.7, y0, 0, [(str(k + 1), 0, y - y0, "rect", (2.6, 0.55 if net == "GND" else 0.5), 0, net) for k, (net, y) in enumerate(ends)])
    b.bare((116.2, 3.5, W, 28.5))
    for k in range(11):
        # The last via steps aside, off the rim of the supply plane, which ends at 28 mm.
        y = 4 + 2.4 * k
        way = [(116.6, y), (115.4, y)] if k < 10 else [(116.6, y), (116.0, y), (115.4, y + 0.6)]
        for p, q in zip(way, way[1:]):
            b.track(p, q, 0.4, "GND")
        b.via(*way[-1], "GND", 0.3, 0.6)
    for net, (neck, wide) in routes.board().items():
        for part, width in ((neck, NECK), (wide, LINE)):
            b.tracks.append((part, width, net))
            for p, q in zip(part, part[1:]):
                b.track(p, q, width, net)
    # Three marks by which a machine that places parts finds the board.
    for k, (x, y) in enumerate([(4, 4), (4, 36), (116, 36)]):
        b.footprint(f"FID{k + 1}", "fiducial", x, y, 0, [("1", 0, 0, "circle", (1.0, 1.0), 0, "")])
        b.bare((x, y, 1.0))
    # Ground on the top, tied to the planes below along its rim and here and there inside.
    b.pour()
    for x, y in STITCHES:
        b.via(x, y, "GND", 0.3, 0.6)
    # The legend: names beside the parts, lines along the capacitors, corners around the memory with a mark at ball A1.
    for text, x, y, high in [("C1", 51.9, 16, 0.8), ("C3", 57.27, 15.85, 0.7), ("C4", 52.85, 12, 0.8), ("C5", 52.85, 20, 0.8), ("U1", 57.2, 17.75, 0.7),
                             ("C2", 17, 18.75, 0.9), ("J1", 8, 17, 1.0), ("VDD", 8, 12.1, 0.8), ("GND", 8, 21.95, 0.8), ("TP1", 10, 32.6, 0.9),
                             ("TP2", 110, 32.6, 0.9), ("J2", 114, 2.3, 1.0), ("GNOSTIC BOARD READ 01", 33, 6, 1.5), ("SYNTHETIC TEST OBJECT", 33, 8.6, 1.0)]:
        b.ink(lettering(text, x, y, high))
    for x in (53.2 + 0.68, 56 - 0.68):                           # on their other side stands the name
        b.ink([((x, 15.55), (x, 16.45))])
    for y in (12, 20):
        b.ink([((55.55, y + s * 0.68), (56.45, y + s * 0.68)) for s in (-1, 1)])
    b.ink([((16.4, 15.85), (17.6, 15.85))])
    for sx in (-1, 1):
        for sy in (-1, 1):
            if (sx, sy) != (-1, -1):
                b.ink([((x0 + sx * 3.05, y0 + sy * 3.05), (x0 + sx * 2.4, y0 + sy * 3.05)), ((x0 + sx * 3.05, y0 + sy * 3.05), (x0 + sx * 3.05, y0 + sy * 2.4))])
    b.ink([((57.75, 13.17), (57.97, 12.95)), ((57.62, 12.82), (57.62, 12.82))], 0.18)
    b.plane("GND", "In1.Cu", (0.5, 0.5, W - 0.5, H - 0.5), cut=(55, 29, 65, 39) if slot else None)
    b.plane("VDD", "In2.Cu", (2, 2, 118, 28))
    b.plane("GND", "B.Cu", (0.5, 0.5, W - 0.5, H - 0.5))
    return b


def package():
    """Flip-chip memory package, in millimetres from the centre of the ball grid, z up from the board's top copper."""
    ways = routes.package()
    nets = {f"{'BCDE'[r]}{c + 1}": ("VDD", "GND")[r % 2] for r in range(4) for c in range(4)} | dict(routes.SIGNALS)
    return dict(
        schema=2, id="memory-36", unit="mm", note="Synthetic. A flip-chip memory package drawn for this project.",
        balls=[dict(id=k, net=nets[k], at=ps[0]) for k, (_, ps) in ways.items()],
        ball=dict(material="tin silver copper", pad_diameter=0.4, diameter=0.45, height=0.25),
        substrate=dict(material="glass epoxy", size=[5.6, 5.6], thickness=0.3, pad_thickness=0.015, via_diameter=0.1),
        bumps=[dict(id=k, net=nets[k], at=ps[-1]) for k, (_, ps) in ways.items()],
        bump=dict(material="copper", diameter=0.08, height=0.05),
        traces=dict(material="copper", thickness=0.015, routes=[dict(id=k, width=w, points=ps) for k, (w, ps) in ways.items()]),
        die=dict(material="silicon", size=[2.4, 2.0], at=list(routes.DIE), thickness=0.2),
        mould=dict(material="moulding compound", size=[5.6, 5.6], thickness=0.5))


def marking():
    """What a laser wrote on the package, in millimetres from its centre, y up. For the eye only."""
    lines = [("GNOSTIC", 1.20, 0.70), ("MEMORY-36", 0.14, 0.58), ("SYNTHETIC", -0.82, 0.46), ("NOT A REAL PART", -1.60, 0.32)]
    letters = LETTERS | {"I": ["2,0 2,6", "0.9,0 3.1,0", "0.9,6 3.1,6"]}
    strokes = [[a[0], -a[1], b[0], -b[1]] for text, y, high in lines for a, b in lettering(text, 0.0, -y, high, letters)]
    return dict(schema=1, unit="mm", note="Laser marking of a made-up device. Drawn for the eye, read by no solver.", width=0.07,
                strokes=strokes, dot=dict(at=[-2.2, 2.2], diameter=0.42))


files = {}
for name, slot in (("board", False), ("board-slot", True)):
    b = board(slot)
    files[f"{name}.kicad_pcb"], files[f"{name}.drl"] = b.text(), b.drill()
files["memory-36.json"] = json.dumps(package(), indent=1) + "\n"
files["marking.json"] = json.dumps(marking()) + "\n"
OUT.mkdir(parents=True, exist_ok=True)
for name, text in files.items():
    (OUT / name).write_text(text)
index = json.loads(Path("fixtures/index.json").read_text())
index["files"].pop("board-read-01/derived.json", None)          # out of date until gnostic-cli derive --write
index["files"] |= {f"board-read-01/{k}": {"sha256": hashlib.sha256(v.encode()).hexdigest(), "licence": "MIT", "source": "tools/make-board.py"} for k, v in files.items()}
index["files"] = dict(sorted(index["files"].items()))
Path("fixtures/index.json").write_text(json.dumps(index, indent=2) + "\n")
print({k: len(v) for k, v in files.items()})
