#!/bin/sh
# $1 minutes of random moving about in every screen; OK only on the bar at the top, so nothing gets played
Q=/usr/local/share/app/bin/sendqtevent; k() { $Q -kqt 0x010000$1; sleep $2; }; end=$(( $(date +%s) + $1 * 60 )); n=0
rss() { awk '/VmRSS/{print int($2/1024)}' /proc/$(pidof $1)/status; }
while [ $(date +%s) -lt $end ]; do
  t=$((RANDOM % 6)); k 3a 0.5; for i in 1 2 3 4 5 6 7 8 9 10; do k 13 0.08; done; for i in 1 2 3 4 5 6; do k 12 0.05; done; i=0; while [ $i -lt $t ]; do k 14 0.05; i=$((i+1)); done; k 04 1.5
  i=0; while [ $i -lt 45 ]; do case $((RANDOM % 9)) in 0|1|2) d=15;; 3|4|5) d=14;; 6|7) d=12;; 8) d=13;; esac; k $d 0.$((RANDOM % 3 + 1)); i=$((i+1)); done
  n=$((n+1)); echo "$n tab $t engine $(rss ktv-ui) MB page $(rss stbapp) MB free $(free -m | awk '/Mem/{print $NF}') $(curl -s 127.0.0.1:8097/stat | cut -d, -f3-7) gpu $(awk "/used_pages/&&/total/{print \$4}" /sys/class/misc/mali0/device/gpu_memory)" >> /tmp/soak.txt
done; echo done >> /tmp/soak.txt
