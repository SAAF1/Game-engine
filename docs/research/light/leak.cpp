// Two rooms with a 2 cm wall between them. Room A has no window. Room B has one. Which way of reading a coarse light grid leaks?
#include <cstdio>
#include <cmath>
#include <vector>
#include <random>
#include <algorithm>
#include <thread>
using namespace std;
struct V{double x,y,z;double&operator[](int i){return(&x)[i];}double operator[](int i)const{return(&x)[i];}};
V operator+(V a,V b){return{a.x+b.x,a.y+b.y,a.z+b.z};}V operator*(V a,double s){return{a.x*s,a.y*s,a.z*s};}V operator-(V a,V b){return{a.x-b.x,a.y-b.y,a.z-b.z};}
struct B{V a,b;double al;};vector<B> bs;
const double T=.02,LX=8,LY=4,LZ=2.6;const V SUN={.77,.2,.6};V sun;const double SUNE=5;
bool hit(V o,V d,double mx,double&t,V&n,double&al,bool any=false){bool f=false;t=mx;for(auto&b:bs){double t0=0,t1=t;int ax=-1;double sg=0;bool ok=true;for(int i=0;i<3&&ok;i++){if(fabs(d[i])<1e-12){if(o[i]<b.a[i]||o[i]>b.b[i])ok=false;continue;}double p=(b.a[i]-o[i])/d[i],q=(b.b[i]-o[i])/d[i],s=-1;if(p>q){swap(p,q);s=1;}if(p>t0){t0=p;ax=i;sg=s;}if(q<t1)t1=q;if(t0>t1)ok=false;}if(ok&&ax>=0&&t0>1e-7&&t0<t){if(any)return true;t=t0;f=true;n={0,0,0};n[ax]=sg;al=b.al;}}return f;}
bool seen(V a,V b){V d=b-a;double t,al;V n;return!hit(a,d,.99999,t,n,al,true);}
typedef mt19937_64 R;double u(R&r){return uniform_real_distribution<double>()(r);}
V cosdir(V n,R&r){double a=2*M_PI*u(r),s=u(r),q=sqrt(s),z=sqrt(1-s);int k=fabs(n.x)>.5?0:fabs(n.y)>.5?1:2;V d={0,0,0};d[k]=z*n[k];d[(k+1)%3]=q*cos(a);d[(k+2)%3]=q*sin(a);return d;}
// sky of 1 plus all bounces; the sun's direct part is left to sharp shadows. In shares of an open field's light.
double light(V p,V n,int N,R&r){double sum=0;for(int i=0;i<N;i++){double w=1;V o=p,m=n;for(int k=0;k<12;k++){V d=cosdir(m,r);double t,al;V h;if(!hit(o,d,1e9,t,h,al)){if(d.z>0)sum+=w;break;}w*=al;o=o+d*t+h*1e-6;m=h;double c=max(0.,h.x*sun.x+h.y*sun.y+h.z*sun.z);if(c>0){double tt,aa;V hh;if(!hit(o,sun,1e9,tt,hh,aa,true))sum+=w*c*SUNE/M_PI*1.0;}if(k>2){if(u(r)>.7)break;w/=.7;}}}return sum/N;}
void wall(V a,V b,double al){bs.push_back({a,b,al});}
// wall in x with a hole
void holed(double x,double y0,double y1,double z0,double z1){wall({x,0,0},{x+T,y0,LZ},.6);wall({x,y1,0},{x+T,LY,LZ},.6);if(z0>0)wall({x,y0,0},{x+T,y1,z0},.6);if(z1<LZ)wall({x,y0,z1},{x+T,y1,LZ},.6);}
void scene(int kind){bs.clear();wall({-200,-200,-1},{200,200,0},.3);wall({0,0,LZ},{LX+3*T,LY,LZ+T},.6);wall({0,-T,0},{LX+3*T,0,LZ+T},.6);wall({0,LY,0},{LX+3*T,LY+T,LZ+T},.6);wall({0,0,0},{T,LY,LZ},.6);holed(LX+2*T,1.25,2.75,.8,2.);if(kind==0)wall({4,0,0},{4+T,LY,LZ},.6);if(kind==1)holed(4,1.5,2.4,0,2);if(kind==2)holed(4,1.9,2.1,1.2,1.4);}
int room(V p){if(p.x<0||p.y<0||p.z<0||p.z>LZ||p.y>LY||p.x>LX+3*T)return 0;return p.x<4+T/2?1:2;}
struct D{V p,n;double truth;int room;};
template<class F>void par(int n,F f){vector<thread>v;for(int k=0;k<4;k++)v.emplace_back([=]{for(int i=k;i<n;i+=4)f(i);});for(auto&t:v)t.join();}
int main(){double l=sqrt(SUN.x*SUN.x+SUN.y*SUN.y+SUN.z*SUN.z);sun=SUN*(1/l);const char*nm[]={"door shut","door open","20 cm hole"};
for(int kind=0;kind<3;kind++){scene(kind);R g(1);vector<D>ds;while(ds.size()<2400){int rm=1+(ds.size()&1);double x0=rm==1?T:4+T,x1=rm==1?4:LX+2*T;int f=g()%6;V p={x0+(x1-x0)*u(g),LY*u(g),LZ*u(g)},n={0,0,0};int a=f/2;n[a]=f&1?-1:1;double lo=a==0?x0:0,hi=a==0?x1:a==1?LY:LZ;p[a]=f&1?hi-1e-5:lo+1e-5;double t,al;V h;if(!hit(p+n*.01,n*-1,.05,t,h,al))continue;ds.push_back({p,n,0,rm});}
par(ds.size(),[&](int i){R r(100+i);ds[i].truth=light(ds[i].p,ds[i].n,6000,r);});
for(double sp:{.5,1.}){vector<double>e[4][3];vector<double>lk[4];
for(int off=0;off<4;off++){R q(50+off);V o={-1.2-u(q)*sp,-1.2-u(q)*sp,-.2-u(q)*sp};int nx=ceil(11/sp)+1,ny=ceil(7/sp)+1,nz=ceil(4.2/sp)+1;vector<array<float,6>>pr(nx*ny*nz);auto pos=[&](int i,int j,int k){return V{o.x+i*sp,o.y+j*sp,o.z+k*sp};};
par(pr.size(),[&](int m){R r(9999*off+m);V p=pos(m%nx,m/nx%ny,m/nx/ny);if(p.z<0)p.z=.01;for(int f=0;f<6;f++){V n={0,0,0};n[f/2]=f&1?-1:1;pr[m][f]=light(p,n,700,r);}});
for(auto&d:ds){int f=0;for(int a=0;a<3;a++)if(d.n[a]!=0)f=a*2+(d.n[a]<0);V p=d.p+d.n*.12,eye=p;V s={(p.x-o.x)/sp,(p.y-o.y)/sp,(p.z-o.z)/sp};int I=s.x,J=s.y,K=s.z;double w[4]={0},v[4]={0};
for(int c=0;c<8;c++){int i=I+(c&1),j=J+(c>>1&1),k=K+(c>>2);if(i>=nx||j>=ny||k>=nz)continue;V a=pos(i,j,k);if(a.z<0)a.z=.01;double b=((c&1)?s.x-I:1-s.x+I)*((c>>1&1)?s.y-J:1-s.y+J)*((c>>2)?s.z-K:1-s.z+K)+1e-6;double x=pr[(k*ny+j)*nx+i][f];w[0]+=b;v[0]+=b*x;if(seen(eye,a)){w[1]+=b;v[1]+=b*x;}if(room(a)==d.room){w[2]+=b;v[2]+=b*x;}}
for(int m=0;m<3;m++){double x=w[m]>0?v[m]/w[m]:0;if(d.room==1)lk[m].push_back(x-d.truth);e[m][d.room].push_back(fabs(x-d.truth)/max(d.truth,1e-3));}}}
double ta=0,tb=0;int na=0,nb=0;for(auto&d:ds)if(d.room==1)ta+=d.truth,na++;else tb+=d.truth,nb++;
printf("\n%s, points every %.1f m. True light: room A %.4f, room B %.3f of an open field\n",nm[kind],sp,ta/na,tb/nb);const char*w[]={"plain grid","sight test","own points per room"};
for(int m=0;m<3;m++){auto med=[](vector<double>v,double q){sort(v.begin(),v.end());return v[size_t(q*(v.size()-1))];};printf("  %-20s room A too bright: middle %.4f worst tenth %.4f | off in A: middle %3.0f%% worst tenth %4.0f%% | off in B: middle %3.0f%% worst tenth %3.0f%%\n",w[m],med(lk[m],.5),med(lk[m],.9),kind?100*med(e[m][1],.5):0,kind?100*med(e[m][1],.9):0,100*med(e[m][2],.5),100*med(e[m][2],.9));}fflush(stdout);}}}
