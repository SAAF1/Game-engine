#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#include <string.h>
#define G 9.80665
#define TAUd 6.283185307179586
typedef struct{double a,wl,h,s,p;}W; typedef struct{const char*n;int c;W w[16];}Sea;
Sea seas[]={
{"m1",3,{{1,90,143,.4,0},{.6,55,107,.4,1.3},{.3,31,204,.3,2.1}}},
{"breeze",6,{{.2,34,120,.8,0},{.17,25,145,.8,1.9},{.13,18,98,.8,4.2},{.1,13,131,.8,.7},{.07,9,160,.8,2.8},{.05,6.5,110,.8,5.1}}},
{"swell",3,{{2,180,20,.8,0},{.8,90,55,.8,2},{.3,40,350,.8,4}}},
{"steep(fold .60)",3,{{3,90,143,1,0},{1.6,55,107,1,1.3},{1.0,31,204,1,2.1}}},
};
Sea*S;double T,ox,oz; // origin
typedef struct{float dx,dz,k,ph,a,s;}T_;T_ w[16];int n;float top,bend;
double kk(W*q){return TAUd/q->wl;}
void setup(){n=S->c;double b=0,st=0,bu=0,bb=0,hi=0;for(int i=0;i<n;i++){W*q=&S->w[i];double k=kk(q);b+=q->a*k*k;st+=q->a*k;bu+=q->a*q->s*k;bb+=q->a*q->s*k*k;hi+=q->a;
 double r=q->h*M_PI/180,dx=sin(r),dz=-cos(r);double ph=q->p+k*(dx*ox+dz*oz)-sqrt(G*k)*T;ph=fmod(ph,TAUd);if(ph<0)ph+=TAUd;
 w[i]=(T_){dx,dz,k,ph,q->a,q->a*q->s};}
 bend=((float)b*(1+bu)+st*bb)/pow(1-bu,3);top=hi;}
double exact(double x,double z,double*nx,double*nz){ // world rel to origin; newton-damped
 double px=x,pz=z,h=0,hx,hz,a,b,d;for(int it=0;it<200;it++){double mx=0,mz=0;h=hx=hz=0;a=1;b=0;d=1;
 for(int i=0;i<n;i++){W*q=&S->w[i];double k=kk(q),r=q->h*M_PI/180,dx=sin(r),dz=-cos(r);double an=k*(dx*(px+ox)+dz*(pz+oz))-sqrt(G*k)*T+q->p;double c=cos(an),s=sin(an),sd=q->a*q->s;
  mx+=sd*dx*c;mz+=sd*dz*c;h+=q->a*s;hx+=q->a*k*c*dx;hz+=q->a*k*c*dz;a-=sd*k*s*dx*dx;b-=sd*k*s*dx*dz;d-=sd*k*s*dz*dz;}
  double ex=x-px-mx,ez=z-pz-mz;if(hypot(ex,ez)<1e-9)break;double D=a*d-b*b;double sx=(d*ex-b*ez)/D,sz=(a*ez-b*ex)/D;if(it>30){sx=ex*.7;sz=ez*.7;}px+=sx;pz+=sz;}
 if(nx){double D=a*d-b*b;*nx=(d*hx-b*hz)/D;*nz=(a*hz-b*hx)/D;}
 return h;}
typedef struct{float x,y,z;}V;
V rw(float x,float z,float*sw){float h=0,sx=0,sz=0,lx=0,lz=0;for(int r=0;r<2;r++){float rx=x-sw[0],rz=z-sw[1],mx=0,mz=0;h=sx=sz=0;
 for(int i=0;i<n;i++){float an=w[i].k*(w[i].dx*rx+w[i].dz*rz)+w[i].ph;float c=cosf(an);h+=w[i].a*sinf(an);sx+=w[i].dx*(w[i].a*w[i].k*c);sz+=w[i].dz*(w[i].a*w[i].k*c);mx+=w[i].dx*(w[i].s*c);mz+=w[i].dz*(w[i].s*c);}
 lx=sw[0]-mx;lz=sw[1]-mz;sw[0]=mx;sw[1]=mz;}
 return (V){h+sx*lx+sz*lz,sx,sz};}
