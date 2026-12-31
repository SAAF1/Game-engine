from a import *
import contextlib
def band(m,d,v,L,als,cs):
    o=[T(a*1e6,c).out(m,d,v,L) for a in als for c in cs]; return round(min(o)),round(max(o))
def dband(m,d,v,als,cs):
    o=[T(a*1e6,c).depth(m,d,v) for a in als for c in cs]; return round(min(o),2),round(max(o),2)
print('=====')
W=((17,26),(265,450)) # oak
for m,d,vs in((5,.112,(320,395)),(10,.137,(300,350))):
  for v in vs: print('oak',m,v,'thick',dband(m,d,v,*W),{L:band(m,d,v,L,*W) for L in(.1,.3,.45,.6,.9)}, 'central',{L:round(mats['didion_oak'].out(m,d,v,L)) for L in(.1,.3,.45,.6,.9)},'E kJ',.5*m*v*v/1e3)
for v in(10,30,50,100,150): print('slow',v,dband(5,.112,v,*W),'cap mm',round(1000*sqrt(2.5*v*v/(pi*.056*20e6)),1),'10cm',band(5,.112,v,.1,*W),'E',2.5*v*v)
print('FR ball',[ (v,dband(6,.118,v,*W)) for v in(400,450)])
sand=T(435000*9.81,435000*9.81*2e-4);st=T(4400000*9.81,4400000*9.81*1.5e-5)
print('sand .4',{v:round(sand.out(5,.112,v,.4)) for v in(100,320,395)},'depth',{v:round(sand.depth(5,.112,v),2) for v in(100,320,395)})
print('stone',{v:(round(st.depth(5,.112,v),2),round(T(54e6,812).depth(5,.112,v),2),round(T(31e6,465).depth(5,.112,v),2)) for v in(50,100,320,395)},'20cm',round(st.out(5,.112,320,.2)))
for t in(.003,.01,.02,.03,.04,.06,.1):
  vb=brlv(5,.112,t);print('st',t,round(vb),{v:round(sqrt(max(0,v*v-vb*vb))) for v in(320,395)})
print(brl(5,.112,395),dem(5,.112,395))
print('c/rho',409/720,314/560,228/510,647/2400,853/1600,'elm a',1.6e6*9.81/1e6)
print('steel eff GPa',.5*5*320**2/(A(.112)*.028)/1e9)
elm=T(1.6e6*9.81,1.6e6*9.81*2e-5);pin=T(1.16e6*9.81,1.16e6*9.81*2e-5)
print('ratios',elm.depth(5,.112,320)/mats['didion_oak'].depth(5,.112,320),pin.depth(5,.112,320)/mats['didion_oak'].depth(5,.112,320))
print('45deg 30cm at 320', round(mats['didion_oak'].out(5,.112,320,.3*sqrt(2))))
for spec in(2,6):
  for w in(.08,.2): print('blows',spec,w,w*.08**2*tan(radians(25))*1e6*spec/50)
for H in(1.2e9,2e9,80e6,240e6): print('axe hard',H,round(1000*sqrt(50/(H*.08*tan(radians(12.5)))),2),'mm')
o=mats['didion_oak'];x=o.out(5,.112,320,.05);print('2x5 vs 10',o.out(5,.112,x,.05),o.out(5,.112,320,.1),'gravity-only yields')
