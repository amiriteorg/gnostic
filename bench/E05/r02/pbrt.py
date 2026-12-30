"""R02: renders scenes of fixtures/r02/scenes.json with pbrt-v4 on the CPU and stores linear radiance.

python pbrt.py <pbrt> <name> <samples> <file.bsdf> <outdir> [threads]   two independent halves, and a ladder of samples

pbrt traces wavelengths. Every spectrum here has three bands of 100 nm with one value each, so that one picture holds the
three channels of the other programs, and nothing is ever turned from colours into spectra or back. Needs NumPy and OpenEXR.
"""
import json, re, struct, subprocess, sys, time
from pathlib import Path
import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
# pbrt gets millimetres.
MM = 1000.0
# Nanometres, and the parts that its film keeps apart. A part that no light has reached is written as black, so a short run
# has only one part for each band.
LOW, HIGH, LONG, SHORT = 400, 700, 30, 3
# Pieces along each side of a lamp that is darker towards its edges.
PIECES = 32


def bands(rgb):
    r, g, b = rgb
    return f"[ 360 {b!r} 499.99 {b!r} 500.01 {g!r} 599.99 {g!r} 600.01 {r!r} 830 {r!r} ]"


def points(p):
    return "[ " + " ".join(f"{MM * x:.9g}" for q in p for x in q) + " ]"


def tensors(path):
    """The fields of a file of the RGL database."""
    b = Path(path).read_bytes()
    assert b[:12] == b"tensor_file\0"
    n, at, out = struct.unpack_from("<I", b, 14)[0], 18, {}
    kinds = {1: "u1", 2: "i1", 3: "<u2", 4: "<i2", 5: "<u4", 6: "<i4", 7: "<u8", 8: "<i8", 9: "<f2", 10: "<f4", 11: "<f8"}
    for _ in range(n):
        size = struct.unpack_from("<H", b, at)[0]
        name = b[at + 2:at + 2 + size].decode()
        at += 2 + size
        dims, kind, place = struct.unpack_from("<HBQ", b, at)
        shape = struct.unpack_from(f"<{dims}Q", b, at + 11)
        at += 11 + 8 * dims
        out[name] = np.frombuffer(b, kinds[kind], int(np.prod(shape)), place).reshape(shape)
    return out


def banded(source, out):
    """The same measurement in the shape that pbrt reads: its three colours as three bands of wavelengths."""
    t = tensors(source)
    rgb = t.pop("rgb")
    t["spectra"] = rgb[:, :, [2, 2, 1, 1, 0, 0]]
    t["wavelengths"] = np.array([360, 499.99, 500.01, 599.99, 600.01, 830], "<f4")
    kinds = {"|u1": 1, "<u4": 5, "<f4": 10}
    head = b"tensor_file\0" + bytes([1, 0]) + struct.pack("<I", len(t))
    size = len(head) + sum(2 + len(k.encode()) + 11 + 8 * v.ndim for k, v in t.items())
    body = b""
    for k, v in t.items():
        body += b"\0" * (-(size + len(body)) % 8)
        head += struct.pack("<H", len(k.encode())) + k.encode()
        head += struct.pack("<HBQ", v.ndim, kinds[v.dtype.str], size + len(body)) + struct.pack(f"<{v.ndim}Q", *v.shape)
        body += v.tobytes()
    Path(out).write_bytes(head + body)


def head(study, samples, seed, file, parts):
    c, (w, h) = study["camera"], study["size"]
    # Its angle spans the shorter side.
    fov = float(np.degrees(2 * np.arctan(np.tan(c["wide"] / 2) * min(1.0, h / w))))
    v = lambda p, s=1.0: " ".join(repr(float(s * x)) for x in p)
    lens = c.get("lens")
    glass = f' "float lensradius" {MM * lens["radius"]!r} "float focaldistance" {MM * lens["focus"]!r}' if lens else ""
    # Its camera is left-handed, hence the turned axis. 17 segments are 16 bounces.
    return f"""Scale -1 1 1
LookAt {v(c["eye"], MM)}  {v(c["at"], MM)}  {v(c["sky"])}
Camera "perspective" "float fov" {fov!r}{glass}
Film "spectral" "integer xresolution" {w} "integer yresolution" {h} "string filename" "{file}" "bool savefp16" false
  "integer nbuckets" {parts} "float lambdamin" {LOW} "float lambdamax" {HIGH}
PixelFilter "box" "float xradius" 0.5 "float yradius" 0.5
Sampler "independent" "integer pixelsamples" {samples} "integer seed" {seed}
Integrator "path" "integer maxdepth" 16
WorldBegin
"""


def lit(rgb, unit):
    """A light of this radiance. pbrt gives every light the brightness 1 first; `unit` undoes that."""
    return f'"spectrum L" {bands(rgb)} "float scale" {unit(rgb)!r}'


