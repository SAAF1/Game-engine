# python shoot.py man01 outdir samples size view,view
import bpy,sys,math,json,os
from mathutils import Vector,Matrix
name,out,spp,size,views=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4]),sys.argv[5].split(',')
bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=f'/home/user/men/built/{name}.glb'); s=bpy.context.scene
arm=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]
if arm.animation_data: arm.animation_data_clear()
for b in arm.pose.bones: b.matrix_basis.identity()
bpy.context.view_layer.update()
E=lambda:[arm.matrix_world@arm.pose.bones[n].matrix.translation for n in('eye_l','eye_r')]; H=lambda:arm.matrix_world@arm.pose.bones['head'].matrix.translation
l,r=E(); f=((l+r)/2-H()); f.z=0; turn=-math.atan2(f.y,f.x)    # face +X, as the public man's cameras expect
tops=[o for o in bpy.data.objects if o.parent is None and o.type in('EMPTY','ARMATURE','MESH')]
R=Matrix.Rotation(turn,4,'Z')
for o in tops: o.matrix_world=R@o.matrix_world
bpy.context.view_layer.update(); l,r=E(); mid=(l+r)/2; aim=Vector((mid.x-.057,0,mid.z-.0115))
for o in bpy.data.objects:
    if o.type=='MESH' and ('_LOD0' not in o.name or 'tears' in o.name): o.hide_render=True
for m in bpy.data.materials:
    if not m.node_tree: continue
    nt=m.node_tree; b=[x for x in nt.nodes if x.type=='BSDF_PRINCIPLED']
    if not b: continue
    b=b[0]
    if m.name.startswith('eye'): b.inputs['Specular IOR Level'].default_value=0; continue
    if not m.name.startswith('skin'): continue
    b.inputs['Specular IOR Level'].default_value=.12
    N=nt.nodes.new; L=nt.links.new; co=N('ShaderNodeNewGeometry').outputs['Position']
    def vor(scale):
        v=N('ShaderNodeTexVoronoi'); v.inputs['Scale'].default_value=scale; L(co,v.inputs['Vector']); q=N('ShaderNodeSeparateColor'); L(v.outputs['Color'],q.inputs[0]); return v.outputs['Distance'],q.outputs[0]
    def ramp(x,a,c,y=0,z=1):
        q=N('ShaderNodeMapRange')
        for i,k in enumerate((a,c,y,z)): q.inputs[i+1].default_value=k
        L(x,q.inputs[0]); return q.outputs[0]
    def op(o,a,c):
        q=N('ShaderNodeMath'); q.operation=o; L(a,q.inputs[0]); L(c,q.inputs[1]); return q.outputs[0]
    d,k=vor(560); pit=op('MAXIMUM',ramp(d,.12,.32),ramp(k,.5,.75)); d2,k2=vor(120); spot=op('MULTIPLY',ramp(d2,.10,.17,1,0),ramp(k2,.84,.9))
    bl=N('ShaderNodeTexNoise'); bl.inputs['Scale'].default_value=170; bl.inputs['Detail'].default_value=4; L(co,bl.inputs['Vector'])
    dark=op('MULTIPLY',ramp(pit,0,1,.80,1),op('MULTIPLY',ramp(spot,0,1,1,.74),ramp(bl.outputs[0],.3,.7,.91,1.07)))
    c=b.inputs['Base Color'].links
    if c: q=N('ShaderNodeVectorMath'); q.operation='SCALE'; L(c[0].from_socket,q.inputs[0]); L(dark,q.inputs['Scale']); L(q.outputs[0],b.inputs['Base Color'])
# a plain cape over the open seam at the shoulders
import numpy as np
P=[]
for o in bpy.data.objects:
    if o.type=='MESH' and o.name.startswith('neck_LOD0'):
        dg=bpy.context.evaluated_depsgraph_get(); e=o.evaluated_get(dg); me=e.to_mesh(); P+=[tuple(o.matrix_world@v.co) for v in me.vertices]
