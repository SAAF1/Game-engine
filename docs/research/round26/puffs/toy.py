import sys,numpy as np
from PIL import Image
T=[float(x) for x in sys.argv[2].split(',')];t=float(sys.argv[3]) if len(sys.argv)>3 else .9
cnt,pw,cone,head,size,thk,spr,slow,room,rch,shade=T
rec=[np.load(f'packed/{i}.npy',mmap_mode='r') for i in(0,1)]
r=np.random.default_rng(3);sm=lambda a,b,x:(lambda q:q*q*(3-2*q))(np.clip((x-a)/(b-a),0,1))
whole=60**(1/3);P=[]
for i in range(int(cnt)):
    o=r.random(13);age=t-.05*o[0]
    part=((i+o[7])/cnt)**pw;far=rch*whole*(.06+.94*part)*(1+.45*age/(age+2));ps=90*age/far;g=ps/(1+ps)
    end=sm(.45,.8,part)*(1-.5*sm(.9,1,part));an=o[1]*2*np.pi;w=.15+(cone*far+head*whole*end)*g
    full=whole*size*(1+.9*o[3])*(.55+.45*sm(0,.5,part));sl=.09+full*g;R=(sl*sl+.28*age)**.5
    x=far*g;y=np.cos(an)*o[2]**.5*w+(.25+.35*o[6])*14*(1-np.exp(-age/14));z=np.sin(an)*o[2]**.5*w
    th=thk*(.5+.5*sm(.1,.6,part))*(full/R)**2
    P.append((z,x,y,R*room,th,int(o[8]*4)*16,15*(spr*o[9]+(1-spr)*age/(age+slow)),o[11]*6.283,o[10]<.5))
P.sort();W,H,m=1200,800,110.
im=np.ones((H,W,3))*np.array([.17,.26,.36]);sun=np.array([-.6,.35,.72]);sun/=np.linalg.norm(sun)
C=np.array([(p[1],p[2],p[0]) for p in P]);RR=np.array([p[3] for p in P]);TH=np.array([p[4] for p in P])
Y,X=np.mgrid[0:H,0:W];X=(X+.5)/m-1.;Y=3.4-(Y+.5)/m
for q,(z,x,y,R,th,kind,st,turn,mir) in enumerate(P):
    i0,i1=max(0,int((x-R+1)*m)),min(W,int((x+R+1)*m)+1);j0,j1=max(0,int((3.4-y-R)*m)),min(H,int((3.4-y+R)*m)+1)
    if i1<=i0 or j1<=j0: continue
    dx,dy=(X[j0:j1,i0:i1]-x)/R,(Y[j0:j1,i0:i1]-y)/R;c,s=np.cos(turn),np.sin(turn);rt=np.array([c,s]);up=np.array([-s,c])*(-1 if mir else 1)
    u=dx*rt[0]+dy*rt[1];v=dx*up[0]+dy*up[1];ok=(abs(u)<1)&(abs(v)<1);a=np.clip((u+1)*128,0,255).astype(int);b=np.clip((1-v)*128,0,255).astype(int)
    f=int(st);A=(rec[0][kind+f][b,a]*(1-st+f)+rec[0][kind+min(f+1,15)][b,a]*(st-f));B=(rec[1][kind+f][b,a]*(1-st+f)+rec[1][kind+min(f+1,15)][b,a]*(st-f))
    k=A[...,3]*ok;cov=1-np.exp(-th*8*k*k);pl=1.25*A[...,:3]/np.maximum(k,.02)[...,None];mi=1.25*B[...,:3]/np.maximum(k,.02)[...,None]
    pl[...,2]*=np.clip(.4*(pl[...,0]+pl[...,1]+mi[...,0]+mi[...,1]),.35,1)
    ts=np.array([sun[:2]@rt,sun[:2]@up,sun[2]]);L=sum(ts[d]**2*(pl if ts[d]>0 else mi)[...,d] for d in range(3))
    # shadow of the others, at 4x4 places
    g4=np.linspace(-1,1,5);ov=np.zeros((5,5));
    for jj,vv in enumerate(g4):
        for ii,uu in enumerate(g4):
            pt=np.array([x+uu*R*.6,y+vv*R*.6,z]);w=C-pt;on=w@sun;be=np.maximum((w*w).sum(1)-on*on,0);e=TH*np.exp(-be/(.2*RR*RR))*sm(0,1,on/RR);e[q]=0;ov[jj,ii]=e.sum()
    ova=np.asarray(Image.fromarray(ov.astype(np.float32)[::-1]).resize((i1-i0,j1-j0),Image.BILINEAR))
    al=(pl+mi).sum(-1)/6
    col=(L/(1+shade*ova))[...,None]*np.array([1.,.86,.68])*1.0+(al/(1+.3*ova))[...,None]*np.array([.22,.28,.38])
    im[j0:j1,i0:i1]=im[j0:j1,i0:i1]*(1-cov[...,None])+col*cov[...,None]
im=np.clip(.8*im*(2.51*.8*im+.03)/(.8*im*(2.43*.8*im+.59)+.14),0,1)**(1/2.2);Image.fromarray((im*255).astype('uint8')).save(sys.argv[1])
