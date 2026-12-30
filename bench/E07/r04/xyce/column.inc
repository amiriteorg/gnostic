* R04: one column of the memory, written for Xyce from the list of design values and not from the ngspice netlists.
* The including file sets STORED, the voltage in the cell before the read.
.param KELVIN=300 KQ=8.617333262e-5
.param PHI={KQ*KELVIN} SLOPE=1.3
.param CCELL=25f CLINE=250f CRAIL=5f CDIE=2n RFEED=0.05
* Charge at one end of a channel, whose pinch-off voltage is P, when that end is at X.
.func half(P,X) {(ln(1+exp((P-X)/(2*PHI))))**2}
* n-channel transistor over ground, and p-channel transistor over its own well.
.subckt nfet drain gate source PARAMS: TH=0.25 BETA=1e-3
Bchannel drain source I={2*SLOPE*BETA*PHI*PHI*(half((V(gate)-TH)/SLOPE,V(source))-half((V(gate)-TH)/SLOPE,V(drain)))}
.ends
.subckt pfet drain gate source well PARAMS: TH=0.25 BETA=5e-4
Bchannel source drain I={2*SLOPE*BETA*PHI*PHI*(half((V(well,gate)-TH)/SLOPE,V(well,source))-half((V(well,gate)-TH)/SLOPE,V(well,drain)))}
.ends
* Two inverters that feed each other.
.subckt latch left right low high well
XNL left right low nfet BETA=1e-3
XNR right left low nfet BETA=1e-3
XPL left right high well pfet BETA=5e-4
XPR right left high well pfet BETA=5e-4
.ends
* Brings the lines and the rails of the amplifier to the same middle voltage.
.subckt rest a b low high middle on
XA a on middle nfet BETA=2e-4
XB b on middle nfet BETA=2e-4
XAB a on b nfet BETA=2e-4
XLOW low on middle nfet BETA=2e-4
XHIGH high on middle nfet BETA=2e-4
.ends
VDD plug 0 1.0
RFEED plug die {RFEED}
CDIE die 0 {CDIE}
VMID middle 0 0.5
VEQ eq 0 PWL(0 2.5 0.1n 0 33.5n 0 33.7n 2.5)
VWL wl 0 PWL(0 0 0.3n 0 0.8n 2.5 32n 2.5 32.5n 0)
VSEN sen 0 PWL(0 0 6n 0 6.2n 1 33n 1 33.2n 0)
BSEP sep 0 V={1-V(sen)}
XREST bl blb san sap middle eq rest
XCELL bl wl cell nfet TH=0.7 BETA=3e-5
CCELL cell 0 {CCELL}
CBL bl 0 {CLINE}
CBLB blb 0 {CLINE}
CSAN san 0 {CRAIL}
CSAP sap 0 {CRAIL}
XLATCH bl blb san sap die latch
XFOOT san sen 0 nfet BETA=2e-3
XHEAD sap sep die die pfet BETA=2e-3
* The energy taken from the supply, 1 V for each picojoule.
BWATTS 0 spent I={-I(VDD)*V(plug)}
CSPENT spent 0 1p
* Where everything stands at the start, given as voltages: the values on a capacitor count only after the first printed line.
.ic V(plug)=1 V(die)=1 V(middle)=0.5 V(eq)=2.5 V(wl)=0 V(sen)=0 V(sep)=1 V(spent)=0
.ic V(bl)=0.5 V(blb)=0.5 V(san)=0.5 V(sap)=0.5 V(cell)={STORED}
.options timeint method=trap reltol=1e-6 abstol=1e-9
.tran 1p 46n 0 5p UIC
.options output initial_interval=5p
