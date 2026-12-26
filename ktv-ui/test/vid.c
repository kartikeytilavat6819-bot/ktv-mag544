// vid <event node> <key> <times> <seconds>: presses a key while a channel plays; prints when the old video stops and the new one starts (video layers' buffers)
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <time.h>
#include <sys/ioctl.h>
#include <unistd.h>
#include <linux/input.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>
static int fd;static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
static uint32_t fb(uint32_t p){struct drm_mode_get_plane q={.plane_id=p};return ioctl(fd,DRM_IOCTL_MODE_GETPLANE,&q)?0:q.fb_id;}
int main(int c,char**v){fd=open("/dev/dri/card0",O_RDWR);ioctl(fd,DRM_IOCTL_DROP_MASTER,0);struct drm_set_client_cap cap={DRM_CLIENT_CAP_UNIVERSAL_PLANES,1};ioctl(fd,DRM_IOCTL_SET_CLIENT_CAP,&cap);int e=open(v[1],O_RDWR);
 for(int i=0;i<atoi(v[3]);i++){struct input_event k[2];struct timespec w;clock_gettime(CLOCK_REALTIME,&w);double t=now();for(int d=1;d>=0;d--){memset(k,0,sizeof k);k[0].type=1;k[0].code=atoi(v[2]);k[0].value=d;write(e,k,sizeof k);if(d)usleep(2000);}
  printf("press %lld.%03ld:",(long long)w.tv_sec,w.tv_nsec/1000000);uint32_t a=fb(45),b=fb(48);double last=t,change=0;int n=0;while(now()-t<atof(v[4])*1000){uint32_t x=fb(45),y=fb(48);if(x!=a||y!=b){double s=now();if(s-last>150)printf("  still %.0f..%.0f",last-t,s-t);if((!a&&x)||(!b&&y))printf("  video on %.0f",s-t);if((a&&!x)||(b&&!y))printf("  off %.0f",s-t);last=s;a=x;b=y;n++;}usleep(2000);}printf("  (%d video pictures)\n",n);fflush(stdout);}return 0;}
