"""Reads the KiCad board with KLayout's geometry engine: plane areas, and which copper hangs together.
Usage from the workspace root: .tools/venv/bin/python bench/E03/copper/check.py <board.kicad_pcb>"""
import json, re, sys
import klayout.db as kdb

text = open(sys.argv[1]).read()
f = r"(-?[\d.]+)"
U = 1e6                                            # one unit is a nanometre
um = lambda v: round(float(v) * U)
LAYERS = ["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"]
copper = {n: kdb.Region() for n in LAYERS}
labels = []                                        # layer, point, net


def disc(x, y, d, n=128):
    return kdb.Polygon.ellipse(kdb.Box(um(x - d / 2), um(y - d / 2), um(x + d / 2), um(y + d / 2)), n)


planes = {}
for net, layer, body in re.findall(r'\(zone \(net \d+\) \(net_name "([^"]+)"\) \(layer "([^"]+)"\)(.*?)\n\)', text, re.S):
    pts = re.search(r"\(filled_polygon \(layer \"[^\"]+\"\) \(pts ([^\n]+)\)\)", body).group(1)
    r = kdb.Region(kdb.Polygon([kdb.Point(um(x), um(y)) for x, y in re.findall(rf"\(xy {f} {f}\)", pts)]))
    r.merge()
    planes[f"{layer} {net}"] = r.area() / U / U
    copper[layer] += r
names = dict(re.findall(r'\(net (\d+) "([^"]*)"\)', text))
for x, y, u, v, w, layer, net in re.findall(rf'\(segment \(start {f} {f}\) \(end {f} {f}\) \(width {f}\) \(layer "([^"]+)"\) \(net (\d+)\)', text):
    copper[layer].insert(kdb.Path([kdb.Point(um(x), um(y)), kdb.Point(um(u), um(v))], um(w), um(w) // 2, um(w) // 2, True).polygon())
    labels.append((layer, um(x), um(y), names[net]))
holes = []
for x, y, size, drill, net in re.findall(rf'\(via \(at {f} {f}\) \(size {f}\) \(drill {f}\) \(layers "F.Cu" "B.Cu"\) \(net (\d+)\)', text):
    x, y = float(x), float(y)
    holes.append(disc(x, y, float(drill)))
    [copper[n].insert(disc(x, y, float(size))) for n in LAYERS]
    labels.append(("F.Cu", um(x), um(y), names[net]))
for at, body in re.findall(rf'\(footprint "[^"]+" \(layer "F.Cu"\) \(uuid "[^"]+"\) \(at ([^)]+)\)(.*?)\n\)', text, re.S):
    ox, oy, *turn = map(float, at.split())
    turn = turn[0] if turn else 0.0
    spin = kdb.DCplxTrans(1, turn, False, 0, 0)
    for kind, shape, px, py, rest, w, h, more in re.findall(rf'\(pad "[^"]+" (\w+) (\w+) \(at {f} {f}([^)]*)\) \(size {f} {f}\)([^\n]*)', body):
        p = spin * kdb.DPoint(float(px), -float(py))
        x, y, w, h = ox + p.x, oy - p.y, float(w), float(h)
        if round(turn) % 180 == 90:
            w, h = h, w
        poly = disc(x, y, w) if shape == "circle" else kdb.Polygon(kdb.Box(um(x - w / 2), um(y - h / 2), um(x + w / 2), um(y + h / 2)))
        where = LAYERS if kind == "thru_hole" else ["F.Cu"]
        [copper[n].insert(poly) for n in where]
        drill = re.search(rf"\(drill {f}\)", more)
        if drill:
            holes.append(disc(x, y, float(drill.group(1))))
        labels.append(("F.Cu", um(x), um(y), re.search(r'\(net \d+ "([^"]*)"\)', more).group(1) or "no net"))

ly = kdb.Layout()
ly.dbu = 1e-3
top = ly.create_cell("board")
index = {n: ly.layer(k + 1, 0) for k, n in enumerate(LAYERS)}
drill = ly.layer(10, 0)
for n in LAYERS:
    copper[n].merge()
    top.shapes(index[n]).insert(copper[n])
[top.shapes(drill).insert(h) for h in holes]
nets = kdb.LayoutToNetlist(kdb.RecursiveShapeIterator(ly, top, []))
layers = {n: nets.make_layer(index[n], n.replace(".", "_")) for n in LAYERS}
barrels = nets.make_layer(drill, "drill")
nets.connect(barrels)
for n in LAYERS:
    nets.connect(layers[n])
    nets.connect(layers[n], barrels)
nets.extract_netlist()
found = {}
for layer, x, y, name in labels:
    n = nets.probe_net(layers[layer], kdb.Point(x, y))
    found.setdefault(n.expanded_name() if n else "nothing", set()).add(name)
pieces = sorted("+".join(sorted(v)) for v in found.values())
shapes = sum(1 for c in nets.netlist().each_circuit() for _ in c.each_net())
print(json.dumps(dict(planes_mm2={k: round(v, 4) for k, v in planes.items()}, labelled_pieces=pieces, all_pieces=shapes, holes=len(holes)), indent=1))
