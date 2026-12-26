#![allow(warnings)]
use eng_audio::*; use eng_core::*; use eng_physics::*;
const BANK: &str = include_str!("../banks/plain.sounds.ron");
fn at(x: f64, y: f64, z: f64) -> Pose { Pose { position: DVec3::new(x, y, z), ..Pose::IDENTITY } }
fn bx(x: f32, y: f32, z: f32) -> Shape { Shape::Box { half: Vec3::new(x, y, z) } }
fn fixed(shape: Shape, pose: Pose) -> BodyDesc { BodyDesc { kind: BodyKind::Static, layer: Layer::World, shape, pose, motion: Motion::default(), mass: 0.0, center_of_mass: None, friction: 0.6, restitution: 0.0, continuous: false } }
fn loose(shape: Shape, pose: Pose, mass: f64) -> BodyDesc { BodyDesc { kind: BodyKind::Dynamic, layer: Layer::Prop, mass, ..fixed(shape, pose) } }
fn vel(mut d: BodyDesc, v: DVec3, w: DVec3) -> BodyDesc { d.motion = Motion { linear: v, angular: w }; d }
fn ball(r: f32, p: Pose, m: f64) -> BodyDesc { loose(Shape::Sphere { radius: r }, p, m) }
struct S { w: World, f: Foley, people: Vec<CharacterId>, tick: u64, ev: Vec<(u64, f64, [String;2], DVec3, Vec<BodyId>)>, st: Vec<(u64,f64,String)>, raw: Vec<(u64, f64)> }
impl S {
  fn new() -> S { let b = Bank::from_ron(BANK).unwrap(); S { w: World::new(), f: Foley::new(&b), people: vec![], tick: 0, ev: vec![], st: vec![], raw: vec![] } }
  fn add(&mut self, d: &BodyDesc, m: &str) -> BodyId { let id = self.w.add_body(d).unwrap(); if m != "" { self.f.made_of(id, m).unwrap(); } id }
  fn person(&mut self, p: DVec3) -> CharacterId { let id = self.w.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: p }).unwrap(); self.people.push(id); id }
  fn step(&mut self) { self.w.step().unwrap(); self.tick += 1;
    for c in self.w.contacts().iter().filter(|c| c.started && c.impulse > 0.0) { self.raw.push((self.tick, c.impulse)); }
    let p = self.people.clone();
    for e in self.f.listen(&self.w, &p, self.tick) { match e.kind { Kind::Impact { materials, impulse } => self.ev.push((self.tick, impulse, materials, e.position, e.bodies)), Kind::Named { sound, strength } => self.st.push((self.tick, strength, sound)) } } }
  fn run(&mut self, s: f64) -> &mut S { for _ in 0..(s / DT).round() as usize { self.step(); } self }
  fn heard(&self) -> Vec<(u64, f64)> { self.ev.iter().filter(|e| e.1 >= 2.0).map(|e| (e.0, (e.1*10.0).round()/10.0)).collect() }
  fn top(&self) -> f64 { self.ev.iter().map(|e| e.1).fold(0.0, f64::max) }
  fn rawtop(&self) -> f64 { self.raw.iter().map(|e| e.1).fold(0.0, f64::max) }
}
fn planks(w: f64, n: i32) -> Shape { Shape::Compound { parts: (-n..n).map(|i| (at(i as f64 * w, -0.5, 0.0), bx(w as f32 / 2.0, 0.5, 20.0))).collect() } }
fn mesh(h: impl Fn(f64,f64)->f64) -> Shape { let c = |x: i32, z: i32| Vec3::new(x as f32, h(x as f64, z as f64) as f32, z as f32); let mut v = vec![];
  for x in -40..40 { for z in -5..5 { v.extend([c(x,z),c(x,z+1),c(x+1,z)]); v.extend([c(x+1,z),c(x,z+1),c(x+1,z+1)]); } }
  let t = (0..v.len() as u32/3).map(|i| [3*i,3*i+1,3*i+2]).collect(); Shape::Mesh { vertices: v, triangles: t } }
fn hg(h: impl Fn(f64,f64)->f64) -> Shape { Shape::Ground(HeightGround::from_fn(81, 1.0, h)) }

