"""E. coli ATP synthase, three rotational states (PDB 6OQR state 1a, 6OQV state 2b, 6OQW state 3a; Sobti et al. 2020), placed on a common stator frame."""
import sys, os, numpy as np, gemmi, openmm.app as app
from scipy.spatial import cKDTree
sys.path.insert(0, os.path.dirname(__file__)); import pack
raw, out = sys.argv[1:3]
S = []
for pid in ('6OQR', '6OQV', '6OQW'):
    m = gemmi.read_structure(f'{raw}/{pid}.cif.gz')[0]; d = {}
    for c in m:
        for r in c:
            if r.name == 'HOH': continue
            for a in r:
                if a.element.name != 'H': d.setdefault(c.name, {})[(r.seqid.num, r.name, a.name)] = np.array(a.pos.tolist())
    S.append(d)
AA = set('ALA ARG ASN ASP CYS GLN GLU GLY HIS ILE LEU LYS MET PHE PRO SER THR TRP TYR VAL'.split())
def kabsch(P, Q):
    p, q = P.mean(0), Q.mean(0); U, _, Vt = np.linalg.svd((P-p).T@(Q-q)); D = np.diag([1, 1, np.sign(np.linalg.det(Vt.T@U.T))])
    R = Vt.T@D@U.T; return R, q-R@p
def ca(d, c): return {k[0]: v for k, v in d[c].items() if k[2] == 'CA'}
def common(a, b): k = sorted(set(a) & set(b)); return np.array([a[i] for i in k]), np.array([b[i] for i in k])
ring, stator_ref = list('IJLMNOPQRS'), 'a'
for s in (1, 2):
    R, t = kabsch(*common(ca(S[s], stator_ref), ca(S[0], stator_ref)))
    for c in S[s]: S[s][c] = {k: R@v+t for k, v in S[s][c].items()}
# rotor axis: symmetry axis of the c-ring in state 1
cen = np.array([np.mean(list(ca(S[0], c).values()), 0) for c in ring]); mid = cen.mean(0)
ax = np.linalg.svd(cen-mid)[2][2]; up = np.mean(list(ca(S[0], 'A').values()), 0)-mid; ax *= np.sign(ax@up)
y = ax/np.linalg.norm(ax); a0 = np.mean(list(ca(S[0], 'a').values()), 0)-mid; x = a0-(a0@y)*y; x /= np.linalg.norm(x); z = np.cross(x, y)
F = np.stack([x, y, z]); d61 = np.mean([S[0][c][(61, 'ASP', 'CA')] for c in ring], 0); org = mid+((d61-mid)@y)*y
for s in range(3):
    for c in S[s]: S[s][c] = {k: F@(v-org) for k, v in S[s][c].items()}
def rotY(t): c, s = np.cos(t), np.sin(t); return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
ang = [0.]
for s in (1, 2):
    P, Q = common({k: v for k, v in ca(S[0], 'G').items()}, ca(S[s], 'G')); p, q = P[:, [0, 2]], Q[:, [0, 2]]
    # rotation about y sends (x,z)->(xc+zs, -xs+zc)
    ang.append(np.arctan2((q[:, 0]*p[:, 1]-q[:, 1]*p[:, 0]).sum(), (p*q).sum()))
print('gamma rotation (deg, about +y toward F1):', np.degrees(ang).round(1))
step = 2*np.pi/10; rang = [0.]
for s in (1, 2):
    c1 = np.array([np.mean(list(ca(S[0], c).values()), 0) for c in ring]); c2 = np.array([np.mean(list(ca(S[s], c).values()), 0) for c in ring])
    f = lambda t: np.min(np.linalg.norm((c1@rotY(t).T)[:, None]-c2[None], axis=2), 1).mean()
    ts = np.linspace(0, step, 721); off = ts[np.argmin([f(t) for t in ts])]
    k = np.round((ang[s]-off)/step); rang.append(off+k*step)
print('c-ring rotation (deg), nearest symmetry copy:', np.degrees(rang).round(1))
def match(s, group, rot):
    a = {c: rotY(rot)@np.mean(list(ca(S[0], c).values()), 0) for c in group}; b = {c: np.mean(list(ca(S[s], c).values()), 0) for c in group}
    return {c: min(b, key=lambda e: np.linalg.norm(b[e]-a[c])) for c in group}
mp = [{c: c for c in S[0]} for _ in range(3)]
for s in (1, 2):
    for g, r in (('ABC', 0), ('DEF', 0), (ring, rang[s])): mp[s].update(match(s, g, r))
    print('state', s+1, {k: v for k, v in mp[s].items() if k in 'DEFABC'})
