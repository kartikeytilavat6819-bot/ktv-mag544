"""Screenshot the MAG box UI layer: python shot.py out.png
Uses /tmp/drmshot (tools/drmshot.c) on the box. Only the UI plane is readable; video shows as black."""
import os, subprocess, sys
from PIL import Image

here = os.path.dirname(os.path.abspath(__file__))
stb = [sys.executable, "-I", os.path.join(here, "stb.py")]
info = subprocess.run(stb + ["[ -x /tmp/drmshot ] || exit 9; /tmp/drmshot 2>/dev/null | head -1"],
                      capture_output=True, text=True)
if info.returncode == 9:  # /tmp is RAM, so re-upload after a reboot
    subprocess.run(stb + ["put", os.path.join(here, "tools", "drmshot"), "/tmp/drmshot"], check=True)
    subprocess.run(stb + ["chmod +x /tmp/drmshot"], check=True)
    info = subprocess.run(stb + ["/tmp/drmshot 2>/dev/null | head -1"], capture_output=True, text=True)
if not info.stdout.strip():
    sys.exit("no active display plane (box in standby?)")
_, w, h, pitch, bpp = map(int, info.stdout.split())
raw = os.path.join(here, "plane.raw")
subprocess.run(stb + ["get", "/tmp/plane0.raw", raw], check=True)
data = open(raw, "rb").read()
assert bpp == 32 and len(data) == pitch * h, (bpp, len(data))
im = Image.frombuffer("RGBA", (w, h), data, "raw", "BGRA", pitch, 1)
bg = Image.new("RGBA", im.size, (0, 0, 0, 255))  # transparent UI = video showing through
Image.alpha_composite(bg, im).convert("RGB").save(sys.argv[1])
print(sys.argv[1])
