import json,struct,numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter,zoom,rotate
Image.MAX_IMAGE_PIXELS=None
rng=np.random.default_rng(4)
SRC='src/'
def img(n,k): return np.asarray(Image.open(f'{SRC}{n}_{k}.jpg').convert('RGB'),np.float32)/255
def noise(h,w,cells_y,cells_x,oct=4):
    out=np.zeros((h,w),np.float32);a=1;t=0
    for o in range(oct):
        cy,cx=max(1,int(cells_y*2**o)),max(1,int(cells_x*2**o))
        g=rng.random((cy,cx)).astype(np.float32); g=np.pad(g,((0,1),(0,1)),mode='wrap')
        ys=np.linspace(0,cy,h,endpoint=False);xs=np.linspace(0,cx,w,endpoint=False)
        y0=ys.astype(int);x0=xs.astype(int);fy=(ys-y0);fx=(xs-x0);fy=(fy*fy*(3-2*fy))[:,None];fx=(fx*fx*(3-2*fx))[None]
        v=g[y0][:,x0]*(1-fy)*(1-fx)+g[y0+1][:,x0]*fy*(1-fx)+g[y0][:,x0+1]*(1-fy)*fx+g[y0+1][:,x0+1]*fy*fx
        out+=a*v;t+=a;a*=.5
    return out/t
