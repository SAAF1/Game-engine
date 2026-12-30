import sys; sys.path.insert(0,sys.argv[1])
from man import *
import copy
# our man, small body only, walk with the ground distance put into the pelvis; and a broken copy that slides 15% and sinks 3 cm
j,b=load(MAN); b=bytearray(b)
for tag,rate,sink in(('travel',1.0,0),('travel_bad',1.15,.03)):
    k=copy.deepcopy(j); B=bytearray(b)
    a=next(x for x in k['animations'] if x['name']=='walk')
    c=next(c for c in a['channels'] if c['target']['path']=='translation'); s=a['samplers'][c['sampler']]
    g=G(MAN); t=g.acc(s['input'])[:,0]; v=g.acc(s['output']).copy(); 
    p=g.up[g.name['pelvis']]; R=g.pose(None,0)[p][:3,:3]; f=np.linalg.inv(R)@np.array([0,0,-1.]); u=np.linalg.inv(R)@np.array([0,1.,0])
    v+=np.outer(t/.55*(1.15*1.1/2)*rate,f)-u*sink
    d=v.astype('<f4').tobytes(); 
    while len(B)%4: B+=b'\0'
    k['bufferViews'].append({'buffer':0,'byteOffset':len(B),'byteLength':len(d)}); B+=d
    k['accessors'].append({'bufferView':len(k['bufferViews'])-1,'componentType':5126,'count':len(v),'type':'VEC3','min':v.min(0).tolist(),'max':v.max(0).tolist()})
    a['samplers'].append({'input':s['input'],'output':len(k['accessors'])-1,'interpolation':'LINEAR'}); c['sampler']=len(a['samplers'])-1
    k['animations']=[a]; k['buffers'][0]['byteLength']=len(B)
    J=json.dumps(k).encode(); J+=b' '*(-len(J)%4); B+=b'\0'*(-len(B)%4)
    open(sys.argv[2]+f'/{tag}.glb','wb').write(struct.pack('<III',0x46546c67,2,28+len(J)+len(B))+struct.pack('<II',len(J),0x4e4f534a)+J+struct.pack('<II',len(B),0x4e4942)+B)
