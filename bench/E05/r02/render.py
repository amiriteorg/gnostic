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


def noise(p, salt):
    """The bumps of crates/reference/src/relief.rs, written out again."""
    u = np.uint64
    low32 = u(0xFFFFFFFF)

    def mix(v):
        x = (v * u(747796405) + u(2891336453)) & low32
        x = (((x >> ((x >> u(28)) + u(4))) ^ x) * u(277803737)) & low32
        return (x >> u(22)) ^ x

    low = np.floor(p).astype(np.int64)
    f = p - low
    w = f**3 * (f * (f * 6 - 15) + 10)
    out = 0.0
    for c in range(8):
        bit = np.array([c & 1, c >> 1 & 1, c >> 2 & 1])
        i = ((low + bit) & 0xFFFFFFFF).astype(u)
        h = mix(i[..., 0] ^ mix(i[..., 1] ^ mix(i[..., 2] ^ mix(u(salt)))))
        k = 2 * (h >> u(8)).astype(float) / 16777216 - 1
        out = out + k * np.prod(np.where(bit == 1, w, 1 - w), axis=-1)
    return out


def silicon_under_oxide(share, cosines):
    """Linear sRGB of daylight thrown back by oxide on silicon. Written again, apart from bench/E05/look/die.py: with a
    matrix for the film, every nanometre, and Mitsuba's own tables of daylight and of the observer (CIE 1931)."""
    import re
    rows = [l.split() for l in (ROOT / "bench/E05/look/nk/Si_nk_Green-2008.yml").read_text().splitlines()
            if re.fullmatch(r"\s+[\d.eE+-]+(\s+[\d.eE+-]+){2}\s*", l)]
    t = np.array(rows, dtype=float)
    nm = np.arange(380.0, 781.0)
    base = np.interp(nm / 1e3, t[:, 0], t[:, 1]) - 1j * np.interp(nm / 1e3, t[:, 0], t[:, 2])
    w = (nm / 1e3) ** 2
    glass = np.sqrt(1 + 0.6961663 * w / (w - 0.0684043**2) + 0.4079426 * w / (w - 0.1162414**2)
                    + 0.8974794 * w / (w - 9.896161**2))
    high = json.loads((ROOT / "fixtures/board-read-01/die-stack.json").read_text())["front"] * share
    day = np.array([mi.cie_d65(float(x)) for x in nm]).reshape(-1)
    eye = np.array([[float(v) for v in mi.cie1931_xyz(float(x))] for x in nm])
    out = []
    for c in cosines:
        s2 = 1 - c * c
        c1, c2 = np.sqrt(1 - s2 / glass**2), np.sqrt(1 - s2 / base**2 + 0j)
        turn = 2 * np.pi * glass * high * c1 / nm
        both = 0
        for a, f, b in ((c, glass * c1, base * c2), (1 / c, glass / c1, base / c2)):
            # Fields at the top of the film from those at its foot.
            e, h = np.cos(turn) + 1j * np.sin(turn) * b / f, 1j * f * np.sin(turn) + b * np.cos(turn)
            both = both + 0.5 * np.abs((a * e - h) / (a * e + h)) ** 2
        xyz = [(both * day * eye[:, k]).sum() / (day * eye[:, 1]).sum() for k in range(3)]
        # Over a perfect mirror, whose colour is white.
        white = [(day * eye[:, k]).sum() / (day * eye[:, 1]).sum() for k in range(3)]
        out.append(np.array(mi.xyz_to_srgb(mi.Color3f(*xyz))) / np.array(mi.xyz_to_srgb(mi.Color3f(*white))))
    return np.array(out)


STEEP = 1.084


def picture(values):
    """A texture from values over u (second axis) and v (first axis), both from 0 to 1."""
    v = np.asarray(values, dtype=np.float32)
    t = {"type": "bitmap", "raw": True, "filter_type": "bilinear", "wrap_mode": "clamp"}
    make = lambda a: {**t, "bitmap": mi.Bitmap(np.ascontiguousarray(a if a.ndim == 3 else a[..., None]))}
    # Which way up the renderer reads it is asked, not assumed.
    si = mi.SurfaceInteraction3f()
    si.uv = [0.5, 0.0]
    probe = np.repeat(np.linspace(0, 1, 16, dtype=np.float32)[:, None], 16, axis=1)
    return make(v if mi.load_dict(make(probe)).eval_1(si) < 0.5 else v[::-1])


