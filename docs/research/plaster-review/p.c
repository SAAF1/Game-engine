#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
typedef struct{double x,y,z;}V;
static V v(double x,double y,double z){V r={x,y,z};return r;}
static V add(V a,V b){return v(a.x+b.x,a.y+b.y,a.z+b.z);} static V sub(V a,V b){return v(a.x-b.x,a.y-b.y,a.z-b.z);}
static V mul(V a,double s){return v(a.x*s,a.y*s,a.z*s);} static double dot(V a,V b){return a.x*b.x+a.y*b.y+a.z*b.z;}
static double len(V a){return sqrt(dot(a,a));}
static double h3(int x,int y,int z){uint32_t n=(uint32_t)x*374761393u+(uint32_t)y*668265263u+(uint32_t)z*2147483647u;n=(n^(n>>13))*1274126177u;n^=n>>16;n*=2246822519u;return ((n^(n>>13))&0xffffff)/16777215.0;}
static double ns(V p){int x=floor(p.x),y=floor(p.y),z=floor(p.z);double a=p.x-x,b=p.y-y,c=p.z-z;a=a*a*(3-2*a);b=b*b*(3-2*b);c=c*c*(3-2*c);
 double s=0;for(int i=0;i<8;i++)s+=h3(x+(i&1),y+((i>>1)&1),z+(i>>2))*((i&1)?a:1-a)*((i&2)?b:1-b)*((i&4)?c:1-c);return s;}
void noise(int n,const double*p,double scale,double seed,double*o){for(int i=0;i<n;i++)o[i]=ns(v(p[3*i]/scale+seed,p[3*i+1]/scale+1.7*seed,p[3*i+2]/scale-seed));}
// boxes: cx cy cz hx hy hz cos sin ; spheres: x y z r
static const double*B,*S;static int nB,nS;static double W0,WN;long evals;
static const double*OB;static int nOB;void own(const double*b,int n){OB=b;nOB=n;}
static double boxes(const double*B,int n,V p){double m=1e9;for(int i=0;i<n;i++){const double*b=B+8*i;double x=p.x-b[0],y=p.y-b[1],z=p.z-b[2];
  double far_=m+b[3]+b[4]+b[5];if(m<1e8&&far_>0&&x*x+y*y+z*z>far_*far_)continue;
  double X=fabs(b[6]*x+b[7]*z)-b[3],Z=fabs(-b[7]*x+b[6]*z)-b[5],Y=fabs(y)-b[4],q=0,mx=X>Y?X:Y;if(Z>mx)mx=Z;if(mx<0)q=mx;else{if(X>0)q+=X*X;if(Y>0)q+=Y*Y;if(Z>0)q+=Z*Z;q=sqrt(q);}if(q<m)m=q;}return m;}
static double raw(V p){double m=boxes(B,nB,p);if(nOB&&m<.04){double o=boxes(OB,nOB,p);if(o>m)m-=o+.03;}
 for(int i=0;i<nS;i++){double q=len(sub(p,v(S[4*i],S[4*i+1],S[4*i+2])))-S[4*i+3];if(q<m)m=q;}return m;}
static double F(V p){evals++;double m=raw(p);if(m>W0+WN+0.03)return m-(W0+WN*0.5);
 double a=fabs(ns(add(mul(p,1/0.10),v(2,7,1)))-.5),w=W0+WN*(ns(mul(p,1/0.17))*1.5-0.25)-.10*a+0.03*(ns(add(mul(p,1/0.035),v(9,3,5)))-0.5);return m-w;}