#[test] fn r1_rolling() {
  let mut separate = |s: &mut S| for i in -150..150 { s.add(&fixed(bx(0.125, 0.5, 20.0), at(i as f64 * 0.25, -0.5, 0.0)), "stone"); };
  for g in 0..5 { for shape in 0..3 { for v in [0.5, 2.0, 4.0, 6.0, 10.0, 15.0] { for r in [0.1f32, 0.3, 1.0] { for m in [5.0, 5000.0] { if v / r as f64 > 45.0 { continue; }
    let mut s = S::new();
    match g { 0 => { s.add(&fixed(hg(|_,_|0.0), Pose::IDENTITY), "stone"); } 1 => { s.add(&fixed(mesh(|_,_|0.0), Pose::IDENTITY), "stone"); } 2 => { s.add(&fixed(planks(0.5, 80), Pose::IDENTITY), "stone"); } 3 => separate(&mut s), _ => { s.add(&fixed(hg(|_,_|0.0), Pose{rotation: DQuat::from_rotation_z(-0.1), ..Pose::IDENTITY}), "stone"); } }
    let sh = match shape { 0 => Shape::Sphere { radius: r }, 1 => Shape::Capsule { half_height: r, radius: r }, _ => { Shape::Hull { points: (0..32).flat_map(|i| { let a = i as f32 * std::f32::consts::TAU / 32.0; [-r, r].map(|y| Vec3::new(r*a.cos(), y, r*a.sin())) }).collect() } } };
    let rot = if shape == 0 { DQuat::IDENTITY } else { DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2) };
    let y0 = if g == 4 { 15.0f64*0.1f64.tan() + r as f64/0.1f64.cos() } else { r as f64 };
    let b = s.add(&vel(loose(sh, Pose { rotation: rot, ..at(-15.0, y0, 0.31) }, m), DVec3::X * v, DVec3::NEG_Z * v / r as f64), "wood");
    s.run(5.0); let e = s.heard(); let lim = m * 0.3;
    if !e.is_empty() { println!("ground {g} shape {shape} v {v} r {r} m {m}: {} thuds top {:.1} Ns ({:.2} m/s) raw {}x{:.1}  first {:?}", e.len(), s.top(), s.top()/m, s.raw.len(), s.rawtop(), &e[..e.len().min(4)]); }
  }}}}}
}
#[test] fn r2_planks() {
  for w in [6.0, 0.4, 0.2, 0.1, 0.05] { for two in ["wood", "stone"] { for tilt in [0.0, 0.05] { let mut s = S::new(); let n = (6.0f64/w).round() as i32;
    for i in 0..n { s.add(&fixed(bx(w as f32/2.0, 0.5, 3.0), at((i as f64+0.5)*w-3.0, -0.5, 0.0)), if i%2==0 {"wood"} else {two}); }
    s.add(&loose(bx(0.4,0.4,0.4), Pose{rotation: DQuat::from_rotation_z(tilt), ..at(0.03,1.4,0.0)}, 40.0), "wood"); s.run(1.5);
    println!("planks {w} {two} tilt {tilt}: {:?}", s.heard()); }}}
  // loose planks on beams
  let mut s = S::new(); s.add(&fixed(bx(50.,0.5,50.), at(0.,-0.5,0.)), "stone");
  for z in [-1.0,1.0] { s.add(&fixed(bx(3.,0.1,0.1), at(0.,0.1,z)), "stone"); }
  for i in 0..20 { s.add(&loose(bx(0.095,0.02,1.2), at(i as f64*0.2-2.0,0.22,0.), 5.0), "wood"); }
  s.run(1.0); println!("loose planks lie: {:?}", s.heard()); s.add(&loose(bx(0.4,0.4,0.4), at(0.03,1.64,0.0), 40.0), "wood"); s.run(1.5); println!("crate on loose planks: {:?}", s.heard());
}
#[test] fn r3_board() {
  // where sound is, who is excluded, how blocked
  for (name, gap, thick, beams) in [("on ground",0.0,0.05,false),("on battens 3 cm",0.03,0.05,true),("on trestles 0.5 m",0.5,0.05,true)] { for (hm, bm) in [(500.0,30.0),(40.0,40.0),(30.0,500.0)] {
    let mut s = S::new(); let g = s.add(&fixed(bx(50.,1.,50.), at(0.,-1.,0.)), "grass");
    if beams { for x in [-0.55,0.55] { s.add(&fixed(bx(0.05,gap as f32/2.0,0.6), at(x,gap/2.0,0.)), "grass"); } }
    let board = s.add(&loose(bx(0.6,thick as f32/2.0,0.6), at(0.,gap+thick/2.0,0.), bm), "wood");
    let heavy = s.add(&loose(bx(0.4,0.4,0.4), at(0.,gap+thick+0.41+1.0,0.), hm), "stone");
    let mut n = 0;
    for _ in 0..80 { s.step(); while n < s.ev.len() { let e = s.ev[n].clone(); n += 1; if e.1 < 2.0 { continue; }
      let sp = Physical { world: &s.w, ignore: &[] }; let b = |p: DVec3| sp.blocked(p, e.3, &e.4);
      let bodies: Vec<_> = e.4.iter().map(|i| if *i==board {"board"} else if *i==heavy {"heavy"} else {"?"}).collect();
      println!("{name} top {hm} board {bm}: tick {} {:.0} Ns {:?} y {:.3} makes {bodies:?} blocked side {:.2} above {:.2} far {:.2}", e.0, e.1, e.2, e.3.y, b(DVec3::new(0.,1.7,3.62)), b(DVec3::new(0.,5.,0.)), b(DVec3::new(20.,1.7,0.))); } } }}
}
#[test] fn r4_jump() { for rises in [0.0,2.0,3.0,-2.0,-4.0] { for accel in [0.0] { let mut s = S::new(); let d = s.add(&BodyDesc{kind: BodyKind::Kinematic, layer: Layer::Hull, mass:1e5, ..fixed(bx(5.,0.5,5.), at(0.,-0.5,0.))}, "wood"); let who = s.person(DVec3::ZERO);
  for i in 0..200 { s.w.move_kinematic(d, at(0., (i+1) as f64*DT*rises-0.5, 0.)).unwrap(); s.w.set_character_input(who, CharacterInput{jump: i==60, ..Default::default()}).unwrap(); s.step(); } println!("deck {rises}: {:?}", s.st); }}}
