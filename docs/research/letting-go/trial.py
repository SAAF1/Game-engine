import numpy as np, sys
# how a load is held: (greatest moment, work-give) as M=F*L*m, stored=F^2 L^3/(2 k E I)
WAY={'middle':(1/4,48.),'spread':(1/8,120.),'end':(1.,3.)}
def read():
    for l in open('things.txt'):
        if l[0]=='#' or '|' not in l: continue
        c=[x.strip() for x in l.split('|')]; a,b=map(float,c[1].split())
        a/=1e3;b/=1e3
        if b: A,I,h=a*b,a*b**3/12,b/2
        else: A,I,h=np.pi*a*a/4,np.pi*a**4/64,a/2
        yield dict(n=c[0],A=A,I=I,h=h,L=float(c[2]),way=c[3],E=float(c[4])*1e9,r=float(c[5]),S=float(c[6])*1e6,G=float(c[7]),limp=c[9]=='yes',x=float(c[10]))
def rule(t,f=1.):                     # as written in rule 10
    s=t['S']*f; V=t['A']*t['L']
    return s/np.sqrt(t['E']*t['r']), s*s/2/t['E']*V/(1 if t['way']=='pulled' else 9)
def better(t,f=1.):                   # half the load times the give; bent ends move at gyration/half depth
    s=t['S']*min(f,1); v=s/np.sqrt(t['E']*t['r'])
    if t['way']=='pulled': F=s*t['A']; g=F*t['L']/t['E']/t['A']; return v,F*g/2,g
    m,k=WAY[t['way']]; F=s*t['I']/t['h']/t['L']/m; EI=t['E']*t['I']
    g=F*t['L']**3/k/EI
    return v*np.sqrt(t['I']/t['A'])/t['h'],F*g/2,g
def fine(t,f=1.,n=160):               # springs and masses, no use of either formula
    L,E,A,I=t['L'],t['E'],t['A'],t['I']; d=L/n; x=np.arange(n+1)*d
    m=np.full(n+1,t['r']*A*d); m[0]/=2; m[-1]/=2
    cut=min(max(int(round(t['x']*n)),1),n-2)
    if t['way']=='pulled':
        k=E*A/d; u=x*(t['S']*f/E)      # strained evenly, both ends held
        w=2*np.sqrt(k/m[1]); held=[0,n]
        on=np.ones(n); on[cut]=0
        def force(u):
            q=k*np.diff(u)*on
            if t['limp']: q=np.maximum(q,0)
            F=np.zeros(n+1); F[:-1]+=q; F[1:]-=q
            return F,(q*q).sum()/2/k
        U0=E*A*(t['S']*f/E)**2/2*L; T=L*max(t['x'],1-t['x'])/np.sqrt(E/t['r'])
        early=.6*T; T*=2.2
    else:
        kb=E*I/d**3; D=np.zeros((n-1,n+1))
        for i in range(n-1): D[i,i:i+3]=1,-2,1
        K=kb*D.T@D; P=np.zeros(n+1); way=t['way']
        if way=='middle': P[n//2]=1
        elif way=='end': P[n]=1
        else: P[:]=1/n; P[0]=P[-1]=.5/n
        held=[0,1] if way=='end' else [0,n]
        free=[i for i in range(n+1) if i not in held]
        u=np.zeros(n+1); u[free]=np.linalg.solve(K[np.ix_(free,free)],P[free])
        M=np.abs(kb*d*(D@u)).max()     # moment for a load of 1
        u*=t['S']*f*I/t['h']/M
        # the cut lies between node cut and cut+1
        on=np.ones(n-1); on[cut-1]=on[cut]=0
        if way=='end': on[:]=1; on[:cut+1]=0
        U0=kb*((D@u)**2).sum()/2; w=4*np.sqrt(E*I/t['r']/A)/d**2
        aa=np.sqrt(E*I/t['r']/A); T=(L*max(t['x'],1-t['x']))**2/aa; early=.04*T; T*=1.2
        def force(u):
            c=(u[:-2]-2*u[1:-1]+u[2:])*on*kb; F=np.zeros(n+1)
            F[:-2]-=c; F[1:-1]+=2*c; F[2:]-=c
            return F,(c*c).sum()/2/kb
    dt=.5/w; v=np.zeros(n+1); steps=int(T/dt); tr=np.zeros((steps,4)); im=1/m; im[held]=0
    tip=cut if t['way']!='end' else cut+1
    if t['way']=='pulled': tip=cut
    u0=u.copy(); side=(np.arange(n+1)>=tip) if t['way']=='end' else (np.arange(n+1)<=cut)
    F,U=force(u); rigid=0;Ub=U
    for s in range(steps):
        v+=dt*F*im; u=u+dt*v; F,U=force(u)
        ke=(m*v*v).sum()/2
        ms,xs,vs=m[side],x[side],v[side]
        if t['way']=='pulled': rg=0
        elif t['way']=='end':
            xc=(ms*xs).sum()/ms.sum(); vc=(ms*vs).sum()/ms.sum(); J=(ms*(xs-xc)**2).sum()
            rg=ms.sum()*vc*vc/2+((ms*(xs-xc)*vs).sum())**2/2/J
        else: rg=2*((ms*xs*vs).sum())**2/2/(ms*xs*xs).sum()
        tr[s]=abs(v[tip]),ke,U,rg
    e=int(early/dt); a0=max(e//3,1)
    return dict(v=tr[a0:e,0].mean(),vmax=tr[:,0].max(),U=U0,kemax=tr[:,1].max(),emax=(tr[:,1]+tr[:,2]).max(),rigid=tr[:,3].mean(),t=T,give=abs(u0).max())
if __name__=='__main__':
    print(f"{'thing':14}{'rule v':>8}{'fixed v':>8}{'fine v':>8}{'peak':>7} |{'rule J':>9}{'half F*give':>12}{'fine J':>9}{'E out/in':>9}{'rigid':>7}{'tear J':>8} |{'give mm':>8}{'v*1/60 mm':>10}{'load N':>9}")
    for t in read():
        v,U=rule(t); v2,U2,g=better(t); r=fine(t)
        F=2*U2/g
        print(f"{t['n']:14}{v:8.2f}{v2:8.2f}{r['v']:8.2f}{r['vmax']:7.2f} |{U:9.3g}{U2:12.3g}{r['U']:9.3g}{r['emax']/r['U']:9.3f}{r['rigid']/r['U']:7.3f}{t['G']*t['A']:8.3g} |{r['give']*1e3:8.1f}{v2/60*1e3:10.0f}{F:9.0f}")
    print('\nload at the moment as a share of the strength: fine v / full-strength v, fine J / full J')
    for t in read():
        if t['n'] in('hemp_rope','beam_on_posts','branch'):
            b=fine(t); print(t['n'],[(f,round(fine(t,f)['v']/b['v'],3),round(fine(t,f)['U']/b['U'],3)) for f in(0,.25,.5)])
