use super::*;use std::io::Write;
const W:usize=640;const H:usize=360;
fn sub(a:V,b:V)->V{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]} fn dot(a:V,b:V)->f32{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn norm(a:V)->V{let l=dot(a,a).sqrt().max(1e-9);[a[0]/l,a[1]/l,a[2]/l]} fn cross(a:V,b:V)->V{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
#[derive(Clone,Copy)]struct Bead{x:V,v:V,s:f32,o:V}
struct Cam{e:V,r:V,u:V,f:V,k:f32}
impl Cam{fn new(e:V,t:V,fov:f32)->Cam{let f=norm(sub(t,e));let r=norm(cross(f,[0.0,1.0,0.0]));let u=cross(r,f);Cam{e,r,u,f,k:(H as f32*0.5)/(fov.to_radians()*0.5).tan()}}
 fn ray(&self,x:f32,y:f32)->V{let a=(x-W as f32*0.5)/self.k;let b=(H as f32*0.5-y)/self.k;norm([self.f[0]+self.r[0]*a+self.u[0]*b,self.f[1]+self.r[1]*a+self.u[1]*b,self.f[2]+self.r[2]*a+self.u[2]*b])}}
fn sky(d:V)->V{let t=d[1].max(0.0);let b=0.5+0.5*(d[0]*3.0+d[2]*2.0+t*4.0).sin()*0.25;[0.42*b+0.25*t,0.47*b+0.27*t,0.53*b+0.30*t]}
fn cast(g:&Grid,e:V,d:V)->Option<(f32,V,V)>{ // walk cells
 let h=g.h;let mut t=0.0f32;let mut ax=1;for _ in 0..160{let p=[e[0]+d[0]*(t+1e-4),e[1]+d[1]*(t+1e-4),e[2]+d[2]*(t+1e-4)];
  let c=[(p[0]/h).floor(),(p[1]/h).floor(),(p[2]/h).floor()];if (0..3).any(|a|c[a]<1.0||c[a]>=g.n[a] as f32-1.0){ if c[1]<1.0||(0..3).any(|a|(c[a]<1.0&&d[a]<=0.0)||(c[a]>=g.n[a] as f32-1.0&&d[a]>=0.0)){return None;} }
  else if g.solid[g.id(c[0] as usize,c[1] as usize,c[2] as usize)]{let mut n=[0.0;3];n[ax]=-d[ax].signum();return Some((t,p,n));}
  let mut best=1e9;for a in 0..3{if d[a].abs()>1e-6{let edge=if d[a]>0.0{(c[a]+1.0)*h}else{c[a]*h};let s=(edge-e[a])/d[a];if s<best&&s>t{best=s;ax=a;}}}if best>1e8{return None;}t=best;}None}
fn wood(p:V,n:V)->V{let(a,b)=if n[1].abs()>0.5{(p[0],p[2])}else if n[0].abs()>0.5{(p[1],p[2])}else{(p[1],p[0])};let pl=a/0.16;let e=(pl-pl.floor()-0.5).abs();let k=hash((pl.floor() as i32 as u32).wrapping_mul(77).wrapping_add((b*0.5).floor() as i32 as u32));let gr=((a*90.0).sin()*0.5+(b*3.0+k*20.0).sin()*0.5)*0.04;let m=(if e>0.46{0.35}else{0.85+k*0.35+gr})*if n[1]>0.5{1.0}else{0.7};[0.33*m,0.24*m,0.16*m]}
pub fn deck(h:f32,vol:f32,fps:f32,iters:usize,flip:f32,secs:f32,nb:usize,camn:usize,from:f32,every:usize,out:&str,turb:f32){
 let c=|v:f32|(v/h).round() as usize;let mut g=Grid::new([c(10.0),c(5.6),c(6.4)],h);let dy=2.0;// deck top
 let sl=1.4;let sr=8.4;
 let bx=[Boxx{a:[sl-0.2,0.0,0.0],b:[sl,dy+0.8,9.0]},Boxx{a:[sr,0.0,0.0],b:[sr+0.2,dy+0.8,9.0]},Boxx{a:[sl,dy-0.2,0.0],b:[sr,dy,9.0]},
  Boxx{a:[5.8,dy-0.2,2.4],b:[7.2,dy+0.2,3.8]},Boxx{a:[0.0,0.0,0.0],b:[10.0,0.4,9.0]},Boxx{a:[4.0,dy,1.6],b:[4.4,9.0,2.0]}];
 let holes=[Boxx{a:[5.99,dy-0.3,2.59],b:[7.01,dy+0.5,3.61]},Boxx{a:[sr-0.05,dy,1.0],b:[sr+0.25,dy+0.2,1.4]},Boxx{a:[sr-0.05,dy,4.6],b:[sr+0.25,dy+0.2,5.0]},Boxx{a:[sl-0.25,dy,1.0],b:[sl+0.05,dy+0.2,1.4]},Boxx{a:[sl-0.25,dy,4.6],b:[sl+0.05,dy+0.2,5.0]}];
 solidify(&mut g,&bx,&holes);
 let below=|x:V|x[0]>sl&&x[0]<sr&&x[1]<dy-0.2;let aboard=|x:V|x[0]>sl&&x[0]<sr&&x[1]>=dy-0.2;
 let dt=1.0/fps;let mut p:Vec<P>=vec![];let mut b:Vec<Bead>=vec![];let mut k=1u32;let mut acc=0.0f32;let mut came=0.0f64;let mut back=0.0f64;
 let mut t=Times{p2g:0.0,press:0.0,g2p:0.0,n:0,steps:0,cells:0};let side=(vol/nb as f32).cbrt();let mut wetmap=vec![0f32;(10.0/0.05) as usize*(6.4/0.05) as usize];let mut most=0;let mut worst=0f64;
 for n in 0..(secs*fps) as usize{let tt=n as f32*dt;
  // the ship rolls: 12 degrees in 7 s; pull seen from the ship
  let w=std::f32::consts::TAU/7.0;let am=0.21;let th=am*(w*tt+0.6).sin();let om=[0.0,0.0,am*w*(w*tt+0.6).cos()];let pull=[-G*th.sin(),-G*th.cos(),0.0];
  // the sea's crest above the rail: a height and a speed that change with place and time, never a row
  let mut open=0.0f32;let ez=0.2;let mut z=0.3f32;while z<6.1{let s=((tt-0.3-0.25*(z*0.9).sin()*0.6)/1.5).clamp(0.0,1.0);let hh=0.75*(std::f32::consts::PI*s).sin()*(0.8+0.2*(z*2.3+tt*3.0).sin());let v=4.2;open=hh*ez*v*dt;acc+=0.0;
    if hh>0.02{let want=open/vol;let mut m=(want+hash(k)+0.5) as usize;k+=1;while m>0{m-=1;k+=7;let y=dy+0.82+(hash(k)+0.5)*hh;let up=(hash(k)+0.5)*1.0;
      let q=P{x:[sl-0.05-(hash(k+1)+0.5)*v*dt,y,z+hash(k+2)*ez],v:[v*(0.85+0.35*up)+hash(k+3)*0.8,1.0*(1.0-s)+hash(k+4)*0.8,hash(k+5)*0.9+0.5*(z*1.7).sin()],vol,air:0.25+0.5*up*up,press:0.0};
      p.push(q);came+=vol as f64;let sp=vol.cbrt();for j in 0..nb{let u=k.wrapping_mul(131).wrapping_add(j as u32*5);b.push(Bead{x:[q.x[0]+hash(u)*sp*1.2,q.x[1]+hash(u+1)*sp*1.2,q.x[2]+hash(u+2)*sp*1.2],v:[q.v[0]+hash(u+3)*2.0,q.v[1]+hash(u+4)*2.0,q.v[2]+hash(u+7)*2.0],s:0.55+1.1*(hash(u+9)+0.5).powi(3),o:[hash(u+11),hash(u+12),hash(u+13)]});}}}
    z+=ez;}
  let _=(open,acc);
  if p.is_empty(){continue;}
  step(&mut g,&mut p,pull,om,[0.5*(sl+sr),dy-1.0,0.0],dt,iters,flip,&mut t);
  // beads: grain of their piece, carried by the same moving water
  let sp=vol.cbrt();
  for(i,q)in p.iter().enumerate(){let bs=&mut b[i*nb..(i+1)*nb];let mut mean=[0f32;3];
   let pc=g.id((q.x[0]/h) as usize,(q.x[1]/h) as usize,(q.x[2]/h) as usize);let li=(g.sup[pc]*1.3).min(1.0);let dep=(g.fill[pc]*h).clamp(0.01,sp);let wide=(vol/dep).sqrt().min(0.40)*1.5;let sl=dot(q.v,q.v).sqrt();let sz=[sp*1.6*(1.0-li)+wide*li,sp*(1.6+0.5*sl.min(5.0)*(1.0-li))*(1.0-li)+dep*li,sp*1.6*(1.0-li)+wide*li];
   for(j,e)in bs.iter_mut().enumerate(){let r=(k.wrapping_add((i*nb+j) as u32)).wrapping_mul(3);let c=g.id(((e.x[0]/h) as usize).min(g.n[0]-1),((e.x[1]/h) as usize).min(g.n[1]-1),((e.x[2]/h) as usize).min(g.n[2]-1));
     let dn=q.press;let gv=sample(&g,&g.u,e.x);let _=c;
     for a in 0..3{let free=e.v[a]+pull[a]*dt;let tie=(q.x[a]+e.o[a]*sz[a]-e.x[a])*(2.0+6.0*dn);let car=gv[a]*0.0+(if dn>0.15{gv[a]}else{q.v[a]});let mix=(dn*1.2+0.02).min(1.0);e.v[a]=free*(1.0-mix)+(car+tie*0.5+hash(r+a as u32)*turb*(car.abs()+0.2))*mix;let nx=(e.x[a]+e.v[a]*dt).clamp(1.01*h,(g.n[a] as f32-1.01)*h);let old=e.x[a];e.x[a]=nx;
       let cc=g.id((e.x[0]/h) as usize,(e.x[1]/h) as usize,(e.x[2]/h) as usize);if g.solid[cc]{e.x[a]=old;e.v[a]*=-0.1;}}
     for a in 0..3{mean[a]+=e.x[a]/nb as f32;}}
   for e in bs.iter_mut(){for a in 0..3{let old=e.x[a];e.x[a]+=(q.x[a]-mean[a])*0.15*q.press.max(0.1);let cc=g.id((e.x[0]/h) as usize,(e.x[1]/h) as usize,(e.x[2]/h) as usize);if g.solid[cc]{e.x[a]=old;}}
     let d=sub(e.x,q.x);let l=dot(d,d).sqrt();let lim=sp*(3.0+4.0*(1.0-q.press));if l>lim{for a in 0..3{e.x[a]=q.x[a]+d[a]*lim/l;}}
     if e.x[1]<dy+0.05&&e.x[1]>dy{let i=((e.x[0]/0.05) as usize)+200*((e.x[2]/0.05) as usize).min(127);wetmap[i]=1.0;}}}
  k=k.wrapping_add(1);
  // outside and low again: back to the sea
  let mut i=0;while i<p.len(){let x=p[i].x;if (x[0]<sl-0.25||x[0]>sr+0.2)&&x[1]<1.3{back+=p[i].vol as f64;p.swap_remove(i);let l=b.len()-nb;for j in 0..nb{b[i*nb+j]=b[l+j];}b.truncate(l);}else{i+=1;}}
  let now:f64=p.iter().map(|q|q.vol as f64).sum();worst=worst.max((came-back-now).abs());most=most.max(p.len());
  if n%(fps as usize)==0{let ab:f32=p.iter().filter(|q|aboard(q.x)).map(|q|q.vol).sum();let bl:f32=p.iter().filter(|q|below(q.x)).map(|q|q.vol).sum();let mx=g.fill.iter().cloned().fold(0.0,f32::max);println!("t {tt:.1} came {came:.2} back {back:.2} on deck {ab:.2} below {bl:.2} m3 pieces {} fullest {mx:.2}",p.len());}
  if tt>=from&&n%every==0{paint(&g,&p,&b,nb,side,camn,&format!("{out}_{n:04}.ppm"),dy,&wetmap,&t);}
 }
 println!("most pieces {most}, book off by at worst {worst:.6} m3");report(&t,"deck");
}
fn paint(g:&Grid,p:&[P],b:&[Bead],nb:usize,side:f32,camn:usize,name:&str,dy:f32,wet:&[f32],_t:&Times){
 let cam=match camn{0=>Cam::new([7.6,dy+1.7,5.9],[3.2,dy+0.35,1.6],62.0),1=>Cam::new([5.3,dy+1.1,3.9],[6.6,dy+0.0,2.9],62.0),2=>Cam::new([3.2,dy+1.2,3.4],[4.6,dy+0.1,1.7],62.0),3=>Cam::new([4.7,1.35,4.7],[6.5,1.0,3.0],66.0),_=>Cam::new([5.2,2.0+0.9,4.5],[6.5,2.0,3.1],62.0)};
 let n=W*H;let h=g.h;let st=[1usize,g.n[0],g.n[0]*g.n[1]];
 // the level of lying water, straight from the pieces' own cells: how full each column is above its floor
 let level=|x:V|->(f32,f32){let(fx,fz)=((x[0]/h-0.5).max(0.0),(x[2]/h-0.5).max(0.0));let(i0,k0)=(fx as usize,fz as usize);let j0=(x[1]/h) as usize;let(mut l,mut dd,mut ws)=(0.0,0.0,0.0);
  for(di,dk)in[(0,0),(1,0),(0,1),(1,1)]{let(ii,kk)=((i0+di).min(g.n[0]-1),(k0+dk).min(g.n[2]-1));let w=(if di==1{fx-i0 as f32}else{1.0-fx+i0 as f32})*(if dk==1{fz-k0 as f32}else{1.0-fz+k0 as f32})+1e-4;let mut c=ii+st[1]*j0+st[2]*kk;if g.solid[c]{continue;}let mut j=j0;while j>0&&!g.solid[c-st[1]]{c-=st[1];j-=1;}let floor=j as f32*h;let mut d=0.0;while g.fill[c]>0.01&&!g.solid[c]{d+=g.fill[c]*h;c+=st[1];}
   let mut e=0.0;if d>0.0{e=floor+d;}else{e+=floor;}l+=w*e;dd+=w*d;ws+=w;}if ws>0.0{(l/ws,dd/ws)}else{(x[1],0.0)}};
 struct S{x:V,n:V,rh:f32,rv:f32,air:f32,lie:f32,sx:f32,sy:f32,m:f32,zz:f32,rib:V,dep:f32}
 let vb=side*side*side;let mut sp:Vec<S>=Vec::with_capacity(b.len());let mut under=0;
 for(i,e)in b.iter().enumerate(){let q=&p[i/nb];let d=sub(e.x,cam.e);let zz=dot(d,cam.f);if zz<0.15{continue;}
  let c=g.id((e.x[0]/h) as usize,(e.x[1]/h) as usize,(e.x[2]/h) as usize);let lie=(g.sup[c]*1.3).min(1.0)*q.press;
  let froth=(q.air*1.25-0.15+0.55*hash((i/nb) as u32*3+1)+0.35*hash(i as u32*3+1)*1.0).clamp(0.0,1.0);let mut depth=-1.0f32;let mut x=e.x;let mut nn=[0.0,1.0,0.0];let mut rh=side*(0.55*e.s*(1.0-q.press)+1.05*q.press);let mut rv=rh;
  if lie>0.02{let(l,dep)=level(e.x);if false{under+=1;}
   let gx=(level([x[0]+0.1,x[1],x[2]]).0-level([x[0]-0.1,x[1],x[2]]).0)/0.2;let gz=(level([x[0],x[1],x[2]+0.1]).0-level([x[0],x[1],x[2]-0.1]).0)/0.2;nn=norm([-gx.clamp(-1.0,1.0),1.0,-gz.clamp(-1.0,1.0)]);
   let top=l;depth=dep;x[1]+=(top-x[1])*lie;let spread=(vb/dep.clamp(0.012,side)).sqrt();rh+=(1.6*spread-rh)*lie;rv+=(0.25*side.min(dep)-rv)*lie;}
  let v=e.v;let sc=1.0;let free=1.0-lie;if free>0.05{let sl=dot(v,v).sqrt();if sl>0.3{let l=(sl/110.0+rh*0.35*sl.min(4.0)*(1.0-0.6*q.press)).min(0.16);let r2=rh*(rh/(rh+l*free)).sqrt();nn=norm([nn[0]*lie+v[0]/sl*free,nn[1]*lie+v[1]/sl*free,nn[2]*lie+v[2]/sl*free]);rv+=l*free;rh+=(r2.max(0.006)-rh)*free;}}let d=sub(x,cam.e);let zz=dot(d,cam.f);if zz<0.15{continue;}
  let rib=[hash(i as u32*7)*0.22*(dot(v,v).sqrt()*0.35+0.12).min(1.0),0.0,hash(i as u32*7+3)*0.22*(dot(v,v).sqrt()*0.35+0.12).min(1.0)];
  sp.push(S{x,n:nn,rh:rh*sc*1.7,rv:rv.max(0.004)*1.7,air:froth,lie,sx:W as f32*0.5+dot(d,cam.r)*cam.k/zz,sy:H as f32*0.5-dot(d,cam.u)*cam.k/zz,m:rh.max(rv)*1.7*cam.k/zz+1.0,zz,rib,dep:depth});}
 let mut z=vec![1e9f32;n];let mut ww=vec![0f32;n];let mut wz=vec![0f32;n];let mut th=vec![0f32;n];let mut air=vec![0f32;n];let mut dl=vec![[0f32;2];n];let mut rb=vec![[0f32;2];n];
 for pass in 0..2{for q in &sp{let(x0,x1,y0,y1)=((q.sx-q.m).max(0.0) as usize,(q.sx+q.m).min(W as f32-1.0),(q.sy-q.m).max(0.0) as usize,(q.sy+q.m).min(H as f32-1.0));if x1<0.0||y1<0.0{continue;}
  for y in y0..=y1 as usize{for xx in x0..=x1 as usize{let i=y*W+xx;let d=cam.ray(xx as f32+0.5,y as f32+0.5);
    // flattened ball: squash space along its up
    let o=sub(cam.e,q.x);let on=dot(o,q.n);let dn=dot(d,q.n);let (ih,iv)=(1.0/(q.rh*q.rh),1.0/(q.rv*q.rv));
    let aa=(1.0-dn*dn)*ih+dn*dn*iv;let bb=(dot(o,d)-on*dn)*ih+on*dn*iv;let cc=(dot(o,o)-on*on)*ih+on*on*iv;let t=-bb/aa;let rr=cc+bb*t;if rr>=1.0{continue;}
    let half=((1.0-rr)/aa).sqrt();let zc=(t-half*0.6)*dot(d,cam.f);
    if pass==0{if rr<0.45{z[i]=z[i].min(zc);}}else if zc<z[i]+0.14{let w=(1.0-rr)*(1.0-rr);ww[i]+=w;wz[i]+=w*zc;air[i]+=w*q.air;rb[i][0]+=w*q.rib[0];rb[i][1]+=w*q.rib[2];th[i]+=1.2*half*w;if q.dep>=0.0{dl[i][0]+=w*q.lie;dl[i][1]+=w*q.lie*q.dep/(-d[1]).max(0.25);}}else{th[i]+=0.6*half*(1.0-rr);}}}}}
 let mut s=vec![1e9f32;n];let mut cov=vec![0f32;n];for i in 0..n{if ww[i]>0.0&&z[i]<1e8{cov[i]=((ww[i]-0.28)/0.12).clamp(0.0,1.0);if ww[i]>0.2{s[i]=wz[i]/ww[i];}}}
 for pass in 0..3{for &(dx,dyy) in &[(1i32,0i32),(0,1)]{let src=s.clone();for y in 0..H as i32{for x in 0..W as i32{let i=(y*W as i32+x) as usize;let c=src[i];if c>1e8{continue;}let rad=((0.10/(1<<pass) as f32)*cam.k/c).clamp(1.0,24.0) as i32;let lim=0.12f32;let mut a=0.0;let mut w=0.0;
   for k in -rad..=rad{let(xx,yy)=(x+k*dx,y+k*dyy);if xx<0||yy<0||xx>=W as i32||yy>=H as i32{continue;}let v=src[(yy*W as i32+xx) as usize];if v>c+lim{continue;}let v=v.max(c-lim);let g=(-(k*k) as f32/(0.4*(rad*rad) as f32+0.1)).exp();a+=g*v;w+=g;}s[i]=a/w;}}}}
 let tb:Vec<f32>=(0..n).map(|i|{let l=(dl[i][0]/ww[i].max(1e-4)).min(1.0);th[i]*(1.0-l)+l*dl[i][1]/dl[i][0].max(1e-5)}).collect();let ab:Vec<f32>=(0..n).map(|i|air[i]/ww[i].max(1e-4)).collect();let _=under;
 let pos=|x:i32,y:i32,z:f32|->V{let a=(x as f32+0.5-W as f32*0.5)/cam.k*z;let c=(H as f32*0.5-y as f32-0.5)/cam.k*z;[0,1,2].map(|i|cam.e[i]+cam.f[i]*z+cam.r[i]*a+cam.u[i]*c)};
 let mut img=vec![0u8;n*3];let sun=norm([0.4,0.7,-0.5]);
 for y in 0..H{for x in 0..W{let i=y*W+x;let d=cam.ray(x as f32+0.5,y as f32+0.5);let hit=cast(g,cam.e,d);let mut tw=1e9;
  let ground=|hit:&Option<(f32,V,V)>,d:V|->V{match hit{Some((_,q,nn))=>{let mut c=wood(*q,*nn);if nn[1]>0.5&&(q[1]-dy).abs()<0.06{let w=wet[((q[0]/0.05) as usize).min(199)+200*((q[2]/0.05) as usize).min(127)];if w>0.0{let f=0.04+0.5*(1.0-dot(sub([0.0;3],d),*nn).max(0.0)).powi(5);let r=sky([d[0],-d[1],d[2]]);for a in 0..3{c[a]=c[a]*0.5*(1.0-f)+r[a]*f;}}}
     let l=0.55+0.6*dot(*nn,sun).max(0.0);let l=if q[1]<dy-0.2{l*0.55}else{l};[c[0]*l,c[1]*l,c[2]*l]},None=>sky([d[0],d[1].abs()*0.4+0.1,d[2]])}};
  if let Some((t,..))=hit{tw=t*dot(d,cam.f);}
  let mut c=ground(&hit,d);
  if s[i]<tw&&s[i]<1e8{let o=pos(x as i32,y as i32,s[i]);let df=|ax:i32,ay:i32|->V{let g1=|s1:i32|{let(xx,yy)=(x as i32+ax*s1,y as i32+ay*s1);if xx<0||yy<0||xx>=W as i32||yy>=H as i32{return None;}let v=s[(yy*W as i32+xx) as usize];if v>1e8{None}else{Some((pos(xx,yy,v),(v-s[i]).abs()))}};match(g1(1),g1(-1)){(Some(a),Some(b))=>if a.1<b.1{sub(a.0,o)}else{sub(o,b.0)},(Some(a),None)=>sub(a.0,o),(None,Some(b))=>sub(o,b.0),_=>[ax as f32*0.01,ay as f32*0.01,0.0]}};
   let mut nn=norm(cross(df(0,1),df(1,0)));if dot(nn,d)>0.0{nn=[-nn[0],-nn[1],-nn[2]];}
   if nn[1]>0.3{nn=norm([nn[0]+rb[i][0]/ww[i].max(1e-4),nn[1],nn[2]+rb[i][1]/ww[i].max(1e-4)]);}let cs=(-dot(nn,d)).max(0.02);let f=0.02+0.98*(1.0-cs).clamp(0.0,1.0).powi(5);let r=[0,1,2].map(|a|d[a]+2.0*cs*nn[a]);let re=sky(r);let thick=tb[i].min((tw-s[i]).max(0.0)+0.03);
   // bent look at what lies behind
   let e=[0,1,2].map(|a|d[a]-nn[a]*0.0+(-nn[a]-d[a])*0.25*(thick*8.0).min(1.0));let bk=cast(g,o,norm(e));let bc=ground(&bk,norm(e));
   let ex=[3.2f32,1.6,1.3];let body=[0.03,0.075,0.08];let a=ab[i];let foam=((a-0.35)*3.0).clamp(0.0,1.0)*0.9*(1.0-(-thick*30.0).exp());
   let sp=dot(norm([sun[0]-d[0],sun[1]-d[1],sun[2]-d[2]]),nn).max(0.0).powi(180)*1.4;let li=0.5+0.5*dot(nn,sun).max(0.0);
   let cover=cov[i];
   for q in 0..3{let tr=(-ex[q]*thick*1.3).exp();let clear=(bc[q]*tr+body[q]*(1.0-tr))*(1.0-f)+re[q]*f+sp;let v=clear*(1.0-foam)+foam*(0.80*li+0.05*q as f32*0.3);c[q]=c[q]*(1.0-cover)+v*cover;}}
  for q in 0..3{img[i*3+q]=((c[q]*1.25).clamp(0.0,1.0).powf(1.0/2.2)*255.0) as u8;}}}
 let mut f=std::fs::File::create(name).unwrap();write!(f,"P6 {W} {H} 255\n").unwrap();f.write_all(&img).unwrap();
}