#[test] fn r5_steps() { for v in [1.5,4.0,6.0] { for w in [60.0,0.1,0.25,1.0] { for moving in [false,true] { let mut s = S::new(); let mut ids = vec![];
  for i in 0..(60.0f64/w).round() as i32 { let d = fixed(bx(w as f32/2.0,0.5,1.0), at((i as f64+0.5)*w-2.0,-0.5,0.)); let d = if moving { BodyDesc{kind: BodyKind::Kinematic, layer: Layer::Hull, mass:1e4, ..d} } else { d }; ids.push(((i as f64+0.5)*w-2.0, s.add(&d,"wood"))); }
  let who = s.person(DVec3::ZERO); s.w.set_character_input(who, CharacterInput{walk: DVec3::X*v, ..Default::default()}).unwrap();
  for t in 0..360 { if moving { for (x,id) in &ids { s.w.move_kinematic(*id, at(x+3.0*(t+1) as f64*DT, -0.5+0.3*(t as f64*DT*2.0).sin(), 0.)).unwrap(); } } s.step(); }
  println!("v {v} planks {w} moving {moving}: {} steps, strengths {:.2}..{:.2}", s.st.len(), s.st.iter().map(|x|x.1).fold(9.,f64::min), s.st.iter().map(|x|x.1).fold(0.,f64::max)); }}}
}
fn floor(s: &mut S, m: &str) -> BodyId { s.add(&fixed(bx(100.,1.,100.), at(0.,-1.,0.)), m) }
// ball rolling off a ledge onto lower ground: same with and without spin
#[test] fn n1_ledge() {
  for shape in 0..2 { for r in [0.1f64, 0.2, 0.5, 1.0] { for v in [2.0, 4.0, 6.0, 10.0, 15.0] { if v/r > 45.0 { continue; } for h in [0.2, 0.5, 1.0, 2.0] {
    let mut out = vec![]; for spin in [1.0, 0.0, -1.0] { let (mut silent, mut n, mut top, mut raw) = (0, 0, 0.0f64, 0.0f64); for ph in 0..12 { let mut s = S::new(); floor(&mut s, "grass");
      // in the air just past the edge with the spin of rolling
      let sh = if shape==0 { Shape::Sphere{radius: r as f32} } else { Shape::Capsule{half_height: r as f32, radius: r as f32} };
      let rot = if shape==0 {DQuat::IDENTITY} else {DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2)};
      s.add(&vel(loose(sh, Pose{rotation: rot, ..at(-20.0, r+h+ph as f64*0.011, 0.)}, 50.0), DVec3::X*v, DVec3::NEG_Z*v/r*spin), "stone"); s.run(1.2); n+=1; if s.heard().is_empty() { silent+=1; } top += s.top()/12.0; raw += s.rawtop()/12.0; }
      out.push(format!("{silent}/{n} silent, mean {top:.0} of {raw:.0}")); }
    println!("shape {shape} r {r} v {v} drop {h}: spin fwd [{}] none [{}] back [{}]", out[0], out[1], out[2]); }}}}
}
// real ledge
#[test] fn n2_real_ledge() { for r in [0.2,0.5] { for v in [3.0,6.0,8.0] { for h in [0.3,0.6,1.2] { let mut o = vec![]; for ph in 0..8 { let mut s = S::new(); floor(&mut s, "grass"); s.add(&fixed(bx(10., h as f32/2.0, 5.), at(-10.,h/2.0,0.)), "wood");
  s.add(&vel(ball(r as f32, at(-3.0-ph as f64*0.03, h+r, 0.), 50.), DVec3::X*v, DVec3::NEG_Z*v/r), "stone"); s.run(3.0); o.push(format!("{:?}/{:.0}", s.heard().iter().map(|x|x.1 as i32).collect::<Vec<_>>(), s.rawtop())); } println!("r {r} v {v} ledge {h}: {}", o.join(" ")); }}}}