def world(study, matters, bsdf, unit):
    out = f'LightSource "infinite" {lit(study["sky"], unit)}\n'
    used = {x["matter"] for x in study["solids"]}
    for name in sorted(used):
        m = matters[name]
        if "diffuse" in m:
            look = f'"diffuse" "spectrum reflectance" {bands(m["diffuse"])}'
        elif "conductor" in m:
            v = m["conductor"]
            look = f'"conductor" "spectrum eta" {bands(v["eta"])} "spectrum k" {bands(v["k"])} ' \
                   f'"float roughness" {v["rough"]!r} "bool remaproughness" false'
        elif "glass" in m:
            look = f'"dielectric" "float eta" {m["glass"]!r}'
        elif "measured" in m:
            look = f'"measured" "string filename" "{bsdf}"'
        else:
            sys.exit(f"{name}: this program has no such matter")
        out += f'MakeNamedMaterial "{name}" "string type" {look}\n'
    for x in study["solids"]:
        c, h = np.array(x["centre"], float), np.array(x["half"], float)
        out += f'NamedMaterial "{x["matter"]}"\n'
        if x["kind"] == "ball":
            out += f'AttributeBegin\nTranslate {" ".join(repr(float(MM * k)) for k in c)}\n' \
                   f'Shape "sphere" "float radius" {float(MM * h[0])!r}\nAttributeEnd\n'
            continue
        corner = [c + h * [2 * (k & 1) - 1, 2 * (k >> 1 & 1) - 1, 2 * (k >> 2) - 1] for k in range(8)]
        # Seen from outside every face runs against the clock.
        faces = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
        index = " ".join(f"{a} {b} {d} {a} {d} {e}" for a, b, d, e in faces)
        out += f'Shape "trianglemesh" "integer indices" [ {index} ] "point3 P" {points(corner)}\n'
    out += 'MakeNamedMaterial "black" "string type" "diffuse" "spectrum reflectance" [ 360 0 830 0 ]\n'
    for l in study["lamps"]:
        at, u, v = (np.array(l[k], float) for k in ("at", "u", "v"))
        fall, n = l.get("fall", 0.0), PIECES if l.get("fall") else 1
        for a in range(n):
            for b in range(n):
                x, y = (2 * a + 1) / n - 1, (2 * b + 1) / n - 1
                p, s, t = at + x * u + y * v, u / n, v / n
                share = (1 - fall * x * x) * (1 - fall * y * y)
                out += f'AttributeBegin\nNamedMaterial "black"\nAreaLightSource "diffuse" ' \
                       f'{lit([share * k for k in l["radiance"]], unit)}\nShape "bilinearmesh" "point3 P" ' \
                       f'{points([p - s - t, p + s - t, p - s + t, p + s + t])}\nAttributeEnd\n'
    return out


def read(path):
    """Radiance in three channels from the three bands. Of many parts those at a border between two bands are left out."""
    import OpenEXR
    with OpenEXR.File(str(path), separate_channels=True) as f:
        found = {}
        for name, c in f.channels().items():
            if m := re.fullmatch(r"S0\.(\d+),(\d+)nm", name):
                found[float(f"{m[1]}.{m[2]}")] = np.asarray(c.pixels, float)
    assert len(found) in (LONG, SHORT)
    out = []
    for low in (600, 500, 400):
        inside = [v for nm, v in found.items() if low < nm < low + 100 and min(abs(nm - 500), abs(nm - 600)) > 10]
        out.append(np.mean(inside, axis=0))
    return np.stack(out, axis=-1)


def main():
    pbrt, bsdf = (str(Path(sys.argv[k]).resolve()) for k in (1, 4))
    name, samples, out = sys.argv[2], int(sys.argv[3]), Path(sys.argv[5])
    threads = sys.argv[6] if len(sys.argv) > 6 else "4"
    d = json.loads((ROOT / "fixtures/r02/scenes.json").read_text())
    study = next(s for s in d["studies"] if s["name"] == name)
    out.mkdir(parents=True, exist_ok=True)
    work = out / f"work-{name}"
    work.mkdir(exist_ok=True)
    seconds, known = {}, {}
    if any("measured" in d["matters"][x["matter"]] for x in study["solids"]):
        banded(bsdf, work / "banded.bsdf")
        bsdf = (work / "banded.bsdf").resolve()

    def draw(text, file):
        scene = work / (file + ".pbrt")
        scene.write_text(text)
        clock = time.time()
        r = subprocess.run([pbrt, "--quiet", "--nthreads", threads, scene.name], cwd=work, capture_output=True, text=True)
        assert r.returncode == 0 and not r.stderr.strip(), r.stdout + r.stderr
        return read(work / (file + ".exr")), time.time() - clock

    def unit(rgb):
        # What pbrt makes of a light with this spectrum, asked of an empty scene: the sky, seen directly.
        shape = tuple(k / max(rgb) for k in rgb)
        key = tuple(round(k, 9) for k in shape)
        if key not in known:
            small = {**study, "size": [16, 12], "camera": {k: v for k, v in study["camera"].items() if k != "lens"}}
            seen, _ = draw(head(small, 64, 3, "unit.exr", LONG) + f'LightSource "infinite" "spectrum L" {bands(shape)}\n', "unit")
            factor = (seen / np.array(shape)).reshape(-1, 3)
            assert np.ptp(factor) < 1e-4 * factor.mean(), factor
            known[key] = 1.0 / factor.mean()
        return float(known[key] * max(rgb))

    text = world(study, d["matters"], bsdf, unit)
    # Its film adds up in double precision, so one long run is as good as many short ones.
    def render(n, seed, parts):
        file = f"{n}-{seed}"
        picture, took = draw(head(study, n, seed, file + ".exr", parts) + text, file)
        seconds[f"{n} samples, seed {seed}"] = round(took, 3)
        return picture.astype("<f4")

    for half, seed in (("a", 1), ("b", 2)):
        render(samples, seed, LONG).tofile(out / f"{name}-{half}.f32")
    for n in (4, 16, 64, 256):
        render(n, 50 + n, SHORT).tofile(out / f"{name}-{n}.f32")
    (out / f"{name}.json").write_text(json.dumps({
        "renderer": "pbrt-v4, path integrator, 17 segments", "samples_per_half": samples, "size": study["size"],
        "seconds": seconds}, indent=1) + "\n")


if __name__ == "__main__":
    main()