P=np.array(P); z0=aim.z-.140; n=96; T=np.linspace(0,2*np.pi,n,endpoint=False)
q=P[abs(P[:,2]-z0)<.015]; c0=(q[:,:2].max(0)+q[:,:2].min(0))/2; a=np.arctan2(P[:,1]-c0[1],P[:,0]-c0[0]); rr=np.hypot(P[:,0]-c0[0],P[:,1]-c0[1])
tilt=lambda t:-.022*math.cos(t)      # lower in front, under the chin
def at(t):
    m=(np.abs((a-t+np.pi)%(2*np.pi)-np.pi)<.2)&(np.abs(P[:,2]-z0-tilt(t))<.012); return rr[m].max() if m.any() else np.nan
base=np.array([at(t) for t in T]); med=np.nanmedian(base); base=np.clip(np.nan_to_num(base,nan=med),.8*med,1.25*med); base=np.maximum(base,np.convolve(np.tile(base,3),np.ones(13)/13,'same')[n:2*n]); base=np.convolve(np.tile(base,3),np.ones(7)/7,'same')[n:2*n]
V=[];F=[]
prof=[(.004,.004,.012),(.007,.007,.014),(.009,.009,.010),(.012,.012,.006),(.035,.04,.006),(.07,.10,-.008),(.10,.17,-.045),(.13,.24,-.14),(.15,.27,-.30)]
for k,(dx,dy,dz) in enumerate(prof):
    for i in range(n):
        t=2*math.pi*i/n; V.append((c0[0]+(base[i]+dx)*math.cos(t),c0[1]+(base[i]+dy)*math.sin(t),z0+dz+tilt(t)))
        if k: F.append(((k-1)*n+i,(k-1)*n+(i+1)%n,k*n+(i+1)%n,k*n+i))
me=bpy.data.meshes.new('cape'); me.from_pydata(V,[],F); me.polygons.foreach_set('use_smooth',[True]*len(F)); o=bpy.data.objects.new('cape',me); s.collection.objects.link(o)
mt=bpy.data.materials.new('cape'); mt.use_nodes=True; mt.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value=(.42,.36,.28,1); mt.node_tree.nodes['Principled BSDF'].inputs['Roughness'].default_value=1; me.materials.append(mt)
for o in bpy.data.objects:
    if o.type=='MESH' and o.name.startswith('body'): o.hide_render=True
w=bpy.data.worlds.new('w'); s.world=w; w.use_nodes=True; g=w.node_tree.nodes['Background']; g.inputs[0].default_value=(.8,.8,.8,1); g.inputs[1].default_value=1
s.render.engine='CYCLES'; s.cycles.samples=spp; s.cycles.use_denoising=True; s.render.resolution_x=s.render.resolution_y=size; s.view_settings.view_transform='Standard'; s.render.use_persistent_data=True
cd=bpy.data.cameras.new('c'); cam=bpy.data.objects.new('c',cd); s.collection.objects.link(cam); s.camera=cam; cd.sensor_width=36; cd.lens=174.1824188
os.makedirs(out,exist_ok=True)
for v in views:
    y,p={'front':(0,0),'left45':(45,0),'right45':(-45,0),'chinup':(0,CHIN),'left90':(90,0)}[v] if (CHIN:=-35) else 0
    y,p=math.radians(y),math.radians(p); cam.location=aim+1.5*Vector((math.cos(y)*math.cos(p),math.sin(y)*math.cos(p),math.sin(p))); cam.rotation_euler=(cam.location-aim).to_track_quat('Z','Y').to_euler(); bpy.context.view_layer.update()
    s.render.filepath=f'{out}/{v}.png'; bpy.ops.render.render(write_still=True)
    json.dump(dict(matrix=[list(q) for q in cam.matrix_world],lens=cd.lens,sensor=36,size=size,model=name,turned_degrees_about_up=round(math.degrees(turn),3)),open(f'{out}/{v}.json','w'))
