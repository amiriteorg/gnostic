"""Salt dissolving: one slow-motion clip with water, and a time-lapse of the ions alone, from tools/md_salt.py.
usage: prep_salt.py RUN.npz[,MORE.npz:FROM_PS] SLOW.npz START_FRAME ION END_PS OUTDIR AXES LATE.npz   (LATE is a later slow clip, used for the free ions and the water touching them; AXES like x,z,-y turns the box so that the departing ion faces the reader)"""
import sys, os, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import pack
run, slow, start, ion, endps, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5]), sys.argv[6]
TURN = np.array([[(-1 if a[0] == '-' else 1)*(a[-1] == k) for k in 'xyz'] for a in sys.argv[7].split(',')], float); assert abs(np.linalg.det(TURN)-1) < 1e-9
N, RAD, UNIT = 216, 2.25, 1.5e-3
q = np.array([1 if (i//36+(i//6) % 6+i % 6) % 2 == 0 else -1 for i in range(N)], np.int8)
def partners(c, b):
    d = c[:, None]-c[None]; d -= b*np.round(d/b); r = np.sqrt((d**2).sum(-1)); return (r < .36) & (q[:, None] != q[None])
def deltas(A):
    first = np.round(A[0]/1e-3).astype(np.int16); cur, D = first*1e-3, np.zeros((len(A)-1, A.shape[1], 3), np.int8)
    for f in range(1, len(A)): s = np.clip(np.round((A[f]-cur)/UNIT), -127, 127); D[f-1] = s; cur = cur+s*UNIT
    return first, D, cur
# ---- slow motion: every second frame of 20 fs ----
d = np.load(slow); P = d['p'][start::2].astype(np.float64); b = float(d['b'].mean()); F = len(P); mid = P[F//2]
near = partners(mid[:N], b).sum(1) >= 3; c = mid[:N][near].mean(0)
I = P[:, :N]-c; I -= b*np.round(I[F//2]/b); W = (P[:, N:]-c).reshape(F, -1, 3, 3); W -= b*np.round(W[F//2, :, :1]/b)
W = W[:, np.linalg.norm(W[F//2, :, 0], axis=1) < RAD]; A = np.concatenate([I, W.reshape(F, -1, 3)], 1) @ TURN.T
first, D, cur = deltas(A)
print('clip', F, 'frames', W.shape[1], 'waters, worst error nm', np.abs(cur-A[-1]).max().round(4), 'ion', ion, 'Na' if q[ion] > 0 else 'Cl', A[0, ion].round(2), '->', A[-1, ion].round(2))
# ---- the free ions later on, with every water that touches one of them during the clip ----
d = np.load(sys.argv[8]); P = d['p'][:400:2].astype(np.float64); b = float(d['b'].mean()); G = len(P); mid = P[G//2]
bonds = [partners(P[f, :N], b).sum(1) for f in range(0, G, 5)]; free = np.where(np.max(bonds, 0) == 0)[0]; core = mid[:N][bonds[G//10] >= 3]; ref = core[0]; c = (ref+(core-ref-b*np.round((core-ref)/b))).mean(0)
J = P[:, :N]-c; J -= b*np.round(J[G//2]/b); V = (P[:, N:]-c).reshape(G, -1, 3, 3); own = {}
for f in range(0, G, 4):
    for i in free:
        r = V[f, :, 0]-J[f, i]; k = b*np.round(r/b); hit = np.where(np.linalg.norm(r-k, axis=1) < (.32 if q[i] > 0 else .385))[0]
        for w in hit: own.setdefault(int(w), k[w])
wat = np.stack([V[:, w]-k for w, k in own.items()], 1); C = np.concatenate([J, wat.reshape(G, -1, 3)], 1) @ TURN.T; first2, D2, cur2 = deltas(C); lonely = np.zeros(N, np.uint8); lonely[free] = 1
print('late clip', G, 'frames', len(free), 'ions free throughout,', wat.shape[1], 'waters, error nm', np.abs(cur2-C[-1]).max().round(4))
# ---- time-lapse: every 10 ps, centred on the largest piece of crystal ----
a, _, more = run.partition(','); d = np.load(a); R, B = d['p'][:, :N], d['b']
if more: m, at = more.split(':'); e = np.load(m); k = int(at)//10; R, B = np.concatenate([R[:k], e['p'][:, :N]]), np.concatenate([B[:k], e['b']])
n = min(len(R), endps//10); R = R[:n].astype(np.float64); B = B[:n]; off = np.zeros((n, 3)); solid = np.zeros(n, np.uint8); lone = np.zeros(n, np.uint8); prev = None
for f in range(n):
    m = partners(R[f], B[f]); k = m.sum(1); solid[f] = (k >= 3).sum(); lone[f] = (k == 0).sum(); lab = np.full(N, -1); best = []
    for i in range(N):
        if lab[i] < 0:
            st, g = [i], [i]; lab[i] = i; pos = {i: R[f, i]}
            while st:
                j = st.pop()
                for h in np.where(m[j] & (lab < 0))[0]: lab[h] = i; pos[h] = pos[j]+(R[f, h]-pos[j])-B[f]*np.round((R[f, h]-pos[j])/B[f]); st.append(h); g.append(h)
            if len(g) > len(best): best, com = g, np.mean([pos[h] for h in g], 0)
    if prev is None: prev = com
    if len(best) > 24: com = com-B[f]*np.round((com-prev)/B[f]); prev = prev*.8+com*.2
    off[f] = prev
g = np.exp(-.5*(np.arange(-4, 5)/1.3)**2); g /= g.sum(); S = R-off[:, None]; S = np.stack([np.apply_along_axis(lambda v: np.convolve(np.pad(v, 4, 'edge'), g, 'valid'), 0, S[:, :, k]) for k in range(3)], -1)
S -= B[:, None, None]*np.round(S/B[:, None, None]); S = S @ TURN.T; print('time-lapse', n, 'frames; in crystal', solid[::50].tolist(), 'lone', lone[::50].tolist())
pack.save(out+'/salt', dict(first=first, step=D, first2=first2, step2=D2, lonely=lonely, lapse=np.round(S/1e-3).astype(np.int16), solid=solid, lone=lone, q=q), dict(frames=F, atoms=A.shape[1], frames2=G, atoms2=C.shape[1], unit=UNIT, dt=.04, ion=ion, lapse=n, box=round(float(B.mean()), 3)))
