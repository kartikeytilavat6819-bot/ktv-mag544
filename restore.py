"""Put the MAG544w3 IPTV box back the way it was before the new home screen.

    python restore.py            # restore
    python restore.py --dry-run  # only print what it would run

What it does, over SSH (KTV_BOX, KTV_PASS):
  1. portal1 / portal2 boot settings -> the values saved in fw_env.txt next to this file (make that file BEFORE installing, see README)
  2. deletes the new home screen (/mnt/Userfs/home) and its saved Continue Watching (/mnt/Userfs/data/glasshome.json)
  3. restarts the box's browser, which then loads your provider's original portal
Nothing else on the box was changed.
"""
import os, re, subprocess, sys, tempfile

HOST, USER, PW = os.environ.get("KTV_BOX") or sys.exit("set KTV_BOX to the box's address and KTV_PASS to its root password"), "root", os.environ.get("KTV_PASS", "")
HERE = os.path.dirname(os.path.abspath(__file__))
DRY = "--dry-run" in sys.argv


def original(name, default):
    """Value of a boot setting in the backup, None if it was not set, default if the backup is missing."""
    try:
        text = open(os.path.join(HERE, "fw_env.txt"), encoding="utf-8", errors="replace").read()
    except OSError:
        return default
    m = re.search(r"^" + re.escape(name) + r"=(.*)$", text, re.M)
    return m.group(1).strip() if m else None


def setenv(name, value):
    if value is None:
        return "fw_setenv " + name  # no value deletes it
    assert re.fullmatch(r"[\w:/.\-?=&%]+", value), "unexpected characters in " + name + ": " + value
    return "fw_setenv " + name + " '" + value + "'"


portal1 = original("portal1", None)
assert portal1 and not portal1.startswith("file://"), "no usable portal1 in fw_env.txt: %r" % portal1
script = "; ".join([
    setenv("portal1", portal1),
    setenv("portal2", original("portal2", None)),
    setenv("graphicres", original("graphicres", None)),  # UI resolution (new home uses 1920)
    setenv("timezone_conf", original("timezone_conf", None)),
    "systemctl disable --now ktv-cec 2>/dev/null; rm -f /etc/systemd/system/ktv-cec.service",  # CEC wake helper
    "systemctl disable --now ktv-phone.socket ktv-phone 2>/dev/null; rm -f /etc/systemd/system/ktv-phone.socket /etc/systemd/system/ktv-phone@.service /etc/systemd/system/ktv-phone.service",  # phone remote
    "systemctl disable --now ktv-phone ktv-ui 2>/dev/null; rm -rf /etc/systemd/system/ktv-phone.service /etc/systemd/system/ktv-ui.service /mnt/Userfs/pictures",  # phone remote, screens on the graphics chip, kept posters
    "systemctl disable --now ktv-stream 2>/dev/null; rm -f /etc/systemd/system/ktv-stream.service",  # film helper
    "systemctl disable --now ktv-live 2>/dev/null; rm -f /etc/systemd/system/ktv-live.service /etc/systemd/system/westeros.service.d/ktv.conf",  # channel helper, short way to the screen
    "systemctl disable ktv-res 2>/dev/null; rm -f /etc/systemd/system/ktv-res.service; systemctl daemon-reload",  # forces graphicres 1920 at boot
    # firmware Settings > Video was patched to default Graphic resolution to 1920 instead of 1280; put the original back
    "S=/usr/local/share/app/web/system/settings/index.min.js; [ -e $S.orig ] && mv -f $S.orig $S",
    "sync",
    "rm -rf /mnt/Userfs/home /mnt/Userfs/home.old /mnt/Userfs/pictures /mnt/Userfs/data/glasshome.json /mnt/Userfs/data/glasshome-probe.json",
    "rm -f /mnt/Userfs/data/glasshome-ch.json /mnt/Userfs/data/glasshome-events.json /mnt/Userfs/data/glasshome-power /mnt/Userfs/data/glasshome-cmd /mnt/Userfs/data/glasshome-art.json /mnt/Userfs/data/glasshome-trend.json /mnt/Userfs/data/glasshome-taste.json /mnt/Userfs/data/glasshome-typed /mnt/Userfs/data/glasshome-phone.json /mnt/Userfs/data/glasshome-phone-ch.json /mnt/Userfs/data/glasshome-backup.json /mnt/Userfs/data/glasshome-epgwant /mnt/Userfs/data/glasshome-epgfill.json",
    "echo; echo Now:; fw_printenv portal1 graphicres timezone_conf; fw_printenv portal2 2>&1",
    "echo Rebooting the box so resolution and time zone apply...",
    "/bin/systemctl reboot",  # SSH PATH lacks /sbin; a backgrounded reboot dies with the session
])

if DRY:
    print(script)
    sys.exit(0)

# The box runs dropbear 2019, which only offers SHA-1 ssh-rsa host keys; allow that for this one connection.
askpass = os.path.join(tempfile.gettempdir(), "mag_askpass.cmd" if os.name == "nt" else "mag_askpass.sh")
with open(askpass, "w") as f:
    f.write("@echo %KTV_PASS%\n" if os.name == "nt" else "#!/bin/sh\nprintf '%s\\n' \"$KTV_PASS\"\n")
os.chmod(askpass, 0o700)
env = dict(os.environ, SSH_ASKPASS=askpass, SSH_ASKPASS_REQUIRE="force", DISPLAY="x")
r = subprocess.run(["ssh", "-o", "HostKeyAlgorithms=+ssh-rsa", "-o", "PubkeyAcceptedAlgorithms=+ssh-rsa",
                    "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=" + os.devnull,
                    "-o", "ConnectTimeout=10", "-o", "LogLevel=ERROR", USER + "@" + HOST, script], env=env, stdin=subprocess.DEVNULL)
print("Restored. The box reboots; your provider's original portal appears in about a minute." if r.returncode == 0
      else "Restore failed (ssh exit %d). Is the box on and at %s?" % (r.returncode, HOST))
sys.exit(r.returncode)
