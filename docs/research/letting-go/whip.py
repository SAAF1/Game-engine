# a rope snapped at its right end, held at a post on the left. fine springs and masses against the one-point-wide net at 60 pictures a second
import numpy as np, sys, json
G=np.array([0,-9.81]); GROUND=-1.2; AIR=1.2
def start(n,L,seed=3):
    x=np.linspace(0,L,n+1); rng=np.random.default_rng(seed)
    y=-.02*L*4*(x/L)*(1-x/L)+np.interp(x,np.linspace(0,L,9),rng.normal(0,.006*L,9))*np.sin(np.pi*x/L)  # small sag, small bends
    return np.stack([x,y],1)
def drag(p,v,per_m,d,h):
    t=np.gradient(p,axis=0); t/=np.linalg.norm(t,axis=1)[:,None]+1e-9
    vn=v-(v*t).sum(1)[:,None]*t; k=.5*AIR*1.1*d*np.linalg.norm(vn,axis=1)[:,None]/per_m
    return v-vn*(1-1/(1+k*h))
def fine(L,d,rho,E,v0,T=1.5,n=92,loss=0.02):
    A=np.pi*d*d/4;per=rho*A;l=L/n;m=per*l;k=E*A/l;eps=v0/np.sqrt(E/rho)
    p=start(n,L);l0=l;l=np.linalg.norm(np.diff(p,axis=0),axis=1);p*=1+eps;v=np.zeros_like(p);h=.4/np.sqrt(k/m)/1.0;N=int(T/h);out=[p.copy()];nx=1/60;c=loss*np.sqrt(k*m)*2;kb=.02*k*(d/l0)**2; e=[]
    for i in range(N):
        s=np.diff(p,axis=0);q=np.linalg.norm(s,axis=1);u=s/q[:,None]
        f=np.where(q>l,k*(q-l)+c*(np.diff(v,axis=0)*u).sum(1),0);f=np.maximum(f,0)[:,None]*u
        a=np.zeros_like(p);a[:-1]+=f;a[1:]-=f
        b=(p[:-2]-2*p[1:-1]+p[2:])*kb;a[:-2]-=b;a[1:-1]+=2*b;a[2:]-=b
        v+=h*(a/m+G);v[0]=0
        if i%20==0:v=drag(p,v,per,d,h*20)
        p=p+h*v;hit=p[:,1]<GROUND;p[hit,1]=GROUND;v[hit]*=[1-min(1,8*h),0]
        if (i+1)*h>=nx:out.append(p.copy());e.append(m*(v*v).sum()/2);nx+=1/60
    return np.array(out),np.array(e)
def net(L,d,rho,E,v0,T=1.5,n=19,sub=1,rounds=8,push=True,limp=True,cap=None,bend=.0):
    A=np.pi*d*d/4;per=rho*A;l=L/n;eps=v0/np.sqrt(E/rho);p=start(n,L);l0=l;ls=np.linalg.norm(np.diff(p,axis=0),axis=1);p*=1+eps
    v=np.zeros_like(p)
    if push:
        sp=v0 if cap is None else min(v0,cap); v[1:,0]=-sp
        p=start(n,L)
    h=1/60/sub;out=[p.copy()];e=[];st=0
    for i in range(int(T*60)):
        for _ in range(sub):
            v=drag(p,v+h*G,per,d,h);v[0]=0;o=p.copy();p=p+h*v
            for r in range(rounds):
                for par in(0,1):
                    a,b=p[par:-1:2],p[par+1::2];s=b-a;q=np.linalg.norm(s,axis=1);lp=ls[par::2];x=(q-lp)/(q+1e-9)
                    if limp:x=np.maximum(x,0)
                    ca=np.full(len(q),.5);cb=ca.copy()
                    if par==0:ca[0]=0;cb[0]=1
                    p[par:-1:2]+=(ca*x)[:,None]*s;p[par+1::2]-=(cb*x)[:,None]*s
                hit=p[:,1]<GROUND;p[hit,1]=GROUND
            v=(p-o)/h;v[hit]*=[.8,0];v*=1-.4*h
        q=np.linalg.norm(np.diff(p,axis=0),axis=1);st=max(st,(q/ls).max()-1)
        out.append(p.copy());e.append(per*l0*(v*v).sum()/2)
    return np.array(out),np.array(e),st
if __name__=='__main__':
    ropes={'hemp rope':(4.6,.03,1000,1.5e9,65.3),'steel cable':(10,.012,7850,1e11,29.),'chain':(5,.0113,14000,6e10,15.5),'tent line':(6,.004,1380,3e9,78.6)}
    keep={}
    for name,(L,d,rho,E,v0) in ropes.items():
        F,e0=fine(L,d,rho,E,v0);m=rho*np.pi*d*d/4*L;U=m*v0*v0/2
        tip=lambda P:np.linalg.norm(np.diff(P[:,-1],axis=0),axis=1)
        print(f"{name}: stored {U:.0f} J. fine model: end speed over first picture {tip(F)[0]*60:.0f} m/s, crosses to the post in {np.argmax(np.linalg.norm(F[:,-1],axis=1)<.35*L)} pictures, energy left after 0.1/0.5 s {e0[5]/U:.2f}/{e0[29]/U:.2f}")
        keep[name]={'fine':F}
        for lab,kw in {'no speed given, 1x8':dict(push=False),'speed, keeps length, 1x8':dict(limp=False),'speed, limp, 1x8':{},'speed, limp, 8x1':dict(sub=8,rounds=1),'speed, limp, 4x2':dict(sub=4,rounds=2),'speed, limp, 8x1, at most L/6 a picture':dict(cap=L*10,sub=8,rounds=1)}.items():
            P,e,st=net(L,d,rho,E,v0,T=12,**kw);gap=np.linalg.norm(P[1:7,-1]-F[1:7,-1],axis=1).mean()/L
            still=np.where(np.abs(np.diff(P,axis=0)).max((1,2))*60>.05)[0].max()/60
            print(f"   {lab:40} first {tip(P)[0]*60:5.1f} m/s  biggest end move {tip(P).max()/L*100:4.0f}% of L (fine {tip(F).max()/L*100:3.0f}%)  stretch {st*100:5.1f}%  most energy {e.max()/U:5.2f}x  end off by {gap*100:3.0f}% of L in 6 pictures  moving at {still:.2f} s")
            keep[name][lab]=P
    np.save('whip.npy',keep,allow_pickle=True)
