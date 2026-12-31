import sys; sys.path.insert(0,sys.argv[1])
from man import *
g=G(MAN); h=G(sys.argv[2]); F=('index','middle','ring','pinky','thumb')
U=lambda v:v/np.linalg.norm(v)
o0=g.pose(None,0); s0=h.pose(None,0)
def P(W,q,n): return W[q.name[n]][:3,3]
def frame(W,q,s):  # x to the fingertips, y to the thumb
    a=P(W,q,'middle_01_'+s)-P(W,q,'hand_'+s); b=P(W,q,'index_01_'+s)-P(W,q,'pinky_01_'+s); x=U(a); y=U(b-x*(b@x)); return np.stack([x,y,np.cross(x,y)],1)
s='l'
print('bone lengths cm (ours / theirs):')
for f in F: print('  ',f,[ '%.1f/%.1f'%tuple(100*np.linalg.norm(P(W,q,f'{f}_0{b}_{s}')-P(W,q,(f'{f}_0{b-1}_{s}' if b>1 else 'hand_'+s))) for W,q in((o0,g),(s0,h))) for b in(1,2,3)])
A0,B0=frame(o0,g,s),frame(s0,h,s)
print('axes of the resting hand differ: ours in their terms\n',(B0.T@s0[h.name['hand_l']][:3,:3]).round(2),'\n',(A0.T@o0[g.name['hand_l']][:3,:3]).round(2))
def angles(W,q,s):
    out=[]
    for f in F[:4]:
        p=[P(W,q,'hand_'+s)]+[P(W,q,f'{f}_0{b}_{s}') for b in(1,2,3)]; k=[U(b-a) for a,b in zip(p,p[1:])]; out.append([np.degrees(np.arccos(np.clip(a@b,-1,1))) for a,b in zip(k,k[1:])])
    return np.array(out)
for take in('Rail_l','Line_l','TakeHold_l','Handle_l'):
    try: c=h.clip(take)
    except StopIteration: print(take,'missing'); continue
    end=max(v[0][-1] for v in c.values()); T=np.linspace(0,end,40)
    a=[(angles(h.pose(c,t),h,s).sum(),t) for t in T]; t=max(a)[1]; W=h.pose(c,t); B=frame(W,h,s)
    # 1: copy the numbers as they are (same names)
    raw={(g.name[h.N[i]['name']],p):(v[0]*0,np.repeat(v[1][[min(np.searchsorted(v[0],t),len(v[1])-1)]],len(v[0]),0)) for (i,p),v in c.items() if h.N[i]['name'] in g.name}
    for k,v in raw.items(): raw[k]=(np.array([0,1.]),v[1][:2])
    R=g.pose(raw,0)
    print(take,'most closed at %.2f s of %.2f: bend sum per finger theirs'%(t,end),angles(W,h,s).sum(1).round(),'| copied raw',angles(R,g,s).sum(1).round())
    Ar=frame(R,g,s); print('    copied raw: last finger joint is off by cm',[round(100*np.linalg.norm(Ar.T@(P(R,g,f'{f}_03_{s}')-P(R,g,'hand_'+s))-B.T@(P(W,h,f'{f}_03_{s}')-P(W,h,'hand_'+s))),1) for f in F])
    # 2: through one turn of the hand, bones aimed the same way; keeps our lengths
    A=frame(o0,g,s); tips=[]
    for f in F:
        p=P(o0,g,f'{f}_01_{s}'); q=P(W,h,f'{f}_01_{s}'); 
        for b in(1,2):
            d=B.T@(P(W,h,f'{f}_0{b+1}_{s}')-P(W,h,f'{f}_0{b}_{s}')); p=p+A@U(d)*np.linalg.norm(P(o0,g,f'{f}_0{b+1}_{s}')-P(o0,g,f'{f}_0{b}_{s}'))
        a=A.T@(p-P(o0,g,'hand_'+s)); b=B.T@(P(W,h,f'{f}_03_{s}')-P(W,h,'hand_'+s)); tips.append(np.linalg.norm(a-b)*100)
    print('    after matching axes: last finger joint is off from theirs by cm',np.round(tips,1))