def scene(study, matters, bsdf):
    T = mi.ScalarTransform4f
    film = any("film" in matters[x["matter"]] for x in study["solids"])
    # A film of some micrometres is thinner than the renderer's safety distance in metres. Millimetres are safe.
    S = 1000.0 if film else 1.0
    far = lambda v: [S * x for x in v]
    s = {"type": "scene", "sky": {"type": "constant", "radiance": {"type": "rgb", "value": study["sky"]}},
         "integrator": {"type": "volpathmis", "max_depth": 100, "rr_depth": 1000} if film else
         {"type": "path", "max_depth": 17, "rr_depth": 1000}}

    def look(m, x=None):
        if "bumped" in m:
            # Heights over the upper face of the box, 60 and more texels for every bump.
            n = 1600
            c, h = x["centre"], x["half"]
            u, v = np.meshgrid((np.arange(n) + 0.5) / n * 2 - 1, (np.arange(n) + 0.5) / n * 2 - 1)
            p = np.stack([c[0] + h[0] * u, c[1] + h[1] * v, np.full_like(u, c[2] + h[2])], axis=-1)
            high = m["size"] * m["steep"] / STEEP * noise(p / m["size"], 51)
            return {"type": "bumpmap", "heights": picture(high * 1e3), "scale": 1e-3, "nested": look(matters[m["bumped"]])}
        if "sheet" in m:
            # A mirror with the film's colour for the angle at which the eye sees each place. Its upper face only.
            n, c, h = 1024, x["centre"], x["half"]
            u, v = np.meshgrid((np.arange(n) + 0.5) / n * 2 - 1, (np.arange(n) + 0.5) / n * 2 - 1)
            to = [c[0] + h[0] * u - study["camera"]["eye"][0], c[1] + h[1] * v - study["camera"]["eye"][1],
                  c[2] + h[2] - study["camera"]["eye"][2]]
            cosine = -to[2] / np.sqrt(to[0] ** 2 + to[1] ** 2 + to[2] ** 2)
            fine = np.linspace(cosine.min(), cosine.max(), 400)
            t = silicon_under_oxide(m["sheet"]["share"], fine)
            colour = np.stack([np.interp(cosine, fine, t[:, k]) for k in range(3)], axis=-1)
            return {"type": "roughconductor", "distribution": "ggx", "alpha": m["sheet"]["rough"], "material": "none",
                    "specular_reflectance": picture(colour)}
        (kind, v), = [(k, v) for k, v in m.items() if k != "rough"]
        return {
            "diffuse": lambda: {"type": "diffuse", "reflectance": {"type": "rgb", "value": v}},
            "conductor": lambda: {"type": "roughconductor", "distribution": "ggx", "alpha": v["rough"],
                                  "eta": {"type": "rgb", "value": v["eta"]}, "k": {"type": "rgb", "value": v["k"]}},
            "glass": lambda: {"type": "dielectric", "int_ior": v, "ext_ior": 1.0},
            "measured": lambda: {"type": "measured", "filename": bsdf},
            "coat": lambda: {"type": "roughplastic", "distribution": "ggx", "alpha": v["rough"], "int_ior": v["index"],
                             "ext_ior": 1.0, "nonlinear": True,
                             "diffuse_reflectance": {"type": "rgb", "value": v["colour"]}},
            "film": lambda: {"type": "roughdielectric", "distribution": "ggx", "alpha": v["rough"],
                             "int_ior": v["index"], "ext_ior": 1.0},
        }[kind]()

    for k, x in enumerate(study["solids"]):
        m, c, h = matters[x["matter"]], far(x["centre"]), far(x["half"])
        if x["kind"] != "box":
            shape = {"type": "sphere", "center": c, "radius": h[0]}
        elif "bumped" in m or "sheet" in m:
            # Only its upper face is ever seen.
            shape = {"type": "rectangle", "to_world": T().translate([c[0], c[1], c[2] + h[2]]).scale([h[0], h[1], 1.0])}
        else:
            shape = {"type": "cube", "to_world": T().translate(c).scale(h)}
        if "film" in m:
            # A colour may not exceed 1, so the largest is put into the scale.
            most = max(m["film"]["absorb"])
            shape["interior"] = {"type": "homogeneous", "albedo": 0.0, "scale": most / S,
                                 "sigma_t": {"type": "rgb", "value": [a / most for a in m["film"]["absorb"]]}}
        s[f"solid{k}"] = {**shape, "bsdf": look(m, x)}
    for k, l in enumerate(study["lamps"]):
        m = np.eye(4)
        n = np.cross(l["u"], l["v"])
        m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = far(l["u"]), far(l["v"]), n / np.linalg.norm(n), far(l["at"])
        light = {"type": "rgb", "value": l["radiance"]}
        if l.get("fall"):
            x = (np.arange(256) + 0.5) / 128 - 1
            d = 1 - l["fall"] * x * x
            light = picture(d[:, None, None] * d[None, :, None] * np.array(l["radiance"]))
        s[f"lamp{k}"] = {"type": "rectangle", "to_world": T(m),
                         "black": {"type": "diffuse", "reflectance": 0.0},
                         "light": {"type": "area", "radiance": light}}
    c = study["camera"]
    s["eye"] = {"type": "perspective", "fov": float(np.degrees(c["wide"])), "fov_axis": "x", "near_clip": 1e-4 * S,
                "far_clip": 10.0 * S, "to_world": T().look_at(far(c["eye"]), far(c["at"]), c["sky"]),
                "film": {"type": "hdrfilm", "width": study["size"][0], "height": study["size"][1],
                         "rfilter": {"type": "box"}, "pixel_format": "rgb", "component_format": "float32"},
                "sampler": {"type": "independent"}}
    if c.get("lens"):
        s["eye"] |= {"type": "thinlens", "aperture_radius": S * c["lens"]["radius"],
                     "focus_distance": S * c["lens"]["focus"]}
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
        "renderer": f"Mitsuba {mi.__version__}, {mi.variant()}, " + ("volpathmis integrator, 100 segments" if "film" in name
                                                                 else "path integrator, 17 segments"),
        "samples_per_half": samples, "size": study["size"], "seconds": seconds}, indent=1) + "\n")


main()