role = {**{c: 0 for c in 'ABC'}, **{c: 1 for c in 'DEF'}, 'G': 2, 'H': 3, 'W': 4, 'X': 5, 'Y': 5, 'a': 6, **{c: 7 for c in ring}}
rot = lambda c, s: ang[s] if c in 'GH' else rang[s] if c in ring else 0.
pos, meta = [[], [], []], []
EL = {'C': 0, 'N': 1, 'O': 2, 'S': 3, 'P': 4, 'M': 5}
for ci, c in enumerate(role):
    for k in S[0][c]:
        if k[1] not in AA: continue
        q = [S[s][mp[s][c]].get(k) for s in range(3)]
        if any(v is None for v in q): continue
        for s in range(3): pos[s].append(rotY(-rot(c, s))@q[s])
        key = 1 if (role[c] == 7 and k[0] == 61 and k[2] not in ('N', 'C', 'O')) else 2 if (role[c] == 6 and k[0] == 210 and k[2] not in ('N', 'C', 'O')) else 0
        meta.append([role[c], EL[k[2][0]], ci, key])
pos = np.array(pos)/10; meta = np.array(meta, np.uint8)
print('protein heavy atoms', len(meta), 'rms change after removing rotation (nm):', [float(np.sqrt(((pos[s]-pos[0])**2).sum(1).mean()).round(3)) for s in (1, 2)])
for r in range(8): print(r, (meta[:, 0] == r).sum(), pos[0][meta[:, 0] == r].min(0).round(1), pos[0][meta[:, 0] == r].max(0).round(1))
lig, lm = [], []
for s in range(3):
    for c in 'ABCDEF':
        cc = mp[s][c]
        for k, v in S[s][cc].items():
            if k[1] in ('ATP', 'ADP', 'MG', 'PO4'): lig.append(v/10); lm.append([s, 'ABCDEF'.index(c), EL[k[2][0]], ['ATP', 'ADP', 'MG', 'PO4'].index(k[1])])
    for c in 'DEF':
        L = {k[1:]: v for k, v in S[s][mp[s][c]].items() if k[1] in ('ADP', 'PO4', 'MG')}
        if ('PO4', 'P') in L: print('state', s+1, 'site', c, 'ADP Pbeta to Pi (A):', np.linalg.norm(L[('PO4', 'P')]-L[('ADP', 'PB')]).round(2))
lig, lm = np.array(lig), np.array(lm, np.uint8)
# membrane: OpenMM's equilibrated POPE bilayer, tiled, with lipids that would overlap protein removed
pdb = app.PDBFile(os.path.join(os.path.dirname(app.__file__), 'data', 'POPE.pdb')); B = np.array([list(v._value) for v in pdb.topology.getPeriodicBoxVectors()]).diagonal()
X = np.array([list(v) for v in pdb.positions._value]); L = {}
for a in pdb.topology.atoms():
    if a.residue.name.startswith('POP') and a.element.symbol != 'H': L.setdefault(a.residue.index, []).append((a.index, EL[a.element.symbol]))
print('bilayer patch', B, 'lipids', len(L), 'heavy atoms per lipid', len(next(iter(L.values()))))
pz = np.array([X[i][2] for v in L.values() for i, e in v if e == 4]); zc = pz.mean(); print('P-P thickness nm', 2*np.abs(pz-zc).mean().round(2))
prot = np.concatenate([(pos[s]@rotY(0).T) for s in range(3)]); rr = np.concatenate([pos[s][np.isin(meta[:, 0], (7,))]@rotY(t).T for s in range(3) for t in np.arange(0, 2*np.pi, step/4)])
tree = cKDTree(np.concatenate([prot[np.abs(prot[:, 1]) < 3.5], rr[np.abs(rr[:, 1]) < 3.5]])); RAD = 12.5; lp, le = [], []; n = 0; na = 8+2; hole = 0
for i in range(-6, 7):
    for j in range(-6, 7):
        for li, v in L.items():
            q = X[[a for a, _ in v]]; q = np.stack([q[:, 0]+i*B[0], q[:, 2]-zc, q[:, 1]+j*B[1]], 1); c = q.mean(0)
            if np.hypot(c[0]-1, c[2]) > RAD or tree.query(q)[0].min() < .24: continue
            if np.hypot(c[0], c[2]) < 2.2: hole += 1
            lp.append(q); le += [[e, n % 256] for _, e in v]; n += 1
lp = np.concatenate(lp); le = np.array(le, np.uint8); print('lipids', n, 'atoms', len(lp), 'inside ring', hole)
Q = 1000.  # 1 pm steps
i16 = lambda a: np.clip(np.round(a*Q), -32767, 32767).astype(np.int16)
pack.save(out+'/atpase', dict(p0=i16(pos[0]), p1=i16(pos[1]), p2=i16(pos[2]), m=meta, lig=i16(lig), lm=lm, lip=i16(lp), le=le), dict(gamma=ang, ring=rang, atoms=len(meta), lipids=n))
