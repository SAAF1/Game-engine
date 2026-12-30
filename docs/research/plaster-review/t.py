import ctypes, numpy as np, time
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter as blur, uniform_filter
C=ctypes.CDLL('./p.so'); D=ctypes.POINTER(ctypes.c_double); I=ctypes.POINTER(ctypes.c_int); c_d=ctypes.c_double
dp=lambda a:a.ctypes.data_as(D)
def arr(a): return np.ascontiguousarray(a,dtype=float)
T=0.02
def noise(p,scale,seed=0):
    p=arr(p.reshape(-1,3)); o=np.empty(len(p)); C.noise(len(p),dp(p),c_d(scale),c_d(seed),dp(o)); return o
# ---- wall
WIN=(-2.9,-2.0,1.0,2.1); H=3.0; TH=0.4
def stones(jit=0.007,seed=2):
    rng=np.random.default_rng(seed); out=[]; rows=11; h=H/rows
    def run(a,b,forced=()):
        cuts=[a]
        while cuts[-1]<b-1e-6:
            n=cuts[-1]+rng.uniform(.28,.52)
            if b-n<.22: n=b
            cuts.append(n)
        return list(zip(cuts[:-1],cuts[1:]))
    for r in range(rows):
        y0,y1=r*h,(r+1)*h; x1=0 if r%2==0 else -TH; z1=-TH if r%2==0 else 0
        spans=[(-6,x1)]
        win=y1>WIN[2]+.02 and y0<WIN[3]-.02
        if win: spans=[(-6,WIN[0]),(WIN[1],x1)]
        S=[s for sp in spans for s in run(*sp)]
        if abs(y0-WIN[3])<.15 and not win: S=[s for s in run(-6,WIN[0]-.25)]+[(WIN[0]-.25,WIN[1]+.25)]+run(WIN[1]+.25,x1)
        for a,b in S:
            yy0,yy1=y0,y1
            if a<WIN[1]-.01 and b>WIN[0]+.01:
                if y1<=WIN[2]+.05: yy1=WIN[2]
                if y0>=WIN[3]-.12: yy0=WIN[3]
            j=rng.uniform(-jit,0) if jit else 0
            out.append([(a+b)/2,(yy0+yy1)/2,-TH/2+j/2,(b-a)/2,(yy1-yy0)/2,TH/2+j/2,1,0])
        for a,b in run(-3,z1): 
            j=rng.uniform(-jit,0) if jit else 0
            out.append([-TH/2+j/2,(y0+y1)/2,(a+b)/2,TH/2+j/2,(y1-y0)/2,(b-a)/2,1,0])
    return arr(out)
def shell():
    q=[]  # corners of the stone's own surface, outward normal
    X=[-6,-4,-2.9,-2.0,-1.5]; Y=[0,1.0,2.1,3.0]; Z=[-1.5,-3]
    def grid(us,vs,f,n,skip=lambda a,b:False):
        for a,b in zip(us[:-1],us[1:]):
            for c,d in zip(vs[:-1],vs[1:]):
                if not skip((a+b)/2,(c+d)/2): q.append((np.array([f(a,c),f(b,c),f(b,d),f(a,d)],float),np.array(n,float)))
    w=lambda x,y:WIN[0]<x<WIN[1] and WIN[2]<y<WIN[3]
    grid(X+[0],Y,lambda x,y:(x,y,0),(0,0,1),w); grid(X+[-TH],Y,lambda x,y:(x,y,-TH),(0,0,-1),w)
    grid([0]+Z,Y,lambda z,y:(0,y,z),(1,0,0)); grid([-TH]+Z,Y,lambda z,y:(-TH,y,z),(-1,0,0))
    a,b,c,d=WIN; e=[0,-TH]
    grid(e,[c,d],lambda z,y:(a,y,z),(1,0,0)); grid(e,[c,d],lambda z,y:(b,y,z),(-1,0,0))
    grid([a,b],e,lambda x,z:(x,c,z),(0,1,0)); grid([a,b],e,lambda x,z:(x,d,z),(0,-1,0))
    grid(X+[-TH],e,lambda x,z:(x,H,z),(0,1,0)); grid([-TH,0],e,lambda x,z:(x,H,z),(0,1,0)); grid(e,[-TH]+Z,lambda x,z:(x,H,z),(0,1,0))
    grid(e,Y,lambda z,y:(-6,y,z),(-1,0,0)); grid(e,Y,lambda x,y:(x,y,-3),(0,0,-1))
    return finish(q)