// boulder bounding down a hill
#[test] fn n3_hill() { for v0 in [2.0, 8.0] { for r in [0.3,0.6] { let mut s = S::new(); let f = |x: f64, z: f64| -0.45*x + 1.0*(x*0.35).sin() + 0.4*(x*0.9+z*0.5).cos(); s.add(&fixed(hg(f), Pose::IDENTITY), "grass"); let b = s.add(&vel(ball(r as f32, at(-35., f(-35.,0.)+r+0.1, 0.), 200.), DVec3::X*v0, DVec3::NEG_Z*v0/r), "stone");
  for _ in 0..600 { let bs = s.w.body(b).unwrap(); let n0 = s.raw.len(); let e0 = s.ev.len(); s.step(); let as_ = s.w.body(b).unwrap(); if as_.pose.position.x > 38.0 { break; } let dv = (as_.motion.linear - bs.motion.linear).length(); if s.raw.len() > n0 && dv > 1.0 || s.ev.len() > e0 { println!("v0 {v0} r {r} t {} speed {:.1} spin {:.0} change {:.1} m/s: raw {:.0} heard {:?}", s.tick, bs.motion.linear.length(), bs.motion.angular.length(), dv, s.raw[n0..].iter().map(|x|x.1).fold(0.,f64::max), s.ev[e0..].iter().map(|x|x.1 as i32).collect::<Vec<_>>()); } } }} }
// bends: rolls down slope to flat, valley and crest
#[test] fn n4_bends() { for slope in [0.05,0.1,0.2,0.4,0.8] { for v in [2.0,5.0,10.0] { let mut s = S::new(); s.add(&fixed(hg(|x,_| if x<0.0 {-x*slope} else {x*slope}), Pose::IDENTITY), "grass"); let r=0.4; let a=f64::atan(slope); let x0=-6.0; let d=DVec3::new(a.cos(),-a.sin(),0.);
  s.add(&vel(ball(r as f32, at(x0+r*a.sin(), -x0*slope+r*a.cos(), 0.3), 50.), d*v, DVec3::NEG_Z*v/r), "stone"); s.run(1.5); println!("V slope {slope} v {v}: heard {:?} raw {:.0}", s.heard(), s.rawtop()); }}}
// projectile with spin, swept
#[test] fn n5_swept() { for v in [20.0,60.0,150.0,400.0] { for ang in [10.0f64,30.0,90.0] { for w in [0.0,40.0,-40.0] { let mut o=vec![]; for ph in 0..6 { let mut s=S::new(); floor(&mut s,"grass"); let a=ang.to_radians(); let d=DVec3::new(a.cos(),-a.sin(),0.); let mut b=vel(ball(0.1, Pose{position: DVec3::new(0.,0.1,0.)-d*(5.0+ph as f64*v*DT/6.0), ..Pose::IDENTITY}, 10.), d*v, DVec3::Z*w); b.continuous=true; b.layer=Layer::Projectile; s.add(&b,"metal"); s.run(0.5); o.push(format!("{:.0}/{:.0}", s.top(), s.rawtop())); } println!("swept v {v} angle {ang} spin {w}: {} (real {:.0})", o.join(" "), 10.0*v*ang.to_radians().sin()); }}}}
// topple
#[test] fn n6_topple() { for (n,hx,hy,hz) in [("pole",0.05f32,2.0f32,0.05f32),("plank",0.1,1.5,0.02),("cupboard",0.4,1.0,0.3),("crate",0.4,0.4,0.4)] { for sep in [false] { let mut s=S::new(); floor(&mut s,"stone"); let b=s.add(&loose(bx(hx,hy,hz), at(0.,hy as f64,0.), 40.),"wood"); s.run(0.3); let b0=s.w.body(b).unwrap(); let push = (3.0*9.81*hy as f64*0.15f64).sqrt()+2.5*hx as f64; s.w.set_motion(b, Motion{linear: DVec3::X*push*0.8, angular: DVec3::NEG_Z*push*0.8/hy as f64}).unwrap();
  for _ in 0..240 { let o=s.w.body(b).unwrap(); let e0=s.ev.len(); s.step(); let k=s.w.body(b).unwrap(); let dw=(k.motion.angular-o.motion.angular).length(); if dw>0.8||s.ev.len()>e0 { println!("{n} t {} spin {:.2}->{:.2} vy {:.2}->{:.2} up {:.2} started {} heard {:?}", s.tick, o.motion.angular.length(), k.motion.angular.length(), o.motion.linear.y, k.motion.linear.y, (k.pose.rotation*DVec3::Y).y, s.w.contacts().iter().filter(|c|c.started).count(), s.ev[e0..].iter().map(|x|x.1 as i32).collect::<Vec<_>>()); } } }}}
