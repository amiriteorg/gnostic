"""The ways of the memory's signals: on the board from ball to edge connector, in the package from ball to bump.
Used by tools/make-board.py. Millimetres. On the board y points down, as in its file; in the package y points up.

On the board every signal stays on the top layer over an unbroken return plane. No bend is sharper than 45 degrees and all
twenty are equally long. Middle to middle, single signals lie 1.2 mm apart and the two lines of a pair 0.8 mm; at a detour
and between the fingers two signals come no closer than 0.8 mm. Only in the gaps between the balls it is less."""
import math

CHIP, PITCH = (60.8, 16.0), 0.8                # middle of the ball grid on the board, and its pitch
# From the top of the board to the bottom. Which signals there are follows LPDDR4X; the order of the balls is our own.
SIGNALS = [("A1", "CA0"), ("A2", "CA1"), ("A3", "CA2"), ("A4", "CA3"), ("A5", "CK_t"), ("A6", "CK_c"), ("B5", "CS"), ("B6", "CKE"),
           ("C5", "CA4"), ("C6", "CA5"), ("D6", "DQ0"), ("D5", "DQ1"), ("E6", "DQ2"), ("E5", "DQ3"), ("F6", "DQS_t"), ("F5", "DQS_c"),
           ("F4", "DQ4"), ("F3", "DQ5"), ("F2", "DQ6"), ("F1", "DQ7")]
# Of the upper half: where each signal runs, and the middle of its finger. The lower half is the mirror image.
LANES = [4.4, 5.6, 6.8, 8.0, 9.5, 10.3, 11.8, 13.0, 14.2, 15.4]
FINGERS = [round(5.2 + 2.4 * k + s, 6) for k in range(5) for s in (-0.4, 0.4)]
END = 116.4                                    # inner end of the fingers
LOST = 2 - math.sqrt(2)                        # way saved by cutting a square corner 1 mm from its point
LEAD = 0.4                                     # straight way before and after a detour


def ball(name):
    r, c = "ABCDEF".index(name[0]), int(name[1]) - 1
    return round(CHIP[0] + (c - 2.5) * PITCH, 6), round(CHIP[1] + (r - 2.5) * PITCH, 6)


def length(ps):
    return sum(math.dist(a, b) for a, b in zip(ps, ps[1:]))


def bend(ps):
    """The sharpest turn on the way, in degrees."""
    way = [math.atan2(b[1] - a[1], b[0] - a[0]) for a, b in zip(ps, ps[1:])]
    return max((abs(math.degrees(math.remainder(b - a, math.tau))) for a, b in zip(way, way[1:])), default=0.0)


def tidy(ps):
    """Without points that lie on a straight way or on each other."""
    out = ps[:1]
    for p, b in zip(ps[1:], ps[2:]):
        a = out[-1]
        if math.dist(a, p) > 1e-6 and abs((p[0] - a[0]) * (b[1] - p[1]) - (p[1] - a[1]) * (b[0] - p[0])) > 1e-9 * math.dist(a, p):
            out.append(p)
    return out + ps[1:][-1:]


def blunt(ps, cut):
    """Every square corner cut off at 45 degrees, `cut` from its point."""
    out = ps[:1]
    for a, p, b in zip(ps, ps[1:], ps[2:]):
        out += [tuple(p[i] + (q[i] - p[i]) * cut / math.dist(p, q) for i in (0, 1)) for q in (a, b)]
    return out + ps[-1:]


def beside(ps, d):
    """The same way at a distance d to its right, as seen on the drawing."""
    out = []
    for k, p in enumerate(ps):
        a, b = ps[max(k - 1, 0)], ps[min(k + 1, len(ps) - 1)]
        sides = [((v[1] - u[1]) / math.dist(u, v), (u[0] - v[0]) / math.dist(u, v)) for u, v in ((a, p), (p, b)) if u != v]
        m, n = sides[0], sides[-1]
        s = -d / (1 + m[0] * n[0] + m[1] * n[1])
        out.append((p[0] + s * (m[0] + n[0]), p[1] + s * (m[1] + n[1])))
    return out