def finish(q,thick=T):
    inw={}; k=lambda p:tuple(np.round(p,5))
    for p,n in q:
        for c in p:
            L=inw.setdefault(k(c),[])
            if not any(abs(n@m)>.95 for m in L): L.append(n)
    tris,st=[],[]
    for p,n in q:
        i=[-sum(inw[k(c)]) for c in p]; P=[np.r_[c-v*thick,v,n] for c,v in zip(p,i)]
        m=p.mean(0); s=0 if m[0]<-4 else 1 if m[0]<-1.5 else 2 if m[2]>-1.5 else 3
        for t in ((0,1,2),(0,2,3)): tris.append(np.array([P[j] for j in t])); st.append(s)
    return arr(tris),np.array(st)
def grid_shell(tris,st,g):
    """The same shell cut to edges under g and pushed in and out as real bumps."""
    out=[];os=[]
    def go(t,s):
        L=[np.linalg.norm(t[i,:3]-t[(i+1)%3,:3]) for i in range(3)]; b=int(np.argmax(np.round(L,6)))
        if L[b]<=g: out.append(t);os.append(s);return
        a,e,o=t[b],t[(b+1)%3],t[(b+2)%3]; m=(a+e)/2; go(np.array([a,m,o]),s); go(np.array([m,e,o]),s)
    for t,s in zip(tris,st): go(t,s)
    o=arr(out); p=o[:,:,:3].reshape(-1,3); h=bump(p); o[:,:,:3]+=(-o[:,:,3:6].reshape(-1,3)*h[:,None]).reshape(-1,3,3)
    return o,np.array(os)
def bump(p): return .009*(noise(p,.42,3)-.5)+.0045*(noise(p,.16,8)-.5)
CAP=400000
def cut(tris,boxes,balls,w0=.07,wn=.19,L=.028,slant=.016,least=.012,thick=T+.012):
    out=np.empty((CAP,19)); boxes=arr(boxes).reshape(-1,8); balls=arr(balls).reshape(-1,4); g=ctypes.c_int(); tris=arr(tris)
    f=C.cut; a=time.perf_counter()
    n=f(len(tris),dp(tris),dp(boxes),len(boxes),dp(balls),len(balls),c_d(w0),c_d(wn),c_d(L),c_d(thick),c_d(slant),c_d(least),dp(out),CAP,ctypes.byref(g))
    ms=(time.perf_counter()-a)*1e3; assert n>=0
    return out[:n].copy(),ms,ctypes.c_long.in_dll(C,'evals').value,g.value
def field(p,boxes,balls,w0=.07,wn=.19):
    p=arr(p); boxes=arr(boxes).reshape(-1,8); balls=arr(balls).reshape(-1,4); o=np.empty(len(p)); C.field(len(p),dp(p),dp(boxes),len(boxes),dp(balls),len(balls),c_d(w0),c_d(wn),dp(o)); return o
# ---- drawing. A scene is a list of (tri xyz n,3,3 ; normals n,3,3 ; mat ; box index)
Q=np.array([[0,1,2,3],[5,4,7,6],[4,0,3,7],[1,5,6,2],[3,2,6,7],[4,5,1,0]])
def boxtris(B,ids):
    if len(ids)==0: return None
    s=np.array([[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1],[-1,-1,-1],[1,-1,-1],[1,1,-1],[-1,1,-1]],float)
    b=B[ids]; p=s[None]*b[:,None,3:6]; c,sn=b[:,6:7],b[:,7:8]
    P=np.stack([c*p[...,0]-sn*p[...,2],p[...,1],sn*p[...,0]+c*p[...,2]],-1)+b[:,None,:3]
    t=P[:,Q][:,:,[[0,1,2],[0,2,3]]].reshape(-1,3,3); n=np.cross(t[:,1]-t[:,0],t[:,2]-t[:,0]); n/=np.linalg.norm(n,axis=1)[:,None]
    return t,np.repeat(n[:,None],3,1),np.full(len(t),1),np.repeat(ids,12)