#[test] fn m1_small_ball() { let mut sum = std::collections::BTreeMap::new();
 for g in ["height","mesh","compound planks","separate planks"] { for r in [0.05,0.1,0.15,0.2,0.3,0.5] { for v in [0.5,1.0,2.0,3.0,4.0,6.0,8.0] { if v/r>45.0 {continue;} for ph in 0..4 { let mut s=S::new();
  match g { "height" => {s.add(&fixed(hg(|_,_|0.0), Pose::IDENTITY),"stone");} "mesh" => {s.add(&fixed(mesh(|_,_|0.0), Pose::IDENTITY),"stone");} "compound planks" => {s.add(&fixed(planks(0.5,80), Pose::IDENTITY),"stone");} _ => for i in -100..100 { s.add(&fixed(bx(0.125,0.5,20.), at(i as f64*0.25,-0.5,0.)),"stone"); } }
  let b=s.add(&vel(ball(r as f32, at(-15.0+ph as f64*0.07, r, 0.31), 50.), DVec3::X*v, DVec3::NEG_Z*v/r),"wood"); let mut up=0.0f64; let mut det=vec![];
  for _ in 0..300 { let o=s.w.body(b).unwrap(); let e0=s.ev.len(); s.step(); let k=s.w.body(b).unwrap(); if s.tick>3 { up=up.max(k.pose.position.y-r); if s.ev.len()>e0 { det.push((s.tick, s.ev[e0].1 as i32, (o.motion.linear.y*100.).round()/100., (k.motion.linear.y*100.).round()/100., ((k.pose.position.y-r)*1000.).round()/1000.)); } } }
  let e=sum.entry((g,(r*100.0) as i32,(v*10.0) as i32)).or_insert((0,0,0.0f64,vec![])); e.0+=1; e.1+=det.len(); e.2=e.2.max(up); if e.3.is_empty() { e.3=det; } }}}}
 for (k,e) in sum { if e.1>0 { println!("{} r {} cm v {} dm/s: {} thuds in {} runs, highest {:.4} m; (tick,Ns,vy before,after,height) {:?}", k.0,k.1,k.2,e.1,e.0,e.2,&e.3[..e.3.len().min(3)]); } } }
#[test] fn m2_topple_detail() { for (n,hx,hy,hz) in [("pole",0.05f32,2.0f32,0.05f32),("plank",0.1,1.5,0.02),("mast",0.15,5.0,0.15),("cupboard",0.4,1.0,0.3)] { for slip in [0.6f32, 0.2] { for push in [0.5,1.0,2.0] { let mut s=S::new(); floor(&mut s,"stone"); let mut d=loose(bx(hx,hy,hz), at(0.,hy as f64,0.), 40.); d.friction=slip; let b=s.add(&d,"wood"); s.run(0.2); let w=push/hy as f64+0.0; s.w.set_motion(b, Motion{linear: DVec3::X*w*hy as f64, angular: DVec3::NEG_Z*w}).unwrap(); let mut worst=(0.0,0,0.0); let mut raws=vec![];
  for _ in 0..360 { let o=s.w.body(b).unwrap(); let r0=s.raw.len(); s.step(); for x in &s.raw[r0..] { raws.push((x.0,x.1 as i32)); } let k=s.w.body(b).unwrap(); let dw=(k.motion.angular-o.motion.angular).length()*hy as f64; if dw>worst.0 { worst=(dw,s.tick,(k.pose.rotation*DVec3::Y).y); } }
  println!("{n} friction {slip} push {push}: end up.y {:.2}; biggest tip-speed change {:.1} m/s at t {} ; physics blows {:?}; heard {:?}", (s.w.body(b).unwrap().pose.rotation*DVec3::Y).y, worst.0, worst.1, raws, s.heard()); }}}
}
#[test] fn m3_tumble() { // thrown long things
 for (n,hx,hy,hz) in [("pole",0.05f32,2.0f32,0.05f32),("plank",0.1,1.5,0.02),("mast",0.15,5.0,0.15)] { for w in [2.0,6.0,12.0] { for v in [0.0,8.0] { let (mut lost,mut hits)=(0,0); let mut ex=vec![]; let mut few=vec![]; for ph in 0..10 { let mut s=S::new(); floor(&mut s,"stone"); let b=s.add(&vel(loose(bx(hx,hy,hz), Pose{rotation: DQuat::from_rotation_z(ph as f64*0.3)*DQuat::from_rotation_x(0.1), ..at(0.,hy as f64+1.5,0.)}, 40.), DVec3::X*v, DVec3::NEG_Z*w),"wood");
  let mut silent=0; let mut last=0; for _ in 0..240 { let o=s.w.body(b).unwrap(); let r0=s.raw.len(); let e0=s.ev.len(); s.step(); let k=s.w.body(b).unwrap(); let dv=k.motion.linear-o.motion.linear; let real=40.0*(dv.y+0.1635).abs(); if real>40.0 { hits+=1; if !s.ev[e0.saturating_sub(1)..].iter().any(|e|s.tick-e.0<=15) { lost+=1; if ex.len()<3 { ex.push((ph,s.tick,real as i32,s.raw[r0..].iter().map(|x|x.1 as i32).collect::<Vec<_>>())); } } } } few.push(s.heard().len()); }
  println!("{n} spin {w} v {v}: {hits} steps with >40 Ns vertical, {lost} with nothing heard in the last 1/4 s, e.g. {ex:?}; events {few:?}"); }}}
}
#[test] fn p1_soft() { for h in [0.002,0.005,0.01,0.02,0.05,0.1] { for (n,sh) in [("box",bx(0.4,0.4,0.4)),("ball",Shape::Sphere{radius:0.4})] { let mut s=S::new(); floor(&mut s,"stone"); s.add(&loose(sh, at(0.,0.4+h,0.),100.),"wood"); s.run(1.0); println!("{n} dropped {h} m ({:.0} Ns real): heard {:?} raw {:.0}", 100.*(2.*9.81*h as f64).sqrt(), s.heard(), s.rawtop()); }}}
#[test] fn p2_glance_slide() { for v in [2.0,6.0,12.0] { for h in [0.05,0.3,1.0] { let mut o=vec![]; for ph in 0..6 { let mut s=S::new(); floor(&mut s,"stone"); s.add(&vel(loose(bx(0.4,0.4,0.4), at(-20.,0.4+h+ph as f64*0.01,0.),40.),DVec3::X*v,DVec3::ZERO),"wood"); s.run(1.0); o.push(format!("{:.0}/{:.0}", s.top(), s.rawtop())); } println!("crate sliding at {v} dropped {h}: {}", o.join(" ")); }}
 for v in [3.0,8.0,20.0] { for deg in [5.0f64,15.0,45.0] { let a=deg.to_radians(); let mut s=S::new(); s.add(&fixed(bx(50.,5.,0.5), at(0.,0.,-0.5)),"stone"); s.add(&vel(ball(0.2, at(-1.,0.,0.2+a.tan()*0.8),10.), DVec3::new(v*a.cos(),0.,-v*a.sin()),DVec3::ZERO),"metal"); s.run(1.0); println!("ball glances wall at {v} m/s {deg} deg: heard {:?} real {:.0}", s.heard(), 10.*v*a.sin()); }}}
