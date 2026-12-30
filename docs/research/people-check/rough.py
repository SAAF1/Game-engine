import sys; sys.path.insert(0,sys.argv[1])
from man import *
g=G(MAN); d=np.radians; L=1.15*1.1/2
SEG=[('head','neck_01','head'),('trunk','pelvis','neck_01')]+[(f'{n} {s}',a+s,b+s) for s in 'lr' for n,a,b in(('upper arm','upperarm_','lowerarm_'),('forearm','lowerarm_','hand_'),('hand','hand_','middle_01_'),('thigh','thigh_','calf_'),('shin','calf_','foot_'),('foot','foot_','ball_'))]
names=sorted({x for s in SEG for x in s[1:]}); 
R0=g.pose(None,0); rest={n:R0[g.name[n]][:3,3] for n in names}
ln=lambda a,b:np.linalg.norm(rest[b]-rest[a])
def drawn(c,t): W=g.pose(c,t); return {n:W[g.name[n]][:3,3] for n in names}
def rx(a): # swing in the walking plane: positive is ahead (-z)
    return np.array([0,-np.cos(a),-np.sin(a)])
# 1. what somebody would write from a book, knowing only 'stands' or 'walks' and the phase; the lengths are the man's own
def simple(walk,u):
    p={}; w=2*np.pi*u; drop=.03 if walk else .015
    p['pelvis']=rest['pelvis']-[0,drop,0]; p['neck_01']=rest['neck_01']-[0,drop,0]; p['head']=rest['head']-[0,drop,0]
    for s,sg,o in(('l',-1,0),('r',1,.5)):
        a=2*np.pi*(u+o)
        hip=d(5+22*np.cos(a)) if walk else 0; knee=d(8+28*(1-np.cos(a-d(240)-0))*.5*2*(1 if ((u+o)%1)>.5 else .25)) if walk else d(3)
        arm=d(-20*np.cos(a)) if walk else 0; elb=d(20 if walk else 12)
        h=rest['thigh_'+s]-[0,drop,0]; p['thigh_'+s]=h; k=h+rx(hip)*ln('thigh_'+s,'calf_'+s); p['calf_'+s]=k; f=k+rx(hip-knee)*ln('calf_'+s,'foot_'+s); p['foot_'+s]=f
        p['ball_'+s]=f+rest['ball_'+s]-rest['foot_'+s]
        sh=rest['upperarm_'+s]-[0,drop,0]; p['upperarm_'+s]=sh; side=np.array([sg*.12,0,0]); e=sh+(rx(arm)+side)*ln('upperarm_'+s,'lowerarm_'+s); p['lowerarm_'+s]=e; q=e+(rx(arm+elb)+side*.5)*ln('lowerarm_'+s,'hand_'+s); p['hand_'+s]=q; p['middle_01_'+s]=q+rx(arm+elb)*ln('hand_'+s,'middle_01_'+s)
    return p
def err(fn,c,T,N=66):
    E={s[0]:[] for s in SEG}
    for i in range(N):
        t=T*i/N; a=drawn(c,t); b=fn(i/N)
        for n,p,q in SEG: E[n].append(max(np.linalg.norm(a[p]-b[p]),np.linalg.norm(a[q]-b[q])))
    return {k:(np.mean(v)*100,np.max(v)*100) for k,v in E.items()}
C={n:(g.clip(n),1.1 if n=='walk' else 8. if n=='stand' else 10.) for n in('stand','walk','rail','rope')}
print('centre-line error, cm: mean/worst over the clip')
rows={}
for n,(c,T) in C.items(): rows[n]=err(lambda u:simple(n=='walk',u),c,T)
print('%-13s'%'by a rule'+''.join('%14s'%n for n in C))
for s in SEG: print('%-13s'%s[0]+''.join('%8.1f/%5.1f'%rows[n][s[0]] for n in C))
def table(c,T,k):
    K=[drawn(c,T*i/k) for i in range(k)]
    def f(u):
        x=u*k; i=int(x)%k; h=x-int(x); return {n:K[i][n]*(1-h)+K[(i+1)%k][n]*h for n in names}
    return f
for k in(1,4,8,16):
    r={n:err(table(c,T,k),c,T) for n,(c,T) in C.items()}
    print('stored: %2d poses per clip, worst part:'%k,{n:max((round(v[1],1),p) for p,v in r[n].items()) for n in C})
# out of step: the capsule leans with the ship, the man is drawn upright
for a in(5,15,34): print('floor tilted %d deg: head %.0f cm, chest %.0f cm, hip %.0f cm beside the leaning body'%(a,*[2*np.sin(d(a)/2)*h*100 for h in(1.62,1.25,.94)]))
# spare: how wide is the walking man against the 30 cm capsule
r={n:0 for n in names}
for i in range(66):
    a=drawn(C['walk'][0],1.1*i/66)
    for n in names: r[n]=max(r[n],np.hypot(a[n][0],a[n][2]))
print('walk: joints reach out from the middle, cm:',{n:round(v*100) for n,v in sorted(r.items(),key=lambda x:-x[1])[:6]})
