"""Flat (2D) test of the seams: is air = wind + what each box disturbs the same as one big box?"""
import numpy as np, sys, time
from scipy.fft import dst,idst,dct,idct
from scipy.ndimage import map_coordinates as mc
DX=.2; DT=1/30; G=9.81
def wind(y): return 3*np.clip(y,0.01,None)**.14/10**.14*1.0
def dwind(y): return .14*wind(y)/np.clip(y,.3,None)
class Box:
    def __init__(s,x0,nx,ny): s.i0=int(round(x0/DX)); s.nx,s.ny=nx,ny; s.u=np.zeros((nx+1,ny)); s.v=np.zeros((nx,ny+1))
    def at(s,x,y,m='constant'):
        x=x/DX-s.i0; y=y/DX
        u=mc(s.u,[x,y-.5],order=1,mode='constant'); v=mc(s.v,[x-.5,y],order=1,mode='constant')
        # just above the ground the sideways speed is that of the lowest cell
        lo=y<.5
        if np.any(lo): u=np.where(lo,mc(s.u,[x,np.zeros_like(y)],order=1,mode='constant'),u)
        return u,v
    def shift(s,k):
        if k==0: return
        for n in('u','v'):
            a=getattr(s,n); b=np.zeros_like(a)
            if k>0: b[:-k]=a[k:]
            else: b[-k:]=a[:k]
            setattr(s,n,b)
        s.i0+=k
def total(boxes,x,y):
    u=wind(y).copy(); v=np.zeros_like(u)
    for b in boxes:
        a,c=b.at(x,y); u+=a; v+=c
    return u,v
def carry(b,boxes):
    X=(np.arange(b.nx+1)+b.i0)*DX; Y=(np.arange(b.ny)+.5)*DX; xu,yu=np.meshgrid(X,Y,indexing='ij')
    X2=(np.arange(b.nx)+b.i0+.5)*DX; Y2=np.arange(b.ny+1)*DX; xv,yv=np.meshgrid(X2,Y2,indexing='ij')
    def adv(x,y,f,own):
        U,V=total(boxes,x,y); hx,hy=x-.5*DT*U,np.maximum(y-.5*DT*V,0); U,V=total(boxes,hx,hy)
        return b.at(x-DT*U,np.maximum(y-DT*V,0))
    nu=adv(xu,yu,b.u,0)[0]; nv=adv(xv,yv,b.v,0)[1]
    # what lifts air also lifts it into faster wind
    nu-=DT*b.at(xu,yu)[1]*dwind(yu)
    return nu,nv
def press(b):
    b.v[:,0]=0
    d=(b.u[1:]-b.u[:-1]+b.v[:,1:]-b.v[:,:-1])
    h=dct(dst(d,type=2,axis=0),type=4,axis=1)
    kx=2-2*np.cos((np.arange(b.nx)+1)*np.pi/b.nx); ky=2-2*np.cos((np.arange(b.ny)+.5)*np.pi/b.ny)
    p=-idst(idct(h/(kx[:,None]+ky[None]),type=4,axis=1),type=2,axis=0)
    q=np.zeros((b.nx+2,b.ny+2)); q[1:-1,1:-1]=p; q[0]=-q[1]; q[-1]=-q[-2]; q[:,0]=q[:,1]; q[:,-1]=-q[:,-2]
    b.u-=(q[1:,1:-1]-q[:-1,1:-1]); b.v-=(q[1:-1,1:]-q[1:-1,:-1])
def run(kind,T=8,n=20000,keep=(1,3,5,8),off=None):
    r=np.random.default_rng(1); src=[(12,2.2),(15.5,2.2)]; P=[]
    for x,y in src:
        a=r.random(n)*2*np.pi; q=1.2*np.sqrt(r.random(n)); P.append(np.stack([x+q*np.cos(a),y+q*np.sin(a)]))
    start=[0.,.5]
    if kind=='one': boxes=[Box(-10,500,250)]; own=[0,0]
    else: boxes=[Box(src[k][0]-10,100,100) for k in(0,1)]; own=[0,1]
    out={}; steps=int(T/DT); swirl=[]
    for s in range(steps+1):
        t=s*DT
        for k in keep:
            if abs(t-k)<DT/2: out[k]=[p.copy() for p in P]
        new=[carry(b,boxes) for b in boxes] if kind!='alone' else [carry(b,[b]) for b in boxes]
        for b,(u,v) in zip(boxes,new): b.u,b.v=u,v
        for k,p in enumerate(P):
            if t<start[k]: continue
            b=boxes[own[k]]; heat=8*np.exp(-(t-start[k])/1.5)
            i=(p[0]/DX-b.i0-.5); j=p[1]/DX; i0=np.floor(i).astype(int); j0=np.floor(j).astype(int); f,g=i-i0,j-j0
            for di,wi in((0,1-f),(1,f)):
                for dj,wj in((0,1-g),(1,g)):
                    a,c=i0+di,j0+dj; ok=(a>=0)&(a<b.nx)&(c>=0)&(c<=b.ny)
                    np.add.at(b.v,(a[ok],c[ok]),DT*heat*(wi*wj)[ok]*(np.pi*1.44/n)/DX**2)
        for b in boxes: press(b)
        for k,p in enumerate(P):
            see=boxes if kind!='alone' else [boxes[k]]
            U,V=total(see,p[0],p[1]); m=p+.5*DT*np.stack([U,V]); m[1]=np.maximum(m[1],0); U,V=total(see,m[0],m[1])
            p+=DT*np.stack([U,V]); p[1]=np.maximum(p[1],.01)
        swirl.append(max(np.percentile(np.hypot(*b.at(*P[k])),95) for k,b in ((k,boxes[own[k]]) for k in(0,1))))
        if kind!='one':
            for k,b in enumerate(boxes): b.shift(int(round(P[k][0].mean()/DX-b.nx/2))-b.i0)
        if off and abs(t-off)<DT/2:
            for b in boxes: b.u[:]=0;b.v[:]=0
    return out,swirl
def pic(P,lo=(5,0),hi=(50,20),c=.25):
    h=0
    a=np.concatenate(P,1); return np.histogram2d(a[0],a[1],bins=[int((hi[0]-lo[0])/c),int((hi[1]-lo[1])/c)],range=[[lo[0],hi[0]],[lo[1],hi[1]]])[0]
def diff(A,B,c=.5):
    a,b=pic(A,c=c),pic(B,c=c); return abs(a-b).sum()/2/a.sum()
if __name__=='__main__':
    t=time.time(); R={k:run(k) for k in('one','two','alone')}
    R['off3']=run('two',off=3); R['off6']=run('two',off=6); print('sec',round(time.time()-t))
    np.save('r.npy',np.array([R],dtype=object),allow_pickle=True)
    for k in('two','alone','off3','off6'):
        print(k,{s:(round(diff(R['one'][0][s],R[k][0][s]),2), [round(float(np.hypot(*(R['one'][0][s][q].mean(1)-R[k][0][s][q].mean(1)))),2) for q in(0,1)]) for s in(1,3,5,8)})
    print('swirl m/s at 1,3,5,8 s',[round(float(R['one'][1][int(s/DT)]),2) for s in(1,3,5,7.9)])