#[test] fn p3_wall() { for same in [true,false] { for r in [0.1,0.3] { for v in [1.0,2.0,4.0] { for deg in [90.0f64,30.0] { for rest in [0.0f32,0.6] { let (mut miss,mut t)=(0,0.); let mut raw=0.; let mut n=vec![]; for ph in 0..8 { let mut s=S::new(); floor(&mut s,"stone"); s.add(&fixed(bx(0.5,3.,30.), at(3.5,3.,0.)), if same {"stone"} else {"wood"}); let a=deg.to_radians(); let d=DVec3::new(a.sin(),0.,a.cos()); let mut b=vel(ball(r as f32, at(1.0+ph as f64*0.01,r,0.),10.), d*v, DVec3::new(d.z,0.,-d.x)*v/r); b.restitution=rest; s.add(&b,"metal"); s.run(4.0); if s.heard().is_empty() {miss+=1;} t+=s.top()/8.; raw+=s.rawtop()/8.; n.push(s.heard().len()); } println!("rolling r {r} v {v} at wall {deg} deg bounce {rest} same {same}: silent {miss}/8, mean {t:.1} of {raw:.1}, real {:.0}, events {n:?}", 10.*v*deg.to_radians().sin()); }}}}}}
#[test] fn p4_two() { for (ma,mb) in [(10.,10.),(1.,100.),(5000.,0.5)] { for (va,vb) in [(4.,-4.),(8.,2.),(0.,-6.)] { for h in [0.,2.] { let mut s=S::new(); floor(&mut s,"stone"); let a=s.add(&vel(loose(bx(0.3,0.3,0.3), at(-1.,0.3+h,0.),ma),DVec3::X*va,DVec3::ZERO),"wood"); let b=s.add(&vel(loose(bx(0.3,0.3,0.3), at(1.,0.3+h,0.),mb),DVec3::X*vb,DVec3::ZERO),"metal"); s.run(0.4); let e:Vec<_>=s.ev.iter().map(|e| (e.0,(e.1*10.).round()/10.,e.2.join("+"), if e.4[0]==a {"a"} else {"b"})).collect(); println!("a {ma} kg {va} m/s, b {mb} kg {vb} m/s, air {h}: {e:?} raw {:.1} real {:.1}", s.rawtop(), (va-vb)*ma*mb/(ma+mb)); }}}}
#[test] fn p5_masses() { for m in [0.05,0.5,5.,5e3,5e5,9e6] { let mut s=S::new(); floor(&mut s,"stone"); s.add(&loose(bx(0.2,0.2,0.2), at(0.,1.2,0.),m),"metal"); s.run(1.5); println!("{m} kg from 1 m: {:?} real {:.2}", s.ev.iter().map(|e|(e.0,e.1)).collect::<Vec<_>>(), m*4.43); }}
#[test] fn p6_sixty() { let go=|| { let mut s=S::new(); floor(&mut s,"stone"); for i in 0..60 { s.add(&loose(bx(0.4,0.4,0.4), at((i%10) as f64*1.2,2.4,(i/10) as f64*1.2),40.),"wood"); } s.run(2.0); s }; let s=go(); let t=go(); println!("60 crates apart: {} events, ticks {:?}..{:?}, top {:.0}", s.ev.len(), s.ev.iter().map(|e|e.0).min(), s.ev.iter().map(|e|e.0).max(), s.top()); assert!(s.ev.len()==t.ev.len() && s.ev.iter().zip(&t.ev).all(|(a,b)| a.0==b.0&&a.1.to_bits()==b.1.to_bits()&&a.3==b.3&&a.4==b.4));
  let go=|| { let mut s=S::new(); floor(&mut s,"stone"); for i in 0..60 { s.add(&loose(bx(0.4,0.4,0.4), Pose{rotation:DQuat::from_rotation_x(i as f64),..at((i%3) as f64*0.9,1.0+(i/9) as f64*1.2,((i/3)%3) as f64*0.9)},40.),["wood","metal"][i%2]); } let who=s.person(DVec3::new(5.,0.,0.)); s.w.set_character_input(who, CharacterInput{walk:DVec3::X*2.,..Default::default()}).unwrap(); s.run(10.0); s }; let s=go(); let t=go(); assert!(s.ev.len()==t.ev.len() && s.st.len()==t.st.len() && s.ev.iter().zip(&t.ev).all(|(a,b)| a.0==b.0&&a.1.to_bits()==b.1.to_bits()&&a.3==b.3&&a.4==b.4)); let late=s.ev.iter().filter(|e|e.0>400).count(); println!("heap of 60: {} events, {} after 6.7 s, same bits", s.ev.len(), late); }
