"""Runs a command and checks that it prints what is stored: the same words, and numbers within one part in a thousand.
Usage: same.py STORED -- COMMAND..."""
import re, subprocess, sys

stored, rest = sys.argv[1], sys.argv[sys.argv.index("--") + 1:]
out = subprocess.run(rest, capture_output=True, text=True)
print(out.stdout, out.stderr)
NUMBER = r"-?\d+\.?\d*(?:[eE][-+]?\d+)?"
want, got = open(stored).read(), out.stdout
words = lambda s: re.sub(NUMBER, "#", s).split()
a, b = ([float(x) for x in re.findall(NUMBER, s)] for s in (want, got))
off = max((abs(x - y) / max(abs(x), 1e-12) for x, y in zip(a, b)), default=0)
ok = out.returncode == 0 and words(want) == words(got) and len(a) == len(b) and off <= 1e-3
print(f"{'same as' if ok else 'DIFFERS from'} {stored}: {len(a)} numbers, largest difference {off:.1e} of the value")
sys.exit(not ok)
