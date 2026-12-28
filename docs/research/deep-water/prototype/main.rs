// Prototype: all loose water as pieces with one coarse pressure ("nothing may be fuller than full"), one core.
use std::time::Instant;
type V=[f32;3];
const G:f32=9.81;
fn hash(mut x:u32)->f32{x=x.wrapping_mul(0x9e3779b9);x=(x^(x>>15)).wrapping_mul(0x85ebca6b);x=(x^(x>>13)).wrapping_mul(0xc2b2ae35);((x^(x>>16))>>8) as f32/16777216.0-0.5}
#[derive(Clone,Copy)] struct P{x:V,v:V,vol:f32,air:f32,press:f32}
#[derive(Clone,Copy)] pub struct Boxx{pub a:V,pub b:V}
struct Grid{n:[usize;3],h:f32,solid:Vec<bool>,fill:Vec<f32>,q:Vec<f32>,ph:Vec<f32>,sup:Vec<f32>,sh:[Vec<f32>;3],sq:Vec<f32>,u:[Vec<f32>;3],uo:[Vec<f32>;3],m:[Vec<f32>;3],act:Vec<u32>,mark:Vec<bool>}
impl Grid{
 fn new(n:[usize;3],h:f32)->Self{let c=n[0]*n[1]*n[2];let z=||vec![0f32;c];Grid{n,h,solid:vec![false;c],fill:z(),q:z(),ph:z(),sup:z(),sh:[z(),z(),z()],sq:z(),u:[z(),z(),z()],uo:[z(),z(),z()],m:[z(),z(),z()],act:vec![],mark:vec![false;c]}}
 #[inline] fn st(&self)->[usize;3]{[1,self.n[0],self.n[0]*self.n[1]]}
 #[inline] fn id(&self,x:usize,y:usize,z:usize)->usize{x+self.n[0]*(y+self.n[1]*z)}
 // base cell and weights for a grid whose samples sit at (i+off)*h
 #[inline] fn base(&self,x:V,off:V)->(usize,[f32;8]){let ih=1.0/self.h;let mut b=[0usize;3];let mut f=[0f32;3];for a in 0..3{let t=(x[a]*ih-off[a]).max(0.0).min(self.n[a] as f32-1.001);b[a]=t as usize;f[a]=t-b[a] as f32;}
  let g=[1.0-f[0],1.0-f[1],1.0-f[2]];(self.id(b[0],b[1],b[2]),[g[0]*g[1]*g[2],f[0]*g[1]*g[2],g[0]*f[1]*g[2],f[0]*f[1]*g[2],g[0]*g[1]*f[2],f[0]*g[1]*f[2],g[0]*f[1]*f[2],f[0]*f[1]*f[2]])}
 #[inline] fn o8(&self)->[usize;8]{let s=self.st();[0,1,s[1],s[1]+1,s[2],s[2]+1,s[2]+s[1],s[2]+s[1]+1]}
}
// u[a] of cell i is the speed through the face between i-st[a] and i, at (i+off) with off[a]=0, others .5
const OFF:[V;3]=[[0.0,0.5,0.5],[0.5,0.0,0.5],[0.5,0.5,0.0]];
struct Times{p2g:f64,press:f64,g2p:f64,n:u64,steps:u64,cells:u64}
fn sample(g:&Grid,u:&[Vec<f32>;3],x:V)->V{let o=g.o8();let mut r=[0f32;3];for a in 0..3{let(b,w)=g.base(x,OFF[a]);let mut s=0.0;let mut ws=0.0;for k in 0..8{let i=b+o[k];let m=if g.m[a][i]>0.0{w[k]}else{0.0};s+=m*u[a][i];ws+=m;}r[a]=if ws>1e-6{s/ws}else{0.0};}r}
fn step(g:&mut Grid,p:&mut Vec<P>,pull:V,omega:V,pivot:V,dt:f32,iters:usize,flip:f32,t:&mut Times){
 let t0=Instant::now();let h=g.h;let st=g.st();let o=g.o8();let ih3=1.0/(h*h*h);
 for &i in &g.act{let i=i as usize;g.fill[i]=0.0;g.q[i]*=0.8;g.ph[i]=0.0;g.sup[i]=0.0;g.sq[i]=0.0;g.mark[i]=false;for a in 0..3{g.u[a][i]=0.0;g.m[a][i]=0.0;g.sh[a][i]=0.0;}}
 let old=std::mem::take(&mut g.act);let mut act:Vec<u32>=Vec::with_capacity(old.len()+1000);
 for q in p.iter(){
  // amount to cell middles, never into walls
  let(b,w)=g.base(q.x,[0.5;3]);let mut ws=0.0;for k in 0..8{if !g.solid[b+o[k]]{ws+=w[k];}}
  if ws<1e-4{continue;}let s=q.vol*ih3/ws;for k in 0..8{let i=b+o[k];if !g.solid[i]{g.fill[i]+=w[k]*s;}
   if !g.mark[i]{g.mark[i]=true;act.push(i as u32);}}
  for a in 0..3{let(b,w)=g.base(q.x,OFF[a]);let m=q.vol*ih3;let mv=m*q.v[a];let(ua,ma)=(&mut g.u[a],&mut g.m[a]);for k in 0..8{let i=b+o[k];ua[i]+=w[k]*mv;ma[i]+=w[k]*m;if !g.mark[i]{g.mark[i]=true;act.push(i as u32);}}}
 }
 for &i in &old{let i=i as usize;if !g.mark[i]{g.q[i]=0.0;}}
 act.sort_unstable();
 for a in 0..3{for &i in &act{let i=i as usize;let m=g.m[a][i];let v=if m>1e-7{g.u[a][i]/m}else{g.m[a][i]=0.0;0.0};g.u[a][i]=v;g.uo[a][i]=v;}}
 t.p2g+=t0.elapsed().as_secs_f64();let t1=Instant::now();
 // what everything feels, in the box's own axes
 let n=g.n;
 for a in 0..3{for &i in &act{let i=i as usize;if g.m[a][i]<=0.0{continue;}
   let(x,y,z)=(i%n[0],i/n[0]%n[1],i/st[2]);let r=[x as f32*h-pivot[0],y as f32*h-pivot[1],z as f32*h-pivot[2]];
   // turns only round z here
   let w=omega[2];let f=match a{0=>w*w*r[0]+2.0*w*g.uo[1][i],1=>w*w*r[1]-2.0*w*g.uo[0][i],_=>0.0};
   g.u[a][i]+=dt*(pull[a]+f);}}
 // how it rests, and what its own height presses with
 let gn=(-pull[1]).max(0.0);
 for &i in &act{let i=i as usize;if g.solid[i]||i<st[1]{continue;}let b=i-st[1];let s=if g.solid[b]{1.0}else{((g.fill[b]*g.sup[b]-0.5)*2.5).clamp(0.0,1.0)};g.sup[i]=s;}
 for &i in &act{let i=i as usize;g.ph[i]=gn*h*g.fill[i].min(1.0)*g.sup[i];}
 let wet=0.004;
 for a in 0..3{for &i in &act{let i=i as usize;if g.m[a][i]<=0.0||i<st[a]{continue;}let j=i-st[a];if g.solid[i]||g.solid[j]{g.u[a][i]=0.0;if g.solid[i]&&g.solid[j]{g.m[a][i]=0.0;}continue;}
   if a==1{if g.fill[i]>wet&&g.fill[j]>wet{g.u[1][i]+=dt*(g.ph[j]-g.ph[i])/h*g.sup[i];}}
   else{let(pi,pj)=(g.ph[i],g.ph[j]);if pi>0.0||pj>0.0{g.u[a][i]+=dt*(pj-pi)/h;}}
   // drag of the floor under a thin layer
   if a!=1{let fl=(i>=st[1]&&g.solid[i-st[1]]) as u8 as f32;if fl>0.0{let d=(0.5*(g.fill[i]+g.fill[j])*h).max(0.005);let u=g.u[a][i];g.u[a][i]=u/(1.0+dt*0.008*u.abs()/d);}}
 }}
 // nothing may get fuller than full; push only, never pull
 let mut full:Vec<(u32,f32,f32)>=Vec::new();
 for &i in &act{let i=i as usize;if g.solid[i]||g.fill[i]<0.25{g.q[i]=0.0;continue;}
  let f=g.fill[i];let need=if f<1.0{(1.0-1.0/f)/dt}else{0.0};
  let mut d=0.0;for a in 0..3{let j=i+st[a];if !g.solid[i-st[a]]{d+=1.0/(0.5*(f+g.fill[i-st[a]])).max(0.3);}if !g.solid[j]{d+=1.0/(0.5*(f+g.fill[j])).max(0.3);}}
  if d>0.0{full.push((i as u32,need,d));}}
 // warm start
 let k=dt/h;
 for a in 0..3{for &i in &act{let i=i as usize;if i<st[a]{continue;}let j=i-st[a];if g.solid[i]||g.solid[j]{continue;}let dq=g.q[j]-g.q[i];if dq!=0.0{g.u[a][i]+=k*dq/(0.5*(g.fill[i]+g.fill[j])).max(0.3);if g.m[a][i]<=0.0{g.m[a][i]=1e-6;}}}}
 for it in 0..iters{let om=if it+3<iters{1.6}else{1.0};
  for r in 0..full.len(){let(i,need,d)=full[if it&1==0{r}else{full.len()-1-r}];let i=i as usize;
   let div=(g.u[0][i+1]-g.u[0][i]+g.u[1][i+st[1]]-g.u[1][i]+g.u[2][i+st[2]]-g.u[2][i])/h;
   let dq=(om*(need-div)*h*h/(dt*d)).max(-g.q[i]);if dq==0.0{continue;}g.q[i]+=dq;let f=g.fill[i];
   for a in 0..3{let j=i-st[a];if !g.solid[j]{g.u[a][i]-=k*dq/(0.5*(f+g.fill[j])).max(0.3);if g.m[a][i]<=0.0{g.m[a][i]=1e-6;}}let j=i+st[a];if !g.solid[j]{g.u[a][j]+=k*dq/(0.5*(f+g.fill[j])).max(0.3);if g.m[a][j]<=0.0{g.m[a][j]=1e-6;}}}
  }}
 // room: pieces that have crowded are moved apart, which gives them no speed
 for it in 0..iters/2{for r in 0..full.len(){let(i,_,_)=full[if it&1==0{r}else{full.len()-1-r}];let i=i as usize;let f=g.fill[i];if f<1.0&&g.sq[i]==0.0&&g.sh[0][i]==0.0&&g.sh[0][i+1]==0.0&&g.sh[1][i]==0.0&&g.sh[2][i]==0.0&&g.sh[2][i+st[2]]==0.0{continue;}
   let mut d=0.0;for a in 0..3{if !g.solid[i-st[a]]{d+=1.0;}if !g.solid[i+st[a]]{d+=1.0;}}if d==0.0{continue;}
   let out=g.sh[0][i+1]-g.sh[0][i]+g.sh[1][i+st[1]]-g.sh[1][i]+g.sh[2][i+st[2]]-g.sh[2][i];
   let want=((f-1.0)*0.5).min(0.6);let dq=(1.6*(want-out)/d).max(-g.sq[i]);if dq==0.0{continue;}g.sq[i]+=dq;
   for a in 0..3{let j=i-st[a];if !g.solid[j]{g.sh[a][i]-=dq;}let j=i+st[a];if !g.solid[j]{g.sh[a][j]+=dq;}}}}
 t.press+=t1.elapsed().as_secs_f64();t.cells+=full.len() as u64;let t2=Instant::now();
 g.act=act;
 let hi=[n[0] as f32*h-1.01*h,n[1] as f32*h-1.01*h,n[2] as f32*h-1.01*h];
 for q in p.iter_mut(){
  let mut pic=[0f32;3];let mut del=[0f32;3];let mut room=[0f32;3];
  for a in 0..3{let(b,w)=g.base(q.x,OFF[a]);let mut s=0.0;let mut d=0.0;let mut ws=0.0;for k in 0..8{let i=b+o[k];let ww=if g.m[a][i]>0.0{w[k]}else{0.0};room[a]+=w[k]*g.sh[a][i]*h;s+=ww*g.u[a][i];d+=ww*(g.u[a][i]-g.uo[a][i]);ws+=ww;}if ws>1e-6{pic[a]=s/ws;del[a]=d/ws;}}
  let c=g.id((q.x[0]/h) as usize,(q.x[1]/h) as usize,(q.x[2]/h) as usize);
  let dense=(g.fill[c]*1.4).min(1.0).max(g.sup[c]);// 0 alone in the air, 1 in water
  let fl=1.0-(1.0-flip)*dense;let mut mv=[0f32;3];
  let before=q.v;
  for a in 0..3{let v=pic[a]*(1.0-fl)+(q.v[a]+del[a])*fl;q.v[a]=v;mv[a]=v+(pic[a]-v)*dense+room[a].clamp(-0.4*h,0.4*h)/dt;}
  let jerk=((q.v[0]-before[0]-pull[0]*dt).powi(2)+(q.v[1]-before[1]-pull[1]*dt).powi(2)+(q.v[2]-before[2]).powi(2)).sqrt();
  q.air=(q.air+(jerk-0.35).max(0.0)*0.25).min(1.0);q.air*=1.0-dt*0.5;
  q.press=dense;
  // move, axis by axis, stopping at walls
  let sub=((mv[0].abs().max(mv[1].abs()).max(mv[2].abs())*dt/(0.45*h)).ceil() as usize).max(1);let sd=dt/sub as f32;
  for _ in 0..sub{for a in 0..3{let old=q.x[a];let nx=(old+mv[a]*sd).clamp(1.01*h,hi[a]);q.x[a]=nx;let c=g.id((q.x[0]/h) as usize,(q.x[1]/h) as usize,(q.x[2]/h) as usize);
    if g.solid[c]{let edge=if mv[a]>0.0{(nx/h).floor()*h-1e-3}else{(nx/h).floor()*h+h+1e-3};q.x[a]=if (edge-old).abs()<h{edge}else{old};if q.v[a]*mv[a]>0.0{q.v[a]=0.0;}mv[a]=0.0;}}}
 }
 t.g2p+=t2.elapsed().as_secs_f64();t.n+=p.len() as u64;t.steps+=1;
}
mod draw;
fn sorted(g:&Grid,p:&mut Vec<P>){let h=g.h;p.sort_by_key(|q|g.id((q.x[0]/h) as usize,(q.x[1]/h) as usize,(q.x[2]/h) as usize));}
fn solidify(g:&mut Grid,bx:&[Boxx],holes:&[Boxx]){let h=g.h;for z in 0..g.n[2]{for y in 0..g.n[1]{for x in 0..g.n[0]{let c=[(x as f32+0.5)*h,(y as f32+0.5)*h,(z as f32+0.5)*h];let inb=|b:&Boxx|(0..3).all(|a|c[a]>b.a[a]&&c[a]<b.b[a]);
  let edge=x==0||y==0||z==0||x+1==g.n[0]||y+1==g.n[1]||z+1==g.n[2];let i=g.id(x,y,z);g.solid[i]=edge||(bx.iter().any(inb)&&!holes.iter().any(inb));}}}}
