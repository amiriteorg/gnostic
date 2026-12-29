"""Every R01 arm against the docket's table. Usage: table.py (from bench/E04/r01). Writes table.md, exits 1 on a miss."""
import json, re, sys
from pathlib import Path

target = {"1 A": (300, 304.466661, 314.855722, 321.520612), "10 V": (300, 304.382365, 313.740433, 318.525781)}
work = {"1 A": 213.648589171, "10 V": 188.623544254}
rows = []
for r in json.load(open("gates/r01-rows.json")):
    arm = "gnostic " + r["arm"]
    rows.append((r["drive"], r["feedback"], arm, r["window_ms"], r["kelvin"], r["work_j"], f"{r['seconds'] * 1e3:.0f} ms", r["rejected"]))
for f in sorted(Path("precice/raw").glob("*.mass.txt")):
    drive, w, extra = re.match(r"(\w+)-([\d.]+?)(-\w+)?\.mass", f.name).groups()
    t = {float(a): float(b) for a, b in (l.split() for l in open(f) if l[0] != "#")}
    d = f.with_name(f.name.replace("mass", "drive")).read_text()
    real = max(float(x) for x in re.findall(r"([\d.]+) real", f.with_name(f.name.replace("mass", "cost")).read_text()))
    rows.append(("1 A" if drive == "current" else "10 V", "frozen" if extra == "-frozen" else "active",
                 "preCICE" + (", at least 6 iterations" if extra == "-extra" else ""), float(w) * 1e3, [t[k] for k in (0, 1, 5, 20)],
                 float(re.search(r"work (\S+)", d)[1]), f"{real * 1e3:.0f} ms", "-"))
bad = 0
out = ["| Drive | Feedback | Arm | Window ms | 1 s | 5 s | 20 s | Largest error K | Supply work J | Wall time | Rejected |", "|---|---|---|---|---|---|---|---|---|---|---|"]
for drive, feedback, arm, w, k, j, cost, rejected in sorted(rows, key=lambda r: (r[0], r[1], r[2], -r[3])):
    e = max(abs(a - b) for a, b in zip(k, target[drive])) if feedback == "active" else abs(k[3] - 319.865241060)
    ok = e <= 1e-5 and abs(j - (work[drive] if feedback == "active" else 200)) < 1e-4
    bad += not ok
    out.append(f"| {drive} | {feedback} | {arm} | {w:g} | {k[1]:.6f} | {k[2]:.6f} | {k[3]:.6f} | {e:.1e}{'' if ok else ' MISS'} | {j:.6f} | {cost} | {rejected} |")
Path("table.md").write_text("\n".join(out) + "\n")
print("\n".join(out))
sys.exit(bad > 0)
