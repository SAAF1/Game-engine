#![allow(dead_code)]
#[path="/home/user/Game-engine/.claude/worktrees/agent-af772e76a7d3822a4/crates/eng-physics/tests/common/mod.rs"]
mod common;
mod probes;
use common::*; use eng_core::*; use eng_physics::*;

pub fn mend(text:&str)->String{ let (h,b)=text.split_once('\n').unwrap();
 let s=b.bytes().fold(0xcbf2_9ce4_8422_2325u64,|s,b|(s^u64::from(b)).wrapping_mul(0x0100_0000_01b3));
 format!("{} {s:016x}\n{b}",h.rsplit_once(' ').unwrap().0)}
pub fn v(x:f64,y:f64,z:f64)->DVec3{DVec3::new(x,y,z)}
pub fn crate_at(p:DVec3)->BodyDesc{ body(BodyKind::Dynamic,Layer::Prop,cuboid(0.4,0.4,0.4),Pose{position:p,rotation:DQuat::IDENTITY},20.0)}
pub fn hills()->HeightGround{ HeightGround::from_fn(41,1.0,|x,z| 0.5*(x*0.3).sin()*(z*0.25).cos()) }
pub fn mesh()->Shape{ Shape::Mesh{vertices:vec![Vec3::new(-5.,0.,-5.),Vec3::new(5.,0.,-5.),Vec3::new(5.,1.,5.),Vec3::new(-5.,1.,5.),Vec3::new(0.,2.,0.)],triangles:vec![[0,4,1],[1,4,2],[2,4,3],[3,4,0]]}}
pub struct Rich{ pub w:World, pub tick:u32, pub hull:BodyId, pub plat:BodyId, pub people:Vec<CharacterId>, pub ground:Vec<(BodyId,Shape)>, pub crates:Vec<BodyId>}
impl Rich{
 pub fn new()->Self{ let mut w=World::new(); let mut ground=vec![];
  let hull=boxes(BodyKind::Dynamic,Layer::Hull,&[(v(-6.,-1.,-10.),v(6.,0.,10.)),(v(-6.,0.,-10.),v(-5.8,1.5,10.)),(v(5.8,0.,-10.),v(6.,1.5,10.)),(v(-6.,0.,-10.),v(6.,1.5,-9.8)),(v(-6.,0.,9.8),v(6.,1.5,10.)),(v(-2.,0.,-6.2),v(2.,3.,-6.)),(v(-2.,2.85,-8.),v(2.,3.,-6.))]);
  let hull=w.add_body(&BodyDesc{mass:200_000.,..hull}).unwrap();
  w.add_ladder(hull,&LadderDesc{bottom:v(0.,0.,-5.95),top:v(0.,3.,-5.95),facing:DVec3::Z,width:0.6}).unwrap();
  let g=Shape::Ground(hills()); let id=w.add_body(&body(BodyKind::Static,Layer::World,g.clone(),at(60.,0.,0.),0.)).unwrap(); ground.push((id,g));
  let g=mesh(); let id=w.add_body(&body(BodyKind::Static,Layer::World,g.clone(),at(-40.,0.,0.),0.)).unwrap(); ground.push((id,g));
  w.add_body(&body(BodyKind::Static,Layer::World,cuboid(20.,0.5,20.),at(0.,-0.5,60.),0.)).unwrap();
  let plat=w.add_body(&boxes(BodyKind::Kinematic,Layer::World,&[(v(-3.,-0.2,-3.),v(0.,0.,3.)),(v(0.,-0.2,-3.),v(3.,0.,3.))])).unwrap(); w.set_pose(plat,at(0.,0.5,60.)).unwrap();
  w.add_body(&BodyDesc{layer:Layer::Sensor,..body(BodyKind::Static,Layer::Sensor,cuboid(2.,2.,2.),at(0.,1.,0.),0.)}).unwrap();
  let mut crates=vec![];
  for i in 0..8{ crates.push(w.add_body(&crate_at(v(f64::from(i/4)*1.5-1.,0.41+0.81*f64::from(i%4),2.))).unwrap());}
  for i in 0..4{ crates.push(w.add_body(&crate_at(v(58.+f64::from(i)*1.3,1.5,1.))).unwrap());}
  for i in 0..2{ crates.push(w.add_body(&crate_at(v(-41.+f64::from(i)*1.3,2.5,1.))).unwrap());}
  for i in 0..3{ crates.push(w.add_body(&crate_at(v(-1.+f64::from(i)*1.0,1.0,60.))).unwrap());}
  crates.push(w.add_body(&crate_at(v(12.,0.41,62.))).unwrap());
  // odd shapes: hull, capsule, compound crate, offset com
  crates.push(w.add_body(&body(BodyKind::Dynamic,Layer::Prop,Shape::Hull{points:vec![Vec3::new(0.,0.6,0.),Vec3::new(0.5,-0.3,0.5),Vec3::new(-0.5,-0.3,0.5),Vec3::new(0.,-0.3,-0.6)]},at(3.,1.,-3.),30.)).unwrap());
  crates.push(w.add_body(&body(BodyKind::Dynamic,Layer::Prop,Shape::Capsule{half_height:0.3,radius:0.2},at(3.,1.,0.),30.)).unwrap());
  let mut c=boxes(BodyKind::Dynamic,Layer::Prop,&[(v(-0.5,-0.3,-0.3),v(0.,0.3,0.3)),(v(0.,-0.3,-0.3),v(0.5,0.1,0.3))]); c.mass=40.; c.pose=at(-3.,1.,3.); c.center_of_mass=Some(v(0.1,-0.1,0.)); crates.push(w.add_body(&c).unwrap());
  let mut people=vec![]; for p in [v(0.,0.,-5.4),v(3.,0.,3.),v(-4.,0.,6.),v(60.,1.,5.),v(0.,0.5,61.)]{ people.push(w.add_character(&CharacterDesc{height:1.8,radius:0.3,mass:80.,position:p}).unwrap()); }
  Self{w,tick:0,hull,plat,people,ground,crates}}
 pub fn drive(&mut self){ let t=f64::from(self.tick)*DT;
  for (x,z) in [(-5.,-9.),(5.,-9.),(-5.,9.),(5.,9.)]{ let s=self.w.body(self.hull).unwrap(); let p=s.pose.point_to_world(v(x,-0.5,z)); let sea=0.5*(t*0.8+x*0.1+z*0.15).sin(); let sp=s.motion.at(p,s.center_of_mass).y;
   let f=DVec3::Y*(200_000.*GRAVITY/4.+250_000.*(sea-0.5-p.y)-60_000.*sp); let _=self.w.add_force(self.hull,ForceAt{force:f,point:p}); }
  let _=self.w.move_kinematic(self.plat,Pose{position:v(1.5*(t*0.5).sin(),0.5+0.4*(t).sin(),60.),rotation:DQuat::from_rotation_y(0.2*(t*0.3).sin())});
  for (i,id) in self.people.clone().into_iter().enumerate(){ let mut d=Dice::new(u64::from(self.tick/45)*10+i as u64); let h=d.between(0.,6.283); let walk=v(h.cos(),0.,h.sin())*if d.chance(0.7){1.4}else{0.};
   let inp= if i==0 {CharacterInput{climb:Some([0.5,0.5,0.,0.5,0.5,-0.5,-0.5][(self.tick as usize/150)%7]),..Default::default()}} else {CharacterInput{walk,height:if i==1||d.chance(0.3){Some(1.2)}else{None},jump:d.chance(0.2)&&self.tick%45==0,climb:None}};
   let _=self.w.set_character_input(id,inp);}
  if self.tick%60==20 { if let Ok(id)=self.w.add_body(&ball(v(-4.,1.,2.),v(60.,0.,3.))) {self.crates.push(id);} if let Ok(id)=self.w.add_body(&ball(v(50.,1.,1.),v(200.,-3.,0.))){self.crates.push(id);} if self.crates.len()>30{ let g=self.crates.remove(20); let _=self.w.remove_body(g);} }
 }
 pub fn step(&mut self)->Result<(),PhysicsError>{ self.drive(); self.tick+=1; self.w.step() }
 pub fn all(&self)->String{ let b:Vec<_>=(0..400).map(BodyId).filter_map(|i|Some((i,self.w.body(i).ok()?))).collect(); let p:Vec<_>=(0..400).map(CharacterId).filter_map(|i|Some((i,self.w.character(i).ok()?))).collect(); format!("{b:?} {p:?} {:?}",self.w.contacts())}
 pub fn load(&self,t:&str)->Result<(Self,bool),PhysicsError>{ let g=&self.ground; let l=World::load(t,&|id|g.iter().find(|(i,_)|*i==id).map(|(_,s)|s.clone()))?;
  Ok((Self{w:l.world,tick:self.tick,hull:self.hull,plat:self.plat,people:self.people.clone(),ground:self.ground.clone(),crates:self.crates.clone()},l.exact))}
}
fn pick(d:&mut Dice,n:usize)->usize{ (d.between(0.,n as f64) as usize).min(n-1)}
/// positions of jolt hex blobs in text
pub fn blobs(t:&str)->Vec<(usize,usize)>{ let mut o=vec![]; let j=t.find("made_by").unwrap(); let b=t.as_bytes(); let mut i=j; while i<b.len(){ if b[i]==b'"'{ let e=i+1+t[i+1..].find('"').unwrap(); let s=&t[i+1..e]; if s.len()>60&&s.bytes().all(|c|c.is_ascii_hexdigit()){o.push((i+1,e));} i=e+1;} else {i+=1;} } o}
pub fn mutate(t:&str,bl:&[(usize,usize)],d:&mut Dice)->String{ let mut b=t.as_bytes().to_vec(); let start=t.find('\n').unwrap()+1; let mut s;
 let n=1+pick(d,3);
 if d.chance(0.6){ // jolt words
  for _ in 0..n{ let (a,e)=if d.chance(0.7){bl[0]}else{bl[pick(d,bl.len())]}; let w=(e-a)/2; 
   let off=1+4*pick(d,(w-4)/4); let off=if d.chance(0.8){off}else{pick(d,w-4)}; 
   let val:u32=match pick(d,12){0=>f32::MAX.to_bits(),1=>(-f32::MAX).to_bits(),2=>1e20f32.to_bits(),3=>1e-40f32.to_bits(),4=>0,5=>1,6=>u32::MAX,7=>f32::NAN.to_bits(),8=>1e6f32.to_bits(),9=>(-1e10f32).to_bits(),10=>0x7f000000,_=>pick(d,1<<30) as u32*4+1};
   if d.chance(0.5){ for (i,x) in val.to_le_bytes().iter().enumerate(){ let h=format!("{x:02x}"); let p=a+2*(off+i); if p+2<=e {b[p..p+2].copy_from_slice(h.as_bytes());}} } else { let p=a+2*pick(d,w); let h=format!("{:02x}",pick(d,256)); b[p..p+2].copy_from_slice(h.as_bytes()); } }
  s=String::from_utf8(b).unwrap();
 } else { s=t.to_string(); for _ in 0..n { // replace a number token in the text part
   let jolt=s.find("made_by").unwrap_or(s.len()-2); let mut p=start+pick(d,jolt-start); let sb=s.as_bytes(); while p<jolt&&!sb[p].is_ascii_digit(){p+=1;} let mut a=p; while a>start&&(sb[a-1].is_ascii_digit()||b"-.e".contains(&sb[a-1])){a-=1;} let mut e=p; while e<s.len()&&(sb[e].is_ascii_digit()||b"-.e".contains(&sb[e])){e+=1;}
   let r=["0","-1","1e999","-1e999","1e300","-1e300","1e38","1e-300","4294967295","18446744073709551615","1","2","3","8388609","0.0","1e6","499.0","-0.0","1e19","16777217","2147483647"][pick(d,21)]; s.replace_range(a..e,r); }
   if d.chance(0.1){ for (a,b) in [("true","false"),("Dynamic","Static"),("Static","Dynamic"),("Kinematic","Dynamic"),("Prop","Hull"),("Sensor","World")]{ if d.chance(0.3){ s=s.replacen(a,b,1+pick(d,5)); } } }
 }
 mend(&s)}
