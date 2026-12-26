"""Press remote keys on the MAG box: python keys.py right right ok wait:5 back  (wait:N sleeps N seconds)"""
import os, subprocess, sys

QT = {"left": "0x01000012", "up": "0x01000013", "right": "0x01000014", "down": "0x01000015",
      "ok": "0x01000004", "back": "0x01000003", "exit": "0x01000000", "red": "0x01000030",
      "tv": "0x01000039", "menu": "0x0100003a", "pgup": "0x01000016", "pgdown": "0x01000017",
      "tab": "0x01000001"}
QT.update({str(d): hex(0x30 + d) for d in range(10)})
ALT = {"play": "0x52", "stop": "0x53", "rew": "0x42", "ffwd": "0x46", "info": "0x59", "power": "0x55"}  # Alt+letter, per provider keycodes

cmd = []
for k in sys.argv[1:]:
    if k.startswith("wait:"):
        cmd.append("sleep " + k[5:])
    elif k in ALT:
        cmd.append("$Q -a -kqt " + ALT[k] + "; sleep 0.6")
    else:
        cmd.append("$Q -kqt " + QT[k] + "; sleep 0.6")
here = os.path.dirname(os.path.abspath(__file__))
sys.exit(subprocess.run([sys.executable, "-I", os.path.join(here, "stb.py"),
                         "Q=/usr/local/share/app/bin/sendqtevent; " + "; ".join(cmd)]).returncode)
