"""Frames of two builds of the window's program in turns within one run, in bursts A B B A A B B A ..., without a window. Whatever else
the card does meets both alike, so the ratio holds under load; the milliseconds do not.

python3 bursts.py OUT.json RUN PROGRAM_A FOLDER_A PROGRAM_B FOLDER_B "0 1 2"
RUN is a solved run, the folders are the source trees of the two programs, then the stops. macOS only: the share of the card that
other programs used comes from the driver's counters; programs that ended within a row are not in it.
"""
import json
import os
import re
import statistics as st
import subprocess
import sys
import time

FRAMES, WAKE = 6, 4
out, run = sys.argv[1], os.path.abspath(sys.argv[2])
stops = [int(x) for x in sys.argv[7].split()]


class Player:
    def __init__(self, program, folder):
        self.p = subprocess.Popen([os.path.abspath(program), "frames", run], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)

    def ask(self, line):
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()
        answer = self.p.stdout.readline()
        assert answer, line
        return answer.strip()


players = [Player(*sys.argv[3:5]), Player(*sys.argv[5:7])]
own = {str(p.p.pid) for p in players}


def others():
    text = subprocess.run(["ioreg", "-r", "-l", "-w", "0", "-c", "AGXDeviceUserClient"], capture_output=True, text=True).stdout
    used = {}
    for part in re.split(r"\+-o AGXDeviceUserClient", text):
        who = re.search(r'"IOUserClientCreator" = "pid (\d+), ([^"]*)"', part)
        if who and "WindowServer" not in who[2] and who[1] not in own:
            used[who[1]] = used.get(who[1], 0) + sum(map(int, re.findall(r'"accumulatedGPUTime"=(\d+)', part)))
    return used


def one(stop, eighths):
    """A picture in motion at 5/8 of 1920 x 1080, or whole pictures at rest."""
    for p in players:
        p.ask(f"view {stop} 1920 1080 {eighths}")
        if not eighths:
            p.ask("rows 1080")
        for _ in range(WAKE):
            p.ask("frame")
    ms = [[], []]
    for n in range(2 * (48 if eighths else 16)):
        w = (0, 1, 1, 0)[n % 4]
        ms[w].append([float(players[w].ask("frame")) for _ in range(FRAMES)])
    return ms


try:
    names, rows = players[0].ask("stops").split("|"), []
    assert names == players[1].ask("stops").split("|")
    for k in stops:
        for eighths, what in ((5, "moving"), (0, "at rest")):
            before, begun = others(), time.time()
            bursts = one(k, eighths)
            took = time.time() - begun
            load = sum(v - before.get(p, 0) for p, v in others().items()) / 1e7 / took
            a, b = [[f for burst in side for f in burst] for side in bursts]
            rows.append(dict(stop=names[k], what=what, a_least=min(a), b_least=min(b), a_median=st.median(a), b_median=st.median(b), others_percent=round(load, 1), bursts=bursts))
            print(f"{names[k]:24s} {what:8s} least {min(a):6.2f} {min(b):6.2f} ratio {min(b) / min(a):.3f} | median {st.median(a):6.2f} {st.median(b):6.2f} ratio {st.median(b) / st.median(a):.3f} | others {load:3.0f} %", flush=True)
finally:
    for p in players:
        p.p.kill()
json.dump(rows, open(out, "w"))
