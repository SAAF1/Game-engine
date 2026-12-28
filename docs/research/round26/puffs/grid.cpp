// Moves things through a periodic box, and lights a box of smoke from six sides.
#include <cmath>
#include <vector>
#include <algorithm>
#include <cstring>
typedef float F;
static inline F at(const F*a,int n,F x,F y,F z,F*lo=0,F*hi=0){
  F fx=floorf(x),fy=floorf(y),fz=floorf(z);int i=((int)fx%n+n)%n,j=((int)fy%n+n)%n,k=((int)fz%n+n)%n;int I=i+1==n?0:i+1,J=j+1==n?0:j+1,K=k+1==n?0:k+1;
  F u=x-fx,v=y-fy,w=z-fz;size_t N=n;
  F a0=a[(i*N+j)*N+k],a1=a[(i*N+j)*N+K],a2=a[(i*N+J)*N+k],a3=a[(i*N+J)*N+K],b0=a[(I*N+j)*N+k],b1=a[(I*N+j)*N+K],b2=a[(I*N+J)*N+k],b3=a[(I*N+J)*N+K];
  if(lo){*lo=std::min({a0,a1,a2,a3,b0,b1,b2,b3});*hi=std::max({a0,a1,a2,a3,b0,b1,b2,b3});}
  F p=(a0*(1-w)+a1*w)*(1-v)+(a2*(1-w)+a3*w)*v,q=(b0*(1-w)+b1*w)*(1-v)+(b2*(1-w)+b3*w)*v;return p*(1-u)+q*u;}
extern "C"{
// f has n cells a side, the speeds m; speeds are in boxes per second. MacCormack, kept between its neighbours.
void carry(const F*f,F*out,int n,const F*u,const F*v,const F*w,int m,F dt){
  size_t N=n;std::vector<F> one(N*N*N);F s=(F)m/n,d=dt*n;
  #pragma omp parallel for
  for(int i=0;i<n;i++)for(int j=0;j<n;j++)for(int k=0;k<n;k++){
    F X=(i+.5f)*s-.5f,Y=(j+.5f)*s-.5f,Z=(k+.5f)*s-.5f;
    one[(i*N+j)*N+k]=at(f,n,i-d*at(u,m,X,Y,Z),j-d*at(v,m,X,Y,Z),k-d*at(w,m,X,Y,Z));}
  #pragma omp parallel for
  for(int i=0;i<n;i++)for(int j=0;j<n;j++)for(int k=0;k<n;k++){
    F X=(i+.5f)*s-.5f,Y=(j+.5f)*s-.5f,Z=(k+.5f)*s-.5f;F a=d*at(u,m,X,Y,Z),b=d*at(v,m,X,Y,Z),c=d*at(w,m,X,Y,Z);
    F back=at(one.data(),n,i+a,j+b,k+c),lo,hi;at(f,n,i-a,j-b,k-c,&lo,&hi);size_t q=(i*N+j)*N+k;
    out[q]=std::min(hi,std::max(lo,one[q]+.5f*(f[q]-back)));}
}
// rho[x][y][z] is optical depth per box. Seen from +z. out: 7 pictures n*n: +x +y +z -x -y -z, cover.
void light(const F*rho,int n,F*out,F direct,F asym){
  size_t N=n,A=N*N*N;const int c=n/64,M=64;std::vector<F> r(M*M*M,0);
  #pragma omp parallel for
  for(int i=0;i<M;i++)for(int j=0;j<M;j++)for(int k=0;k<M;k++){F s=0;for(int a=0;a<c;a++)for(int b=0;b<c;b++)for(int e=0;e<c;e++)s+=rho[((i*c+a)*N+j*c+b)*N+k*c+e];r[(i*M+j)*M+k]=s/(c*c*c)/M;}
  std::vector<F> view(A);
  #pragma omp parallel for
  for(int i=0;i<n;i++)for(int j=0;j<n;j++){F t=0;F*p=&view[(i*N+j)*N];const F*q=rho+(i*N+j)*N;F al=0;for(int k=n-1;k>=0;k--){F d=q[k]/n;F T=expf(-t);p[k]=T*(1-expf(-d));t+=d;al+=p[k];}out[6*N*N+(n-1-j)*N+i]=al;}
  for(int d=0;d<6;d++){int ax=d%3;bool pos=d<3;
    // sunlight that got here without being scattered, coarse, is what feeds the light that wanders
    std::vector<F> S(M*M*M),p(M*M*M,0);
    for(int a=0;a<M;a++)for(int b=0;b<M;b++){F t=0;for(int q=0;q<M;q++){int l=pos?M-1-q:q;size_t id=ax==0?(l*M+a)*M+b:ax==1?(a*M+l)*M+b:(a*M+b)*M+l;F e=r[id]*(1-asym);S[id]=expf(-t)*(1-expf(-e));t+=e;}}
    #define P(i,j,k) ((i)<0||(j)<0||(k)<0||(i)>=M||(j)>=M||(k)>=M?0.f:p[((i)*M+(j))*M+(k)])
    for(int it=0;it<70;it++)for(int col=0;col<2;col++){
      #pragma omp parallel for
      for(int i=0;i<M;i++)for(int j=0;j<M;j++)for(int k=(i+j+col)&1;k<M;k+=2){size_t id=(i*M+j)*M+k;
        F s0=r[id]*(1-asym)+.02f,num=S[id],den=0;
        #define W(a,b,e) {F s1=(a<0||b<0||e<0||a>=M||b>=M||e>=M)?.02f:r[((a)*M+(b))*M+(e)]*(1-asym)+.02f;F g=1/(3*.5f*(s0+s1)+1.f);num+=g*P(a,b,e);den+=g;}
        W(i-1,j,k)W(i+1,j,k)W(i,j-1,k)W(i,j+1,k)W(i,j,k-1)W(i,j,k+1)
        F nw=num/(den+1e-6f);p[id]+=1.6f*(nw-p[id]);}}
    // fine: how much of the light still comes straight (weakened as if forward scattering went on)
    std::vector<F> T(A);F e=(F)1/n;
    #pragma omp parallel for
    for(int a=0;a<n;a++)for(int b=0;b<n;b++){F t=0;for(int q=0;q<n;q++){int l=pos?n-1-q:q;size_t id=ax==0?(l*N+a)*N+b:ax==1?(a*N+l)*N+b:(a*N+b)*N+l;F x=rho[id]*e;T[id]=.6f*expf(-1.f*(t+.5f*x))+.4f*expf(-.3f*(t+.5f*x));t+=x;}}
    #pragma omp parallel for
    for(int i=0;i<n;i++)for(int j=0;j<n;j++){F s=0;for(int k=0;k<n;k++){size_t id=(i*N+j)*N+k;F w=view[id];if(w<1e-5f)continue;s+=w*(direct*T[id]+(1-direct)*std::min(1.5f,at(p.data(),M,(i+.5f)/c-.5f,(j+.5f)/c-.5f,(k+.5f)/c-.5f)));}out[d*N*N+(n-1-j)*N+i]=s;}
  }
}}
