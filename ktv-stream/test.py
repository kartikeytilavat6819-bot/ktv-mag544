"""Tests ktv-stream on the PC against a server that behaves badly on purpose: python test.py <ktv-stream.exe> [film | rest]: one half, so both can run at once"""
import glob, http.client, http.server, json, os, random, socket, subprocess, sys, tempfile, threading, time, urllib.parse, urllib.request
DATA = random.Random(1).randbytes(60 * 1024 * 1024 + 12345)
box = lambda t, d: (1).to_bytes(4, "big") + t + (len(d) + 16).to_bytes(8, "big") + d
MP4 = (24).to_bytes(4, "big") + b"ftypisom" + bytes(12) + box(b"mdat", DATA[:40 << 20]) + box(b"moov", DATA[:5 << 20])
good, mode, conns, peak, first = "/a.mp4", "ok", 0, 0, [0]
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def do_GET(self):
        global conns, peak
        if self.path.startswith("/p"): # a picture; /pbad: an error page with status 200; /pgone: 404
            hits.append(self.path); time.sleep(.1)
            d = b"<html>sorry" if "bad" in self.path else picture_(self.path)
            self.send_response(404 if "gone" in self.path or down[0] else 200); self.send_header("Content-Length", str(len(d))); self.end_headers(); return self.wfile.write(d)
        if self.path == "/moved.mp4":
            self.send_response(302); self.send_header("Location", f"http://127.0.0.1:{up}{good}"); self.send_header("Content-Length", "0"); return self.end_headers()
        if self.path != good:
            self.send_response(404); self.send_header("Content-Length", "0"); return self.end_headers()
        conns += 1; peak = max(peak, conns)
        try:
            if mode == "limit" and conns > 1:
                self.send_response(503); self.send_header("Content-Length", "0"); return self.end_headers()
            D = MP4 if good == "/film.mp4" else DATA
            a, b = self.headers["Range"][6:].split("-"); a, b = int(a), min(int(b), len(D) - 1)
            self.send_response(206); self.send_header("Content-Range", f"bytes {a}-{b}/{len(D)}"); self.send_header("Content-Length", str(b - a + 1)); self.end_headers()
            first[0] += 1; crawl = mode == "slow1" and first[0] == 1
            while a <= b:
                if crawl: time.sleep(.3)
                if mode == "bad":
                    x = random.random()
                    if x < .01: time.sleep(9)               # stalls
                    elif x < .02: self.connection.shutdown(socket.SHUT_RDWR); return  # drops
                    time.sleep(.004)
                k = min(32768, b - a + 1); self.wfile.write(D[a:a + k]); a += k
        except OSError: self.close_connection = True
        finally: conns -= 1
hits, down = [], [0]
def picture_(path): return b"\xff\xd8" + random.Random(path).randbytes(20000)
class Srv(http.server.ThreadingHTTPServer):
    daemon_threads = True
    def handle_error(self, *a): pass
srv = Srv(("127.0.0.1", 0), H); up = srv.server_port
threading.Thread(target=srv.serve_forever, daemon=True).start()
tmp = tempfile.TemporaryDirectory(); pics = os.path.join(tmp.name, "pics")
def run(): p = subprocess.Popen([sys.argv[1], str(PORT), pics, "400000"]); time.sleep(.5); return p
PART = (sys.argv + [""])[2]; PORT, PHONE = (18298, 18299) if PART == "rest" else (18098, 18099); p = run()
def get(path, rng=None, n=None):
    r = urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", headers={"Range": rng} if rng else {}), timeout=60)
    return r.status, r.read(n) if n else r.read()
