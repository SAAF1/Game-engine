import json,struct,numpy as np
CT={5120:'i1',5121:'u1',5122:'<i2',5123:'<u2',5125:'<u4',5126:'<f4'}; NC={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}
def load(p):
    b=open(p,'rb').read(); n=struct.unpack('<I',b[12:16])[0]; return json.loads(b[20:20+n]), b[20+n+8:]
class G:
    def __init__(s,p):
        s.j,s.b=load(p); s.N=s.j['nodes']; s.up=[-1]*len(s.N)
        for i,x in enumerate(s.N):
            for c in x.get('children',[]): s.up[c]=i
        s.name={x.get('name'):i for i,x in enumerate(s.N)}
        s.order=[]; seen=set()
        def go(i):
            if i in seen: return
            if s.up[i]>=0: go(s.up[i])
            seen.add(i); s.order.append(i)
        for i in range(len(s.N)): go(i)
    def acc(s,i):
        a=s.j['accessors'][i]; v=s.j['bufferViews'][a['bufferView']]; c=NC[a['type']]; dt=np.dtype(CT[a['componentType']])
        o=v.get('byteOffset',0)+a.get('byteOffset',0); st=v.get('byteStride',c*dt.itemsize)
        r=np.ndarray((a['count'],c),dt,s.b,o,(st,dt.itemsize)).astype(float)
        if a.get('normalized'): r=np.maximum(r/{'i1':127,'u1':255,'<i2':32767,'<u2':65535}[CT[a['componentType']]],-1)
        return r
    def clip(s,name):
        a=next(x for x in s.j['animations'] if x['name']==name); d={}
        for c in a['channels']:
            q=a['samplers'][c['sampler']]; d[(c['target']['node'],c['target']['path'])]=(s.acc(q['input'])[:,0],s.acc(q['output']))
        return d
    def pose(s,clip,t):
        W=np.zeros((len(s.N),4,4))
        for i in s.order:
            x=s.N[i]
            if 'matrix' in x: M=np.array(x['matrix']).reshape(4,4).T
            else:
                T=np.array(x.get('translation',[0,0,0.])); R=np.array(x.get('rotation',[0,0,0,1.])); S=np.array(x.get('scale',[1,1,1.]))
                if clip:
                    for p in('translation','rotation','scale'):
                        k=clip.get((i,p))
                        if k is None: continue
                        ts,v=k; q=np.clip(t,ts[0],ts[-1]); a=min(np.searchsorted(ts,q,'right')-1,len(ts)-2); f=(q-ts[a])/(ts[a+1]-ts[a])
                        u,w=v[a],v[a+1]
                        if p=='rotation':
                            d=u@w; w=w if d>=0 else -w; d=abs(d)
                            if d>.9999999: r=u+(w-u)*f
                            else: h=np.arccos(min(d,1)); r=(np.sin((1-f)*h)*u+np.sin(f*h)*w)/np.sin(h)
                            R=r/np.linalg.norm(r)
                        elif p=='translation': T=u+(w-u)*f
                        else: S=u+(w-u)*f
                a,b,c,w=R
                M=np.eye(4); M[:3,:3]=np.array([[1-2*(b*b+c*c),2*(a*b-c*w),2*(a*c+b*w)],[2*(a*b+c*w),1-2*(a*a+c*c),2*(b*c-a*w)],[2*(a*c-b*w),2*(b*c+a*w),1-2*(a*a+b*b)]])*S; M[:3,3]=T
            W[i]=M if s.up[i]<0 else W[s.up[i]]@M
        return W
    def skin(s,node):
        """verts, joints(node ids), weights for all primitives"""
        i=s.name[node]; sk=s.j['skins'][s.N[i]['skin']]; J=np.array(sk['joints']); ib=s.acc(sk['inverseBindMatrices']).reshape(-1,4,4).transpose(0,2,1)
        P,Q,W=[],[],[]
        for p in s.j['meshes'][s.N[i]['mesh']]['primitives']:
            a=p['attributes']; P.append(s.acc(a['POSITION'])); Q.append(s.acc(a['JOINTS_0']).astype(int)); W.append(s.acc(a['WEIGHTS_0']))
        P,Q,W=map(np.concatenate,(P,Q,W)); return P,Q,W/W.sum(1,keepdims=True),J,ib
    @staticmethod
    def deform(sk,W):
        P,Q,w,J,ib=sk; M=W[J]@ib; H=np.c_[P,np.ones(len(P))]
        return np.einsum('vk,vkij,vj->vi',w,M[Q],H)[:,:3]
MAN='/home/user/Game-engine/assets/cooked/public_man/public_man.glb'
