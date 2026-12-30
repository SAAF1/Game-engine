# the engine's own rope spring (stiffness pull/(gives*longest), damping 0.02 s, 4 rounds a step, implicit as Jolt does it)
import numpy as np
h=1/240; g=9.81
def drop(m,fall,pull,gives,L,mat_gives,mean=True):
    k=pull/(gives*L); c=.02*k; x=-fall; v=0.; work=0; out=None
    for step in range(600):
        s=0
        for _ in range(4):
            v+=g*h
            if x+v*h>0:                               # past its length: soft constraint
                lam=(k*(x+h*v)+c*v)*h/(1+h*(c+h*k)/m); lam=max(lam,0); v-=lam/m
            else: lam=0
            x+=v*h; s+=lam; work+=lam*v
        F=s/h/4
        if F>pull: out=(step,F,k*max(x,0)**2/2,work); break
    return out,pull*mat_gives*L/2,k
print('a weight falls on a rope and breaks it: what is the load read, what does the engine spring hold, what did the rope take from the weight, what does the rule say')
for m,fall,pull,gives,L,mg,n in[(500,1,10000,.03,4.6,.053,'hemp, gives 3%'),(500,1,10000,.053,4.6,.053,'hemp, gives from text'),(500,1,10000,.03,4.6,.0081,'steel, gives 3%'),(500,1,10000,.0081,4.6,.0081,'steel, gives from text'),(1200,0,10000,.03,4.6,.053,'hemp, slowly overloaded')]:
    o,U,k=drop(m,fall,pull,gives,L,mg)
    print(f"{n:26} read {o[1]:8.0f} N of {pull} ({o[1]/pull:.1f}x)  spring {o[2]:7.0f} J  taken {o[3]:7.0f} J  rule at strength {U:6.0f} J  rule at the reading {U*(o[1]/pull)**2:8.0f} J")
print('stiff joint of 5000 N that reads 137000 N (JOINTS.md part 4): energy with the reading / with the strength =',round((137000/5000)**2))
print('\npeg pulled out of the ground at the end of a tight rope (rope 6 m, 2000 N, gives 5.3%): the engine alone throws it')
for M in(.2,2,20,80):
    k=2000/(.053*6);c=.02*k;x=.053*6;v=0;E=k*x*x/2
    for i in range(400):
        if x+v*h>0: v-=max((k*(x+h*v)+c*v)*h/(1+h*(c+h*k)/M),0)/M
        x+=v*h
    print(f"  {M:5} kg: {-v:6.1f} m/s = {M*v*v/2:5.0f} of {E:.0f} J.  If the rule adds its 79 m/s: {M*79*79/2:8.0f} J")
