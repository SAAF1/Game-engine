import sys,numpy as np
from PIL import Image
from scipy import ndimage as nd
D=sys.argv[1]; O=sys.argv[2]
def L(n,g=False):
    a=np.asarray(Image.open(f'{D}/{n}.jpg').convert('L' if g else 'RGB'),float)/255
    a=a[::2,::2] if 0 else (a.reshape(1024,2,1024,2,*a.shape[2:]).mean((1,3))); a=np.concatenate([a,a],0); a=np.concatenate([a,a],1)
    return a if g else a**2.2
N=2048; W=5.0   # one tile of stone = W metres
st=L('stone_brick_wall_001_diff'); sh=L('stone_brick_wall_001_disp',1); pc=L('plastered_wall_diff'); ph=L('plastered_wall_disp',1); wh=L('worn_plaster_wall_disp',1)
print(st.shape,sh.min(),sh.max(),sh.mean(),np.percentile(sh,[5,25,50,75,95]))
yy,xx=np.mgrid[0:N,0:N]/N*W
np.random.seed(4)
def noise(f):
    a=nd.gaussian_filter(np.random.randn(N,N),N/f,mode='wrap'); return a/a.std()
big=noise(24)*.4+noise(70)*.35+noise(200)*.3
lab,n=nd.label(nd.binary_opening(sh>np.percentile(sh,30),iterations=4))
def stone_at(x,y):
    r=nd.distance_transform_edt(lab==0,return_indices=True)[1]
    i,j=int(y/W*N),int(x/W*N); return lab[r[0][i,j],r[1][i,j]]
gone=np.zeros((N,N),bool)
cx,cy=2.5,2.5
for dx,dy in [(0,0),(.1,.3)]: gone|=lab==stone_at(cx+dx,cy+dy)
print('stones',n,'gone',gone.mean()*W*W,'m2')
gone=nd.binary_fill_holes(nd.binary_closing(np.pad(gone,80),iterations=22)[80:-80,80:-80]); gone=nd.binary_opening(gone,iterations=12); gone=nd.gaussian_filter(gone.astype(float),3)+.12*noise(120)>.5
d=nd.distance_transform_edt(~gone)/N*W        # metres to the real hole
g2=np.hypot(xx-3.35,yy-1.9)-.05               # a graze, no stone lost
s=(sh-np.percentile(sh,50))*.05               # stone relief, metres
s=np.clip(s,-.03,.012)
near=np.minimum(d-.13,g2)
sharp=(near/.13)+big*.38+(wh-.5)*1.1-(s/.012)*.18   # height blend: joints keep plaster
mask=np.clip(sharp/.05+.5,0,1)
mask=nd.gaussian_filter((nd.binary_opening(mask>.5,iterations=2)).astype(float),1.0)
lab2,m=nd.label(mask>.5); sz=nd.sum(np.ones_like(mask),lab2,range(1,m+1)); mask*=(lab2==(1+np.argmax(sz)))
bare,m=nd.label(mask<.5); sz=nd.sum(np.ones_like(mask),bare,range(1,m+1)); mask=np.where(np.isin(bare,1+np.where(sz<400)[0]),1,mask)
T=.02
pz=T+.0025*(nd.gaussian_filter(ph,1.5)-.5)+.0012*nd.gaussian_filter(big,3)+.002*(nd.gaussian_filter(wh,1.5)-.5)
z=np.where(mask>.5,np.maximum(pz*mask+s*(1-mask),s),s)
hole=gone
z=np.where(hole,-.30+s,z)
col=st*1.0; 
pl=pc/pc.mean((0,1))*np.array([.62,.56,.47])
rim=np.clip(1-nd.distance_transform_edt(mask>.5)/N*W/.012,0,1)
pl=pl*(1+.12*rim[...,None])
dust=np.exp(-np.maximum(-sharp,0)*1.6)[...,None]*.35
col=col*(1-dust)+dust*np.array([.45,.41,.35])
col=np.where((mask>.5)[...,None],pl,col); col=np.where(hole[...,None],st*.8,col)
zp=nd.gaussian_filter(np.where(hole,s,z),.8)
gy,gx=np.gradient(zp,W/N)
nrm=np.dstack([-gx,gy,np.ones_like(z)]); nrm/=np.linalg.norm(nrm,axis=2,keepdims=True)
sun=np.array([-.62,.58,.53]); sun/=np.linalg.norm(sun)
ztop=T+.01
def S2(a,x,y):
    i=np.clip((y/W*N),0,N-1.01); j=np.clip((x/W*N),0,N-1.01)
    i0=i.astype(int);j0=j.astype(int);fi=i-i0;fj=j-j0
    if a.ndim==3: fi=fi[...,None];fj=fj[...,None]
    return (a[i0,j0]*(1-fj)+a[i0,j0+1]*fj)*(1-fi)+(a[i0+1,j0]*(1-fj)+a[i0+1,j0+1]*fj)*fi
