# Can rooms be found from the wall map alone? Air far from walls = heart of a room; everything else joins the nearest heart by walking.
import numpy as np, time
from scipy import ndimage as nd
C=.2
def find(air,ratio=.7):
    """Flood from the most open spots down. Two floods that meet at a neck stay apart if the neck is under `ratio` of the smaller one's width."""
    t=time.time(); d=nd.distance_transform_edt(air); d=nd.uniform_filter(d,3)*air; f=d.ravel(); idx=np.flatnonzero(f>0); idx=idx[np.argsort(-f[idx],kind='stable')]
    ny,nz=air.shape[1]*air.shape[2],air.shape[2]; lab=[0]*air.size; par=[0]; peak=[0]; F=f.tolist()
    def top(i):
        while par[i]!=i: par[i]=par[par[i]]; i=par[i]
        return i
    N=air.size
    for i in idx.tolist():
        near=[]
        for j in (i-1,i+1,i-nz,i+nz,i-ny,i+ny):
            if 0<=j<N and lab[j]:
                r=top(lab[j])
                if r not in near: near.append(r)
        if not near: par.append(len(par)); peak.append(F[i]); lab[i]=len(par)-1; continue
        near.sort(key=lambda r:-peak[r]); k=near[0]; lab[i]=k
        for r in near[1:]:
            if F[i]>ratio*peak[r]: par[r]=k
    out=np.array([top(x) if x else 0 for x in lab]).reshape(air.shape); u,o=np.unique(out,return_inverse=True)
    return o.reshape(air.shape),len(u)-1,(time.time()-t)*1000
def house(doors,hole=None):
    a=np.zeros((70,60,23),bool); a[1:,1:,:]=True; g=np.ones_like(a)       # open field round a house of 10 x 8 x 2.6 m
    x0,y0=10,10; X,Y,Z=x0+50,y0+40,13
    def wall(s): g[s]=False
    g[:,:,0]=False
    for x in (x0,x0+25,X): wall((slice(x,x+1),slice(y0,Y+1),slice(0,Z+1)))
    for y in (y0,y0+20,Y): wall((slice(x0,X+1),slice(y,y+1),slice(0,Z+1)))
    wall((slice(x0,X+1),slice(y0,Y+1),slice(Z,Z+1)))
    if doors:
        g[x0+25,y0+8:y0+13,1:11]=True; g[x0+25,y0+28:y0+33,1:11]=True; g[x0+10:x0+15,y0+20,1:11]=True; g[x0,y0+5:y0+10,1:11]=True
    if hole: h=int(hole/2/C); g[X,y0+10-h:y0+10+h+1,6-h:6+h+1]=True
    return g,{'A':(20,18),'B':(20,42),'C':(48,18),'D':(48,42),'out':(3,3)}
for name,k in {'doors shut':(0,None),'doors of 1 m open':(1,None),'+ hole 0.6 m':(1,.6),'+ hole 1.8 m':(1,1.8)}.items():
    g,p=house(*k); lab,n,ms=find(g); print(f"{name:20s} rooms {n}  "+' '.join(f"{a}={lab[x,y,5]}" for a,(x,y) in p.items())+f"  {ms:.0f} ms, {g.size} boxes")
rng=np.random.default_rng(3); g=np.zeros((200,150,60),bool); z=np.indices(g.shape).transpose(1,2,3,0)
c=rng.uniform([30,30,20],[170,120,40],(7,3)); 
for q in c: g|=((z-q)**2).sum(-1)<rng.uniform(10,18)**2
for a,b in zip(c,c[1:]):
    for t in np.linspace(0,1,40): q=a+(b-a)*t; g|=((z-q)**2).sum(-1)<3.2**2
lab,n,ms=find(g); print('cave, 7 halls, tunnels 1.3 m wide: parts',n,'sizes',sorted(np.bincount(lab[lab>0]).tolist())[::-1][:12],f'{ms:.0f} ms')
g=rng.random((60,60,40))>.0; tr=rng.uniform(0,60,(40,2)); xy=np.indices((60,60)).transpose(1,2,0)
for q in tr: g[(((xy-q)**2).sum(-1)<2)]=False
lab,n,ms=find(g); print('forest: parts',n,'biggest share %.2f'%(np.bincount(lab[lab>0]).max()/g.sum()))
