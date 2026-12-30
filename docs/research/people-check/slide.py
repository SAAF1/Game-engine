import sys; sys.path.insert(0,sys.argv[1])
from man import *
g=G(MAN); W=g.pose(None,0)
f=W[g.name['ball_l']][:3,3]-W[g.name['foot_l']][:3,3]; print('rest foot dir',f.round(3))
walk=g.clip('walk'); STEP=.55; L=1.15*1.1/2
sk=g.skin('body_LOD0'); P=sk[0]; print('body verts',len(P))
W0=g.pose(walk,0); v=g.deform(sk,W0); print('bounds',v.min(0).round(3),v.max(0).round(3))
top=g.deform(g.skin('face_LOD0'),g.pose(None,0)); print('height of head skin',top[:,1].max())
fwd=np.array([0,0,-1.]) if abs(f[2])>abs(f[0]) else np.array([np.sign(f[0]),0,0]); print('fwd',fwd)
jn=[g.N[k]['name'] for k in sk[3]]
N=660 # samples per loop
T=np.arange(N+1)/N*1.1
V=[];JP=[]
for t in T:
    W=g.pose(walk,t); V.append(g.deform(sk,W)+fwd*(t/STEP*L)); JP.append({n:W[g.name[n]][:3,3]+fwd*(t/STEP*L) for n in('foot_l','ball_l','foot_r','ball_r','calf_l','thigh_l')})
V=np.array(V)
np.save(sys.argv[1]+'/../walkV.npy',V[::10].astype('f4'))
for s in 'lr':
    ids=[i for i,n in enumerate(jn) if n in(f'foot_{s}',f'ball_{s}')]
    own=(np.isin(sk[1],ids)*sk[2]).sum(1)>.6
    F=V[:,own]; low=F[:,:,1].min(1)
    print(s,'n',own.sum(),'lowest sole point over loop: min %.1f mm'%(low.min()*1000),'max %.1f'%(low.max()*1000))
    # stance: phase for this foot
    ph=((T/1.1)+(0 if s=='l' else .5))%1
    for a,b in((0,.07),(.07,.36),(.36,.62),(.62,1)):
        m=(ph>=a)&(ph<b); print('   phase %.2f-%.2f lowest %.1f..%.1f mm'%(a,b,low[m].min()*1000,low[m].max()*1000))
    # contact travel of every sole vertex while under 5 mm / 10 mm
    for h in(.003,.005,.01):
        worst=0;tot=0
        for k in range(F.shape[1]):
            c=F[:,k,1]<h
            if c.all() or not c.any(): continue
            r=np.where(~c)[0][0]; idx=np.r_[r:N,0:r] # rotate loop
            cc=c[idx]; X=F[idx,k][:, [0,2]].copy()
            # unroll the loop shift
            sh=np.where(idx<r,2*L,0)[:,None]*fwd[[0,2]]; X=X+sh
            ed=np.diff(np.r_[0,cc.astype(int),0]); st=np.where(ed==1)[0]; en=np.where(ed==-1)[0]
            for a,b in zip(st,en):
                q=X[a:b]; d=np.linalg.norm(q-q[0],axis=1).max(); worst=max(worst,d); tot+=1
        print('   point under %d mm: greatest travel while down %.1f mm (%d contacts)'%(h*1000,worst*1000,tot))
    for n in('foot','ball'):
        X=np.array([q[f'{n}_{s}'] for q in JP]); m=(ph>=.07)&(ph<=.36)
        o=np.where(ph<.0008)[0]
        # unwrap for right foot not needed (0.5..0.86 of loop)
        q=X[m]; print('   joint',n,'flat time: forward spread %.1f mm, side %.1f, up %.1f'%(np.ptp(q@fwd)*1000,np.ptp(q[:,0] if fwd[0]==0 else q[:,2])*1000,np.ptp(q[:,1])*1000))
