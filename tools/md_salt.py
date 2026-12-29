"""Molecular dynamics of a sodium chloride nanocrystal dissolving in liquid water.
SPC/E water, Joung-Cheatham ions, PME electrostatics, 2 fs steps.
usage: md_salt.py OUTDIR run NS   |   md_salt.py OUTDIR more CHECKPOINT_PS NS   |   md_salt.py OUTDIR slow CHECKPOINT_PS
'more' continues a run at 4 fs. Water is rigid here, so there is no bond vibration to resolve; the log reports the temperature as a check.
"""
import sys, time, numpy as np, openmm as mm, openmm.app as app
from openmm import unit as u
out, mode = sys.argv[1], sys.argv[2]
T, N, D0, BOX = 360*u.kelvin, 6, 0.282, 4.9
def build():
    top = app.Topology(); ch = top.addChain(); pos = []
    o = (BOX-(N-1)*D0)/2
    for i in range(N):
        for j in range(N):
            for k in range(N):
                na = (i+j+k) % 2 == 0
                r = top.addResidue('NA' if na else 'CL', ch)
                top.addAtom('NA' if na else 'CL', app.element.sodium if na else app.element.chlorine, r)
                pos.append(mm.Vec3(o+i*D0, o+j*D0, o+k*D0))
    ff = app.ForceField('amber14/spce.xml')
    m = app.Modeller(top, pos*u.nanometer)
    m.addSolvent(ff, model='spce', boxSize=mm.Vec3(BOX, BOX, BOX)*u.nanometer, neutralize=False)
    return m, ff.createSystem(m.topology, nonbondedMethod=app.PME, nonbondedCutoff=0.9*u.nanometer, constraints=app.HBonds, rigidWater=True)
m, system = build()
ions = N**3
if mode == 'run':
    hold = mm.CustomExternalForce('k*periodicdistance(x,y,z,x0,y0,z0)^2'); hold.addGlobalParameter('k', 20000.)
    for a in 'xyz': hold.addPerParticleParameter(a+'0')
    p0 = m.positions.value_in_unit(u.nanometer)
    for i in range(ions): hold.addParticle(i, list(p0[i]))
else:
    hold = mm.CustomExternalForce('k*x'); hold.addGlobalParameter('k', 0.)
system.addForce(hold); system.addForce(mm.MonteCarloBarostat(1*u.bar, T, 0 if mode == 'slow' else 50))
integ = mm.LangevinMiddleIntegrator(T, dict(run=1., more=1., slow=.05)[mode]/u.picosecond, dict(run=2, more=4, slow=1)[mode]*u.femtoseconds)
plat = mm.Platform.getPlatformByName('OpenCL')
sim = app.Simulation(m.topology, system, integ, plat, {'Precision': 'single'})
sim.context.setPositions(m.positions)
def frame():
    s = sim.context.getState(getPositions=True)
    return np.asarray(s.getPositions(asNumpy=True).value_in_unit(u.nanometer), np.float32), float(s.getPeriodicBoxVectors()[0][0].value_in_unit(u.nanometer))
if mode != 'slow':
    ps, base, name, per = int(float(sys.argv[-1])*1000), 0, 'run', 5000
    print('atoms', system.getNumParticles(), flush=True)
    if mode == 'run':
        sim.minimizeEnergy(maxIterations=500); sim.context.setVelocitiesToTemperature(T, 1)
        sim.step(15000); sim.context.setParameter('k', 0.0)
    else:
        base, name, per = int(sys.argv[3]), 'more', 2500; sim.loadState(f'{out}/s{base}.xml'); sim.context.setVelocitiesToTemperature(T, 2)
    P, B, t0 = [], [], time.time()
    for f in range(ps//10):
        x, b = frame(); P.append(x); B.append(b)
        if f % 10 == 0: sim.saveState(f'{out}/s{base+f*10}.xml')
        sim.step(per)
        if f % 20 == 19:
            np.savez(f'{out}/{name}.npz', p=np.array(P), b=np.array(B)); d = time.time()-t0
            c = P[-1][:ions]; dd = c[:, None]-c[None]; dd -= B[-1]*np.round(dd/B[-1]); r = np.sqrt((dd**2).sum(-1))
            q = np.array([1 if (i//36+(i//6) % 6+i % 6) % 2 == 0 else -1 for i in range(ions)])
            nb = ((r < 0.36) & (q[:, None] != q[None])).sum(1)
            print(f'{base+(f+1)*10} ps  {(f+1)*.01/d*86400:.0f} ns/day  ions still in crystal (>=3 partners): {(nb >= 3).sum()}  free: {(nb == 0).sum()}  T {sim.context.getState(getEnergy=True).getKineticEnergy().value_in_unit(u.kilojoule_per_mole)*2/(8.314463e-3*(6*(system.getNumParticles()-ions)/3+3*ions)):.0f} K', flush=True)
else:
    sim.loadState(f'{out}/s{sys.argv[3]}.xml'); P, B = [], []
    for f in range(1500):
        x, b = frame(); P.append(x); B.append(b); sim.step(20)
    np.savez(f'{out}/slow{sys.argv[3]}.npz', p=np.array(P), b=np.array(B)); print('done')