def wave(x, lane, n, step, h):
    """A square wave of n fields around the lane, h to either side."""
    ps = [(x - LEAD, lane), (x, lane)]
    for k in range(n):
        y = lane + (-h if k % 2 else h)
        ps += [(x + k * step, y), (x + (k + 1) * step, y)]
    return ps + [(x + n * step, lane), (x + n * step + LEAD, lane)]


def fields(extra, h, cut):
    """How many fields of a wave make a way longer by at least this much."""
    n = 1
    while 2 * h * n - LOST * cut * 2 * (n + 1) < extra:
        n += 1
    return n


def fit(extra, build, most):
    """The detour whose height makes it longer than the straight way by exactly this much."""
    more = lambda h: length(build(h)) - (build(h)[-1][0] - build(h)[0][0])
    assert more(most) >= extra - 1e-9, "the detour is too short"
    low, high = 0.0, most
    for _ in range(60):
        h = 0.5 * (low + high)
        low, high = (h, high) if more(h) < extra else (low, h)
    return build(high)


def insert(wide, lane, detour):
    """Puts a detour into the straight part of a way that runs along the lane."""
    on = lambda a, b: max(abs(a[1] - lane), abs(b[1] - lane)) < 1e-9 and a[0] <= detour[0][0] and detour[-1][0] <= b[0]
    k = next((k for k, (a, b) in enumerate(zip(wide, wide[1:])) if on(a, b)), None)
    assert k is not None, f"no room for a detour from {detour[0]} to {detour[-1]}"
    return wide[:k + 1] + detour + wide[k + 1:]


def straight():
    """The upper half without detours. For each ball a narrow part between the balls and a wide part from there to the finger."""
    out, t = {}, None
    # Row A: straight up, then off to the right at 45 degrees, 1.2 mm apart and 0.8 mm inside the pair.
    for name in ("A6", "A5", "A4", "A3", "A2", "A1"):
        x, y = ball(name)
        t = x + y - 0.7 if t is None else t - math.sqrt(2) * (0.8 if name == "A5" else 1.2)
        out[name] = ([(x, y)], [(x, y), (x, t - x)])
    # The others leave through the gaps between the balls, narrow until each has room to turn off.
    for name, turn in (("B5", 63.4), ("B6", 64.0), ("C5", 64.6), ("C6", 65.2)):
        x, y = ball(name)
        neck = [(x, y), (x + 0.4, y - 0.4)] if name[1] == "5" else [(x, y)]
        neck.append((turn, neck[-1][1]))
        out[name] = (neck, neck[-1:])
    for (name, _), lane, finger in zip(SIGNALS, LANES, FINGERS):
        x, y = out[name][1][-1]
        # The second line of a pair bends a little earlier, so that the two stay 0.8 mm apart in the bend too.
        turn = 113.2 - (0.8 * math.tan(math.pi / 8) if name == "A6" else 0)
        out[name][1].extend([(x + y - lane, lane), (turn, lane), (turn + abs(finger - lane), finger), (END, finger)])
    return out


