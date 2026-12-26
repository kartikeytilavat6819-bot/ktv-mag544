// lag: presses a key where the remote's receiver delivers it and watches the buffer the display really scans out.
// lag <event node> <key code> <back code> <times> ; prints ms from the press to the first changed picture on the cable
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <time.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>
#include <linux/input.h>
#include <linux/dma-buf.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>
static int fd; static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
static struct {uint32_t id;uint8_t*m;int d;uint32_t w,h,p;} B[64]; static int nb;
static uint32_t plane;
static uint32_t cur(void){struct drm_mode_get_plane q={.plane_id=38};if(!ioctl(fd,DRM_IOCTL_MODE_GETPLANE,&q)&&q.fb_id)return q.fb_id;struct drm_mode_get_plane p={.plane_id=plane};if(ioctl(fd,DRM_IOCTL_MODE_GETPLANE,&p))return 0;return p.fb_id;}
static uint64_t look(uint32_t id){int i;for(i=0;i<nb&&B[i].id!=id;i++);if(i==nb){if(nb==64)return 0;struct drm_mode_fb_cmd f={.fb_id=id};if(ioctl(fd,DRM_IOCTL_MODE_GETFB,&f)||!f.handle)return 0;struct drm_prime_handle ph={.handle=f.handle,.flags=O_CLOEXEC};if(ioctl(fd,DRM_IOCTL_PRIME_HANDLE_TO_FD,&ph))return 0;
  void*m=mmap(0,(size_t)f.pitch*f.height,PROT_READ,MAP_SHARED,ph.fd,0);if(m==MAP_FAILED)return 0;B[i].id=id;B[i].m=m;B[i].d=ph.fd;B[i].w=f.width;B[i].h=f.height;B[i].p=f.pitch;nb++;}
  struct dma_buf_sync s={DMA_BUF_SYNC_START|DMA_BUF_SYNC_READ};ioctl(B[i].d,DMA_BUF_IOCTL_SYNC,&s);uint64_t h=1469598103934665603ull;for(uint32_t y=5;y<B[i].h;y+=15)for(uint32_t x=3;x<B[i].w;x+=24){h^=*(uint32_t*)(B[i].m+y*B[i].p+x*4);h*=1099511628211ull;}
  s.flags=DMA_BUF_SYNC_END|DMA_BUF_SYNC_READ;ioctl(B[i].d,DMA_BUF_IOCTL_SYNC,&s);return h;}
static void key(int e,int c){struct input_event v[2];for(int d=1;d>=0;d--){memset(v,0,sizeof v);v[0].type=EV_KEY;v[0].code=c;v[0].value=d;v[1].type=EV_SYN;if(write(e,v,sizeof v)<0)perror("write");if(d)usleep(1000);}}
static double vb(void){union drm_wait_vblank v;memset(&v,0,sizeof v);v.request.type=_DRM_VBLANK_RELATIVE;v.request.sequence=0;ioctl(fd,DRM_IOCTL_WAIT_VBLANK,&v);return v.reply.tval_sec*1e3+v.reply.tval_usec/1e3;}
static int cmp(const void*a,const void*b){double x=*(double*)a-*(double*)b;return x<0?-1:x>0;}
int main(int c,char**v){fd=open("/dev/dri/card0",O_RDWR|O_CLOEXEC);ioctl(fd,DRM_IOCTL_DROP_MASTER,0);struct drm_set_client_cap cap={DRM_CLIENT_CAP_UNIVERSAL_PLANES,1};ioctl(fd,DRM_IOCTL_SET_CLIENT_CAP,&cap);
  uint32_t ids[32];struct drm_mode_get_plane_res r={.plane_id_ptr=(uintptr_t)ids,.count_planes=32};ioctl(fd,DRM_IOCTL_MODE_GETPLANERESOURCES,&r);
  for(uint32_t i=0;i<r.count_planes;i++){struct drm_mode_get_plane p={.plane_id=ids[i]};uint32_t fm[64];p.format_type_ptr=(uintptr_t)fm;p.count_format_types=64;ioctl(fd,DRM_IOCTL_MODE_GETPLANE,&p);if(c<4){printf("plane %u fb %u crtc %u possible %x formats",ids[i],p.fb_id,p.crtc_id,p.possible_crtcs);for(uint32_t k=0;k<p.count_format_types&&k<64;k++)printf(" %.4s",(char*)&fm[k]);puts("");}if(p.fb_id&&!plane)plane=ids[i];}
  if(c<4){double t=now();uint32_t l=cur();int n=0,k=0;uint64_t h=look(l);while(now()-t<2000){uint32_t f=cur();if(f!=l){l=f;n++;uint64_t g=look(f);if(g!=h){h=g;k++;}}usleep(300);}printf("2 s: %d flips, %d of them with a new picture; one look costs ",n,k);t=now();look(l);printf("%.2f ms\n",now()-t);return 0;}
  int rf=open("/run/ktv-lane",O_RDWR);uint32_t*R=rf<0?0:mmap(0,4096,PROT_READ,MAP_SHARED,rf,0);int e=open(v[1],O_RDWR);if(e<0){perror(v[1]);return 1;}int n=atoi(v[4]);double all[500];int got=0;srand(time(0));
  for(int i=0;i<n;i++){usleep(700000+rand()%17000);uint32_t l=cur();uint64_t h=look(l);double t=now();key(e,atoi(i&1?v[3]:v[2]));double k=0;int fl=0;while(now()-t<400){uint32_t f=cur();if(f&&f!=l){double w=now();l=f;fl++;if(look(f)!=h){k=w;break;}}usleep(200);}
    printf("press %.1f  screen %.1f  = %.1f ms  (%d flips) refresh %.1f\n",t,k,k-t,fl,vb());double b=vb();while(b<k)b+=1000./60;while(b-1000./60>k)b-=1000./60;printf("   handed in %.1f, on the cable %.1f\n",k-t,b-t);if(k)all[got++]=b-t;if(R&&c>5){usleep(30000);uint32_t n=R[511],a=((uint32_t)(int64_t)(t*1000))&0x1FFFFFFF;printf("   ");for(uint32_t j=n>40?n-40:0;j<n;j++){uint32_t x=R[512+(j&511)];double d=((int)((x&0x1FFFFFFF)-a))/1e3;if(d>-20&&d<60)printf(" %s%.1f",(char*[]){"?","C","s","OURS","fail","w","V","go"}[x>>29],d);}puts("");}}
  qsort(all,got,sizeof*all,cmp);if(got)printf("RESULT %d of %d seen, fastest %.1f median %.1f 90%% %.1f worst %.1f ms\n",got,n,all[0],all[got/2],all[got*9/10],all[got-1]);return 0;}
