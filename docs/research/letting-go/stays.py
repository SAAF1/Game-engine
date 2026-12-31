# the load goes, the thing stays: fine model of a mast/bow limb/branch (held at one end, or on two posts) against ONE damped swing
import numpy as np
def fine(E,I,A,r,L,way,F,n=120):
    d=L/n;m=np.full(n+1,r*A*d);m[-1]/=2;B=np.zeros((n-1,n+1))
    for i in range(n-1):B[i,i:i+3]=1,-2,1
    K=E*I/d**3*B.T@B
    f=np.arange(2,n+1) if way=='end' else np.arange(1,n); at=n if way=='end' else n//2
    s=1/np.sqrt(m[f]);P=np.zeros(n+1);P[at]=F
    u=np.linalg.solve(K[np.ix_(f,f)],P[f]);w2,Q=np.linalg.eigh(K[np.ix_(f,f)]*s[:,None]*s)
    q=Q.T@(u/s);j=list(f).index(at);return np.sqrt(w2),Q[j]*s[j]*q,u[j]
rows=[('mast loses its stay','end',11e9,.4,700,20,15000),('branch, climber lets go','end',8e9,.08,900,3,300),('bow limb','end',14e9,.02,700,.8,60),('plank, crate falls off','middle',11e9,(.25,.04),700,3,800),('steel crane arm','end',200e9,(.1,.3),4000,12,50000)]
for n,way,E,b,r,L,F in rows:
    A,I=(np.pi*b*b/4,np.pi*b**4/64) if not isinstance(b,tuple) else(b[0]*b[1],b[0]*b[1]**3/12)
    w,a,g=fine(E,I,A,r,L,way,F); k=F/g; part=.25 if way=='end' else .5
    W=np.sqrt(k/(part*r*A*L)); T=np.linspace(0,3*2*np.pi/w[0],3000);loss=.03
    y=(a*np.cos(np.outer(T,w))*np.exp(-loss*np.outer(T,w))).sum(1);z=g*np.cos(W*T)*np.exp(-loss*W*T)
    print(f"{n:26} give {g*100:6.1f} cm, {w[0]/2/np.pi:5.1f} Hz, one swing says {W/2/np.pi:5.1f} Hz; end speed peak {abs(np.gradient(y,T))[5:].max():5.1f} m/s, one swing {g*W:5.1f}; worst gap over 1st swing {abs(y-z)[:1000].max()/g*100:.0f}% of give")
