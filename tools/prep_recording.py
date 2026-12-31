"""The voltage recordings of the neuron in data/neuron.*, cut down to what the fit and the tests need.
python tools/prep_recording.py 562381187_ephys.nwb test   # file 743065376 at api.brain-map.org, specimen 562381210 of the Allen Cell Types Database; needs h5py and numpy
14 mV are taken off every voltage: the institute states that its data are not corrected for this junction potential."""
import h5py, numpy as np, json, sys
f = h5py.File(sys.argv[1], 'r'); ts = f['acquisition/timeseries']; out = dict(source='Allen Cell Types Database, specimen 562381210. (c) Allen Institute for Brain Science, noncommercial use with citation', sweeps={})
for n in [42, 43, 44, 45, 47, 49, 60, 50, 51, 52, 53, 54, 55, 56, 57]:
    r = ts[f'Sweep_{n}']; fs = float(r['starting_time'].attrs['rate']); v = r['data'][()]*1e3-14; i = f[f'stimulus/presentation/Sweep_{n}/data'][()]*1e12
    on = np.flatnonzero(np.abs(i-np.median(i[-1000:])) > 3); on = on[on > .5*fs]; a, b = on[0], on[-1]; up = [j for j in np.flatnonzero((v[1:] > -14) & (v[:-1] <= -14)) if a <= j <= b+.02*fs]
    at = lambda ms: round(float(v[a+int(ms*fs/1e3)]), 1); s = dict(pA=round(float(np.median(i[a:b]))), spikes=[round((j-a)/fs*1e3, 1) for j in up])
    if not up: s['mV'] = [at(10*k+.5) for k in range(100)] # every 10 ms
    if n == 52: s['spike'] = [at((up[0]-a)/fs*1e3-2+.1*k) for k in range(121)] # the first spike, every 0.1 ms from 2 ms before it passes -14 mV
    out['sweeps'][n] = s
json.dump(out, open(sys.argv[2]+'/recording.json', 'w'), separators=(',', ':'))
