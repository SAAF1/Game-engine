# how the freed end of a bent bar really moves: exact by its own modes, no stepping; also a weight falling off while the bar stays
import numpy as np
from trial import read,WAY
def modes(t,n,keep):
    # one freed half (post at 0, cut at L/2) or the branch (cut at root, free at both ends)
    E,I,A,r,L=t['E'],t['I'],t['A'],t['r'],t['L']; l=L/2 if t['way']!='end' else L; d=l/n; x=np.arange(n+1)*d
    M=t['S']*I/t['h']                       # greatest moment, at the cut
    X=x/l
    mom={'middle':M*X,'spread':M*(1-(1-X)**2),'end':M*X}[t['way']]  # branch measured from its tip
    B=np.zeros((n-1,n+1))
    for i in range(n-1): B[i,i:i+3]=1,-2,1
    m=np.full(n+1,r*A*d); m[0]/=2; m[-1]/=2
    K=E*I/d**3*B.T@B; f=slice(1,None) if t['way']!='end' else slice(0,None)
    s=1/np.sqrt(m[f]); w2,Q=np.linalg.eigh(K[f,f]*s[:,None]*s); w=np.sqrt(np.maximum(w2,0))
    c=mom[1:-1]/E/I*d*d; u=np.linalg.lstsq(B[:,f],c,rcond=None)[0]
    q=Q.T@(u/s); return w,Q*s[:,None],q,u,mom
for t in read():
    if t['way']=='pulled': continue
    v0=t['S']/np.sqrt(t['E']*t['r']); fix=v0*np.sqrt(t['I']/t['A'])/t['h']; out=[]
    for n in(100,200,400):
        w,Phi,q,u,_=modes(t,n,0); real=w>1e-3*w.max()/n**2+1; w1=w[real].min()
        # real things lose some at each swing: 2% of critical in every mode
        r=[]
        for loss in(0,.02):
            T=np.linspace(0,2*np.pi/w1,4001); a=-Phi[-1,real]*q[real]*w[real]
            v=(a*np.sin(np.outer(T,w[real]))*np.exp(-loss*np.outer(T,w[real]))).sum(1)
            r+=[abs(v[2:40]).mean(),abs(v).max(),np.sqrt((v*v)[:2000].mean())]
        out.append(r)
    print(t['n'],f"rule {v0:.2f} half-form {fix:.2f} slowest swing {w1/2/np.pi:.1f} Hz")
    for n,r in zip((100,200,400),out): print('  n',n,'no loss: first/peak/rms',np.round(r[:3],2),' 2% loss:',np.round(r[3:],2))
