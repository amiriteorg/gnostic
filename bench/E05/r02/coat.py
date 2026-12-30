"""R02: how much light does a coated body give back in an evenly bright room? A white body under a clear coat absorbs
nothing, so the answer there is exactly 1. Compares our formula with Mitsuba's `roughplastic` and with a real slab in
Mitsuba (a rough dielectric over a diffuse body). From the workspace root:

    .tools/venv/bin/python bench/E05/r02/coat.py > bench/E05/r02/coat.csv
"""
import mitsuba as mi
import numpy as np

mi.set_variant("scalar_rgb")
T = mi.ScalarTransform4f


def run(rough, colour, deg, kind, spp):
    grey = {"type": "rgb", "value": [colour] * 3}
    wide = T().scale(1000.0)
    s = {"type": "scene", "sky": {"type": "constant", "radiance": 1.0},
         "integrator": {"type": "path", "max_depth": 200, "rr_depth": 1000}}
    if kind == "plastic":
        s["body"] = {"type": "rectangle", "to_world": wide, "bsdf": {
            "type": "roughplastic", "distribution": "ggx", "alpha": rough, "int_ior": 1.5, "ext_ior": 1.0,
            "nonlinear": True, "diffuse_reflectance": grey}}
    else:
        s["body"] = {"type": "rectangle", "to_world": wide, "bsdf": {"type": "diffuse", "reflectance": grey}}
        s["coat"] = {"type": "rectangle", "to_world": T().translate([0, 0, 0.05]).scale(1000.0), "bsdf": {
            "type": "roughdielectric", "distribution": "ggx", "alpha": rough, "int_ior": 1.5, "ext_ior": 1.0}}
    a = np.radians(deg)
    s["eye"] = {"type": "perspective", "fov": 1.0,
                "to_world": T().look_at([0, -50 * np.sin(a), 50 * np.cos(a)], [0, 0, 0], [0, 1, 0.01]),
                "film": {"type": "hdrfilm", "width": 32, "height": 32, "pixel_format": "rgb",
                         "component_format": "float32", "rfilter": {"type": "box"}},
                "sampler": {"type": "independent"}}
    return np.array(mi.render(mi.load_dict(s), spp=spp)).mean()


def fresnel(c, n):
    s2 = (1 - c * c) / n / n
    t = np.sqrt(np.maximum(1 - s2, 0))
    r = 0.5 * (((c - n * t) / (c + n * t)) ** 2 + ((n * c - t) / (n * c + t)) ** 2)
    return np.where(s2 >= 1, 1, r)


c = (np.arange(20000) + 0.5) / 20000
kept = (fresnel(c, 1 / 1.5) * 2 * c).mean()
into = ((1 - fresnel(c, 1.5)) * 2 * c).mean()
print("colour,roughness,degrees from the normal,gnostic,Mitsuba slab,Mitsuba roughplastic")
for colour in (1.0, 0.8, 0.2, 0.05):
    for rough in (0.05, 0.15, 0.38):
        for deg in (0, 60):
            co = np.cos(np.radians(deg))
            body = (1 - fresnel(np.array(co), 1.5)) * into * colour / (2.25 * (1 - colour * kept))
            # The highlight alone, which both programs build from the same formula.
            shine = run(rough, 0.0, deg, "plastic", 800)
            print(f"{colour},{rough},{deg},{body + shine:.4f},{run(rough, colour, deg, 'slab', 1200):.4f},"
                  f"{run(rough, colour, deg, 'plastic', 800):.4f}", flush=True)