int steps;float hitt;int lastout;
int trace(V e,V r,float pixel){float sw[2]={0,0};float start=e.y;int above=start>=top||(start>-top&&start>rw(e.x,e.z,sw).x);float up=above?1:-1;float height=up*start,climb=up*r.y;steps=0;lastout=0;
 if(height>=top&&climb>=0)return 0;float hl=sqrtf(r.x*r.x+r.z*r.z);float fur=40000.f/fmaxf(hl,.01f);float t=fmaxf(height-top,0)/fmaxf(-climb,1e-9f);
 float lv=climb<0?(height+top)/fmaxf(-climb,1e-9f):(top-height)/fmaxf(climb,1e-9f);float end=fminf(lv*1.0001f+.1f,fur);sw[0]=sw[1]=0;
 for(int i=0;i<2000&&t<end;i++){steps++;float ax=e.x+t*r.x,az=e.z+t*r.z;V q=rw(ax,az,sw);float gap=height+t*climb-up*q.x;float cl=fminf(fmaxf(.2f*pixel*t,.001f),.02f);
  if(gap<=cl||i==1999){hitt=t;lastout=gap>cl;return 1;}
  float cs=climb-up*(q.y*r.x+q.z*r.z);float root=sqrtf(cs*cs+2*bend*gap);t+=fmaxf(cs>0?(cs+root)/bend:2*gap/(root-cs),.5f*cl);}
 return 0;}
int main(int c,char**v){ // sea fov height t0 t1 nt bearings coldiv far skipcheck
 S=&seas[atoi(v[1])];double fov=atof(v[2])*M_PI/180,H=atof(v[3]);double t0=atof(v[4]),t1=atof(v[5]);int nt=atoi(v[6]);int nb=atoi(v[7]);int cd=atoi(v[8]);double far=atof(v[9]);int sk=atoi(v[10]);double tilt=c>11?atof(v[11])*M_PI/180:-0.3*fov;
 double pix=2*tan(fov/2)/1080;ox=far;oz=-far;double W_=1920;
 double gw=0,gn=0,gs=0;long tot=0,bad=0,cap=0,st=0,mst=0,all=0,skip=0,miss=0;double wt=0,wb=0;int badviews=0,views=0;
 for(int a=0;a<nt;a++){T=nt>1?t0+(t1-t0)*a/(nt-1):t0;setup();double at0=exact(0,0,0,0);
 for(int b=0;b<nb;b++){double yaw=nb==4?(double[]){.3,1.9,3.4,5.0}[b]:b*TAUd/nb;long vb=0;views++;
  for(int y=0;y<1080;y+=(cd>=16?2:1))for(int x=cd/2;x<1920;x+=cd){double rt=((x+.5)/W_*2-1)*tan(fov/2)*W_/1080,u=(1-(y+.5)/1080*2)*tan(fov/2);
   double X=rt,Y=u*cos(tilt)+sin(tilt)*1,Z=u*sin(tilt)-cos(tilt);
   double cx=cos(yaw),sx=sin(yaw);double X2=cx*X+sx*Z,Z2=-sx*X+cx*Z;double L=sqrt(X2*X2+Y*Y+Z2*Z2);double rx=X2/L,ry=Y/L,rz=Z2/L;all++;
   V r={rx,ry,rz},e={0,H,0};int h=trace(e,r,(float)pix);st+=steps;if(steps>mst)mst=steps;if(steps>=2000)cap++;
   if(!h){double D=sqrt(rx*rx+rz*rz);if(-ry/D>(H+top)/39000.)miss++;continue;}
   double t=hitt,px=rx*t,py=H+ry*t,pz=rz*t;tot++;double er=fabs(py-exact(px,pz,0,0));
   if(t<150){if(er>gn)gn=er;if(er>.05)bad++,vb++;}else{double ep=er/(t*pix);if(ep>gw){gw=ep;wt=T;wb=yaw;}if(ep>1)bad++,vb++;}
   if(sk&&(x/cd)%4==0&&y%16==0){double sh=1e9;for(int i=0;i<n;i++)if(S->w[i].wl<sh)sh=S->w[i].wl;double f=H>top?(H-top)/-ry:0;double sg=H>at0?1:-1;double m=0;for(double q=f+sh/24;q<t;q+=sh/24){double d=sg*(exact(rx*q,rz*q,0,0)-(H+ry*q))/(fmax(q,150)*pix);if(d>m)m=d;}if(m>gs)gs=m;if(m>1)skip++;}
  }if(vb)badviews++;}}
 printf("%s fov %s h %g: hits %ld near worst %.1f mm, far worst %.3f px (T=%.2f yaw %.2f), bad px %ld in %d/%d views, steps mean %.1f max %ld, capped %ld, missing %ld, firstwater worst %.2f px n>1 %ld\n",S->n,v[2],H,tot,gn*1000,gw,wt,wb,bad,badviews,views,(double)st/all,mst,cap,miss,gs,skip);
}
