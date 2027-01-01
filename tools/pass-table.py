"""Turns the output of tools/pass.sh into one table: every gate with its value, limit and evidence.
Usage: pass-table.py FOLDER. Exits 1 if anything failed."""
import json, re, sys
from pathlib import Path

out = Path(sys.argv[1])
TICKET = {"r01": "E04", "line": "E07", "dram": "E07", "board": "E03", "board-read-01": "E08", "optics": "E05", "look": "E05", "outline": "E05", "motion": "E05", "motion-1440x900": "E05", "trips": "E06", "journey": "E09"}
EXPECTED = [("E01", "audit"), ("E02", "format"), ("E02", "lint"), ("E02", "lint-slow-start"),
            ("E02", "lint-web"), ("E02", "tests"), ("E04", "r01"),
            ("E04", "precice"), ("E04", "r01-table"), ("E07", "line"), ("E07", "dram"), ("E07", "r04"), ("E03", "board"),
            ("E03", "copper"), ("E03", "section"), ("E03", "supply"), ("E03", "signals-board"),
            ("E03", "signals-board-slot"), ("E03", "bit"), ("E08", "board-read-01"), ("E08", "pad"), ("E08", "run"), ("E08", "branch"),
            ("E08", "compare"), ("E08", "field"), ("E05", "optics"), ("E05", "die"), ("E05", "look"), ("E05", "outline"), ("E05", "motion"),
            ("E05", "motion-1440x900"),
            ("E06", "registration"), ("E06", "trips"), ("E09", "journey")]
steps = {(t, n): (int(code), int(s), cmd) for t, n, code, s, cmd in
         (l.rstrip("\n").split("\t") for l in open(out / "steps.tsv"))}


def holds(g):
    """The verdict on a gate, worked out here again from its value and rule."""
    a, e, r = g["actual"], g["expected"], g["rule"]
    if not isinstance(a, (int, float)) or not isinstance(e, (int, float)):
        return False
    if isinstance(r, dict):
        return abs(a - e) <= r["Within"]
    return {"AtMost": a <= e, "AtLeast": a >= e}[r]


# Where the workspace lies on this machine is nobody's business.
here, home = str(Path.cwd()), str(Path.home())
for f in [*out.glob("log/*.txt"), *out.glob("gates/*.json")]:
    text = f.read_text()
    if here in text or home in text:
        f.write_text(text.replace(here, "<workspace>").replace(home, "<home>"))

rows, failed = [], []
for (t, n) in EXPECTED:
    if (t, n) not in steps:
        rows.append((t, n, "not run", "", "", ""))
        failed.append((t, n, "not run"))
        continue
    code, secs, cmd = steps[t, n]
    log = (out / "log" / f"{n}.txt").read_text()
    count = ""
    if m := re.search(r"(\d+) of (\d+) (?:gates|checks) passed", log):
        count = f"{m[1]} of {m[2]}"
    elif n == "tests":
        ok = sum(int(x) for x in re.findall(r"test result: \w+\. (\d+) passed", log))
        bad = sum(int(x) for x in re.findall(r"(\d+) failed;", log))
        skipped = sum(int(x) for x in re.findall(r"(\d+) ignored;", log))
        count = f"{ok} of {ok + bad}" + (f", {skipped} skipped" if skipped else "")
    elif n == "die":
        # What only compares names of colours decides nothing and is marked as reported.
        lines = [l for l in log.splitlines() if l.endswith((" True", " False"))]
        count = f"{sum(l.endswith(' True') for l in lines)} of {len(lines)}"
    elif n == "r01-table":
        lines = [l for l in log.splitlines() if l.startswith("| 1")]
        count = f"{sum('MISS' not in l for l in lines)} of {len(lines)}"
    state = "passed" if code == 0 else "FAILED"
    if code:
        failed.append((t, n, state))
    rows.append((t, n, state, count, f"{secs} s", cmd))

source, started = (out / "source.txt").read_text().strip(), (out / "started.txt").read_text().strip()
ended = (out / "ended.txt").read_text().strip()
machine = json.load(open(out / "gates" / "line.json"))["machine"]
md = [f"# Every gate on source `{source[:12]}`", "", f"Started {started}, ended {ended}. {machine}.",
      f"Full source digest: `{source}`. The digest covers every .rs, .toml, .json and .wgsl file of the programs.", "",
      "| Ticket | Check | Result | Gates | Time | Log |", "|---|---|---|---|---|---|"]
for t, n, state, count, secs, cmd in rows:
    md.append(f"| {t} | {n} | {state} | {count} | {secs} | " + (f"[log](log/{n}.txt) |" if cmd else "|"))
md += ["", "Not run, and why: KiCad itself, continuous integration on other systems, the Linux host and the RTX laptop named in",
       "13C. Mitsuba, pbrt-v4 and Xyce did not run again: the gates compare with their stored pictures and curves.", ""]
total = wrong = 0
for case, ticket in TICKET.items():
    f = out / "gates" / f"{case}.json"
    if not f.exists():
        continue
    r = json.load(open(f))
    md += [f"## {ticket}, {case}: {r['passed']} of {len(r['gates'])}", "", "| Gate | Found | Expected | Rule | |", "|---|---|---|---|---|"]
    for g in r["gates"]:
        total += 1
        rule = json.dumps(g["rule"]).replace('"', "").strip("{}")
        good = holds(g)
        wrong += not good
        num = lambda v: f"{v:.6g}" if isinstance(v, (int, float)) else str(v)
        # Not a number is written as null: nothing was measured.
        found = "not measured" if g["actual"] is None else f"{num(g['actual'])} {g['unit']}"
        md.append(f"| {g['name']} | {found} | {num(g['expected'])} | {rule} | {'ok' if good else 'FAILED'} |")
    md.append("")
md.append(f"Worked out again from value and rule by this script: {total - wrong} of {total} gates hold.\n")
(out / "TABLE.md").write_text("\n".join(md))
for r in rows:
    print(*r[:5], sep="\t")
print(f"{total - wrong} of {total} gates hold when worked out again")
if wrong and not failed:
    failed.append("the programs and this script disagree about a gate")
print("everything that ran passed" if not failed else f"look at: {failed}")
print(out / "TABLE.md")
sys.exit(bool(failed))