def step(a,b,x): t=np.clip((x-a)/(b-a),0,1);return (t*t*(3-2*t)).astype(np.float32)
def fill(t,h,w,mh,mw,size):  # tile a texture of `size` metres over mh x mw metres
    ph=max(1,int(h*size/mh));pw=max(1,int(w*size/mw))
    s=np.stack([np.asarray(Image.fromarray(t[...,c]).resize((pw,ph),Image.LANCZOS)) for c in range(3)],-1)
    r=np.tile(s,(h//ph+2,w//pw+2,1))[:h,:w]; return np.clip(r,0,1)
def turn(t,normal=False):      # planks from upright to lying
    r=np.rot90(t).copy()
    if normal: x=r[...,0].copy();y=r[...,1].copy(); r[...,0]=1-y; r[...,1]=x
    return r
def bump(height,strength):
    gy,gx=np.gradient(height); n=np.stack([-gx*strength,gy*strength,np.ones_like(height)],-1); return n/np.linalg.norm(n,axis=-1,keepdims=True)*.5+.5
def mixn(a,b): # combine normals
    v=np.stack([a[...,0]+b[...,0]-1,a[...,1]+b[...,1]-1,(a[...,2]*2-1)*(b[...,2]*2-1)],-1)*np.array([2,2,1]); return v/np.linalg.norm(v,axis=-1,keepdims=True)*.5+.5
def soften(n,k): f=np.array([.5,.5,1.]);return n*(1-k[...,None])+f*k[...,None]
textures={}
def save(name,alb,nor,arm):
    for k,v in(('c',alb),('n',nor),('m',arm)): textures[name+k]=(np.clip(v,0,1)*255).astype(np.uint8)
L=lambda c:np.array(c,np.float32)
def grey(a): return a.mean(-1,keepdims=True)
def simple(name,src,h,size,tint,rough=(0,1),rot=False,sat=1,tile=None):
    t=tile or size; g=[img(src,k) for k in('diff','nor','arm')]
    if rot: g=[turn(g[0]),turn(g[1],True),turn(g[2])]
    d,n,a=[fill(x,h,h,t,t,size) for x in g]; d=(grey(d)*(1-sat)+d*sat)*L(tint)*(.75+.5*noise(h,h,2,2))[...,None]
    a[...,1]=np.clip(rough[0]+rough[1]*a[...,1],0,1);a[...,2]=0; save(name,d,n,a)
import os;TOP=3.2;MH=6.4;MW=30
if os.path.exists('tex.npz'): textures=dict(np.load('tex.npz'))
else:
    # hull: 30 m along, 6.4 m up from y=-3.2. v runs down from the top.
    H,W=2048,8192;TOP=3.2;MH=6.4;MW=30
    y=(TOP-(np.arange(H)+.5)/H*MH)[:,None]*np.ones((1,W),np.float32)
    run=noise(H,W,3,260,3)*.6+noise(H,W,6,60,3)*.4
    wet=1-step(.55,1.35,y+(run-.5)*2.2); salt=np.exp(-((y-1.25-(run-.5)*1.6)/.22)**2)*step(.45,.7,noise(H,W,20,110))
    streak=step(.56,.74,noise(H,W,2,330,3))
    def hullwet(d,n,a,dark=.55):
        d=d*(1-(1-dark)*wet)[...,None]; d=d*(1-.3*salt[...,None])+L([.62,.62,.58])*.3*salt[...,None]
        a=a.copy();a[...,1]=a[...,1]*(1-wet)+(.12+.25*a[...,1])*wet; return d,soften(n,wet*.25),a
    d,n,a=[fill(img('dark_wooden_planks',k),H,W,MH,MW,2) for k in('diff','nor','arm')]
    d=(grey(d)*.8+d*.2)*L([.30,.28,.265]);a[...,1]=.45+.3*a[...,1];a[...,2]=0
    d+=(streak*.02)[...,None]; save('tar',*hullwet(d,n,a,.6))
    P=[turn(img('distressed_painted_planks',k),k=='nor') for k in('diff','nor','arm')]
    def paint(col,h,w,mh,mw,grime):
        d,n,a=[fill(t,h,w,mh,mw,1.6) for t in P]
        raw=step(.05,.16,d[...,0]-d[...,2])[...,None]; lum=grey(d)/.55
        d=(L(col)*lum)*(1-raw)+d*L([.62,.55,.5])*raw
        g=grime[...,None]; d=d*(1-.5*g)+L([.10,.075,.05])*.5*g; a[...,2]=0; return d,n,a
    g=np.clip(streak*.75+step(.5,.75,noise(H,W,5,24))*.5,0,1)
    save('ochre',*hullwet(*paint([.66,.40,.13],H,W,MH,MW,g),.62))
    # copper sheets 1.2 x 0.36 m with nails, going green
    yy=(TOP-y)/.36;row=np.floor(yy);xx=((np.arange(W)+.5)/W*MW)[None]/1.2+.5*(row%2);fy,fx=yy%1,xx%1
    edge=np.minimum(np.minimum(fy,1-fy)*.36,np.minimum(fx,1-fx)*1.2); seam=np.exp(-(edge/.006)**2)
    tone=rng.random((40,64))[row.astype(int)%40,np.floor(xx).astype(int)%64]
    gr=np.clip(step(.42,.62,noise(H,W,10,40,5)+.25*(tone-.5)+.25*seam),0,1)
    d=(L([.50,.27,.17])*(.65+.6*tone[...,None]))*(1-gr[...,None])+L([.24,.44,.38])*(.8+.4*noise(H,W,60,240))[...,None]*gr[...,None]; d*=(1-.6*seam)[...,None]
    a=np.stack([1-.4*seam,.32+.45*gr,1-gr*.85],-1); h=-seam*1.0+noise(H,W,20,90)*3+tone*.6
    save('copper',*hullwet(d,bump(gaussian_filter(h,.7),1.2),a,.7))
    h=4096;gr=np.clip(step(.52,.72,noise(h,h,3,30,4))*.7+step(.5,.7,noise(h,h,3,3))*.5,0,1)
    save('lining',*paint([.70,.63,.49],h,h,4.8,4.8,gr))
    simple('oak','fine_grained_wood',2048,.6,[1.5,1.25,1.0],(.1,.9),tile=1.2)
    simple('pine','rough_wood',2048,.5,[1.35,1.0,.68],(.15,.7),tile=1)
    r=img('rusty_metal_02','diff');rm=step(.12,.45,r[...,0]-r[...,2]);nn=noise(2048,2048,40,40)
    save('iron',L([.045,.043,.042])*(.7+.6*nn[...,None])*(1-.7*rm[...,None])+L([.23,.10,.045])*.7*rm[...,None],img('rusty_metal_02','nor'),np.stack([np.ones_like(rm),.38+.4*rm,.9-.8*rm],-1))
    # rope: 0.12 m along, once around
    N=512;q=(np.arange(N)+.5)/N; tw=((q[None]*3+q[:,None]*2)%1); hh=np.abs(np.sin(tw*np.pi)); fib=noise(N,N,60,60,2)
    d=L([.36,.28,.18])*(.35+.75*hh+.25*(fib-.5))[...,None]; save('rope',d,bump(hh*22+fib*3,1),np.stack([.4+.6*hh,np.full_like(hh,.92),hh*0],-1))
    save('tarrope',d*L([.2,.19,.2]),textures['ropen']/255.,np.stack([.4+.6*hh,np.full_like(hh,.6),hh*0],-1))


    np.savez('tex.npz',**textures)
# sail: 2.4 m tile, four 0.6 m cloths
N=4096;c,n=[fill(img('hessian_230',k),N,N,2.4,2.4,.2687) for k in('diff','nor')]
u=((np.arange(N)+.5)/N*4%1)[None]*np.ones((N,1)); s=np.exp(-((u-.5)/.018)**2)+np.exp(-((u-.56)/.004)**2)*.5
d=L([.80,.74,.62])*(.9+.18*(grey(c)-.5))*(.93+.12*noise(N,N,3,3,5))[...,None]; d*=(1-.22*s)[...,None]
wr=noise(N,N,3,8,5); a=np.stack([np.ones((N,N)),np.full((N,N),.88),np.zeros((N,N))],-1)
save('sail',d,mixn(soften(n,np.full((N,N),.55)),bump(gaussian_filter(wr,3)*70+s*2,1)),a)
# deck: 4 x 4 m
N=4096
d,n,a=[fill(img('weathered_planks',k),N,N,4,4,2) for k in('diff','nor','arm')]
d=(grey(d)*.55+d*.45)*L([1.95,1.72,1.45])*(.8+.4*noise(N,N,3,3))[...,None]
w0=noise(N,N,3,2,5)+.10*(.8-a[...,0]);q=np.quantile(w0[::8,::8],[.5,.8,.86,.92]);damp=step(q[0],q[2],w0);wet=step(q[2],q[3],w0)
d*=(1-.35*damp-.25*wet)[...,None]
a[...,1]=np.clip(a[...,1]*1.05,0,1)*(1-.35*damp)*(1-wet)+.10*wet; a[...,2]=0
save('deck',d,soften(n,wet*.55),a)

simple('stave','weathered_planks',2048,2,[1.45,1.2,.95],(.05,1),tile=2)
r=img('rusty_metal_02','diff');rm=step(.3,.62,r[...,0]-r[...,2])*step(.4,.6,noise(2048,2048,5,5));nn=noise(2048,2048,30,30)
save('iron',L([.055,.053,.052])*(.6+.8*nn[...,None])*(1-.6*rm[...,None])+L([.20,.095,.05])*.6*rm[...,None],img('rusty_metal_02','nor'),np.stack([np.ones_like(rm),.34+.12*nn+.4*rm,.85-.7*rm],-1))
# ------------------------------------------------ geometry
raw=open('test_ship.glb','rb').read();jl=struct.unpack('<I',raw[12:16])[0];G=json.loads(raw[20:20+jl]);bin_=raw[28+jl:]
def acc(i):
    A=G['accessors'][i];V=G['bufferViews'][A['bufferView']];t=np.dtype({5126:np.float32,5123:np.uint16,5125:np.uint32}[A['componentType']]);k={'SCALAR':1,'VEC3':3}[A['type']]
    o=V.get('byteOffset',0)+A.get('byteOffset',0);st=V.get('byteStride',t.itemsize*k)
    r=np.ndarray((A['count'],k),t,bin_,o,(st,t.itemsize)).copy();return r if k>1 else r[:,0]
parts=[]  # node, material, P, N, UV, I
def smooth(P,I,limit=38):
    T=P[I].reshape(-1,3,3);fn=np.cross(T[:,1]-T[:,0],T[:,2]-T[:,0]);ar=np.linalg.norm(fn,axis=1,keepdims=True);un=fn/np.maximum(ar,1e-12)
    P2=T.reshape(-1,3);key=np.round(P2*2000).astype(np.int64);_,inv=np.unique(key,axis=0,return_inverse=True);inv=inv.ravel()
    order=np.argsort(inv);starts=np.flatnonzero(np.r_[True,np.diff(inv[order])>0]);N=np.zeros_like(P2);c=np.cos(np.radians(limit))
    for grp in np.split(order,starts[1:]):
        f=un[grp//3];w=fn[grp//3];m=(f@f.T)>c;N[grp]=m@w
    return P2,N/np.maximum(np.linalg.norm(N,axis=1,keepdims=True),1e-12)
names=[m['name'] for m in G['materials']]
SIZE=dict(planks=4,oak=1.2,pine=1,lining=4.8)
for nd in G['nodes']:
    if nd['name']=='masts': continue
    for pr in G['meshes'][nd['mesh']]['primitives']:
        P=acc(pr['attributes']['POSITION']);I=acc(pr['indices']) if 'indices' in pr else np.arange(len(P));m=names[pr['material']]
        P,Nn=smooth(P,I.astype(int));tri=P.reshape(-1,3,3);fn=np.abs(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]));ax=np.repeat(fn.argmax(1),3)
        x,yv,z=P.T
        if m in('copper','black','ochre'): uv=np.stack([(z+15)/30,(TOP-yv)/MH],1)
        else:
            s=SIZE[m]; # planks run fore and aft
            uv=np.where((ax==1)[:,None],np.stack([x,z],1),np.where((ax==0)[:,None],np.stack([z,-yv],1),np.stack([x,-yv],1)))/s
            if m=='oak': uv=np.where((ax==1)[:,None],np.stack([x,z],1),np.stack([yv,z+x],1))/s
        parts.append((nd['name'],dict(black='tar',planks='deck').get(m,m),P,Nn,uv,np.arange(len(P))))
def tube(node,mat,pts,rad,sides=8,size=(1,1),caps=False):
    pts=np.asarray(pts,float);rad=np.broadcast_to(rad,len(pts));t=np.gradient(pts,axis=0);t/=np.linalg.norm(t,axis=1,keepdims=True)
    up=np.array([0,0,1.]) if abs(t[0][2])<.9 else np.array([1.,0,0]);a=np.cross(t,up);a/=np.linalg.norm(a,axis=1,keepdims=True);b=np.cross(t,a)
    ang=np.linspace(0,2*np.pi,sides+1);ring=np.cos(ang)[None,:,None]*a[:,None]+np.sin(ang)[None,:,None]*b[:,None]
    P=(pts[:,None]+ring*rad[:,None,None]).reshape(-1,3);N=ring.reshape(-1,3);l=np.r_[0,np.cumsum(np.linalg.norm(np.diff(pts,axis=0),axis=1))]
    uv=np.stack([np.tile(ang/2/np.pi*size[0],len(pts)),np.repeat(l/size[1],sides+1)],1);I=[]
    for i in range(len(pts)-1):
        for j in range(sides):
            q=i*(sides+1)+j;I+=[q,q+sides+1,q+1,q+1,q+sides+1,q+sides+2]
    I=np.array(I);f=P[I[:3]]; 
    if np.dot(np.cross(f[1]-f[0],f[2]-f[0]),N[0])<0:I=I.reshape(-1,3)[:,::-1].ravel()
    if caps or (sides>=18):
        for e,sg in((0,-1),(len(pts)-1,1)):
            q=len(P);c=P[e*(sides+1):(e+1)*(sides+1)];P=np.r_[P,c,[pts[e]]];nn=t[e]*sg;N=np.r_[N,np.tile(nn,(sides+2,1))]
            uv=np.r_[uv,np.c_[np.cos(ang),np.sin(ang)]*rad[e]/.6,[[0,0]]]
            for k in range(sides):
                f=[q+k,q+k+1,q+sides+1]
                if np.dot(np.cross(P[f[1]]-P[f[0]],P[f[2]]-P[f[0]]),nn)<0:f=f[::-1]
                I=np.r_[I,f]
    parts.append((node,mat,P,N,uv,I))
def rope(a,b,r=.018,sag=.0,mat='rope',n=10):
    a,b=np.array(a,float),np.array(b,float);s=np.linspace(0,1,n)[:,None];p=a+(b-a)*s;p[:,1]-=sag*4*(s*(1-s))[:,0];tube('rigging',mat,p,r,6,(1,.12))
_t=acc(G['meshes'][0]['primitives'][2]['attributes']['POSITION']);_z=np.unique(np.round(_t[:,2],2))
_b=np.array([[_t[np.abs(_t[:,2]-q)<.011][:,0].max(),_t[np.abs(_t[:,2]-q)<.011][:,1].max()] for q in _z])
def side(z): return np.interp(z,_z,_b[:,0]),np.interp(z,_z,_b[:,1])  # half beam and height at the rail
M=[(-7.0,18.5),(3.5,19.0)]
for z,top in M:
    ys=np.linspace(-2.2,top,30);tube('spars','pine',np.stack([ys*0,ys,z+ys*.03],1),np.interp(ys,[-2.2,3,top],[.23,.23,.09]),28,(1.4,1))
    for y0 in(3.0,11.0,11.5): tube('spars','iron',[[0,y0,z+y0*.03],[0,y0+.12,z+y0*.03]],[.27 if y0<5 else .2]*2,28)
    for sgn in(-1,1):
        foot=[];head=np.array([sgn*.12,11.3,z+.34])
        for k in range(5):
            zz=z+.15+k*.55;bx,by=side(zz);f=np.array([sgn*(bx+.1),by-.05,zz]);foot.append(f);rope(f,head+[0,0,(k-2)*.03],.022,0,'tarrope')
            tube('spars','iron',[f-[0,.9,0]-[sgn*.05,0,0],f],[.02,.02],6)
        for yy in np.arange(3.35,10.4,.38):
            q=[f+(head-f)*((yy-f[1])/(head[1]-f[1])) for f in foot]
            for i in range(4): rope(q[i],q[i+1],.010,.02,'tarrope',4)
        bx,by=side(z+3.6);rope([sgn*bx,by,z+3.6],[0,top-.6,z+.55],.016,0,'tarrope')
    if z<0: rope([0,top-.5,z+.5],[0,18.2,4.0],.014,.25,'tarrope')
bow=np.array([0,2.7,-14.3]);tip=np.array([0,5.0,-21.]);s=np.linspace(0,1,14)[:,None];tube('spars','pine',bow+(tip-bow)*s,np.interp(s[:,0],[0,1],[.2,.09]),20,(1.2,1))
rope(tip-[0,.1,-.1],[0,.0,-15.0],.022,0,'tarrope')
def sail(corners,belly,nu=48,nv=48,scal=.0):
    a,b,c,d=[np.array(k,float) for k in corners];u,v=np.meshgrid(np.linspace(0,1,nu),np.linspace(0,1,nv));U,V=u[...,None],v[...,None]
    P=(a*(1-U)+b*U)*(1-V)+(d*(1-U)+c*U)*V
    w=(np.sin(np.pi*u**.75)*np.sin(np.pi*np.clip(v*.9+.06,0,1))**.7)*belly; fold=.05*np.sin(u*34+v*9)*np.exp(-v*7)+.035*np.sin(v*40-u*13)*np.exp(-u*6)
    P[...,0]+=w+fold*np.minimum(1,belly)
    gu=np.gradient(P,axis=1);gv=np.gradient(P,axis=0);N=np.cross(gu,gv);N/=np.linalg.norm(N,axis=-1,keepdims=True)+1e-9
    uv=np.stack([P[...,2],-P[...,1]],-1).reshape(-1,2)/2.4;I=[]
    for j in range(nv-1):
        for i in range(nu-1):
            q=j*nu+i;I+=[q,q+1,q+nu,q+1,q+nu+1,q+nu]
    parts.append(('sails','sail',P.reshape(-1,3),N.reshape(-1,3),uv,np.array(I)));e=P
    for path in(e[0],e[-1],e[:,0],e[:,-1]): 
        if np.linalg.norm(path[0]-path[-1])>.5: tube('rigging','rope',path[::2],.02,6,(1,.12))
def gaffsail(z,boom,gh,ang,peak):
    X=lambda l,y:np.array([np.sin(ang)*l,y,z+y*.03+.3+np.cos(ang)*l])
    lo0,lo1,hi1,hi0=X(0,3.9),X(boom,4.3),X(boom*.62,peak),X(0,gh)
    sail([lo0,lo1,hi1,hi0],.85); tube('spars','pine',[lo0-[0,.16,0],lo1-[0,.16,0]+[np.sin(ang)*.4,0,.4]],[.12,.08],18,(1,1));tube('spars','pine',[hi0+[0,.1,0],hi1+[0,.13,0]],[.1,.07],18,(1,1))
    rope(hi1+[0,.1,0],[0,17.5,z+.55],.014);rope(lo1,[lo1[0]*.3,1.9,lo1[2]-.4],.018,.1);rope((hi0+hi1)/2,[0,16.5,z+.55],.012)
    return lo1
gaffsail(-7,8.2,11.0,.30,14.2);gaffsail(3.5,10.2,11.2,.24,15.0)
fore=np.array([0,16.5,-6.55]);k=tip-[0,-.1,-.3]
def jib(tack,head,clew): sail([tack,clew,head+[0.02,0,.05],head],.75,40,60);rope(tack,head,.018,0,'tarrope')
jib(k,fore,np.array([1.6,4.9,-10.2])); jib(np.array([0,3.3,-15.4]),np.array([0,12.,-6.75]),np.array([1.2,4.0,-8.3]))
rope([1.6,4.9,-10.2],[3.2,2.8,-7.5],.016,.1);rope([1.2,4.0,-8.3],[3.0,2.8,-5.5],.016,.08)
def lathe(mat,prof,place,sides=32,size=(1,1)):
    R,t=place;ang=np.linspace(0,2*np.pi,sides+1);c=np.stack([np.cos(ang),np.sin(ang)],1);P=[];N=[];U=[];I=[];l=0
    for (z0,r0),(z1,r1) in zip(prof[:-1],prof[1:]):
        d=np.hypot(z1-z0,r1-r0); nr,nz=(z1-z0)/d,-(r1-r0)/d; q=sum(map(len,P))
        for z,r,v in((z0,r0,l),(z1,r1,l+d)):
            P.append(np.c_[c*r,np.full(sides+1,z)]);N.append(np.c_[c*nr,np.full(sides+1,nz)]);U.append(np.c_[ang/2/np.pi*size[0],np.full(sides+1,v/size[1])])
        l+=d
        for k in range(sides): a=q+k;b=a+sides+1;I+=[a,a+1,b,a+1,b+1,b]
    P=np.concatenate(P)@R.T+t;N=np.concatenate(N)@R.T;I=np.array(I)
    parts.append(('guns' if mat=='iron' else 'props',mat,P,N,np.concatenate(U),I))
def box(mat,c,h,R,t,size=1.2):
    P=[];N=[];U=[];I=[]
    for ax in range(3):
        for s in(1,-1):
            nn=np.zeros(3);nn[ax]=s;a=np.zeros(3);a[(ax+1)%3]=1;b=np.zeros(3);b[(ax+2)%3]=s;q=len(P)
            for i,j in((-1,-1),(1,-1),(1,1),(-1,1)):
                p=(nn+i*a+j*b)*h+c;P.append(R@p+t);N.append(R@nn);U.append([p[(ax+1)%3]/size,p[(ax+2)%3]/size])
            I+=[q,q+1,q+2,q,q+2,q+3]
    parts.append(('guns',mat,np.array(P),np.array(N),np.array(U),np.array(I)))
barrel=[(-1.25,0),(-1.25,.045),(-1.17,.06),(-1.12,.03),(-1.05,.05),(-1.04,.19),(-.98,.2),(-.96,.18),(-.5,.165),(-.48,.18),(-.44,.18),(-.42,.155),(.2,.14),(.21,.155),(.25,.155),(.26,.13),(.95,.105),(1.0,.125),(1.05,.13),(1.1,.11),(1.1,.055),(.8,.05)]
import re
socks=[tuple(map(float,m)) for m in re.findall(r'name: "cannon[^"]*", pose: \(position: \(([-\d.e]+), ([-\d.e]+), ([-\d.e]+)\)',open('test_ship.model.ron').read())]
print('gun places',socks)
for x,yv,z in socks:
    s=np.sign(x) or 1; dirv=np.array([s,0,0.]);R=np.stack([np.array([0,0,-s]),np.array([0,1.,0]),dirv],1)
    if np.linalg.det(R)<0:R[:,0]*=-1
    bx,_=side(z);t=np.array([s*(bx-.62),yv+.06,z]);lathe('iron',barrel,(R,t))
    for q in(-.2,.2): box('oak',np.array([q,-.17,-.35]),np.array([.05,.17,.6]),R,t)
    box('oak',np.array([0,-.3,-.35]),np.array([.2,.03,.55]),R,t)
    for q in(-.29,.29):
        for w in(-.75,.05):
            w0=len(parts);tube('guns','oak',[[q-.05,-.33,w],[q+.05,-.33,w]],[.1,.1],20);nd,m,P,N,uv,I=parts[w0];parts[w0]=(nd,m,P@R.T+t,N@R.T,uv,I)
def coil(x,z,r=.3,turns=5,y0=None):
    y0=y0 or 1.72;s=np.linspace(0,1,turns*3*28);lay=np.floor(s*3);f=s*3-lay;rr=r-(np.where(lay%2==0,f,1-f))*r*.62;a=s*turns*3*2*np.pi
    tube('props','rope',np.stack([x+rr*np.cos(a),y0+.02+lay*.032+.006*np.sin(a*3),z+rr*np.sin(a)],1),.017,6,(1,.12))
for x,z in((1.0,4.6),(-.9,2.6),(1.5,-6.),(-1.4,-5.2),(2.4,7.6),(.55,6.4)): coil(x,z,.24+.1*rng.random())
stave=[(0,0),(0,.24),(.03,.25),(.45,.31),(.87,.25),(.9,.24),(.88,.22),(.86,0)]
up=np.stack([[1,0,0],[0,0,-1.],[0,1,0]],1)
if np.linalg.det(up)<0: up[:,0]*=-1
for x,z in((-1.9,5.3),(-2.35,4.6),(-1.75,4.55),(2.1,-1.5)):
    lathe('stave',stave,(up,np.array([x,1.66,z])),28,(1,2))
    for h,r in((.1,.272),(.27,.302),(.63,.302),(.8,.272)): lathe('iron',[(h,r-.01),(h,r),(h+.045,r+.003),(h+.045,r-.01)],(up,np.array([x,1.66,z])),28)

# ------------------------------------------------ write
for p in parts: assert np.isfinite(p[2]).all() and np.isfinite(p[3]).all(),(p[0],p[1])
B=bytearray();V=[];A=[]
def view(b,t=None):
    while len(B)%4:B.append(0)
    V.append(dict(buffer=0,byteOffset=len(B),byteLength=len(b),**({'target':t} if t else {})));B.extend(b);return len(V)-1
def retint(k,tint,sat):
    t=textures[k+'c'].astype(np.float32);g=t.mean(-1,keepdims=True);textures[k+'c']=np.clip((g*(1-sat)+t*sat)*L(tint),0,255).astype(np.uint8)
retint('oak',[.62,.62,.64],.7);retint('pine',[.92,.98,1.12],.62)
mats=sorted({p[1] for p in parts});ims=[];mj=[]
import io
for m in mats:
    ids=[]
    for k in'cnm':
        o=io.BytesIO();Image.fromarray(textures[m+k]).save(o,'PNG',compress_level=0);ims.append(dict(bufferView=view(o.getvalue()),mimeType='image/png',name=m+k));ids.append(len(ims)-1)
    mj.append(dict(name=m,pbrMetallicRoughness=dict(baseColorTexture=dict(index=ids[0]),metallicRoughnessTexture=dict(index=ids[2]),metallicFactor=1,roughnessFactor=1),normalTexture=dict(index=ids[1]),occlusionTexture=dict(index=ids[2]),doubleSided=m=='sail'))
nodes={}
for nd,m,P,N,uv,I in parts: nodes.setdefault((nd,m),[]).append((P,N,uv,I))
meshes={}
for(nd,m),ps in nodes.items():
    o=0;Ps=[];Ns=[];Us=[];Is=[]
    for P,N,uv,I in ps:Ps.append(P);Ns.append(N);Us.append(uv);Is.append(I+o);o+=len(P)
    P,N,U,I=[np.concatenate(q) for q in(Ps,Ns,Us,Is)];a=len(A)
    A.append(dict(bufferView=view(P.astype('<f4').tobytes(),34962),componentType=5126,count=len(P),type='VEC3',min=P.astype('f4').min(0).tolist(),max=P.astype('f4').max(0).tolist()))
    A.append(dict(bufferView=view(N.astype('<f4').tobytes(),34962),componentType=5126,count=len(P),type='VEC3'));A.append(dict(bufferView=view(U.astype('<f4').tobytes(),34962),componentType=5126,count=len(P),type='VEC2'))
    A.append(dict(bufferView=view(I.astype('<u4').tobytes(),34963),componentType=5125,count=len(I),type='SCALAR'))
    meshes.setdefault(nd,[]).append(dict(attributes=dict(POSITION=a,NORMAL=a+1,TEXCOORD_0=a+2),indices=a+3,material=mats.index(m)))
J=dict(asset=dict(version='2.0'),scene=0,scenes=[dict(nodes=list(range(len(meshes))))],nodes=[dict(name=n,mesh=i) for i,n in enumerate(meshes)],meshes=[dict(name=n,primitives=p) for n,p in meshes.items()],accessors=A,images=ims,samplers=[dict(magFilter=9729,minFilter=9987,wrapS=10497,wrapT=10497)],textures=[dict(source=i,sampler=0) for i in range(len(ims))],materials=mj)
while len(B)%4:B.append(0)
J.update(bufferViews=V,buffers=[dict(byteLength=len(B))]);j=json.dumps(J).encode();j+=b' '*(-len(j)%4)
open('after/test_ship.glb','wb').write(b'glTF'+struct.pack('<II',2,28+len(j)+len(B))+struct.pack('<I4s',len(j),b'JSON')+j+struct.pack('<I4s',len(B),b'BIN\0')+B)
print('triangles',sum(len(p[5])//3 for p in parts),'MB',len(B)>>20)
