#!/bin/sh
# What is this box? Only reads, changes nothing. Leaves out addresses, serial numbers and passwords, so the answer can go into an issue.
# On the box:  sh look.sh     From a computer:  ssh root@<box> sh -s < tools/look.sh     or:  python tools/stb.py run tools/look.sh
h() { printf '\n## %s\n' "$1"; }
f() { for p in "$@"; do [ -f "$p" ] && [ -r "$p" ] && printf '%s: %s\n' "$p" "$(tr '\0' ' ' < "$p" 2>/dev/null | head -n 2 | tr '\n' ' ' | cut -c1-200)"; done; }
l() { ls -d "$@" 2>/dev/null | head -n 40 | tr '\n' ' '; echo; }
c() { for p in "$@"; do command -v "$p" >/dev/null 2>&1 && printf '%s ' "$p"; done; echo; }

h "Box"; f /proc/device-tree/model /proc/device-tree/compatible; uname -srm; id -u | sed 's/^/user number (0 = root): /'
grep -hE '^(PRETTY_NAME|VERSION|ID)=' /etc/os-release 2>/dev/null; [ -e /system/build.prop ] && echo "ANDROID"; ls -d /etc/enigma2 /etc/webos-release /etc/tizen-release 2>/dev/null
h "Processor and memory"; grep -E '^(Hardware|model name|CPU part|Features)' /proc/cpuinfo 2>/dev/null | sort | uniq -c | cut -c1-200; grep -E '^(MemTotal|MemAvailable|SwapTotal)' /proc/meminfo 2>/dev/null
f /sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor
h "C library (decides how programs must be built)"; l /lib/ld-* /lib64/ld-* /lib/*/ld-linux* /lib/libc.so* /lib/libc-*.so; getconf GNU_LIBC_VERSION 2>/dev/null
h "Graphics chip"; l /dev/mali* /dev/dri/* /dev/pvr* /dev/kgsl* /dev/nvidia* /dev/vchiq /dev/galcore /dev/fb*; f /sys/class/misc/mali0/device/gpuinfo /sys/class/mpgpu/cur_freq /sys/class/mpgpu/max_freq /sys/class/graphics/fb0/virtual_size
h "Drawing libraries"; for d in /usr/lib /lib /usr/lib/* /usr/local/lib /system/lib /vendor/lib; do [ -d "$d" ] && ls "$d" 2>/dev/null | grep -E '^lib(EGL|GLESv2|Mali|mali|wayland-(client|egl)|gbm|drm|westeros[a-z_]*|vulkan)\.so' | sed "s#^#$d/#; s#\.so.*#.so#"; done | sort -u | head -n 40
h "Display"; for p in /sys/class/drm/card*-*; do [ -r "$p/status" ] && echo "${p##*/}: $(cat "$p/status") $(head -n 1 "$p/modes" 2>/dev/null)"; done; f /sys/class/display/mode
[ -r /sys/kernel/debug/dri/0/state ] && grep -E '^(plane|crtc)|crtc=|fb=|crtc-pos=' /sys/kernel/debug/dri/0/state | head -n 60
h "Window system"; c weston westeros Xorg X surfaceflinger labwc sway cage; ls /run/*wayland* /run/*shell* /run/user/*/wayland-* 2>/dev/null | head -n 10
h "Players and tools"; c gst-launch-1.0 gst-inspect-1.0 mpv ffmpeg ffplay kodi omxplayer systemctl busybox python3 node curl wget modetest fw_printenv
h "Running programs"; for p in /proc/[0-9]*; do [ -e "$p/exe" ] && cat "$p/comm" 2>/dev/null; done | sort | uniq -c | sort -rn | head -n 60 | awk '{printf "%s%s  ", $2, ($1 > 1 ? "x" $1 : "")}'; echo
h "Remote and other input"; grep '^N: Name=' /proc/bus/input/devices 2>/dev/null | sort -u | cut -c1-90
h "Space, and where files can be written"; df -h 2>/dev/null | grep -vE '^(devtmpfs|udev|none|overlay|shm|//|[^ ]+:/)' | head -n 20; for d in /mnt/Userfs /opt /home /storage /data /usr/local /etc /tmp; do [ -d "$d" ] && [ -w "$d" ] && printf '%s ' "$d"; done; echo "<- writable"
echo; echo "Done. Nothing was changed."
