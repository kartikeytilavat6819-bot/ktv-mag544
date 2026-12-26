#!/bin/sh
# Starts the box's window system the way its maker does (/usr/bin/westeros-init), plus ktv-lane.so. If the window system ends more than
# 3 times since the box was switched on, it is started without us: a picture through the slow way beats no picture.
L=${KTV_LANE:-/mnt/Userfs/home/ktv-lane.so}; N=/run/ktv-lane-starts; n=$(( $(cat $N 2>/dev/null || echo 0) + 1 )); echo $n > $N; rm -f /run/ktv-lane
[ -s "$L" ] && [ $n -le 3 ] && sed "s#^export LD_PRELOAD=#export LD_PRELOAD=$L:#" /usr/bin/westeros-init > /run/westeros-init && exec /bin/sh /run/westeros-init
exec /usr/bin/westeros-init