void field(int n,const double*p,const double*b,int nb,const double*s,int nsph,double w0,double wn,double*o){B=b;nB=nb;S=s;nS=nsph;W0=w0;WN=wn;for(int i=0;i<n;i++)o[i]=F(v(p[3*i],p[3*i+1],p[3*i+2]));}
typedef struct{V p,in,n;double f;}P;
static double*O;static int nO,cap;static double L,T,SL;static int over;
static void put(V a,V b,V c,V na,V nb_,V nc,int kind){if(nO>=cap){over=1;return;}double*o=O+19*nO++;V q[6]={a,b,c,na,nb_,nc};for(int i=0;i<6;i++){o[3*i]=q[i].x;o[3*i+1]=q[i].y;o[3*i+2]=q[i].z;}o[18]=kind;}
static int less(V a,V b){return a.x!=b.x?a.x<b.x:a.y!=b.y?a.y<b.y:a.z<b.z;}
static P mix(P a,P b,double t){P r;r.p=add(a.p,mul(sub(b.p,a.p),t));r.in=add(a.in,mul(sub(b.in,a.in),t));r.n=add(a.n,mul(sub(b.n,a.n),t));r.f=0;return r;}
static P mid(P a,P b){P r;if(less(b.p,a.p)){P t=a;a=b;b=t;}r=mix(a,b,.5);r.f=F(r.p);return r;}
static P cross0(P a,P b){if(less(b.p,a.p)){P t=a;a=b;b=t;}return mix(a,b,a.f/(a.f-b.f));}
typedef struct{V p,n[3];int k,done;V b;}Q;static Q*cp;static int ncp;static int*ch;static int(*sg)[2];static int nsg;static V*sn;
#define CH (1<<19)
static int point(V p,V n){double d[3]={p.x,p.y,p.z};uint64_t h=0;for(int i=0;i<3;i++){uint64_t w;memcpy(&w,d+i,8);h=(h^w)*0x9E3779B97F4A7C15ull;h^=h>>31;}int s=h&(CH-1);
 while(ch[s]>=0){Q*q=cp+ch[s];if(q->p.x==p.x&&q->p.y==p.y&&q->p.z==p.z){int same=0;for(int i=0;i<q->k;i++)if(dot(q->n[i],n)>.9)same=1;if(!same&&q->k<3)q->n[q->k++]=n;return ch[s];}s=(s+1)&(CH-1);}
 cp[ncp].p=p;cp[ncp].n[0]=n;cp[ncp].k=1;cp[ncp].done=0;ch[s]=ncp;return ncp++;}
static void strip(P x,P y){sg[nsg][0]=point(x.p,x.n);sg[nsg][1]=point(y.p,y.n);sn[nsg++]=x.n;}
static V bottom(Q*q){if(q->done)return q->b;V in=v(0,0,0);for(int i=0;i<q->k;i++)in=sub(in,q->n[i]);double e=.006;V p=q->p,g=v(F(add(p,v(e,0,0)))-F(add(p,v(-e,0,0))),F(add(p,v(0,e,0)))-F(add(p,v(0,-e,0))),F(add(p,v(0,0,e)))-F(add(p,v(0,0,-e))));
 for(int i=0;i<q->k;i++)g=sub(g,mul(q->n[i],dot(g,q->n[i])));double l=len(g);if(l<1e-9)l=1;q->done=1;
 return q->b=sub(add(p,mul(in,T)),mul(g,SL*(.4+1.2*ns(mul(p,1/.03)))/l));}
static void go(P a,P b,P c,int d){
 P q[3]={a,b,c};int best=-1;double bl=0;
 for(int i=0;i<3;i++){P s=q[i],e=q[(i+1)%3];double l=len(sub(s.p,e.p));if(l<=L||l<=bl)continue;P m=mid(s,e);if(fabs(m.f)<l*1.5+.02){best=i;bl=l;}}
 if(best>=0&&d<60){P s=q[best],e=q[(best+1)%3],o=q[(best+2)%3],m=mid(s,e);go(s,m,o,d+1);go(m,e,o,d+1);return;}
 int k=(a.f>=0)+(b.f>=0)+(c.f>=0);if(k==3){put(a.p,b.p,c.p,a.n,b.n,c.n,0);return;}if(k==0)return;
 for(int r=0;r<3;r++){P s=q[r],e=q[(r+1)%3],o=q[(r+2)%3];
  if(k==1&&s.f>=0){P x=cross0(s,e),y=cross0(s,o);put(s.p,x.p,y.p,s.n,x.n,y.n,0);strip(x,y);return;}
  if(k==2&&s.f<0){P x=cross0(s,e),y=cross0(s,o);put(x.p,e.p,o.p,x.n,e.n,o.n,0);put(x.p,o.p,y.p,x.n,o.n,y.n,0);strip(x,y);return;}}
}
// islands: join by welded corners, drop pieces of face under `least` square metres
static uint64_t key(const double*p){int64_t a=llround(p[0]*1e5),b=llround(p[1]*1e5),c=llround(p[2]*1e5);uint64_t h=a*73856093ull^b*19349663ull^c*83492791ull;h^=h>>29;h*=0xbf58476d1ce4e5b9ull;h^=h>>32;return h?h:1;}
static int*par;static int root(int i){while(par[i]!=i)i=par[i]=par[par[i]];return i;}
static int islands(double least){int M=1;while(M<nO*6)M*=2;uint64_t*hk=calloc(M,8);int*hv=malloc(M*sizeof(int));par=malloc((nO+1)*sizeof(int));double*ar=calloc(nO+1,8);
 for(int i=0;i<nO;i++)par[i]=i;
 for(int i=0;i<nO;i++)for(int j=0;j<3;j++){uint64_t k=key(O+19*i+3*j);int s=k&(M-1);while(hk[s]&&hk[s]!=k)s=(s+1)&(M-1);if(hk[s]){par[root(i)]=root(hv[s]);}else{hk[s]=k;hv[s]=i;}}
 for(int i=0;i<nO;i++)if(O[19*i+18]==0){double*o=O+19*i;V a=v(o[0],o[1],o[2]),e=sub(v(o[3],o[4],o[5]),a),f=sub(v(o[6],o[7],o[8]),a);ar[root(i)]+=.5*len(v(e.y*f.z-e.z*f.y,e.z*f.x-e.x*f.z,e.x*f.y-e.y*f.x));}
 int n=0;for(int i=0;i<nO;i++)if(ar[root(i)]>=least){if(n!=i)memmove(O+19*n,O+19*i,19*8);n++;}
 // roots index old places; only counts matter from here
 free(hk);free(hv);free(par);free(ar);int gone=nO-n;nO=n;return gone;}