def start(path="/a.mp4"): return json.loads(get("/open?u=" + urllib.parse.quote(f"http://127.0.0.1:{up}{path}", safe=""))[1])["id"]
stat = lambda: json.loads(get("/stat")[1])
def ok(name, c): print("ok   " if c else "FAIL ", name, flush=True); fails.append(name) if not c else None
fails = []
try:
    if PART != "rest":
        i = start(); ok("whole file arrives intact", get(f"/{i}.mp4") == (200, DATA)); ok("uses 6 connections", peak == 6)
        i = start("/moved.mp4"); ok("follows a redirect", get(f"/{i}.mp4", "bytes=100-199") == (206, DATA[100:200]))
        ok("last bytes, and past the end", get(f"/{i}.mp4", "bytes=-50")[1] == DATA[-50:] and get(f"/{i}.mp4", f"bytes={len(DATA) - 7}-")[1] == DATA[-7:])
        try: get(f"/{i}.mp4", "bytes=999999999-"); ok("range past the end refused", False)
        except urllib.error.HTTPError as e: ok("range past the end refused", e.code == 416)
        mode = "bad"; i = start(); t = time.time(); d = get(f"/{i}.mp4")[1]; s = stat()
        ok(f"stalls and drops: intact ({time.time() - t:.0f} s, {s['retries']} repairs)", d == DATA and s["retries"] > 0)
        r = random.Random(3); good_ = True
        for _ in range(25):
            a = r.randrange(len(DATA) - 400000); good_ &= get(f"/{i}.mp4", f"bytes={a}-", 300000)[1] == DATA[a:a + 300000]
        ok("25 jumps around the film: right bytes each time", good_)
        mode = "ok"; i = start(); c = socket.create_connection(("127.0.0.1", PORT)); c.sendall(f"GET /{i}.mp4 HTTP/1.1\r\nRange: bytes=0-\r\n\r\n".encode()); time.sleep(4)
        s = stat(); ok(f"fills up ahead while the player is slow ({s['ahead'] >> 20} MB)", s["ahead"] > 45 << 20 and s["mb"] <= 96)
        c.close(); mode = "slow1"; first[:] = [0]; i = start(); t0 = time.time(); d = get(f"/{i}.mp4", "bytes=0-", 4 << 20)[1]; ok(f"first piece stuck on a slow connection: another one takes over ({time.time() - t0:.1f} s)", d == DATA[:4 << 20] and time.time() - t0 < 5)
        mode = "ok"; good = "/b.mp4"; i = start(); ok("link that is refused at once: says so quickly", stat()["id"] == i)
        try: get(f"/{i}.mp4"); ok("... with an error for the player", False)
        except urllib.error.HTTPError as e: ok("... with an error for the player", e.code == 502)
        i = start("/b.mp4"); out = []; th = threading.Thread(target=lambda: out.append(get(f"/{i}.mp4")[1])); good = "/b.mp4"; mode = "bad"; th.start(); time.sleep(.6); good = "/c.mp4"; time.sleep(3)
        dead = stat()["dead"]; mode = "ok"; get("/renew?u=" + urllib.parse.quote(f"http://127.0.0.1:{up}/c.mp4", safe="")); th.join(40)
        ok(f"link expires in the middle: reported ({dead}), renewed, film intact ({bool(out) and out[0] == DATA})", dead and out and out[0] == DATA)
        mode = "limit"; i = start("/c.mp4"); d = get(f"/{i}.mp4")[1]; ok(f"server allows one connection: still intact ({stat()['conns']} used)", d == DATA)
        good = "/film.mp4"; mode = "ok"; i = start("/film.mp4"); time.sleep(1.5); mb = stat()["mb"]; good = "/gone.mp4"; at = 24 + 16 + (40 << 20)
        t = time.time(); d = get(f"/{i}.mp4", "bytes=0-", 4000)[1] + get(f"/{i}.mp4", f"bytes={at}-")[1]
        ok(f"before Play: only the start and the index are fetched ({mb} MB), and are there at once ({(time.time() - t) * 1000:.0f} ms)", d == MP4[:4000] + MP4[at:] and mb <= 7 and time.time() - t < .5)
        mode = "limit"
        get("/close/1"); ok("closing an older film leaves this one", stat()["id"] == i)
        get(f"/close/{i}"); ok("closed: memory given back", stat() == {"id": 0})
        ok("only from this machine", socket.socket().connect_ex((socket.gethostbyname(socket.gethostname()), PORT)) != 0)
    if PART != "film":
        # pictures
        q = lambda path: urllib.parse.quote(f"http://127.0.0.1:{up}{path}", safe="")
        def img(path): # status, body, Location; redirects are not followed
            c = http.client.HTTPConnection("127.0.0.1", PORT, timeout=20); c.request("GET", "/img?u=" + q(path)); r = c.getresponse(); return r.status, r.read(), r.getheader("Location")
        one = img("/p1"); t = time.time(); two = img("/p1"); ms = (time.time() - t) * 1000
        ok(f"picture: right, and the second time from the box ({ms:.0f} ms)", one == two == (200, picture_("/p1"), None) and hits == ["/p1"])
        ts = [threading.Thread(target=img, args=("/p2",)) for _ in range(6)]; [t.start() for t in ts]; [t.join() for t in ts]
        ok("the same picture asked 6 times at once is fetched once", hits.count("/p2") == 1)
        get("/want?u=" + urllib.parse.quote("\n".join(f"http://127.0.0.1:{up}/p{n}" for n in (3, 4, 5)) + "\nfile:///etc/passwd", safe="")); time.sleep(1); n = len(hits)
        ok("pictures for the next rows are here before they are needed", all(img(f"/p{i}")[1] == picture_(f"/p{i}") for i in (3, 4, 5)) and len(hits) == n)
        ok("error page or missing picture: not kept, the browser is sent to the server", all(img(x)[::2] == (302, f"http://127.0.0.1:{up}{x}") for x in ("/pbad", "/pgone")) and len(os.listdir(pics)) == 5)
        p.kill(); p.wait(); f = sorted(glob.glob(pics + "/*")); open(f[0], "r+b").truncate(500); open(pics + "/new-1", "w").close(); p = run(); down[0] = 1
        got = [img(f"/p{i}")[0] for i in range(1, 6)]
        ok("after a restart and with the server gone: still there, only the one cut short is dropped", sorted(got) == [200] * 4 + [302] and len(os.listdir(pics)) == 4)
        down[0] = 0; [img(f"/p{i}") for i in range(10, 40)]; size = sum(os.path.getsize(x) for x in glob.glob(pics + "/*"))
        ok(f"store is full: the oldest go ({size} of 400000 bytes), the newest stay", 300000 < size <= 400000 and img("/p39")[0] == 200 and hits.count("/p39") == 1)
        # phone remote
        home, ram = tmp.name, tmp.name; open(home + "/phone.html", "w").write("page"); open(ram + "/state.json", "w").write('{"at":1}')
        p2 = subprocess.Popen([sys.argv[1], "phone", f"127.0.0.1:{PHONE}", home, ram]); time.sleep(.5)
        def ph(path, **h):
            c = http.client.HTTPConnection("127.0.0.1", PHONE, timeout=20); c.request("GET", path, headers={k.replace("_", "-"): v for k, v in h.items()}); r = c.getresponse(); return r.status, r.read().decode()
        ok("phone: page, state, unknown address", (ph("/"), ph("/s"), ph("/ch"), ph("/x")[0]) == ((200, "page"), (200, '{"at":1}'), (200, "[]"), 404))
        ok("phone: other websites can't press buttons", ph("/c?key%3Aok")[0] == 403 and ph("/c?key%3Aok", X_KTV="1", Host="evil.com")[0] == 403 and ph("/wait") == (200, ""))
        out = []; th = threading.Thread(target=lambda: out.append((ph("/wait?"), time.time()))); th.start(); time.sleep(.3); t = time.time(); ph("/c?key%3Aok", X_KTV="1"); th.join()
        last = out[0][0][1].split(" ")[0]; ok(f"phone: a press is there at once ({(out[0][1] - t) * 1000:.0f} ms)", out[0][0][1] == last + " key%3Aok\n" and out[0][1] - t < .1)
        ph("/c?a", X_KTV="1"); ph("/c?" + "%E0" * 200 + "<>", X_KTV="1"); l = ph("/wait?" + last)[1].split("\n")
        ok("phone: two quick presses both arrive, in order; a long one is cut", [x.split(" ")[1] for x in l[1:-1]] == ["a", ("%E0" * 200)[:400]])
        t = time.time(); r = ph("/wait?" + l[-2].split(" ")[0]); ok(f"phone: nothing pressed: answers after {time.time() - t:.1f} s, so the page can ask again", r[0] == 200 and 5 < time.time() - t < 7)
        idle = [socket.create_connection(("127.0.0.1", PHONE)) for _ in range(40)]; time.sleep(6); ok("phone: 40 silent connections don't block it for good", ph("/s")[0] == 200)
finally:
    for x in (p, globals().get("p2")): x and x.kill()
print("all stream checks passed" if not fails else f"{len(fails)} FAILED"); sys.exit(bool(fails))
