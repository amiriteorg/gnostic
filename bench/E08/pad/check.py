"""One steady cycle of supply, board, package and memory solved by ngspice, against the same cycle of the program: is the
lowest voltage at the memory's pads right to the microvolt? The network's values and the state at the start come from the
program. Whether that state is a steady one is ngspice's own finding: its cycle has to end where it began.
Usage from the workspace root: .tools/venv/bin/python bench/E08/pad/check.py OUTDIR [name=factor ...]
A factor changes one value of the network for ngspice alone, for example plane_f=1.0042: then the gates have to fail."""
import json, os, subprocess, sys
from pathlib import Path
import numpy as np

out = Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
CLI, SPICE = "./target/release/gnostic-cli", os.environ.get("TOOLS", ".tools") + "/prefix/bin/ngspice"
subprocess.run([CLI, "curves", "whole-cycle", "--refine", "4", "--out", str(out / "program.csv")], check=True)
lines = (out / "program.csv").read_text().splitlines()
given = json.loads(next(l for l in lines if l.startswith("# given ")).removeprefix("# given "))
seen = np.array([[float(x) for x in l.split(",")] for l in lines if l[0].isdigit()])
p, at, q = given["path"], dict(zip(given["names"], given["levels"])), given["parameters"]
for a in sys.argv[2:]:
    k, v = a.split("="); p[k] *= float(v)
ones = q["dram.columns_n"] * q["dram.ones_ratio"]; groups = [(ones, 1.0), (q["dram.columns_n"] - ones, 0.0)]
n = q["dram.columns_n"]; half = q["dram.capacitance_F"] / 2
# The transistor law is that of the one-column netlist of R04, which ngspice and the program already agree on.
law = Path("bench/E07/r04/netlists/bit-one.cir").read_text()
deck = [law[:law.index("Vdd source")], f"""Vdd source 0 {q['supply.voltage_V']}
Rs source cable {q['supply.resistance_ohm']}
Ls cable in {q['supply.inductance_H']} IC={at['supply A']}
Cin in 0 {p['plane_f'] / 2} IC={at['pcb in V']}
Cpad pad 0 {p['plane_f'] / 2} IC={at['pad V']}
Rb in mid {p['ohms']}
Lb mid pad {p['henries']} IC={at['board A']}
Rk pad ball {p['package_ohms']}
Lk ball die {p['package_henries']} IC={at['package A']}
Re die inside 0.05
Ci inside 0 {half} IC={at['die inside V']}
Cd die 0 {half} IC={at['die V']}
Rp die 0 {q['dram.periphery_ohm']}
Vpre pre 0 0.5
Veq eq 0 PWL(0 2.5 100p 0 33.5n 0 33.7n 2.5)
Vwl wl 0 PWL(0 0 300p 0 800p 2.5 32n 2.5 32.5n 0)
Vsen sen 0 PWL(0 0 6n 0 6.2n 1 33n 1 33.2n 0)
Vsep sep 0 PWL(0 1 6n 1 6.2n 0 33n 0 33.2n 1)
Csan san 0 {n * 5e-15} IC=0.5
Csap sap 0 {n * 5e-15} IC=0.5
Bes san pre I={n}*nch(V(eq),V(san),V(pre),0,vth,be)
Bep sap pre I={n}*nch(V(eq),V(sap),V(pre),0,vth,be)
Bsn san 0 I={n}*nch(V(sen),V(san),0,0,vth,bs)
Bsp sap die I={n}*pch(V(sep),V(sap),V(die),V(die),vth,bs)"""]
for name, node in (("bulk", "in"), ("near", "pad")):
    r = p[name]
    deck.append(f"R{name} {node} {name}1 {r['ohms']}\nL{name} {name}1 {name}2 {r['henries']} IC={at[name + ' A']}\nC{name} {name}2 0 {r['farads']} IC={at[name + ' V']}")
for k, (m, v) in enumerate(groups):
    deck.append(f"""Cbl{k} bl{k} 0 {m * 250e-15} IC=0.5
Cbb{k} bb{k} 0 {m * 250e-15} IC=0.5
Cc{k} c{k} 0 {m * 25e-15} IC={v}
Ba{k} bl{k} c{k} I={m}*nch(V(wl),V(bl{k}),V(c{k}),0,vthc,ba)
Bx{k} bl{k} pre I={m}*nch(V(eq),V(bl{k}),V(pre),0,vth,be)
By{k} bb{k} pre I={m}*nch(V(eq),V(bb{k}),V(pre),0,vth,be)
Bz{k} bl{k} bb{k} I={m}*nch(V(eq),V(bl{k}),V(bb{k}),0,vth,be)
Bm{k} bl{k} san I={m}*nch(V(bb{k}),V(bl{k}),V(san),0,vth,bn)
Bn{k} bb{k} san I={m}*nch(V(bl{k}),V(bb{k}),V(san),0,vth,bn)
Bp{k} bl{k} sap I={m}*pch(V(bb{k}),V(bl{k}),V(sap),V(die),vth,bp)
Bq{k} bb{k} sap I={m}*pch(V(bl{k}),V(bb{k}),V(sap),V(die),vth,bp)""")
deck.append(f""".options reltol=1e-6 abstol=1e-9 vntol=1e-8 method=trap
.tran 2p 46n 0 2p uic
.control
set wr_singlescale
set wr_vecnames
option numdgt=12
run
wrdata {out}/ngspice.txt v(pad) v(die) v(c0) v(in) v(bulk2) v(near2) v(inside) i(ls) i(lb) i(lk) i(lbulk) i(lnear)
quit
.endc
.end
""")
(out / "cycle.cir").write_text("\n".join(deck))
subprocess.run([SPICE, "-b", str(out / "cycle.cir")], check=True, capture_output=True)
got = np.loadtxt(out / "ngspice.txt", skiprows=1)
t, tp = got[:, 0], seen[:, 0] * 1e-15
want = [at[k] for k in ("pad V", "die V", "pcb in V", "bulk V", "near V", "die inside V", "supply A", "board A", "package A", "bulk A", "near A")]
off = np.abs(got[-1, [1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12]] - want)
low, mine = got[:, 1].min(), seen[:, 1].min()
print(f"lowest at the pads: ngspice {low:.6f} V after {t[got[:, 1].argmin()] * 1e9:.3f} ns, program {mine:.6f} V after {tp[seen[:, 1].argmin()] * 1e9:.3f} ns")
L = 1 / (1 / p["package_henries"] + 1 / p["near"]["henries"] + 1 / p["henries"])
print(f"half the planes against the inductances around the pads: {1e-9 / (2 * np.pi * np.sqrt(p['plane_f'] / 2 * L)):.4f} GHz, {46e-9 / (2 * np.pi * np.sqrt(p['plane_f'] / 2 * L)):.2f} swings in one cycle")
passed = 0
gates = [("lowest pad voltage off by, uV", abs(low - mine) * 1e6, 2.0),
         *((f"{n} voltage, largest difference over the cycle, uV", np.abs(np.interp(tp, t, got[:, k]) - seen[:, k]).max() * 1e6, 100.0) for k, n in ((1, "pad"), (2, "die"), (3, "cell"))),
         ("ngspice ends where it began: volts off by, uV", off[:6].max() * 1e6, 5.0), ("and amperes off by, mA", off[6:].max() * 1e3, 0.05)]
for name, v, limit in gates:
    passed += int(v <= limit)
    print(f"{'pass' if v <= limit else 'FAIL'}  {name:<66} {v:.4f}, limit {limit}")
print(f"{passed} of {len(gates)} gates passed")
sys.exit(int(passed != len(gates)))