pub fn note(s:&str){ use std::io::Write; let mut f=std::fs::OpenOptions::new().append(true).create(true).open(std::env::var("FZLOG").unwrap_or("/dev/stderr".into())).unwrap(); writeln!(f,"{s}").unwrap(); }
fn main(){ let a:Vec<String>=std::env::args().collect(); match a[1].as_str(){
 "fuzz"=>{ let (from,to):(u64,u64)=(a[2].parse().unwrap(),a[3].parse().unwrap()); let verbose=a.len()>4;
   let mut r=Rich::new(); for _ in 0..137{r.step().unwrap();} let saves:Vec<(Rich,String)>={ let mut o=vec![]; for _ in 0..4{ let t=r.w.save().unwrap(); o.push((r.load(&t).unwrap().0,t)); for _ in 0..61{r.step().unwrap();} } o};
   let (mut ok,mut ex,mut er,mut pan,mut serr,mut resave,mut nan)=(0,0,0,0,0,0,0); 
   for c in from..to{ let mut d=Dice::new(c); let (base,t)=&saves[(c%4) as usize]; let m=mutate(t,&blobs(t),&mut d); if verbose{std::fs::write(&a[4],&m).unwrap();}
    unsafe{libc::alarm(20)}; std::fs::write(format!("{}.cur",std::env::var("FZLOG").unwrap()),format!("{c}")).unwrap();
    let start=std::time::Instant::now();
    let res=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{ match base.load(&m){ Err(_)=>(0,false,false,false), Ok((mut w,e))=>{ let mut bad=false; for _ in 0..40{ if w.step().is_err(){bad=true;} } let s=w.all(); let nn=s.contains("NaN")||s.contains("inf"); let rs=w.w.save().is_err(); let _=w.w.cast_ray(v(0.,5.,0.),v(0.,-5.,0.),&[]); (if e{2}else{1},bad,rs,nn)}}}));
    let el=start.elapsed(); if el.as_secs_f64()>2.0{ note(&format!("SLOW case {c}: {el:?}")); }
    match res{ Err(_)=>{pan+=1; note(&format!("PANIC case {c}"));} Ok((0,..))=>er+=1, Ok((k,b,rs,nn))=>{ok+=1; if k==2{ex+=1;} if b{serr+=1;} if rs{resave+=1;} if nn {nan+=1;}} } }
   println!("{from}..{to}: refused {er}, loaded {ok} (exact {ex}), panics {pan}; of the loaded: step errors {serr}, can't save {resave}, NaN/inf seen {nan}"); }
 "one"=>{ let c:u64=a[2].parse().unwrap(); let _=c; let t=std::fs::read_to_string(&a[3]).unwrap(); let r=Rich::new(); match r.load(&t){Err(e)=>println!("refused {e}"),Ok((mut w,e))=>{println!("loaded exact={e}"); for i in 0..40{ if let Err(e)=w.step(){println!("step {i}: {e}");} } println!("done")}} }
 p=>probes::run(p,&a[2..]) } }
