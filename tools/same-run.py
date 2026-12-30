"""Compares two recorded runs number by number, for example of the same source on two machines. Follows the log, not the names of the
files: those are digests, so a last digit that differs gives another name.
Usage: python3 tools/same-run.py RUN OTHER [LIMIT]. Fails if a number is off by more than LIMIT (1e-6) of the largest of its kind, or if
anything but a number differs."""
import collections, json, re, sys

A, B = sys.argv[1:3]
LIMIT = float(sys.argv[3]) if len(sys.argv) > 3 else 1e-6
DIGEST = re.compile(r"[0-9a-f]{64}")
stored = lambda run, name: json.load(open(f"{run}/objects/{name[:2]}/{name[2:]}"))
log = lambda run: [json.loads(line.split(" ", 1)[1]) for line in open(f"{run}/log.jsonl")]
largest, apart, odd = collections.defaultdict(float), collections.defaultdict(float), []
numbers = equal = 0


def walk(a, b, path):
    """Both sides together. What stands at the same place in a list or a table is one kind."""
    global numbers, equal
    number = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool)
    if isinstance(a, str) and isinstance(b, str) and a[:1] in "[{" and a and b[:1] == a[:1]:
        walk(json.loads(a), json.loads(b), path)
    elif isinstance(a, dict) and isinstance(b, dict) and a.keys() == b.keys():
        for k in a:
            walk(a[k], b[k], f"{path}.{'#' if DIGEST.fullmatch(k) else k}")
    elif isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        for x, y in zip(a, b):
            walk(x, y, path + "[]")
    elif number(a) and number(b):
        numbers, equal = numbers + 1, equal + (a == b)
        largest[path], apart[path] = max(largest[path], abs(a), abs(b)), max(apart[path], abs(a - b))
    elif a != b and not (isinstance(a, str) and isinstance(b, str) and DIGEST.fullmatch(a) and DIGEST.fullmatch(b)):
        odd.append(path)


one, two = log(A), log(B)
if len(one) != len(two):
    odd.append("log")
for x, y in zip(one, two):
    walk(*({k: c[k] for k in ("first", "last", "start", "end")} for c in (x, y)), "piece")
    walk(stored(A, x["records"]), stored(B, y["records"]), "records")
    if x["states"].keys() != y["states"].keys():
        odd.append("states")
        continue
    for k in x["states"]:
        walk(stored(A, x["states"][k]), stored(B, y["states"][k]), "state." + k)
walk(*(json.load(open(f"{run}/summary.json")) for run in (A, B)), "summary")
share = sorted(((apart[p] / largest[p] if largest[p] else 0.0, p) for p in apart), reverse=True)
print(f"{numbers} numbers, {equal} of them equal to the last bit; {len(odd)} other differences {odd[:5]}")
print("largest differences, as a share of the largest value of their kind:")
for s, p in share[:8]:
    print(f"{s:.1e}  {p}")
good = not odd and share[0][0] <= LIMIT
print(f"{'the same' if good else 'NOT the same'} within {LIMIT:g}")
sys.exit(not good)
