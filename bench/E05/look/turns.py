"""Whole pictures of several builds in turns, every program started anew for each session, without a window.

python3 turns.py OUT.json RUN "FOLDER_A FOLDER_B ..." "0 1 2" [SESSIONS] [SECONDS] [moving]
RUN is a solved run. A folder is the source tree of a build and holds its program as ./gnostic. Then the stops, at most 8 sessions and
600 seconds if nothing else is said. In a session each build draws in the order A B C C B A, twice for every stop. Such a round counts only
if other programs took less than 4 % of the graphics card. The figure of a session is the middle of its rounds, relative to the first build.
Printed are the mean over the sessions and its standard error. macOS only: the share of the card comes from the driver's counters.
"""
import json
import math
import os
import re
import statistics as st
import subprocess
import sys
import time

args = [a for a in sys.argv[1:] if a != "moving"]
moving = len(args) < len(sys.argv) - 1
out, run, builds = args[0], os.path.abspath(args[1]), [os.path.abspath(f) for f in args[2].split()]
stops = [int(k) for k in args[3].split()]
sessions = int(args[4]) if len(args) > 4 else 8
seconds = float(args[5]) if len(args) > 5 else 600
names = [os.path.basename(f) for f in builds]
FRAMES = 24 if moving else 6
start, mine = time.time(), set()


class Player:
    def __init__(self, folder):
        self.p = subprocess.Popen([folder + "/gnostic", "frames", run], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        mine.add(self.p.pid)

    def ask(self, line):
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()
        answer = self.p.stdout.readline()
        assert answer, line
        return answer.strip()


def card():
    """Nanoseconds of the card that every other program has used so far."""
    text = subprocess.run(["ioreg", "-r", "-l", "-w", "0", "-c", "AGXDeviceUserClient"], capture_output=True, text=True).stdout
    used = {}
    for part in text.split("+-o AGXDeviceUserClient"):
        who = re.search(r'"IOUserClientCreator" = "pid (\d+), ([^"]*)"', part)
        if who and int(who[1]) not in mine and who[2] != "WindowServer":
            used[who[1]] = used.get(who[1], 0) + sum(map(int, re.findall(r'"accumulatedGPUTime"=(\d+)', part)))
    return time.time(), used


def others(a, b):
    """Their share of the card between two readings, in per cent."""
    return sum(v - a[1].get(k, 0) for k, v in b[1].items()) / 1e7 / (b[0] - a[0])


def quiet():
    while time.time() - start < seconds:
        a = card()
        time.sleep(1)
        if others(a, card()) < 4:
            return True
        time.sleep(6)
    return False


found, disturbed, titles = {k: [] for k in stops}, 0, []
for session in range(sessions):
    if not quiet():
        break
    order = list(range(len(builds)))[:: 1 if session % 2 == 0 else -1]
    players = {i: Player(builds[i]) for i in order}
    try:
        titles = players[0].ask("stops").split("|")
        for k in stops:
            for p in players.values():
                p.ask(f"view {k} 1920 1080 {5 if moving else 0}")
                if not moving:
                    p.ask("rows 1080")
                for _ in range(5):
                    p.ask("frame")
            rounds = []
            for _ in range(6):
                if len(rounds) == 2 or time.time() - start > seconds:
                    break
                a, ms = card(), {i: [] for i in players}
                for i in order + order[::-1]:
                    # The first frame after another program had its turn is not counted.
                    ms[i] += [float(players[i].ask("frame")) for _ in range(FRAMES)][1:]
                if others(a, card()) < 4:
                    rounds.append([st.median(ms[i]) for i in range(len(builds))])
                else:
                    disturbed += 1
                    quiet()
            if rounds:
                found[k].append([st.median(r[i] for r in rounds) for i in range(len(builds))])
    finally:
        for p in players.values():
            p.p.kill()
            p.p.wait()

for k, rows in found.items():
    if len(rows) < 3:
        print(k, "too few sessions:", len(rows))
        continue
    line = []
    for i in range(1, len(builds)):
        ratio = [r[i] / r[0] for r in rows]
        line.append(f"{names[i]} {st.mean(ratio):.4f} +- {st.stdev(ratio) / math.sqrt(len(ratio)):.4f}")
    first = f"{titles[k]:24s} {'moving' if moving else 'at rest'} {names[0]} {st.median(r[0] for r in rows):6.2f} ms"
    print(first, "|", ", ".join(line), f"| {len(rows)} sessions, {disturbed} rounds disturbed", flush=True)
with open(out, "w") as f:
    json.dump({"builds": names, "stops": {titles[k]: r for k, r in found.items() if r}, "moving": moving, "disturbed": disturbed}, f)
