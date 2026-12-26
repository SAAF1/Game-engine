import sys; S,mode,out=sys.argv[1:4]; sys.path.insert(0,S); sys.argv=['x',S]
import bpy,math,numpy as np; from m import load; from shade import Lib
bpy.ops.wm.read_factory_settings(use_empty=True); sc=bpy.context.scene
lib=Lib('/home/user/Game-engine/.claude/worktrees/agent-ab2de6bd2e9626b4d/assets/surfaces'); import json
conv=lambda p:np.c_[p[:,0],-p[:,2],p[:,1]]
def mat(name,tint,k=1):
    base=name.replace('surface:','').split('/')[0]; j,mips=lib.get(base)
    M=bpy.data.materials.new(name); M.use_nodes=True; nt=M.node_tree; b=nt.nodes['Principled BSDF']; b.inputs['Roughness'].default_value=.8
    im=bpy.data.images.get(base)
    if not im:
        a=mips[0]; im=bpy.data.images.new(base,512,512,float_buffer=True); im.colorspace_settings.name='Linear Rec.709' if 'Linear Rec.709' in [e.name for e in bpy.types.ColorManagedInputColorspaceSettings.bl_rna.properties['name'].enum_items] else 'Non-Color'
        im.pixels.foreach_set(np.dstack([a[::-1],np.ones((512,512,1))])[::-1].astype('f4').ravel())
    t=nt.nodes.new('ShaderNodeTexImage'); t.image=im; mx=nt.nodes.new('ShaderNodeVectorMath'); mx.operation='MULTIPLY'; mx.inputs[1].default_value=[c*k for c in tint]
    nt.links.new(t.outputs[0],mx.inputs[0]); nt.links.new(mx.outputs[0],b.inputs['Base Color']); return M
def add(name,p,i,u,M):
    me=bpy.data.meshes.new(name); me.from_pydata(conv(p).tolist(),[],i.tolist()); uv=me.uv_layers.new(); uv.data.foreach_set('uv',u[i.ravel()].astype('f4').ravel()); me.materials.append(M); o=bpy.data.objects.new(name,me); sc.collection.objects.link(o)
def box(name,a,b,side,up,w,t,M):
    a,b,side,up=[np.array(v,float) for v in (a,b,side,up)]; L=np.linalg.norm(b-a); c=[q+side*sx*w/2+up*sy*t/2 for q in (a,b) for sx,sy in ((-1,-1),(1,-1),(1,1),(-1,1))]
    f=[[0,1,2,3],[7,6,5,4],[0,4,5,1],[1,5,6,2],[2,6,7,3],[3,7,4,0]]; p=np.array([c[k] for q in f for k in q]); i=np.array([[4*k,4*k+1,4*k+2] for k in range(6)]+[[4*k,4*k+2,4*k+3] for k in range(6)]); u=np.array([[0,0],[0,.2],[L,.2],[L,0]]*6)/1.2; add(name,p,i,u,M)
for m in load('new'):
    if not m['node'].endswith(('LOD0','plain')): continue
    p,i,u=m['p'],m['i'],m['u']; dark=m['node'].endswith('below_plain'); tint=m['color'][:3]; k=.45 if dark else (.6 if 'tarred' in m['node'] else .85)
    c=p[i].mean(1)
    if mode=='fix':
        if m['node']=='spar_below_plain' : tint=[1,1,1]; k=.85
        if m['node']=='deck_below_plain': tint=[1,1,1]; k=.85
        # take away the loose grating and the plate below it
        g=(c[:,0]<-1.1)&(c[:,0]>-2.4)&(c[:,2]>-2.55)&(c[:,2]<-1.25)&(c[:,1]>1.56)&(c[:,1]<1.75) if m['node'] in('spar_LOD0','tarred_LOD0') else np.zeros(len(c),bool); i=i[~g]
    add(m['node'],p,i,u,mat(m['node'].split('_LOD')[0],tint,k) if False else mat(m['mat'],tint,k))
if mode=='fix':
    W=mat('surface:spar',[1,1,1],.8); f=np.array([0,-.53,-.8]); h=np.array([0,1.57,-3.0]); d=(h-f)/np.linalg.norm(h-f); up=np.array([0,-d[2],d[1]]); 
    for s in (1,-1): box('cheek',f+[s*.475,0,0]-d*.0,h+[s*.475,0,0]+d*.05,[1,0,0],up,.05,.26,W)
    y=1.57+.05; box('fore coaming',[-.75,1.53,-3.05],[.75,1.53,-3.05],[0,0,1],[0,1,0],.1,.10,W)
    # grating in the after end of the hatch, on a ledge inside the coaming
    for n in range(14): x=-.68+n*.1046; box('g',[x,1.60,-.72],[x,1.60,0],[1,0,0],[0,1,0],.045,.05,W)
    for n in range(8): z=-.70+n*.1; box('g',[-.7,1.61,z],[.7,1.61,z],[0,0,1],[0,1,0],.045,.03,W)
cam=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',cam); sc.collection.objects.link(co); sc.camera=co
from mathutils import Vector
e=Vector((-1.3,-2.6,3.2)); a=Vector((1,5,2.7))
if mode=='close' or out.endswith('close.png'): e=Vector((-1.3,-1.4,3.1)); a=Vector((-.6,1.6,1.3))
co.location=e; co.rotation_euler=(a-e).to_track_quat('-Z','Y').to_euler(); cam.sensor_fit='VERTICAL'; cam.angle=math.radians(60)
w=bpy.data.worlds.new('w'); sc.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(.6,.72,1,1); w.node_tree.nodes['Background'].inputs[1].default_value=1
l=bpy.data.lights.new('s','SUN'); l.energy=5; l.color=(1,.72,.45); l.angle=.01; lo=bpy.data.objects.new('s',l); sc.collection.objects.link(lo); lo.rotation_euler=Vector((-.6,-.75,-.22)).to_track_quat('-Z','Y').to_euler()
sc.render.engine='CYCLES'; sc.cycles.samples=48; sc.cycles.use_denoising=True; sc.render.threads_mode='FIXED'; sc.render.threads=2; sc.render.resolution_x=960; sc.render.resolution_y=540; sc.view_settings.view_transform='AgX'; sc.render.filepath=out; bpy.ops.render.render(write_still=True)