def shelltris(s): return s[:,:,:3],s[:,:,6:9],np.zeros(len(s),int),np.full(len(s),-1)
def cuttris(o): return o[:,:9].reshape(-1,3,3),o[:,9:18].reshape(-1,3,3),np.where(o[:,18]>0,3,0),np.full(len(o),-1)
def ground(y=0): 
    p=np.array([[-30,y,30],[30,y,30],[30,y,-30],[-30,y,-30]],float); t=p[[[0,1,2],[0,2,3]]]; n=np.zeros((2,3,3)); n[...,1]=1; return t,n,np.full(2,4),np.full(2,-1)
def join(parts): parts=[p for p in parts if p is not None]; return [np.concatenate([p[i] for p in parts]) for i in range(4)]
SCAN=np.asarray(Image.open('/home/user/Game-engine/assets/surfaces/scans/seaside_rock_diff.webp').convert('RGB').resize((1024,1024)),float)/255; SCAN=SCAN**2.2
SUN=np.array([-.62,.62,.62]); SUN/=np.linalg.norm(SUN)
def unit(a): return a/np.maximum(np.linalg.norm(a,axis=-1,keepdims=True),1e-12)
def basis(fwd): r=unit(np.cross(fwd,[0,1,0])); return np.array([r,np.cross(r,fwd),fwd])
def look(scene,eye,at,fov=52,W=880,Hh=660,B=None,ss=2,move=None,mask=None,painted=None):
    """mask: function p->field for sheets drawn with holes. painted: stones take plaster where field>=0."""
    tri,nor,mat,bi=scene; eye=np.array(eye,float); R=basis(unit(np.array(at,float)-eye)); w,h=W*ss,Hh*ss; k=h/2/np.tan(np.radians(fov/2))
    def draw(tr,R,o,w,h,k):
        t=arr((tr-o)@R.T); z=np.zeros(w*h) if k>0 else np.full(w*h,-1e9); i=np.full(w*h,-1,np.int32); C.raster(len(t),dp(t.reshape(-1,9)),w,h,c_d(k),dp(z),i.ctypes.data_as(I),0); return z,i
    z,i=draw(tri,R,eye,w,h,k); yy,xx=np.mgrid[0:h,0:w]; d=np.stack([(xx+.5-w/2)/k,-(yy+.5-h/2)/k,np.ones_like(xx,float)],-1).reshape(-1,3)@R
    def at_(z): return eye+d/np.maximum(z,1e-9)[:,None]
    P=at_(z)
    if mask is not None:   # sheet with holes made in the picture: draw without it where it is gone
        sheet=(i>=0)&(mat[np.maximum(i,0)]==0); f=np.full(len(i),1.); f[sheet]=mask(P[sheet]); gone=sheet&(f<0)
        keep=mat!=0; ix=np.where(keep)[0]; z2,i2=draw(tri[keep],R,eye,w,h,k); i2=np.where(i2>=0,ix[np.maximum(i2,0)],-1); i=np.where(gone,i2,i); z=np.where(gone,z2,z); P=at_(z)
    hit=i>=0; j=np.where(hit)[0]; p=P[j]; m=mat[i[j]]; t=i[j]; A=tri[t]; 
    e0,e1,e2=A[:,1]-A[:,0],A[:,2]-A[:,0],p-A[:,0]; d00,d01,d11,d20,d21=[(a*b).sum(1) for a,b in((e0,e0),(e0,e1),(e1,e1),(e2,e0),(e2,e1))]
    de=np.maximum(d00*d11-d01*d01,1e-18); v=(d11*d20-d01*d21)/de; u=(d00*d21-d01*d20)/de; g=unit(np.cross(e0,e1)); view=unit(eye-p)
    n=unit(nor[t,0]*(1-v-u)[:,None]+nor[t,1]*v[:,None]+nor[t,2]*u[:,None]); lip=m==3
    g=np.where(((g*view).sum(1)<0)[:,None],-g,g); n=np.where(lip[:,None],g,n); n=np.where(((n*g).sum(1)<0)[:,None],-n,n)
    pm=p if move is None else np.where(move[1][t][:,None],(p-move[0][1])@move[0][0],p)   # place on the model
    col=np.zeros((len(j),3)); st=m==1
    if painted is not None: f=painted(pm); cover=st&(f>=0)
    else: cover=np.zeros(len(j),bool)
    def tilt(h,scale,seed,amp,sel):   # bump from noise by finite differences
        q=pm[sel]; e=scale*.12; b=noise(q,scale,seed); gr=np.stack([noise(q+np.eye(3)[a]*e,scale,seed)-b for a in range(3)],1)*amp/e; nn=n[sel]; gr-=nn*(gr*nn).sum(1)[:,None]; n[sel]=unit(nn-gr)
    pl=(m==0)|cover
    if pl.any():
        q=pm[pl]; 
        if not GEOBUMP: tilt(0,.42,3,.009,pl); tilt(0,.16,8,.0045,pl)
        tilt(0,.03,1,.0008,pl); tilt(0,.007,2,.0003,pl)
        c=np.array([.74,.68,.56])*(1+.16*(noise(q,.6,4)-.5)+.10*(noise(q,.05,6)-.5)+.12*(noise(q,.008,5)-.5))[:,None]
        col[pl]=c
        if COAT=='moss':
            y=q[:,1]; g_=(y<.35+1.3*noise(q,.35,21)+.5*noise(q,.06,22)-.3); c[g_]=np.array([.17,.24,.07])*(.45+1.1*noise(q[g_],.02,23))[:,None]
            col[pl]=c
        if COAT=='paint': col[pl]=np.array([.62,.27,.13])*(.9+.2*noise(q,.3,24))[:,None]
    if painted is not None:  # dark rim round the hole
        rim=st&(f<0)&(f>-.018); 
    if lip.any(): tilt(0,.012,2,.002,lip); q=pm[lip]; col[lip]=np.array([.60,.52,.40])*(1+.5*(noise(q,.01,5)-.5))[:,None]
    s=st&~cover
    if s.any():
        b=B[bi[t[s]]]; q=pm[s]-b[:,:3]; loc=np.stack([b[:,6]*q[:,0]+b[:,7]*q[:,2],q[:,1],-b[:,7]*q[:,0]+b[:,6]*q[:,2]],1); r=b[:,3:6]-np.abs(loc); ax=np.argmin(np.abs(r),1); r2=r.copy(); r2[np.arange(len(r)),ax]=9
        edge=r2.min(1)+.010*(noise(pm[s],.05,7)-.5); ea=np.argmin(r2,1); rnd=np.abs(np.sin(bi[t[s]]*12.9898)*43758.5)%1
        uv=np.delete(loc,0,1); a0=np.where(ax==0,loc[:,2],loc[:,0]); a1=np.where(ax==1,loc[:,2],loc[:,1]); U=((a0/1.4+rnd*7)*1024).astype(int)%1024; Vv=((a1/1.4+rnd*3)*1024).astype(int)%1024
        c=SCAN[Vv,U]; c=c/SCAN.mean((0,1))*np.array([.36,.32,.25])*(.82+.36*rnd)[:,None]
        mort=edge<.007; c=np.where(mort[:,None],np.array([.30,.27,.21])*(.6+.8*noise(pm[s],.01,3))[:,None],c); c*=np.clip(.45+edge/.02,.45,1)[:,None]
        dirn=np.zeros_like(loc); dirn[np.arange(len(loc)),ea]=np.sign(loc[np.arange(len(loc)),ea]); wd=np.stack([b[:,6]*dirn[:,0]-b[:,7]*dirn[:,2],dirn[:,1],b[:,7]*dirn[:,0]+b[:,6]*dirn[:,2]],1)
        kk=np.clip(1-edge/.028,0,1)*.8*(~mort); n[s]=unit(n[s]+wd*kk[:,None]); tilt(0,.06,4,.006,s); tilt(0,.014,5,.0016,s); col[s]=c
        if painted is not None: col[rim]*=.25
    gr=m==4; 
    if gr.any(): tilt(0,.05,5,.01,gr); col[gr]=np.array([.24,.21,.15])*(.7+.6*noise(p[gr],.08,9))[:,None]
    # sun's shadow
    SR=basis(-SUN); sw=3000; sk=-sw/11.; c0=np.array([-2.5,1,-1])
    tr=tri
    sz,si=draw(tri,SR,c0,sw,sw,sk); ps=(p+g*.004-c0)@SR.T; sx=sw/2+ps[:,0]*-sk; sy=sw/2-ps[:,1]*-sk; lit=np.zeros(len(p))
    if mask is not None:
        sP=None; keep=mat!=0; sz2,_=draw(tri[keep],SR,c0,sw,sw,sk); sh=(si>=0)&(mat[np.maximum(si,0)]==0); yy2,xx2=np.divmod(np.where(sh)[0],sw); sP=c0+np.stack([(xx2+.5-sw/2)/-sk,-(yy2+.5-sw/2)/-sk,-sz[sh]],1)@SR; g0=mask(sP)<0; w_=np.where(sh)[0][g0]; sz[w_]=sz2[w_]
    for a in (-.6,.2,.9):
        for b_ in (-.8,0,.7): 
            ix=np.clip(sx+a*1.2,0,sw-1).astype(int); iy=np.clip(sy+b_*1.2,0,sw-1).astype(int); lit+=(-ps[:,2]>sz[iy*sw+ix]-.012)
    lit/=9; nl=np.maximum((n*SUN).sum(1),0)*((g*SUN).sum(1)>0)
    # shade in corners, from depth
    dep=np.where(hit,1/np.maximum(z,1e-9),50).reshape(h,w); ao=np.ones((h,w))
    for r_m in (.03,.10,.25):
        r=int(np.clip(r_m*k/2.3,2,90)); mean=uniform_filter(np.minimum(dep,dep.min()+12),2*r+1); ao-=.30*np.clip((dep-mean)/r_m*1.6-.15,0,1)
    ao=np.clip(ao,.25,1).reshape(-1)[j]
    sky=.55+.45*n[:,1]
    c=col*((3.0*lit*nl)[:,None]*np.array([1,.93,.80])+(ao*(.55+.5*sky))[:,None]*np.array([.62,.72,.9])+ (ao*.18)[:,None]*np.array([1,.85,.6]))
    im=np.zeros((h*w,3))+np.array([.45,.58,.75]); im[j]=c; im=im.reshape(h,w,3); im=im.reshape(Hh,ss,W,ss,3).mean((1,3)); im=im*.42; im=im/(1+.18*im); return Image.fromarray((np.clip(im,0,1)**(1/2.2)*255).astype(np.uint8))
GEOBUMP=False; COAT=None
B=stones(); SH,ST=shell()
def near(x,y,z): return int(np.argmin([max(abs(x-b[0])-b[3],abs(y-b[1])-b[4],abs(z-b[2])-b[5]) for b in B]))
HITS=dict(mid=(-5.2,1.1,0,.16),mid2=(-4.85,.95,0,.16),border=(-4.0,2.25,0,.16),jamb=(-1.93,1.45,0,.16),corner=(0,1.75,0,.16),)
GRAZE=(-1.0,2.55,0,.10)
def label(im,t,size=17): d=ImageDraw.Draw(im); f=ImageFont.load_default(size); d.rectangle((0,0,8+d.textlength(t,font=f),size+8),fill=(20,20,20)); d.text((4,3),t,fill='white',font=f); return im