def shot(eye,at,w,h,fov,steps,flat=False):
    f=np.array(at,float)-eye; f/=np.linalg.norm(f); r=np.cross(f,[0,1,0]); r/=np.linalg.norm(r); u=np.cross(r,f)
    t=np.tan(np.radians(fov)/2); px=(np.arange(w)+.5)/w*2-1; py=(1-(np.arange(h)+.5)/h*2)*h/w
    X,Y=np.meshgrid(px*t,py*t); dr=f+X[...,None]*r+Y[...,None]*u
    P=np.array(eye)+dr*((ztop-eye[2])/dr[...,2:3])   # wall plane, y up; texture v = W-y
    q=lambda p:(p[...,0],W-p[...,1])
    zz=np.zeros_like(z)+0 if flat else z
    if flat: zz=np.where(hole,-.3,T)
    # shallow layer in few steps, then the real hole
    deep=.33; dn=dr/(-dr[...,2:3])
    ts=np.concatenate([np.linspace(0,.045,steps)[1:],np.linspace(.045,deep,40)[1:]])
    hit=np.zeros(P.shape[:2]); done=np.zeros(P.shape[:2],bool); prev=np.zeros(P.shape[:2]); pd=S2(zz,*q(P))-ztop
    a0=pd
    for tt in ts:
        p=P+dn*tt; g=S2(zz,*q(p))-p[...,2]
        now=(g>=0)&~done; k=np.clip(a0/(a0-g-1e-9),0,1)
        wall=(g>.03)   # side of the real hole
        hit=np.where(now,np.where(wall,tt,prev+(tt-prev)*k),hit); done|=now; prev=np.full_like(prev,tt); a0=g
    hit=np.where(done,hit,deep); p=P+dn*hit[...,None]
    x,y=q(p); c=S2(col,x,y); inn=(p[...,2]<-.035)&(p[...,2]>-.27); c=np.where(inn[...,None],S2(st*.75,(x+y)%4.9,(-p[...,2]*1.3+.35)%4.9),c); nn=S2(nrm,x,y); 
    if flat: nn=S2(nrm,x,y)
    l=np.clip((nn*sun).sum(-1),0,1); sh_=np.ones_like(l); base=p[...,2]+.0015
    for k in np.concatenate([np.linspace(.002,.05,14),np.linspace(.06,.9,40)]):
        qv=p+sun*k; over=S2(zz,*q(qv))-qv[...,2]-.0015; sh_=np.minimum(sh_,1-np.clip(over/.0025,0,1))
    ao=np.where(p[...,2]<-.03,np.clip(1+p[...,2]*2.2,.25,1),1)
    out=c*((l*sh_)[...,None]*np.array([2.5,2.3,2.0])+ao[...,None]*np.array([.42,.5,.62]))
    return np.clip(out/(1+out*.25),0,1)**(1/2.2)
E=[('straight',[2.7,2.4,2.3],[2.7,2.4,0]),('side',[3.75,2.45,.95],[2.55,2.4,0])]
import os
for nme,e,a in [E[int(sys.argv[3])]]:
    for st_,tag in [(6,'trick')]:
        im=shot(np.array(e),a,1100,760,55 if nme=='straight' else 60,st_); Image.fromarray((im*255).astype(np.uint8)).save(f'{O}/{nme}-{tag}.png')
