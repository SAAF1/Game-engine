import numpy as np
from PIL import Image,ImageDraw,ImageFont
R=np.load('r.npy',allow_pickle=True)[0]
try: F=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',20)
except: F=ImageFont.load_default(20)
rows=[('one','One big block of air: how it should look'),('two','Each cloud has its own block, but they share the air: the new plan'),('alone','Each cloud alone, not feeling the other: the mistake')]
W,H,c=640,320,.0625; O=Image.new('RGB',(2*W+10,3*(H+36)),(25,28,34)); d=ImageDraw.Draw(O)
for r,(k,n) in enumerate(rows):
    y=r*(H+36); d.text((8,y+6),n,font=F,fill='white')
    for q,t in enumerate((3,8)):
        x0=8 if t==3 else 18
        im=np.full((H,W,3),(150,175,200),float)
        for p,col in zip(R[k][0][t],((250,246,238),(235,150,90))):
            h=np.histogram2d(p[1],p[0]-x0,bins=[H,W],range=[[0,20],[0,40]])[0][::-1]
            from scipy.ndimage import gaussian_filter as g
            a=(1-np.exp(-g(h,1.3)*1.2))[...,None]; im=im*(1-a)+np.array(col)*a
        O.paste(Image.fromarray(im.astype('uint8')),(q*(W+10),y+36)); d.text((q*(W+10)+W-110,y+44),f'{t} seconds',font=F,fill=(30,30,40))
O.save('seam.png'); print(O.size)
