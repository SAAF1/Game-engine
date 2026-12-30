use std::time::Instant;
fn main(){const N:usize=20;let l=0.23f32;let mut r:Vec<[[f32;6];N]>=(0..20).map(|k|{let mut a=[[0f32;6];N];for i in 0..N{a[i]=[i as f32*l,0.01*(i+k) as f32%0.05,0.,0.,0.,0.];if i>0{a[i][3]=-65.}}a}).collect();
let h=1f32/480.;let t=Instant::now();let steps=2000;
for _ in 0..steps{for p in r.iter_mut(){for _ in 0..8{let o=*p;
 for q in p.iter_mut().skip(1){q[4]-=9.81*h;for c in 0..3{q[c]+=q[c+3]*h}}
 for i in 0..N-1{let mut d=[0f32;3];for c in 0..3{d[c]=p[i+1][c]-p[i][c]}let q=(d[0]*d[0]+d[1]*d[1]+d[2]*d[2]).sqrt();let x=((q-l)/(q+1e-9)).max(0.);let(wa,wb)=if i==0{(0.,1.)}else{(0.5,0.5)};for c in 0..3{p[i][c]+=wa*x*d[c];p[i+1][c]-=wb*x*d[c]}}
 for i in 1..N{if p[i][1]< -1.2{p[i][1]=-1.2}for c in 0..3{p[i][c+3]=(p[i][c]-o[i][c])/h*0.999}}}}}
println!("20 ropes of 20 points, 8 small steps of 1 round: {:.4} ms a picture (check {})",t.elapsed().as_secs_f64()*1e3/steps as f64,r[3][19][1]);}
