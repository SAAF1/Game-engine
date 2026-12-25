#![allow(dead_code)]
mod math; mod ragdoll;
use oxijolt::*; use ragdoll::*; use std::time::Instant; 
pub fn quat_about(a: Vec3, r: f32) -> Quat { let (s,c)=(r/2.).sin_cos(); Quat::from_xyzw(a.x*s,a.y*s,a.z*s,c) }
fn world(vs:u32)->(PhysicsWorld,RagdollLayers){ let (l,i)=ragdoll_layers();
 (PhysicsWorld::new(WorldSettings::default().gravity(Vec3::new(0.,-9.81,0.)).velocity_steps(vs).single_threaded().layers(l)).unwrap(),i)}
fn stat(t:&mut Vec<f64>)->String{ t.sort_by(|a,b|a.total_cmp(b)); format!("mean {:.3} p99 {:.3} ms",t.iter().sum::<f64>()/t.len() as f64,t[t.len()*99/100]) }
fn main(){
 for cs in [1,4] { for n in [1usize,10,20,50] { for drive in [true,false] {
  let (mut w,l)=world(10); let floor=Shape::new_box(Vec3::new(60.,0.5,60.)).unwrap();
  w.create_body(&floor,&BodySettings::new_static().position(RVec3::new(0.,-0.5,0.)).object_layer(l.fixed)).unwrap();
  let set=humanoid_settings(l.ragdoll); let mut ids=vec![];
  for i in 0..n { let p=transformed_pose(&bind_pose(),Quat::IDENTITY,[(i%8) as f64*1.6,1.0,(i/8) as f64*1.6]); ids.push(w.create_ragdoll(&set,Some(&p),Activation::Activate).unwrap()); }
  let mut t=vec![];
  for s in 0..600 { let a=Instant::now();
   if drive { let b=transformed_pose(&bind_pose(),Quat::IDENTITY,[0.;3]); let mut j=b.clone(); let k=((s as f32)*0.1).sin()*0.6; for q in [THIGH_L,SHIN_L]{ j.joints[q].rotation=mul(quat_about(X,k),j.joints[q].rotation);} for q in [THIGH_R,SHIN_R]{ j.joints[q].rotation=mul(quat_about(X,-k),j.joints[q].rotation);} for &i in &ids { w.ragdoll_mut(i).unwrap().drive_to_pose_using_motors(&j).unwrap(); } }
   w.step_with_collision_steps(1./60.,cs).unwrap(); t.push(a.elapsed().as_secs_f64()*1e3); }
  println!("steps {cs} n {n} driven {drive}: {}",stat(&mut t)); } } }
 // an arm: 0.65 m from the shoulder, load at the hand, target straight out
 for torque in [30f32,60.,120.] { for kg in [5f32,15.] { let (mut w,l)=world(10);
  let s=Shape::new_sphere(0.05).unwrap(); let a=w.create_body(&s,&BodySettings::new_static().object_layer(l.fixed)).unwrap();
  let b=w.create_body(&s,&BodySettings::new_dynamic().position(RVec3::new(0.,-0.65,0.)).mass(kg+3.5*0.45).object_layer(l.ragdoll).allow_sleeping(false)).unwrap();
  let h=HingeConstraintSettings::new(RVec3::ZERO,Vec3::new(0.,0.,1.),Vec3::new(0.,-1.,0.)).motor(MotorSettings::default().spring(SpringSettings::FrequencyAndDamping{frequency:4.,damping:1.}).torque_limits(-torque,torque));
  let c=w.create_constraint(a,b,&h).unwrap(); { let mut c: ConstraintMut<HingeConstraint>=w.constraint_mut(c).unwrap(); c.set_motor_state(MotorState::Position); c.set_target_angle(1.5708).unwrap(); }
  for _ in 0..600 { w.step_with_collision_steps(1./60.,4).unwrap(); }
  println!("shoulder {torque} N·m, hand {kg} kg: arm at {:.0} deg", w.constraint(c).unwrap().current_angle().to_degrees()); } }
 let pt=|n:usize,s:f32|->Vec<Vec3>{ (0..n).map(|i|{let y=1.-2.*(i as f32+0.5)/n as f32; let r=(1.-y*y).sqrt(); let f=i as f32*2.39996; Vec3::new(r*f.cos()*s,y*s,r*f.sin()*s)}).collect()};
 for n in [16usize,64,200] { let p=pt(n,0.5); let a=Instant::now(); for _ in 0..50 { Shape::new_convex_hull(&p).unwrap(); } println!("hull {n} points: {:.3} ms",a.elapsed().as_secs_f64()*20.); }
 for g in [16usize,32,70] { let v:Vec<Vec3>=(0..=g).flat_map(|i|(0..=g).map(move|j|Vec3::new(i as f32*2./g as f32,((i*7+j*13)%5) as f32*0.005,j as f32*2./g as f32))).collect(); let m=g+1; let t:Vec<[u32;3]>=(0..g).flat_map(|i|(0..g).flat_map(move|j|{let a=(i*m+j) as u32;let b=a+m as u32;[[a,a+1,b],[a+1,b+1,b]]})).collect();
  let a=Instant::now(); for _ in 0..10 { Shape::new_mesh(&v,&t).unwrap(); } println!("mesh {} triangles: {:.2} ms",t.len(),a.elapsed().as_secs_f64()*100.); }
}