#[test] fn p7_cost() { for (n,stat) in [(200,1),(200,3000)] { let mut s=S::new(); floor(&mut s,"stone"); for i in 1..stat { s.add(&fixed(bx(0.1,0.1,0.1), at(-50.+(i%60) as f64,0.1,-60.-(i/60) as f64)),"stone"); } for i in 0..n { s.add(&loose(bx(0.4,0.4,0.4), at((i%20) as f64*1.0,0.5+(i/100) as f64*1.2,(i/20%5) as f64*1.1),40.),"wood"); let p=s.person(DVec3::new(-40.+(i%20) as f64*1.5,0.,(i/20) as f64*2.0)); s.w.set_character_input(p, CharacterInput{walk:DVec3::X*2.,..Default::default()}).unwrap(); }
  let (mut f,mut p,mut worst)=(0.,0.,0.0f64); let ppl=s.people.clone(); for t in 0..300 { let a=std::time::Instant::now(); s.w.step().unwrap(); let b=std::time::Instant::now(); let e=s.f.listen(&s.w,&ppl,t+1); std::hint::black_box(&e); let c=std::time::Instant::now(); p+=(b-a).as_secs_f64(); let x=(c-b).as_secs_f64(); f+=x; worst=worst.max(x); } println!("{n} people {n} things {stat} fixed: listen {:.3} ms mean, {:.3} worst; physics {:.2} ms", f/0.3, worst*1e3, p/0.3); }}
#[test] fn p8_corridor() { for (w,v) in [(1.0,8.0),(1.0,5.0),(2.0,12.0),(3.0,5.0)] { for same in [true,false] { let mut s=S::new(); for (i,x) in [-1.,1.].into_iter().enumerate() { s.add(&fixed(bx(0.5,20.,20.), at(x*(w/2.+0.5),0.,0.)), if same||i==0 {"stone"} else {"wood"}); } let mut b=vel(ball(0.1,at(0.,10.,0.),5.),DVec3::X*v,DVec3::ZERO); b.restitution=0.9; s.add(&b,"metal"); s.run(1.0); let real=s.raw.iter().filter(|x|x.1>2.).map(|x|(x.0,x.1 as i32)).collect::<Vec<_>>(); println!("ball between two walls {w} m apart at {v}, same material {same}: heard {:?} physics {real:?}", s.heard()); }}
 // falls on ground, then into a wall of the same stuff
 for d in [0.3,0.6,1.0] { let mut s=S::new(); floor(&mut s,"stone"); s.add(&fixed(bx(0.5,3.,5.),at(5.,3.,0.)),"stone"); s.add(&vel(loose(bx(0.3,0.3,0.3),at(4.2-d-4.*0.3,0.3+0.45,0.),40.),DVec3::X*4.,DVec3::ZERO),"wood"); s.run(1.5); println!("crate lands, slides into wall: heard {:?} physics {:?}", s.heard(), s.raw.iter().filter(|x|x.1>10.).map(|x|(x.0,x.1 as i32)).collect::<Vec<_>>()); } }
