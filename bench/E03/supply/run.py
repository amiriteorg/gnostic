"""Both supply nets, and the return path without the ground area on the top layer, at two steps. Prints no times, so that
tools/same.py can compare.
Usage from the workspace root: .tools/venv/bin/python bench/E03/supply/run.py <board.kicad_pcb>"""
import re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

jobs = [(step, net, *less) for step in ("0.2", "0.1") for net, *less in (("VDD",), ("GND",), ("GND", "F.Cu"))]
run = lambda j: subprocess.run([sys.executable, "-B", "bench/E03/supply/sheets.py", sys.argv[1], j[1], j[0], *j[2:]], capture_output=True, text=True, check=True).stdout
with ThreadPoolExecutor(3) as pool:
    lines = list(pool.map(run, jobs))
value = lambda l: float(re.search(r"([\d.]+) mOhm", l).group(1))
for k in range(0, len(lines), 3):
    print("".join(re.sub(r", \d+ s$", "", l, flags=re.M) for l in lines[k:k + 3]) + f"the top copper takes off {value(lines[k + 2]) - value(lines[k + 1]):.4f} mOhm")
