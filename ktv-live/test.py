"""Checks ktv-live against a made-up channel on this PC: python test.py <ktv-live.exe>"""
import http.server, json, subprocess, sys, threading, time, urllib.parse, urllib.request
PORT, UP = 18099, 18190
seg = lambda n: bytes([0x47, n % 251]) + (b"%06d" % n) * (40000 if n % 5 else 10000)  # piece n, some are short
T0, conns, hits, cut, gone, still, old, fhits = time.time(), set(), [], [], [False], [], set(), []


class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def out(self, b, code=200, chunked=False, **h):
        self.send_response(code)
        for k, v in h.items(): self.send_header(k, v)
        if chunked:
            self.send_header("Transfer-Encoding", "chunked"); self.end_headers()
            for i in range(0, len(b), 50000): p = b[i:i + 50000]; self.wfile.write(b"%x\r\n" % len(p) + p + b"\r\n")
            return self.wfile.write(b"0\r\n\r\n")
        self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        p = self.path.split("?")[0]; hits.append(p); None if p.startswith("/f/") else conns.add(self.client_address)
        if p == "/moved": return self.out(b"", 302, Location="/c/index.m3u8?token=a")
        if p == "/c/index.m3u8": return self.out(b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=5\ntracks/mono.m3u8?token=a\n")
        if p == "/f/index.m3u8": return self.out(b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=5\ntracks/mono.m3u8?%s\n" % self.path.split("?")[1].encode())
        if p == "/f/tracks/mono.m3u8": return self.out(("#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:1\n" + "".join("#EXTINF:5.0,\nsegment%d.ts?%s\n" % (i, self.path.split("?")[1]) for i in range(1, 301)) + "#EXT-X-ENDLIST\n").encode())
        if "/segment" in p:
            if self.path.split("token=")[1] in old: return self.out(b"", 403)
            n = int(p.split("segment")[1][:-3]); fhits.append(n); r = self.headers["Range"]; a, e = map(int, r[6:].split("-")); b = seg(n)
            return self.out(b"", 416) if a >= len(b) else self.out(b[a:e + 1], 206, **{"Content-Range": "bytes %d-%d/%d" % (a, e, len(b))})
        if p == "/key.m3u8": return self.out(b'#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI="k"\n#EXTINF:1,\na.ts\n')
        if p == "/slow.m3u8": time.sleep(1); return self.out(b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=5\nc/tracks/mono.m3u8?token=a\n")
        if p == "/c/tracks/mono.m3u8":
            if gone[0]: return self.out(b"", 404)
            n = 4 + int(time.time() - T0); return self.out(("#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:%d\n" % (n - 3) + "".join("#EXTINF:1,\n%d.ts?token=a\n" % i for i in range(n - 3, n + 1))).encode())
        if p.endswith(".ts"):
            n = int(p.split("/")[-1][:-3]); b = seg(n); r = self.headers.get("Range")
            if not r or n % 4 == 1: return self.out(b, chunked=n % 8 == 1)  # some servers only give whole pieces
            a, e = map(int, r[6:].split("-"))
            if a >= len(b): return self.out(b"", 416)
            b, h = b[a:e + 1], {"Content-Range": "bytes %d-%d/%d" % (a, e, len(b))}
            broken = n % 4 == 2 and a > 0 and n not in cut  # breaks off in the middle
            if broken or still and a == 0:  # or stands still
                cut.append(n) if broken else still.pop(); self.send_response(206)
                for k, v in h.items(): self.send_header(k, v)
                self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b[:30000]); self.wfile.flush(); time.sleep(0 if broken else 4); self.close_connection = True; return
            return self.out(b, 206, chunked=n % 2 == 0, **h)
        self.out(b"", 404)


class S(http.server.ThreadingHTTPServer):
    daemon_threads = True
    def handle_error(self, *a): pass


threading.Thread(target=S(("127.0.0.1", UP), H).serve_forever, daemon=True).start()
p = subprocess.Popen([sys.argv[1], str(PORT)]); time.sleep(.4); fails = []
def ok(name, c): print("ok   " if c else "FAIL ", name, flush=True); fails.append(name) if not c else None
def ask(path, port=PORT):
    try: return json.loads(urllib.request.urlopen(f"http://127.0.0.1:{port}{path}", timeout=8).read() or b"{}")
    except urllib.error.HTTPError as e: return {"id": 0, "code": e.code}
def start(path): return ask("/open?u=" + urllib.parse.quote(f"http://127.0.0.1:{UP}{path}", safe=""))["id"]
def read(f, n):
    d = b""
    while len(d) < n:
        k = f.read(min(65536, n - len(d)))
        if not k: break
        d += k
    return d


def lst(i):
    try: return urllib.request.urlopen(f"http://127.0.0.1:{PORT}/{i}.m3u8", timeout=8).read().decode()
    except urllib.error.HTTPError: return ""
due = []
def follow(i, n):  # plays like a player: n pieces one after another
    out, seen = [], 0; due.clear()
    end = time.time() + 25; begun = time.time()
    while len(out) < n and time.time() < end:
        new = [l for l in lst(i).split("\n") if l.endswith(".ts") and int(l.split("/")[1][:-3]) > seen]
        if not new: time.sleep(.2); continue
        seen = int(new[0].split("/")[1][:-3]); out.append((seen, urllib.request.urlopen(f"http://127.0.0.1:{PORT}/{new[0]}", timeout=8).read())); due.append(time.time() - max(T0 + seen - 4, begun)) if len(out) > 4 else None
    return out


def film():  # its own run of the program, with room for 10 MB, at the same time as the channels
    P = PORT + 1; q = subprocess.Popen([sys.argv[1], str(P), "10"]); time.sleep(.4)
    link = lambda tok: urllib.parse.quote(f"http://127.0.0.1:{UP}/f/index.m3u8?token={tok}", safe="")
    get = lambda n: urllib.request.urlopen(f"http://127.0.0.1:{P}/{i}/{n}.ts", timeout=8).read(); size = lambda n: len(seg(n))
    try:
        i = ask("/open/500?u=" + link("a"), P)["id"]; l = urllib.request.urlopen(f"http://127.0.0.1:{P}/{i}.m3u8", timeout=8).read().decode()
        ok("film: the whole list, with its end", l.count("#EXTINF:5.0,") == 300 and l.rstrip().endswith("#EXT-X-ENDLIST") and "VOD" in l)
        time.sleep(1); ok("film: before Play only the two pieces at your place", set(fhits) == {101, 102})
        ok("film: plays", all(get(n) == seg(n) for n in range(101, 104))); time.sleep(1.5); s = ask("/stat", P); ok("film: reads ahead until the memory is full (%d MB)" % s["mb"], 8 <= s["mb"] <= 11 and s["ahead"] > 8e6 and max(fhits) < 160)
        k = len(fhits); get(105); ok("film: what is ready isn't fetched again", 105 not in fhits[k:])
        ok("film: a jump far ahead, and back", get(250) == seg(250) and get(251) == seg(251) and get(20) == seg(20) and get(21) == seg(21)); time.sleep(1.5); s = ask("/stat", P); ok("film: then it reads ahead from there, within its memory (%d MB)" % s["mb"], s["mb"] <= 11 and s["ahead"] > 8e6)
        ok("film: a small jump back is at once", get(19) == seg(19) and get(20) == seg(20))
        old.add("a"); time.sleep(.2); r = []; w = threading.Thread(target=lambda: r.append(get(200))); w.start(); time.sleep(1); ok("film: a link that ran out is reported", ask("/stat", P)["dead"] and not r)
        ask("/renew?u=" + link("b"), P); w.join(); ok("film: goes on with the new link, in the same spot", r == [seg(200)] and all(get(n) == seg(n) for n in range(201, 215)) and not ask("/stat", P)["dead"])
        time.sleep(27); k = len(fhits); ok("film: a long pause does no harm", get(215) == seg(215) and get(216) == seg(216))
        ok("film: to the end", all(get(n) == seg(n) for n in range(280, 301))); ask("/close/%d" % (i + 5), P); ok("film: closing another one leaves it", ask("/stat", P)["id"] == i); ask("/close/%d" % i, P); ok("film: closing it frees the memory", ask("/stat", P)["id"] == 0)
    except Exception as e: ok("film: %r" % e, False)
    finally: q.kill()


films = threading.Thread(target=film); films.start()
try:
    n = 4 + int(time.time() - T0); i = start("/moved"); l = lst(i); ok("opens a channel through a redirect and two lists", l.startswith("#EXTM3U"))
    ok("the player's list: the 3 newest pieces and the one to come", l.count("#EXTINF:1,") == 4 and 0 <= int(l.split("SEQUENCE:")[1].split()[0]) - (n - 2) <= 1)
    d = follow(i, 8); ok("8 pieces without a gap: in parts, whole, in chunks, cut off in the middle", [k for k, _ in d] == list(range(d[0][0], d[0][0] + 8)) and all(b == seg(k) for k, b in d) and len(cut) > 0)
    late = [t for t in due if t > .5]; ok("a piece is handed over as soon as it is there (%.2f s)" % max(due), not late)
    ok("few connections for all of it (%d)" % len(conns), len(conns) <= 6 + len(cut)); ok("old pieces are forgotten", len([1 for x in lst(i).split() if x.endswith(".ts")]) <= 6)
    k = len(hits); j = start("/c/index.m3u8"); lst(j); h = [x for x in hits[k:] if x.endswith("m3u8")]; ok("the second time both lists are asked for at once", h[:2] == ["/c/index.m3u8", "/c/tracks/mono.m3u8"] and h.count("/c/tracks/mono.m3u8") == 1)
    time.sleep(.3); k = [i for i in range(k, len(hits)) if hits[i] == "/c/tracks/mono.m3u8"][0]; first = [x for x in hits[k:] if x.endswith(".ts")][0]; ok("fetches the piece the player starts with first", first.endswith("/" + [x for x in lst(j).split() if x.endswith(".ts")][1].split("/")[1]))
    i, j = j, start("/c/index.m3u8"); ok("the first channel stays until the player asks for the next one", lst(i) != "" and lst(j) != "" and lst(i) == "")
    ok("an encrypted channel is left to the player, the second time at once", lst(start("/key.m3u8")) == "" and start("/key.m3u8") == 0); ok("a wrong link is left to the player", lst(start("/nothing.m3u8")) == "")
    i = start("/slow.m3u8"); time.sleep(.2); j = start("/c/index.m3u8"); ok("two at once: the later request wins", lst(j) != "" and lst(i) == "" and ask("/stat")["id"] == j); time.sleep(1.2); ok("also when the first is ready later", ask("/stat")["id"] == j)
    ask("/warm?u=" + urllib.parse.quote(f"http://127.0.0.1:{UP + 1}", safe="")); ok("connecting ahead to a dead server does no harm", len(follow(j, 2)) == 2)
    time.sleep(27); k = len(hits); time.sleep(3); ok("nobody watches: it stops fetching", ask("/stat")["id"] == 0 and len(hits) == k)
    j = start("/c/index.m3u8"); follow(j, 1); gone[0] = True; time.sleep(4); ok("the server drops the channel: the list ends", "#EXT-X-ENDLIST" in lst(j))
    gone[0] = False
    while int(time.time() - T0) % 4 != 1: time.sleep(.05)  # the piece the player starts with is one in parts
    still.append(1); j = start("/c/index.m3u8"); t = time.time(); u = [x for x in lst(j).split() if x.endswith(".ts")][1]; b = urllib.request.urlopen(f"http://127.0.0.1:{PORT}/{u}", timeout=8).read(); ok("a connection that stands still doesn't hold up the piece (%.1f s)" % (time.time() - t), b == seg(int(u.split("/")[1][:-3])) and time.time() - t < 1.5 and not still)
    ask("/close"); ok("leaving ends it at once", ask("/stat")["id"] == 0)
    ok("still running", p.poll() is None)
finally:
    films.join(); p.kill()
sys.exit(bool(fails))
