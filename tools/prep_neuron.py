"""Human layer 5 pyramidal neuron, middle temporal gyrus: Allen Cell Types Database specimen 562381210 (reconstruction 696537237)."""
import sys, os, numpy as np
sys.path.insert(0, os.path.dirname(__file__)); import pack
a = np.array([[float(v) for v in l.split()[:7]] for l in open(sys.argv[1]) if l.strip() and l[0] != '#'])
ix = {int(r[0]): i for i, r in enumerate(a)}; par = np.array([ix.get(int(r[6]), -1) for r in a]); p = a[:, 2:5].copy(); r = a[:, 5]; ty = a[:, 1].astype(int)
kids = [[] for _ in a]
for i, q in enumerate(par):
    if q >= 0: kids[q].append(i)
roots = [i for i in range(len(a)) if par[i] < 0]; print('roots', len(roots), 'nodes', len(a))
# resample every unbranched section to <= STEP um, smoothing the slice-direction jitter of the tracing
STEP = {2: 7., 3: 4., 4: 4., 1: 4.}; N = [[*p[roots[0]], r[roots[0]], 1, -1]]; todo = [(c, 0) for c in kids[roots[0]]]
while todo:
    c, up = todo.pop(); path = [par[c], c]
    while len(kids[path[-1]]) == 1: path.append(kids[path[-1]][0])
    q = p[path].copy(); q0, q1 = q[0].copy(), q[-1].copy()
    for _ in range(6):
        if len(q) > 2: q[1:-1] = .25*q[:-2]+.5*q[1:-1]+.25*q[2:]
    q[0], q[-1] = q0, q1
    if up == 0: q[0] = N[0][:3]
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]; t = ty[c]; n = max(1, int(np.ceil(s[-1]/STEP[t]))); u = np.linspace(0, s[-1], n+1)[1:]
    rr = r[path].copy(); rr[0] = rr[1]
    for _ in range(12): rr[1:-1] = .25*rr[:-2]+.5*rr[1:-1]+.25*rr[2:]
    for v in u: N.append([*[np.interp(v, s, q[:, k]) for k in range(3)], np.interp(v, s, rr), t, up]); up = len(N)-1
    todo += [(k, up) for k in kids[path[-1]]]
N = np.array(N); X = N[:, :3]-N[0, :3]; ap = X[N[:, 4] == 4]; d = ap[np.argmax(np.linalg.norm(ap, axis=1))]; th = np.arctan2(d[0], -d[1])
c, s = np.cos(th), np.sin(th); X = np.stack([c*X[:, 0]+s*X[:, 1], -(-s*X[:, 0]+c*X[:, 1]), X[:, 2]], 1)
if X[np.argmax(np.linalg.norm(X*(N[:, 4:5] == 4), axis=1)), 1] < 0: X[:, :2] *= -1
par = N[:, 5].astype(int); L = np.linalg.norm(X-X[np.maximum(par, 0)], axis=1)
print('nodes', len(N), {t: (int((N[:, 4] == t).sum()), round(L[N[:, 4] == t].sum())) for t in (1, 2, 3, 4)}, X.min(0).round(), X.max(0).round(), 'r', {t: np.percentile(N[N[:, 4] == t][:, 3], [0, 50, 100]).round(2) for t in (2, 3, 4)})
pack.save(sys.argv[2]+'/neuron', dict(x=X.astype(np.float32), r=N[:, 3].astype(np.float32), par=par.astype(np.int16), t=N[:, 4].astype(np.uint8)), dict(nodes=len(N)))
