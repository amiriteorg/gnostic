"""R02: renders the scenes of fixtures/r02/scenes.json with Mitsuba 3 on the CPU and stores linear radiance.

python render.py table <file.bsdf> <out.f32>      measured reflectance over (half angle, difference angle, turn)
python render.py scene <name> <samples> <file.bsdf> <outdir>   two independent halves, and a ladder of sample counts
"""
import json, sys, time
from pathlib import Path
import numpy as np
import mitsuba as mi

mi.set_variant("scalar_rgb")
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SIZE = (96, 40, 25)


def table(bsdf, out):
    b = mi.load_dict({"type": "measured", "filename": bsdf})
    ctx, si = mi.BSDFContext(), mi.SurfaceInteraction3f()
    grid = np.zeros((*SIZE, 3), "<f4")
    for a in range(SIZE[0]):
        th = (a / (SIZE[0] - 1)) ** 2 * np.pi / 2
        h, t = np.array([np.sin(th), 0, np.cos(th)]), np.array([-np.cos(th), 0, np.sin(th)])
        for d in range(SIZE[1]):
            td = d / (SIZE[1] - 1) * np.pi / 2
            for p in range(SIZE[2]):
                ph = p / (SIZE[2] - 1) * np.pi
                side = np.cos(ph) * t + np.sin(ph) * np.array([0, 1, 0])
                v = []
                for s in (1, -1):
                    w = np.cos(td) * h + s * np.sin(td) * side
                    # Below the horizon nothing was measured: take the value at 87 degrees.
                    w[2] = max(w[2], 0.05)
                    v.append(w / np.linalg.norm(w))
                si.wi = mi.Vector3f(*v[1])
                grid[a, d, p] = np.array(b.eval(ctx, si, mi.Vector3f(*v[0]))) / v[0][2]
    grid.tofile(out)
    print(grid.shape, grid.min(), grid.max())


def scene(study, matters, bsdf):
    T = mi.ScalarTransform4f
    s = {"type": "scene", "sky": {"type": "constant", "radiance": {"type": "rgb", "value": study["sky"]}},
         "integrator": {"type": "path", "max_depth": 17, "rr_depth": 1000}}
    for name, m in matters.items():
        (kind, v), = [(k, v) for k, v in m.items() if k != "rough"]
        s[name] = {
            "diffuse": lambda: {"type": "diffuse", "reflectance": {"type": "rgb", "value": v}},
            "conductor": lambda: {"type": "roughconductor", "distribution": "ggx", "alpha": v["rough"],
                                  "eta": {"type": "rgb", "value": v["eta"]}, "k": {"type": "rgb", "value": v["k"]}},
            "glass": lambda: {"type": "dielectric", "int_ior": v, "ext_ior": 1.0},
            "measured": lambda: {"type": "measured", "filename": bsdf},
        }[kind]()
    for k, x in enumerate(study["solids"]):
        t = T().translate(x["centre"])
        s[f"solid{k}"] = {"type": "cube", "to_world": t.scale(x["half"])} if x["kind"] == "box" else \
            {"type": "sphere", "center": x["centre"], "radius": x["half"][0]}
        s[f"solid{k}"]["bsdf"] = {"type": "ref", "id": x["matter"]}
    for k, l in enumerate(study["lamps"]):
        m = np.eye(4)
        n = np.cross(l["u"], l["v"])
        m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = l["u"], l["v"], n / np.linalg.norm(n), l["at"]
        s[f"lamp{k}"] = {"type": "rectangle", "to_world": T(m),
                         "black": {"type": "diffuse", "reflectance": 0.0},
                         "light": {"type": "area", "radiance": {"type": "rgb", "value": l["radiance"]}}}
    c = study["camera"]
    s["eye"] = {"type": "perspective", "fov": float(np.degrees(c["wide"])), "fov_axis": "x", "near_clip": 1e-4,
                "far_clip": 10.0, "to_world": T().look_at(c["eye"], c["at"], c["sky"]),
                "film": {"type": "hdrfilm", "width": study["size"][0], "height": study["size"][1],
                         "rfilter": {"type": "box"}, "pixel_format": "rgb", "component_format": "float32"},
                "sampler": {"type": "independent"}}
    return mi.load_dict(s)


def main():
    if sys.argv[1] == "table":
        return table(*sys.argv[2:4])
    name, samples, bsdf, out = sys.argv[2], int(sys.argv[3]), sys.argv[4], Path(sys.argv[5])
    d = json.loads((ROOT / "fixtures/r02/scenes.json").read_text())
    study = next(s for s in d["studies"] if s["name"] == name)
    s = scene(study, d["matters"], bsdf)
    out.mkdir(parents=True, exist_ok=True)
    seconds = {}
    # The film adds up in single precision, so long renders are put together from shorter ones.
    def render(n, seed):
        clock, total, part = time.time(), 0.0, 256
        for k in range(max(1, n // part)):
            total = total + np.array(mi.render(s, spp=min(n, part), seed=seed * 1000 + k), dtype=np.float64)
        seconds[f"{n} samples, seed {seed}"] = round(time.time() - clock, 3)
        return (total / max(1, n // part)).astype("<f4")
    for half, seed in (("a", 1), ("b", 2)):
        render(samples, seed).tofile(out / f"{name}-{half}.f32")
    for n in (4, 16, 64, 256):
        render(n, 50 + n).tofile(out / f"{name}-{n}.f32")
    (out / f"{name}.json").write_text(json.dumps({
        "renderer": f"Mitsuba {mi.__version__}, {mi.variant()}, path integrator, 17 segments",
        "samples_per_half": samples, "size": study["size"], "seconds": seconds}, indent=1) + "\n")


main()