// in: per triangle 3 x (pos, inward, normal)
int cut(int n,const double*t,const double*b,int nb,const double*s,int nsph,double w0,double wn,double l,double thick,double slant,double least,double*out,int c,int*gone){
 B=b;nB=nb;S=s;nS=nsph;W0=w0;WN=wn;L=l;T=thick;SL=slant;O=out;nO=0;cap=c;evals=0;over=0;ncp=nsg=0;cp=malloc(sizeof(Q)*c);sg=malloc(8*c);sn=malloc(sizeof(V)*c);ch=malloc(4*CH);memset(ch,255,4*CH);
 for(int i=0;i<n;i++){P q[3];for(int j=0;j<3;j++){const double*d=t+27*i+9*j;q[j].p=v(d[0],d[1],d[2]);q[j].in=v(d[3],d[4],d[5]);q[j].n=v(d[6],d[7],d[8]);q[j].f=F(q[j].p);}go(q[0],q[1],q[2],0);}
 for(int i=0;i<nsg;i++){Q*x=cp+sg[i][0],*y=cp+sg[i][1];V a=bottom(x),b_=bottom(y);put(x->p,a,y->p,sn[i],sn[i],sn[i],1);put(y->p,a,b_,sn[i],sn[i],sn[i],1);}free(cp);free(sg);free(sn);free(ch);
 *gone=least>0?islands(least):0;return over?-1:nO;}
// z-buffer. t: n x 9 in camera space (x right, y up, z forward); persp k=focal px, or ortho when k<0
void raster(int n,const double*t,int w,int h,double k,double*zb,int*id,int base){
 for(int i=0;i<n;i++){const double*q=t+9*i;double X[3],Y[3],Z[3];int bad=0;for(int j=0;j<3;j++){double z=q[3*j+2];if(k>0){if(z<.05){bad=1;break;}X[j]=w/2.+k*q[3*j]/z;Y[j]=h/2.-k*q[3*j+1]/z;Z[j]=1/z;}else{X[j]=w/2.-k*q[3*j];Y[j]=h/2.+k*q[3*j+1];Z[j]=-z;}}
  if(bad)continue;double A=(X[1]-X[0])*(Y[2]-Y[0])-(X[2]-X[0])*(Y[1]-Y[0]);if(fabs(A)<1e-12)continue;
  double x0=fmin(X[0],fmin(X[1],X[2])),x1=fmax(X[0],fmax(X[1],X[2])),y0=fmin(Y[0],fmin(Y[1],Y[2])),y1=fmax(Y[0],fmax(Y[1],Y[2]));
  int a=fmax(0,floor(x0)),b=fmin(w-1,ceil(x1)),c=fmax(0,floor(y0)),d=fmin(h-1,ceil(y1));
  for(int y=c;y<=d;y++)for(int x=a;x<=b;x++){double px=x+.5,py=y+.5;double u=((X[1]-px)*(Y[2]-py)-(X[2]-px)*(Y[1]-py))/A,vv=((X[2]-px)*(Y[0]-py)-(X[0]-px)*(Y[2]-py))/A,ww=1-u-vv;
   if(u<0||vv<0||ww<0)continue;double z=u*Z[0]+vv*Z[1]+ww*Z[2];if(z>zb[y*w+x]){zb[y*w+x]=z;id[y*w+x]=base+i;}}}}
