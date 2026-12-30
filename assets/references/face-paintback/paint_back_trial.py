# First quick trial of the paint-back, kept as it was run. Not workshop code.
# python paint_back_trial.py <folder with man.glb and photo.png> <before|after> <yaw degrees> <warm|side|flat>
import bpy,sys,math,os
from mathutils import Vector
A=os.path.join(sys.argv[-4],'')
mode,yaw,light=sys.argv[-3],float(sys.argv[-2]),sys.argv[-1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=A+'man.glb')
O=bpy.data.objects; S=bpy.context.scene
for n in('Icosphere','trousers','buttons'): O[n].hide_render=True
F=148.2352905/36; CX,CZ=1.5249275,1.6134475
img=bpy.data.images.load(A+'photo.png')
for n in('face','neck'):
    o=O[n]; m=o.data.materials[0]; nt=m.node_tree; b=[x for x in nt.nodes if x.type=='BSDF_PRINCIPLED'][0]
    b.inputs['Subsurface Weight'].default_value=.18; b.inputs['Subsurface Radius'].default_value=(1,.35,.2); b.inputs['Subsurface Scale'].default_value=.006
    if mode=='after':
        me=o.data; uv=me.uv_layers.new(name='proj'); mw=o.matrix_world
        co=[mw@v.co for v in me.vertices]; q=[(.5+F*c.y/(CX-c.x),.5+F*(c.z-CZ)/(CX-c.x)) for c in co]
        for l in me.loops: uv.data[l.index].uv=q[l.vertex_index]
        w=me.color_attributes.new('w','FLOAT_COLOR','POINT'); nm=mw.to_3x3()
        for v in me.vertices:
            d=(Vector((CX,0,CZ))-co[v.index]).normalized(); f=(nm@v.normal).normalized().dot(d); t=min(max((f-.18)/.3,0),1)
            t*=1 if n=='face' else 0
            w.data[v.index].color=(t,t,t,1)
        u=nt.nodes.new('ShaderNodeUVMap'); u.uv_map='proj'; t=nt.nodes.new('ShaderNodeTexImage'); t.image=img; t.extension='EXTEND'; nt.links.new(u.outputs[0],t.inputs[0])
        a=nt.nodes.new('ShaderNodeAttribute'); a.attribute_name='w'
        mx=nt.nodes.new('ShaderNodeMix'); mx.data_type='RGBA'
        inp=b.inputs['Base Color']; old=inp.links[0].from_socket if inp.links else None
        c=[i for i in mx.inputs if i.type=='RGBA']; 
        if old: nt.links.new(old,c[0])
        nt.links.new(t.outputs[0],c[1]); nt.links.new(a.outputs['Fac'],mx.inputs[0]); nt.links.new([x for x in mx.outputs if x.type=='RGBA'][0],inp)
if mode=='after':
    for n in('beard','brows'): O[n].hide_render=True
tgt=Vector((.07,0,1.615)); r=math.radians(yaw)
cam=O.new('C',bpy.data.cameras.new('C')); S.collection.objects.link(cam); cam.location=tgt+Vector((math.cos(r),math.sin(r),.0))*1.5; cam.rotation_euler=(tgt-cam.location).to_track_quat('-Z','Y').to_euler(); cam.data.sensor_fit='VERTICAL'; cam.data.angle=math.radians(12.5); S.camera=cam
def sun(d,e,c,a):
    s=O.new('S',bpy.data.lights.new('S','SUN')); S.collection.objects.link(s); s.data.energy=e; s.data.color=c; s.data.angle=math.radians(a); s.rotation_euler=(-Vector(d)).to_track_quat('-Z','Y').to_euler()
w=bpy.data.worlds.new('W'); S.world=w; w.use_nodes=True; g=[n for n in w.node_tree.nodes if n.type=='BACKGROUND'][0]
if light=='flat': g.inputs[0].default_value=(1,1,1,1); g.inputs[1].default_value=1.0
elif light=='warm': sun((.75,-1,.45),4.2,(1,.82,.62),1); g.inputs[0].default_value=(.55,.63,.75,1); g.inputs[1].default_value=.55
else: sun((.25,-1,.35),3.6,(1,.84,.66),1); g.inputs[0].default_value=(.5,.6,.75,1); g.inputs[1].default_value=.35
S.render.engine='CYCLES'; S.cycles.samples=28; S.cycles.use_denoising=True; S.cycles.max_bounces=5; S.render.threads_mode='FIXED'; S.render.threads=2
S.render.resolution_x=620; S.render.resolution_y=760; S.view_settings.view_transform='Standard'
S.render.filepath=A+f'pb_{mode}_{light}.png'; bpy.ops.render.render(write_still=True)
