import sys,numpy as np
from PIL import Image
import os
S='/tmp/claude-0/s/385266907715/scratchpad/film/'+os.environ.get('SUB','')
W,H=960,600
def film(n,lo=20,hi=45):
    out=[]
    for i in range(lo,hi):
        im=Image.open(f'{S}{n}/film_{i:05}.png').convert('RGB')
        if im.size!=(W,H): im=im.resize((W,H),Image.BOX)
        out.append(np.asarray(im).astype(np.float32))
    return np.stack(out)
lum=lambda a:a@np.array([.2126,.7152,.0722],np.float32)
ref=film('ref'); L=lum(ref)
def ridge(l):
    # darker or brighter than both sides, 2 pixels away, in the best of four directions
    best=np.zeros_like(l)
    for dy,dx in((0,2),(2,0),(2,2),(2,-2)):
        a=np.roll(l,(dy,dx),(1,2))-l; b=np.roll(l,(-dy,-dx),(1,2))-l
        s=np.where(np.sign(a)==np.sign(b),np.sign(a)*np.minimum(abs(a),abs(b)),0); best=np.where(abs(s)>abs(best),s,best)
    return best
R=ridge(L); rope=abs(R)>14; rope[:,int(H*.55):]=False
# settled now, but different within the last 6 frames: where a trail would be
settled=np.zeros_like(rope)
for t in range(6,len(L)):
    settled[t]=(abs(L[t]-L[t-1])<2)&(abs(L[t]-L[t-2])<3)&(np.max(abs(L[t-6:t-2]-L[t]),0)>25)
print('rope pixels',rope.sum(),'trail pixels',settled.sum())
for n in sys.argv[1:]:
    f=film(n); l=lum(f); e=abs(l-L)
    r=ridge(l); kept=np.clip(r[rope]*np.sign(R[rope])/abs(R[rope]),0,1)
    d=l-L; flick=abs((d[1:]-d[:-1]))
    sea=np.s_[:,int(H*.65):]
    sharp=lambda x: np.abs(np.diff(x[sea],axis=2)).mean()
    print(f'{n:10s} error {e.mean():.2f}  PSNR {10*np.log10(255**2/np.mean((f-ref)**2)):.1f}  ropes kept {kept.mean()*100:.0f}% broken {np.mean(kept<.3)*100:.0f}%  trail error {e[settled].mean():.1f}  flicker {flick.mean():.2f}  sea sharpness {sharp(l)/sharp(L)*100:.0f}%')
