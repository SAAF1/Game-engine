"""Packs four recordings of 16 steps and the old 16 steps of fire into ahead.webp and behind.webp. pack.py <out folder>"""
import sys,numpy as np
from PIL import Image
S=256;DEEP=8.0;WIDE=2.35
A=np.zeros((80,S,S,4),np.float32);B=np.zeros_like(A)
g=(np.arange(S)+.5)/S-.5
for v in range(4):
    a=np.load(f'rec/{v+1}.npy');n=a.shape[2];q=(np.arange(n)+.5)/n-.5;at=[]
    for s in range(16):
        t=a[s,7];m=t.sum();x=(t*q[None]).sum()/m;y=(t*q[:,None]).sum()/m;at.append((x,y,np.sqrt((t*((q[None]-x)**2+(q[:,None]-y)**2)).sum()/m)))
    at=np.array(at);at=np.stack([np.polyval(np.polyfit(np.arange(16),c,3),np.arange(16)) for c in at.T],1)
    for s in range(16):
        x,y,r=at[s];p=a[s];c=np.maximum(p[6],.015)
        box=[(x-WIDE*r+.5)*n,(y-WIDE*r+.5)*n,(x+WIDE*r+.5)*n,(y+WIDE*r+.5)*n]
        def cut(f): 
            f=np.pad(f,n,mode='constant');b=[u+n for u in box];return np.asarray(Image.fromarray(f.astype(np.float32)).resize((S,S),Image.BICUBIC,box=b))
        tau=np.maximum(cut(p[7]),0)*(r/at[0,2])**2;R=np.hypot(g[None],g[:,None])*2
        tau*=np.clip((1-R)/.12,0,1)
        sharp=lambda f,a:f+a*(f-np.asarray(Image.fromarray(f.astype(np.float32)).resize((S//6,S//6),Image.BOX).resize((S,S),Image.BICUBIC)))
        tau=np.maximum(sharp(tau,.5),0);k=np.sqrt(np.clip(tau/DEEP,0,1));cov=np.maximum(cut(c),.015)
        L=[np.clip(sharp(cut(p[d])/cov,.6),0,1.25)/1.25 for d in range(6)]
        for d in range(3): A[v*16+s,...,d]=L[d]*k; B[v*16+s,...,d]=L[d+3]*k
        A[v*16+s,...,3]=k
    print(v+1,'mean depth',[round(float((A[v*16+s,...,3]**2*DEEP).mean()),2) for s in(0,5,10,15)],'light',[round(float((A[v*16+8,...,d].sum()/A[v*16+8,...,3].sum())*1.25),2) for d in range(3)])
old=[np.asarray(Image.open(f'old/{n}.webp').convert('RGBA')).astype(np.float32)/255 for n in('ahead','behind')]
for o,T in zip(old,(A,B)): T[64:]=o.reshape(10,S,8,S,4).transpose(0,2,1,3,4).reshape(80,S,S,4)[64:]
import os;os.makedirs('packed',exist_ok=True);np.save('packed/0.npy',A);np.save('packed/1.npy',B)
for n,T in(('ahead',A),('behind',B)):
    im=(np.clip(T,0,1)*255+.5).astype('uint8').reshape(10,8,S,S,4).transpose(0,2,1,3,4).reshape(10*S,8*S,4)
    Image.fromarray(im).save(f'{sys.argv[1]}/{n}.webp',quality=92,exact=True,method=4)
