import sys; sys.path.insert(0,sys.argv[1])
from man import *
g=G(MAN); walk=g.clip('walk'); L=1.15*1.1/2
for name,rise,run in(('easy',.17,.29),('ship',.2,.28)):
    R=np.array([[float(x) for x in l.strip().split(',')[3:6]] for l in open(sys.argv[2]) if l.startswith('CSV,'+name)])
    x,y,d=R.T; top=lambda q:rise*(np.clip(np.floor((q+1)/run)-8,0,10)-np.clip(np.floor((q+1)/run)-24,0,10))
    up=(x>8*run-1)&(x<18*run-1); dn=(x>24*run-1)&(x<34*run-1)
    dy=np.diff(y); dx=np.diff(x)
    print(name,'up: biggest rise in one step %.1f cm, biggest forward %.1f cm; steps with >5cm: %d; speed %.2f'%(dy.max()*100,dx.max()*100,(dy>.05).sum(),(x[up][-1]-x[up][0])/((up.sum()-1)/60)))
    print('   down: biggest drop in one step %.1f cm'%(-dy.min()*100))
    for tag,m in(('up',up),('down',dn)):
        idx=np.where(m)[0]; err=[];sl=[];prev={}
        for i in idx:
            ph=(d[i]/L*.5)%1; W=g.pose(walk,ph*1.1)
            for s,o in(('l',0),('r',.5)):
                p=(ph+o)%1
                if .07<p<.36:
                    b=W[g.name['ball_'+s]][:3,3]; bx=x[i]-b[2]; err.append(y[i]-top(bx))
                    k=(s,int((d[i]/L*.5)+o)); 
                    prev.setdefault(k,[]).append((bx,y[i]))
        err=np.array(err)*100
        sl=[np.ptp(np.array(v)[:,0])*100 for v in prev.values() if len(v)>4]; hv=[np.ptp(np.array(v)[:,1])*100 for v in prev.values() if len(v)>4]
        print('  ',tag,'flat foot height over its tread cm: min %.0f max %.0f; share within 1 cm %.0f%%; foot moves while flat: along %.0f cm, up %.0f cm (worst)'%(err.min(),err.max(),(abs(err)<1).mean()*100,max(sl),max(hv)))
