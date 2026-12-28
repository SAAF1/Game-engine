"""One puff: a ball of smoke torn by its own whirls. python3 rec.py <seed> <out.npy> [M N steps]"""
import sys,time,ctypes,numpy as np,scipy.fft as sf
L=ctypes.CDLL('./grid.so');fp=np.ctypeslib.ndpointer(np.float32,flags='C');f=ctypes.c_float;I=ctypes.c_int
L.carry.argtypes=[fp,fp,I,fp,fp,fp,I,f];L.light.argtypes=[fp,I,fp,f,f]
seed=int(sys.argv[1]);out=sys.argv[2];M,N,T=(int(x) for x in(sys.argv[3:6] or(96,192,150)))
r=np.random.default_rng(seed)
k=np.meshgrid(sf.fftfreq(M,1/M),sf.fftfreq(M,1/M),sf.rfftfreq(M,1/M),indexing='ij');k=[a.astype(np.float32) for a in k];k2=sum(a*a for a in k);k2[0,0,0]=1
def clean(V):
    H=[sf.rfftn(a,workers=4) for a in V];d=sum(a*b for a,b in zip(k,H))/k2
    return [sf.irfftn(h-a*d,s=(M,)*3,workers=4).astype(np.float32,copy=False) for h,a in zip(H,k)]
def noise(n,lo,hi,p):
    q=np.sqrt(sum(a*a for a in np.meshgrid(sf.fftfreq(n,1/n),sf.fftfreq(n,1/n),sf.rfftfreq(n,1/n),indexing='ij')));q[0,0,0]=1
    a=sf.irfftn(sf.rfftn(r.standard_normal((n,)*3).astype(np.float32),workers=4)*(q**-p*(q>lo)*(q<hi)),s=(n,)*3,workers=4);return (a/a.std()).astype(np.float32)
def grid(n): g=(np.arange(n,dtype=np.float32)+.5)/n-.5; return np.meshgrid(g,g,g,indexing='ij')
x,y,z=grid(M);R=np.sqrt(x*x+y*y+z*z);ball=np.exp(-(R/.19)**4)
V=clean([noise(M,2,24,1.75)*ball for _ in range(3)])
# billows: the smoke is also pushed out of its middle, as a puff that still grows
X,Y,Z=grid(N);RR=np.sqrt(X*X+Y*Y+Z*Z)
rho=np.clip((.15*(1+.2*noise(N,1.5,14,2.0)))-RR,0,.02).astype(np.float32)/.02
s=np.sqrt(sum((a*a).sum() for a in V)/ball.sum());V=[(a*(.5/s)).astype(np.float32) for a in V]
dt=1/60;keep=np.unique(np.round(np.geomspace(26,T,16)).astype(int));pics=[];keepers=[];t0=time.time();b=np.empty_like(rho)
assert len(keep)==16
for n in range(1,T+1):
    # warm smoke turns over: it lifts where there is much of it, the box as a whole stays where it is
    c=N//M;d=rho.reshape(M,c,M,c,M,c).mean((1,3,5));V[1]=(V[1]+dt*.55*(d-d.mean())*np.exp(-n*dt/.6)).astype(np.float32)
    W=[np.empty_like(V[0]) for _ in V]
    for a,o in zip(V,W): L.carry(a,o,M,*V,M,dt)
    V=clean(W);L.carry(rho,b,N,*V,M,dt);rho,b=b,rho
    if n in keep:
        o=np.empty((8,N,N),np.float32);keepers.append(rho.astype(np.float16));thin=(rho*30).astype(np.float32);
        print(n,round(time.time()-t0),'edge',round(float(max(rho[0].max(),rho[:,0].max(),rho[:,:,0].max(),rho[:,-1].max())),2),flush=True)
np.save(out,np.array(keepers))