#[test] fn p9_undeclared() { for g in 0..2 { let mut s=S::new(); s.add(&fixed(if g==0 {hg(|_,_|0.0)} else {planks(0.5,80)}, Pose::IDENTITY),""); s.add(&vel(ball(0.2,at(-15.,0.2,0.3),50.),DVec3::X*6.,DVec3::NEG_Z*30.),"wood"); s.run(4.); println!("ground without a material: {} thuds {:.0} Ns; ", s.heard().len(), s.top());
  // a fresh listener as after loading
  let mut s=S::new(); s.add(&fixed(if g==0 {hg(|_,_|0.0)} else {planks(0.5,80)}, Pose::IDENTITY),"stone"); s.add(&vel(ball(0.2,at(-15.,0.2,0.3),50.),DVec3::X*6.,DVec3::NEG_Z*30.),"wood"); s.run(1.0); println!("spawned rolling: {:?}", s.heard()); }}
#[test] fn q1_ship() { for compound in [false,true] { for (amp,per) in [(1.0,4.0),(2.0,3.0),(1.5,1.6)] { for steady in [true,false] { let mut s=S::new(); let sh= if compound { Shape::Compound{parts:(-20..20).map(|i|(at(i as f64*0.25,-0.5,0.),bx(0.125,0.5,5.))).collect()} } else {bx(5.,0.5,5.)}; let off=if compound {0.0} else {-0.5}; let d=s.add(&BodyDesc{kind:BodyKind::Kinematic,layer:Layer::Hull,mass:1e5,..fixed(sh,at(0.,off,0.))},"wood");
  let c=s.add(&loose(bx(0.4,0.4,0.4),at(0.,if steady {0.4} else {2.4},0.),40.),"stone"); let mut det=vec![]; let w=std::f64::consts::TAU/per; let mut real=vec![];
  for i in 0..480 { let t=(i+1) as f64*DT; let ph=0.0; let y=amp*((w*t+ph).cos()-1.0)*-1.0; s.w.move_kinematic(d, Pose{rotation:DQuat::from_rotation_z(0.1*(w*t).sin()),..at(0.,off+y,0.)}).unwrap(); let o=s.w.body(c).unwrap(); let od=s.w.body(d).unwrap(); let e0=s.ev.len(); s.step(); let k=s.w.body(c).unwrap(); let dv=((k.motion.linear.y-o.motion.linear.y)+0.16)*40.; if dv>40. { real.push((s.tick,dv as i32)); } for e in &s.ev[e0..] { if e.1>=2. { det.push((e.0,e.1 as i32,(k.motion.linear.y*10.).round()/10., (od.motion.linear.y*10.).round()/10.)); } } }
  println!("ship compound {compound} heave {amp} m every {per} s (peak {:.1} g), lies there {steady}: heard {det:?}; crate pushed >40 Ns at {real:?}", amp*w*w/9.81); }}}}
#[test] fn t1_seesaw() { for f in [0.03,0.05,0.1,0.3] { for off in [0.0,0.4,0.8] { for bm in [5.0,30.0] { let mut s=S::new(); floor(&mut s,"grass"); s.add(&fixed(bx(0.05,f as f32/2.,0.5),at(0.,f/2.,0.)),"stone"); let board=s.add(&loose(bx(1.2,0.025,0.5),at(0.,f+0.025,0.),bm),"wood"); s.run(1.0); s.ev.clear(); let heavy=s.add(&loose(bx(0.3,0.3,0.3),at(off,f+0.05+0.3+1.0,0.),500.),"stone"); let mut n=0; let mut o=vec![];
 for _ in 0..60 { s.step(); while n<s.ev.len() { let e=s.ev[n].clone(); n+=1; if e.1<2. {continue;} let sp=Physical{world:&s.w,ignore:&[]}; let b=|p:DVec3| (sp.blocked(p,e.3,&e.4)*100.).round()/100.; o.push((e.0-60,e.1 as i32,e.2.join("+"),(e.3.y*100.).round()/100.,if e.4[0]==heavy{"heavy"}else{"board"},b(DVec3::new(0.,1.7,4.)),b(DVec3::new(4.,1.7,0.)),b(DVec3::new(0.,5.,0.)))); }} println!("pivot {f} off {off} board {bm} kg: (t,Ns,mat,y,who,blocked z,x,above) {o:?}"); }}}}
#[test] fn t2_glance() { for v in [8.0,20.0,40.0] { for deg in [5.0f64,15.0,45.0] { for w in [0.0,20.0,-20.0] { let a=deg.to_radians(); let mut o=vec![]; for ph in 0..5 { let mut s=S::new(); s.add(&fixed(bx(80.,5.,0.5), at(0.,0.,-0.5)),"stone"); let d=1.0+ph as f64*v*DT/5.; s.add(&vel(ball(0.2, at(-d*a.cos(),0.,0.2+a.sin()*d),10.), DVec3::new(v*a.cos(),0.,-v*a.sin()),DVec3::Y*w),"metal"); s.run(1.0); o.push(format!("{:.0}/{:.0}",s.top(),s.rawtop())); } println!("glance {v} m/s {deg} deg spin {w}: {} real {:.0}", o.join(" "), 10.*v*a.sin()); }}}}
