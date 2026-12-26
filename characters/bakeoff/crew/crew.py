import json,re,cv2,numpy as np,math,os,subprocess
B=open('/home/user/paint/public_man.toml').read()
def sec(r,name,f):
    i=r.index(f"[{name}]"); j=r.find("\n[",i+1); j=len(r) if j<0 else j; return r[:i]+f(r[i:j])+r[j:]
men={
 'man01':dict(g05=1,hair=([92,74,54],[176,150,116]),beard=([120,92,66],[190,160,126]),len=(6.5,6.0,2.6),sweep=[1.1,0,0.2],hairx=dict(messy=0.14,volume=0.75,temple=0.2),oil=0.4,iris=(0.026,0.527,0.473,0.974),shirt=[70,86,108],scarf=[40,44,54],fade=1.0),
 'man03':dict(hair=([84,82,80],[196,194,190]),beard=([110,108,104],[206,204,200]),len=(2.2,1.2,1.4),sweep=[0,0,-0.8],hairx=dict(recede=1.1,temple=0.7,top_density=-0.35,messy=0.3,sideburn=0.0),oil=0.2,iris=(0.026,0.023,0.473,0.470),shirt=[150,140,120],scarf=[60,74,60],fade=0.6),
 'man05':dict(hair=([12,10,9],[40,32,27]),beard=([14,11,10],[48,38,32]),len=(4.5,4.0,0.8),sweep=[-0.3,0.4,0.6],hairx=dict(messy=0.26,volume=0.62),oil=0.8,iris=(0.026,0.023,0.473,0.470),shirt=[176,168,150],scarf=[126,92,40],fade=0.4),
 'man07':dict(hair=([14,12,11],[70,64,60]),beard=([22,19,18],[140,134,128]),len=(0.7,0.6,0.5),sweep=[0,0,0.2],hairx=dict(messy=0.6,volume=0.25,recede=0.4,temple=0.3),oil=0.35,pore=0.1,iris=(0.026,0.023,0.473,0.470),shirt=[104,62,48],scarf=[34,36,46],fade=0.2),
}
SRC='/home/user/gemini-men/collab/gemini/inputs/'
for n,m in men.items():
    d=f'/home/user/paint/{n}'; os.makedirs(d,exist_ok=True); S=cv2.imread(f'/home/user/paint/g04/{n}.jpg')
    for v,(y,x) in dict(front=(0,0),left45=(0,512),right45=(512,0),chinup=(512,512)).items():
        cv2.imwrite(f'{d}/{v}.png',S[y:y+512,x:x+512]); j=json.load(open(f'{SRC}{n}/{v}.json')); a=math.radians(-90-j['turned_degrees_about_up']); R=np.array([[math.cos(a),-math.sin(a),0],[math.sin(a),math.cos(a),0],[0,0,1]]); M=np.array(j['matrix']); M[:3]=R@M[:3]; j['matrix']=M.tolist(); json.dump(j,open(f'{d}/{v}.json','w'))
    own=open(f'/home/user/men/{n}.toml').read(); pick=lambda k:own[own.index(f'[{k}]'):].split('\n[')[0].strip()+'\n'
    r=B.replace('name = "public_man"',f'name = "{n}"')
    r=sec(r,'head',lambda s:pick('head')); r=sec(r,'body',lambda s:pick('body'))
    tone=re.search(r'tone = \[.*?\]',own)[0]
    r=sec(r,'skin',lambda s:re.sub(r'photos = .*',f'photos = {{ folder = "{d}", views = ["front", "left45", "right45", "chinup"], hem = {{ below_eyes = 10.6, tilt = 2.4 }}, pore_mm = {m.get("pore",0.06)} }}',re.sub(r'tone = \[.*?\]',tone,s)).replace('size = 2048','size = 1024'))
    r=sec(r,'eyes',lambda s:s if 'g05' not in m else re.sub(r'photo = .*','photo = "/home/user/photos/G05/irises.jpg"',re.sub(r'box = .*',f'box = {list(m["iris"])}',s)))
    t,f,s_=m['len']; r=sec(r,'hair',lambda s:re.sub(r'(?m)^length = .*',f'length = {{ top = {t}, fringe = {f}, side = {s_}, nape = {min(s_,1.2)}, sideburn = {min(s_,.9)} }}',re.sub(r'colors = .*',f'colors = {[list(c) for c in m["hair"]]}',re.sub(r'sweep = \[.*?\]',f'sweep = {m["sweep"]}',s))).replace('undercoat_length = 1.5',f'undercoat_length = {min(1.5,s_)}'))
    r=sec(r,'beard',lambda s:re.sub(r'colors = .*',f'colors = {[list(c) for c in m["beard"]]}',re.sub(r'fade = .*',f'fade = {m["fade"]}',s)))
    for a,b in m['hairx'].items(): r=sec(r,'hair',lambda s:re.sub(rf'(?m)^{a} = .*\n','',s).rstrip()+f'\n{a} = {b}\n\n')
    r=sec(r,'skin',lambda s:re.sub(r'oil = .*',f'oil = {m["oil"]}',s))
    k=lambda c,q:[int(a*q) for a in c]; r=sec(r,'brows',lambda s:re.sub(r'colors = .*',f'colors = {[k(m["hair"][0],1.0),k(m["hair"][1],.75)]}',s))
    r=sec(r,'clothes.shirt',lambda s:re.sub(r'\{ color = \[.*?\]',f'{{ color = {m["shirt"]}',s)); r=sec(r,'clothes.kerchief',lambda s:re.sub(r'\{ color = \[.*?\]',f'{{ color = {m["scarf"]}',s))
    open(f'/home/user/paint/{n}.toml','w').write(r)
