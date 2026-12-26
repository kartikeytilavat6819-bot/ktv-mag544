"""Install the whole K TV home screen on the box (page, scripts, film helper, services) and restart it: python deploy.py
Close the film first: it restarts the screen. Watch history and settings live in /mnt/Userfs/data and are not touched.
The version it replaces is kept on the box as /mnt/Userfs/home.old."""
import os, subprocess, sys, tarfile, tempfile

here = os.path.dirname(os.path.abspath(__file__))
src, helper = os.path.join(here, "..", "home-screen-source"), os.path.join(here, "..", "ktv-stream")
ui, lane, live = (os.path.join(here, "..", d) for d in ("ktv-ui", "ktv-lane", "ktv-live"))
assert os.path.exists(os.path.join(src, "js", "config.js")), "copy js/config.example.js to js/config.js and fill it in"
for f in os.listdir(os.path.join(src, "js")):
    subprocess.run(["node", "--check", os.path.join(src, "js", f)], check=True)


def runnable(t):  # Windows has no execute bit, and without it the scripts and the helper don't start
    t.mode, t.uid, t.gid = 0o755, 0, 0
    return t


with tempfile.TemporaryDirectory() as tmp:
    tgz = os.path.join(tmp, "home.tgz")
    with tarfile.open(tgz, "w:gz") as t:
        t.add(src, "home", filter=runnable)
        t.add(os.path.join(helper, "ktv-stream"), "home/ktv-stream", filter=runnable)
        t.add(os.path.join(helper, "ktv-stream.service"), "home/ktv-stream.service", filter=runnable)
        t.add(os.path.join(ui, "ktv-ui"), "home/ktv-ui", filter=runnable)
        t.add(os.path.join(ui, "ktv-ui.service"), "home/ktv-ui.service", filter=runnable)
        t.add(os.path.join(live, "ktv-live"), "home/ktv-live", filter=runnable)
        t.add(os.path.join(live, "ktv-live.service"), "home/ktv-live.service", filter=runnable)
        for f in ("ktv-lane.so", "ktv-lane.sh", "westeros-ktv.conf"):
            t.add(os.path.join(lane, f), "home/" + f, filter=runnable)
    stb = [sys.executable, "-I", os.path.join(here, "stb.py")]
    subprocess.run(stb + ["put", tgz, "/tmp/home.tgz"], check=True)
subprocess.run(stb + ["set -e; cd /mnt/Userfs; rm -rf home.new; mkdir home.new; tar xzf /tmp/home.tgz -C home.new; rm /tmp/home.tgz; "
    "test -s home.new/home/js/app.js -a -s home.new/home/ktv-stream -a -s home.new/home/ktv-ui -a -s home.new/home/ktv-lane.so -a -s home.new/home/ktv-live; rm -rf home.old; [ ! -d home ] || mv home home.old; mv home.new/home home; rmdir home.new; "
    "systemctl disable --now ktv-phone.socket 2>/dev/null || true; rm -f /etc/systemd/system/ktv-phone.socket /etc/systemd/system/ktv-phone@.service /mnt/Userfs/data/glasshome-typed; "  # the phone page before 2026-12-26
    "cd home; for u in ktv-*.service; do sed 's/\\r$//' \"$u\" > \"/etc/systemd/system/$u\"; done; "
    "mkdir -p /etc/systemd/system/westeros.service.d; sed 's/\\r$//' westeros-ktv.conf > /etc/systemd/system/westeros.service.d/ktv.conf; sed -i 's/\\r$//' ktv-lane.sh; sync; systemctl daemon-reload; "
    "systemctl enable ktv-cec ktv-res ktv-stream ktv-live ktv-phone ktv-ui; systemctl stop ktv-ui; echo 0 > /run/ktv-lane-starts; systemctl restart westeros; sleep 3; systemctl restart ktv-ui ktv-stream ktv-live ktv-cec ktv-phone stbapp; sleep 3; "
    "systemctl is-active westeros ktv-ui ktv-stream ktv-live ktv-cec ktv-phone stbapp"], check=True)
print("installed")
