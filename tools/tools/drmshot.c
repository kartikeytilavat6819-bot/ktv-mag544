// drmshot: dump every scanned-out DRM plane to /tmp/planeN.raw and print "N w h pitch bpp" per plane.
// Kernel 5.4 has no GETFB2, so format/modifier are unknown; the caller guesses BGRA from bpp=32.
#include <fcntl.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>

int main(void) {
    int fd = open("/dev/dri/card0", O_RDWR | O_CLOEXEC);
    if (fd < 0) { perror("open card0"); return 1; }
    struct drm_set_client_cap cap = { DRM_CLIENT_CAP_UNIVERSAL_PLANES, 1 };
    ioctl(fd, DRM_IOCTL_SET_CLIENT_CAP, &cap);

    uint32_t ids[32];
    struct drm_mode_get_plane_res res = {0};
    res.plane_id_ptr = (uintptr_t)ids; res.count_planes = 32;
    if (ioctl(fd, DRM_IOCTL_MODE_GETPLANERESOURCES, &res)) { perror("planeres"); return 1; }

    int found = 0;
    for (uint32_t i = 0; i < res.count_planes && i < 32; i++) {
        struct drm_mode_get_plane p = { .plane_id = ids[i] };
        if (ioctl(fd, DRM_IOCTL_MODE_GETPLANE, &p) || !p.fb_id) continue;
        struct drm_mode_fb_cmd fb = { .fb_id = p.fb_id };
        if (ioctl(fd, DRM_IOCTL_MODE_GETFB, &fb) || !fb.handle) { fprintf(stderr, "getfb %u failed\n", p.fb_id); continue; }
        size_t size = (size_t)fb.pitch * fb.height;
        void *m = MAP_FAILED;
        struct drm_prime_handle ph = { .handle = fb.handle, .flags = DRM_CLOEXEC };
        if (!ioctl(fd, DRM_IOCTL_PRIME_HANDLE_TO_FD, &ph))
            m = mmap(0, size, PROT_READ, MAP_SHARED, ph.fd, 0);
        if (m == MAP_FAILED) {  // fallback for dumb buffers
            struct drm_mode_map_dumb md = { .handle = fb.handle };
            if (!ioctl(fd, DRM_IOCTL_MODE_MAP_DUMB, &md))
                m = mmap(0, size, PROT_READ, MAP_SHARED, fd, md.offset);
        }
        if (m == MAP_FAILED) { fprintf(stderr, "map plane %u failed\n", ids[i]); continue; }
        char path[64]; snprintf(path, sizeof path, "/tmp/plane%d.raw", found);
        FILE *o = fopen(path, "wb");
        if (!o) { perror(path); return 1; }
        fwrite(m, 1, size, o); fclose(o);
        printf("%d %u %u %u %u\n", found++, fb.width, fb.height, fb.pitch, fb.bpp);
        munmap(m, size);
    }
    if (!found) fprintf(stderr, "no active planes (display off?)\n");
    return found ? 0 : 2;
}
