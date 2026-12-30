"""R02: would the gates against pbrt-v4 notice a mistake? Makes one at a time in a copy of the scenes or of the stored
pictures, runs the gates there and tells which of them fail. Exits 1 if a mistake gets through. From the workspace root:

    .tools/venv/bin/python bench/E05/r02/mistakes.py | tee bench/E05/r02/pbrt/mistakes.txt
"""
import hashlib, json, shutil, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path.cwd()
CLI = ROOT / "target/release/gnostic-cli"
STORED = ROOT / "bench/E05/r02/pbrt"


def metal(name, rough):
    return lambda d, _: d["matters"][name]["conductor"].update(rough=rough)


def glass(d, _):
    d["matters"]["glass"]["glass"] = 1.52


def focus(d, _):
    next(s for s in d["studies"] if s["name"] == "lens")["camera"]["lens"]["focus"] = 0.045


def swap(d, _):
    for s in d["studies"]:
        for l in s["lamps"]:
            l["radiance"].reverse()


def few(_, folder):
    # Halves of 256 and 64 samples in place of the long ones, with checksums that are right.
    for half, n in (("a", 256), ("b", 64)):
        shutil.copy(folder / f"copper-normal-{n}.f32", folder / f"copper-normal-{half}.f32")
    sums(folder)


def altered(_, folder):
    p = folder / "copper-normal-a.f32"
    b = bytearray(p.read_bytes())
    b[30000] ^= 1
    p.write_bytes(b)


def sums(folder):
    files = [p for p in sorted(folder.iterdir()) if p.name != "SHA256SUMS"]
    (folder / "SHA256SUMS").write_text("".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in files))


CASES = [("Nothing changed", ["copper-normal", "flat-normal", "glass-normal", "lens"], lambda *_: None, False),
         ("Copper of roughness 0.18 and not 0.15", ["copper-normal", "copper-grazing"], metal("copper", 0.18), True),
         ("Polished copper of roughness 0.01 and not 0.001", ["flat-normal", "flat-grazing"], metal("flat-copper", 0.01), True),
         ("Glass of index 1.52 and not 1.5", ["glass-normal", "glass-grazing"], glass, True),
         ("Lens sharp at 45 mm and not at 47 mm", ["lens"], focus, True),
         ("Red and blue of the lamp swapped", ["measured-ball"], swap, True),
         ("Reference pictures with too few samples", ["copper-normal"], few, True),
         ("One bit of a stored picture altered", ["copper-normal"], altered, True)]
missed = 0
for title, names, change, wrong in CASES:
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for n in ("Cargo.lock", "Cargo.toml", "crates", "packs", "experiments", "apps"):
            (tmp / n).symlink_to(ROOT / n)
        shutil.copytree(ROOT / "fixtures", tmp / "fixtures")
        folder = tmp / "bench/E05/r02/pbrt"
        shutil.copytree(STORED, folder)
        scenes, index = tmp / "fixtures/r02/scenes.json", tmp / "fixtures/index.json"
        d = json.loads(scenes.read_text())
        d["studies"] = [{**s, "seen_by": ["pbrt"]} for s in d["studies"] if s["name"] in names]
        change(d, folder)
        scenes.write_text(json.dumps(d))
        i = json.loads(index.read_text())
        i["files"]["r02/scenes.json"]["sha256"] = hashlib.sha256(scenes.read_bytes()).hexdigest()
        index.write_text(json.dumps(i))
        r = subprocess.run([CLI, "verify", "optics", "--report", "gates"], cwd=tmp, capture_output=True, text=True)
        gates = json.loads((tmp / "gates/optics.json").read_text())["gates"] if (tmp / "gates/optics.json").exists() else []
        stopped = r.stderr.strip().replace(str(tmp.resolve()) + "/", "").replace(str(tmp) + "/", "")
    bad = []
    for g in gates:
        a, e, rule = g["actual"], g["expected"], g["rule"]
        if not (abs(a - e) <= rule["Within"] if isinstance(rule, dict) else a <= e):
            limit = f"{e:g} within {rule['Within']:g}" if isinstance(rule, dict) else f"at most {e:g}"
            bad.append(f"  {g['case']}: {g['name']}: {a:.4g}, {limit}")
    assert (r.returncode != 0) == bool(bad or not gates), r.stdout + r.stderr
    caught = r.returncode != 0
    missed += caught != wrong
    print(f"{title}: " + (f"{len(bad)} of {len(gates)} gates fail" if gates else f"stops, {stopped}")
          + ("" if caught == wrong else "  NOT AS IT SHOULD BE"))
    print("\n".join(bad) + "\n" if bad else "", end="", flush=True)
sys.exit(missed > 0)
