from math import *
def sph(d,rho): return rho*pi*d**3/6
def drag(v,x,m,d,Cd):
    dx=.1;s=0
    while s<x:
        M=v/340; c=Cd(M); v-=dx*.5*1.22*c*pi*d*d/4*v/m; s+=dx
    return v
import bisect
def cd(M):
    X=[0,.5,.7,.9,1,1.2,1.5,3];Y=[.47,.5,.55,.68,.78,.92,1.0,.95]
    i=min(max(bisect.bisect(X,M)-1,0),6);t=(M-X[i])/(X[i+1]-X[i]);return Y[i]+t*(Y[i+1]-Y[i])
print('ball masses .112/.115/.118 @7100-7800',[(d,round(sph(d,7150),2),round(sph(d,7800),2)) for d in(.112,.115,.118,.135,.1366)])
for lab,m,d in(('US',5.0,.112),('real112',5.3,.112),('FR',6.0,.118),('10kg',10,.137)):
  print(lab,[(v0,round(drag(v0,100,m,d,cd))) for v0 in(439,453,480,500)])
A=lambda d:pi*d*d/4
class T:
  def __init__(s,a,c): s.a=a;s.c=c
  def depth(s,m,d,v): return m/(2*A(d)*s.c)*log(1+s.c*v*v/s.a)
  def out(s,m,d,v,L):
    k=2*A(d)*s.c/m; w=(v*v+s.a/s.c)*exp(-k*L)-s.a/s.c
    return sqrt(w) if w>0 else 0
g=9.81
mats={'didion_oak':T(2085000*g,2085000*g*2e-5),
'fd_like(18MPa,.5rho... c=.2rho)':T(18e6,.2*756),'18MPa c=.5rho':T(18e6,.5*756)}
for n,t in mats.items():
  print(n,'a',t.a/1e6,'c',t.c)
  for m,d in((5,.112),(6,.118)):
    print(' ',m,'depth',{v:round(t.depth(m,d,v),2) for v in(50,100,150,200,320,350,380,400,440)})
    for v in(320,380,400):print('   v',v,{L:round(t.out(m,d,v,L)) for L in(.1,.3,.45,.6,.9)})
  for v in(300,350): print('  10kg',v,'depth',round(t.depth(10,.137,v),2),{L:round(t.out(10,.137,v,L)) for L in(.45,.9)})
print('constant-force needed for 1.1m @v (MPa)',{(m,v):round(m*v*v/2/A(d)/1.1/1e6,1) for m,d in((5,.112),(6,.118)) for v in(350,380,400,420)})
print('first design effective stress MPa',{L:round(E/A(.112)/L/1e6) for L,E in((.1,60e3),(.3,170e3),(.45,256e3),(.6,256e3))}, 'KE320',.5*5*320**2,'out10',sqrt(320**2-2*60e3/5),'out30',sqrt(320**2-2*170e3/5))
print('KE loss from exits',.5*5*(320**2-280**2),.5*5*(320**2-185**2))
# masonry didion
for n,a,b in(('good',5520000,1.5e-5),('medium',4400000,1.5e-5),('brick',3160000,1.5e-5),('sand',435000,2e-4),('pine',1160000,2e-5)):
  t=T(a*g,a*g*b);print(n,t.a/1e6,t.c,{v:round(t.depth(5,.112,v),2) for v in(50,100,200,320,380,400)},'FR',round(t.depth(6,.118,400),2))
def brl(m,d,v): return ((.5*m*v*v*.737562)**(2/3))/(672*d/.0254)*.0254*1000
def dem(m,d,v): return 100*(v*sqrt(m)/(1530*(d*10)**.75))**(1/.7)
for v in(50,100,200,300,320,350,380,400): print('steel',v,round(brl(5,.112,v),1),round(dem(5,.112,v),1))
def brlv(m,d,t): return sqrt(2*((t/.0254)*672*(d/.0254))**1.5/.737562/m)
for t in(.003,.006,.01,.02,.04,.05,.06,.1):
  vb=brlv(5,.112,t); print(t,'BRL vb',round(vb),'out380',round(sqrt(max(0,380**2-vb**2))),'demarre vb',round(1530*1.12**.75*(t*10)**.7/sqrt(5)))
# steel dent E = H*V, H 1.5 GPa: depth cap
for v in(50,100,380):
  E=.5*5*v*v; print('dent mm',v,round(1000*sqrt(E/(pi*.056*1.2e9)),1),round(1000*sqrt(E/(pi*.056*2.0e9)),1))
print('axe',.5*.8*11.2**2,.5*.8*10**2,.5*.8*12**2)
# axe wedge notch: work = p*w*tan(half)*d^2 + G*w*d
for G in(1e4,1.6e4):
  for p in(40e6,60e6,90e6):
    w=.08;th=tan(radians(12.5));b=G*w;a=p*w*th;print('axe across G',G,'p',p,'cm',round(100*(-b+sqrt(b*b+4*a*50*.9))/(2*a),2))
for G in(350,):
 for w in(.03,.08,.1,.2): print('split length pure G w=',w,50/(G*w))
print('rail cut area 8cm plank .2 wide volume notch 50deg depth 8cm', .08**2*tan(radians(25))*.2*1e6,'cm3; Blow1 2cm x8cm',.02**2*tan(radians(12.5))*.08*1e6)