fn report(t:&Times,name:&str){println!("{name}: steps {} pieces/step {} full cells/step {} | per step ms: give {:.3} press {:.3} take {:.3} total {:.3} | ns per piece {:.0} (press {:.0} ns per full cell)",t.steps,t.n/t.steps.max(1),t.cells/t.steps.max(1),t.p2g*1e3/t.steps as f64,t.press*1e3/t.steps as f64,t.g2p*1e3/t.steps as f64,(t.p2g+t.press+t.g2p)*1e3/t.steps as f64,(t.p2g+t.g2p)*1e9/t.n as f64,t.press*1e9/t.cells.max(1) as f64);}
fn main(){let a:Vec<String>=std::env::args().collect();let get=|k:&str,d:f32|a.iter().position(|x|x==k).map(|i|a[i+1].parse().unwrap()).unwrap_or(d);
 let h=get("h",0.2);let vol=get("vol",0.002);let fps=get("hz",60.0);let iters=get("it",30.0) as usize;let flip=get("flip",0.97);let dt=1.0/fps;
 match a[1].as_str(){
 "dam"=>{let l=1.2f32;let mut g=Grid::new([(9.6/h) as usize,(3.0/h) as usize,(1.6/h) as usize+2],h);solidify(&mut g,&[],&[]);let s=vol.cbrt();let mut p=vec![];let mut k=0;
   let mut y=h+s/2.0;while y<h+l{let mut x=h+s/2.0;while x<h+l{let mut z=h+s/2.0;while z<h+1.6{k+=3;p.push(P{x:[x+hash(k)*0.5*s,y+hash(k+1)*0.5*s,z+hash(k+2)*0.5*s],v:[0.0;3],vol,air:0.0,press:0.0});z+=s;}x+=s;}y+=s;}
   let mut t=Times{p2g:0.0,press:0.0,g2p:0.0,n:0,steps:0,cells:0};println!("pieces {}",p.len());
   for n in 0..(12.0*fps) as usize{step(&mut g,&mut p,[0.0,-G,0.0],[0.0;3],[0.0;3],dt,iters,flip,&mut t);let tt=(n+1) as f32*dt;
     if tt<1.0&&(n%((fps/15.0) as usize)==0){let mut xs:Vec<f32>=p.iter().map(|q|q.x[0]-h).collect();xs.sort_by(f32::total_cmp);let front=xs[xs.len()*98/100];println!("t*{:.2} front Z={:.2}",tt*(2.0*G/l).sqrt(),front/l);}
     if n%((fps*2.0) as usize)==0{let e:f32=p.iter().map(|q|0.5*(q.v[0].powi(2)+q.v[1].powi(2)+q.v[2].powi(2))+G*(q.x[1]-h)).sum::<f32>()/p.len() as f32;let mx=g.fill.iter().cloned().fold(0.0,f32::max);println!("t {tt:.1} energy/kg {e:.3} fullest {mx:.2}");}}
   // level at rest
   let mut col=vec![0f32;g.n[0]];for q in &p{col[(q.x[0]/h) as usize]+=q.vol;}let c:Vec<String>=col[1..g.n[0]-1].iter().map(|v|format!("{:.1}",v/(h*1.6)*100.0)).collect();println!("depth cm by column (should be {:.1}): {}",l*l/(9.6-2.0*h)*100.0,c.join(" "));report(&t,"dam");}
 "deck"=>{draw::deck(h,vol,fps,iters,flip,get("secs",9.0),get("beads",27.0) as usize,get("cam",0.0) as usize,get("from",0.0),get("every",6.0) as usize,&a[2],get("turb",0.12));}
 _=>{}}
}
