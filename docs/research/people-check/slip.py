import sys; sys.path.insert(0,sys.argv[1])
from man import *
g=G(MAN); walk=g.clip('walk'); stand=g.clip('stand'); STEP=.55; L=1.15*1.1/2; fwd=np.array([0,0,-1.])
sk=g.skin('body_LOD0'); jn=[g.N[k]['name'] for k in sk[3]]
fine=660
def sole(s): 
    ids=[i for i,n in enumerate(jn) if n in(f'foot_{s}',f'ball_{s}')]
    k=(np.isin(sk[1],ids)*sk[2]).sum(1)>.6; return tuple(a[k] for a in sk[:3])+sk[3:]
for s in 'lr':
    S=sole(s); T=np.arange(fine+1)/fine*1.1; V=[]
    for t in T:
        tt=(t+(0 if s=='l' else .55))%1.1
        V.append(g.deform(S,g.pose(walk,tt))+fwd*(t/STEP*L))   # begins with this foot's strike
    V=np.array(V); low=V[:,:,1].argmin(1); y=V[:,:,1].min(1); ph=T/1.1
    step=np.array([np.linalg.norm((V[i+1,low[i]]-V[i,low[i]])[[0,2]]) for i in range(fine)])
    sg=np.array([(V[i+1,low[i]]-V[i,low[i]])@fwd for i in range(fine)])
    for a,b,n in((0,.07,'heel rolls down'),(.07,.36,'flat'),(.36,.62,'heel lifts'),(.62,1,'swing')):
        m=(ph[:-1]>=a)&(ph[:-1]<b); print(s,n,'slip of lowest point %.1f mm (net fwd %.1f), height %.1f..%.1f mm, below 5 mm for %.0f%% '%(step[m].sum()*1e3,sg[m].sum()*1e3,y[:-1][m].min()*1e3,y[:-1][m].max()*1e3,(y[:-1][m]<.005).mean()*100))
    m=(ph[:-1]<.62); print(s,'whole stance slip %.1f mm'%(step[m].sum()*1e3))
    m=(ph[:-1]>=.62)&(y[:-1]<.005); print(s,'swing foot skims under 5 mm over %.0f mm of ground'%(step[m].sum()*1e3))
    # flat-foot: max travel of whole-foot vertices during flat from start of flat
    m=(ph>=.07)&(ph<=.36); q=V[m]; k=q[:,:,1].max(0)<.01; print(s,'flat: all sole points max travel %.1f mm (%d)'%(np.linalg.norm((q[:,k]-q[0][k])[...,[0,2]],axis=2).max()*1e3,k.sum()))
# other clips
for c in('stand','rail','rope'):
    C=g.clip(c)
    for s in 'lr':
        S=sole(s); d=8 if c=='stand' else 10
        V=np.array([g.deform(S,g.pose(C,t)) for t in np.linspace(0,d,161)]); y=V[...,1].min(1)
        k=V[...,1].max(0)<.02
        print(c,s,'lowest %.1f..%.1f mm, slide %.1f mm'%(y.min()*1e3,y.max()*1e3,np.linalg.norm((V[:,k]-V[0][k])[...,[0,2]],axis=2).max()*1e3))
# going from walk to stand has no blend: how far feet jump
J=['foot_l','foot_r','hand_l','hand_r','head','pelvis','ball_l','ball_r']; B=g.pose(stand,0)
r={n:[] for n in J}; pl=[]
for t in np.linspace(0,1.1,45)[:-1]:
    W=g.pose(walk,t)
    for n in J: r[n].append(np.linalg.norm(W[g.name[n]][:3,3]-B[g.name[n]][:3,3]))
    # planted foot at this moment
    p='l' if (t/1.1)<.55 else 'r'; pl.append(np.linalg.norm((W[g.name['ball_'+p]]-B[g.name['ball_'+p]])[[0,2],3]))
print('walk->stand in one picture, jump cm (mean,max):',{n:(round(np.mean(v)*100,1),round(np.max(v)*100,1)) for n,v in r.items()},'planted ball mean %.1f max %.1f'%(np.mean(pl)*100,np.max(pl)*100))
# knees
for c in('stand','walk','rail','rope'):
    C=g.clip(c); lo=9;st=0
    for t in np.linspace(0,1.1 if c=='walk' else 8,120):
        W=g.pose(C,t)
        for s in 'lr':
            h,k,a,b=[W[g.name[f'{n}_{s}']][:3,3] for n in('thigh','calf','foot','ball')]
            ahead=(b-a)*[1,0,1]; ahead/=np.linalg.norm(ahead); u=(a-h)/np.linalg.norm(a-h); off=(k-h)-u*((k-h)@u); lo=min(lo,off@ahead); st=max(st,np.linalg.norm(a-h)/(np.linalg.norm(k-h)+np.linalg.norm(a-k)))
    print(c,'knee least forward %.1f cm, leg straightness max %.4f'%(lo*100,st))
