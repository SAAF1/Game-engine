// How cheap can giving to and taking from the cells be on one core? One 32-byte cell holds all: 3 speeds, 3 weights, amount.
use std::time::Instant;
#[repr(C,align(32))]#[derive(Clone,Copy,Default)]struct C{u:[f32;4],m:[f32;4]}
#[repr(C,align(16))]#[derive(Clone,Copy)]struct P{x:[f32;4],v:[f32;4]}
fn hash(mut x:u32)->f32{x=x.wrapping_mul(0x9e3779b9);x=(x^(x>>15)).wrapping_mul(0x85ebca6b);x=(x^(x>>13)).wrapping_mul(0xc2b2ae35);((x^(x>>16))>>8) as f32/16777216.0}
fn main(){for (np,fillc) in [(20000usize,4.0f32),(50000,4.0),(20000,1.0)]{for sort in [true,false]{
 let(nx,ny,nz)=(40usize,24usize,130usize);let c=nx*ny*nz;let mut g=vec![C::default();c];let depth=(np as f32/fillc)/((nx-4) as f32*(nz-4) as f32);
 let mut p:Vec<P>=(0..np as u32).map(|i|P{x:[2.0+hash(i*4)*(nx-4) as f32,3.0+hash(i*4+1)*depth.max(1.0),2.0+hash(i*4+2)*(nz-4) as f32,1.0],v:[hash(i),hash(i+9),hash(i+5),0.0]}).collect();
 if sort{p.sort_by_key(|q|q.x[0] as usize+nx*(q.x[1] as usize+ny*q.x[2] as usize));}
 let o=[0,1,nx,nx+1,nx*ny,nx*ny+1,nx*ny+nx,nx*ny+nx+1];let reps=100;let(mut a,mut b)=(0.0,0.0);
 for _ in 0..reps{for q in g.iter_mut(){*q=C::default();}let t=Instant::now();
  for q in &p{let i=[q.x[0] as usize,q.x[1] as usize,q.x[2] as usize];let k=i[0]+nx*(i[1]+ny*i[2]);
   // weights for the four sets of points (three faces, middle): the half-cell shift picks base cell, folded into 8 nodes of the lower base
   let f=[q.x[0]-i[0] as f32,q.x[1]-i[1] as f32,q.x[2]-i[2] as f32];
   // per axis: weight on lower/upper node for each lane; faces on own axis unshifted, others shifted by half
   let mut w=[[[0f32;4];2];3];for ax in 0..3{for l in 0..4{let t=if l==ax{f[ax]}else{(f[ax]*0.5+0.25).min(1.0)};w[ax][1][l]=t;w[ax][0][l]=1.0-t;}}
   debug_assert!(k+o[7]<c);for n in 0..8{let(wx,wy,wz)=(&w[0][n&1],&w[1][n>>1&1],&w[2][n>>2]);let r=unsafe{g.get_unchecked_mut(k+o[n])};for l in 0..4{let ww=wx[l]*wy[l]*wz[l]*q.x[3];r.m[l]+=ww;r.u[l]+=ww*q.v[l];}}}
  a+=t.elapsed().as_secs_f64();for q in g.iter_mut(){for l in 0..4{if q.m[l]>0.0{q.u[l]/=q.m[l];}}}let t=Instant::now();
  for q in p.iter_mut(){let i=[q.x[0] as usize,q.x[1] as usize,q.x[2] as usize];let k=i[0]+nx*(i[1]+ny*i[2]);let f=[q.x[0]-i[0] as f32,q.x[1]-i[1] as f32,q.x[2]-i[2] as f32];
   let mut w=[[[0f32;4];2];3];for ax in 0..3{for l in 0..4{let t=if l==ax{f[ax]}else{(f[ax]*0.5+0.25).min(1.0)};w[ax][1][l]=t;w[ax][0][l]=1.0-t;}}
   let mut s=[0f32;4];let mut d=[0f32;4];for n in 0..8{let(wx,wy,wz)=(&w[0][n&1],&w[1][n>>1&1],&w[2][n>>2]);let r=unsafe{g.get_unchecked(k+o[n])};for l in 0..4{let ww=wx[l]*wy[l]*wz[l];s[l]+=ww*r.u[l];d[l]+=ww*r.m[l];}}
   for l in 0..3{q.v[l]=0.97*(q.v[l]+d[l]*1e-6)+0.03*s[l];}}
  b+=t.elapsed().as_secs_f64();}
 println!("{np} pieces, {fillc} a cell, sorted {sort}: give {:.0} ns, take {:.0} ns a piece; {:.3} ms a step",a*1e9/(np*reps) as f64,b*1e9/(np*reps) as f64,(a+b)*1e3/reps as f64);}}}
