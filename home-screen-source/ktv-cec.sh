#!/bin/sh
# K TV CEC helper (runs as ktv-cec.service). The MAG544 firmware answers the TV's "switch to HDMI 2"
# over CEC but never leaves standby, and it ignores the TV's Standby. This watches the kernel's CEC log
# and leaves a note in glasshome-cmd; the K TV page polls it each second (injected keys don't reach it in standby).
#   TV broadcasts Standby (0f 36)                       -> box sleeps
#   TV powers on (first message after Standby)          -> open the K TV app on the TV, keep the box asleep
#   TV selects HDMI 2 (Set Stream Path / Routing Change) -> box wakes
# The Samsung reopens its last input (HDMI 2) at power-on and never autoruns K TV, so we launch it (only with tv set in js/config.js).
STATE=/mnt/Userfs/data/glasshome-power   # "on" / "off", written by the page (gSTB.SaveUserData)
CMD=/mnt/Userfs/data/glasshome-cmd        # "wake <time>" / "sleep <time>", read by the page
LOG=/ram/ktv-cec.log
# The app to open on a Samsung TV when it powers on (tv in js/config.js). Empty = the box simply wakes when the TV shows its input.
# shortcut: "20 00" below is HDMI 2; for another input change it (10 00 = HDMI 1)
KTV=$(sed -n "s/^ *tv: *'\([^']*\)'.*/\1/p" /mnt/Userfs/home/js/config.js)

echo 1 > /sys/class/cec/dbg_en           # kernel logs every CEC message to /dev/kmsg
start=$(cut -d. -f1 /proc/uptime)
last=0; last_cmd=; tv_off=0; reply=; rm -f /ram/ktv-opening /ram/ktv-hdmi2

# Phone remote (ktv-stream phone, uid 65534): its files live in memory; the page reaches them through links in the data folder
mkdir -p /ram/ktv; chown 65534 /ram/ktv
for l in phone.json:state.json phone-ch.json:ch.json epgwant:epgwant epgfill.json:epgfill.json; do ln -sfn /ram/ktv/${l#*:} /mnt/Userfs/data/glasshome-${l%:*}; done

log() { echo "$(date '+%T') $*" >> $LOG; }
uptime_s() { cut -d. -f1 /proc/uptime; }

tell() { # the same command at most once per 15 s: the TV repeats its routing messages every ~5 s
  now=$(uptime_s)
  [ "$1" = "$last_cmd" ] && [ $((now - last)) -lt 15 ] && return
  last=$now; last_cmd=$1
  log "$2 (box was $(cat $STATE 2>/dev/null))"
  echo "$1 $now" > $CMD
}

PENDING=/ram/ktv-opening                 # exists from TV power-on until K TV is in front
ON_HDMI2=/ram/ktv-hdmi2                  # exists while the TV shows HDMI 2 during that time

tv_powered_on() { # TV just came out of standby: show K TV, and don't let its HDMI 2 restore wake the box
  tv_off=0
  touch $PENDING; rm -f $ON_HDMI2
  log "TV on -> open K TV"
  ( for i in 1 2 3 4 5 6 7 8 9 10 11 12; do   # the TV's API comes up a few seconds after power-on
      # the app needs ~6 s to show, so ask again only every 4th round (or when the TV didn't accept)
      case "$reply" in *true*) [ $((i % 4)) = 1 ] ;; esac && reply=$(curl -s -m 3 -X POST $KTV)
      sleep 2
      curl -s -m 3 $KTV | grep -q '"visible":true' && { log "K TV in front (try $i)"; rm -f $PENDING; exit 0; }
    done; log "K TV open failed (TV said: $reply)"; rm -f $PENDING
    [ -f $ON_HDMI2 ] && [ "$(cat $STATE 2>/dev/null)" = off ] && tell wake "TV stayed on HDMI 2 -> wake" ) &
}

# Volume boost: the page writes extra dB to glasshome-boost; apply it to every audio source in the driver.
# Re-applied every 30 s too, in case audio_server restarted and forgot it.
BOOST=/mnt/Userfs/data/glasshome-boost
( applied=x; n=0
  while sleep 1; do
    b=$(cat $BOOST 2>/dev/null); case "$b" in ''|*[!0-9]*) b=0 ;; esac
    n=$((n + 1)); [ "$b" = "$applied" ] && [ $n -lt 30 ] && continue
    [ "$b" != "$applied" ] && log "volume boost $b dB"
    hal_param set "SOURCE_GAIN=$b $b $b $b $b" >/dev/null 2>&1; applied=$b; n=0
  done ) &

nice -n 19 bash /mnt/Userfs/home/ktv-epg.sh &   # guide for Indian channels the provider has none for

cat /dev/kmsg | while IFS=';' read -r hdr msg; do
  ts=${hdr#*,}; ts=${ts#*,}; ts=${ts%%,*}           # "6,3261,945215685,-" -> microseconds since boot
  case "$ts" in ''|*[!0-9]*) continue ;; esac       # continuation lines (" KEY=value") carry no timestamp
  [ $((ts / 1000000)) -lt "$start" ] && continue   # skip messages from before this run
  case "$msg" in
    *"rx len 2: 0f 36"*)
      [ -n "$KTV" ] && tv_off=1
      [ "$(cat $STATE 2>/dev/null)" = on ] && tell sleep "TV standby -> sleep" ;;
    *"rx len 4: 0f 86 20 00"*|*"rx len 6: 0f 80 "*" 20 00"*)
      if [ $tv_off = 1 ]; then tv_powered_on
      elif [ -f $PENDING ]; then :   # the TV restoring HDMI 2 at power-on, before K TV is up
        touch $ON_HDMI2; log "ignored HDMI 2 while K TV opens"
      else [ "$(cat $STATE 2>/dev/null)" = off ] && tell wake "TV switched to HDMI 2 -> wake"
      fi ;;
    *"rx len 4: 0f 82"*|*"rx len 3: 03 90 00"*|*"rx len 5: 0f 84"*)   # TV active / reports power on
      if [ $tv_off = 1 ]; then tv_powered_on
      else case "$msg" in *"0f 82 00 00"*) rm -f $ON_HDMI2 ;; esac   # a TV app came to the front
      fi ;;
  esac
done