def matched(flip):
    """The upper half with detours that make all ways as long as the longest. Neighbours take theirs in different stretches
    of the board, one in the left and the next in the right. `flip` exchanges the two."""
    out = straight()
    whole = lambda name: sum(map(length, out[name]))
    goal = max(map(whole, out))
    lane = {name: at for (name, _), at in zip(SIGNALS, LANES)}
    put = lambda name, detour: out.update({name: (out[name][0], insert(out[name][1], lane[name], detour))})
    # A pair first becomes equal, by bumps of the shorter line on its free side. Then both turn together, side by side.
    edges = [(66.6 + dx, up) for dx, up in ((-LEAD, 0), (0, 0), (0, 1), (1, 1), (1, 0), (2, 0), (2, 1), (3, 1), (3, 0), (3 + LEAD, 0))]
    put("A6", fit(whole("A5") - whole("A6"), lambda h: blunt([(x, lane["A6"] + up * h) for x, up in edges], min(0.2, h / 2)), 0.7))
    extra, middle = goal - whole("A5"), 0.5 * (lane["A5"] + lane["A6"])
    n = fields(extra, 0.7, 0.35)
    begin = 71.5 if flip else 112.2 - 1.8 * n
    both = tidy(fit(extra, lambda h: blunt(wave(begin, middle, n, 1.8, h), h / 2), 0.7))
    put("A5", beside(both, -0.4))
    put("A6", beside(both, 0.4))
    for name in lane:
        extra = goal - whole(name)
        if extra > 1e-6:
            n = fields(extra, 0.4, 0.2)
            begin = 69.0 if (name in ("A2", "A4", "B5", "C5")) != flip else 112.6 - n
            put(name, fit(extra, lambda h: blunt(wave(begin, lane[name], n, 1.0, h), min(0.2, h / 2)), 0.4))
    return {name: tuple(map(tidy, way)) for name, way in out.items()}


def board():
    """For each net the narrow and the wide part of its way, from the ball to the inner end of the finger."""
    upper, lower = matched(False), matched(True)
    over = {a: b for (a, _), (b, _) in zip(SIGNALS, reversed(SIGNALS))}
    turned = lambda way: tuple([(x, 2 * CHIP[1] - y) for x, y in part] for part in way)
    out = {net: upper[name] if name in upper else turned(lower[over[name]]) for name, net in SIGNALS}
    for net, (neck, wide) in out.items():
        assert abs(length(neck) + length(wide) - length(out["CA0"][1])) < 1e-6, f"{net} is not as long as the others"
        assert bend(neck + wide[1:]) < 45 + 1e-6, f"{net} bends by {bend(neck + wide[1:])} degrees"
    return out


# In the package, seen from the middle of the die: from each ball of the upper half to its bump. They end along the die's
# edges, outside the memory array, and keep 0.05 mm to each other and to the supply's traces.
INSIDE = {
    "A1": [(-1.2, 2.0), (-1.0, 1.8), (-1.0, 0.9)], "A2": [(-0.4, 2.0), (-0.6, 1.8), (-0.6, 0.9)],
    "A3": [(0.4, 2.0), (-0.2, 1.4), (-0.2, 0.9)], "A4": [(1.2, 2.0), (0.8, 1.6), (0.4, 1.6), (0.2, 1.4), (0.2, 0.9)],
    "A5": [(2.0, 2.0), (2.0, 1.7), (1.2, 0.9), (0.9, 0.9)], "A6": [(2.8, 2.0), (2.52, 2.0), (1.3, 0.78), (1.1, 0.78)],
    "B5": [(2.0, 1.2), (1.465, 0.665), (0.9, 0.665)], "B6": [(2.8, 1.2), (2.15, 0.55), (1.1, 0.55)],
    "C5": [(2.0, 0.4), (1.81, 0.21), (1.1, 0.21)], "C6": [(2.8, 0.4), (2.47, 0.07), (1.1, 0.07)]}
DIE = (-0.8, 0.0)                              # middle of the die, from the middle of the ball grid


def package():
    """For each ball the way of its trace to its bump, and its width."""
    out = {}
    for r in range(4):
        for c in range(4):
            x, y = (c - 1.5) * PITCH, (1.5 - r) * PITCH
            # Supply and return, each bump half as far from the middle as its ball. Most go along y first, which leaves the
            # die's edges to the signals; the last column goes along x first and leaves room there.
            corner = (x / 2, y) if c == 3 else (x, y / 2)
            out[f"{'BCDE'[r]}{c + 1}"] = (0.1, [(x, y), corner, (x / 2, y / 2)])
    for (a, _), (b, _) in zip(SIGNALS[:10], reversed(SIGNALS)):
        out[a], out[b] = (0.05, INSIDE[a]), (0.05, [(x, -y) for x, y in INSIDE[a]])
    return {k: (w, [[round(p[i] + DIE[i], 6) for i in (0, 1)] for p in ps]) for k, (w, ps) in sorted(out.items())}
