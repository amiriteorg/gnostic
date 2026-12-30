"""Checks the signal traces of a board file, without the program's own reader: distances with KLayout's geometry engine,
and along each signal its length, its bends and the plane below it.
Usage from the workspace root: .tools/venv/bin/python bench/E03/signals/check.py <board.kicad_pcb>"""
import json, math, re, sys
import klayout.db as kdb

text = open(sys.argv[1]).read()
f = r"(-?[\d.]+)"
U = 1e6                                            # one unit is a nanometre
um = lambda v: round(float(v) * U)
names = dict(re.findall(r'\(net (\d+) "([^"]*)"\)', text))
disc = lambda x, y, d: kdb.Polygon.ellipse(kdb.Box(um(x - d / 2), um(y - d / 2), um(x + d / 2), um(y + d / 2)), 64)
top, ways, pads, holes = {}, {}, {}, []            # copper on F.Cu by net; pieces, pads and holes
add = lambda net, shape: top.setdefault(net, kdb.Region()).insert(shape)
for x, y, u, v, w, layer, net in re.findall(rf'\(segment \(start {f} {f}\) \(end {f} {f}\) \(width {f}\) \(layer "([^"]+)"\) \(net (\d+)\)', text):
    a, b, w = (float(x), float(y)), (float(u), float(v)), float(w)
    assert layer == "F.Cu"
    add(names[net], kdb.Path([kdb.Point(um(a[0]), um(a[1])), kdb.Point(um(b[0]), um(b[1]))], um(w), um(w) // 2, um(w) // 2, True).polygon())
    ways.setdefault(names[net], []).append((a, b, w))
for x, y, size, drill, net in re.findall(rf'\(via \(at {f} {f}\) \(size {f}\) \(drill {f}\) \(layers "F.Cu" "B.Cu"\) \(net (\d+)\)', text):
    add(names[net], disc(float(x), float(y), float(size)))
    holes.append((float(x), float(y), float(size), names[net]))
for value, at, body in re.findall(r'\(footprint "gnostic:([^"]+)" \(layer "F.Cu"\) \(uuid "[^"]+"\) \(at ([^)]+)\)(.*?)\n\)', text, re.S):
    ox, oy, turn = map(float, at.split())
    for pad, kind, shape, px, py, w, h, more in re.findall(rf'\(pad "([^"]+)" (\w+) (\w+) \(at {f} {f}[^)]*\) \(size {f} {f}\)([^\n]*)', body):
        px, py, w, h = map(float, (px, py, w, h))
        if round(turn) % 180 == 90:
            px, py, w, h = py, -px, h, w
        x, y, net = ox + px, oy + py, re.search(r'\(net \d+ "([^"]*)"\)', more).group(1)
        add(net or f"{value} {x:g} {y:g}", disc(x, y, w) if shape == "circle" else kdb.Polygon(kdb.Box(um(x - w / 2), um(y - h / 2), um(x + w / 2), um(y + h / 2))))
        pads.setdefault(net, []).append((value, x, y, w, h))
        if kind == "thru_hole":
            holes.append((x, y, w, net))
body = re.search(r'\(zone \(net \d+\) \(net_name "GND"\) \(layer "In1.Cu"\).*?\(filled_polygon \(layer "In1.Cu"\) \(pts ([^\n]+)\)\)', text, re.S).group(1)
plane = kdb.Region(kdb.Polygon([kdb.Point(um(x), um(y)) for x, y in re.findall(rf"\(xy {f} {f}\)", body)]))
plane.merge()

for r in top.values():
    r.merge()
close = []
for k, a in enumerate(sorted(top)):
    for b in sorted(top)[k + 1:]:
        if not (top[a] & top[b]).is_empty():
            sys.exit(f"{a} touches {b}")
        found = [e.distance() for e in top[a].separation_check(top[b], um(0.5)).each()]
        if found:
            close.append((round(min(found) / U, 4), a, b))
signals = {}
for net in sorted(set(ways) - {"GND", "VDD", "TDR"}):
    ps = ways[net]
    assert all(math.dist(p[1], q[0]) < 1e-6 for p, q in zip(ps, ps[1:])), f"{net} is not one way"
    way = [math.atan2(b[1] - a[1], b[0] - a[0]) for a, b, _ in ps]
    on = lambda part, at: any(v == part and abs(at[0] - x) <= w / 2 + 1e-6 and abs(at[1] - y) <= h / 2 + 1e-6 for v, x, y, w, h in pads[net])
    signals[net] = dict(
        length_mm=round(sum(math.dist(a, b) for a, b, _ in ps), 4),
        narrow_mm=round(sum(math.dist(a, b) for a, b, w in ps if w < 0.3), 4),
        pieces=len(ps),
        sharpest_bend_degrees=round(max(abs(math.degrees(math.remainder(b - a, math.tau))) for a, b in zip(way, way[1:])), 3),
        starts_at_a_ball=on("memory-36", ps[0][0]), ends_at_a_finger=on("edge-31", ps[-1][1]),
        copper_not_over_the_return_plane_mm2=round((top[net] - plane).area() / U / U, 6))
lengths = [s["length_mm"] for s in signals.values()]
# The ground area on the top: how far it keeps from everything that is not ground, and from the parts' ground pads.
body = re.search(r'\(zone \(net \d+\) \(net_name "GND"\) \(layer "F.Cu"\).*?\(filled_polygon \(layer "F.Cu"\) \(pts ([^\n]+)\)\)', text, re.S).group(1)
area = kdb.Region(kdb.Polygon([kdb.Point(um(x), um(y)) for x, y in re.findall(rf"\(xy {f} {f}\)", body)]))
area.merge()


def apart(a, b, most=12):
    """Distance between two regions in mm, 0 where they meet."""
    if not (a & b).is_empty():
        return 0.0
    found = [e.distance() for e in a.separation_check(b, um(most), False, kdb.Region.Euclidian).each()]
    return round(min(found) / U, 3) if found else None


others = {"signals": kdb.Region(), "test line": kdb.Region(), "parts": kdb.Region(), "marks": kdb.Region()}
for net, shapes in top.items():
    others["test line" if net == "TDR" else "signals" if net in signals else "marks" if net.startswith("fid") else "parts"] += shapes if net != "GND" else kdb.Region()
for net in ("GND", "VDD"):                                 # the parts' own ground pads and what leads from them
    for value, x, y, w, h in pads[net]:
        if value != "edge-31":
            others["parts"].insert(kdb.Box(um(x - w / 2), um(y - h / 2), um(x + w / 2), um(y + h / 2)))
for a, b, w in ways["GND"]:
    if a[0] < 100:
        others["parts"].insert(kdb.Path([kdb.Point(um(a[0]), um(a[1])), kdb.Point(um(b[0]), um(b[1]))], um(w), um(w) // 2, um(w) // 2, True).polygon())
clear = {k: apart(area, r.merged()) for k, r in others.items()}
# The legend: strokes nearer than 0.2 mm belong to one letter or word. What is the next pad, via or other print from it?
strokes = [kdb.Path([kdb.Point(um(x), um(y)), kdb.Point(um(u), um(v)) if (x, y) != (u, v) else kdb.Point(um(u) + 1, um(v))], um(w), um(w) // 2, um(w) // 2, True).polygon()
           for x, y, u, v, w in re.findall(rf'\(gr_line \(start {f} {f}\) \(end {f} {f}\) \(stroke \(width {f}\) \(type solid\)\) \(layer "F.SilkS"\)', text)]
ink = kdb.Region(strokes).merged()
words = [ink & kdb.Region(p) for p in ink.sized(um(0.1)).merged().each()]
bare = kdb.Region([kdb.Box(um(x - w / 2), um(y - h / 2), um(x + w / 2), um(y + h / 2)) for ps in pads.values() for value, x, y, w, h in ps])
for x, y, size, _ in holes:
    bare.insert(disc(x, y, size))
bare.merge()
spot = lambda r: [round(v / U, 2) for v in (r.bbox().left, r.bbox().bottom, r.bbox().right, r.bbox().top)]
near = sorted([d, spot(w)] for w in words if (d := apart(w, bare, 2)) is not None)
legend = dict(words=len(words), nearest_pad_or_via_mm=near[:4],
              nearest_other_print_mm=min(d for k, a in enumerate(words) for b in words[k + 1:] if (d := apart(a, b, 1)) is not None),
              words_near_the_memory=sorted(b for w in words if 50 < (b := spot(w))[0] < 66 and 9 < b[1] < 23))
print(json.dumps(dict(ground_area=dict(mm2=round(area.area() / U / U, 4), clear_mm=clear), legend=legend, closest_mm=sorted(close)[:8], longest_less_shortest_mm=round(max(lengths) - min(lengths), 4), pieces=sum(s["pieces"] for s in signals.values()), signals=signals), indent=1))
